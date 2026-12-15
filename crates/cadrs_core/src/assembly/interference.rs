//! **Check interference** (P3B.9, `intro-to-assemblies.md` X15): which parts of an assembly
//! overlap, and by how much. Every part at any depth ([`super::structure::occurrences`]) is its
//! Part Studio's exact kernel body moved to its placement; each pair whose bounding boxes meet is
//! intersected (the kernel's boolean **Intersect**) and the pair interferes when the shared solid
//! has a volume (touching faces share none). Runs on the kernel, as a
//! [`crate::rebuild::task::Task`].
//!
//! A Part Studio is checked the same way (issue #854): [`studio_items`] are its own solids as
//! its view shows them (at the rollback bar), where its features build them, beside the parts of
//! any instances it places. So parts modelled side by side are checked before they are ever put
//! in an assembly.
//!
//! A pair that cannot be checked does not fail the whole check (issue #854): a part the kernel
//! cannot build or place drops only its own pairs, and a failed intersection only its pair. Each
//! is listed in [`Report::unchecked`] with the reason, so "no interference" with pairs left
//! unchecked reads as incomplete.

use serde::{Deserialize, Serialize};

use super::structure::occurrences;
use super::{Assembly, InstanceId, Pose};
use crate::document::{Document, Feature};
use crate::ids::{ElementId, PartId};
use crate::rebuild::PendingJob;

/// Smaller shared volumes (mm³) count as touching.
pub const MIN_VOLUME: f64 = 1e-6;

/// One part to check: its Part Studio's features, the part, and where it is.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Item {
    /// Its occurrence id (the solver's), its top-level instance and its part in the view.
    pub occurrence: InstanceId,
    pub top: InstanceId,
    pub view_part: PartId,
    pub features: Vec<Feature>,
    pub part: PartId,
    pub pose: Pose,
}

/// Two parts that overlap, and the volume they share (mm³).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Clash {
    pub a: PartId,
    pub b: PartId,
    pub volume: f64,
    /// The shared volume's triangles (assembly coordinates), to draw it (Final part 3).
    #[serde(default)]
    pub triangles: Vec<[[f32; 3]; 3]>,
}

/// Why a pair was not checked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Reason {
    /// The kernel could not build or place `part` (one of the pair): the kernel's message.
    /// When neither part could be placed, `part` is the first of the pair.
    Placement { part: PartId, error: String },
    /// Both parts were placed, but the kernel could not intersect them: its message.
    Intersection(String),
}

/// A pair of parts (view parts, as in [`Clash`]) the check could not decide, and why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unchecked {
    pub a: PartId,
    pub b: PartId,
    pub reason: Reason,
}

/// What a check found: the overlapping pairs, largest volume first, and the pairs it could not
/// check, in the order they were met.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub clashes: Vec<Clash>,
    pub unchecked: Vec<Unchecked>,
    /// How many pairs were asked for ([`pairs`]): 0 when there was nothing to check one part
    /// against (a Part Studio with a single solid, say).
    pub pairs: usize,
}

/// The parts of `asm` to check: every part at any depth (suppressed instances left out). With
/// `among` given, only pairs with at least one part of those top-level instances are checked.
pub fn items(doc: &Document, asm: &Assembly) -> Vec<Item> {
    occurrences(doc, asm)
        .into_iter()
        .filter_map(|o| {
            let features = doc.element(o.element)?.active_part_features();
            Some(Item {
                occurrence: o.id,
                top: o.top,
                view_part: o.view_part,
                features,
                part: o.part,
                pose: o.pose,
            })
        })
        .collect()
}

/// The parts of the studio `element` to check (issue #854): each of `solids`, the studio's own
/// solids as its view shows them, built by its features as they stand (to the rollback bar)
/// where they build it, each its own top-level instance; and the parts of the instances it
/// places, where they are placed. A part of `solids` that is not one of the studio's own (a
/// placed instance's, which comes with its instance; a context's) is left out. Empty when
/// `element` is not a studio.
pub fn studio_items(doc: &Document, element: ElementId, solids: &[PartId]) -> Vec<Item> {
    let Some(el) = doc.element(element).filter(|e| e.is_studio()) else {
        return Vec::new();
    };
    let placed = el.studio_assembly().map_or_else(Vec::new, |asm| {
        let mut placed = asm.clone();
        placed.instances.retain(|i| !i.own);
        items(doc, &placed)
    });
    let features = el.active_part_features();
    let own = solids
        .iter()
        .filter(|p| el.feature(p.feature).is_some())
        .filter(|p| !placed.iter().any(|i| i.view_part == **p))
        .map(|&part| {
            let id = super::structure::own_part_instance(part);
            Item {
                occurrence: id,
                top: id,
                view_part: part,
                features: features.clone(),
                part,
                pose: Pose::IDENTITY,
            }
        })
        .collect::<Vec<_>>();
    own.into_iter().chain(placed).collect()
}

/// The pairs to check: parts of different top-level instances (a rigid subassembly's own parts
/// are checked against each other too), at least one of them among `among` (all when empty).
pub fn pairs(items: &[Item], among: &[InstanceId]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for i in 0..items.len() {
        for j in i + 1..items.len() {
            let (a, b) = (&items[i], &items[j]);
            if a.occurrence == b.occurrence {
                continue;
            }
            if !among.is_empty() && !among.contains(&a.top) && !among.contains(&b.top) {
                continue;
            }
            out.push((i, j));
        }
    }
    out
}

/// Checks `items` on the kernel thread. An error only when nothing could be checked at all (no
/// kernel); a pair that fails is in [`Report::unchecked`].
pub fn check(items: Vec<Item>, among: Vec<InstanceId>) -> PendingJob<Result<Report, String>> {
    crate::rebuild::task::run(Check { items, among })
}

/// [`check`] as a [`crate::rebuild::task::Task`].
#[derive(Serialize, Deserialize)]
pub(crate) struct Check {
    items: Vec<Item>,
    among: Vec<InstanceId>,
}

impl crate::rebuild::task::Task for Check {
    const NAME: &'static str = "interference-check";
    type Output = Result<Report, String>;
    fn run(self, r: &mut crate::rebuild::Rebuilder) -> Self::Output {
        run(r, &self.items, &self.among)
    }
}

/// [`check`], waiting for the result.
pub fn check_now(items: Vec<Item>, among: Vec<InstanceId>) -> Result<Report, String> {
    check(items, among)
        .wait()
        .unwrap_or_else(|| Err("The kernel thread stopped".into()))
}

#[cfg(feature = "brep")]
fn run(
    r: &mut crate::rebuild::Rebuilder,
    items: &[Item],
    among: &[InstanceId],
) -> Result<Report, String> {
    let pairs = pairs(items, among);
    let mut needed: Vec<usize> = pairs.iter().flat_map(|(a, b)| [*a, *b]).collect();
    needed.sort_unstable();
    needed.dedup();
    let mut bodies: std::collections::HashMap<usize, cadrs_kernel::BodyId> =
        std::collections::HashMap::new();
    let mut boxes = std::collections::HashMap::new();
    // (A part that cannot be placed: why, for each of its pairs.)
    let mut unplaced: std::collections::HashMap<usize, String> = std::collections::HashMap::new();
    for k in needed {
        let it = &items[k];
        match r.placed_body(&it.features, it.part, it.pose.rotation, it.pose.translation) {
            Ok(b) => {
                if let Some(bx) = r.body_box(b) {
                    boxes.insert(k, bx);
                }
                bodies.insert(k, b);
            }
            Err(e) => {
                unplaced.insert(k, e);
            }
        }
    }
    let meet = |a: &([f64; 3], [f64; 3]), b: &([f64; 3], [f64; 3])| {
        (0..3).all(|i| a.0[i] <= b.1[i] + 1e-6 && b.0[i] <= a.1[i] + 1e-6)
    };
    let mut out = Report {
        pairs: pairs.len(),
        ..Report::default()
    };
    for (i, j) in pairs {
        let (a, b) = (items[i].view_part, items[j].view_part);
        if let Some((k, e)) = [i, j]
            .into_iter()
            .find_map(|k| unplaced.get(&k).map(|e| (k, e)))
        {
            out.unchecked.push(Unchecked {
                a,
                b,
                reason: Reason::Placement {
                    part: items[k].view_part,
                    error: e.clone(),
                },
            });
            continue;
        }
        if let (Some(x), Some(y)) = (boxes.get(&i), boxes.get(&j))
            && !meet(x, y)
        {
            continue;
        }
        let (Some(x), Some(y)) = (bodies.get(&i), bodies.get(&j)) else {
            continue;
        };
        match r.common_volume_mesh(*x, *y) {
            Ok((volume, triangles)) if volume > MIN_VOLUME => out.clashes.push(Clash {
                a,
                b,
                volume,
                triangles,
            }),
            Ok(_) => {}
            Err(e) => out.unchecked.push(Unchecked {
                a,
                b,
                reason: Reason::Intersection(e),
            }),
        }
    }
    for b in bodies.into_values() {
        r.release_body(b);
    }
    out.clashes.sort_by(|a, b| b.volume.total_cmp(&a.volume));
    Ok(out)
}

#[cfg(not(feature = "brep"))]
fn run(
    _r: &mut crate::rebuild::Rebuilder,
    _items: &[Item],
    _among: &[InstanceId],
) -> Result<Report, String> {
    Err("Check interference needs the solid-modelling kernel".into())
}

/// P3B.9 (X15 Export…): STEP files of assembly parts (`items`, each with its product name), as
/// they are placed in the assembly (turned −90° about X first with `y_up`); one file per part
/// (`individual`) or one with them all. Runs on the kernel thread.
pub fn export_step(
    items: Vec<(Item, String)>,
    y_up: bool,
    individual: bool,
) -> PendingJob<Result<Vec<crate::export::StepFile>, String>> {
    crate::rebuild::task::run(ExportStep {
        items,
        y_up,
        individual,
    })
}

/// [`export_step`] as a [`crate::rebuild::task::Task`].
#[derive(Serialize, Deserialize)]
pub(crate) struct ExportStep {
    items: Vec<(Item, String)>,
    y_up: bool,
    individual: bool,
}

impl crate::rebuild::task::Task for ExportStep {
    const NAME: &'static str = "interference-export-step";
    type Output = Result<Vec<crate::export::StepFile>, String>;
    fn run(self, r: &mut crate::rebuild::Rebuilder) -> Self::Output {
        export_run(r, &self.items, self.y_up, self.individual)
    }
}

#[cfg(feature = "brep")]
fn export_run(
    r: &mut crate::rebuild::Rebuilder,
    items: &[(Item, String)],
    y_up: bool,
    individual: bool,
) -> Result<Vec<crate::export::StepFile>, String> {
    if items.is_empty() {
        return Err("No parts to export".into());
    }
    let turn = if y_up {
        Pose::rotation_about([0.0; 3], [1.0, 0.0, 0.0], -std::f64::consts::FRAC_PI_2)
    } else {
        Pose::IDENTITY
    };
    let mut bodies = Vec::new();
    let mut result = Ok(());
    for (it, _) in items {
        let pose = it.pose.then(&turn);
        match r.placed_body(&it.features, it.part, pose.rotation, pose.translation) {
            Ok(b) => bodies.push(b),
            Err(e) => {
                result = Err(e);
                break;
            }
        }
    }
    let files = result.and_then(|_| {
        let groups: Vec<Vec<usize>> = if individual {
            (0..items.len()).map(|k| vec![k]).collect()
        } else {
            vec![(0..items.len()).collect()]
        };
        groups
            .into_iter()
            .map(|g| {
                let ids: Vec<cadrs_kernel::BodyId> = g.iter().map(|k| bodies[*k]).collect();
                let names: Vec<&str> = g.iter().map(|k| items[*k].1.as_str()).collect();
                let bytes = r.step_of(&ids, &names)?;
                Ok(crate::export::StepFile {
                    part: (g.len() == 1).then(|| names[0].to_string()),
                    bytes,
                })
            })
            .collect::<Result<Vec<_>, String>>()
    });
    for b in bodies {
        r.release_body(b);
    }
    files
}

#[cfg(not(feature = "brep"))]
fn export_run(
    _r: &mut crate::rebuild::Rebuilder,
    _items: &[(Item, String)],
    _y_up: bool,
    _individual: bool,
) -> Result<Vec<crate::export::StepFile>, String> {
    Err("STEP export needs the solid-modelling kernel".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::FeatureId;

    fn item(occurrence: u128, top: u128) -> Item {
        Item {
            occurrence: InstanceId::from_u128(occurrence),
            top: InstanceId::from_u128(top),
            view_part: PartId::new(FeatureId::from_u128(occurrence), 0),
            features: Vec::new(),
            part: PartId::new(FeatureId::from_u128(1), 0),
            pose: Pose::IDENTITY,
        }
    }

    #[test]
    fn a_studio_s_parts_are_each_paired_with_the_others() {
        // Issue #854: a Part Studio's own parts are each their own top-level instance.
        let items = [item(1, 1), item(2, 2), item(3, 3)];
        assert_eq!(pairs(&items, &[]), vec![(0, 1), (0, 2), (1, 2)]);
        // One part against the rest.
        assert_eq!(
            pairs(&items, &[InstanceId::from_u128(3)]),
            vec![(0, 2), (1, 2)]
        );
    }

    #[test]
    fn parts_of_one_occurrence_are_not_paired() {
        // Two solids of one occurrence (a part of a rigid studio, say): never against itself;
        // two occurrences of one top-level instance are.
        let items = [item(1, 9), item(1, 9), item(2, 9)];
        assert_eq!(pairs(&items, &[]), vec![(0, 2), (1, 2)]);
    }
}
