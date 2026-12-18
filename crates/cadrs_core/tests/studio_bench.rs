//! The Bench stand-in (`samples::with_hole::bench_in`): one studio with its own part, placed
//! plates, a mate and a configuration; and what the node view's wires write on them.

use std::collections::HashMap;
use std::sync::Arc;

use cadrs_core::assembly::commands::{SetInstanceExpressions, SetMateSuppressBy};
use cadrs_core::assembly::structure::{self, own_part_instance};
use cadrs_core::assembly::{self, Instance};
use cadrs_core::configuration::{
    ConfigInput, ConfigValues, EditConfiguration, InputKind, InputValue, MoveGraphNodes,
    SetActiveConfiguration, SetStudioNodeExpanded,
};
use cadrs_core::document::Document;
use cadrs_core::rebuild;
use cadrs_core::samples::gear_cover::DocHistory;
use cadrs_core::samples::with_hole::{self as wh, HOLE_VOLUME};
use cadrs_core::variables::SuppressByVariable;
use cadrs_core::{ElementId, History};

struct Bench {
    d: Document,
    h: History,
    plate: ElementId,
    bench: ElementId,
}

impl Bench {
    fn new() -> Self {
        let mut d = Document::new("Bench");
        let plate = d.elements[0].id;
        let mut h = History::default();
        let bench = wh::bench_in(&mut DocHistory(&mut d, &mut h), plate).unwrap();
        Self { d, h, plate, bench }
    }

    fn run(&mut self, cmd: &dyn cadrs_core::Command) {
        self.h.execute(&mut self.d, cmd).unwrap();
    }

    fn instance(&self, id: assembly::InstanceId) -> Instance {
        self.d
            .element(self.bench)
            .unwrap()
            .assembly
            .instance(id)
            .unwrap()
            .clone()
    }

    fn pick(&mut self, input: &str, v: InputValue) {
        let id = self
            .d
            .element(self.bench)
            .unwrap()
            .configuration
            .input_named(input)
            .unwrap()
            .id;
        let mut values = ConfigValues::default();
        values.set(id, v);
        self.run(&SetActiveConfiguration {
            element: self.bench,
            values,
        });
    }

    fn row(&self, input: &str, row: &str) -> InputValue {
        let c = &self.d.element(self.bench).unwrap().configuration;
        let InputKind::List { rows, .. } = &c.input_named(input).unwrap().kind else {
            panic!("{input} is not a list")
        };
        InputValue::Row(rows.iter().find(|r| r.name == row).unwrap().id)
    }

    /// The volume of the plate an instance places.
    fn plate_volume(&self, id: assembly::InstanceId) -> f64 {
        let el = self.instance(id).source.element();
        let b = rebuild::build(&self.d.element(el).unwrap().active_features());
        assert!(b.errors.is_empty(), "{:?}", b.errors);
        b.part(wh::PLATE_PART).unwrap().mass.unwrap().volume
    }

    fn add_checkbox(&mut self, name: &str, checked: bool) {
        let mut c = self.d.element(self.bench).unwrap().configuration.clone();
        c.inputs.push(ConfigInput::checkbox(name, checked));
        self.run(&EditConfiguration {
            element: self.bench,
            configuration: c,
            label: "Edit configuration".into(),
        });
    }
}

#[track_caller]
fn rel(a: f64, b: f64) {
    assert!(((a - b) / b).abs() <= 1e-6, "got {a}, expected {b}");
}

#[test]
fn the_bench_holds_a_part_plates_and_a_mate() {
    let b = Bench::new();
    let el = b.d.element(b.bench).unwrap();
    assert!(el.has_own_parts());
    let asm = el.assembly_model().unwrap();
    assert_eq!(asm.placed().count(), 2);
    assert_eq!(asm.mates.len(), 1);
    assert!(asm.instance(own_part_instance(wh::BENCH_PART)).unwrap().own);

    // The mate holds where the plate was put.
    let builds: HashMap<ElementId, Arc<rebuild::Build>> =
        b.d.elements
            .iter()
            .chain(b.d.configured.iter().map(|c| &c.element))
            .filter(|e| !e.features().is_empty())
            .map(|e| (e.id, rebuild::build(&e.active_features())))
            .collect();
    let own = &builds[&b.bench];
    rel(
        own.part(wh::BENCH_PART).unwrap().mass.unwrap().volume,
        wh::BENCH_VOLUME,
    );
    let solids = assembly::occurrence_solids(&b.d, asm, |e| builds.get(&e).cloned());
    let model = structure::solver_model(&b.d, asm);
    let sol = assembly::solve(&model, &solids, &Default::default());
    assert!(sol.converged, "residual {:e}", sol.residual);
    assert!(sol.changed(&model).is_empty(), "{:?}", sol.changed(&model));

    // Its parts: the base, then the plate (Light suppresses the spare).
    let (parts, _) = assembly::studio_parts(&b.d, el, |e| builds.get(&e).cloned());
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].id, wh::BENCH_PART);
}

#[test]
fn the_bench_variant_reaches_its_plates() {
    let mut b = Bench::new();
    assert!(b.instance(wh::BENCH_SPARE).suppressed);
    rel(b.plate_volume(wh::BENCH_PLATE), 2400.0 * 10.0 - HOLE_VOLUME);
    let heavy = b.row("Variant", "Heavy");
    b.pick("Variant", heavy);
    assert!(!b.instance(wh::BENCH_SPARE).suppressed);
    rel(b.plate_volume(wh::BENCH_PLATE), 2400.0 * 20.0 - HOLE_VOLUME);
    // The spare keeps its own configuration.
    rel(b.plate_volume(wh::BENCH_SPARE), 2400.0 * 10.0 - HOLE_VOLUME);
    b.h.undo(&mut b.d).unwrap();
    assert!(b.instance(wh::BENCH_SPARE).suppressed);
}

#[test]
fn a_wire_passes_an_input_down_to_an_instance() {
    let mut b = Bench::new();
    b.add_checkbox("Holes", true);
    let hole = b.d.element(b.plate).unwrap().configuration.clone();
    let hole = hole.input_named("Hole").unwrap().id;
    b.run(&SetInstanceExpressions {
        element: b.bench,
        instance: wh::BENCH_PLATE,
        suppress_by: None,
        configuration: vec![(hole, "#Holes".into())],
    });
    rel(b.plate_volume(wh::BENCH_PLATE), 2400.0 * 10.0 - HOLE_VOLUME);
    b.pick("Holes", InputValue::Checked(false));
    rel(b.plate_volume(wh::BENCH_PLATE), 2400.0 * 10.0);
    // Unwired, the plate keeps what it shows.
    b.run(&SetInstanceExpressions {
        element: b.bench,
        instance: wh::BENCH_PLATE,
        suppress_by: None,
        configuration: Vec::new(),
    });
    b.pick("Holes", InputValue::Checked(true));
    rel(b.plate_volume(wh::BENCH_PLATE), 2400.0 * 10.0);

    // An input the plate's studio doesn't have is refused.
    let err = b.h.execute(
        &mut b.d,
        &SetInstanceExpressions {
            element: b.bench,
            instance: wh::BENCH_PLATE,
            suppress_by: None,
            configuration: vec![(cadrs_core::ConfigInputId::new(), "#Holes".into())],
        },
    );
    assert!(err.is_err());
}

#[test]
fn a_wire_switches_an_instance_and_a_mate() {
    let mut b = Bench::new();
    b.add_checkbox("Fitted", true);
    b.run(&SetInstanceExpressions {
        element: b.bench,
        instance: wh::BENCH_PLATE,
        suppress_by: Some(SuppressByVariable::variable("Fitted")),
        configuration: Vec::new(),
    });
    b.run(&SetMateSuppressBy {
        element: b.bench,
        mate: wh::BENCH_MATE,
        by: Some(SuppressByVariable::variable("Fitted")),
    });
    let mate = |b: &Bench| {
        b.d.element(b.bench)
            .unwrap()
            .assembly
            .mate(wh::BENCH_MATE)
            .unwrap()
            .suppressed
    };
    assert!(!b.instance(wh::BENCH_PLATE).suppressed && !mate(&b));
    b.pick("Fitted", InputValue::Checked(false));
    assert!(b.instance(wh::BENCH_PLATE).suppressed && mate(&b));
    b.h.undo(&mut b.d).unwrap();
    assert!(!b.instance(wh::BENCH_PLATE).suppressed && !mate(&b));
}

#[test]
fn the_node_view_keeps_where_instances_and_mates_are() {
    let mut b = Bench::new();
    b.run(&MoveGraphNodes {
        element: b.bench,
        positions: Vec::new(),
        inputs: Vec::new(),
        instances: vec![(wh::BENCH_PLATE, [400.0, 20.0])],
        mates: vec![(wh::BENCH_MATE, [700.0, 40.0])],
        parts_node: None,
    });
    b.run(&SetStudioNodeExpanded {
        element: b.bench,
        instance: wh::BENCH_PLATE,
        expanded: true,
    });
    let l = b.d.element(b.bench).unwrap().node_layout().unwrap().clone();
    assert_eq!(l.instances.get(&wh::BENCH_PLATE), Some(&[400.0, 20.0]));
    assert_eq!(l.mates.get(&wh::BENCH_MATE), Some(&[700.0, 40.0]));
    assert!(l.expanded.contains(&wh::BENCH_PLATE));
    b.h.undo(&mut b.d).unwrap();
    let l = b.d.element(b.bench).unwrap().node_layout().unwrap().clone();
    assert!(l.expanded.is_empty());

    // The layout is saved with the document.
    let text = ron::to_string(&b.d).unwrap();
    let back: Document = ron::from_str(&text).unwrap();
    let l = back.element(b.bench).unwrap().node_layout().unwrap();
    assert_eq!(l.instances.get(&wh::BENCH_PLATE), Some(&[400.0, 20.0]));
}

/// The studio's own part is an item of its BOM and an occurrence of a drawing of it, with the
/// plate it places (Light suppresses the spare).
#[test]
fn own_parts_count_in_the_bom_and_drawings() {
    use cadrs_core::assembly::bom;
    use cadrs_core::properties::PropertyOwner;
    let b = Bench::new();
    let build = |e: ElementId| {
        let el = b.d.element(e)?;
        Some(rebuild::build(&el.part_features()))
    };
    let bom = bom::compute(
        &b.d,
        b.bench,
        &bom::BomOptions::default(),
        &Default::default(),
        build,
    )
    .unwrap();
    let rows: Vec<_> = bom.rows.iter().filter(|r| !r.top_level).collect();
    let base = PropertyOwner::Part {
        element: b.bench,
        part: wh::BENCH_PART,
    };
    assert_eq!(
        rows.iter()
            .filter(|r| r.key.owner == base)
            .map(|r| r.quantity)
            .sum::<u32>(),
        1
    );
    assert_eq!(rows.iter().map(|r| r.quantity).sum::<u32>(), 2);

    let state = cadrs_core::drawing_assembly::AssemblyState::of(&b.d, b.bench).unwrap();
    assert_eq!(state.occurrences.len(), 2);
    assert!(
        state
            .occurrences
            .iter()
            .any(|o| o.element == b.bench && o.part == wh::BENCH_PART)
    );
}

/// A document an earlier cadrs wrote opens as it was: its Assembly tabs are studios with their
/// instances and mates, nothing is added to them, and it is written back the same.
#[test]
fn an_earlier_document_opens_and_is_written_back_the_same() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/issue191_assembly_tests.ron"
    );
    let text = std::fs::read_to_string(path).unwrap();
    let file = cadrs_core::Store::parse_document(&text).unwrap();
    let assemblies: Vec<_> = file
        .document
        .elements
        .iter()
        .filter(|e| matches!(e.kind, cadrs_core::ElementKind::Assembly))
        .collect();
    assert!(!assemblies.is_empty());
    for e in &assemblies {
        let asm = e.assembly_model().unwrap();
        assert!(e.is_studio() && !e.has_own_parts());
        assert!(!asm.instances.is_empty());
        assert_eq!(asm.placed().count(), asm.instances.len());
    }
    // Byte for byte: nothing this version adds is written into a document without it.
    assert_eq!(file.text().unwrap(), text);
    let again = cadrs_core::Store::parse_document(&file.text().unwrap()).unwrap();
    assert_eq!(again.document, file.document);

    // A node of its node view moved: an edit makes it a studio that lists what it places,
    // which a version 6 file holds.
    let mut moved = file.document.clone();
    let asm = assemblies[0];
    History::default()
        .execute(
            &mut moved,
            &cadrs_core::configuration::MoveGraphNodes {
                element: asm.id,
                positions: Vec::new(),
                inputs: Vec::new(),
                parts_node: None,
                instances: vec![(asm.assembly.instances[0].id, [40.0, 20.0])],
                mates: Vec::new(),
            },
        )
        .unwrap();
    let el = moved.element(asm.id).unwrap();
    assert!(matches!(
        el.kind,
        cadrs_core::ElementKind::PartStudio { .. }
    ));
    assert!(
        el.features()
            .iter()
            .all(|f| matches!(f.kind, cadrs_core::FeatureKind::Placed(_)))
    );
    assert_eq!(el.node_layout().unwrap().instances.len(), 1);
    assert_eq!(
        cadrs_core::store::written_version(&moved),
        cadrs_core::store::STUDIO_VERSION
    );

    // It takes a feature beside its instances, and that too is read back.
    let mut d = file.document.clone();
    let asm = assemblies[0].id;
    let before = d.element(asm).unwrap().assembly.clone();
    let mut h = History::default();
    h.execute(
        &mut d,
        &cadrs_core::commands::AddSketch {
            element: asm,
            feature: cadrs_core::FeatureId::new(),
            plane: None,
        },
    )
    .unwrap();
    assert_eq!(d.element(asm).unwrap().assembly, before);
    let mixed = cadrs_core::store::DocumentFile {
        document: d.clone(),
        ..file.clone()
    };
    let read = cadrs_core::Store::parse_document(&mixed.text().unwrap()).unwrap();
    assert_eq!(read.document, d);
    // (The document's other assemblies stay listed as studios.)
    h.undo(&mut d).unwrap();
    assert_eq!(d.element(asm), file.document.element(asm));
}

/// A new studio `Top` with one instance of the whole Bench, in `configuration` if given.
fn top_of(
    b: &mut Bench,
    configuration: Option<cadrs_core::configuration::InstanceConfiguration>,
) -> Result<(ElementId, assembly::InstanceId), cadrs_core::CommandError> {
    use cadrs_core::assembly::{InstanceSource, Pose, commands::InsertInstance};
    let top = ElementId::new();
    b.run(&cadrs_core::commands::AddElement {
        id: top,
        kind: cadrs_core::commands::NewElementKind::PartStudio,
        name: Some("Top".into()),
        after: None,
    });
    let id = assembly::InstanceId::new();
    let mut instance = Instance::new(
        id,
        InstanceSource::Assembly { element: b.bench },
        Pose::IDENTITY,
    );
    instance.configuration = configuration;
    b.h.execute(
        &mut b.d,
        &InsertInstance {
            element: top,
            instance,
        },
    )?;
    Ok((top, id))
}

/// A parent's instance of the Bench takes the part the Bench builds, mated there or not, with
/// the plate it places: in its occurrences, its layout and its BOM.
#[test]
fn a_parent_takes_the_benchs_own_part_with_its_plates() {
    use cadrs_core::assembly::bom;
    use cadrs_core::assembly::commands::DeleteMateFeatures;
    let mut b = Bench::new();
    for mated in [true, false] {
        if !mated {
            b.run(&DeleteMateFeatures {
                element: b.bench,
                mates: vec![wh::BENCH_MATE],
            });
            let bench = &b.d.element(b.bench).unwrap().assembly;
            assert!(bench.instances.iter().all(|i| !i.own));
        }
        let (top, _) = top_of(&mut b, None).unwrap();
        let asm = b.d.element(top).unwrap().assembly_model().unwrap();
        let occ = structure::occurrences(&b.d, asm);
        assert_eq!(occ.len(), 2, "mated: {mated}");
        let base = |o: &&structure::Occurrence| o.element == b.bench && o.part == wh::BENCH_PART;
        assert_eq!(occ.iter().filter(base).count(), 1);
        let mut ids: Vec<_> = occ.iter().map(|o| o.id).collect();
        let mut laid: Vec<_> = structure::layout(&b.d, asm)
            .occurrences()
            .iter()
            .map(|o| o.id)
            .collect();
        ids.sort();
        laid.sort();
        assert_eq!(ids, laid);
        ids.dedup();
        assert_eq!(ids.len(), 2);

        let d = &b.d;
        let table = bom::compute(
            d,
            top,
            &bom::BomOptions {
                expand_all: true,
                ..Default::default()
            },
            &Default::default(),
            |e| Some(rebuild::build(&d.element(e)?.part_features())),
        )
        .unwrap();
        let owner = cadrs_core::properties::PropertyOwner::Part {
            element: b.bench,
            part: wh::BENCH_PART,
        };
        let rows = table.rows.iter().filter(|r| r.key.owner == owner);
        assert_eq!(rows.map(|r| r.quantity).sum::<u32>(), 1, "mated: {mated}");
    }
}

/// A studio can't be placed inside itself, through another studio or through a configuration
/// of itself.
/// A parent's instance of the Bench has no part of a feature the Bench suppresses, and has it
/// again when the feature is back.
#[test]
fn a_parent_has_no_part_of_a_suppressed_feature() {
    let mut b = Bench::new();
    let (top, _) = top_of(&mut b, None).unwrap();
    let own = |b: &Bench| {
        let asm = b.d.element(top).unwrap().assembly_model().unwrap();
        structure::occurrences(&b.d, asm)
            .iter()
            .filter(|o| o.element == b.bench && o.part == wh::BENCH_PART)
            .count()
    };
    assert_eq!(own(&b), 1);
    for (suppressed, parts) in [(true, 0), (false, 1)] {
        b.run(&cadrs_core::commands::SetSuppressed {
            element: b.bench,
            features: vec![wh::BENCH_BASE],
            suppressed,
            label: "Suppress".into(),
            cascade: Default::default(),
            parents: None,
        });
        assert_eq!(own(&b), parts, "suppressed: {suppressed}");
    }
}

#[test]
fn a_studio_is_not_placed_inside_itself() {
    use cadrs_core::assembly::{InstanceSource, Pose, commands::InsertInstance};
    for configured in [false, true] {
        let mut b = Bench::new();
        let configuration = configured.then(|| {
            let c = &b.d.element(b.bench).unwrap().configuration;
            let mut values = ConfigValues::default();
            values.set(
                c.input_named("Variant").unwrap().id,
                b.row("Variant", "Heavy"),
            );
            cadrs_core::configuration::InstanceConfiguration {
                studio: b.bench,
                values,
                preset: None,
            }
        });
        let (top, _) = top_of(&mut b, configuration).unwrap();
        let back = Instance::new(
            assembly::InstanceId::new(),
            InstanceSource::Assembly { element: top },
            Pose::IDENTITY,
        );
        let r = b.h.execute(
            &mut b.d,
            &InsertInstance {
                element: b.bench,
                instance: back,
            },
        );
        assert!(r.is_err(), "configured: {configured}");
    }
}

/// The part a studio builds, as its mates' ground, is no instance to delete, hide or free; it
/// goes when the last mate on it does, with the instance that mate held.
#[test]
fn the_ground_of_a_studios_own_part_is_kept_by_its_mates_alone() {
    use cadrs_core::assembly::commands::{DeleteInstances, SetInstancesFixed, SetInstancesHidden};
    let mut b = Bench::new();
    let own = own_part_instance(wh::BENCH_PART);
    let (element, instances) = (b.bench, vec![own]);
    assert!(
        b.h.execute(
            &mut b.d,
            &DeleteInstances {
                element,
                instances: instances.clone()
            }
        )
        .is_err()
    );
    assert!(
        b.h.execute(
            &mut b.d,
            &SetInstancesHidden {
                element,
                instances: instances.clone(),
                hidden: true
            }
        )
        .is_err()
    );
    assert!(
        b.h.execute(
            &mut b.d,
            &SetInstancesFixed {
                element,
                instances: instances.clone(),
                fixed: false
            }
        )
        .is_err()
    );
    assert!(
        b.h.execute(
            &mut b.d,
            &structure::SetInstancesSuppressed {
                element,
                instances,
                suppressed: true
            }
        )
        .is_err()
    );
    b.run(&DeleteInstances {
        element,
        instances: vec![wh::BENCH_PLATE],
    });
    let asm = &b.d.element(b.bench).unwrap().assembly;
    assert!(asm.mates.is_empty());
    assert!(asm.instance(own).is_none());
    b.h.undo(&mut b.d).unwrap();
    assert!(
        b.d.element(b.bench)
            .unwrap()
            .assembly
            .instance(own)
            .is_some()
    );
}

/// An instance or a mate a variable suppresses is not switched by hand.
#[test]
fn a_variable_keeps_what_it_suppresses() {
    use cadrs_core::assembly::commands::SetMatesSuppressed;
    let mut b = Bench::new();
    let spare = b.instance(wh::BENCH_SPARE);
    assert!(spare.suppress_by.is_some() && spare.suppressed);
    let r = b.h.execute(
        &mut b.d,
        &structure::SetInstancesSuppressed {
            element: b.bench,
            instances: vec![wh::BENCH_SPARE],
            suppressed: false,
        },
    );
    assert!(r.is_err());
    assert!(b.instance(wh::BENCH_SPARE).suppressed);
    // The plate has no variable: it is.
    b.run(&structure::SetInstancesSuppressed {
        element: b.bench,
        instances: vec![wh::BENCH_PLATE],
        suppressed: true,
    });
    b.add_checkbox("Hold", true);
    b.run(&SetMateSuppressBy {
        element: b.bench,
        mate: wh::BENCH_MATE,
        by: Some(SuppressByVariable {
            expr: "#Hold".into(),
            invert: true,
        }),
    });
    let r = b.h.execute(
        &mut b.d,
        &SetMatesSuppressed {
            element: b.bench,
            mates: vec![wh::BENCH_MATE],
            suppressed: true,
        },
    );
    assert!(r.is_err());
}

/// Any mate feature that names a part the studio builds makes it ground: a group here.
#[test]
fn a_group_grounds_the_studios_own_part() {
    use cadrs_core::assembly::commands::{AddMateFeature, DeleteMateFeatures};
    use cadrs_core::assembly::mate::{MateFeature, MateId, MateKind};
    let mut b = Bench::new();
    let own = own_part_instance(wh::BENCH_PART);
    b.run(&DeleteMateFeatures {
        element: b.bench,
        mates: vec![wh::BENCH_MATE],
    });
    assert!(
        b.d.element(b.bench)
            .unwrap()
            .assembly
            .instance(own)
            .is_none()
    );
    b.run(&AddMateFeature {
        element: b.bench,
        feature: MateFeature::new(
            MateId::new(),
            "Group 1",
            MateKind::Group {
                instances: vec![wh::BENCH_PLATE, own],
            },
        ),
        poses: Vec::new(),
    });
    assert!(
        b.d.element(b.bench)
            .unwrap()
            .assembly
            .instance(own)
            .unwrap()
            .own
    );
}

/// A document with a studio's new content is written as a version an earlier cadrs refuses,
/// and read back; one without it keeps the version every cadrs opens.
#[test]
fn only_a_document_with_studio_content_takes_the_new_version() {
    use cadrs_core::store::{SCHEMA_VERSION, STUDIO_VERSION, written_version};
    let b = Bench::new();
    assert_eq!(written_version(&b.d), STUDIO_VERSION);
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/issue191_assembly_tests.ron"
    );
    let earlier =
        cadrs_core::Store::parse_document(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(written_version(&earlier.document), SCHEMA_VERSION);
    assert!(earlier.text().unwrap().contains("version: 5,"));

    // An Assembly of an earlier document that places a Part Studio whole is studio content.
    let mut placed = earlier.document.clone();
    let asm = placed
        .elements
        .iter()
        .position(|e| matches!(e.kind, cadrs_core::ElementKind::Assembly))
        .unwrap();
    let studio = placed
        .elements
        .iter()
        .find(|e| matches!(e.kind, cadrs_core::ElementKind::PartStudio { .. }))
        .unwrap()
        .id;
    placed.elements[asm].assembly.instances.push(Instance::new(
        assembly::InstanceId::new(),
        assembly::InstanceSource::Assembly { element: studio },
        assembly::Pose::IDENTITY,
    ));
    assert_eq!(written_version(&placed), STUDIO_VERSION);

    let file = cadrs_core::store::DocumentFile {
        document: b.d.clone(),
        ..earlier.clone()
    };
    let text = file.text().unwrap();
    assert!(text.contains("version: 6,"), "{}", &text[..80]);
    let read = cadrs_core::Store::parse_document(&text).unwrap();
    assert_eq!(read.version, SCHEMA_VERSION);
    assert_eq!(read.document, b.d);
}

/// A Variable feature of the studio reaches its mates: the offset that names it follows it,
/// when it is wired and when the Variable changes.
#[test]
fn a_variable_feature_drives_a_mate() {
    use cadrs_core::assembly::commands::SetMateFeature;
    use cadrs_core::assembly::mate::{MateKind, OffsetSlot};
    use cadrs_core::{FeatureId, FeatureKind};
    let mut b = Bench::new();
    let gap = FeatureId::new();
    b.run(&cadrs_core::commands::AddFeature {
        element: b.bench,
        feature: gap,
        base_name: "#gap".into(),
        kind: FeatureKind::Variable(cadrs_core::variables::VariableFeature::length(
            "gap", "7 mm",
        )),
    });
    let z = |b: &Bench| {
        let m = b.d.element(b.bench).unwrap().assembly.mate(wh::BENCH_MATE);
        let MateKind::Mate(m) = &m.unwrap().kind else {
            panic!("a mate");
        };
        m.offset.as_ref().unwrap().translation[2]
    };
    let mut feature =
        b.d.element(b.bench)
            .unwrap()
            .assembly
            .mate(wh::BENCH_MATE)
            .unwrap()
            .clone();
    feature.exprs = vec![(OffsetSlot::Z, "#gap".into())];
    b.run(&SetMateFeature {
        element: b.bench,
        feature,
        poses: Vec::new(),
    });
    rel(z(&b), 7.0);
    let mut v = cadrs_core::variables::VariableFeature::length("gap", "12 mm");
    v.evaluate(&b.d.units, &[]).unwrap();
    b.run(&cadrs_core::commands::SetFeature {
        element: b.bench,
        feature: gap,
        kind: FeatureKind::Variable(v),
        label: "Variable".into(),
    });
    rel(z(&b), 12.0);
    b.h.undo(&mut b.d).unwrap();
    rel(z(&b), 7.0);
}

/// A copy of the Bench's tab grounds its own base, not the Bench's.
#[test]
fn a_copy_of_a_studio_grounds_its_own_parts() {
    let mut b = Bench::new();
    let copy = ElementId::new();
    b.run(&cadrs_core::commands::DuplicateElement {
        source: b.bench,
        id: copy,
    });
    let el = b.d.element(copy).unwrap();
    let own: Vec<_> = el.assembly.instances.iter().filter(|i| i.own).collect();
    assert_eq!(own.len(), 1);
    assert!(own.iter().all(|i| i.source.element() == copy));
    let occ = structure::occurrences(&b.d, el.assembly_model().unwrap());
    assert!(occ.iter().all(|o| o.element != b.bench), "{occ:?}");
}

/// A drawing's view of one part of a studio that places instances is that part's, and a view of
/// the whole studio is the assembly's.
#[test]
fn a_part_view_is_the_parts_in_a_studio_that_places() {
    use cadrs_drawing::{Drawing, NamedView, ObjectRef, Scale, View};
    let b = Bench::new();
    let part = ObjectRef {
        element: b.bench.0,
        part: Some((wh::BENCH_PART.feature.0, wh::BENCH_PART.index)),
    };
    let whole = ObjectRef {
        element: b.bench.0,
        part: None,
    };
    let mut d = Drawing::from_template(
        &cadrs_drawing::template::builtin("ANSI_A_MM.dwt").unwrap(),
        Some(part),
    );
    let src = cadrs_core::drawing_source::live_source(&b.d, b.bench).unwrap();
    let mut views = Vec::new();
    for r in [part, whole] {
        let mut v = View::base(r, NamedView::Top, Scale::new(1, 2), [140.0, 110.0]);
        v.source_hash = Some(src.hash_of(r.part).expect("the source has the view's hash"));
        d.sheets[0].views.push(v.clone());
        views.push(v);
    }
    d.sources.push(src);
    let g = cadrs_core::drawing_export::view_geometry(&b.d, &d, &views[0]).unwrap();
    assert_eq!(g.parts, vec![wh::BENCH_PART]);
    let g = cadrs_core::drawing_export::view_geometry(&b.d, &d, &views[1]).unwrap();
    assert_eq!(g.parts.len(), 2);
    assert!(cadrs_core::drawing_source::out_of_date(&b.d, &d).is_empty());
}

/// A studio's mass is its own part's and its placed plate's.
#[test]
fn a_studios_mass_has_its_own_part() {
    use cadrs_core::material;
    use cadrs_core::properties::{PropertyOwner, mass};
    let mut b = Bench::new();
    for (element, part) in [(b.bench, wh::BENCH_PART), (b.plate, wh::PLATE_PART)] {
        b.run(&cadrs_core::commands::SetPartMaterial {
            element,
            parts: vec![part],
            material: material::library("Steel"),
        });
    }
    let d = &b.d;
    let mut build = |e: ElementId| Some(rebuild::build(&d.element(e)?.part_features()));
    let mut of = |owner| mass(d, owner, &mut build).expect("every part has a material");
    let own = of(PropertyOwner::Part {
        element: b.bench,
        part: wh::BENCH_PART,
    });
    let plate = of(PropertyOwner::Part {
        element: b.plate,
        part: wh::PLATE_PART,
    });
    assert!(own > 0.0 && plate > 0.0);
    rel(
        of(PropertyOwner::Assembly { element: b.bench }),
        own + plate,
    );
}

/// A sketch started and cancelled in an Assembly of an earlier document leaves it one: the
/// file is as an earlier cadrs reads it. A feature that stays makes it a studio of both.
#[test]
fn a_cancelled_sketch_leaves_an_assembly_one() {
    use cadrs_core::commands::{AddSketch, DeleteFeature};
    use cadrs_core::store::{STUDIO_VERSION, written_version};
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/issue191_assembly_tests.ron"
    );
    let mut d = cadrs_core::Store::parse_document(&std::fs::read_to_string(path).unwrap())
        .unwrap()
        .document;
    let asm = d
        .elements
        .iter()
        .find(|e| matches!(e.kind, cadrs_core::ElementKind::Assembly) && !e.assembly.is_empty())
        .unwrap()
        .id;
    let mut h = History::default();
    let feature = cadrs_core::FeatureId(uuid::Uuid::from_u128(77));
    h.execute(
        &mut d,
        &AddSketch {
            element: asm,
            feature,
            plane: Some(cadrs_sketch::PlaneRef::Top),
        },
    )
    .unwrap();
    assert!(d.element(asm).unwrap().has_own_parts());
    assert_eq!(written_version(&d), STUDIO_VERSION);
    h.execute(
        &mut d,
        &DeleteFeature {
            element: asm,
            feature,
            label: "Cancel Sketch 1".into(),
        },
    )
    .unwrap();
    // (What it places stays listed: a studio, in a version 6 file.)
    assert!(!d.element(asm).unwrap().has_own_parts());
    assert_eq!(written_version(&d), STUDIO_VERSION);
    h.undo(&mut d).unwrap();
    assert!(d.element(asm).unwrap().has_own_parts());
}
