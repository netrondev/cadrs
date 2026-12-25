//! The parts' lines as the eyes see them in the room. The desktop view's are made for its own
//! orthographic camera: without the edges on the parts' far side of it, with round faces'
//! outlines as seen from its side, and brought nearer than their faces by what its depth
//! needs. The room draws its own beside them ([`ROOM_LAYER`], [`DESK_LAYER`]).

use bevy::camera::visibility::RenderLayers;
use bevy::gizmos::GizmoMeshSystems;
use bevy::gizmos::config::{GizmoConfigGroup, GizmoConfigStore, GizmoLineJoint};
use bevy::gizmos::gizmos::GizmoStorage;
use bevy::prelude::*;

use super::{VrHead, VrMode, VrStage};
use crate::GizmoGroups;
use crate::parts::{
    EdgeHighlightGizmos, FaceHoverGizmos, PartCache, PartEdgeGizmos, PartOutlineGizmos, PartsSet,
    ReferenceEdgeGizmos, RetainedEdges, RoomEdgeGizmos,
};
use crate::viewport::{EdgeOnGizmos, MainCamera, PlaneEdgeGizmos, PlaneKind};

/// What only the desktop's view of the model draws, not the room.
pub const DESK_LAYER: usize = 18;
/// What only the room draws of the model (and not while the drafting board is up).
pub const ROOM_LAYER: usize = 19;

/// The room's plain edges, how wide (px of the eye's).
const EDGE_PX: f32 = 2.0;
/// Hovered and picked edges and faces: what a hand is about to pick is seen at a glance.
const HIGHLIGHT_PX: f32 = 5.0;
/// A dialog's picked edges have a dark core over the highlight.
const REFERENCE_PX: f32 = 2.0;

/// A line is as wide as its pixels but as deep as its middle, so a face that leans towards the
/// eye beside it is nearer than the line's rim, by the rim's distance times the lean. This is
/// the lean (a tangent) a line still lies over: 63° from square to the eye. Of two faces that
/// meet in a corner's inside at a right angle only one can lean by more than 45°, so at least
/// half of the corner's line always shows, and mostly all of it.
const LEAN: f32 = 2.0;

/// The headset eyes' near plane (m): the OpenXR plugin's (`XrProjection`).
const EYE_NEAR: f32 = 0.1;

/// Hovered and picked edges and faces, in the room.
#[derive(Default, Reflect, GizmoConfigGroup)]
struct RoomHighlightGizmos;

/// The dark core of a dialog's picked edges, in the room.
#[derive(Default, Reflect, GizmoConfigGroup)]
struct RoomReferenceGizmos;

/// The parts drawn in batches, in a view of the room: their edges by [`LEAN`] too.
pub(super) fn draws_batches() -> crate::part_batches::render::DrawsPartBatches {
    crate::part_batches::render::DrawsPartBatches {
        full: false,
        lean: LEAN,
    }
}

pub(super) fn build(app: &mut App) {
    if !app.world().get_resource::<VrMode>().is_some_and(|m| m.on()) {
        return;
    }
    app.gizmo_group::<RoomHighlightGizmos>()
        .gizmo_group::<RoomReferenceGizmos>()
        .add_systems(
            Update,
            (
                desk_layer,
                tune.before(PartsSet),
                outlines.after(PartsSet),
                planes,
            ),
        )
        .add_systems(
            Last,
            (
                copy::<PartEdgeGizmos, RoomEdgeGizmos>,
                copy::<FaceHoverGizmos, RoomHighlightGizmos>,
                copy::<PartOutlineGizmos, RoomHighlightGizmos>,
                copy::<EdgeHighlightGizmos, RoomHighlightGizmos>,
                copy::<ReferenceEdgeGizmos, RoomReferenceGizmos>,
            )
                .chain()
                .before(GizmoMeshSystems),
        );
}

/// The depth bias (as Bevy's line shader takes it: the depth times the distance in near planes
/// to its power) that brings a line `px` wide nearer than the faces beside it ([`LEAN`]), at
/// `distance` from an eye whose pixel is `per` large a unit away and whose near plane is `near`.
fn bias(px: f32, per: f32, distance: f32, near: f32) -> f32 {
    let nearer = LEAN * 0.5 * px * per;
    -(nearer.ln_1p() / (distance / near).max(std::f32::consts::E).ln()).min(0.5)
}

/// Sets the room's lines for the eyes there are and how far they are from the model.
fn tune(
    mode: Res<VrMode>,
    stage: Res<VrStage>,
    heads: Query<&Transform, With<VrHead>>,
    cache: Res<PartCache>,
    mut store: ResMut<GizmoConfigStore>,
    mut set: Local<Option<f32>>,
) {
    let Some(per) = crate::camera::headset_pixel_angle() else {
        return;
    };
    let near = if *mode == VrMode::Headset {
        EYE_NEAR
    } else {
        super::SPECTATOR_NEAR
    };
    let distance = heads
        .iter()
        .next()
        .zip(cache.shown_bounds())
        .map_or(1.0, |(head, (lo, hi))| {
            let mid = (Vec3::from_array(lo.map(|x| x as f32))
                + Vec3::from_array(hi.map(|x| x as f32)))
                * 0.5;
            head.translation.distance(stage.stage.to_stage(mid))
        });
    // (Set again only when it matters: a changed config makes every part's lines anew.)
    let edge = bias(EDGE_PX, per, distance, near);
    if set.is_some_and(|b| (b / edge - 1.0).abs() < 0.2) {
        return;
    }
    *set = Some(edge);
    let lines = |config: &mut bevy::gizmos::config::GizmoConfig, px: f32, bias: f32| {
        config.enabled = true;
        config.line.width = px;
        config.line.joints = GizmoLineJoint::Round(4);
        config.depth_bias = bias;
        config.render_layers = RenderLayers::layer(ROOM_LAYER);
    };
    lines(store.config_mut::<RoomEdgeGizmos>().0, EDGE_PX, edge);
    // (Wider, so nearer: over the edges.)
    let highlight = bias(HIGHLIGHT_PX, per, distance, near);
    lines(
        store.config_mut::<RoomHighlightGizmos>().0,
        HIGHLIGHT_PX,
        highlight,
    );
    lines(
        store.config_mut::<RoomReferenceGizmos>().0,
        REFERENCE_PX,
        highlight * 1.2,
    );
    store.config_mut::<PartEdgeGizmos>().0.render_layers = RenderLayers::layer(DESK_LAYER);
}

/// The desktop's view draws what is only for it.
fn desk_layer(
    added: Query<(Entity, Option<&RenderLayers>), Added<MainCamera>>,
    mut commands: Commands,
) {
    for (e, layers) in &added {
        let layers = layers.cloned().unwrap_or_default();
        commands.entity(e).insert(layers.with(DESK_LAYER));
    }
}

/// The default planes are in the room while there is a use for them
/// ([`super::picker::Picker::planes_rest`]); the desktop's view keeps its own.
fn planes(
    picker: super::picker::Picker,
    cache: Res<PartCache>,
    quads: Query<Entity, With<PlaneKind>>,
    mut store: ResMut<GizmoConfigStore>,
    mut was: Local<Option<(bool, usize)>>,
    mut commands: Commands,
) {
    let now = (picker.planes_rest(&cache), quads.iter().count());
    if *was == Some(now) {
        return;
    }
    *was = Some(now);
    let layer = RenderLayers::layer(if now.0 { DESK_LAYER } else { 0 });
    store.config_mut::<PlaneEdgeGizmos>().0.render_layers = layer.clone();
    store.config_mut::<EdgeOnGizmos>().0.render_layers = layer.clone();
    for e in &quads {
        commands.entity(e).insert(layer.clone());
    }
}

/// Round faces' outlines from where the head is.
fn outlines(
    stage: Res<VrStage>,
    heads: Query<&Transform, With<VrHead>>,
    edges: Res<RetainedEdges>,
    mut lines: Gizmos<RoomEdgeGizmos>,
) {
    if let Some(head) = heads.iter().next() {
        edges.draw_outlines(stage.stage.to_world(head.translation), &mut lines);
    }
}

/// What was drawn this frame for the desktop's view, drawn for the room too.
fn copy<From: GizmoConfigGroup, To: GizmoConfigGroup>(
    from: Res<GizmoStorage<From, ()>>,
    mut to: ResMut<GizmoStorage<To, ()>>,
) {
    to.append_storage(&from);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The line of an inside corner: two faces at right angles, met by the eye's ray at any
    /// angle between them. Beside the line at its rim, the face that leans less is behind it,
    /// and both are where neither leans past [`LEAN`].
    #[test]
    fn an_inside_corners_line_is_nearer_than_its_faces() {
        let near = 0.05;
        for per in [1.5e-3_f32, 4e-4] {
            for distance in [0.3_f32, 0.6, 1.2] {
                for px in [EDGE_PX, HIGHLIGHT_PX] {
                    let b = -bias(px, per, distance, near);
                    // Reversed depth: `near / distance` at the line, larger nearer.
                    let line = near / distance * (distance / near).powf(b);
                    let rim = 0.5 * px * per * distance;
                    let face = |lean: f32| near / (distance - rim * lean);
                    for deg in [1.0_f32, 20.0, 45.0, 60.0, 80.0, 89.0] {
                        let lean = deg.to_radians().tan();
                        assert!(
                            line > face(lean.min(1.0 / lean)),
                            "{per} {distance} {px} {deg}"
                        );
                        if lean < LEAN * 0.98 {
                            assert!(line > face(lean), "{per} {distance} {px} {deg}");
                        }
                    }
                    // And no nearer than it takes: a line hidden behind the thinnest thing the
                    // eye can make out stays hidden.
                    assert!(near / line > distance - rim * LEAN * 1.05);
                }
            }
        }
    }
}
