//! The hand's tools, chosen on the wrist panel: **Select** (the trigger on the model selects a
//! face), **Measure** (the trigger on two points of the model: the distance between them, drawn
//! and read out on the wrist) and **Section** (while the trigger is held the hand is a knife:
//! the model is cut by the plane of the palm, along the way the hand points, and the side to
//! the hand's right goes; turning the wrist turns the cut; let go and the section stays;
//! Section again ends it) and **Explode** (an assembly's exploded view, its first unless one is
//! shown: holding the trigger, the hand pulled back towards the body explodes it and pushed
//! away puts it back together, an arm's reach for the whole way).

use bevy::prelude::*;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::style::Selected;

use super::input::{Aim, Aiming, VrHand, VrPointer};
use super::{VrGizmos, VrHead, VrStage, vr_on};

/// How far (m) the hand moves, towards the body or away, to play an exploded view from
/// assembled to exploded: about an arm's comfortable reach.
pub const EXPLODE_REACH: f32 = 0.5;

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
}

impl VrTool {
    /// The wrist button that chooses it.
    fn button(&self) -> &'static str {
        match self {
            VrTool::Select => "vr-tool-select",
            VrTool::Measure(_) => "vr-tool-measure",
            VrTool::Section => "vr-tool-section",
            VrTool::Explode(_) => "vr-tool-explode",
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
        }
    }
}

/// The wrist's tool buttons, in their order (each named as its catalog key).
pub const BUTTONS: [&str; 4] = [
    "vr-tool-select",
    "vr-tool-measure",
    "vr-tool-section",
    "vr-tool-explode",
];

fn on_tool_button(
    a: On<bevy::ui_widgets::Activate>,
    names: Query<&Name>,
    mut commands: Commands,
) {
    let Ok(name) = names.get(a.entity).map(|n| n.as_str().to_owned()) else {
        return;
    };
    let chosen = match name.as_str() {
        "vr-tool-select" => VrTool::Select,
        "vr-tool-measure" => VrTool::Measure(Vec::new()),
        "vr-tool-section" => VrTool::Section,
        "vr-tool-explode" => VrTool::Explode(None),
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
        VrTool::Select => {}
    }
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
        assert!(two.readout().unwrap().contains("5.000"), "{:?}", two.readout());
        assert_eq!(VrTool::Select.readout(), None);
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
