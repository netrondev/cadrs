//! The names of the default planes, by their corners in the room, while a sketch waits for its
//! plane: the desktop writes them flat on its view, which is the monitor's here.

use bevy::prelude::*;

use super::{vr_on, SideInterface, Station, VrHead, VrStage};
use crate::viewport::{PlaneKind, PlanesVisible};

/// How wide a name looks (radians, 4°: its letters nearly a degree high), however far off its
/// plane is; its width in the room a metre off.
const ANGLE: f32 = 0.07;
const PIXELS: UVec2 = UVec2::new(150, 50);
const FONT: f32 = 30.0;

/// Each plane's own image (`layer`, `order`).
const fn tag(name: &'static str, layer: usize, order: isize) -> SideInterface {
    SideInterface {
        name,
        pixels: PIXELS,
        width: ANGLE,
        layer,
        order: super::EYE_ORDER - order,
        station: Station {
            ahead: 0.0,
            beside: 0.0,
            below: 0.0,
        },
    }
}

pub(super) const TAGS: [(PlaneKind, &str, SideInterface); 3] = [
    (PlaneKind::Top, "vr-shelf-plane-top", tag("vr-name-top", 21, 6)),
    (PlaneKind::Front, "vr-shelf-plane-front", tag("vr-name-front", 22, 7)),
    (PlaneKind::Right, "vr-shelf-plane-right", tag("vr-name-right", 23, 8)),
];

#[derive(Component)]
struct PlaneName(PlaneKind);

pub(super) fn build(app: &mut App) {
    app.add_systems(PostStartup, spawn.run_if(vr_on))
        .add_systems(Update, show.after(super::input::Systems).run_if(vr_on));
}

fn spawn(world: &mut World) {
    let colour = world.resource::<cadrs_ui::Theme>().foreground;
    for (plane, words, tag) in TAGS {
        let node = Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        };
        let Some((ui, panel)) = tag.spawn(world, node) else {
            return;
        };
        // (It is only looked at: the ray goes through it.)
        world
            .entity_mut(panel)
            .remove::<(super::VrPanel, super::keyboard::SidePanel, Station)>()
            .insert(PlaneName(plane));
        // (Drawn where it stands: a plane's corner may be behind the shelf.)
        if let Some(MeshMaterial3d(m)) = world.get::<MeshMaterial3d<StandardMaterial>>(panel).cloned()
            && let Some(mut m) = world.resource_mut::<Assets<StandardMaterial>>().get_mut(&m)
        {
            m.depth_bias = 0.0;
        }
        world.spawn((
            Name::new("vr-plane-name"),
            Text::new(cadrs_ui::i18n::tr(words)),
            TextFont::from_font_size(FONT),
            TextColor(colour),
            TextLayout::no_wrap(),
            ChildOf(ui),
        ));
    }
}

fn show(
    session: Option<Res<crate::sketch::SketchSession>>,
    planes: Res<PlanesVisible>,
    stage: Res<VrStage>,
    parts: Res<crate::parts::PartCache>,
    heads: Query<&Transform, (With<VrHead>, Without<PlaneName>)>,
    mut names: Query<(&PlaneName, &mut Transform, &mut Visibility)>,
) {
    let waits = session.is_some_and(|s| s.waiting_for_plane);
    let Some(head) = heads.iter().next() else {
        return;
    };
    let part = parts
        .shown_bounds()
        .map(|b| <[_; 2]>::from(b).map(|p: [f64; 3]| Vec3::from_array(p.map(|x| x as f32))));
    for (PlaneName(plane), mut at, mut shown) in &mut names {
        let to = (waits && planes.0[*plane as usize])
            .then(|| clear_corner(*plane, stage.stage.to_world(head.translation), part))
            .flatten()
            .and_then(|corner| beside(stage.stage.to_stage(corner), head.translation));
        shown.set_if_neq(if to.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(to) = to {
            at.set_if_neq(to);
        }
    }
}

/// The corner of `plane` its name stands on, seen from `eyes` (mm): its label's, or the next one
/// round that is not seen against the part (within `part`): there it read as the name of the face
/// behind it, which is what a pull on it takes.
fn clear_corner(plane: PlaneKind, eyes: Vec3, part: Option<[Vec3; 2]>) -> Option<Vec3> {
    let turn = Quat::from_axis_angle(plane.u().cross(plane.v()), std::f32::consts::FRAC_PI_2);
    std::iter::successors(Some(plane.label_corner()), |c| Some(turn * *c))
        .take(4)
        .find(|c| part.is_none_or(|b| !looks_through(eyes, *c, b)))
}

/// Whether the line from `eyes` through `at` meets the box `lo` to `hi`, before `at` or after.
fn looks_through(eyes: Vec3, at: Vec3, [lo, hi]: [Vec3; 2]) -> bool {
    let (mut near, mut far) = (0f32, f32::INFINITY);
    let way = at - eyes;
    for i in 0..3 {
        let (a, b) = ((lo[i] - eyes[i]) / way[i], (hi[i] - eyes[i]) / way[i]);
        // (Along the box's side: between its planes all the way, or never.)
        if way[i] == 0.0 {
            if eyes[i] < lo[i] || eyes[i] > hi[i] {
                return false;
            }
            continue;
        }
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    near <= far
}

/// A name standing on `corner`, facing the eyes.
fn beside(corner: Vec3, eyes: Vec3) -> Option<Transform> {
    let to = corner - eyes;
    let off = to.length();
    // (Right at the eyes there is no way to face them.)
    to.try_normalize()?;
    let facing = Transform::from_translation(corner).looking_to(to, Vec3::Y);
    let half = ANGLE * off / 2.0 * PIXELS.y as f32 / PIXELS.x as f32;
    Some(
        facing
            .with_translation(corner + facing.rotation * Vec3::Y * half)
            .with_scale(Vec3::splat(off)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plane's name stands on a corner of it that is not seen against the part.
    #[test]
    fn a_name_is_not_written_on_the_part() {
        let eyes = Vec3::new(0.0, -300.0, 300.0);
        let plate = [Vec3::new(-40.0, -25.0, 0.0), Vec3::new(40.0, 25.0, 10.0)];
        for plane in [PlaneKind::Top, PlaneKind::Front, PlaneKind::Right] {
            let label = plane.label_corner();
            assert_eq!(clear_corner(plane, eyes, None), Some(label));
            let at = clear_corner(plane, eyes, Some(plate)).unwrap();
            assert!(!looks_through(eyes, at, plate));
            // (A corner of the same square.)
            assert!((at.length() - label.length()).abs() < 1e-3);
            assert!(at.dot(plane.u().cross(plane.v())).abs() < 1e-3);
        }
        assert!(looks_through(eyes, Vec3::new(0.0, -150.0, 152.5), plate));
    }
}
