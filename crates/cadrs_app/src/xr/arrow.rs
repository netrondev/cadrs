//! The open extrude's arrow in the room: the trigger on it takes hold of it, and while it is
//! held its end follows the ray, as the desktop's follows the mouse. The depth snaps as finely
//! as a ray is held, previews as it goes, and is one step when the arrow is let go. The
//! dialog stays open, for the rest of what it asks.

use bevy::camera::visibility::RenderLayers;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::input::{Aim, Aiming, VrHand, VrPointer};
use super::picker::HAND_PIXEL;
use super::steady::Steady;
use super::{vr_on, SideInterface, Station, VrHead, VrStage, VR_OVERLAY_LAYER};
use crate::extrude::{ArrowState, ExtrudeSession, ARROW_GRAB};
use crate::manipulator::Arrow3d;
use crate::viewport::ViewportView;

/// The arrow's length (the headset's pixels): about 5°, long enough to see which way it goes
/// and to point at without care.
pub const LENGTH: f32 = 90.0;

/// A ray nearer to the arrow's own direction than this (radians, 10°) says nothing of how far
/// along it is pulled: the arrow stays as it is.
pub const ALONG: f32 = 0.175;

/// Nearer than this (radians, 20°) to the line of sight an arrow is seen end on, a third of its
/// length or less: its end can't be pointed along it, and follows the hand itself instead,
/// nearer and further off.
pub const END_ON: f32 = 0.35;

/// The depth beside the arrow while it is pulled, where the eyes are.
pub(super) const READOUT: SideInterface = SideInterface {
    name: "vr-depth",
    pixels: UVec2::new(260, 84),
    width: READOUT_ANGLE,
    layer: 20,
    order: super::EYE_ORDER - 5,
    station: Station {
        ahead: 0.0,
        beside: 0.0,
        below: 0.0,
    },
};
/// How wide it looks (radians, 6.5°: its digits a degree and a half high), however far off the
/// arrow is; its width in the room a metre off.
const READOUT_ANGLE: f32 = 0.113;
const READOUT_FONT: f32 = 46.0;

#[derive(Resource)]
struct Readout {
    panel: Entity,
    text: Entity,
}

fn spawn_readout(world: &mut World) {
    let node = Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    };
    let Some((ui, panel)) = READOUT.spawn(world, node) else {
        return;
    };
    // (It is only looked at: nothing on it takes the ray, and it is over the part.)
    world
        .entity_mut(panel)
        .remove::<(super::VrPanel, super::keyboard::SidePanel, Station)>()
        .insert(RenderLayers::layer(VR_OVERLAY_LAYER));
    let colour = world.resource::<cadrs_ui::Theme>().foreground;
    let text = world
        .spawn((
            Name::new("vr-depth-value"),
            Text::new(""),
            TextFont::from_font_size(READOUT_FONT),
            TextColor(colour),
            TextLayout::no_wrap(),
            ChildOf(ui),
        ))
        .id();
    world.insert_resource(Readout { panel, text });
}

/// The depth, by the tip of the arrow and facing the eyes, while the arrow is pulled.
fn read_out(world: &mut World) {
    let depth = pulled_to(world);
    let (panel, text) = {
        let r = world.resource::<Readout>();
        (r.panel, r.text)
    };
    let mut place = None;
    if depth.is_some()
        && let Some((foot, axis, signed)) = world.resource::<ArrowState>().handle()
    {
        let way = if signed < 0.0 { -axis } else { axis };
        let px = world.resource::<ViewportView>().view.px_flat(foot);
        let stage = world.resource::<VrStage>().stage;
        let tip = stage.to_stage(foot + way * LENGTH * px);
        let head = world
            .query_filtered::<&Transform, With<VrHead>>()
            .iter(world)
            .next()
            .copied()
            .unwrap_or_default();
        let to = tip - head.translation;
        let off = to.length();
        if off > 0.0 {
            let facing = Transform::from_translation(tip).looking_to(to, Vec3::Y);
            // To the right of the tip, clear of the arrow and the ray.
            let aside = facing.rotation * Vec3::X * (0.75 * READOUT_ANGLE * off);
            place = Some(
                facing
                    .with_translation(tip + aside)
                    .with_scale(Vec3::splat(off)),
            );
        }
    }
    let want = if place.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    if let Some(mut v) = world.get_mut::<Visibility>(panel) {
        v.set_if_neq(want);
    }
    if let (Some(to), Some(mut t)) = (place, world.get_mut::<Transform>(panel)) {
        t.set_if_neq(to);
    }
    if let (Some(depth), Some(mut t)) = (depth, world.get_mut::<Text>(text))
        && t.0 != depth
    {
        t.0 = depth;
    }
}

/// The arrow held: by which hand, its direction, the point of it the ray met first and the
/// signed depth then (mm).
#[derive(Resource, Default, Debug)]
pub struct Held {
    hold: Option<Hold>,
    /// The arrow shown points at the eyes, or straight away from them.
    pub end_on: bool,
}

#[derive(Clone, Copy, Debug)]
struct Hold {
    hand: Entity,
    axis: Vec3,
    from: Vec3,
    start: f64,
    /// Where the hand was, for an arrow taken end on ([`END_ON`]).
    hand_at: Option<Vec3>,
}

pub(super) fn build(app: &mut App) {
    app.init_resource::<Held>()
        .add_systems(PostStartup, spawn_readout.run_if(vr_on))
        .add_systems(
            Update,
            (pull, show, read_out.run_if(resource_exists::<Readout>))
                .chain()
                .after(super::input::Systems)
                .run_if(vr_on),
        );
}

/// The arrow in the room (the desktop's own is drawn flat, on the monitor).
#[derive(Component)]
struct RoomArrow;

fn show(
    handle: Handle,
    mut held: ResMut<Held>,
    hands: Query<&Aiming>,
    heads: Query<&Transform, With<VrHead>>,
    stage: Res<VrStage>,
    mut shown: Query<(Entity, &mut Arrow3d), With<RoomArrow>>,
    mut commands: Commands,
) {
    let want = handle.at().map(|(foot, dir)| Arrow3d {
        base: foot,
        dir,
        length_px: LENGTH,
        hot: held.hold.is_some() || hands.iter().any(|a| matches!(a.0, Aim::Arrow { .. })),
    });
    let end_on = want.zip(heads.iter().next()).is_some_and(|(a, head)| {
        let sight = a.base - stage.stage.to_world(head.translation);
        ends_on(a.dir, sight)
    });
    if held.end_on != end_on {
        held.end_on = end_on;
    }
    match (want, shown.iter_mut().next()) {
        (Some(a), Some((_, mut was))) => {
            was.set_if_neq(a);
        }
        (Some(a), None) => {
            commands
                .spawn((crate::manipulator::arrow("vr-extrude-arrow", a), RoomArrow))
                .insert(RenderLayers::layer(VR_OVERLAY_LAYER));
        }
        (None, Some((e, _))) => commands.entity(e).despawn(),
        (None, None) => {}
    }
}

/// The arrow as a hand can take it.
#[derive(SystemParam)]
pub struct Handle<'w, 's> {
    session: Option<Res<'w, ExtrudeSession>>,
    state: Option<Res<'w, ArrowState>>,
    view: Res<'w, ViewportView>,
    keyboards: Query<'w, 's, &'static Visibility, With<super::keyboard::KeyboardPanel>>,
}

impl Handle<'_, '_> {
    /// Where the shown arrow stands and which way it points (world).
    fn at(&self) -> Option<(Vec3, Vec3)> {
        self.session.as_ref()?;
        // (Drawn over everything, it would lie across the keyboard's keys, which stand before it.)
        if self.keyboards.iter().any(|v| *v != Visibility::Hidden) {
            return None;
        }
        let (foot, axis, signed) = self.state.as_ref()?.handle()?;
        Some((foot, if signed < 0.0 { -axis } else { axis }))
    }

    /// How far off in the room (m) the world ray (`o`, unit `d`) passes the shown arrow, when
    /// it passes as near as the desktop's pointer must be to take it; `scale` the room's mm to
    /// the metre.
    pub fn under(&self, (o, d): (Vec3, Vec3), scale: f32) -> Option<f32> {
        let (foot, way) = self.at()?;
        let tip = way * LENGTH * self.view.view.px_flat(foot);
        // The nearest the ray comes to the arrow, from its foot to its tip.
        let along = nearest_along(foot, tip.normalize_or(way), o, d)
            .map_or(0.0, |s| (s / tip.length()).clamp(0.0, 1.0));
        let p = foot + tip * along;
        let t = (p - o).dot(d);
        let near = t * (ARROW_GRAB * HAND_PIXEL).tan();
        (t > 0.0 && (o + d * t).distance(p) < near).then_some(t / scale)
    }
}

/// Whether an arrow in the direction `way` is seen end on along `sight`.
fn ends_on(way: Vec3, sight: Vec3) -> bool {
    sight.normalize_or_zero().dot(way.normalize_or_zero()).abs() > END_ON.cos()
}

/// How far along the line from `p` in the unit direction `u` the line from `o` along the unit
/// `d` passes nearest it: none when the two are within [`ALONG`] of parallel.
pub fn nearest_along(p: Vec3, u: Vec3, o: Vec3, d: Vec3) -> Option<f32> {
    let cos = u.dot(d);
    let sin2 = 1.0 - cos * cos;
    if sin2 < ALONG.sin().powi(2) {
        return None;
    }
    let w = p - o;
    Some((cos * w.dot(d) - w.dot(u)) / sin2)
}

/// The depth the held arrow is pulled to, as typed ("25 mm", behind the sketch negative).
pub fn pulled_to(world: &World) -> Option<String> {
    world.resource::<Held>().hold?;
    let over = world.resource::<crate::parts::PartOverride>();
    let (_, e) = over.extrude.as_ref()?;
    Some(if e.flip {
        format!("−{}", e.depth_expr)
    } else {
        e.depth_expr.clone()
    })
}

fn pull(world: &mut World) {
    let Some(hold) = world.resource::<Held>().hold else {
        take(world);
        return;
    };
    let hand = world.get::<VrHand>(hold.hand).cloned();
    let pulling = hand.is_some_and(|h| h.buttons.select && h.tracked);
    if !world.contains_resource::<ExtrudeSession>() {
        world.resource_mut::<Held>().hold = None;
        return;
    }
    if !pulling {
        super::tools::keep_depth(world);
        world.resource_mut::<Held>().hold = None;
        return;
    }
    let stage = world.resource::<VrStage>().stage;
    let Some((o, d)) = world.get::<Steady>(hold.hand).and_then(Steady::ray) else {
        return;
    };
    let (o, d) = (stage.to_world(o), stage.dir_to_world(d));
    let moved = match hold.hand_at {
        Some(was) => Some((o - was).dot(hold.axis)),
        None => nearest_along(hold.from, hold.axis, o, d),
    };
    if let Some(moved) = moved {
        let finest = super::tools::RAY_RESOLUTION;
        let (depth, flip) = super::tools::pulled_depth(hold.start, moved, stage.scale, finest);
        super::tools::preview_depth(world, depth, flip);
    }
}

/// The trigger pulled on the arrow takes it.
fn take(world: &mut World) {
    let Some(hand) = world.resource::<VrPointer>().hand else {
        return;
    };
    let (Some(h), Some(aim), Some(steady)) = (
        world.get::<VrHand>(hand),
        world.get::<Aiming>(hand),
        world.get::<Steady>(hand),
    ) else {
        return;
    };
    if !h.rose(|b| b.select) || !matches!(steady.click(aim.0), Aim::Arrow { .. }) {
        return;
    }
    let Some((o, d)) = steady.ray() else { return };
    let stage = world.resource::<VrStage>().stage;
    let (o, d) = (stage.to_world(o), stage.dir_to_world(d));
    let Some((foot, axis, start)) = world.resource::<ArrowState>().handle() else {
        return;
    };
    let from = foot + axis * nearest_along(foot, axis, o, d).unwrap_or(0.0);
    world.resource_mut::<Held>().hold = Some(Hold {
        hand,
        axis,
        from,
        start,
        hand_at: ends_on(axis, d).then_some(o),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An arrow at the eyes or straight away from them is end on; one a ray can still be pointed
    /// along is not.
    #[test]
    fn an_arrow_is_end_on_along_the_line_of_sight() {
        let sight = Vec3::new(0.0, 0.6, -0.8);
        let square = sight.any_orthonormal_vector();
        let at = |a: f32| Quat::from_axis_angle(square, a) * sight;
        assert!(ends_on(sight, sight * 500.0) && ends_on(-sight, sight * 500.0));
        assert!(ends_on(at(0.9 * END_ON), sight) && !ends_on(at(1.1 * END_ON), sight));
        assert!(!ends_on(square, sight));
        // (Wherever a ray tells nothing, the hand does.)
        const { assert!(ALONG < END_ON) };
    }

    /// A ray through a point of the line passes it there; one a little beside, as far along; one
    /// along the line tells nothing.
    #[test]
    fn a_ray_says_how_far_along_the_arrow_it_points() {
        let (p, u) = (Vec3::new(3.0, -2.0, 7.0), Vec3::new(1.0, 2.0, 2.0) / 3.0);
        let o = Vec3::new(120.0, -80.0, 200.0);
        for s in [-25.0, 0.0, 14.5, 90.0] {
            let to = p + u * s;
            let d = (to - o).normalize();
            assert!((nearest_along(p, u, o, d).unwrap() - s).abs() < 1e-2);
            // Beside it, square to both: as far along.
            let off = u.cross(d).normalize() * 4.0;
            let got = nearest_along(p, u, o + off, d).unwrap();
            assert!((got - s).abs() < 1e-2);
        }
        assert_eq!(nearest_along(p, u, o, u), None);
        assert_eq!(nearest_along(p, u, o, -u), None);
    }
}
