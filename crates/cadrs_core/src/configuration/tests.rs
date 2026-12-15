//! The engine of the merged configurations: inputs and columns as variables, parameters
//! reading them by `#name`. (The fork's behaviour, end to end, is `tests/configuration.rs`.)

use super::*;
use crate::assembly::{Instance, InstanceSource, Pose};
use crate::command::History;
use crate::document::ExtrudeFeature;

/// A document with a Part Studio holding one extrude (no regions: nothing builds, the
/// expressions are what is checked) and an empty Assembly.
struct T {
    d: Document,
    h: History,
    ps: ElementId,
    asm: ElementId,
    ext: FeatureId,
}

impl T {
    fn new() -> Self {
        let mut d = Document::new("Configurations");
        let ps = d.elements[0].id;
        let asm = d.elements[1].id;
        let ext = FeatureId::new();
        d.element_mut(ps)
            .unwrap()
            .features_mut()
            .unwrap()
            .push(Feature::new(
                ext,
                "Extrude 1",
                FeatureKind::Extrude(ExtrudeFeature::default()),
            ));
        Self {
            d,
            h: History::default(),
            ps,
            asm,
            ext,
        }
    }

    fn run(&mut self, c: &dyn Command) {
        self.h.execute(&mut self.d, c).unwrap();
    }

    fn el(&self) -> &Element {
        self.d.element(self.ps).unwrap()
    }

    fn config(&self) -> &Configuration {
        &self.el().configuration
    }

    fn extrude(&self) -> &ExtrudeFeature {
        self.el().feature(self.ext).unwrap().extrude().unwrap()
    }

    fn depth(&self) -> ParamTarget {
        ParamTarget::Field {
            feature: self.ext,
            label: "Depth".into(),
            occurrence: 0,
        }
    }

    /// A List "Size" (Short, Long) whose column configures the extrude's depth: 30 mm, 50 mm.
    fn with_size(&mut self) -> (ConfigInputId, ConfigRowId, ConfigRowId) {
        let size = ConfigInput::list("Size", &["Short", "Long"]);
        let InputKind::List { rows, .. } = &size.kind else {
            unreachable!()
        };
        let (id, short, long) = (size.id, rows[0].id, rows[1].id);
        let mut c = self.config().clone();
        c.inputs.push(size);
        self.run(&EditConfiguration {
            element: self.ps,
            configuration: c,
            label: "Add input".into(),
        });
        self.run(&ConfigureParameter {
            element: self.ps,
            input: id,
            target: self.depth(),
            name: Some("length".into()),
        });
        let mut c = self.config().clone();
        c.input_mut(id).unwrap().params[0].values = vec![
            CellValue::Expr("30 mm".into()),
            CellValue::Expr("50 mm".into()),
        ];
        self.run(&EditConfiguration {
            element: self.ps,
            configuration: c,
            label: "Edit table".into(),
        });
        (id, short, long)
    }

    fn pick(&mut self, input: ConfigInputId, value: InputValue) {
        let mut values = ConfigValues::default();
        values.set(input, value);
        self.run(&SetActiveConfiguration {
            element: self.ps,
            values,
        });
    }
}

/// A List's column is a variable: the configured depth reads `#length`, and picking a row
/// changes its value, never the expression (the features don't change with the
/// configuration).
#[test]
fn a_column_is_a_variable_the_parameter_reads() {
    let mut t = T::new();
    let (size, short, long) = t.with_size();
    assert_eq!(t.extrude().depth_expr, "#length");
    // The table starts as the depth was, then is edited: the default row (Short) shows.
    assert_eq!(t.extrude().depth, 30.0);
    let before = t.el().features().to_vec();
    t.pick(size, InputValue::Row(long));
    assert_eq!(t.extrude().depth, 50.0);
    assert_eq!(t.extrude().depth_expr, "#length");
    // Only the value moved: the stored features are the same but for it.
    let mut now = t.el().features().to_vec();
    if let FeatureKind::Extrude(e) = &mut now[0].kind {
        e.depth = 30.0;
    }
    assert_eq!(now, before);
    t.pick(size, InputValue::Row(short));
    assert_eq!(t.extrude().depth, 30.0);
    // The rebuild sees the column as a Variable ahead of the list, under an id of its own
    // that is the same in every configuration.
    let fs = t.el().active_features();
    let FeatureKind::Variable(v) = &fs[0].kind else {
        panic!("{:?}", fs[0].kind)
    };
    assert_eq!((v.name.as_str(), v.value), ("length", 30.0));
    let id = fs[0].id;
    t.pick(size, InputValue::Row(long));
    assert_eq!(t.el().active_features()[0].id, id);
    assert!(crate::variables::check(&t.el().active_features(), &t.d.units).is_empty());
}

/// A Value input is `#name` itself: wired into a field, set per configuration.
#[test]
fn a_value_input_is_typed_per_configuration() {
    let mut t = T::new();
    let len = ConfigInput::value("len", ValueKind::Length, 12.0);
    let id = len.id;
    let mut c = t.config().clone();
    c.inputs.push(len);
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Add input".into(),
    });
    t.run(&ConnectParameter {
        element: t.ps,
        feature: t.ext,
        slot: "Depth".into(),
        expr: "#len * 2".into(),
    });
    assert_eq!(t.extrude().depth, 24.0);
    t.pick(id, InputValue::Number(7.5));
    assert_eq!(t.extrude().depth, 15.0);
    assert_eq!(t.config().describe(&t.config().active), "len 7.5 mm");
    // A Value has no table.
    assert!(
        t.h.execute(
            &mut t.d,
            &ConfigureParameter {
                element: t.ps,
                input: id,
                target: ParamTarget::Free {
                    kind: ColumnKind::Length
                },
                name: None,
            }
        )
        .is_err()
    );
}

/// A Checkbox is `#name` (1 or 0): wired into a feature's Bypass in the node view, it
/// suppresses it while unchecked; configured with Suppress, its column does.
#[test]
fn a_checkbox_suppresses_through_its_variable() {
    let mut t = T::new();
    let hole = ConfigInput::checkbox("hole", true);
    let id = hole.id;
    let mut c = t.config().clone();
    c.inputs.push(hole);
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Add input".into(),
    });
    t.run(&crate::commands::SetSuppressByVariable {
        element: t.ps,
        feature: t.ext,
        rule: Some(crate::variables::SuppressByVariable::variable("hole")),
    });
    let off = |t: &T| t.el().suppressed_by_variable().contains(&t.ext);
    assert!(!off(&t));
    t.pick(id, InputValue::Checked(false));
    assert!(off(&t));
    // Configured instead: its column (suppressed when checked, here) reads the same way.
    t.run(&crate::commands::SetSuppressByVariable {
        element: t.ps,
        feature: t.ext,
        rule: None,
    });
    t.run(&ConfigureParameter {
        element: t.ps,
        input: id,
        target: ParamTarget::Suppressed { feature: t.ext },
        name: None,
    });
    let mut c = t.config().clone();
    c.input_mut(id).unwrap().params[0].values = vec![CellValue::Bool(false), CellValue::Bool(true)];
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Edit table".into(),
    });
    assert!(!off(&t));
    t.pick(id, InputValue::Checked(true));
    assert!(off(&t));
    // Suppressed from the list while checked: that is this configuration's cell (already
    // true), and the feature still follows its column.
    t.pick(id, InputValue::Checked(false));
    t.run(&crate::commands::SetSuppressed {
        element: t.ps,
        features: vec![t.ext],
        suppressed: true,
        label: "Suppress".into(),
    });
    assert_eq!(
        t.config().input(id).unwrap().params[0].values[0],
        CellValue::Bool(true)
    );
    assert!(!t.el().suppressed().contains(&t.ext));
    assert!(off(&t));
}

/// Renaming a column renames it wherever it is read; removing one leaves its parameter (and
/// anything else reading it) the value it shows.
/// + Output, twice: two plain outputs of one kind side by side (each a variable of its own).
#[test]
fn outputs_of_one_kind_are_added_again() {
    let mut t = T::new();
    let (id, _, _) = t.with_size();
    for name in ["bolt_size", "bolt_cap_radius"] {
        t.run(&ConfigureParameter {
            element: t.ps,
            input: id,
            target: ParamTarget::Free {
                kind: ColumnKind::Length,
            },
            name: Some(name.into()),
        });
    }
    let names: Vec<&str> = t.config().input(id).unwrap().params[1..]
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(names, ["bolt_size", "bolt_cap_radius"]);
}

#[test]
fn renaming_and_removing_columns() {
    let mut t = T::new();
    let (size, _, long) = t.with_size();
    t.pick(size, InputValue::Row(long));
    t.run(&RenameConfigName {
        element: t.ps,
        from: "length".into(),
        to: "depth".into(),
    });
    assert_eq!(t.extrude().depth_expr, "#depth");
    assert_eq!(t.config().input(size).unwrap().params[0].name, "depth");
    assert_eq!(t.extrude().depth, 50.0);
    let target = t.depth();
    t.run(&UnconfigureParameter {
        element: t.ps,
        target,
    });
    assert!(!t.extrude().depth_expr.contains('#'));
    assert_eq!(t.extrude().depth, 50.0);
    assert!(t.config().input(size).unwrap().params.is_empty());
}

/// A column's or input's name is a variable's: one a Variable or another column has is
/// refused.
#[test]
fn names_are_checked() {
    let mut t = T::new();
    let (size, ..) = t.with_size();
    let mut c = t.config().clone();
    c.inputs
        .push(ConfigInput::value("length", ValueKind::Length, 1.0));
    assert!(
        t.h.execute(
            &mut t.d,
            &EditConfiguration {
                element: t.ps,
                configuration: c,
                label: "Add input".into(),
            }
        )
        .is_err()
    );
    // A Variable named like a column.
    let var = FeatureId::new();
    t.d.element_mut(t.ps)
        .unwrap()
        .features_mut()
        .unwrap()
        .insert(
            0,
            Feature::new(
                var,
                "Variable 1",
                FeatureKind::Variable(VariableFeature {
                    name: "width".into(),
                    ..Default::default()
                }),
            ),
        );
    assert!(
        t.h.execute(
            &mut t.d,
            &ConfigureParameter {
                element: t.ps,
                input: size,
                target: ParamTarget::Free {
                    kind: ColumnKind::Length
                },
                name: Some("width".into()),
            }
        )
        .is_err()
    );
    // Without a name given, one is made that is free.
    assert_eq!(
        t.config().fresh_name("width", &taken_names(t.el())),
        "width_2"
    );
}

/// A document from the fork (a column with no name, its value written into its parameter)
/// is converted on load: the column is named after the parameter, which reads it, with the
/// value it had.
#[test]
fn the_forks_documents_are_converted() {
    let mut t = T::new();
    let mut size = ConfigInput::list("Size", &["Thin", "Thick"]);
    size.params.push(ConfiguredParam {
        target: t.depth(),
        values: vec![
            CellValue::Expr("10 mm".into()),
            CellValue::Expr("20 mm".into()),
        ],
        name: String::new(),
    });
    let InputKind::List { rows, .. } = &size.kind else {
        unreachable!()
    };
    let (id, thick) = (size.id, rows[1].id);
    let el = t.d.element_mut(t.ps).unwrap();
    el.configuration.inputs.push(size);
    el.configuration.active.set(id, InputValue::Row(thick));
    // The fork wrote the shown row's value into the field.
    if let Some(FeatureKind::Extrude(e)) = el.features_mut().map(|f| &mut f[0].kind) {
        e.depth = 20.0;
        e.depth_expr = "20 mm".into();
    }
    // Through RON, as a file is read.
    let text = ron::to_string(&t.d).unwrap();
    assert!(!text.contains("Extrude_1_Depth"));
    t.d = ron::from_str(&text).unwrap();
    refresh_copies(&mut t.d);
    crate::commands::refresh_studio(&mut t.d, t.ps);
    let p = &t.config().input(id).unwrap().params[0];
    assert_eq!(p.name, "Extrude_1_Depth");
    assert_eq!(t.extrude().depth_expr, "#Extrude_1_Depth");
    assert_eq!(t.extrude().depth, 20.0);
    // And it works from there on.
    let thin = match &t.config().input(id).unwrap().kind {
        InputKind::List { rows, .. } => rows[0].id,
        _ => unreachable!(),
    };
    t.pick(id, InputValue::Row(thin));
    assert_eq!(t.extrude().depth, 10.0);
}

/// An assembly instance in a configuration is a copy of the studio in its values; the copy
/// isn't made again when the studio only shows another configuration or its nodes move, and is
/// when its model changes.
#[test]
fn copies_follow_the_model_not_the_view() {
    let mut t = T::new();
    let (size, short, long) = t.with_size();
    let mut values = ConfigValues::default();
    values.set(size, InputValue::Row(long));
    let c = InstanceConfiguration {
        studio: t.ps,
        values: t.config().complete(&values),
    };
    let mut i = Instance::new(
        InstanceId::new(),
        InstanceSource::Part {
            element: t.ps,
            part: crate::ids::PartId::new(t.ext, 0),
        },
        Pose::default(),
    );
    i.configuration = Some(c.clone());
    t.run(&crate::assembly::commands::InsertInstance {
        element: t.asm,
        instance: i,
    });
    let copy = |t: &T| {
        let c =
            t.d.configured
                .iter()
                .find(|x| x.element.id == c.copy_id())
                .unwrap();
        (
            c.stamp,
            c.element.feature(t.ext).unwrap().extrude().unwrap().depth,
        )
    };
    let (stamp, depth) = copy(&t);
    assert_eq!(depth, 50.0);
    // Shown in Short, nodes moved: the same copy.
    t.pick(size, InputValue::Row(short));
    t.run(&MoveGraphNodes {
        element: t.ps,
        positions: vec![(t.ext, [10.0, 20.0])],
        inputs: Vec::new(),
        parts_node: None,
        instances: Vec::new(),
        mates: Vec::new(),
    });
    assert_eq!(copy(&t).0, stamp);
    // The table changed: made again.
    let mut cfg = t.config().clone();
    cfg.input_mut(size).unwrap().params[0].values[1] = CellValue::Expr("60 mm".into());
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: cfg,
        label: "Edit table".into(),
    });
    assert_ne!(copy(&t).0, stamp);
    assert_eq!(copy(&t).1, 60.0);
}

/// A sketch's dimension driven by a column or input follows the configuration (in the studio
/// and in a copy), and keeps its value when unwired.
#[test]
fn an_input_drives_a_sketch_dimension() {
    use cadrs_sketch::{Dimension, DimensionKind, Vec2};
    let mut t = T::new();
    let (size, short, long) = t.with_size();
    let sk = FeatureId::new();
    let mut g = cadrs_sketch::Sketch::default();
    let a = g.add_point(Vec2::ZERO);
    let b = g.add_point(Vec2::new(10.0, 0.0));
    let dim = g.dimensions.insert(Dimension {
        kind: DimensionKind::Horizontal { a, b },
        value: 10.0,
        offset: 5.0,
        along: 0.0,
        driven: false,
    });
    t.d.element_mut(t.ps)
        .unwrap()
        .features_mut()
        .unwrap()
        .insert(
            0,
            Feature::new(
                sk,
                "Sketch 1",
                FeatureKind::Sketch(crate::document::SketchFeature {
                    geometry: g,
                    ..Default::default()
                }),
            ),
        );
    let slots = |t: &T| dimension_slots(t.el().feature(sk).unwrap());
    assert_eq!(slots(&t)[0].label, "D1");
    assert!(!slots(&t)[0].is_driven());
    t.run(&ConnectDimension {
        element: t.ps,
        feature: sk,
        dimension: dim,
        expr: "#length".into(),
    });
    let s = slots(&t);
    assert!(s[0].is_driven());
    assert_eq!(s[0].value, 30.0);
    t.pick(size, InputValue::Row(long));
    assert_eq!(slots(&t)[0].value, 50.0);
    let mut values = ConfigValues::default();
    values.set(size, InputValue::Row(short));
    let copy = generate(t.el(), &values, ElementId::new(), &t.d.units);
    let FeatureKind::Sketch(cs) = &copy.feature(sk).unwrap().kind else {
        panic!()
    };
    assert_eq!(cs.geometry.dimensions[dim].value, 30.0);
    t.run(&DisconnectDimension {
        element: t.ps,
        feature: sk,
        dimension: dim,
    });
    let s = slots(&t);
    assert!(!s[0].is_driven());
    assert_eq!(s[0].value, 50.0);
}

/// Every command undoes and redoes to the same document.
#[test]
fn undo_and_redo() {
    let mut t = T::new();
    let (size, _, long) = t.with_size();
    let before = t.d.clone();
    t.pick(size, InputValue::Row(long));
    t.run(&RenameConfigName {
        element: t.ps,
        from: "length".into(),
        to: "depth".into(),
    });
    let after = t.d.clone();
    t.h.undo(&mut t.d);
    t.h.undo(&mut t.d);
    assert_eq!(t.d.element(t.ps), before.element(t.ps));
    t.h.redo(&mut t.d);
    t.h.redo(&mut t.d);
    assert_eq!(t.d.element(t.ps), after.element(t.ps));
}

/// Saved and read back as it was; a document without a configuration reads as before.
#[test]
fn saved_and_loaded() {
    let mut t = T::new();
    t.with_size();
    let text = ron::to_string(&t.d).unwrap();
    let back: Document = ron::from_str(&text).unwrap();
    assert_eq!(back.element(t.ps).unwrap().configuration, *t.config());
    let plain = Document::new("Plain");
    let text = ron::to_string(&plain).unwrap();
    assert!(!text.contains("configuration"));
    let back: Document = ron::from_str(&text).unwrap();
    assert!(back.elements[0].configuration.is_empty());
}

/// Removing an input bakes what read it, except where a Variable of the same name still
/// defines it: the features below that Variable keep reading it (they would otherwise lose the
/// link without a word, the extrude's depth frozen as "24 mm").
#[test]
fn a_removed_input_leaves_a_variable_of_its_name_its_readers() {
    let mut t = T::new();
    let len = ConfigInput::value("len", ValueKind::Length, 12.0);
    let mut c = t.config().clone();
    c.inputs.push(len);
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Add input".into(),
    });
    t.run(&ConnectParameter {
        element: t.ps,
        feature: t.ext,
        slot: "Depth".into(),
        expr: "#len * 2".into(),
    });
    assert_eq!(t.extrude().depth, 24.0);
    // A Variable #len at the top of the list (as an older document, or the UI's New variable
    // while the input was there, can have).
    t.d.element_mut(t.ps)
        .unwrap()
        .features_mut()
        .unwrap()
        .insert(
            0,
            Feature::new(
                FeatureId::new(),
                "#len",
                FeatureKind::Variable(VariableFeature::length("len", "5 mm")),
            ),
        );
    let mut c = t.config().clone();
    c.inputs.clear();
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Remove input".into(),
    });
    assert_eq!(t.extrude().depth_expr, "#len * 2");
    assert_eq!(t.extrude().depth, 10.0);
    assert!(crate::variables::check(&t.el().active_features(), &t.d.units).is_empty());

    // Without the Variable, the input's removal bakes the value it showed.
    let mut t = T::new();
    let len = ConfigInput::value("len", ValueKind::Length, 12.0);
    let mut c = t.config().clone();
    c.inputs.push(len);
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Add input".into(),
    });
    t.run(&ConnectParameter {
        element: t.ps,
        feature: t.ext,
        slot: "Depth".into(),
        expr: "#len * 2".into(),
    });
    let mut c = t.config().clone();
    c.inputs.clear();
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Remove input".into(),
    });
    assert!(!t.extrude().depth_expr.contains('#'));
    assert_eq!(t.extrude().depth, 24.0);
}

/// A Checkbox's own `#name` removed: what read it keeps the value it showed, the Checkbox keeps
/// its columns, a save keeps the removal, and giving the variable back makes `#name` again.
#[test]
fn a_checkboxs_variable_is_removed_and_given_back() {
    let mut t = T::new();
    let mut c = t.config().clone();
    let tall = ConfigInput::checkbox("tall", true);
    let id = tall.id;
    c.inputs.push(tall);
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Add input".into(),
    });
    t.run(&ConnectParameter {
        element: t.ps,
        feature: t.ext,
        slot: "Depth".into(),
        expr: "10 mm + #tall * 5 mm".into(),
    });
    assert_eq!(t.extrude().depth, 15.0);
    t.run(&ConfigureParameter {
        element: t.ps,
        input: id,
        target: ParamTarget::Suppressed { feature: t.ext },
        name: None,
    });

    let mut c = t.config().clone();
    c.input_mut(id).unwrap().no_variable = true;
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Remove variable".into(),
    });
    assert!(!t.config().input(id).unwrap().defines_variable());
    assert!(!t.config().names().contains(&"tall".to_string()));
    assert_eq!(t.config().input(id).unwrap().params.len(), 1);
    assert!(!t.extrude().depth_expr.contains("#tall"));
    assert_eq!(t.extrude().depth, 15.0);
    assert!(crate::variables::check(&t.el().active_features(), &t.d.units).is_empty());

    let json = serde_json::to_string(t.config()).unwrap();
    let back: Configuration = serde_json::from_str(&json).unwrap();
    assert!(back.input(id).unwrap().no_variable);

    let mut c = t.config().clone();
    c.input_mut(id).unwrap().no_variable = false;
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Give variable back".into(),
    });
    assert!(t.config().names().contains(&"tall".to_string()));
}

/// #850: a Length input "len" limited to 100–400 mm: a value outside the range is refused and
/// the configuration shown doesn't change; limits that make no sense are refused, and limits
/// the value shown or the default fall outside bring them to the nearest value they allow.
#[test]
fn a_value_outside_its_limits_leaves_the_configuration_unchanged() {
    let mut t = T::new();
    let len = ConfigInput::value("len", ValueKind::Length, 200.0);
    let id = len.id;
    let mut c = t.config().clone();
    c.inputs.push(len);
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Add input".into(),
    });
    t.run(&ConnectParameter {
        element: t.ps,
        feature: t.ext,
        slot: "Depth".into(),
        expr: "#len".into(),
    });
    let limit = |t: &mut T, min: Option<f64>, max: Option<f64>, allowed: Vec<f64>| {
        let mut c = t.config().clone();
        let InputKind::Value {
            min: lo,
            max: hi,
            allowed: a,
            ..
        } = &mut c.input_mut(id).unwrap().kind
        else {
            unreachable!()
        };
        (*lo, *hi, *a) = (min, max, allowed);
        t.h.execute(
            &mut t.d,
            &EditConfiguration {
                element: t.ps,
                configuration: c,
                label: "Limits".into(),
            },
        )
    };
    limit(&mut t, Some(100.0), Some(400.0), Vec::new()).unwrap();
    t.pick(id, InputValue::Number(300.0));
    assert_eq!(t.extrude().depth, 300.0);
    let set = |t: &mut T, x: f64| {
        let mut values = ConfigValues::default();
        values.set(id, InputValue::Number(x));
        t.h.execute(
            &mut t.d,
            &SetActiveConfiguration {
                element: t.ps,
                values,
            },
        )
    };
    let err = set(&mut t, 450.0).unwrap_err().to_string();
    assert!(
        err.contains("len: 450 mm is above its maximum, 400 mm"),
        "{err}"
    );
    let err = set(&mut t, 99.0).unwrap_err().to_string();
    assert!(err.contains("below its minimum, 100 mm"), "{err}");
    // Refused: nothing changed (the value shown, the depth).
    assert_eq!(t.config().active.get(id), Some(&InputValue::Number(300.0)));
    assert_eq!(t.extrude().depth, 300.0);
    // The ends are included, and a value that converts back within round-off is too.
    set(&mut t, 400.0).unwrap();
    set(&mut t, 100.0 * (1.0 + 1e-12)).unwrap();
    // Allowed values: only those (compared as numbers: 25.4 mm is "1 in").
    limit(
        &mut t,
        Some(100.0),
        Some(400.0),
        vec![100.0, 200.0, 254.0, 400.0],
    )
    .unwrap();
    set(&mut t, 254.0).unwrap();
    let err = set(&mut t, 250.0).unwrap_err().to_string();
    assert!(
        err.contains("not one of its allowed values (100 mm, 200 mm, 254 mm, 400 mm)"),
        "{err}"
    );
    // Limits that make no sense are refused: the wrong way round, an allowed value outside
    // the range, one listed twice.
    assert!(limit(&mut t, Some(400.0), Some(100.0), Vec::new()).is_err());
    assert!(limit(&mut t, None, Some(400.0), vec![500.0]).is_err());
    assert!(limit(&mut t, None, None, vec![200.0, 200.0]).is_err());
    // Limits the value shown (254 mm) and the default (200 mm) are outside bring them in:
    // the nearest they may take.
    limit(&mut t, Some(100.0), Some(220.0), Vec::new()).unwrap();
    assert_eq!(t.config().active.get(id), Some(&InputValue::Number(220.0)));
    assert_eq!(t.extrude().depth, 220.0);
    // (220 mm is nearer 150 mm than 300 mm.)
    limit(&mut t, None, None, vec![150.0, 300.0]).unwrap();
    assert_eq!(t.config().active.get(id), Some(&InputValue::Number(150.0)));
    let InputKind::Value { default, .. } = t.config().input(id).unwrap().kind else {
        unreachable!()
    };
    assert_eq!(default, 150.0);
    // One undo step each: back to 100–220 mm, the value shown 220 mm.
    t.h.undo(&mut t.d);
    assert_eq!(t.config().active.get(id), Some(&InputValue::Number(220.0)));
    // An unlimited input takes anything again.
    limit(&mut t, None, None, Vec::new()).unwrap();
    set(&mut t, 450.0).unwrap();
}

/// #850: limits in other kinds and with zero or negative ends; messages in the document's
/// units.
#[test]
fn limits_of_angles_numbers_and_negative_ranges() {
    let mut angle = ConfigInput::value("tilt", ValueKind::Angle, 0.0);
    if let InputKind::Value { min, max, .. } = &mut angle.kind {
        (*min, *max) = (Some(-45.0), Some(0.0));
    }
    assert!(angle.check_number(-45.0).is_ok());
    assert!(angle.check_number(0.0).is_ok());
    let err = angle.check_number(-46.0).unwrap_err();
    assert_eq!(err, "tilt: -46 deg is below its minimum, -45 deg");
    assert_eq!(angle.fit(10.0), 0.0);
    let mut count = ConfigInput::value("teeth", ValueKind::Number, 12.0);
    if let InputKind::Value { allowed, .. } = &mut count.kind {
        *allowed = vec![12.0, 2.5, 40.0];
    }
    assert!(count.check_number(2.5).is_ok());
    assert_eq!(
        count.check_number(3.0).unwrap_err(),
        "teeth: 3 is not one of its allowed values (12, 2.5, 40)"
    );
    assert_eq!(count.fit(3.0), 2.5);
    // A length named in the document's units.
    let mut len = ConfigInput::value("len", ValueKind::Length, 100.0);
    if let InputKind::Value { max, .. } = &mut len.kind {
        *max = Some(254.0);
    }
    let inch = cadrs_sketch::units::Units::new(cadrs_sketch::units::LengthUnit::Inch, 3);
    let err = len.check_number_in(304.8, Some(&inch)).unwrap_err();
    assert!(err.contains("12 in is above its maximum, 10 in"), "{err}");
    // A limit typed as it is shown is that limit: 150 mm reads "5.90551 in", which converts
    // back to 149.99995 mm, a hair under it, and isn't refused against it.
    let inch5 = cadrs_sketch::units::Units::new(cadrs_sketch::units::LengthUnit::Inch, 5);
    if let InputKind::Value { min, max, .. } = &mut len.kind {
        (*min, *max) = (Some(150.0), None);
    }
    let shown = inch5.with_unit(150.0, Quantity::Length);
    let typed = inch5.eval(&shown, Quantity::Length).unwrap();
    assert!(
        typed < 150.0 && len.check_number(typed).is_err(),
        "{shown} {typed}"
    );
    assert!(len.check_number_in(typed, Some(&inch5)).is_ok());
    assert_eq!(len.snap_to_limit(typed, &inch5), 150.0);
    // An angle the same way: a third of 100 deg reads "33.33333 deg".
    let mut third = ConfigInput::value("a", ValueKind::Angle, 50.0);
    if let InputKind::Value { min, .. } = &mut third.kind {
        *min = Some(100.0 / 3.0);
    }
    let shown = inch5.with_unit(100.0 / 3.0, Quantity::Angle);
    let typed = inch5.eval(&shown, Quantity::Angle).unwrap();
    assert!(third.check_number(typed).is_err(), "{shown} {typed}");
    assert!(third.check_number_in(typed, Some(&inch5)).is_ok());
    // Limit problems are named in the document's units too.
    let mut bad = ConfigInput::value("len", ValueKind::Length, 100.0);
    if let InputKind::Value { max, allowed, .. } = &mut bad.kind {
        (*max, *allowed) = (Some(254.0), vec![100.0, 304.8]);
    }
    let c = Configuration {
        inputs: vec![bad],
        ..Default::default()
    };
    let p = c.problem_in(Some(&inch)).unwrap();
    assert_eq!(
        p,
        "len: the allowed value 12 in is above its maximum, 10 in"
    );
}

/// #850: old documents (no limits) load, and an input without limits saves none.
#[test]
fn limits_are_optional_in_saved_documents() {
    // Saved without limits, it has no limit fields: what a document from before them reads.
    let saved = ron::to_string(&ConfigInput::value("len", ValueKind::Length, 5.0)).unwrap();
    assert!(
        !saved.contains("min") && !saved.contains("max") && !saved.contains("allowed"),
        "{saved}"
    );
    let input: ConfigInput = ron::from_str(&saved).unwrap();
    let InputKind::Value {
        min, max, allowed, ..
    } = &input.kind
    else {
        unreachable!()
    };
    assert_eq!((min, max, allowed.len()), (&None, &None, 0));
    // With them, they come back.
    let mut limited = input.clone();
    if let InputKind::Value { min, allowed, .. } = &mut limited.kind {
        (*min, *allowed) = (Some(1.0), vec![5.0, 8.0]);
    }
    let back: ConfigInput = ron::from_str(&ron::to_string(&limited).unwrap()).unwrap();
    assert_eq!(back, limited);
}

/// #850: a new input's default outside its own limits is refused, not moved (only limits
/// changed on an input already there move its default).
#[test]
fn a_new_inputs_default_outside_its_limits_is_refused() {
    let mut t = T::new();
    let mut len = ConfigInput::value("len", ValueKind::Length, 50.0);
    if let InputKind::Value { min, .. } = &mut len.kind {
        *min = Some(100.0);
    }
    let mut c = t.config().clone();
    c.inputs.push(len);
    let err =
        t.h.execute(
            &mut t.d,
            &EditConfiguration {
                element: t.ps,
                configuration: c,
                label: "Add input".into(),
            },
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("(the default)"), "{err}");
}

/// #850: an assembly instance's configuration is held to the same limits.
#[test]
fn an_instances_configuration_is_held_to_the_limits() {
    let mut t = T::new();
    let mut len = ConfigInput::value("len", ValueKind::Length, 200.0);
    if let InputKind::Value { min, max, .. } = &mut len.kind {
        (*min, *max) = (Some(100.0), Some(400.0));
    }
    let id = len.id;
    let mut c = t.config().clone();
    c.inputs.push(len);
    t.run(&EditConfiguration {
        element: t.ps,
        configuration: c,
        label: "Add input".into(),
    });
    let input = t.config().input(id).unwrap().clone();
    // A value stored before the limits (an instance's, a parent table's) resolves to the
    // nearest it may take, not the default.
    assert_eq!(
        input.resolve_value(Some(&InputValue::Number(500.0))),
        Resolved::Number(400.0)
    );
    // An instance of the studio in the assembly: set to 300 mm, then refused 500 mm (the
    // instance keeps 300 mm).
    let inst = InstanceId::new();
    let source = InstanceSource::Part {
        element: t.ps,
        part: crate::ids::PartId::new(t.ext, 0),
    };
    t.run(&crate::assembly::commands::InsertInstance {
        element: t.asm,
        instance: Instance::new(inst, source, Pose::IDENTITY),
    });
    let set = |t: &mut T, x: f64| {
        let mut values = ConfigValues::default();
        values.set(id, InputValue::Number(x));
        t.h.execute(
            &mut t.d,
            &SetInstanceConfiguration {
                assembly: t.asm,
                instances: vec![inst],
                values: Some(values),
            },
        )
    };
    set(&mut t, 300.0).unwrap();
    // Inserted with an out-of-range value: refused.
    let mut values = ConfigValues::default();
    values.set(id, InputValue::Number(500.0));
    let mut bad = Instance::new(InstanceId::new(), source, Pose::IDENTITY);
    bad.configuration = Some(InstanceConfiguration {
        studio: t.ps,
        values,
    });
    let err =
        t.h.execute(
            &mut t.d,
            &crate::assembly::commands::InsertInstance {
                element: t.asm,
                instance: bad,
            },
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("above its maximum"), "{err}");
    let err = set(&mut t, 500.0).unwrap_err().to_string();
    assert!(err.contains("500 mm is above its maximum, 400 mm"), "{err}");
    let held =
        t.d.element(t.asm)
            .unwrap()
            .assembly
            .instance(inst)
            .unwrap()
            .configuration
            .as_ref()
            .and_then(|c| c.values.get(id).cloned());
    assert_eq!(held, Some(InputValue::Number(300.0)));
}
