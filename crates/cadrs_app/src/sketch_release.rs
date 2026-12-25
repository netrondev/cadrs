//! Letting go of what a snap holds, by hand (VR): a point that lies on an axis, or a hole that
//! has the plate's middle for its centre, looks free and isn't. A size that can't be typed
//! because of it says so, and one button lets go of it; the desktop has the point's right-click
//! menu for that (`cadrs_sketch::hold` says what holds what). And taking away what a sketch's
//! conflict came from ([`settle`]), whenever that was.

// (The shelf that offers it is not in the web app.)
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use bevy::prelude::*;
use cadrs_sketch::hold::{self, HeldTo, Hold};
use cadrs_sketch::solve::Source;
use cadrs_sketch::{Dimension, DimensionId, PointId, SketchEntity, SketchOp};
use cadrs_ui::i18n::tr;

use crate::ActiveDocument;
use crate::sketch::{ActiveSketchTool, SketchSession, SketchTool};
use crate::sketch_tools::{SketchSelection, world_sketch};
use cadrs_core::commands::EditSketch;

/// The dimension placed last only measures, because of what holds this point.
#[derive(Resource, Debug, Default)]
pub(crate) struct Blocked(Option<(DimensionId, PointId, Hold)>);

/// `d` was placed as `id` and only measures: says what keeps it from being set, and marks that.
pub(crate) fn blocked(world: &mut World, id: Option<DimensionId>, d: &Dimension) {
    let found = crate::in_vr(world)
        .then(|| world_sketch(world))
        .flatten()
        .and_then(|s| {
            let (p, h) = hold::blocking(s, d)?;
            Some((id?, p, h, h.to(s)?))
        });
    let Some((id, p, h, to)) = found else {
        crate::refusal::note(world, tr("sketch-dim-only-measures"));
        return;
    };
    world.insert_resource(Blocked(Some((id, p, h))));
    world.resource_mut::<SketchSelection>().0 = vec![match h {
        Hold::Constraint(k) => SketchEntity::Constraint(k),
        Hold::Centre(c) => SketchEntity::Curve(c),
    }];
    crate::refusal::note(
        world,
        tr(match to {
            HeldTo::Origin => "vr-held-origin",
            HeldTo::Axis => "vr-held-axis",
            HeldTo::Curve => "vr-held-curve",
            HeldTo::Point => "vr-held-point",
            HeldTo::InLine => "vr-held-in-line",
        }),
    );
}

/// The blocked dimension, while nothing else was begun.
fn waiting(world: &World) -> Option<(DimensionId, PointId, Hold)> {
    let at = world.get_resource::<Blocked>()?.0?;
    let s = world_sketch(world)?;
    let measuring = world.resource::<ActiveSketchTool>().tool == SketchTool::Dimension
        && world
            .get_resource::<crate::sketch_dimension::DimensionTool>()
            .is_some_and(|t| t.picks.is_empty());
    (measuring && s.dimensions.get(at.0).is_some_and(|d| d.driven) && at.2.alive(s)).then_some(at)
}

/// The one point selected, and what holds it.
pub(crate) fn held_point(world: &World) -> Option<(PointId, Vec<Hold>)> {
    if world.resource::<ActiveSketchTool>().tool != SketchTool::Select {
        return None;
    }
    let [SketchEntity::Point(p)] = world.get_resource::<SketchSelection>()?.0[..] else {
        return None;
    };
    let holds = hold::holds(world_sketch(world)?, p);
    (!holds.is_empty()).then_some((p, holds))
}

/// There is something to let go of.
pub(crate) fn offered(world: &World) -> bool {
    waiting(world).is_some() || held_point(world).is_some()
}

/// Lets go of it. A size that waited for that is open to be typed.
pub(crate) fn let_go(world: &mut World) {
    if let Some((id, p, h)) = waiting(world) {
        let Some((op, kind)) = world_sketch(world).and_then(|s| hold::release_for(s, id, p, h))
        else {
            return;
        };
        world.resource_mut::<Blocked>().0 = None;
        world.resource_mut::<SketchSelection>().0.clear();
        if edit(world, op) {
            let set = world_sketch(world)
                .and_then(|s| s.dimensions.iter().find(|(_, d)| d.kind.same(&kind)))
                .map(|(k, _)| k);
            if let Some(set) = set {
                crate::sketch_dimension::edit_value(world, set);
            }
        }
    } else if let Some((p, holds)) = held_point(world) {
        world.resource_mut::<SketchSelection>().0.clear();
        let ops = holds.into_iter().map(|h| h.release(p)).collect();
        if edit(world, SketchOp::Batch(ops)) {
            crate::refusal::note(world, tr("vr-held-freed"));
        }
    }
}

/// What to take away to settle the open sketch's conflict, and its name.
pub(crate) fn conflict(world: &World) -> Option<(Source, String)> {
    let s = world_sketch(world)?;
    let source = world
        .get_resource::<crate::sketch_constrain::SketchAnalysis>()?
        .culprit()?;
    let name = match source {
        Source::Constraint(k) => constraint_name(s, k)?,
        Source::Dimension(k) => {
            let units = world.resource::<crate::WorkspaceUnits>().0;
            crate::sketch_dimension::dimension_text(s.dimensions.get(k)?, &units)
        }
        _ => return None,
    };
    Some((source, name))
}

/// The name of the constraint `k` of `s` in the current language.
pub(crate) fn constraint_name(
    s: &cadrs_sketch::Sketch,
    k: cadrs_sketch::ConstraintId,
) -> Option<String> {
    use cadrs_sketch::diagnostics::{ItemType, constraint_type};
    let kind = constraint_type(s.constraints.get(k)?).unwrap_or(ItemType::Fix);
    Some(crate::sketch_diagnostics::item_type_label(kind))
}

/// Takes it away.
pub(crate) fn settle(world: &mut World) {
    let (constraints, dimensions) = match conflict(world) {
        Some((Source::Constraint(k), _)) => (vec![k], vec![]),
        Some((Source::Dimension(k), _)) => (vec![], vec![k]),
        _ => return,
    };
    world.resource_mut::<SketchSelection>().0.clear();
    let (curves, points) = (vec![], vec![]);
    edit(
        world,
        SketchOp::Delete {
            curves,
            points,
            dimensions,
            constraints,
        },
    );
}

fn edit(world: &mut World, op: SketchOp) -> bool {
    let Some((element, feature)) = world
        .get_resource::<SketchSession>()
        .map(|s| (s.element, s.feature))
    else {
        return false;
    };
    let done = world.resource_mut::<ActiveDocument>().execute(&EditSketch {
        element,
        feature,
        op,
    });
    if let Err(e) = &done {
        warn!("cannot let go of the point: {e}");
    }
    done.is_ok()
}
