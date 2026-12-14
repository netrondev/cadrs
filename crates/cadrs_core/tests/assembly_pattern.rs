//! Linear, Circular and pattern-driven patterns of instances in an assembly.

use cadrs_core::assembly::commands::{DeleteInstances, DeleteMateFeatures, MoveInstances};
use cadrs_core::assembly::connector::{ConnectorFrame, MateConnector};
use cadrs_core::assembly::mate::{MateFeature, MateId, MateKind};
use cadrs_core::assembly::pattern::{
    self, AssemblyPattern, PatternSource, PatternType, SetPattern,
};
use cadrs_core::assembly::structure::solver_model;
use cadrs_core::assembly::{self, Assembly, InstanceId, Pose};
use cadrs_core::samples::flange as fl;
use cadrs_core::{Document, History};

const IN: f64 = 25.4;
const FEATURE: MateId = MateId::from_u128(0x9a77_0001);

fn model(doc: &Document) -> Assembly {
    doc.element(fl::ASSEMBLY)
        .unwrap()
        .assembly_model()
        .unwrap()
        .clone()
}

fn close(what: &str, got: f64, want: f64) {
    assert!((got - want).abs() < 1e-6, "{what}: got {got}, want {want}");
}

fn at(p: &Pose, x: f64, y: f64, z: f64) {
    close("x", p.translation[0], x);
    close("y", p.translation[1], y);
    close("z", p.translation[2], z);
}

fn new_pattern(
    t: PatternType,
    direction: MateConnector,
    count: u32,
    distance: f64,
) -> AssemblyPattern {
    AssemblyPattern {
        pattern_type: t,
        seeds: vec![fl::SCREW],
        direction,
        opposite: false,
        count,
        distance,
        equal_spacing: false,
        copies: Vec::new(),
        skipped: Vec::new(),
        source: None,
    }
}

/// Adds the pattern `p` as "Pattern 1" through its command; returns its copies' ids in order.
fn add(doc: &mut Document, h: &mut History, p: AssemblyPattern) -> Vec<InstanceId> {
    let asm = model(doc);
    let flat = solver_model(doc, &asm);
    let mut n = 0;
    let (p, instances) = pattern::plan(
        &asm,
        &flat,
        &fl::solids(doc),
        p,
        &[],
        |_, _| {
            n += 1;
            InstanceId::from_u128(0x9a77_1000 + n)
        },
        FEATURE,
    )
    .unwrap();
    let ids = p.instances().collect();
    h.execute(
        doc,
        &SetPattern {
            element: fl::ASSEMBLY,
            feature: MateFeature::new(FEATURE, "Pattern 1", MateKind::Pattern(p)),
            instances,
        },
    )
    .unwrap();
    ids
}

/// The flange document with the screw free (its mate deleted) and moved to `pose`.
fn free_screw(pose: Pose) -> (Document, History) {
    let mut doc = fl::document().unwrap();
    let mut h = History::default();
    h.execute(
        &mut doc,
        &DeleteMateFeatures {
            element: fl::ASSEMBLY,
            mates: vec![fl::FASTENED_1],
        },
    )
    .unwrap();
    move_to(&mut doc, &mut h, fl::SCREW, pose);
    (doc, h)
}

fn move_to(doc: &mut Document, h: &mut History, i: InstanceId, pose: Pose) {
    h.execute(
        doc,
        &MoveInstances {
            element: fl::ASSEMBLY,
            poses: vec![(i, pose)],
            label: "Move".into(),
        },
    )
    .unwrap();
}

fn axis(z: [f64; 3]) -> MateConnector {
    MateConnector::at(
        InstanceId::ORIGIN,
        ConnectorFrame::new([0.0; 3], z, [1.0, 0.0, 0.0]),
    )
}

#[test]
fn a_linear_pattern_copies_the_screw_and_holds_it_to_its_seed() {
    let mut doc = fl::document().unwrap();
    let mut h = History::default();
    let t = fl::THICKNESS * IN;
    let ids = add(
        &mut doc,
        &mut h,
        new_pattern(PatternType::Linear, axis([1.0, 0.0, 0.0]), 3, 50.0),
    );
    let asm = model(&doc);
    assert_eq!(ids.len(), 2);
    at(&asm.instance(ids[0]).unwrap().pose, 50.0, 0.0, t);
    at(&asm.instance(ids[1]).unwrap().pose, 100.0, 0.0, t);
    assert_eq!(
        ids.iter()
            .map(|i| asm.instance(*i).unwrap().index)
            .collect::<Vec<_>>(),
        vec![2, 3]
    );
    assert_eq!(asm.mate(FEATURE).unwrap().type_label(), "Linear pattern");
    // The solver holds them where they are, with no freedom left.
    let flat = solver_model(&doc, &asm);
    let solids = fl::solids(&doc);
    let sol = assembly::solve(&flat, &solids, &Default::default());
    assert!(sol.converged, "{}", sol.residual);
    assert!(sol.changed(&flat).is_empty(), "{:?}", sol.changed(&flat));
    let dofs = assembly::instance_dofs(&flat, &solids);
    assert!(
        ids.iter().all(|i| dofs.get(i).copied().unwrap_or(0) == 0),
        "{dofs:?}"
    );
    // Undo takes the copies and the feature away.
    h.undo(&mut doc).unwrap();
    let asm = model(&doc);
    assert!(asm.mate(FEATURE).is_none());
    assert!(ids.iter().all(|i| asm.instance(*i).is_none()));
}

#[test]
fn the_copies_follow_their_seed() {
    let t = fl::THICKNESS * IN;
    let (mut doc, mut h) = free_screw(Pose::translation([0.0, 0.0, t]));
    let ids = add(
        &mut doc,
        &mut h,
        new_pattern(PatternType::Linear, axis([0.0, 1.0, 0.0]), 3, 20.0),
    );
    move_to(
        &mut doc,
        &mut h,
        fl::SCREW,
        Pose::translation([10.0, 5.0, t]),
    );
    let asm = model(&doc);
    at(&asm.instance(ids[0]).unwrap().pose, 10.0, 25.0, t);
    at(&asm.instance(ids[1]).unwrap().pose, 10.0, 45.0, t);
    // Opposite: the other way along the direction.
    let f = asm.mate(FEATURE).unwrap().clone();
    let mut p = f.pattern().unwrap().clone();
    p.opposite = true;
    let flat = solver_model(&doc, &asm);
    let (p, instances) = pattern::plan(
        &asm,
        &flat,
        &fl::solids(&doc),
        p.clone(),
        &p.copies,
        |_, _| InstanceId::new(),
        FEATURE,
    )
    .unwrap();
    h.execute(
        &mut doc,
        &SetPattern {
            element: fl::ASSEMBLY,
            feature: MateFeature {
                kind: MateKind::Pattern(p),
                ..f
            },
            instances,
        },
    )
    .unwrap();
    let asm = model(&doc);
    at(&asm.instance(ids[0]).unwrap().pose, 10.0, -15.0, t);
    assert_eq!(asm.instances.len(), 4, "the copies kept their ids");
}

#[test]
fn a_circular_pattern_turns_the_copies_about_its_axis() {
    let t = fl::THICKNESS * IN;
    let r = fl::BOLT_R * IN;
    let (mut doc, mut h) = free_screw(Pose::translation([r, 0.0, t]));
    let mut p = new_pattern(
        PatternType::Circular,
        axis([0.0, 0.0, 1.0]),
        4,
        std::f64::consts::TAU,
    );
    p.equal_spacing = true;
    let ids = add(&mut doc, &mut h, p);
    let asm = model(&doc);
    assert_eq!(ids.len(), 3);
    at(&asm.instance(ids[0]).unwrap().pose, 0.0, r, t);
    at(&asm.instance(ids[1]).unwrap().pose, -r, 0.0, t);
    at(&asm.instance(ids[2]).unwrap().pose, 0.0, -r, t);
    // Turned with the pattern: the copy at 90° has its X along the assembly's Y.
    close(
        "rotation",
        asm.instance(ids[0]).unwrap().pose.rotation[1][0],
        1.0,
    );
}

#[test]
fn a_pattern_driven_pattern_follows_the_part_s_pattern() {
    let t = fl::THICKNESS * IN;
    let r = fl::BOLT_R * IN;
    let (mut doc, mut h) = free_screw(Pose::translation([r, 0.0, t]));
    // The flange's bolt circle as a part pattern would give it: five turns of 60° about Z.
    let motions: Vec<Pose> = (1..6)
        .map(|k| Pose::rotation_about([0.0; 3], [0.0, 0.0, 1.0], (k as f64 * 60.0).to_radians()))
        .collect();
    let mut p = new_pattern(
        PatternType::Feature,
        MateConnector::at(fl::FLANGE, ConnectorFrame::default()),
        6,
        1.0,
    );
    p.source = Some(PatternSource {
        feature: cadrs_core::FeatureId::from_u128(0x77),
        motions,
    });
    let ids = add(&mut doc, &mut h, p);
    assert_eq!(ids.len(), 5);
    let asm = model(&doc);
    for (k, i) in ids.iter().enumerate() {
        let a = ((k + 1) as f64 * 60.0).to_radians();
        at(&asm.instance(*i).unwrap().pose, r * a.cos(), r * a.sin(), t);
    }
    // The part moved: the copies go with its pattern (the seed stays).
    move_to(
        &mut doc,
        &mut h,
        fl::FLANGE,
        Pose::translation([5.0, 0.0, 0.0]),
    );
    let asm = model(&doc);
    let a = 180f64.to_radians();
    at(
        &asm.instance(ids[2]).unwrap().pose,
        5.0 + (r - 5.0) * a.cos(),
        0.0,
        t,
    );
}

#[test]
fn deleting_copies_seeds_and_the_feature() {
    let mut doc = fl::document().unwrap();
    let mut h = History::default();
    let ids = add(
        &mut doc,
        &mut h,
        new_pattern(PatternType::Linear, axis([1.0, 0.0, 0.0]), 4, 30.0),
    );
    // A copy deleted on its own leaves its slot out.
    h.execute(
        &mut doc,
        &DeleteInstances {
            element: fl::ASSEMBLY,
            instances: vec![ids[1]],
        },
    )
    .unwrap();
    let asm = model(&doc);
    let p = asm.mate(FEATURE).unwrap().pattern().unwrap();
    assert_eq!(
        p.copies.iter().map(|c| c.step).collect::<Vec<_>>(),
        vec![1, 3]
    );
    assert_eq!(p.skipped, vec![(fl::SCREW, 2)], "a skipped place");
    // Planned again (an Edit…), the place stays empty; un-skipped, it is filled.
    let steps = |p: &AssemblyPattern| p.copies.iter().map(|c| c.step).collect::<Vec<_>>();
    let solids = fl::solids(&doc);
    let flat0 = solver_model(&doc, &asm);
    let (q, _) = pattern::plan(
        &asm,
        &flat0,
        &solids,
        p.clone(),
        &p.copies,
        |_, _| InstanceId::new(),
        FEATURE,
    )
    .unwrap();
    assert_eq!(steps(&q), vec![1, 3]);
    let mut r = p.clone();
    r.skipped.clear();
    let (q, _) = pattern::plan(
        &asm,
        &flat0,
        &solids,
        r,
        &p.copies,
        |_, _| InstanceId::new(),
        FEATURE,
    )
    .unwrap();
    assert_eq!(steps(&q), vec![1, 2, 3]);
    let flat = solver_model(&doc, &asm);
    let expanded = assembly::resolve_local_connectors(&flat, &fl::solids(&doc));
    assert_eq!(
        expanded
            .mates
            .iter()
            .filter(|m| m.name.starts_with("Pattern 1"))
            .count(),
        2,
        "a tie per copy"
    );
    h.undo(&mut doc).unwrap();
    // The feature deleted takes its copies.
    h.execute(
        &mut doc,
        &DeleteMateFeatures {
            element: fl::ASSEMBLY,
            mates: vec![FEATURE],
        },
    )
    .unwrap();
    assert_eq!(model(&doc).instances.len(), 2);
    h.undo(&mut doc).unwrap();
    // So does the seed.
    h.execute(
        &mut doc,
        &DeleteInstances {
            element: fl::ASSEMBLY,
            instances: vec![fl::SCREW],
        },
    )
    .unwrap();
    let asm = model(&doc);
    assert_eq!(asm.instances.len(), 1);
    assert!(asm.mate(FEATURE).is_none());
}

#[test]
fn a_pattern_on_a_deleted_instance_s_edge_keeps_its_direction() {
    let t = fl::THICKNESS * IN;
    let (mut doc, mut h) = free_screw(Pose::translation([0.0, 0.0, t]));
    // Along the flange's own X, the flange turned a quarter about Z: the assembly's Y.
    let p = new_pattern(
        PatternType::Linear,
        MateConnector::at(
            fl::FLANGE,
            ConnectorFrame::new([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]),
        ),
        2,
        10.0,
    );
    move_to(
        &mut doc,
        &mut h,
        fl::FLANGE,
        Pose::rotation_about([0.0; 3], [0.0, 0.0, 1.0], std::f64::consts::FRAC_PI_2),
    );
    let ids = add(&mut doc, &mut h, p);
    at(&model(&doc).instance(ids[0]).unwrap().pose, 0.0, 10.0, t);
    h.execute(
        &mut doc,
        &DeleteInstances {
            element: fl::ASSEMBLY,
            instances: vec![fl::FLANGE],
        },
    )
    .unwrap();
    let asm = model(&doc);
    let p = asm.mate(FEATURE).unwrap().pattern().unwrap();
    assert!(p.direction.is_origin());
    move_to(
        &mut doc,
        &mut h,
        fl::SCREW,
        Pose::translation([1.0, 0.0, t]),
    );
    at(&model(&doc).instance(ids[0]).unwrap().pose, 1.0, 10.0, t);
}

/// #843: editing a pattern makes its copies again; a copy that stays keeps its Hide and its
/// Disable.
#[test]
fn an_edited_pattern_keeps_its_copies_hidden_and_disabled() {
    use cadrs_core::assembly::commands::{SetInstancesDisabled, SetInstancesHidden};
    let mut doc = fl::document().unwrap();
    let mut h = History::default();
    let ids = add(
        &mut doc,
        &mut h,
        new_pattern(PatternType::Linear, axis([1.0, 0.0, 0.0]), 3, 50.0),
    );
    h.execute(
        &mut doc,
        &SetInstancesDisabled {
            element: fl::ASSEMBLY,
            instances: vec![ids[0]],
            disabled: true,
        },
    )
    .unwrap();
    h.execute(
        &mut doc,
        &SetInstancesHidden {
            element: fl::ASSEMBLY,
            instances: vec![ids[1]],
            hidden: true,
        },
    )
    .unwrap();
    // A fourth copy, 40 mm apart: the first two copies are made again, with the same ids.
    let again = add(
        &mut doc,
        &mut h,
        new_pattern(PatternType::Linear, axis([1.0, 0.0, 0.0]), 4, 40.0),
    );
    assert_eq!(again[..2], ids[..]);
    let asm = model(&doc);
    let (a, b, c) = (
        asm.instance(again[0]).unwrap(),
        asm.instance(again[1]).unwrap(),
        asm.instance(again[2]).unwrap(),
    );
    at(&a.pose, 40.0, 0.0, fl::THICKNESS * IN);
    assert!(a.disabled && !a.hidden);
    assert!(b.hidden && !b.disabled);
    assert!(!c.hidden && !c.disabled);
}
