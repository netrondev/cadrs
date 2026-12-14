//! **Free instances** (#857): the instances of an assembly that are not fixed and can still
//! move, with how many degrees of freedom they have left and how many mates hold them, and the
//! standard fasteners among them that no mate seats on another instance ("unseated": dropped in
//! and never mated). A read-only check, so a forgotten mate is found without scrolling the
//! Instances list or dragging things to see what moves.
//!
//! The degrees of freedom are the solver's ([`super::instance_dofs`]); [`instance_dof`] reads an
//! instance's count from them the way the Instances list's triad icons do.

use std::collections::HashMap;

use super::mate::MateKind;
use super::{Assembly, Instance, InstanceId};
use crate::document::Document;

/// One instance that can still move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreeInstance {
    pub instance: InstanceId,
    /// Its degrees of freedom left, 1 to 6.
    pub dof: u32,
    /// The mates that name it (Mate features only: groups, patterns and the like are not
    /// counted).
    pub mates: usize,
    /// A standard fastener (standard content, [`super::standard::standard_of`]).
    pub fastener: bool,
    /// A fastener that no mate or group joins to another instance: it sits wherever it was
    /// dropped. (A mate to the assembly's origin doesn't seat it in a part.)
    pub unseated: bool,
}

/// The report: the free instances in the Instances list's order, and how many are unseated
/// fasteners (the summary line's "5 free instances, 2 unseated fasteners").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FreeReport {
    pub free: Vec<FreeInstance>,
    pub unseated: usize,
}

/// The degrees of freedom `inst` (a top-level instance) has left, from the solver's counts
/// `dofs` ([`super::instance_dofs`] of the assembly's solver model): 0 when fixed; an instance
/// the counts don't list has its six (nothing ties it); a rigid subassembly or studio moves as
/// its first occurrence does, and a flexible subassembly as a whole has none (its own instances
/// are what move).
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
    // Who each instance is joined to by a mate or group (itself and the origin aside), and how
    // many Mate features name it: one pass over the features.
    let mut mates: HashMap<InstanceId, usize> = HashMap::new();
    let mut joined: HashMap<InstanceId, bool> = HashMap::new();
    for f in &asm.mates {
        if f.suppressed {
            continue;
        }
        let holds = match &f.kind {
            MateKind::Mate(_) => true,
            MateKind::Group { .. } => false,
            _ => continue,
        };
        let names = f.instances();
        for id in &names {
            if holds {
                *mates.entry(*id).or_default() += 1;
            }
            if names.iter().any(|o| o != id && *o != InstanceId::ORIGIN) {
                joined.insert(*id, true);
            }
        }
    }
    let mut out = FreeReport::default();
    for inst in asm
        .instances
        .iter()
        .filter(|i| among.is_none_or(|a| a.contains(&i.id)))
        .filter(|i| !i.suppressed && !i.fixed)
    {
        let dof = instance_dof(doc, inst, dofs);
        if dof == 0 {
            continue;
        }
        let fastener = super::standard::standard_of(doc, &inst.source)
            .is_some_and(|p| is_fastener(&p.spec.category));
        let unseated = fastener && !joined.get(&inst.id).copied().unwrap_or(false);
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

/// A standard content category that holds fasteners: all of the bundled library's (bolts and
/// screws, nuts, washers); a bearing, which a shaft runs in, is not one.
fn is_fastener(category: &str) -> bool {
    !category.to_lowercase().contains("bearing")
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
        assert_eq!(r.free.len(), 1);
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
