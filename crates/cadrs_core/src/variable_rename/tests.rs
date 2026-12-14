//! Renaming a variable rewrites its uses: down a Part Studio's list, and from a Variable
//! Studio across the tabs, the studios inserting it and the configuration cells.

use super::*;
use crate::command::History;
use crate::commands::{AddElement, NewElementKind};
use crate::configuration::{
    CellValue, ConfigInput, ConfigureParameter, EditConfiguration, ParamTarget,
};
use crate::document::ExtrudeFeature;
use crate::variable_studio::{InsertedTable, SetVariableStudio, StudioVariable, VariableStudio};
use crate::variables::VariableFeature;

struct T {
    d: Document,
    h: History,
    /// Two Part Studios.
    ps: ElementId,
    ps2: ElementId,
}

impl T {
    fn new() -> Self {
        let mut t = Self {
            d: Document::new("Rename"),
            h: History::default(),
            ps: ElementId::new(),
            ps2: ElementId::new(),
        };
        t.ps = t.d.elements[0].id;
        t.ps2 = t.add(NewElementKind::PartStudio, "Part Studio 2");
        t
    }

    fn run(&mut self, c: &dyn Command) -> Result<(), CommandError> {
        self.h.execute(&mut self.d, c).map(|_| ())
    }

    fn add(&mut self, kind: NewElementKind, name: &str) -> ElementId {
        let id = ElementId::new();
        self.run(&AddElement {
            id,
            kind,
            name: Some(name.into()),
            after: None,
        })
        .unwrap();
        id
    }

    /// Appends a feature to a Part Studio's list (no command: [`T::settle`] evaluates it).
    fn push(&mut self, el: ElementId, f: Feature) -> FeatureId {
        let id = f.id;
        self.d
            .element_mut(el)
            .unwrap()
            .features_mut()
            .unwrap()
            .push(f);
        id
    }

    /// Evaluates a Part Studio's expressions as a command would have.
    fn settle(&mut self, el: ElementId) {
        crate::commands::refresh_studio(&mut self.d, el);
    }

    fn variable(&mut self, el: ElementId, name: &str, expr: &str) -> FeatureId {
        let v = VariableFeature::length(name, expr);
        self.push(
            el,
            Feature::new(
                FeatureId::new(),
                format!("#{name}"),
                FeatureKind::Variable(v),
            ),
        )
    }

    fn extrude(&mut self, el: ElementId, depth: &str) -> FeatureId {
        let e = ExtrudeFeature {
            depth_expr: depth.into(),
            ..ExtrudeFeature::default()
        };
        self.push(
            el,
            Feature::new(FeatureId::new(), "Extrude", FeatureKind::Extrude(e)),
        )
    }

    fn studio(&mut self, name: &str, rows: &[(&str, &str)]) -> (ElementId, Vec<Uuid>) {
        let id = self.add(NewElementKind::VariableStudio, name);
        let mut s = VariableStudio::default();
        for (n, e) in rows {
            s.variables
                .push(StudioVariable::new(VariableFeature::length(n, e)));
        }
        let rows = s.variables.iter().map(|r| r.id).collect();
        let set = SetVariableStudio::new(&self.d, id, s, "Edit Variable Studio");
        self.run(&set).unwrap();
        (id, rows)
    }

    fn rows(&self, id: ElementId) -> Vec<(String, String)> {
        studio_of(self.d.element(id).unwrap())
            .unwrap()
            .variables
            .iter()
            .map(|r| (r.var.name.clone(), r.var.expr.clone()))
            .collect()
    }

    fn feature(&self, el: ElementId, f: FeatureId) -> &Feature {
        self.d.element(el).unwrap().feature(f).unwrap()
    }

    fn depth(&self, el: ElementId, f: FeatureId) -> (String, f64) {
        let e = self.feature(el, f).extrude().unwrap();
        (e.depth_expr.clone(), e.depth)
    }

    fn var(&self, el: ElementId, f: FeatureId) -> &VariableFeature {
        match &self.feature(el, f).kind {
            FeatureKind::Variable(v) => v,
            _ => panic!("not a Variable"),
        }
    }

    fn rename_feature(
        &mut self,
        el: ElementId,
        f: FeatureId,
        from: &str,
        to: &str,
    ) -> Result<(), CommandError> {
        self.run(&RenameVariable {
            target: VariableTarget::Feature {
                element: el,
                feature: f,
            },
            from: from.into(),
            to: to.into(),
        })
    }

    fn rename_row(
        &mut self,
        el: ElementId,
        row: Uuid,
        from: &str,
        to: &str,
    ) -> Result<(), CommandError> {
        self.run(&RenameVariable {
            target: VariableTarget::StudioRow { element: el, row },
            from: from.into(),
            to: to.into(),
        })
    }
}

/// A Variable feature's rename reaches the features below it, down to (and into) the next
/// Variable of the same name; the ones above it, and below that one, keep the name.
#[test]
fn a_variable_feature_rename_rewrites_the_uses_below_it() {
    let mut t = T::new();
    let ps = t.ps;
    let above = t.extrude(ps, "#wall");
    let wall = t.variable(ps, "wall", "5 mm");
    let twice = t.extrude(ps, "#wall * 2");
    let again = t.variable(ps, "wall", "#wall + 1 mm");
    let below = t.extrude(ps, "#wall");
    t.settle(ps);
    t.rename_feature(ps, wall, "wall", "wall_thickness")
        .unwrap();
    assert_eq!(t.var(ps, wall).name, "wall_thickness");
    assert_eq!(t.feature(ps, wall).name, "#wall_thickness");
    assert_eq!(t.depth(ps, twice), ("#wall_thickness * 2".into(), 10.0));
    assert_eq!(t.var(ps, again).expr, "#wall_thickness + 1 mm");
    assert_eq!(t.var(ps, again).value, 6.0);
    // Below the second #wall: still that one.
    assert_eq!(t.depth(ps, below), ("#wall".into(), 6.0));
    // Above: it never read this Variable.
    assert_eq!(t.depth(ps, above).0, "#wall");
    // One undo step puts it all back.
    assert_eq!(
        t.h.undo(&mut t.d).as_deref(),
        Some("Rename #wall to #wall_thickness")
    );
    assert_eq!(t.var(ps, wall).name, "wall");
    assert_eq!(t.depth(ps, twice), ("#wall * 2".into(), 10.0));
    assert_eq!(t.var(ps, again).expr, "#wall + 1 mm");
}

/// A name the Part Studio already has, or one that isn't a name, is refused and nothing
/// changes.
#[test]
fn a_taken_or_bad_name_is_refused() {
    let mut t = T::new();
    let ps = t.ps;
    let wall = t.variable(ps, "wall", "5 mm");
    t.variable(ps, "depth", "10 mm");
    let uses = t.extrude(ps, "#wall");
    let before = t.d.element(ps).unwrap().features().to_vec();
    let undo = t.h.undo_len();
    for (to, why) in [
        ("depth", "#depth is already a variable"),
        ("2wide", "a name is letters"),
        ("wall", "already has that name"),
    ] {
        let e = t
            .rename_feature(ps, wall, "wall", to)
            .unwrap_err()
            .to_string();
        assert!(e.contains(why), "{to}: {e}");
    }
    // A stale name (the dialog's, after an undo elsewhere) is refused too.
    assert!(t.rename_feature(ps, wall, "height", "h").is_err());
    assert_eq!(t.d.element(ps).unwrap().features(), before.as_slice());
    assert_eq!(t.h.undo_len(), undo);
    assert_eq!(t.depth(ps, uses).0, "#wall");
}

/// A Variable Studio row's rename reaches its own rows, both Part Studios, and a configuration
/// cell, in one undo step; the values stay as they were.
#[test]
fn a_studio_rename_rewrites_rows_tabs_and_configuration_cells() {
    let mut t = T::new();
    let (ps, ps2) = (t.ps, t.ps2);
    let e1 = t.extrude(ps, "#wall");
    let e2 = t.extrude(ps2, "#wall + 1 mm");
    let (s, rows) = t.studio("Dimensions", &[("wall", "5 mm"), ("outer", "#wall * 3")]);
    // A List whose column configures Part Studio 2's depth, a cell naming #wall.
    let size = ConfigInput::list("Size", &["Short", "Long"]);
    let input = size.id;
    let mut c = t.d.element(ps2).unwrap().configuration.clone();
    c.inputs.push(size);
    t.run(&EditConfiguration {
        element: ps2,
        configuration: c,
        label: "Add input".into(),
    })
    .unwrap();
    t.run(&ConfigureParameter {
        element: ps2,
        input,
        target: ParamTarget::Field {
            feature: e2,
            label: "Depth".into(),
            occurrence: 0,
        },
        name: Some("length".into()),
    })
    .unwrap();
    let mut c = t.d.element(ps2).unwrap().configuration.clone();
    c.input_mut(input).unwrap().params[0].values = vec![
        CellValue::Expr("#wall + 1 mm".into()),
        CellValue::Expr("#wall * 2".into()),
    ];
    t.run(&EditConfiguration {
        element: ps2,
        configuration: c,
        label: "Edit table".into(),
    })
    .unwrap();
    assert_eq!(t.depth(ps, e1), ("#wall".into(), 5.0));
    assert_eq!(t.depth(ps2, e2), ("#length".into(), 6.0));

    t.rename_row(s, rows[0], "wall", "wall_thickness").unwrap();
    assert_eq!(
        t.rows(s),
        [
            ("wall_thickness".into(), "5 mm".into()),
            ("outer".into(), "#wall_thickness * 3".into())
        ]
    );
    assert_eq!(t.depth(ps, e1), ("#wall_thickness".into(), 5.0));
    assert_eq!(t.depth(ps2, e2), ("#length".into(), 6.0));
    let cells = |t: &T| {
        t.d.element(ps2)
            .unwrap()
            .configuration
            .input(input)
            .unwrap()
            .params[0]
            .values
            .clone()
    };
    assert_eq!(
        cells(&t),
        [
            CellValue::Expr("#wall_thickness + 1 mm".into()),
            CellValue::Expr("#wall_thickness * 2".into())
        ]
    );
    // The tabs see the new name only.
    let names: Vec<String> =
        t.d.element(ps)
            .unwrap()
            .studio_variables
            .iter()
            .map(|v| v.name.clone())
            .collect();
    assert_eq!(names, ["wall_thickness", "outer"]);
    assert!(
        crate::variables::check(&t.d.element(ps).unwrap().active_features(), &t.d.units).is_empty()
    );

    assert_eq!(
        t.h.undo(&mut t.d).as_deref(),
        Some("Rename #wall to #wall_thickness")
    );
    assert_eq!(t.rows(s)[1].1, "#wall * 3");
    assert_eq!(t.depth(ps, e1).0, "#wall");
    assert_eq!(cells(&t)[1], CellValue::Expr("#wall * 2".into()));
}

/// A tab with a Variable of the old name reads the studio's only above it; a studio that
/// inserts the renamed one live follows it (its picked names and its rows).
#[test]
fn a_studio_rename_follows_shadowing_and_inserted_tables() {
    let mut t = T::new();
    let ps = t.ps;
    let above = t.extrude(ps, "#wall");
    let local = t.variable(ps, "wall", "#wall + 2 mm");
    let below = t.extrude(ps, "#wall");
    let (s, rows) = t.studio("Dimensions", &[("wall", "5 mm")]);
    let (outer, _) = t.studio("Outer", &[("outer", "#wall * 3")]);
    let mut st = studio_of(t.d.element(outer).unwrap()).unwrap().clone();
    st.inserted
        .push(InsertedTable::live(s, "Dimensions", vec!["wall".into()]));
    let set = SetVariableStudio::new(&t.d, outer, st, "Insert");
    t.run(&set).unwrap();
    assert_eq!(t.depth(ps, below), ("#wall".into(), 7.0));

    t.rename_row(s, rows[0], "wall", "wall_thickness").unwrap();
    assert_eq!(t.depth(ps, above).0, "#wall_thickness");
    assert_eq!(t.var(ps, local).expr, "#wall_thickness + 2 mm");
    assert_eq!(t.depth(ps, below), ("#wall".into(), 7.0));
    let st = studio_of(t.d.element(outer).unwrap()).unwrap();
    assert_eq!(st.inserted[0].only, ["wall_thickness"]);
    assert_eq!(t.rows(outer)[0].1, "#wall_thickness * 3");
    let eval = vs::evaluate(&t.d, outer).unwrap();
    assert_eq!(eval.inserted[0].error, None);
    assert_eq!(eval.table.row(st.variables[0].id).unwrap().error, None);
}

/// A studio row can't take a name another studio has, or one a tab it reaches already
/// defines or names (those uses would read the other one).
#[test]
fn a_studio_rename_refuses_names_in_use() {
    let mut t = T::new();
    let (ps, ps2) = (t.ps, t.ps2);
    t.extrude(ps, "#wall");
    t.extrude(ps2, "#thick");
    let (s, rows) = t.studio("Dimensions", &[("wall", "5 mm"), ("depth", "1 mm")]);
    t.studio("Other", &[("height", "2 mm")]);
    let undo = t.h.undo_len();
    for (to, why) in [
        ("depth", "#depth is already a variable in Dimensions"),
        ("height", "#height is already a variable in Other"),
    ] {
        let e = t
            .rename_row(s, rows[0], "wall", to)
            .unwrap_err()
            .to_string();
        assert!(e.contains(why), "{to}: {e}");
    }
    // Part Studio 1 reads #wall and has a Variable #grip: its uses would read that one.
    t.variable(ps, "grip", "1 mm");
    let e = t
        .rename_row(s, rows[0], "wall", "grip")
        .unwrap_err()
        .to_string();
    assert!(e.contains("#grip is already used in Part Studio 1"), "{e}");
    assert_eq!(t.h.undo_len(), undo);
    assert_eq!(t.rows(s)[0].0, "wall");
    // Part Studio 2 doesn't read #wall: its own (undefined) #thick is no matter.
    t.rename_row(s, rows[0], "wall", "thick").unwrap();
    assert_eq!(t.rows(s)[0].0, "thick");
}

/// A row repeating a name above it (in error: it defines nothing) is renamed alone: the uses
/// keep reading the row that defines the name.
#[test]
fn a_repeated_row_is_renamed_alone() {
    let mut t = T::new();
    let ps = t.ps;
    let e1 = t.extrude(ps, "#wall");
    let (s, rows) = t.studio(
        "Dimensions",
        &[("wall", "5 mm"), ("wall", "9 mm"), ("outer", "#wall * 2")],
    );
    t.rename_row(s, rows[1], "wall", "wall2").unwrap();
    assert_eq!(
        t.rows(s),
        [
            ("wall".into(), "5 mm".into()),
            ("wall2".into(), "9 mm".into()),
            ("outer".into(), "#wall * 2".into())
        ]
    );
    assert_eq!(t.depth(ps, e1), ("#wall".into(), 5.0));
}

/// A studio inserting the renamed one live and redefining its name: its redefining row reads
/// the renamed variable (and is rewritten), and the tabs that read its own row keep it.
#[test]
fn an_inserting_studio_that_redefines_the_name() {
    let mut t = T::new();
    let ps = t.ps;
    let e1 = t.extrude(ps, "#wall");
    let (a, rows) = t.studio("A", &[("wall", "5 mm")]);
    let (b, _) = t.studio("B", &[("wall", "#wall + 2 mm"), ("deep", "#wall * 2")]);
    let mut st = studio_of(t.d.element(b).unwrap()).unwrap().clone();
    st.inserted.push(InsertedTable::live(a, "A", Vec::new()));
    let set = SetVariableStudio::new(&t.d, b, st, "Insert");
    t.run(&set).unwrap();
    // Part Studio 1 reads B's #wall (the later studio), 7 mm.
    assert_eq!(t.depth(ps, e1), ("#wall".into(), 7.0));
    t.rename_row(a, rows[0], "wall", "base").unwrap();
    assert_eq!(
        t.rows(b),
        [
            ("wall".into(), "#base + 2 mm".into()),
            ("deep".into(), "#wall * 2".into())
        ]
    );
    let eval = vs::evaluate(&t.d, b).unwrap();
    assert!(
        eval.table.rows.iter().all(|r| r.error.is_none()),
        "{eval:?}"
    );
    assert_eq!(t.depth(ps, e1), ("#wall".into(), 7.0));
}

/// A feature rename can't take a name the features it reaches already name (they would read
/// it instead of whatever they meant).
#[test]
fn a_feature_rename_refuses_a_name_used_below() {
    let mut t = T::new();
    let ps = t.ps;
    let wall = t.variable(ps, "wall", "5 mm");
    t.extrude(ps, "#wall + #gap");
    t.settle(ps);
    let e = t
        .rename_feature(ps, wall, "wall", "gap")
        .unwrap_err()
        .to_string();
    assert!(e.contains("#gap is already used below #wall"), "{e}");
}

/// A studio inserting another and redefining one of its names: renaming its own row leaves
/// that row (and the rows above it) reading the inserted variable.
#[test]
fn renaming_a_row_that_redefines_an_inserted_name() {
    let mut t = T::new();
    let ps = t.ps;
    let e1 = t.extrude(ps, "#wall");
    let (a, _) = t.studio("A", &[("wall", "5 mm")]);
    let (b, rows) = t.studio(
        "B",
        &[
            ("half", "#wall / 2"),
            ("wall", "#wall + 2 mm"),
            ("deep", "#wall * 2"),
        ],
    );
    let mut st = studio_of(t.d.element(b).unwrap()).unwrap().clone();
    st.inserted.push(InsertedTable::live(a, "A", Vec::new()));
    let set = SetVariableStudio::new(&t.d, b, st, "Insert");
    t.run(&set).unwrap();
    assert_eq!(t.depth(ps, e1), ("#wall".into(), 7.0));
    t.rename_row(b, rows[1], "wall", "wall2").unwrap();
    assert_eq!(
        t.rows(b),
        [
            ("half".into(), "#wall / 2".into()),
            ("wall2".into(), "#wall + 2 mm".into()),
            ("deep".into(), "#wall2 * 2".into())
        ]
    );
    let eval = vs::evaluate(&t.d, b).unwrap();
    assert!(
        eval.table.rows.iter().all(|r| r.error.is_none()),
        "{eval:?}"
    );
    // Part Studio 1 read B's #wall: it now reads #wall2, still 7 mm.
    assert_eq!(t.depth(ps, e1), ("#wall2".into(), 7.0));
}

/// Three levels: C picks #wall from B, which inserts A and redefines #wall. Renaming A's #wall
/// rewrites B's redefining row only; C keeps reading B's.
#[test]
fn a_rename_follows_the_variable_not_the_inserts() {
    let mut t = T::new();
    let (a, rows) = t.studio("A", &[("wall", "5 mm")]);
    let (b, _) = t.studio("B", &[("wall", "#wall + 2 mm")]);
    let (c, _) = t.studio("C", &[("deep", "#wall * 2")]);
    let mut st = studio_of(t.d.element(b).unwrap()).unwrap().clone();
    st.inserted.push(InsertedTable::live(a, "A", Vec::new()));
    let set = SetVariableStudio::new(&t.d, b, st, "Insert A");
    t.run(&set).unwrap();
    let mut st = studio_of(t.d.element(c).unwrap()).unwrap().clone();
    st.inserted
        .push(InsertedTable::live(b, "B", vec!["wall".into()]));
    let set = SetVariableStudio::new(&t.d, c, st, "Insert B");
    t.run(&set).unwrap();
    t.rename_row(a, rows[0], "wall", "base").unwrap();
    assert_eq!(t.rows(b)[0].1, "#base + 2 mm");
    let st = studio_of(t.d.element(c).unwrap()).unwrap();
    assert_eq!(st.inserted[0].only, ["wall"]);
    assert_eq!(t.rows(c)[0].1, "#wall * 2");
    let eval = vs::evaluate(&t.d, c).unwrap();
    assert_eq!(eval.inserted[0].error, None);
    let deep = eval.table.defined[0].1.value;
    assert!((deep - 14.0).abs() < 1e-9, "{deep}");
}

/// An Assembly's mate offsets follow a studio rename; an Assembly whose own Variable defines
/// the old name reads that one and is left alone.
#[test]
fn a_studio_rename_reaches_assembly_mates() {
    use crate::assembly::mate::{MateFeature, MateId, MateKind, OffsetSlot};
    let mut t = T::new();
    let asm = t.d.elements[1].id;
    let asm2 = t.add(NewElementKind::Assembly, "Assembly 2");
    let offset = |expr: &str| {
        let mut m = MateFeature::new(
            MateId::new(),
            "Group 1",
            MateKind::Group {
                instances: Vec::new(),
            },
        );
        m.exprs.push((OffsetSlot::X, expr.into()));
        m
    };
    t.d.element_mut(asm)
        .unwrap()
        .assembly
        .mates
        .push(offset("#wall"));
    let own = MateFeature::new(
        MateId::new(),
        "#wall",
        MateKind::Variable(VariableFeature::length("wall", "1 mm")),
    );
    let mates = &mut t.d.element_mut(asm2).unwrap().assembly.mates;
    mates.push(own);
    mates.push(offset("#wall"));
    let (s, rows) = t.studio("Dimensions", &[("wall", "5 mm")]);
    t.rename_row(s, rows[0], "wall", "wall_thickness").unwrap();
    let exprs = |el: ElementId| -> Vec<String> {
        t.d.element(el)
            .unwrap()
            .assembly
            .mates
            .iter()
            .flat_map(|m| m.exprs.iter().map(|(_, e)| e.clone()))
            .collect()
    };
    assert_eq!(exprs(asm), ["#wall_thickness"]);
    assert_eq!(exprs(asm2), ["#wall"]);
}
