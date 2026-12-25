//! The hand's tools, chosen on the wrist panel: **Select** (the trigger on the model selects a
//! face), **Measure** (the trigger on two points of the model: the distance between them, drawn
//! and read out on the wrist) and **Section** (while the trigger is held the hand is a knife:
//! the model is cut by the plane of the palm, along the way the hand points, and the side to
//! the hand's right goes; turning the wrist turns the cut; let go and the section stays;
//! Section again ends it) and **Explode** (an assembly's exploded view, its first unless one is
//! shown: holding the trigger, the hand pulled back towards the body explodes it and pushed
//! away puts it back together, an arm's reach for the whole way) and **Pull** (the trigger on
//! a part's flat face starts an Extrude of it, as selecting the face and pressing Shift+E does;
//! while the trigger is held the depth follows the hand along the face's normal, previewed as
//! the Extrude dialog's arrow previews a drag; let go and the extrude is made, one step) and
//! **Move** (in an assembly, the trigger on a part grabs it there: the point follows the hand
//! as far as the mates let it, the others following theirs; let go, one step, as a drag in the
//! view).

use bevy::prelude::*;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::style::Selected;

use super::input::{Aim, Aiming, VrHand, VrPointer};
use super::{VrGizmos, VrHead, VrStage, vr_on};

/// How far (m) the hand moves, towards the body or away, to play an exploded view from
/// assembled to exploded: about an arm's comfortable reach.
pub const EXPLODE_REACH: f32 = 0.5;

/// How finely a hand is placed (m): about a millimetre. A pulled depth snaps to the extrude
/// arrow's steps no finer than that, in the model's millimetres.
pub const HAND_RESOLUTION: f32 = 0.001;
/// How finely a ray is held on the table (m): a third of a degree of it, half a metre off
/// ([`super::board::TABLE_AWAY`]). The arrow pulled by one gives whole millimetres on a part a
/// hand long. (Any other depth is typed.)
pub const RAY_RESOLUTION: f32 = 0.003;

pub(super) fn build(app: &mut App) {
    app.init_resource::<VrTool>()
        .add_observer(on_tool_button)
        .add_systems(
            Update,
            (use_tool.after(super::input::Systems), show_chosen, draw).run_if(vr_on),
        );
}

/// What the trigger does on the model.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub enum VrTool {
    #[default]
    Select,
    /// The points picked so far (model mm): one, then two; a third starts again.
    Measure(Vec<Vec3>),
    /// Cutting by the hand's plane (while the trigger is held).
    Section,
    /// Playing an exploded view: while the trigger is held, where the hand took it (m, the
    /// room) and the view's place then (0 assembled … 1 exploded).
    Explode(Option<(Vec3, f64)>),
    /// Pulling a face: while the trigger is held, where the hand took it (m, the room) and,
    /// once the extrude's arrow is there, its direction and depth then (signed, mm).
    Pull(Option<(Vec3, Option<(Vec3, f64)>)>),
    /// Moving a part: while the trigger is held, where the hand took it (m, the room) and the
    /// point grabbed (world mm).
    Move(Option<(Vec3, Vec3)>),
}

impl VrTool {
    /// The wrist button that chooses it.
    fn button(&self) -> &'static str {
        match self {
            VrTool::Select => "vr-tool-select",
            VrTool::Measure(_) => "vr-tool-measure",
            VrTool::Section => "vr-tool-section",
            VrTool::Explode(_) => "vr-tool-explode",
            VrTool::Pull(_) => "vr-tool-pull",
            VrTool::Move(_) => "vr-tool-move",
        }
    }

    /// What the wrist says while it is chosen, if anything.
    pub fn readout(&self) -> Option<String> {
        match self {
            VrTool::Select => None,
            VrTool::Measure(p) => Some(match p.as_slice() {
                [a, b] => tr_with(
                    "vr-measure-distance",
                    &[("mm", format!("{:.3}", a.distance(*b)).as_str())],
                ),
                _ => tr("vr-measure-hint"),
            }),
            VrTool::Section => Some(tr("vr-section-hint")),
            VrTool::Explode(_) => Some(tr("vr-explode-hint")),
            VrTool::Pull(_) => Some(tr("vr-pull-hint")),
            VrTool::Move(_) => Some(tr("vr-move-hint")),
        }
    }
}

/// The wrist's tool buttons, in their order (each named as its catalog key).
pub const BUTTONS: [&str; 6] = [
    "vr-tool-select",
    "vr-tool-measure",
    "vr-tool-section",
    "vr-tool-explode",
    "vr-tool-pull",
    "vr-tool-move",
];

fn on_tool_button(a: On<bevy::ui_widgets::Activate>, names: Query<&Name>, mut commands: Commands) {
    let Ok(name) = names.get(a.entity).map(|n| n.as_str().to_owned()) else {
        return;
    };
    let chosen = match name.as_str() {
        "vr-tool-select" => VrTool::Select,
        "vr-tool-measure" => VrTool::Measure(Vec::new()),
        "vr-tool-section" => VrTool::Section,
        "vr-tool-explode" => VrTool::Explode(None),
        "vr-tool-pull" => VrTool::Pull(None),
        "vr-tool-move" => VrTool::Move(None),
        _ => return,
    };
    commands.queue(move |w: &mut World| {
        // Section chosen again (or another tool after it, with no section made) ends the cut.
        let was = w.resource::<VrTool>().clone();
        if was == VrTool::Section && chosen == VrTool::Section {
            crate::section_view::exit(w);
            *w.resource_mut::<VrTool>() = VrTool::Select;
            return;
        }
        if matches!(chosen, VrTool::Explode(_)) && !show_exploded_view(w) {
            crate::linked::toast(w, tr("vr-explode-none"));
            return;
        }
        *w.resource_mut::<VrTool>() = chosen;
    });
}

/// The chosen tool's button shows as chosen.
fn show_chosen(
    tool: Res<VrTool>,
    buttons: Query<(Entity, &Name, Has<Selected>)>,
    mut commands: Commands,
) {
    let want = tool.button();
    for (e, name, on) in &buttons {
        if !BUTTONS.contains(&name.as_str()) {
            continue;
        }
        let chosen = name.as_str() == want;
        if chosen && !on {
            commands.entity(e).insert(Selected);
        } else if !chosen && on {
            commands.entity(e).remove::<Selected>();
        }
    }
}

/// The trigger, with Measure or Section chosen.
fn use_tool(world: &mut World) {
    let tool = world.resource::<VrTool>().clone();
    if tool == VrTool::Select {
        return;
    }
    let Some(hand) = world.resource::<VrPointer>().hand else {
        return;
    };
    let (Some(h), Some(aim), Some(pose)) = (
        world.get::<VrHand>(hand).cloned(),
        world.get::<Aiming>(hand).map(|a| a.0),
        world.get::<Transform>(hand).copied(),
    ) else {
        return;
    };
    match tool {
        VrTool::Measure(mut points) => {
            if h.rose(|b| b.select)
                && let Aim::Model { at, .. } = aim
            {
                if points.len() >= 2 {
                    points.clear();
                }
                points.push(at);
                *world.resource_mut::<VrTool>() = VrTool::Measure(points);
            }
        }
        VrTool::Section => {
            if !h.buttons.select || matches!(aim, Aim::Panel { .. }) {
                return;
            }
            let Some(tab) = world
                .get_resource::<crate::ActiveDocument>()
                .and_then(|d| d.active)
            else {
                return;
            };
            let stage = world.resource::<VrStage>().stage;
            let origin = stage.to_world(pose.translation);
            let removed = stage.dir_to_world(pose.rotation * Vec3::X);
            crate::section_view::show_plane(
                world,
                tab,
                crate::section_view::SectionRef::Free,
                tr("vr-section-hand"),
                origin,
                removed,
            );
        }
        VrTool::Explode(held) => {
            let head = world
                .query_filtered::<&Transform, With<VrHead>>()
                .iter(world)
                .next()
                .copied()
                .unwrap_or_default();
            let Some(mut ui) = world.get_resource_mut::<crate::assembly::explode::ExplodeUi>()
            else {
                return;
            };
            let (from, start) = match (h.buttons.select, held) {
                (false, _) => {
                    *world.resource_mut::<VrTool>() = VrTool::Explode(None);
                    return;
                }
                (true, Some(h)) => h,
                (true, None) => (pose.translation, ui.fraction),
            };
            // Towards the body: the head's way, level.
            let towards = (head.translation - from).with_y(0.0).normalize_or_zero();
            let pulled = (pose.translation - from).dot(towards);
            ui.fraction = exploded_at(start, pulled);
            *world.resource_mut::<VrTool>() = VrTool::Explode(Some((from, start)));
        }
        VrTool::Pull(held) => pull(world, &h, aim, pose, held),
        VrTool::Move(held) => {
            let stage = world.resource::<VrStage>().stage;
            match held {
                None => {
                    if h.rose(|b| b.select)
                        && let Aim::Model { part, at, .. } = aim
                        && crate::assembly::drag::hand_begin(world, part, at)
                    {
                        *world.resource_mut::<VrTool>() =
                            VrTool::Move(Some((pose.translation, at)));
                    }
                }
                Some(_) if !h.buttons.select => {
                    crate::assembly::drag::hand_end(world);
                    *world.resource_mut::<VrTool>() = VrTool::Move(None);
                }
                Some((from, grabbed)) => {
                    let moved = stage.to_world(pose.translation) - stage.to_world(from);
                    crate::assembly::drag::hand_move(world, grabbed + moved);
                }
            }
        }
        VrTool::Select => {}
    }
}

/// Pull: the trigger on a flat face starts its extrude; held, the depth follows the hand; let
/// go, the extrude is made.
fn pull(
    world: &mut World,
    h: &VrHand,
    aim: Aim,
    pose: Transform,
    held: Option<(Vec3, Option<(Vec3, f64)>)>,
) {
    use crate::extrude::{ArrowState, ExtrudeSession};
    let stage = world.resource::<VrStage>().stage;
    match held {
        None => {
            let Aim::Model { part, face, .. } = aim else {
                return;
            };
            if !h.rose(|b| b.select) || world.contains_resource::<ExtrudeSession>() {
                return;
            }
            if let Some(mut sel) = world.get_resource_mut::<crate::viewport::Selection>() {
                sel.0 = vec![crate::viewport::Pick::Face(part, face)];
            }
            crate::extrude::begin_extrude(world);
            if world.contains_resource::<ExtrudeSession>() {
                *world.resource_mut::<VrTool>() = VrTool::Pull(Some((pose.translation, None)));
            }
        }
        Some((from, axis)) => {
            if !world.contains_resource::<ExtrudeSession>() {
                *world.resource_mut::<VrTool>() = VrTool::Pull(None);
                return;
            };
            if !h.buttons.select {
                // Let go: the depth as one step, and the extrude made.
                keep_depth(world);
                crate::extrude::accept_extrude(world);
                *world.resource_mut::<VrTool>() = VrTool::Pull(None);
                return;
            }
            // The arrow comes a frame after the extrude starts: its direction and depth then.
            let Some((n, start)) = axis.or_else(|| world.resource::<ArrowState>().axis()) else {
                return;
            };
            *world.resource_mut::<VrTool>() = VrTool::Pull(Some((from, Some((n, start)))));
            let moved = stage.to_world(pose.translation) - stage.to_world(from);
            let (depth, flip) = pulled_depth(start, moved.dot(n), stage.scale, HAND_RESOLUTION);
            preview_depth(world, depth, flip);
        }
    }
}

/// Shows the open extrude `depth` deep, one way or the other, while a hand pulls it.
pub(super) fn preview_depth(world: &mut World, depth: f64, flip: bool) {
    let feature = world
        .get_resource::<crate::extrude::ExtrudeSession>()
        .map(|s| s.feature);
    let (Some(feature), Some(mut e)) = (feature, crate::extrude::params(world)) else {
        return;
    };
    e.end = cadrs_core::document::EndType::Blind;
    e.up_to = None;
    e.offset = None;
    e.depth = depth;
    e.flip = flip;
    e.depth_expr = world
        .resource::<crate::WorkspaceUnits>()
        .0
        .with_unit(depth, cadrs_sketch::units::Quantity::Length);
    e.op = crate::extrude::op_when_kept(world, &e);
    let want = Some((feature, e));
    let mut over = world.resource_mut::<crate::parts::PartOverride>();
    if over.extrude != want {
        over.extrude = want;
    }
}

/// The hand lets go: the depth shown becomes the extrude's, one step.
pub(super) fn keep_depth(world: &mut World) {
    let shown = world
        .resource_mut::<crate::parts::PartOverride>()
        .extrude
        .take();
    // (Its operation is still chosen by itself, from where it ends.)
    if let Some((_, mut e)) = shown {
        if let Some(was) = crate::extrude::params(world) {
            e.op = was.op;
        }
        crate::extrude::set_params(world, e, "Drag depth");
    }
}

/// The depth (mm, never zero) and flip of a face pulled `along` mm along its normal from the
/// signed depth `start`, snapped as the extrude arrow snaps a drag, no finer than what pulls it
/// is held (`finest`, m) in a room of `scale` mm per metre.
pub fn pulled_depth(start: f64, along: f32, scale: f32, finest: f32) -> (f64, bool) {
    let signed = start + f64::from(along);
    // `snap_step` takes the steps no finer than 2.5 of its "pixels": the finest of the
    // room (in the model's mm) is 2.5 of them.
    let step = crate::extrude::snap_step(2.5 / (finest * scale));
    let depth = ((signed.abs() / step).round() * step).max(step);
    (depth, signed < 0.0)
}

/// Where an exploded view is played to: from `start`, by the hand pulled `pulled` m towards
/// the body (negative: pushed away), [`EXPLODE_REACH`] for the whole way.
pub fn exploded_at(start: f64, pulled: f32) -> f64 {
    (start + f64::from(pulled / EXPLODE_REACH)).clamp(0.0, 1.0)
}

/// Shows the active assembly's exploded view (the one shown, else its first); `false` when it
/// has none (or the tab is not an assembly).
fn show_exploded_view(world: &mut World) -> bool {
    use crate::assembly::explode::ExplodeUi;
    let Some((element, first)) = world.get_resource::<crate::ActiveDocument>().and_then(|d| {
        let el = crate::assembly::active_assembly(d)?;
        let first = crate::assembly::active_model(d)?.exploded_views.first()?.id;
        Some((el, first))
    }) else {
        return false;
    };
    let Some(mut ui) = world.get_resource_mut::<ExplodeUi>() else {
        return false;
    };
    if ui.active.is_none_or(|(el, _)| el != element) {
        ui.active = Some((element, first));
        ui.fraction = 0.0;
    }
    true
}

/// The measured points and the line between them.
fn draw(tool: Res<VrTool>, stage: Res<VrStage>, mut gizmos: Gizmos<VrGizmos>) {
    let VrTool::Measure(points) = &*tool else {
        return;
    };
    let colour = Color::srgb(1.0, 0.85, 0.2);
    let r = super::input::CURSOR_RADIUS * stage.stage.scale;
    for p in points {
        gizmos.sphere(Isometry3d::from_translation(*p), r, colour);
    }
    if let [a, b] = points.as_slice() {
        gizmos.line(*a, *b, colour);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two points measure the distance between them; one asks for the second.
    #[test]
    fn measure_reads_out_the_distance() {
        let one = VrTool::Measure(vec![Vec3::ZERO]);
        assert_eq!(one.readout(), Some(tr("vr-measure-hint")));
        let two = VrTool::Measure(vec![Vec3::ZERO, Vec3::new(3.0, 4.0, 0.0)]);
        assert!(
            two.readout().unwrap().contains("5.000"),
            "{:?}",
            two.readout()
        );
        assert_eq!(VrTool::Select.readout(), None);
    }

    /// A face pulled 12.3 mm out from a 5 mm extrude, at life size: 17 mm (the step no finer
    /// than a hand's millimetre, 1 mm); pushed back through the face, the other way.
    #[test]
    fn a_pulled_face_snaps_to_the_hand() {
        assert_eq!(
            pulled_depth(5.0, 12.3, 1000.0, HAND_RESOLUTION),
            (17.0, false)
        );
        assert_eq!(
            pulled_depth(5.0, -9.0, 1000.0, HAND_RESOLUTION),
            (4.0, true)
        );
        // On a table a tenth of life size, a hand's millimetre is 10 mm of the model.
        assert_eq!(
            pulled_depth(5.0, 22.0, 10000.0, HAND_RESOLUTION),
            (30.0, false)
        );
    }

    /// Pulled an arm's reach towards the body an assembled view is all exploded; pushed away
    /// half that, half way back; never past either end.
    #[test]
    fn the_hand_plays_the_exploded_view() {
        assert_eq!(exploded_at(0.0, EXPLODE_REACH), 1.0);
        assert_eq!(exploded_at(1.0, -EXPLODE_REACH / 2.0), 0.5);
        assert_eq!(exploded_at(0.5, 2.0 * EXPLODE_REACH), 1.0);
        assert_eq!(exploded_at(0.5, -2.0 * EXPLODE_REACH), 0.0);
    }
}
