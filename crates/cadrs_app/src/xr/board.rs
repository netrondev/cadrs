//! The drafting board: while a sketch is open (and has its plane), the desktop's 3D view, square
//! to that plane, on a board in front of the user, at a reading distance and leaning back to
//! face the eyes. Drawing on it is drawing in the desktop's view: the hand is its mouse, the
//! thumbstick its wheel, and everything the view writes beside the sketch (the sizes, the
//! constraints, the snaps) is there. The model leaves the room meanwhile, for the board shows
//! it, and comes back where it was when the sketch is done.

use bevy::camera::visibility::RenderLayers;
use bevy::ecs::system::SystemParam;
use bevy::math::Affine2;
use bevy::prelude::*;

use super::sketch_ray::{plane_hit, Desk};
use super::{vr_on, Stage, Station, VrPanel, VrStage, VrSurfaces, VR_LAYER};
use crate::camera::ViewState;
use crate::viewport::ViewportView;

/// The board's width (m): a large drawing pad's (A2).
pub const BOARD_WIDTH: f32 = 0.6;
/// Where its middle is from the eyes (m): ahead, and below, about 30° down, where eyes rest on
/// work in the hands.
pub const BOARD_STATION: Station = Station {
    ahead: 0.52,
    beside: 0.0,
    below: 0.34,
};
/// How far off (m) the model on the table is from a hand: a ray that meets no face picks
/// (a sketch's curve, a connector) as if it were to meet one there.
pub const TABLE_AWAY: f32 = 0.5;

/// How much of the board what is there already fills when a new sketch comes up: the rest is
/// room to draw round it and for the dimensions.
const FILL: f32 = 0.6;

/// Whether the board is up, and where the room was in the model before.
#[derive(Resource, Default, Debug)]
pub struct Board {
    before: Option<Stage>,
}

impl Board {
    pub fn shown(&self) -> bool {
        self.before.is_some()
    }

    /// The room is put elsewhere while the board is up: there it goes back to.
    pub(super) fn put(&mut self, stage: Stage) -> bool {
        if self.before.is_some() {
            self.before = Some(stage);
        }
        self.before.is_some()
    }
}

#[derive(Component)]
pub struct BoardPanel;

pub(super) fn build(app: &mut App) {
    app.init_resource::<Board>()
        .add_systems(Startup, spawn.after(super::Setup).run_if(vr_on))
        .add_systems(
            Update,
            (show, hide_the_model, coarse)
                .chain()
                .before(super::input::Systems)
                .run_if(vr_on),
        );
}

fn spawn(
    mut commands: Commands,
    surfaces: Res<VrSurfaces>,
    roots: Query<Entity, With<super::VrRoot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut folded: ResMut<cadrs_ui::CollapsedDialogs>,
) {
    // The sketch's dialog is folded to its title on the board (the shelf has what it is for).
    folded.0.insert("sketch-dialog".into());
    let Some(root) = roots.iter().next() else {
        return;
    };
    let panel = VrPanel::whole(surfaces.monitor.clone(), surfaces.size, BOARD_WIDTH);
    commands.spawn((
        Name::new("vr-board"),
        BoardPanel,
        BOARD_STATION,
        Mesh3d(meshes.add(Rectangle::from_size(panel.size))),
        MeshMaterial3d(materials.add(super::panel_material(surfaces.monitor.clone()))),
        panel,
        ChildOf(root),
        RenderLayers::layer(VR_LAYER),
        Transform::default(),
        Visibility::Hidden,
    ));
}

/// The board's parts.
#[derive(SystemParam)]
struct Parts<'w, 's> {
    panels: Query<
        'w,
        's,
        (
            &'static mut VrPanel,
            &'static mut Visibility,
            &'static Transform,
            &'static Mesh3d,
            &'static MeshMaterial3d<StandardMaterial>,
        ),
        With<BoardPanel>,
    >,
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
}

/// Puts the board up with a sketch and away without; while it is up it shows the 3D view's part
/// of the interface, and the room follows, so that a point of the sketch is where the board
/// shows it.
fn show(
    desk: Desk,
    surfaces: Res<VrSurfaces>,
    mut board: ResMut<Board>,
    mut stage: ResMut<VrStage>,
    mut parts: Parts,
    mut commands: Commands,
) {
    let Some((mut panel, mut shown, at, mesh, material)) = parts.panels.iter_mut().next() else {
        return;
    };
    let plane = desk.sketch_plane();
    let want = if plane.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    shown.set_if_neq(want);
    let Some(plane) = plane else {
        if let Some(before) = board.before.take() {
            stage.stage = before;
        }
        return;
    };
    if board.before.is_none() {
        board.before = Some(stage.stage);
        commands.queue(frame);
    }
    let shows = Rect {
        min: plane.rect.min * plane.px,
        max: plane.rect.max * plane.px,
    };
    if panel.shows != shows && shows.size().min_element() > 0.0 {
        let size = Vec2::new(BOARD_WIDTH, BOARD_WIDTH * shows.height() / shows.width());
        panel.shows = shows;
        panel.size = size;
        if let Some(mut m) = parts.meshes.get_mut(&mesh.0) {
            *m = Rectangle::from_size(size).into();
        }
        if let Some(mut m) = parts.materials.get_mut(&material.0) {
            let image = surfaces.size.as_vec2();
            m.uv_transform =
                Affine2::from_scale_angle_translation(shows.size() / image, 0.0, shows.min / image);
        }
    }
    let docked = dock(&plane.view, plane.rect.width(), plane.origin, plane.normal, at);
    if stage.stage != docked {
        stage.stage = docked;
    }
}

/// Fits the sketch in the board, or (a new one) the parts it is drawn on, or the default planes:
/// at the desk's zoom, which may be any, it could be a speck or run off the board.
fn frame(world: &mut World) {
    use crate::viewport;
    let Some(feature) = world
        .get_resource::<crate::sketch::SketchSession>()
        .map(|s| s.feature)
    else {
        return;
    };
    viewport::frame_sketch(world, feature);
    let empty = world
        .get_resource::<crate::ActiveDocument>()
        .and_then(|d| d.active_element()?.feature(feature)?.sketch())
        .is_some_and(|s| s.geometry.points.is_empty());
    let Some((lo, hi)) = super::shown_box(world).filter(|_| empty) else {
        return;
    };
    let corners: Vec<Vec3> = (0..8)
        .map(|i| Vec3::select(BVec3::new(i & 1 > 0, i & 2 > 0, i & 4 > 0), hi, lo))
        .collect();
    let size = world.resource::<viewport::ViewportRect>().0.size();
    let mut view = world.resource_mut::<ViewportView>();
    let to = view.target().fitted_beside(&corners, size, FILL, 0.0);
    view.drop_framed_pivot();
    view.animate_to(to);
}

/// The room in which a board at `at`, [`BOARD_WIDTH`] across, shows the plane through `origin`
/// (unit normal `normal`) where the view `view`, `width` px across, does.
pub fn dock(view: &ViewState, width: f32, origin: Vec3, normal: Vec3, at: &Transform) -> Stage {
    let (o, d) = view.ray(Vec2::ZERO);
    let middle = plane_hit(o, d, origin, normal).map_or(view.focus, |t| o + d * t);
    // (The view's right, up and back are the board's.)
    let rotation = view.rotation() * at.rotation.inverse();
    let mm_per_px = view.scale / view.magnification(middle);
    Stage::showing(middle, at.translation, rotation, mm_per_px * width / BOARD_WIDTH)
}

/// A hand in the air points less exactly than a mouse: a sketch is picked and drawn for it as for
/// a finger, its marks larger and picked from further off (`cadrs_sketch::hit::coarse_pointer`).
fn coarse(
    board: Res<Board>,
    pointer: Res<super::input::VrPointer>,
    finger: Res<cadrs_ui::gesture::FingerPointer>,
    mut was: Local<bool>,
) {
    let hand = board.shown() && pointer.by_hand();
    if *was != hand {
        *was = hand;
        cadrs_sketch::hit::set_coarse_pointer(hand || finger.0);
    }
}

/// A view of the room draws the model, but not while the board is up: a part standing out of
/// the sketch's plane would stand in front of the board.
#[allow(clippy::type_complexity)]
fn hide_the_model(
    board: Res<Board>,
    mut views: Query<(&Camera, &mut RenderLayers, Option<&super::EyePass>), With<Camera3d>>,
) {
    for (camera, mut layers, pass) in &mut views {
        if camera.order < super::EYE_ORDER {
            continue;
        }
        let want = match (pass, board.shown()) {
            (Some(_), true) => RenderLayers::none(),
            (Some(p), false) => RenderLayers::layer(p.0),
            (None, true) => RenderLayers::layer(VR_LAYER),
            (None, false) => super::room_layers(),
        };
        layers.set_if_neq(want);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A point of the sketch is, in the room, at the place on the board where the desktop's
    /// view shows it: whichever plane the sketch is on, however the view is zoomed and panned.
    #[test]
    fn the_sketch_lies_on_the_board_where_the_view_shows_it() {
        let at = BOARD_STATION.pose(&Transform::from_xyz(0.1, 1.2, -0.3), 1.0);
        let width = 1374.0;
        let planes = [
            (Vec3::X, Vec3::Y, Vec3::ZERO),
            (Vec3::X, Vec3::Z, Vec3::new(0.0, -30.0, 0.0)),
            (Vec3::Y, Vec3::Z, Vec3::new(12.0, 0.0, 4.0)),
        ];
        for (u, v, origin) in planes {
            let mut view = ViewState::default().square_to(u, v);
            view.focus = Vec3::new(20.0, 5.0, -8.0);
            view.scale = 0.13;
            let stage = dock(&view, width, origin, u.cross(v), &at);
            for (x, y) in [(0.0, 0.0), (35.0, -20.0), (-7.0, 41.0)] {
                let p = origin + u * x + v * y;
                let px = view.project(p);
                let on_board = Vec3::new(px.x, -px.y, 0.0) * (BOARD_WIDTH / width);
                let room = stage.to_stage(p);
                let want = at.transform_point(on_board);
                assert!(room.distance(want) < 1e-4, "{room} is not {want}");
            }
        }
    }
}
