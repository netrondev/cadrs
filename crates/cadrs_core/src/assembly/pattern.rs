//! **Linear pattern** and **Circular pattern** of instances (the assembly toolbar's two pattern
//! buttons): copies of the seed instances stepped along a direction, or turned about an axis.
//!
//! A **pattern-driven** pattern (`PatternType::Feature`) puts a copy at each instance of a
//! Part Studio pattern on a placed part: a screw in every hole of a patterned row, as Replicate
//! does for matching holes, but following the part's own pattern (its skipped instances too).
//!
//! The direction (or axis) is a connector's Z: a straight edge, a cylinder's axis, a flat face's
//! normal, a circle's axis or a mate connector of any instance, or one of the Origin's axes. It
//! is one feature of the Mate Features list ([`super::mate::MateKind::Pattern`]); its copies are
//! ordinary instances ([`super::Instance::replicate`] names the feature, as a Replicate's do).
//!
//! The copies follow their seed: [`expand`] ties each to its seed for the solver (a Fastened
//! mate at the step's offset, so a mate on a copy moves the seed too), and [`follow`] puts each
//! exactly where the pattern says once the placements change.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::commands::assembly_mut;
use super::connector::{ConnectorAnchor, ConnectorFrame, MateConnector};
use super::mate::{Mate, MateFeature, MateId, MateKind, MateType};
use super::structure::derive;
use super::{Assembly, Instance, InstanceId, Pose};
use crate::command::{Command, CommandError, Scope};
use crate::document::Document;
use crate::ids::ElementId;
use crate::solid::Solid;

/// The most instances a pattern makes (the seeds' places included).
pub const MAX_COUNT: u32 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PatternType {
    Linear,
    Circular,
    /// Driven by a Part Studio pattern ([`PatternSource`]).
    Feature,
}

impl PatternType {
    pub fn label(self) -> &'static str {
        match self {
            PatternType::Linear => "Linear pattern",
            PatternType::Circular => "Circular pattern",
            PatternType::Feature => "Pattern driven pattern",
        }
    }
}

/// One copy: the seed it copies and which step it is (1 is next to the seed).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternCopy {
    pub seed: InstanceId,
    pub step: u32,
    pub instance: InstanceId,
}

/// An assembly pattern feature.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssemblyPattern {
    pub pattern_type: PatternType,
    /// The instances copied.
    pub seeds: Vec<InstanceId>,
    /// Its Z is the direction (Linear) or the axis (Circular).
    pub direction: MateConnector,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub opposite: bool,
    /// Instances along the direction, the seed's own place included.
    pub count: u32,
    /// mm between neighbours (Linear); radians between neighbours, or in all with
    /// [`AssemblyPattern::equal_spacing`] (Circular).
    pub distance: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub equal_spacing: bool,
    pub copies: Vec<PatternCopy>,
    /// The places left empty, by seed and step: Skip instances, or a copy deleted on its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skipped: Vec<(InstanceId, u32)>,
    /// What drives a pattern-driven pattern; its part instance is [`AssemblyPattern::direction`]'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<PatternSource>,
}

/// A Part Studio pattern feature that places a pattern-driven pattern's copies.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatternSource {
    pub feature: crate::ids::FeatureId,
    /// Its instances' motions (Part Studio coordinates, skipped ones left out) when last read:
    /// step `k` is the `k`th.
    pub motions: Vec<Pose>,
}

impl PatternSource {
    /// The motions of the pattern `feature` in the build `b` (its instances not skipped).
    pub fn read(b: &crate::rebuild::Build, feature: crate::ids::FeatureId) -> Option<Self> {
        let dots = b.dots.get(&feature)?;
        Some(Self {
            feature,
            motions: dots
                .iter()
                .filter(|d| !d.skipped)
                .map(|d| d.motion)
                .collect(),
        })
    }
}

impl AssemblyPattern {
    /// The copies' instances.
    pub fn instances(&self) -> impl Iterator<Item = InstanceId> + '_ {
        self.copies.iter().map(|c| c.instance)
    }

    /// Radians between neighbours of a circular pattern: with equal spacing a whole turn is
    /// shared by `count`, a part turn by `count − 1`.
    pub fn step_angle(&self) -> f64 {
        if !self.equal_spacing {
            return self.distance;
        }
        let full = (self.distance.abs() - std::f64::consts::TAU).abs() < 1e-9;
        let n = if full {
            self.count
        } else {
            self.count.saturating_sub(1)
        };
        self.distance / n.max(1) as f64
    }

    /// The world motion that takes the seed's place to step `step`, `axis` being the direction
    /// connector's frame in assembly coordinates.
    pub fn motion(&self, axis: &ConnectorFrame, step: u32) -> Pose {
        let k = step as f64 * if self.opposite { -1.0 } else { 1.0 };
        match self.pattern_type {
            PatternType::Linear => {
                let d = self.distance * k;
                Pose::translation([axis.z[0] * d, axis.z[1] * d, axis.z[2] * d])
            }
            PatternType::Circular => {
                Pose::rotation_about(axis.origin, axis.z, self.step_angle() * k)
            }
            // The part's motion carried to the assembly: P ∘ T ∘ P⁻¹, P the part's placement.
            PatternType::Feature => {
                let placed = axis.pose();
                let t = self
                    .source
                    .as_ref()
                    .and_then(|s| s.motions.get(step.wrapping_sub(1) as usize))
                    .copied()
                    .unwrap_or_default();
                placed.inverse().then(&t).then(&placed)
            }
        }
    }

    /// Where the copy at `step` of a seed at `seed` goes.
    pub fn copy_pose(&self, axis: &ConnectorFrame, seed: &Pose, step: u32) -> Pose {
        seed.then(&self.motion(axis, step))
    }

    /// Why it can't be made, if it can't.
    pub fn check(&self) -> Option<String> {
        if self.seeds.is_empty() {
            return Some("a pattern needs an instance to copy".into());
        }
        if self.pattern_type == PatternType::Feature {
            return match &self.source {
                None => Some("select a pattern of the part".into()),
                Some(s) if s.motions.is_empty() => {
                    Some("the part's pattern has no instances".into())
                }
                Some(s) if s.motions.len() + 1 != self.count as usize => {
                    Some("the count is not the part's pattern's".into())
                }
                Some(_) => None,
            };
        }
        if self.count < 2 {
            return Some("a pattern needs at least two instances".into());
        }
        if self.count > MAX_COUNT {
            return Some(format!("a pattern makes at most {MAX_COUNT} instances"));
        }
        if !self.distance.is_finite() || self.distance.abs() < 1e-9 {
            return Some("the spacing must not be zero".into());
        }
        None
    }
}

/// The direction connector's frame in assembly coordinates, with the placements of `asm` (an
/// instance not in it, `poses` first) and its parts `solids` when given.
fn axis_frame(
    asm: &Assembly,
    solids: Option<&HashMap<InstanceId, Arc<Solid>>>,
    pose_of: &dyn Fn(InstanceId) -> Option<Pose>,
    c: &MateConnector,
) -> ConnectorFrame {
    let mut c = *c;
    if let ConnectorAnchor::Local { id } = c.anchor
        && let Some(l) = asm.local_connector(id)
    {
        let mut l = l.connector;
        l.flip ^= c.flip;
        c = l;
    }
    let solid = solids.and_then(|s| s.get(&c.instance)).map(|s| &**s);
    let pose = if c.is_origin() {
        Pose::IDENTITY
    } else {
        pose_of(c.instance).unwrap_or_default()
    };
    c.local_frame(solid).moved(&pose)
}

/// The mate id of the tie of a pattern `id`'s copy `copy`.
pub fn tie_id(id: MateId, copy: InstanceId) -> MateId {
    MateId(derive(InstanceId(id.0), copy).0)
}

/// The assembly with each (not suppressed) pattern's copies tied to their seeds by Fastened
/// mates at the placements of `asm`, and the pattern features left out: what the solver sees.
pub fn expand(asm: &Assembly, solids: &HashMap<InstanceId, Arc<Solid>>) -> Assembly {
    if !asm
        .mates
        .iter()
        .any(|f| matches!(f.kind, MateKind::Pattern(_)))
    {
        return asm.clone();
    }
    let pose_of = |i: InstanceId| asm.instance(i).map(|x| x.pose);
    let mut out = asm.clone();
    let mut mates = Vec::new();
    for f in &asm.mates {
        let MateKind::Pattern(p) = &f.kind else {
            mates.push(f.clone());
            continue;
        };
        if f.suppressed {
            continue;
        }
        let axis = axis_frame(asm, Some(solids), &pose_of, &p.direction);
        for c in &p.copies {
            let (Some(seed), Some(_)) = (asm.instance(c.seed), asm.instance(c.instance)) else {
                continue;
            };
            // The seed's frame that lands on the copy's origin frame: seed⁻¹ ∘ M ∘ seed.
            let local = seed
                .pose
                .then(&p.motion(&axis, c.step))
                .then(&seed.pose.inverse());
            let m = Mate::new(
                MateType::Fastened,
                MateConnector::at(c.instance, ConnectorFrame::default()),
                MateConnector::at(c.seed, ConnectorFrame::of_pose(&local)),
            );
            mates.push(MateFeature::new(
                tie_id(f.id, c.instance),
                format!("{} {}", f.name, c.step),
                MateKind::Mate(m),
            ));
        }
    }
    out.mates = mates.into();
    out
}

/// Each copy of every (not suppressed) pattern of `asm` placed where its seed and the direction
/// now put it. `pose_of` finds an instance that is not a top-level one of `asm` (a part of a
/// subassembly the direction is on).
pub fn follow(asm: &mut Assembly, pose_of: &dyn Fn(InstanceId) -> Option<Pose>) {
    let patterns: Vec<AssemblyPattern> = asm
        .mates
        .iter()
        .filter(|f| !f.suppressed)
        .filter_map(|f| f.pattern().cloned())
        .collect();
    for p in patterns {
        let axis = {
            let a = &*asm;
            let find = |i: InstanceId| a.instance(i).map(|x| x.pose).or_else(|| pose_of(i));
            axis_frame(a, None, &find, &p.direction)
        };
        for c in &p.copies {
            let Some(seed) = asm.instance(c.seed).map(|i| i.pose) else {
                continue;
            };
            if let Some(i) = asm.instance_mut(c.instance) {
                i.pose = p.copy_pose(&axis, &seed, c.step);
            }
        }
    }
}

/// A pattern feature ready to add: its copies (new ids from `ids`, by seed and step, unless
/// `kept` has one for that slot) placed at the placements of `flat` (the solver's model) with
/// the direction resolved on `solids`.
#[allow(clippy::too_many_arguments)]
pub fn plan(
    asm: &Assembly,
    flat: &Assembly,
    solids: &HashMap<InstanceId, Arc<Solid>>,
    mut pattern: AssemblyPattern,
    kept: &[PatternCopy],
    mut ids: impl FnMut(InstanceId, u32) -> InstanceId,
    feature: MateId,
) -> Result<(AssemblyPattern, Vec<Instance>), CommandError> {
    if let Some(why) = pattern.check() {
        return Err(CommandError::Invalid(why));
    }
    let pose_of = |i: InstanceId| flat.instance(i).or(asm.instance(i)).map(|x| x.pose);
    let axis = axis_frame(asm, Some(solids), &pose_of, &pattern.direction);
    let mut copies = Vec::new();
    let mut instances = Vec::new();
    pattern
        .skipped
        .retain(|(s, k)| pattern.seeds.contains(s) && *k >= 1 && *k < pattern.count);
    for step in 1..pattern.count {
        for &seed in &pattern.seeds {
            if pattern.skipped.contains(&(seed, step)) {
                continue;
            }
            let s = asm
                .instance(seed)
                .ok_or_else(|| CommandError::Invalid("seed instance not found".into()))?;
            if s.source.is_composite() {
                return Err(CommandError::Invalid(
                    "a pattern copies part instances".into(),
                ));
            }
            let id = kept
                .iter()
                .find(|c| c.seed == seed && c.step == step)
                .map(|c| c.instance)
                .unwrap_or_else(|| ids(seed, step));
            let mut i = Instance::new(id, s.source, pattern.copy_pose(&axis, &s.pose, step));
            i.appearance = s.appearance;
            i.replicate = Some(feature);
            instances.push(i);
            copies.push(PatternCopy {
                seed,
                step,
                instance: id,
            });
        }
    }
    pattern.copies = copies;
    Ok((pattern, instances))
}

/// Adds a pattern feature (`feature`, a [`MateKind::Pattern`]) with its copies, or replaces one
/// (its old copies removed, the new ones added): one undo step.
#[derive(Debug, Clone)]
pub struct SetPattern {
    pub element: ElementId,
    pub feature: MateFeature,
    /// The copies (see [`plan`]).
    pub instances: Vec<Instance>,
}

impl Command for SetPattern {
    fn label(&self) -> String {
        format!("Pattern: {}", self.feature.name)
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let MateKind::Pattern(p) = &self.feature.kind else {
            return Err(CommandError::Invalid("not a pattern feature".into()));
        };
        if let Some(why) = p.check() {
            return Err(CommandError::Invalid(why));
        }
        let asm = assembly_mut(doc, self.element)?;
        if p.seeds.iter().any(|s| asm.instance(*s).is_none()) {
            return Err(CommandError::Invalid("a seed instance is gone".into()));
        }
        if self.instances.iter().map(|i| i.id).ne(p.instances()) {
            return Err(CommandError::Invalid("an instance per copy".into()));
        }
        let id = self.feature.id;
        let old: Vec<Instance> = asm
            .instances
            .iter()
            .filter(|i| i.replicate == Some(id))
            .cloned()
            .collect();
        asm.instances.retain(|i| i.replicate != Some(id));
        for mut i in self.instances.iter().cloned() {
            if asm.instance(i.id).is_some() {
                return Err(CommandError::Invalid("instance id already in use".into()));
            }
            i.replicate = Some(id);
            match old.iter().find(|o| o.id == i.id) {
                Some(o) => {
                    i.index = o.index;
                    i.hidden = o.hidden;
                    i.disabled = o.disabled;
                }
                None => i.index = asm.next_index(&i.source),
            }
            asm.instances.push(i);
        }
        match asm.mates.iter_mut().find(|m| m.id == id) {
            Some(slot) => *slot = self.feature.clone(),
            None => asm.mates.push(self.feature.clone()),
        }
        super::folders::tidy(asm);
        Ok(())
    }
}
