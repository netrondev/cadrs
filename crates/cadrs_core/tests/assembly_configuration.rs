//! Configurations of a studio's instances and mates (#490): an input suppresses an instance,
//! picks the configuration of an instance of a configured studio, and reaches the studios
//! placed in studios placed in it.

use cadrs_core::assembly::bom::{self, BomColumn, BomOptions};
use cadrs_core::assembly::commands::InsertInstance;
use cadrs_core::assembly::{Instance, InstanceId, InstanceSource, Pose};
use cadrs_core::commands::{AddElement, NewElementKind};
use cadrs_core::configuration::{
    CellValue, ColumnKind, ConfigInput, ConfigValues, Configuration, ConfigureParameter,
    EditConfiguration, InputKind, InputValue, InstanceConfiguration, ParamTarget,
    SetActiveConfiguration, UnconfigureParameter,
};
use cadrs_core::document::Document;
use cadrs_core::properties::{self, PropertyKey, PropertyOwner, PropertyValue, SetProperties};
use cadrs_core::rebuild;
use cadrs_core::samples::gear_cover::DocHistory;
use cadrs_core::samples::with_hole::{self as wh, HOLE_VOLUME, PLATE_PART};
use cadrs_core::{ConfigInputId, ElementId, History};

const AREA: f64 = 60.0 * 40.0;

struct Doc {
    d: Document,
    h: History,
    plate: ElementId,
    asm: ElementId,
}

impl Doc {
    /// The plate (Size: Thin, Thick; Hole) and an assembly of a Thin and a Thick one.
    fn new() -> Self {
        let mut d = Document::new("Configured plate");
        let plate = d.elements[0].id;
        let mut h = History::default();
        let asm = wh::configured_in(&mut DocHistory(&mut d, &mut h), plate).unwrap();
        Self { d, h, plate, asm }
    }

    fn run(&mut self, cmd: &dyn cadrs_core::Command) {
        self.h.execute(&mut self.d, cmd).unwrap();
    }

    fn cfg(&self, el: ElementId) -> Configuration {
        self.d.element(el).unwrap().configuration.clone()
    }

    fn edit(&mut self, f: impl FnOnce(&mut Configuration)) {
        let mut c = self.cfg(self.asm);
        f(&mut c);
        self.run(&EditConfiguration {
            element: self.asm,
            configuration: c,
            label: "Edit configuration".into(),
        });
    }

    fn input(&self, el: ElementId, name: &str) -> ConfigInput {
        self.cfg(el).input_named(name).unwrap().clone()
    }

    fn row(&self, el: ElementId, input: &str, row: &str) -> InputValue {
        let InputKind::List { rows, .. } = self.input(el, input).kind else {
            panic!("{input} is not a list")
        };
        InputValue::Row(rows.iter().find(|r| r.name == row).unwrap().id)
    }

    fn pick(&mut self, input: &str, v: InputValue) {
        let mut values = ConfigValues::default();
        values.set(self.input(self.asm, input).id, v);
        self.run(&SetActiveConfiguration {
            element: self.asm,
            values,
        });
    }

    fn instances(&self) -> Vec<Instance> {
        self.d
            .element(self.asm)
            .unwrap()
            .assembly_model()
            .unwrap()
            .instances
            .to_vec()
    }

    fn instance(&self, id: InstanceId) -> Instance {
        self.instances().into_iter().find(|i| i.id == id).unwrap()
    }

    /// The volume of the plate the element `el` (a tab or a copy) builds.
    fn volume(&self, el: ElementId) -> f64 {
        let b = rebuild::build(&self.d.element(el).unwrap().active_features());
        assert!(b.errors.is_empty(), "{:?}", b.errors);
        b.part(PLATE_PART).unwrap().mass.unwrap().volume
    }

    fn configure(&mut self, input: ConfigInputId, target: ParamTarget) {
        self.run(&ConfigureParameter {
            element: self.asm,
            input,
            target,
            name: None,
        });
    }

    fn column(&self, target: &ParamTarget) -> (ConfigInputId, usize) {
        let c = self.cfg(self.asm);
        let (i, _) = c.param(target).unwrap();
        (
            i.id,
            i.params.iter().position(|p| p.target == *target).unwrap(),
        )
    }

    fn set_cell(&mut self, target: &ParamTarget, row: usize, v: CellValue) {
        let (input, k) = self.column(target);
        self.edit(|c| c.input_mut(input).unwrap().params[k].values[row] = v);
    }
}

#[track_caller]
fn rel(a: f64, b: f64) {
    assert!(((a - b) / b).abs() <= 1e-6, "got {a}, expected {b}");
}

/// A "Variant" List (Light, Heavy) on the assembly.
fn with_variant() -> (Doc, ConfigInputId) {
    let mut d = Doc::new();
    d.edit(|c| {
        c.inputs
            .push(ConfigInput::list("Variant", &["Light", "Heavy"]))
    });
    let id = d.input(d.asm, "Variant").id;
    (d, id)
}

#[test]
fn a_list_row_suppresses_an_instance() {
    let (mut d, variant) = with_variant();
    let second = d.instances()[1].id;
    let target = ParamTarget::InstanceSuppressed { instance: second };
    d.configure(variant, target.clone());
    d.set_cell(&target, 0, CellValue::Bool(true));
    // Light is shown: the second plate is suppressed, by the column's variable.
    assert!(d.instance(second).suppressed);
    assert!(d.instance(second).suppress_by.is_some());
    d.pick("Variant", d.row(d.asm, "Variant", "Heavy"));
    assert!(!d.instance(second).suppressed);
    d.h.undo(&mut d.d).unwrap();
    assert!(d.instance(second).suppressed);

    // No longer configured: the instance keeps what it shows.
    d.run(&UnconfigureParameter {
        element: d.asm,
        target,
    });
    let i = d.instance(second);
    assert!(i.suppressed && i.suppress_by.is_none());
    d.pick("Variant", d.row(d.asm, "Variant", "Heavy"));
    assert!(d.instance(second).suppressed);
}

#[test]
fn a_list_row_picks_an_instances_configuration() {
    let (mut d, variant) = with_variant();
    let first = d.instances()[0].id;
    let size = d.input(d.plate, "Size").id;
    let target = ParamTarget::InstanceInput {
        instance: first,
        input: size,
        kind: ColumnKind::Text,
    };
    d.configure(variant, target.clone());
    // Each row starts with the instance's row now.
    let (input, k) = d.column(&target);
    let cells = d.cfg(d.asm).input(input).unwrap().params[k].values.clone();
    assert_eq!(cells, vec![CellValue::Expr("Thin".into()); 2]);
    d.set_cell(&target, 1, CellValue::Expr("Thick".into()));
    rel(
        d.volume(d.instance(first).source.element()),
        AREA * 10.0 - HOLE_VOLUME,
    );

    d.pick("Variant", d.row(d.asm, "Variant", "Heavy"));
    let i = d.instance(first);
    let c = i.configuration.clone().unwrap();
    assert_eq!(c.values.get(size), Some(&d.row(d.plate, "Size", "Thick")));
    // It names the Thick copy, which both instances now share.
    assert_eq!(i.source.element(), c.copy_id());
    assert_eq!(d.d.configured.len(), 1);
    rel(d.volume(i.source.element()), AREA * 20.0 - HOLE_VOLUME);

    d.pick("Variant", d.row(d.asm, "Variant", "Light"));
    rel(
        d.volume(d.instance(first).source.element()),
        AREA * 10.0 - HOLE_VOLUME,
    );
    assert_eq!(d.d.configured.len(), 2);
}

#[test]
fn a_checkbox_reaches_an_instances_checkbox() {
    let mut d = Doc::new();
    d.edit(|c| c.inputs.push(ConfigInput::checkbox("Holes", false)));
    let holes = d.input(d.asm, "Holes").id;
    let first = d.instances()[0].id;
    let hole = d.input(d.plate, "Hole").id;
    let target = ParamTarget::InstanceInput {
        instance: first,
        input: hole,
        kind: ColumnKind::Boolean,
    };
    d.configure(holes, target.clone());
    // Row 0 is unchecked, row 1 checked.
    d.set_cell(&target, 0, CellValue::Bool(false));
    d.set_cell(&target, 1, CellValue::Bool(true));
    let checked = |d: &Doc| {
        d.instance(first)
            .configuration
            .unwrap()
            .values
            .get(hole)
            .cloned()
    };
    assert_eq!(checked(&d), Some(InputValue::Checked(false)));
    rel(d.volume(d.instance(first).source.element()), AREA * 10.0);
    d.pick("Holes", InputValue::Checked(true));
    assert_eq!(checked(&d), Some(InputValue::Checked(true)));
    rel(
        d.volume(d.instance(first).source.element()),
        AREA * 10.0 - HOLE_VOLUME,
    );
}

#[test]
fn a_configured_assembly_placed_in_another_builds_its_own_copies() {
    let (mut d, variant) = with_variant();
    let first = d.instances()[0].id;
    let size = d.input(d.plate, "Size").id;
    let target = ParamTarget::InstanceInput {
        instance: first,
        input: size,
        kind: ColumnKind::Text,
    };
    d.configure(variant, target.clone());
    d.set_cell(&target, 1, CellValue::Expr("Thick".into()));

    let top = ElementId::new();
    d.run(&AddElement {
        id: top,
        kind: NewElementKind::Assembly,
        name: None,
        after: None,
    });
    let mut values = ConfigValues::default();
    values.set(variant, d.row(d.asm, "Variant", "Heavy"));
    let heavy = InstanceConfiguration {
        studio: d.asm,
        values,
        preset: None,
    };
    let sub = InstanceId::new();
    let mut i = Instance::new(
        sub,
        InstanceSource::Assembly { element: d.asm },
        Pose::default(),
    );
    i.configuration = Some(heavy.clone());
    d.run(&InsertInstance {
        element: top,
        instance: i,
    });
    // The tab still shows Light; the placed one is its Heavy copy, whose first plate is Thick.
    rel(
        d.volume(d.instance(first).source.element()),
        AREA * 10.0 - HOLE_VOLUME,
    );
    let placed =
        d.d.element(top)
            .unwrap()
            .assembly_model()
            .unwrap()
            .instance(sub)
            .unwrap()
            .clone();
    assert_eq!(placed.source.element(), heavy.copy_id());
    let copy = d.d.element(heavy.copy_id()).expect("the Heavy copy");
    let inner = copy.assembly.instance(first).unwrap();
    assert_eq!(
        inner.configuration.as_ref().unwrap().values.get(size),
        Some(&d.row(d.plate, "Size", "Thick"))
    );
    rel(d.volume(inner.source.element()), AREA * 20.0 - HOLE_VOLUME);

    // A saved document keeps it all, and undo drops the copies nothing names.
    let back: Document = ron::from_str(&ron::to_string(&d.d).unwrap()).unwrap();
    assert_eq!(back, d.d);
    d.h.undo(&mut d.d).unwrap();
    assert!(d.d.element(heavy.copy_id()).is_none());
}

/// The kit's Part number as a column of Variant: KIT-L, KIT-H.
fn with_part_numbers() -> (Doc, ConfigInputId, ParamTarget) {
    let (mut d, variant) = with_variant();
    let target = ParamTarget::AssemblyProperty {
        key: PropertyKey::PartNumber,
    };
    d.configure(variant, target.clone());
    d.set_cell(&target, 0, CellValue::Expr("KIT-L".into()));
    d.set_cell(&target, 1, CellValue::Expr("KIT-H".into()));
    (d, variant, target)
}

/// A new assembly tab that places the kit once in each of its Variants: the tab, and the
/// Light and Heavy copies.
fn placed_twice(d: &mut Doc, variant: ConfigInputId) -> (ElementId, ElementId, ElementId) {
    let top = ElementId::new();
    d.run(&AddElement {
        id: top,
        kind: NewElementKind::Assembly,
        name: None,
        after: None,
    });
    let mut copies = Vec::new();
    for row in ["Light", "Heavy"] {
        let mut values = ConfigValues::default();
        values.set(variant, d.row(d.asm, "Variant", row));
        let c = InstanceConfiguration {
            studio: d.asm,
            values,
            preset: None,
        };
        let mut i = Instance::new(
            InstanceId::new(),
            InstanceSource::Assembly { element: d.asm },
            Pose::default(),
        );
        i.configuration = Some(c.clone());
        d.run(&InsertInstance {
            element: top,
            instance: i,
        });
        copies.push(c.copy_id());
    }
    (top, copies[0], copies[1])
}

fn text(d: &Doc, element: ElementId, key: PropertyKey) -> String {
    properties::text(&d.d, PropertyOwner::Assembly { element }, key, None)
}

#[test]
fn an_assemblys_part_number_follows_its_configuration() {
    let (mut d, _, target) = with_part_numbers();
    assert_eq!(text(&d, d.asm, PropertyKey::PartNumber), "KIT-L");
    d.pick("Variant", d.row(d.asm, "Variant", "Heavy"));
    assert_eq!(text(&d, d.asm, PropertyKey::PartNumber), "KIT-H");
    assert_eq!(text(&d, d.asm, PropertyKey::Configuration), "Heavy");

    // A property typed in is the shown configuration's cell; another names the input.
    let asm = d.asm;
    d.run(&SetProperties {
        owners: vec![PropertyOwner::Assembly { element: asm }],
        values: vec![
            (
                PropertyKey::PartNumber,
                PropertyValue::Text("KIT-H2".into()),
            ),
            (
                PropertyKey::Description,
                PropertyValue::Text("Kit, {Variant}".into()),
            ),
        ],
        label: "Edit properties".into(),
    });
    let (input, k) = d.column(&target);
    assert_eq!(
        d.cfg(asm).input(input).unwrap().params[k].values,
        vec![
            CellValue::Expr("KIT-L".into()),
            CellValue::Expr("KIT-H2".into())
        ]
    );
    assert_eq!(text(&d, asm, PropertyKey::Description), "Kit, Heavy");
    assert!(properties::part_numbers_in_use(&d.d).contains(&"KIT-L".to_string()));

    // Unconfigured, it keeps the number it shows.
    d.run(&UnconfigureParameter {
        element: asm,
        target,
    });
    d.pick("Variant", d.row(asm, "Variant", "Light"));
    assert_eq!(text(&d, asm, PropertyKey::PartNumber), "KIT-H2");
}

#[test]
fn a_parents_bom_lists_each_configuration_with_its_part_number() {
    let (mut d, variant, _) = with_part_numbers();
    let (top, light, heavy) = placed_twice(&mut d, variant);
    assert_eq!(text(&d, light, PropertyKey::PartNumber), "KIT-L");
    assert_eq!(text(&d, heavy, PropertyKey::PartNumber), "KIT-H");

    let mut settings = d.d.element(top).unwrap().assembly.bom.clone();
    settings.columns = vec![
        BomColumn::Item,
        BomColumn::Quantity,
        BomColumn::Property(PropertyKey::PartNumber),
        BomColumn::Property(PropertyKey::Configuration),
    ];
    let bom = bom::compute_with(
        &d.d,
        top,
        &settings,
        &BomOptions::default(),
        &d.d.units.clone(),
        &mut |_| None,
    )
    .unwrap();
    let rows: Vec<(String, String, u32)> = bom
        .rows
        .iter()
        .filter(|r| r.depth == 0 && !r.top_level)
        .map(|r| (r.cells[2].clone(), r.cells[3].clone(), r.quantity))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("KIT-L".to_string(), "Light".to_string(), 1),
            ("KIT-H".to_string(), "Heavy".to_string(), 1)
        ]
    );
}

#[test]
fn a_configured_subassemblys_property_is_edited_where_it_is_listed() {
    let (mut d, variant, target) = with_part_numbers();
    let (_, light, heavy) = placed_twice(&mut d, variant);
    // The kit's tab shows Light; the Heavy row of the parent's BOM is typed into.
    d.run(&SetProperties {
        owners: vec![PropertyOwner::Assembly { element: heavy }],
        values: vec![
            (
                PropertyKey::PartNumber,
                PropertyValue::Text("KIT-HX".into()),
            ),
            (PropertyKey::Vendor, PropertyValue::Text("Acme".into())),
        ],
        label: "Edit BOM cell".into(),
    });
    // The configured number is Heavy's alone; the vendor, not configured, is the kit's.
    assert_eq!(text(&d, heavy, PropertyKey::PartNumber), "KIT-HX");
    assert_eq!(text(&d, light, PropertyKey::PartNumber), "KIT-L");
    assert_eq!(text(&d, d.asm, PropertyKey::PartNumber), "KIT-L");
    for el in [heavy, light, d.asm] {
        assert_eq!(text(&d, el, PropertyKey::Vendor), "Acme");
    }
    let (input, k) = d.column(&target);
    assert_eq!(
        d.cfg(d.asm).input(input).unwrap().params[k].values[1],
        CellValue::Expr("KIT-HX".into())
    );

    let back: Document = ron::from_str(&ron::to_string(&d.d).unwrap()).unwrap();
    assert_eq!(back, d.d);
    d.h.undo(&mut d.d).unwrap();
    assert_eq!(text(&d, heavy, PropertyKey::PartNumber), "KIT-H");
    assert_eq!(text(&d, heavy, PropertyKey::Vendor), "");
}

#[test]
fn an_assemblys_name_is_not_configured() {
    let (mut d, variant) = with_variant();
    let r = d.h.execute(
        &mut d.d,
        &ConfigureParameter {
            element: d.asm,
            input: variant,
            target: ParamTarget::AssemblyProperty {
                key: PropertyKey::Name,
            },
            name: None,
        },
    );
    assert!(r.is_err());
}

/// #850: an assembly's column driving an instance's Value input is held to the part's limits:
/// a value outside them is refused, in the row shown and when a row that breaks them is picked.
#[test]
fn an_instances_value_input_keeps_its_parts_limits() {
    use cadrs_core::configuration::{ValueKind, ValueLimits};
    let mut d = Doc::new();
    let mut c = d.cfg(d.plate);
    let mut thick = ConfigInput::value("Plate_thickness", ValueKind::Length, 10.0);
    if let InputKind::Value { limits, .. } = &mut thick.kind {
        *limits = ValueLimits {
            min: Some(5.0),
            max: Some(30.0),
            ..Default::default()
        };
    }
    let thick_id = thick.id;
    c.inputs.push(thick);
    d.run(&EditConfiguration {
        element: d.plate,
        configuration: c,
        label: "Edit".into(),
    });
    d.edit(|c| {
        c.inputs
            .push(ConfigInput::list("Variant", &["Light", "Heavy"]))
    });
    let variant = d.input(d.asm, "Variant").id;
    let first = d.instances()[0].id;
    let target = ParamTarget::InstanceInput {
        instance: first,
        input: thick_id,
        kind: ColumnKind::Length,
    };
    d.configure(variant, target.clone());
    let value = |d: &Doc| {
        d.instance(first)
            .configuration
            .unwrap()
            .values
            .get(thick_id)
            .cloned()
    };

    d.set_cell(&target, 0, CellValue::Expr("20 mm".into()));
    assert_eq!(value(&d), Some(InputValue::Number(20.0)));

    // Shown: refused, the cell and the instance as they were.
    let (input, k) = d.column(&target);
    let mut c = d.cfg(d.asm);
    c.input_mut(input).unwrap().params[k].values[0] = CellValue::Expr("40 mm".into());
    let err =
        d.h.execute(
            &mut d.d,
            &EditConfiguration {
                element: d.asm,
                configuration: c,
                label: "Edit".into(),
            },
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("above the maximum"), "{err}");
    assert_eq!(value(&d), Some(InputValue::Number(20.0)));

    // Another row's: refused when that row is picked.
    d.set_cell(&target, 1, CellValue::Expr("40 mm".into()));
    let mut values = ConfigValues::default();
    values.set(variant, d.row(d.asm, "Variant", "Heavy"));
    assert!(
        d.h.execute(
            &mut d.d,
            &SetActiveConfiguration {
                element: d.asm,
                values,
            },
        )
        .is_err()
    );
    assert_eq!(value(&d), Some(InputValue::Number(20.0)));
}
