//! **Free instances** (#857): the instances of an assembly that are not fixed and can still
//! move, with how many degrees of freedom they have left and how many mates hold them, and the
//! standard fasteners among them that no mate seats on another instance ("unseated": dropped in
//! and never mated). A read-only check, so a forgotten mate is found without scrolling the
//! Instances list or dragging things to see what moves.
//!
//! The degrees of freedom are the solver's ([`super::instance_dofs`]); [`instance_dof`] reads an
//! instance's count from them the way the Instances list's triad icons do.

use std::collections::{HashMap, HashSet};

use super::mate::MateKind;
use super::{Assembly, Instance, InstanceId};
use crate::document::Document;

/// One instance that can still move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreeInstance {
    pub instance: InstanceId,
    /// Its degrees of freedom left, 1 to 6.
    pub dof: u32,
    /// The mates (constraints) that hold it: the Mate features naming it or one of its parts,
    /// and the copies of a Replicate's seed mate on either side (groups and patterns are not
    /// counted).
    pub mates: usize,
    /// A standard fastener (standard content, [`super::standard::standard_of`]).
    pub fastener: bool,
    /// A fastener that no mate, group or Replicate joins to another instance (a pattern copy
    /// as its seed is): it sits wherever it was dropped. A mate to the assembly's origin or to
    /// a suppressed instance doesn't seat it in a part.
    pub unseated: bool,
}

/// The report: the free instances in the assembly's instance order, and how many are unseated
/// fasteners (the summary line's "5 free instances, 2 unseated fasteners").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FreeReport {
    pub free: Vec<FreeInstance>,
    pub unseated: usize,
}

/// The degrees of freedom `inst` (a top-level instance) has left, from the solver's counts
/// `dofs` ([`super::instance_dofs`] of the assembly's solver model), as the Instances list's
/// triad icons show them: 0 when fixed; an instance the counts don't list has its six (nothing
/// ties it). A subassembly or rigid studio reads its first occurrence's count (a rigid one moves
/// as that part does; a flexible one's parts move on their own, and the first stands for it);
/// when the counts don't list that occurrence, a rigid one has six and a flexible one none.
pub fn instance_dof(doc: &Document, inst: &Instance, dofs: &HashMap<InstanceId, u32>) -> u32 {
    if inst.fixed {
        return 0;
    }
    if inst.source.is_composite() {
        // Its own occurrences only (not the whole assembly's: a grid of thousands of robots
        // worked all of them out for one row).
        let one = Assembly {
            instances: std::iter::once(inst.clone()).collect(),
            ..Default::default()
        };
        return super::structure::occurrences(doc, &one)
            .first()
            .and_then(|o| dofs.get(&o.id).copied())
            .unwrap_or(if inst.flexible { 0 } else { 6 });
    }
    dofs.get(&inst.id).copied().unwrap_or(6)
}

/// The free instances of `asm` (a tab of `doc`) among its top-level instances, or among
/// `among` when given (the selection): every one that is not suppressed or fixed and has
/// degrees of freedom left by `dofs` ([`instance_dof`]), including those with no mate at all.
pub fn free_instances(
    doc: &Document,
    asm: &Assembly,
    dofs: &HashMap<InstanceId, u32>,
    among: Option<&[InstanceId]>,
) -> FreeReport {
    // Who each instance is joined to by a mate (itself, the origin and suppressed instances
    // aside: they don't seat it in a part), and how many mates hold it: one pass over the
    // features, with what the solver ties together ([`super::solver`]'s rule).
    let top_ids: HashSet<InstanceId> = asm.instances.iter().map(|i| i.id).collect();
    let gone: HashSet<InstanceId> = asm
        .instances
        .iter()
        .filter(|i| i.suppressed)
        .map(|i| i.id)
        .collect();
    // A mate on a part inside a subassembly or a multi-part studio instance names that part's
    // occurrence: it holds the top-level instance the occurrence belongs to. (Only looked up
    // when some mate names one.)
    let named = |f: &super::mate::MateFeature| -> Vec<InstanceId> {
        let mut v = f.instances();
        if let MateKind::Replicate(r) = &f.kind {
            v.extend(r.targets.iter().map(|c| c.instance));
        }
        v
    };
    let nested = asm.mates.iter().any(|f| {
        named(f)
            .iter()
            .any(|i| *i != InstanceId::ORIGIN && !top_ids.contains(i))
    });
    let occurrence_top: HashMap<InstanceId, InstanceId> = if nested {
        super::structure::occurrences(doc, asm)
            .into_iter()
            .map(|o| (o.id, o.top))
            .collect()
    } else {
        HashMap::new()
    };
    // The top-level instance a named id is of, if it is a part that seats something.
    let top = |i: &InstanceId| -> Option<InstanceId> {
        let t = if top_ids.contains(i) {
            *i
        } else {
            *occurrence_top.get(i)?
        };
        (!gone.contains(&t)).then_some(t)
    };
    let mut mates: HashMap<InstanceId, usize> = HashMap::new();
    let mut joined: HashSet<InstanceId> = HashSet::new();
    // (A pattern's copies follow their seeds: seated when the seed is, after this pass.)
    let mut copies: Vec<(InstanceId, InstanceId)> = Vec::new();
    for f in asm.mates.iter().filter(|f| !f.suppressed) {
        match &f.kind {
            MateKind::Mate(_) | MateKind::Group { .. } => {
                let tops: Vec<InstanceId> = f.instances().iter().filter_map(&top).collect();
                for (k, id) in tops.iter().enumerate() {
                    // (Once per feature, though it may name two of its parts.)
                    if tops[..k].contains(id) {
                        continue;
                    }
                    if matches!(f.kind, MateKind::Mate(_)) {
                        *mates.entry(*id).or_default() += 1;
                    }
                    if tops.iter().any(|o| o != id) {
                        joined.insert(*id);
                    }
                }
            }
            // A Replicate's copies are each held by a copy of the seed mate, to its target
            // (they are not stored as mates of their own), while the seed mate holds: a
            // suppressed or missing one gives no copies ([`super::replicate::expand`]).
            MateKind::Replicate(r) => {
                let Some(seed) = asm
                    .mate(r.seed_mate)
                    .filter(|m| !m.suppressed)
                    .and_then(|m| m.mate())
                else {
                    continue;
                };
                for (k, (copy, target)) in r.instances.iter().zip(&r.targets).enumerate() {
                    // (A copy `expand` doesn't make holds nothing.)
                    if super::replicate::copy_mate(r, seed, k).is_none() {
                        continue;
                    }
                    // Both sides, as a stored mate's: the copy, and what it is mated to.
                    *mates.entry(*copy).or_default() += 1;
                    if let Some(t) = top(&target.instance).filter(|t| t != copy) {
                        *mates.entry(t).or_default() += 1;
                        joined.insert(*copy);
                        joined.insert(t);
                    }
                }
            }
            MateKind::Pattern(p) => copies.extend(p.copies.iter().map(|c| (c.instance, c.seed))),
            _ => {}
        }
    }
    for (copy, seed) in copies {
        if joined.contains(&seed) {
            joined.insert(copy);
        }
    }
    let among: Option<HashSet<InstanceId>> = among.map(|a| a.iter().copied().collect());
    let mut out = FreeReport::default();
    for inst in asm
        .instances
        .iter()
        .filter(|i| among.as_ref().is_none_or(|a| a.contains(&i.id)))
        .filter(|i| !i.suppressed && !i.fixed)
    {
        let dof = instance_dof(doc, inst, dofs);
        if dof == 0 {
            continue;
        }
        // (Standard content whose component the library no longer has is still a fastener:
        // the library holds nothing else.)
        let fastener = super::standard::standard_of(doc, &inst.source).is_some_and(|p| {
            p.spec
                .component_def()
                .is_none_or(|(_, c)| c.kind.is_fastener())
        });
        let unseated = fastener && !joined.contains(&inst.id);
        out.unseated += usize::from(unseated);
        out.free.push(FreeInstance {
            instance: inst.id,
            dof,
            mates: mates.get(&inst.id).copied().unwrap_or(0),
            fastener,
            unseated,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::connector::{ConnectorFrame, MateConnector};
    use super::super::mate::{Mate, MateFeature, MateId, MateType};
    use super::super::standard::{StandardPart, StandardSpec};
    use super::super::{InstanceSource, Pose};
    use super::*;
    use crate::ids::{ElementId, FeatureId, PartId};

    fn id(n: u128) -> InstanceId {
        InstanceId::from_u128(n)
    }

    fn block(n: u128) -> Instance {
        let source = InstanceSource::Part {
            element: ElementId::from_u128(1),
            part: PartId {
                feature: FeatureId::from_u128(1),
                index: 0,
            },
        };
        Instance::new(id(n), source, Pose::IDENTITY)
    }

    fn mate(n: u128, a: InstanceId, b: InstanceId) -> MateFeature {
        let c = |i| MateConnector::at(i, ConnectorFrame::default());
        let m = Mate::new(MateType::Fastened, c(a), c(b));
        MateFeature::new(MateId::from_u128(n), "Fastened", MateKind::Mate(m))
    }

    /// A document with one standard screw configuration, and an instance of it.
    fn with_screw() -> (Document, InstanceSource) {
        let mut doc = Document::new("Free");
        let spec =
            StandardSpec::new("ANSI inch", "Bolts & screws", "Hex bolts", "Hex cap screw").unwrap();
        let part = StandardPart::new(&spec).unwrap();
        let source = part.source();
        doc.standard_content.push(part);
        (doc, source)
    }

    #[test]
    fn lists_what_can_move_with_its_dof_and_mates() {
        // #857: one fixed, one fully mated (0 DOF), one unmated (not counted: its six) and one
        // mated with 1 DOF left (a revolute's turn): the unmated and the 1-DOF ones are free.
        let doc = Document::new("Free");
        let mut asm = Assembly::default();
        let mut fixed = block(1);
        fixed.fixed = true;
        asm.instances = vec![fixed, block(2), block(3), block(4)].into();
        asm.mates = vec![mate(1, id(1), id(2)), mate(2, id(1), id(4))].into();
        let dofs = HashMap::from([(id(1), 0), (id(2), 0), (id(4), 1)]);
        let r = free_instances(&doc, &asm, &dofs, None);
        let got: Vec<(InstanceId, u32, usize)> = r
            .free
            .iter()
            .map(|f| (f.instance, f.dof, f.mates))
            .collect();
        assert_eq!(got, vec![(id(3), 6, 0), (id(4), 1, 1)]);
        assert_eq!(r.unseated, 0);
        // Among the selection only; suppressed ones are left out.
        let r = free_instances(&doc, &asm, &dofs, Some(&[id(4)]));
        assert_eq!(
            r.free.iter().map(|f| f.instance).collect::<Vec<_>>(),
            vec![id(4)]
        );
        // A selection of a fixed and a fully mated instance: nothing free.
        assert!(
            free_instances(&doc, &asm, &dofs, Some(&[id(1), id(2)]))
                .free
                .is_empty()
        );
        asm.instances[2].suppressed = true;
        let r = free_instances(&doc, &asm, &dofs, None);
        assert_eq!(
            r.free.iter().map(|f| f.instance).collect::<Vec<_>>(),
            vec![id(4)]
        );
    }

    #[test]
    fn a_screw_dropped_in_without_a_mate_is_unseated() {
        let (doc, screw) = with_screw();
        let mut asm = Assembly::default();
        asm.instances = vec![block(1)].into();
        // Dropped in: no mate.
        asm.instances
            .push(Instance::new(id(10), screw, Pose::IDENTITY));
        // Mated to the origin only: still not seated in a part.
        asm.instances
            .push(Instance::new(id(11), screw, Pose::IDENTITY));
        // Mated to the block: seated (here with a turn left, a revolute's, so it is listed).
        asm.instances
            .push(Instance::new(id(12), screw, Pose::IDENTITY));
        asm.mates = vec![mate(1, id(11), InstanceId::ORIGIN), mate(2, id(12), id(1))].into();
        let dofs = HashMap::from([(id(11), 1), (id(12), 1), (id(1), 6)]);
        let r = free_instances(&doc, &asm, &dofs, None);
        let row = |n| r.free.iter().find(|f| f.instance == id(n)).unwrap();
        assert!(!row(1).fastener && !row(1).unseated);
        assert!(row(10).fastener && row(10).unseated && row(10).dof == 6);
        assert!(row(11).unseated && row(11).mates == 1);
        assert!(row(12).fastener && !row(12).unseated);
        assert_eq!(r.unseated, 2);
        // A suppressed mate holds nothing: the seated screw is unseated again.
        asm.mates[1].suppressed = true;
        assert_eq!(free_instances(&doc, &asm, &dofs, None).unseated, 3);
    }

    #[test]
    fn replicated_and_patterned_copies_are_seated_like_their_seed() {
        // A screw mated to a block with a turn left (1 DOF), replicated onto two more places on
        // the block, and patterned once: the copies are free (their turns) but seated, each
        // Replicate copy held by its copy of the seed mate. A copy replicated onto a suppressed
        // instance is not seated.
        let (doc, screw) = with_screw();
        let mut asm = Assembly::default();
        let mut gone = block(2);
        gone.suppressed = true;
        let screws = [10, 11, 12, 13, 14].map(|n| Instance::new(id(n), screw, Pose::IDENTITY));
        asm.instances = [vec![block(1), gone], screws.to_vec()].concat().into();
        let at = |i| MateConnector::at(i, ConnectorFrame::default());
        asm.mates = vec![
            mate(1, id(10), id(1)),
            MateFeature::new(
                MateId::from_u128(2),
                "Replicate 1",
                MateKind::Replicate(super::super::replicate::Replicate {
                    seed: id(10),
                    seed_mate: MateId::from_u128(1),
                    targets: vec![at(id(1)), at(id(1)), at(id(2))],
                    instances: vec![id(11), id(12), id(14)],
                }),
            ),
            MateFeature::new(
                MateId::from_u128(3),
                "Linear pattern 1",
                MateKind::Pattern(super::super::pattern::AssemblyPattern {
                    pattern_type: super::super::pattern::PatternType::Linear,
                    seeds: vec![id(10)],
                    direction: at(id(1)),
                    opposite: false,
                    count: 2,
                    distance: 10.0,
                    equal_spacing: false,
                    copies: vec![super::super::pattern::PatternCopy {
                        seed: id(10),
                        step: 1,
                        instance: id(13),
                    }],
                    skipped: Vec::new(),
                    source: None,
                }),
            ),
        ]
        .into();
        let dofs = HashMap::from([
            (id(1), 6),
            (id(10), 1),
            (id(11), 1),
            (id(12), 1),
            (id(13), 1),
            (id(14), 1),
        ]);
        let r = free_instances(&doc, &asm, &dofs, None);
        let row = |n| r.free.iter().find(|f| f.instance == id(n)).unwrap();
        for n in [10, 11, 12, 13] {
            assert!(
                row(n).fastener && !row(n).unseated,
                "screw {n}: {:?}",
                row(n)
            );
        }
        assert_eq!((row(11).mates, row(13).mates), (1, 0));
        // The block holds the seed mate and the two copies onto it.
        assert_eq!(row(1).mates, 3);
        assert!(row(14).unseated);
        assert_eq!(r.unseated, 1);
        // The seed mate suppressed: the Replicate makes no copies, so they hold nothing (and the
        // pattern copy follows its now unseated seed).
        asm.mates[0].suppressed = true;
        let r = free_instances(&doc, &asm, &dofs, None);
        let row = |n| r.free.iter().find(|f| f.instance == id(n)).unwrap();
        for n in [10, 11, 12, 13] {
            assert!(row(n).unseated, "screw {n}");
        }
        assert_eq!(row(11).mates, 0);
    }

    #[test]
    fn a_mate_on_a_part_inside_a_subassembly_holds_the_subassembly() {
        // A subassembly (one block inside) whose block is mated to a top-level screw: the mate
        // names the block's occurrence, and counts for the subassembly's row; the screw is
        // seated by it. Suppress the subassembly and the screw is loose again.
        let (mut doc, screw) = with_screw();
        let mut sub = crate::document::Element::assembly("Sub");
        sub.assembly.instances = vec![block(1)].into();
        let sub_id = sub.id;
        doc.elements.push(sub);
        let mut asm = Assembly::default();
        asm.instances = vec![
            Instance::new(
                id(20),
                InstanceSource::Assembly { element: sub_id },
                Pose::IDENTITY,
            ),
            Instance::new(id(10), screw, Pose::IDENTITY),
        ]
        .into();
        let inner = super::super::structure::occurrences(&doc, &asm)
            .into_iter()
            .find(|o| o.top == id(20))
            .unwrap()
            .id;
        assert_ne!(inner, id(20));
        asm.mates = vec![mate(1, id(10), inner)].into();
        let dofs = HashMap::from([(inner, 1), (id(10), 1)]);
        let r = free_instances(&doc, &asm, &dofs, None);
        let row = |n| {
            r.free
                .iter()
                .find(|f| f.instance == id(n))
                .cloned()
                .unwrap()
        };
        assert_eq!(row(20).mates, 1);
        assert!(!row(10).unseated);
        asm.instances[0].suppressed = true;
        assert_eq!(free_instances(&doc, &asm, &dofs, None).unseated, 1);
    }

    #[test]
    fn a_subassembly_reads_its_first_occurrence() {
        // A subassembly instance holding one block: its count is the block occurrence's when
        // the solver counted it; uncounted, a rigid one has six and a flexible one none.
        let mut doc = Document::new("Free");
        let mut sub = crate::document::Element::assembly("Sub");
        sub.assembly.instances = vec![block(1)].into();
        let sub_id = sub.id;
        doc.elements.push(sub);
        let mut top = Instance::new(
            id(20),
            InstanceSource::Assembly { element: sub_id },
            Pose::IDENTITY,
        );
        let one = Assembly {
            instances: vec![top.clone()].into(),
            ..Default::default()
        };
        let first = super::super::structure::occurrences(&doc, &one)[0].id;
        assert_eq!(instance_dof(&doc, &top, &HashMap::from([(first, 1)])), 1);
        assert_eq!(instance_dof(&doc, &top, &HashMap::new()), 6);
        top.flexible = true;
        assert_eq!(instance_dof(&doc, &top, &HashMap::new()), 0);
        top.fixed = true;
        assert_eq!(instance_dof(&doc, &top, &HashMap::from([(first, 1)])), 0);
    }

    #[test]
    fn a_group_seats_a_fastener_too() {
        let (doc, screw) = with_screw();
        let mut asm = Assembly::default();
        asm.instances = vec![block(1), Instance::new(id(10), screw, Pose::IDENTITY)].into();
        asm.mates = vec![MateFeature::new(
            MateId::from_u128(1),
            "Group 1",
            MateKind::Group {
                instances: vec![id(1), id(10)],
            },
        )]
        .into();
        // The group moves as one, six DOF left together: both listed, the screw seated, and the
        // group not counted as a mate.
        let r = free_instances(&doc, &asm, &HashMap::new(), None);
        assert_eq!(r.free.len(), 2);
        assert_eq!(r.unseated, 0);
        assert!(r.free.iter().all(|f| f.mates == 0));
    }
}
