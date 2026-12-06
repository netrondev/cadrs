//! One kind of studio: a Part Studio that also holds instances and mates, its own parts as
//! ground for them, and such a studio placed in another as a subassembly.

use std::collections::HashMap;
use std::sync::Arc;

use cadrs_core::assembly::commands::{
    AddMateFeature, DeleteMateFeatures, GroundOwnParts, InsertInstance,
};
use cadrs_core::assembly::mate::{Mate, MateFeature, MateId, MateKind, MateType};
use cadrs_core::assembly::structure::{self, occurrences, own_part_instance};
use cadrs_core::assembly::{self, Instance, InstanceId, InstanceSource, Pose};
use cadrs_core::commands::{AddElement, NewElementKind};
use cadrs_core::samples::flange as fl;
use cadrs_core::{Document, ElementId, History};

const IN: f64 = 25.4;
const SCREW: InstanceId = InstanceId::from_u128(0x5701);
const MATE: MateId = MateId::from_u128(0x5702);
const TOP: ElementId = ElementId::from_u128(0x5703);
const SUB: InstanceId = InstanceId::from_u128(0x5704);

fn builds(doc: &Document) -> HashMap<ElementId, Arc<cadrs_core::rebuild::Build>> {
    doc.elements
        .iter()
        .filter(|e| !e.features().is_empty())
        .map(|e| (e.id, cadrs_core::rebuild::build(e.features())))
        .collect()
}

/// The flange sample with the screw placed in the flange's own Part Studio, loose above it.
fn flange_with_screw() -> (Document, History) {
    let mut doc = fl::document().unwrap();
    let mut h = History::default();
    h.execute(
        &mut doc,
        &InsertInstance {
            element: fl::FLANGE_STUDIO,
            instance: Instance::new(
                SCREW,
                InstanceSource::Part {
                    element: fl::SCREW_STUDIO,
                    part: fl::SCREW_PART,
                },
                Pose::translation([10.0, 5.0, 40.0]),
            ),
        },
    )
    .unwrap();
    (doc, h)
}

/// Fastens the screw into the flange's centre hole, the flange being the studio's own part.
fn fasten(doc: &mut Document, h: &mut History) {
    let ground = own_part_instance(fl::FLANGE_PART);
    h.execute(
        doc,
        &GroundOwnParts {
            element: fl::FLANGE_STUDIO,
            parts: vec![fl::FLANGE_PART],
        },
    )
    .unwrap();
    let b = builds(doc);
    let el = doc.element(fl::FLANGE_STUDIO).unwrap();
    let asm = el.assembly_model().unwrap();
    let solids = assembly::occurrence_solids(doc, asm, |e| b.get(&e).cloned());
    let mut a = fl::rim_connector(SCREW, &solids[&SCREW], [0.0, 0.0, 0.0], -1.0).unwrap();
    let c = fl::rim_connector(ground, &solids[&ground], [0.0, 0.0, fl::THICKNESS], 1.0).unwrap();
    a.flip = a.local_frame(Some(&solids[&SCREW])).z[2] * c.local_frame(Some(&solids[&ground])).z[2]
        < 0.0;
    let f = MateFeature::new(
        MATE,
        "Fastened 1",
        MateKind::Mate(Mate::new(MateType::Fastened, a, c)),
    );
    let mut model = structure::solver_model(doc, asm);
    model.mates.push(f.clone());
    let sol = assembly::solve(&model, &solids, &Default::default());
    assert!(sol.converged, "residual {:e}", sol.residual);
    h.execute(
        doc,
        &AddMateFeature {
            element: fl::FLANGE_STUDIO,
            feature: f,
            poses: sol.changed(&model),
        },
    )
    .unwrap();
}

#[test]
fn a_part_studio_holds_instances_beside_its_parts() {
    let (doc, _) = flange_with_screw();
    let el = doc.element(fl::FLANGE_STUDIO).unwrap();
    assert!(el.has_own_parts());
    let asm = el.assembly_model().expect("instances");
    assert_eq!(asm.instances.len(), 1);
    // Its parts: the flange it builds, then the screw placed in it.
    let b = builds(&doc);
    let (parts, _) = assembly::studio_parts(&doc, el, |e| b.get(&e).cloned());
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0].id, fl::FLANGE_PART);
    assert_eq!(parts[1].id, SCREW.part_id());
    // A studio without instances still reads as a Part Studio.
    assert!(
        doc.element(fl::SCREW_STUDIO)
            .unwrap()
            .assembly_model()
            .is_none()
    );
}

#[test]
fn a_studio_cant_hold_an_instance_of_its_own_part() {
    let (mut doc, mut h) = flange_with_screw();
    let err = h.execute(
        &mut doc,
        &InsertInstance {
            element: fl::FLANGE_STUDIO,
            instance: Instance::new(
                InstanceId::from_u128(9),
                InstanceSource::Part {
                    element: fl::FLANGE_STUDIO,
                    part: fl::FLANGE_PART,
                },
                Pose::IDENTITY,
            ),
        },
    );
    assert!(err.is_err());
}

#[test]
fn a_mate_holds_an_instance_on_the_studios_own_part() {
    let (mut doc, mut h) = flange_with_screw();
    fasten(&mut doc, &mut h);
    let el = doc.element(fl::FLANGE_STUDIO).unwrap();
    let asm = el.assembly_model().unwrap();
    // The screw sits in the centre hole, on the flange's top face.
    let t = asm.instance(SCREW).unwrap().pose.translation;
    assert!(t[0].abs() < 1e-6 && t[1].abs() < 1e-6, "{t:?}");
    assert!((t[2] - fl::THICKNESS * IN).abs() < 1e-6, "{t:?}");
    // The flange is ground for the mate, and is not a second part of the view.
    let ground = asm.instance(own_part_instance(fl::FLANGE_PART)).unwrap();
    assert!(ground.own && ground.fixed);
    assert_eq!(asm.placed().count(), 1);
    let b = builds(&doc);
    let (parts, _) = assembly::studio_parts(&doc, el, |e| b.get(&e).cloned());
    assert_eq!(parts.len(), 2);
    // Without its mate, the ground goes.
    h.execute(
        &mut doc,
        &DeleteMateFeatures {
            element: fl::FLANGE_STUDIO,
            mates: vec![MATE],
        },
    )
    .unwrap();
    let asm = &doc.element(fl::FLANGE_STUDIO).unwrap().assembly;
    assert!(asm.instances.iter().all(|i| !i.own));
    h.undo(&mut doc).unwrap();
    assert!(
        doc.element(fl::FLANGE_STUDIO)
            .unwrap()
            .assembly
            .instances
            .iter()
            .any(|i| i.own)
    );
}

#[test]
fn a_studio_placed_in_another_brings_its_parts_and_instances() {
    let (mut doc, mut h) = flange_with_screw();
    fasten(&mut doc, &mut h);
    let mut sub = Instance::new(
        SUB,
        InstanceSource::Assembly {
            element: fl::FLANGE_STUDIO,
        },
        Pose::translation([100.0, 0.0, 0.0]),
    );
    sub.parts = vec![fl::FLANGE_PART];
    h.execute(
        &mut doc,
        &AddElement {
            id: TOP,
            kind: NewElementKind::PartStudio,
            name: Some("Top".into()),
            after: None,
        },
    )
    .unwrap();
    h.execute(
        &mut doc,
        &InsertInstance {
            element: TOP,
            instance: sub,
        },
    )
    .unwrap();
    let top = doc.element(TOP).unwrap();
    let occ = occurrences(&doc, top.assembly_model().unwrap());
    // The screw and the flange, once each (the flange is also the child's ground).
    assert_eq!(occ.len(), 2, "{occ:#?}");
    assert!(occ.iter().all(|o| !o.own && o.top == SUB));
    let b = builds(&doc);
    let (parts, _) = assembly::studio_parts(&doc, top, |e| b.get(&e).cloned());
    assert_eq!(parts.len(), 2);
    for p in &parts {
        let c = p.mass.as_ref().unwrap().center_of_mass;
        assert!((c.x - 100.0).abs() < 30.0, "{}: {c:?}", p.name);
    }
    // A studio can't be placed inside itself, directly or through another.
    let again = Instance::new(
        InstanceId::from_u128(11),
        InstanceSource::Assembly { element: TOP },
        Pose::IDENTITY,
    );
    assert!(
        h.execute(
            &mut doc,
            &InsertInstance {
                element: fl::FLANGE_STUDIO,
                instance: again,
            },
        )
        .is_err()
    );
}

#[test]
fn an_assembly_of_an_earlier_document_takes_features() {
    // The flange sample's Assembly tab, with its instances and mates.
    let mut doc = fl::document().unwrap();
    let mut h = History::default();
    let asm = doc
        .elements
        .iter()
        .find(|e| matches!(e.kind, cadrs_core::ElementKind::Assembly))
        .expect("the sample's assembly")
        .id;
    let before = doc.element(asm).unwrap().assembly.clone();
    assert!(!before.instances.is_empty());
    h.execute(
        &mut doc,
        &cadrs_core::commands::AddSketch {
            element: asm,
            feature: cadrs_core::FeatureId::new(),
            plane: None,
        },
    )
    .unwrap();
    let el = doc.element(asm).unwrap();
    assert_eq!(el.features().len(), 1);
    assert_eq!(el.assembly_model(), Some(&before));
    // Undo gives the assembly back as it was.
    h.undo(&mut doc).unwrap();
    assert!(matches!(
        doc.element(asm).unwrap().kind,
        cadrs_core::ElementKind::Assembly
    ));
}
