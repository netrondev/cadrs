//! Comfort: while the room moves round the user (a hand dragging it, two hands turning or
//! scaling it, a SpaceMouse, a turn or a teleport), the edges of the view darken, a vignette, so
//! the eyes see less motion the body does not feel. The middle stays clear; how dark the edges
//! go follows how fast the room moves, and it fades out when the room stops.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use super::stage::Stage;
use super::{VR_LAYER, VrHead, VrStage, vr_on};

/// How far in front of the eyes the vignette is (m): nearer than anything else in the room,
/// beyond the eye cameras' near plane.
const VIGNETTE_DISTANCE: f32 = 0.06;
/// The widest half-angle it covers (radians): beyond any headset's field of view.
const VIGNETTE_HALF_ANGLE: f32 = 1.3;
/// Within this angle off the middle (radians) the view stays clear; beyond this one it is as
/// dark as the motion makes it.
const CLEAR_WITHIN: f32 = 0.45;
const DARK_FROM: f32 = 0.85;
/// The motion at which the edges are fully dark: a metre a second of the room sliding past, a
/// radian a second of it turning, or its size changing by a factor e a second.
const FULL_SLIDE: f32 = 1.0;
const FULL_TURN: f32 = 1.0;
const FULL_ZOOM: f32 = 1.0;
/// How dark the edges go at most, and how quickly (per second) the vignette follows the motion.
const MAX_DARK: f32 = 0.85;
const FOLLOW_RATE: f32 = 8.0;
/// The vignette's image (px, square).
const PIXELS: u32 = 128;

pub(super) fn build(app: &mut App) {
    app.add_systems(PostStartup, spawn.run_if(vr_on))
        .add_systems(Update, follow.run_if(vr_on));
}

#[derive(Component)]
struct Vignette;

/// How strongly the room moving from `was` to `now` in `dt` seconds darkens the edges (0 to 1),
/// as the eyes at `head` (m, the room) see it.
pub fn strength(was: &Stage, now: &Stage, head: Vec3, dt: f32) -> f32 {
    if dt <= 0.0 {
        return 0.0;
    }
    // Where the model point under the head was is now somewhere else in the room: that slide.
    let under = was.to_world(head);
    let slide = now.to_stage(under).distance(head) / dt;
    // (By the tangent: the cosine of a small angle is 1 to a float.)
    let by = now.rotation * was.rotation.inverse();
    let turn = 2.0 * by.xyz().length().atan2(by.w.abs()) / dt;
    let zoom = (now.scale / was.scale).ln().abs() / dt;
    (slide / FULL_SLIDE)
        .max(turn / FULL_TURN)
        .max(zoom / FULL_ZOOM)
        .clamp(0.0, 1.0)
}

/// How dark the vignette's image is at a point `r` of the way from its middle to its edge (0 at
/// the middle, 1 at the edge's middle), by the angle off the middle that point is seen at.
pub fn darkness_at(r: f32) -> f32 {
    let angle = (r * VIGNETTE_HALF_ANGLE.tan()).atan();
    let t = ((angle - CLEAR_WITHIN) / (DARK_FROM - CLEAR_WITHIN)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    heads: Query<Entity, With<VrHead>>,
) {
    let Some(head) = heads.iter().next() else {
        return;
    };
    let mut data = Vec::with_capacity((PIXELS * PIXELS * 4) as usize);
    let half = PIXELS as f32 / 2.0;
    for y in 0..PIXELS {
        for x in 0..PIXELS {
            let p = (Vec2::new(x as f32, y as f32) + 0.5 - half) / half;
            let a = darkness_at(p.length());
            data.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    let image = Image::new(
        Extent3d {
            width: PIXELS,
            height: PIXELS,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    let size = 2.0 * VIGNETTE_DISTANCE * VIGNETTE_HALF_ANGLE.tan();
    commands.spawn((
        Name::new("vr-vignette"),
        Vignette,
        ChildOf(head),
        Mesh3d(meshes.add(Rectangle::from_length(size))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::BLACK.with_alpha(0.0),
            base_color_texture: Some(images.add(image)),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        })),
        Transform::from_xyz(0.0, 0.0, -VIGNETTE_DISTANCE),
        RenderLayers::layer(VR_LAYER),
        Visibility::Hidden,
    ));
}

/// The vignette follows the room's motion.
fn follow(
    stage: Res<VrStage>,
    heads: Query<&Transform, With<VrHead>>,
    mut vignettes: Query<(&MeshMaterial3d<StandardMaterial>, &mut Visibility), With<Vignette>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    time: Res<Time>,
    mut last: Local<Option<Stage>>,
    mut shown: Local<f32>,
    board: Res<super::board::Board>,
    mut drawing: Local<bool>,
) {
    let dt = time.delta_secs();
    let head = heads.iter().next().map_or(Vec3::ZERO, |t| t.translation);
    // The room follows the drafting board's view while that is up, unseen: nothing moves.
    let unseen = board.shown() || *drawing;
    *drawing = board.shown();
    let want = last
        .filter(|_| !unseen)
        .map_or(0.0, |was| strength(&was, &stage.stage, head, dt))
        * MAX_DARK;
    *last = Some(stage.stage);
    *shown += (want - *shown) * (FOLLOW_RATE * dt).min(1.0);
    for (m, mut vis) in &mut vignettes {
        let on = *shown > 1.0 / 255.0;
        let v = if on {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != v {
            *vis = v;
        }
        if on && let Some(mut mat) = materials.get_mut(&m.0) {
            mat.base_color = Color::BLACK.with_alpha(*shown);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A still room shows nothing; the room sliding, turning or scaling at its full rate darkens
    /// the edges fully, and half as fast half as much.
    #[test]
    fn the_vignette_follows_the_motion() {
        let s = Stage::default();
        let head = Vec3::new(0.0, 1.2, 0.0);
        assert_eq!(strength(&s, &s, head, 0.1), 0.0);
        let slid = Stage {
            anchor: s.anchor + Vec3::X * s.scale * FULL_SLIDE * 0.1,
            ..s
        };
        assert!((strength(&s, &slid, head, 0.1) - 1.0).abs() < 1e-4);
        let half = Stage {
            rotation: Stage::level(FULL_TURN * 0.05),
            ..s
        };
        assert!((strength(&s, &half, head, 0.1) - 0.5).abs() < 1e-3);
        let zoomed = Stage {
            scale: s.scale * (FULL_ZOOM * 0.1).exp(),
            ..s
        };
        assert!((strength(&s, &zoomed, head, 0.1) - 1.0).abs() < 1e-3);
    }

    /// The middle of the view is clear and the edge dark.
    #[test]
    fn clear_in_the_middle_dark_at_the_edge() {
        assert_eq!(darkness_at(0.0), 0.0);
        assert_eq!(darkness_at(1.0), 1.0);
        assert!(darkness_at(0.3) < darkness_at(0.6));
    }
}
