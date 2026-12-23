//! The open extrude's arrow in the room: the trigger on it takes hold of it, and while it is
//! held its end follows the ray, as the desktop's follows the mouse. The depth snaps as finely
//! as a hand is placed, previews as it goes, and is one step when the arrow is let go. The
//! dialog stays open, for the rest of what it asks.

use bevy::camera::visibility::RenderLayers;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::input::{Aim, Aiming, VrHand, VrPointer};
use super::picker::HAND_PIXEL;
use super::steady::Steady;
use super::{vr_on, VrStage, VR_LAYER};
use crate::extrude::{ArrowState, ExtrudeSession, ARROW_GRAB};
use crate::manipulator::Arrow3d;
use crate::viewport::ViewportView;

/// The arrow's length (the headset's pixels): about 5°, long enough to see which way it goes
/// and to point at without care.
pub const LENGTH: f32 = 90.0;

/// A ray nearer to the arrow's own direction than this (radians, 10°) says nothing of how far
/// along it is pulled: the arrow stays as it is.
pub const ALONG: f32 = 0.175;

/// The arrow held: by which hand, its direction, the point of it the ray met first and the
/// signed depth then (mm).
#[derive(Resource, Default, Debug)]
pub struct Held(Option<Hold>);

#[derive(Clone, Copy, Debug)]
struct Hold {
    hand: Entity,
    axis: Vec3,
    from: Vec3,
    start: f64,
}

pub(super) fn build(app: &mut App) {
    app.init_resource::<Held>().add_systems(
        Update,
        (pull, show)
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
    held: Res<Held>,
    hands: Query<&Aiming>,
    mut shown: Query<(Entity, &mut Arrow3d), With<RoomArrow>>,
    mut commands: Commands,
) {
    let want = handle.at().map(|(foot, dir)| Arrow3d {
        base: foot,
        dir,
        length_px: LENGTH,
        hot: held.0.is_some() || hands.iter().any(|a| matches!(a.0, Aim::Arrow { .. })),
    });
    match (want, shown.iter_mut().next()) {
        (Some(a), Some((_, mut was))) => {
            was.set_if_neq(a);
        }
        (Some(a), None) => {
            commands
                .spawn((crate::manipulator::arrow("vr-extrude-arrow", a), RoomArrow))
                .insert(RenderLayers::layer(VR_LAYER));
        }
        (None, Some((e, _))) => commands.entity(e).despawn(),
        (None, None) => {}
    }
}

/// The arrow as a hand can take it.
#[derive(SystemParam)]
pub struct Handle<'w> {
    session: Option<Res<'w, ExtrudeSession>>,
    state: Option<Res<'w, ArrowState>>,
    view: Res<'w, ViewportView>,
}

impl Handle<'_> {
    /// Where the shown arrow stands and which way it points (world).
    fn at(&self) -> Option<(Vec3, Vec3)> {
        self.session.as_ref()?;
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

fn pull(world: &mut World) {
    let Some(hold) = world.resource::<Held>().0 else {
        take(world);
        return;
    };
    let hand = world.get::<VrHand>(hold.hand).cloned();
    let pulling = hand.is_some_and(|h| h.buttons.select && h.tracked);
    if !world.contains_resource::<ExtrudeSession>() {
        world.resource_mut::<Held>().0 = None;
        return;
    }
    if !pulling {
        super::tools::keep_depth(world);
        world.resource_mut::<Held>().0 = None;
        return;
    }
    let stage = world.resource::<VrStage>().stage;
    let Some((o, d)) = world.get::<Steady>(hold.hand).and_then(Steady::ray) else {
        return;
    };
    let (o, d) = (stage.to_world(o), stage.dir_to_world(d));
    if let Some(moved) = nearest_along(hold.from, hold.axis, o, d) {
        let (depth, flip) = super::tools::pulled_depth(hold.start, moved, stage.scale);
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
    world.resource_mut::<Held>().0 = Some(Hold {
        hand,
        axis,
        from,
        start,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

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
