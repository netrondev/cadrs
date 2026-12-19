//! The ground grid under the 3D view, in the style Preferences › Interface › *Grid* picks
//! ([`cadrs_core::preferences::GridStyle`]): a faint line on every step and either a small cross
//! on every fifth line (*Crossed*, like the schematic's grid in `cadrs_app_eda`) or a stronger line
//! on every tenth (*Lines*, the default), with the X and Y axes in their colours
//! (`ground_grid.wesl`; the Z axis is a line of [`crate::viewport`]'s); or none (*Off*). It is a quad on the XY plane around the focus, as wide
//! as the grid is seen, with a material that draws the pattern per pixel, so the lines stay one
//! pixel at any zoom. Its step follows the zoom ([`crate::viewport`]).
//!
//! An orthographic view from a side sees that plane edge-on, so the Front (XZ) and Right (YZ)
//! planes have a grid too. It fades in as the view turns square to its plane ([`strength`]) and
//! is drawn behind the model ([`placement`]).

use bevy::asset::embedded_asset;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

use crate::camera::{ViewState, camera_distance, ease_in_out};
use crate::viewport::PlaneKind;

pub struct GroundGridPlugin;

impl Plugin for GroundGridPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "ground_grid.wesl");
        app.add_plugins(MaterialPlugin::<GroundGridMaterial>::default());
    }
}

/// A grid's quad, on the plane it lies in: Top's is the ground grid.
#[derive(Component, Debug, Clone, Copy)]
pub struct GroundGrid(pub PlaneKind);

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Copy, PartialEq)]
pub struct GroundGridMaterial {
    #[uniform(0)]
    pub params: GroundGridParams,
}

/// What `ground_grid.wesl` draws with. Colours are linear RGBA.
#[derive(Debug, Clone, Copy, PartialEq, ShaderType)]
pub struct GroundGridParams {
    pub line: Vec4,
    /// The crosses (Crossed), or the major lines (Lines).
    pub cross: Vec4,
    /// The axis along `u`, and the one along `v`.
    pub u_axis: Vec4,
    pub v_axis: Vec4,
    /// x: steps per mm; y: 1 / the fade distance (mm); z: a cross every so many lines; w: a
    /// cross arm's length, a share of a step.
    pub grid: Vec4,
    /// x: 1 / how quickly it fades at grazing angles; y: the style (0 crossed, 1 lines); z: a
    /// major line every so many lines (Lines); w: how much of the grid shows ([`strength`]).
    pub fade: Vec4,
    /// The plane's directions (xyz): the grid's lines are at whole steps along each.
    pub u: Vec4,
    pub v: Vec4,
    /// From a point of the quad to the point of the plane it draws (xyz, mm; [`placement`]).
    pub offset: Vec4,
}

/// A cross on every fifth line, its arms 0.3 of a step each way (the schematic's).
pub const CROSS_EVERY: f32 = 5.0;
pub const CROSS_ARM: f32 = 0.3;
/// A major line on every tenth line (Lines).
pub const MAJOR_EVERY: f32 = 10.0;

impl Default for GroundGridParams {
    fn default() -> Self {
        Self {
            line: Vec4::ZERO,
            cross: Vec4::ZERO,
            u_axis: Vec4::ZERO,
            v_axis: Vec4::ZERO,
            grid: Vec4::new(1.0, 1e-4, CROSS_EVERY, CROSS_ARM),
            fade: Vec4::new(2.0, 1.0, MAJOR_EVERY, 1.0),
            u: Vec4::X,
            v: Vec4::Y,
            offset: Vec4::ZERO,
        }
    }
}

impl Material for GroundGridMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://cadrs_app/ground_grid.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        // Over the view's background, against the parts' depth.
        AlphaMode::Blend
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(ds) = descriptor.depth_stencil.as_mut() {
            ds.depth_write_enabled = Some(false);
        }
        // Seen from below as from above.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The grid's step at `scale` mm per pixel: 1, 2 or 5 times a power of ten, the smallest whose
/// lines are at least [`MIN_SPACING_PX`] apart.
pub fn step_for(scale: f32) -> f32 {
    let want = (scale * MIN_SPACING_PX).max(1e-6);
    let decade = 10f32.powf(want.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * decade)
        .find(|s| *s >= want * 0.9999)
        .unwrap_or(10.0 * decade)
}

/// The least distance between two lines on screen, in pixels (18 was busy: a line every step
/// read as noise).
pub const MIN_SPACING_PX: f32 = 28.0;

/// A side grid shows in full up to this angle (degrees) between the view and its plane's normal.
const SQUARE_ON_DEG: f32 = 1.0;

/// A side grid is gone from this angle (degrees) on. At 10° the ground grid's lines,
/// [`MIN_SPACING_PX`] apart from above, are 5 px apart, where `ground_grid.wesl` starts to draw
/// them: one grid's lines give way to the other's.
const TURNED_AWAY_DEG: f32 = 10.0;

/// How much (0 to 1) of the grid on `plane` shows in `view`. The ground grid always does (its
/// shader fades it edge-on); a side's only in an orthographic view square to it, or nearly.
pub fn strength(plane: PlaneKind, view: &ViewState) -> f32 {
    if plane == PlaneKind::Top {
        return 1.0;
    }
    if view.perspective {
        return 0.0;
    }
    let off_normal = view.back().reject_from_normalized(plane.normal()).length();
    let angle = off_normal.min(1.0).asin().to_degrees();
    1.0 - ease_in_out((angle - SQUARE_ON_DEG) / (TURNED_AWAY_DEG - SQUARE_ON_DEG))
}

/// How far behind the focus a side grid's quad is, as a share of the way to the far plane. The
/// rest of the way leaves room for the quad's tilt while it fades.
const BEHIND: f32 = 0.8;

/// Where the quad of the grid on `plane` goes, `reach` mm to each side of the focus, and the
/// offset from its points to the plane's ([`GroundGridParams::offset`]).
///
/// The ground grid's lies on its plane. A side's is moved back along the view, behind the model:
/// a part drawn from the Front plane away from the viewer would otherwise have the grid over it.
/// In an orthographic view (the only one with a side grid) that moves nothing on screen.
pub fn placement(plane: PlaneKind, view: &ViewState, reach: f32) -> (Transform, Vec3) {
    let normal = plane.normal();
    let on_plane = view.focus.reject_from_normalized(normal);
    let offset = if plane == PlaneKind::Top {
        Vec3::ZERO
    } else {
        let back = view.back();
        let in_front = (on_plane - view.focus).dot(back);
        back * (in_front + BEHIND * camera_distance(view.scale))
    };
    let transform = Transform::from_translation(on_plane - offset)
        .with_rotation(plane.rotation())
        .with_scale(Vec3::new(reach, reach, 1.0));
    (transform, offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::StandardView;

    const SIDES: [(StandardView, PlaneKind); 4] = [
        (StandardView::Front, PlaneKind::Front),
        (StandardView::Back, PlaneKind::Front),
        (StandardView::Right, PlaneKind::Right),
        (StandardView::Left, PlaneKind::Right),
    ];

    #[test]
    fn an_orthographic_side_view_shows_the_grid_facing_it() {
        for (standard, facing) in SIDES {
            let view = ViewState::standard(standard);
            for plane in [PlaneKind::Front, PlaneKind::Right] {
                let want = if plane == facing { 1.0 } else { 0.0 };
                assert_eq!(strength(plane, &view), want, "{standard:?} {plane:?}");
            }
            // In perspective the ground grid is seen, from the same place.
            let perspective = ViewState {
                perspective: true,
                ..view
            };
            assert_eq!(strength(facing, &perspective), 0.0, "{standard:?}");
        }
    }

    #[test]
    fn other_views_show_the_ground_grid_alone() {
        for standard in [
            StandardView::Top,
            StandardView::Bottom,
            StandardView::Isometric,
            StandardView::Default,
        ] {
            let view = ViewState::standard(standard);
            assert_eq!(strength(PlaneKind::Top, &view), 1.0);
            assert_eq!(strength(PlaneKind::Front, &view), 0.0, "{standard:?}");
            assert_eq!(strength(PlaneKind::Right, &view), 0.0, "{standard:?}");
        }
    }

    /// Turning away from a side view, its grid only ever fades, with no jump.
    #[test]
    fn a_side_grid_fades_as_the_view_turns() {
        const STEP_DEG: f32 = 0.1;
        let front = ViewState::standard(StandardView::Front);
        let turned = |azimuth: f32, elevation: f32| {
            let view = ViewState {
                azimuth,
                elevation,
                ..front
            };
            strength(PlaneKind::Front, &view)
        };
        let mut last = 1.0;
        for i in 0..=(2.0 * TURNED_AWAY_DEG / STEP_DEG) as i32 {
            let angle = i as f32 * STEP_DEG;
            let now = turned(angle, 0.0);
            assert!(
                now <= last && last - now < 0.05,
                "{angle}°: {last} to {now}"
            );
            assert!((turned(0.0, angle) - now).abs() < 1e-3, "{angle}° up");
            last = now;
        }
        assert_eq!(last, 0.0);
    }

    /// The quad is behind the focus, in the depth range, and draws each point of its plane where
    /// the view shows it, wherever the focus is and while the view still turns.
    #[test]
    fn a_side_grid_is_behind_the_model_and_in_place_on_screen() {
        for (standard, plane) in SIDES {
            for (turn, scale) in [(0.0, 0.25), (6.0, 0.25), (0.0, 50.0), (6.0, 0.001)] {
                let mut view = ViewState::standard(standard);
                view.azimuth += turn;
                view.scale = scale;
                view.focus = Vec3::new(300.0, -200.0, 80.0) * scale;
                let (quad, offset) = placement(plane, &view, 1.0);
                let drawn = quad.translation + offset;
                let label = format!("{standard:?} {turn}° {scale}");
                assert!(drawn.dot(plane.normal()).abs() < scale * 0.1, "{label}");
                let apart = view.project(quad.translation).distance(view.project(drawn));
                assert!(apart < 0.1, "{label}: {apart} px");
                let depth = (view.focus - quad.translation).dot(view.back());
                let range = camera_distance(scale);
                assert!(depth > 0.5 * range && depth < range, "{label}: {depth}");
            }
        }
    }

    #[test]
    fn the_ground_grid_lies_on_its_plane() {
        let mut view = ViewState::standard(StandardView::Default);
        view.focus = Vec3::new(10.0, 20.0, 30.0);
        let (quad, offset) = placement(PlaneKind::Top, &view, 5.0);
        assert_eq!(offset, Vec3::ZERO);
        assert_eq!(quad.translation, Vec3::new(10.0, 20.0, 0.0));
        assert_eq!(quad.rotation, Quat::IDENTITY);
    }

    #[test]
    fn the_step_is_one_two_or_five_times_a_power_of_ten() {
        // 0.1 mm per pixel: lines at least 2.8 mm apart.
        assert_eq!(step_for(0.1), 5.0);
        assert_eq!(step_for(0.2), 10.0);
        assert_eq!(step_for(0.5), 20.0);
        assert!((step_for(1.0) - 50.0).abs() < 1e-3);
        assert!((step_for(0.01) - 0.5).abs() < 1e-5);
    }
}
