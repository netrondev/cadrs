//! **Exploded views** (P3B.8, `intro-to-assemblies.md` A1.8, X16): named view states of an
//! assembly in which instances are moved apart in **steps**. Each step moves some instances by a
//! translation along an axis or a turn about one ([`ExplodeMotion`]); steps apply in order, each
//! starting where the earlier ones left its instances, so they compose.
//!
//! An exploded view never changes the assembly: its mates and placements stay as they are, and
//! [`exploded_poses`] gives the placements to *show* at a slider position from 0 (assembled) to
//! 1 (fully exploded), the steps playing one after another. [`trails`] gives the trail lines
//! from where each moved instance was to where it is shown.
//!
//! **Auto explode** (#847): [`auto_steps`] spreads instances radially away from their common
//! centre by a scale factor, as ordinary Translate steps (one per instance) that can be edited
//! afterwards like hand-made ones.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::commands::assembly_mut;
use super::{Assembly, InstanceId, Pose};
use crate::command::{Command, CommandError, Scope};
use crate::document::Document;
use crate::ids::ElementId;
use cadrs_sketch::Vec3;

/// Identifies an exploded view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ExplodedViewId(pub Uuid);

impl ExplodedViewId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    pub const fn from_u128(v: u128) -> Self {
        Self(Uuid::from_u128(v))
    }
}

impl Default for ExplodedViewId {
    fn default() -> Self {
        Self::new()
    }
}

/// How a step moves its instances (assembly coordinates).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ExplodeMotion {
    /// Along `direction` (a unit vector) by `distance` (mm).
    Translate { direction: Vec3, distance: f64 },
    /// About the axis through `point` along `axis` by `angle` (radians).
    Rotate { point: Vec3, axis: Vec3, angle: f64 },
}

impl ExplodeMotion {
    /// The motion done to the fraction `t` (0…1).
    pub fn pose(&self, t: f64) -> Pose {
        match *self {
            ExplodeMotion::Translate {
                direction,
                distance,
            } => Pose::translation(direction.map(|c| c * distance * t)),
            ExplodeMotion::Rotate { point, axis, angle } => {
                Pose::rotation_about(point, axis, angle * t)
            }
        }
    }

    /// Its size: the distance (mm) or the angle (radians).
    pub fn amount(&self) -> f64 {
        match *self {
            ExplodeMotion::Translate { distance, .. } => distance,
            ExplodeMotion::Rotate { angle, .. } => angle,
        }
    }

    /// The same motion with another size.
    pub fn with_amount(&self, v: f64) -> Self {
        match *self {
            ExplodeMotion::Translate { direction, .. } => ExplodeMotion::Translate {
                direction,
                distance: v,
            },
            ExplodeMotion::Rotate { point, axis, .. } => ExplodeMotion::Rotate {
                point,
                axis,
                angle: v,
            },
        }
    }
}

/// A step: some instances and how they move.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExplodeStep {
    pub instances: Vec<InstanceId>,
    pub motion: ExplodeMotion,
}

/// An exploded view ("Exploded view 1").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExplodedView {
    pub id: ExplodedViewId,
    pub name: String,
    #[serde(default)]
    pub steps: Vec<ExplodeStep>,
    /// Trail lines shown.
    #[serde(default = "yes")]
    pub trails: bool,
}

fn yes() -> bool {
    true
}

impl ExplodedView {
    pub fn new(id: ExplodedViewId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            steps: Vec::new(),
            trails: true,
        }
    }
}

impl Assembly {
    pub fn exploded_view(&self, id: ExplodedViewId) -> Option<&ExplodedView> {
        self.exploded_views.iter().find(|v| v.id == id)
    }
}

/// The next free "Exploded view n".
pub fn next_name(asm: &Assembly) -> String {
    let n = asm
        .exploded_views
        .iter()
        .filter_map(|p| {
            p.name
                .strip_prefix("Exploded view ")?
                .trim()
                .parse::<u32>()
                .ok()
        })
        .max()
        .unwrap_or(0);
    format!("Exploded view {}", n + 1)
}

/// How far each step has played at the slider position `t` (0…1): the steps one after another.
pub fn step_fractions(n: usize, t: f64) -> Vec<f64> {
    let p = t.clamp(0.0, 1.0) * n as f64;
    (0..n).map(|k| (p - k as f64).clamp(0.0, 1.0)).collect()
}

/// The placements to show for the top-level instances of `asm` in `view` at the slider position
/// `t` (0: assembled, 1: exploded). Only the instances moved are listed; the assembly itself is
/// not changed.
pub fn exploded_poses(asm: &Assembly, view: &ExplodedView, t: f64) -> Vec<(InstanceId, Pose)> {
    let mut poses: Vec<(InstanceId, Pose)> = Vec::new();
    let fr = step_fractions(view.steps.len(), t);
    for (step, f) in view.steps.iter().zip(fr) {
        if f <= 0.0 {
            continue;
        }
        let m = step.motion.pose(f);
        for id in &step.instances {
            let Some(inst) = asm.instance(*id) else {
                continue;
            };
            match poses.iter_mut().find(|(i, _)| i == id) {
                Some(slot) => slot.1 = slot.1.then(&m),
                None => poses.push((*id, inst.pose.then(&m))),
            }
        }
    }
    poses
}

/// The trail lines of `view` at `t`: for each step and instance, the path of the instance's
/// point `anchor(id)` (in its own coordinates) during the step, as a polyline (assembly
/// coordinates; a turn is drawn as an arc).
pub fn trails(
    asm: &Assembly,
    view: &ExplodedView,
    t: f64,
    anchor: impl Fn(InstanceId) -> Vec3,
) -> Vec<Vec<Vec3>> {
    trail_motions(asm, view, t)
        .into_iter()
        .filter_map(|(id, motions)| {
            let start = asm.instance(id)?.pose.apply(anchor(id));
            Some(motions.iter().map(|m| m.apply(start)).collect())
        })
        .collect()
}

/// The motions behind [`trails`]: for each step and instance, the moves (assembly coordinates,
/// from where the instance is assembled) at the points of its trail.
pub fn trail_motions(asm: &Assembly, view: &ExplodedView, t: f64) -> Vec<(InstanceId, Vec<Pose>)> {
    let mut out = Vec::new();
    let mut moved: Vec<(InstanceId, Pose)> = asm
        .instances
        .iter()
        .map(|i| (i.id, Pose::IDENTITY))
        .collect();
    let fr = step_fractions(view.steps.len(), t);
    for (step, f) in view.steps.iter().zip(fr) {
        if f <= 0.0 {
            break;
        }
        let samples = match step.motion {
            ExplodeMotion::Translate { .. } => 1,
            ExplodeMotion::Rotate { .. } => 16,
        };
        for id in &step.instances {
            let Some(slot) = moved.iter_mut().find(|(i, _)| i == id) else {
                continue;
            };
            let line: Vec<Pose> = (0..=samples)
                .map(|k| {
                    slot.1
                        .then(&step.motion.pose(f * k as f64 / samples as f64))
                })
                .collect();
            out.push((*id, line));
            slot.1 = slot.1.then(&step.motion.pose(f));
        }
    }
    out
}

/// The range of [`auto_steps`]' scale factor.
pub const AUTO_FACTOR_RANGE: std::ops::RangeInclusive<f64> = -100.0..=100.0;

/// Auto explode (#847): one Translate step per instance that moves its centre away from the
/// mean of all the centres given by `factor` times its distance from that mean, so with factor 1
/// every instance ends twice as far from the common centre as it started (a negative factor
/// pulls them in, through it). `centres` are the instances' assembled centres (assembly
/// coordinates, mm), in the order the steps are wanted.
///
/// An instance at the common centre has no direction to go and gets no step. Refused (with the
/// reason) when fewer than two instances are given, when the factor is zero, not finite or
/// outside [`AUTO_FACTOR_RANGE`], or when every centre is the same point.
pub fn auto_steps(
    centres: &[(InstanceId, Vec3)],
    factor: f64,
) -> Result<Vec<ExplodeStep>, CommandError> {
    if centres.len() < 2 {
        return Err(CommandError::Invalid(
            "auto explode needs at least two instances with geometry".into(),
        ));
    }
    if !factor.is_finite() || factor == 0.0 || !AUTO_FACTOR_RANGE.contains(&factor) {
        return Err(CommandError::Invalid(format!(
            "the scale factor must be between {} and {} and not 0 (got {factor})",
            AUTO_FACTOR_RANGE.start(),
            AUTO_FACTOR_RANGE.end()
        )));
    }
    let n = centres.len() as f64;
    let mean = [0, 1, 2].map(|k| centres.iter().map(|(_, c)| c[k]).sum::<f64>() / n);
    let offsets: Vec<(InstanceId, Vec3, f64)> = centres
        .iter()
        .map(|(id, c)| {
            let d = [0, 1, 2].map(|k| c[k] - mean[k]);
            (*id, d, d.iter().map(|v| v * v).sum::<f64>().sqrt())
        })
        .collect();
    // "At the centre" relative to the spread, so a large assembly's round-off isn't a direction.
    let spread = offsets.iter().fold(0.0f64, |a, (_, _, l)| a.max(*l));
    // The centres come from tessellated bounding boxes, whose middles can be tens of µm off a
    // part's true axis: an offset component below 10 µm (or 1e-4 of the spread, if larger) is
    // dropped, so a part on the assembly's axis moves straight along it (and the step list
    // shows "Z" rather than its own direction). Far below anything an exploded view shows.
    let snap = (1e-2f64).max(1e-4 * spread);
    let offsets: Vec<(InstanceId, Vec3, f64)> = offsets
        .into_iter()
        .map(|(id, d, l)| {
            let s = d.map(|v| if v.abs() < snap { 0.0 } else { v });
            let ls = s.iter().map(|v| v * v).sum::<f64>().sqrt();
            if ls > 0.0 { (id, s, ls) } else { (id, d, l) }
        })
        .collect();
    let steps: Vec<ExplodeStep> = offsets
        .into_iter()
        .filter(|(_, _, l)| *l > 1e-9 * spread.max(1.0))
        .map(|(id, d, l)| ExplodeStep {
            instances: vec![id],
            motion: ExplodeMotion::Translate {
                direction: d.map(|v| v / l),
                distance: factor * l,
            },
        })
        .collect();
    if steps.is_empty() {
        return Err(CommandError::Invalid(
            "the instances share one centre: there is no direction to explode them in".into(),
        ));
    }
    Ok(steps)
}

/// Adds or replaces an exploded view (its steps, name, trails): one undo step.
#[derive(Debug, Clone)]
pub struct SetExplodedView {
    pub element: ElementId,
    pub view: ExplodedView,
}

impl Command for SetExplodedView {
    fn label(&self) -> String {
        format!("Exploded view: {}", self.view.name)
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        if self.view.name.trim().is_empty() {
            return Err(CommandError::Invalid(
                "an exploded view needs a name".into(),
            ));
        }
        let asm = assembly_mut(doc, self.element)?;
        if let Some(i) = self
            .view
            .steps
            .iter()
            .flat_map(|s| s.instances.iter())
            .find(|i| asm.instance(**i).is_none())
        {
            return Err(CommandError::Invalid(format!("instance {i} not found")));
        }
        match asm.exploded_views.iter_mut().find(|v| v.id == self.view.id) {
            Some(slot) => *slot = self.view.clone(),
            None => asm.exploded_views.push(self.view.clone()),
        }
        Ok(())
    }
}

/// Deletes an exploded view.
#[derive(Debug, Clone)]
pub struct DeleteExplodedView {
    pub element: ElementId,
    pub id: ExplodedViewId,
}

impl Command for DeleteExplodedView {
    fn label(&self) -> String {
        "Delete exploded view".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let asm = assembly_mut(doc, self.element)?;
        if asm.exploded_view(self.id).is_none() {
            return Err(CommandError::Invalid("exploded view not found".into()));
        }
        asm.exploded_views.retain(|v| v.id != self.id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u128) -> InstanceId {
        InstanceId::from_u128(n)
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} against {b}");
    }

    #[test]
    fn auto_steps_move_each_centre_away_from_the_mean() {
        // Centres (0, 0, 0), (100, 0, 0) and (50, 90, 0): mean (50, 30, 0). With factor 1 each
        // moves its own distance from the mean further along the line from it.
        let c = [
            (id(1), [0.0, 0.0, 0.0]),
            (id(2), [100.0, 0.0, 0.0]),
            (id(3), [50.0, 90.0, 0.0]),
        ];
        let steps = auto_steps(&c, 1.0).unwrap();
        assert_eq!(steps.len(), 3);
        let d1 = (50.0f64 * 50.0 + 30.0 * 30.0).sqrt();
        for (st, (i, centre)) in steps.iter().zip(c) {
            assert_eq!(st.instances, vec![i]);
            let ExplodeMotion::Translate {
                direction,
                distance,
            } = st.motion
            else {
                panic!("{:?}", st.motion)
            };
            // The moved centre is the mean plus twice the offset.
            for k in 0..3 {
                let mean = [50.0, 30.0, 0.0][k];
                close(
                    centre[k] + direction[k] * distance,
                    mean + 2.0 * (centre[k] - mean),
                );
            }
            close(direction.iter().map(|v| v * v).sum::<f64>(), 1.0);
        }
        let ExplodeMotion::Translate { distance, .. } = steps[0].motion else {
            unreachable!()
        };
        close(distance, d1);
        // Factor −0.5 pulls each halfway in: the same directions, distances −½ |d|.
        let pulled = auto_steps(&c, -0.5).unwrap();
        close(pulled[0].motion.amount(), -0.5 * d1);
    }

    #[test]
    fn auto_steps_skip_an_instance_at_the_centre() {
        // Three in a row: the middle one sits on the mean and stays; the ends move apart.
        let c = [
            (id(1), [-10.0, 0.0, 5.0]),
            (id(2), [0.0, 0.0, 5.0]),
            (id(3), [10.0, 0.0, 5.0]),
        ];
        let steps = auto_steps(&c, 2.0).unwrap();
        let moved: Vec<InstanceId> = steps.iter().flat_map(|s| s.instances.clone()).collect();
        assert_eq!(moved, vec![id(1), id(3)]);
        close(steps[1].motion.amount(), 20.0);
    }

    #[test]
    fn auto_steps_snap_tessellation_noise_onto_an_axis() {
        // Two parts stacked on Z whose box centres are 5 µm off it (a tessellated circle's
        // box): their directions are exactly ±Z, not a hair off.
        let c = [(id(1), [5e-3, 0.0, 0.0]), (id(2), [-5e-3, 0.0, 100.0])];
        for st in auto_steps(&c, 1.0).unwrap() {
            let ExplodeMotion::Translate { direction, .. } = st.motion else {
                unreachable!()
            };
            assert_eq!([direction[0], direction[1]], [0.0, 0.0]);
            close(direction[2].abs(), 1.0);
        }
    }

    #[test]
    fn auto_steps_keep_a_real_sideways_offset() {
        // 1 mm off over 100 mm of spread is a real offset, far above the 10 µm snap: kept.
        let c = [(id(1), [1.0, 0.0, 0.0]), (id(2), [-1.0, 0.0, 100.0])];
        let st = auto_steps(&c, 1.0).unwrap();
        let ExplodeMotion::Translate { direction, .. } = st[0].motion else {
            unreachable!()
        };
        assert!(direction[0] > 0.0, "{direction:?}");
    }

    #[test]
    fn auto_steps_refuse_what_cannot_explode() {
        let one = [(id(1), [1.0, 2.0, 3.0])];
        assert!(auto_steps(&one, 1.0).is_err());
        let same = [(id(1), [1.0, 2.0, 3.0]), (id(2), [1.0, 2.0, 3.0])];
        assert!(auto_steps(&same, 1.0).is_err());
        let two = [(id(1), [0.0; 3]), (id(2), [10.0, 0.0, 0.0])];
        for bad in [0.0, 100.5, -101.0, f64::NAN, f64::INFINITY] {
            assert!(auto_steps(&two, bad).is_err(), "{bad}");
        }
        assert!(auto_steps(&two, 100.0).is_ok());
        assert!(auto_steps(&two, -100.0).is_ok());
    }

    #[test]
    fn auto_steps_play_as_an_exploded_view() {
        // As steps of a view they compose with the assembly: at 100 % each instance is at its
        // exploded place, at 0 % where it was.
        let mut asm = Assembly::default();
        for (n, x) in [(1, 0.0), (2, 40.0)] {
            let source = super::super::InstanceSource::Part {
                element: ElementId::from_u128(9),
                part: crate::PartId {
                    feature: crate::FeatureId::from_u128(9),
                    index: 0,
                },
            };
            let pose = Pose::translation([x, 0.0, 0.0]);
            asm.instances
                .push(super::super::Instance::new(id(n), source, pose));
        }
        let mut v = ExplodedView::new(ExplodedViewId::from_u128(1), "Exploded view 1");
        v.steps = auto_steps(&[(id(1), [0.0; 3]), (id(2), [40.0, 0.0, 0.0])], 1.0).unwrap();
        let at = |t: f64| -> Vec<(InstanceId, Vec3)> {
            exploded_poses(&asm, &v, t)
                .into_iter()
                .map(|(i, p)| (i, p.apply([0.0; 3])))
                .collect()
        };
        let full = at(1.0);
        close(full[0].1[0], -20.0);
        close(full[1].1[0], 60.0);
        assert!(at(0.0).is_empty());
    }
}
