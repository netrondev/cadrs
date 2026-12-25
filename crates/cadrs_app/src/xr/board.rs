//! The drafting board: while a sketch is open (and has its plane), the desktop's 3D view, square
//! to that plane, on a board in front of the user, at a reading distance and leaning back to
//! face the eyes. Drawing on it is drawing in the desktop's view: the hand is its mouse, the
//! thumbstick its wheel, and everything the view writes beside the sketch (the sizes, the
//! constraints, the snaps) is there. The model leaves the room meanwhile, for the board shows
//! it, and comes back where it was when the sketch is done.

use bevy::camera::visibility::RenderLayers;
use bevy::ecs::system::SystemParam;
use bevy::math::Affine2;
use std::collections::HashSet;

use bevy::prelude::*;

use super::sketch_ray::{Desk, plane_hit};
use super::{Stage, Station, VR_LAYER, VrPanel, VrStage, VrSurfaces, vr_on};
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
/// How much of it a shape fills that came out too small to work on ([`TOO_SMALL`]): what is
/// drawn next is as likely beside it as in it, so there is a shape's width free on every side.
const FILL_SMALL: f32 = 1.0 / 3.0;
/// What is on the board is too small to work on when its longest side is this little of what it
/// would be fitted: about 2 cm on the board, where a hand no longer tells a side from the
/// corners at its ends. A 3 mm plate drawn on a board set out for 100 mm is brought closer; a
/// first line of 20 mm, of a shape that may well be 100 across, is not.
const TOO_SMALL: f32 = 0.1;

/// Whether the board is up, and where the room was in the model before.
#[derive(Resource, Default, Debug)]
pub struct Board {
    before: Option<Stage>,
    /// The view it was last fitted to. Any other is the user's own.
    fitted: Option<crate::camera::ViewState>,
}

impl Board {
    pub fn shown(&self) -> bool {
        self.before.is_some()
    }

    /// Whether what is on it is looked at the way the user chose: zoomed, or moved.
    fn looked_at(&self, now: &crate::camera::ViewState) -> bool {
        self.fitted
            .is_some_and(|f| (f.focus, f.scale) != (now.focus, now.scale))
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
            (show, refit, veil, hide_the_model, coarse, away)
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
#[allow(clippy::type_complexity)]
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
        commands.queue(|world: &mut World| {
            stand(world);
            frame(world, FILL);
        });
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
    let docked = dock(
        &plane.view,
        plane.rect.width(),
        plane.origin,
        plane.normal,
        at,
    );
    if stage.stage != docked {
        stage.stage = docked;
    }
}

/// Notes that the hand that draws points elsewhere than at the board (at a button, mostly).
fn away(
    board: Res<Board>,
    pointer: Res<super::input::VrPointer>,
    hands: Query<&super::input::Aiming>,
    panels: Query<(), With<BoardPanel>>,
    draw: Option<ResMut<crate::sketch_tools::SketchDraw>>,
) {
    use super::input::Aim;
    let Some(mut draw) = draw else { return };
    let hand = pointer.hand.filter(|_| board.shown() && pointer.by_hand());
    let away = hand
        .and_then(|h| hands.get(h).ok())
        .is_some_and(|a| match a.0 {
            Aim::Panel { panel, .. } => !panels.contains(panel),
            Aim::Sketch { .. } => false,
            _ => true,
        });
    if draw.away != away {
        draw.away = away;
    }
    if draw.unaimed && hand.is_some() && !away {
        draw.unaimed = false;
    }
    if draw.joins != board.shown() {
        draw.joins = board.shown();
    }
    if draw.hand != hand.is_some() {
        draw.hand = hand.is_some();
    }
}

/// Turns the board's view so that the sketch stands on the board as its plane stands before the
/// user: what is up on the part is up on the board, and the far edge of a face that lies flat is
/// at the top. The desktop's own view, which the headset's user doesn't turn, says nothing of
/// that: a back face came up with its foot at the top.
fn stand(world: &mut World) {
    let Some((plane, face)) = world
        .get_resource::<crate::sketch::SketchSession>()
        .and_then(|s| {
            let doc = world.get_resource::<crate::ActiveDocument>()?;
            doc.doc
                .element(s.element)?
                .feature(s.feature)?
                .sketch()?
                .plane
        })
        .map(|p| (p.frame(), matches!(p, cadrs_sketch::PlaneRef::Face(_))))
    else {
        return;
    };
    let head = super::head(world);
    let Some(stage) = world.resource::<Board>().before else {
        return;
    };
    let v3 = |a: [f64; 3]| Vec3::from_array(a.map(|x| x as f32));
    let middle = super::shown_box(world).map_or(v3(plane.origin), |(lo, hi)| (lo + hi) / 2.0);
    let level = |d: Vec3| d.with_z(0.0).try_normalize();
    // (With the head right over it, the way it faces.)
    let away = level(middle - stage.to_world(head.translation))
        .or_else(|| level(stage.dir_to_world(head.rotation * Vec3::NEG_Z)))
        .unwrap_or(Vec3::Y);
    let mut view = world.resource_mut::<ViewportView>();
    let to = standing(view.target(), (v3(plane.u), v3(plane.v)), face, away);
    view.animate_to(to);
}

/// `view` square to the plane along `u` and `v`, one of the two (either way) up on it: for a
/// plane that lies rather than stands the one nearest `away` from the user, else the one nearest
/// the vertical. A part's face is seen from outside it, any other plane from the side its normal
/// points to unless the user looks at its back.
fn standing(view: ViewState, (u, v): (Vec3, Vec3), face: bool, away: Vec3) -> ViewState {
    use std::f32::consts::FRAC_1_SQRT_2;
    let n = u.cross(v).normalize();
    let from_behind = !face && n.dot(away) > FRAC_1_SQRT_2;
    let back = if from_behind { -n } else { n };
    let wish = if n.z.abs() > FRAC_1_SQRT_2 {
        away
    } else {
        Vec3::Z
    };
    let up = [v, u, -v, -u]
        .map(Vec3::normalize)
        .into_iter()
        .max_by(|a, b| a.dot(wish).total_cmp(&b.dot(wish)))
        .unwrap_or(v);
    view.with_rotation(Quat::from_mat3(&Mat3::from_cols(up.cross(back), up, back)))
}

/// Fits the sketch in the board, with the parts it is drawn on, or (a new one with none) the
/// default planes: at the desk's zoom, which may be any, it could be a speck or run off the
/// board, and a hole alone doesn't show where on its plate it is. ([`fit`] brings the sketch alone
/// up close.)
fn frame(world: &mut World, fill: f32) {
    use crate::viewport;
    let Some(feature) = world
        .get_resource::<crate::sketch::SketchSession>()
        .map(|s| s.feature)
    else {
        return;
    };
    viewport::frame_sketch(world, feature);
    let Some((to, _)) = fitted(world, fill) else {
        return;
    };
    let mut view = world.resource_mut::<ViewportView>();
    view.drop_framed_pivot();
    view.animate_to(to);
    settled(world);
}

/// The view the board is on its way to is the one it is fitted to.
fn settled(world: &mut World) {
    let view = world.resource::<ViewportView>().target();
    world.resource_mut::<Board>().fitted = Some(view);
}

/// The shelf's Fit: the sketch with the part it is on, as the board opened; from there, the sketch
/// alone up close, and back.
pub(super) fn fit(world: &mut World) {
    /// As near to it as makes no difference to the eye (of the board's height).
    const THERE: f32 = 0.01;
    // (Moved by the grip, it goes back to where it stands.)
    let mut boards = world.query_filtered::<&mut Station, With<BoardPanel>>();
    boards.iter_mut(world).for_each(|mut s| s.set_changed());
    let Some((to, _)) = fitted(world, FILL) else {
        return;
    };
    let now = world.resource::<ViewportView>().target();
    let high = to.scale * world.resource::<crate::viewport::ViewportRect>().0.height();
    let there =
        (now.scale / to.scale - 1.0).abs() < THERE && now.focus.distance(to.focus) < THERE * high;
    let feature = world
        .get_resource::<crate::sketch::SketchSession>()
        .map(|s| s.feature);
    match feature.filter(|_| there) {
        Some(f) => {
            crate::viewport::frame_sketch(world, f);
            settled(world);
        }
        None => frame(world, FILL),
    }
}

/// The board's view with the sketch and the parts in it, `fill` of it theirs, and how long the longest side
/// of the box round them is (mm).
fn fitted(world: &World, fill: f32) -> Option<(crate::camera::ViewState, f32)> {
    let feature = world
        .get_resource::<crate::sketch::SketchSession>()?
        .feature;
    let sketch = world
        .get_resource::<crate::ActiveDocument>()?
        .active_element()?
        .feature(feature)?
        .sketch()?;
    let (plane, drawn) = (sketch.plane?.frame(), extent(&sketch.geometry));
    let parts = world
        .get_resource::<crate::parts::PartCache>()
        .is_some_and(|c| c.shown_bounds().is_some());
    let shown = super::shown_box(world).filter(|_| parts || drawn.is_none());
    let mut corners: Vec<Vec3> = shown
        .into_iter()
        .flat_map(|(lo, hi)| {
            (0..8).map(move |i| Vec3::select(BVec3::new(i & 1 > 0, i & 2 > 0, i & 4 > 0), hi, lo))
        })
        .collect();
    // (A point alone has no size to fill the board with.)
    let half = Vec2::splat(crate::viewport::PLANE_HALF);
    let drawn = drawn.map(|r| match corners.is_empty() && r.size() == Vec2::ZERO {
        true => Rect::from_center_half_size(r.center(), half),
        false => r,
    });
    corners.extend(drawn.into_iter().flat_map(corners_of).map(|p| {
        let q = plane.to_world(cadrs_sketch::Vec2::new(f64::from(p.x), f64::from(p.y)));
        Vec3::from_array(q.map(|x| x as f32))
    }));
    let size = world.resource::<crate::viewport::ViewportRect>().0.size();
    let view = world.resource::<ViewportView>().target();
    let (lo, hi) = corners
        .iter()
        .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(*p), hi.max(*p))
        });
    let longest = (hi - lo).max_element();
    // (Its dimensions stand off the shapes by so many pixels: where they are at the zoom the
    // shapes alone would get, near enough.)
    let alone = view.fitted_beside(&corners, size, fill, 0.0);
    let ppm = f64::from(alone.scale).recip();
    let labels = crate::viewport::dimension_points(&sketch.geometry, &plane, ppm);
    // The shapes fill what they do of the board, unless a dimension would be off it.
    if !off_board(&alone, size, &labels) {
        return Some((alone, longest));
    }
    corners.extend(labels);
    // (Sizes to one side alone are brought in by looking a little that way.)
    let all = view.fitted_beside(&corners, size, 1.0, 0.0);
    let scale = all.scale.max(alone.scale);
    Some((crate::camera::ViewState { scale, ..all }, longest))
}

/// Whether any of `points` is off a board of `size` (px) seen in `view`.
fn off_board(view: &crate::camera::ViewState, size: Vec2, points: &[Vec3]) -> bool {
    let half = size / 2.0;
    points
        .iter()
        .map(|p| view.project(*p).abs())
        .any(|p| p.x > half.x || p.y > half.y)
}

/// How many times larger the board is about to show the sketch: 1, unless all there is on it is
/// too small to work on ([`TOO_SMALL`]), or longer than the board, and will be fitted ([`refit`]). A dimension stands so
/// many pixels off its shape, and is placed for the view it will be seen in.
pub(crate) fn closer(world: &World) -> f64 {
    let up = world.get_resource::<Board>().is_some_and(Board::shown);
    let Some((to, longest)) = up.then(|| fitted(world, FILL)).flatten() else {
        return 1.0;
    };
    let view = world.resource::<ViewportView>().target();
    let now = view.scale;
    let board = world.resource::<crate::viewport::ViewportRect>().0.size();
    let is = longest / now / (FILL * board.min_element());
    if is < TOO_SMALL {
        // (Shown smaller by as much as it fills less.)
        f64::from(now / to.scale * FILL_SMALL / FILL)
    } else if is * FILL > 1.0 && !world.resource::<Board>().looked_at(&view) {
        f64::from(now / to.scale)
    } else {
        1.0
    }
}

/// The sketch outgrew the board (a large size typed), or came out a dot on it (a small one): it
/// is fitted again. Only a change of its size counts, so a part of it looked at closely, or all
/// of it from afar, stays so while it is worked on.
fn refit(
    world: &mut World,
    mut had: Local<Option<(cadrs_core::FeatureId, Option<Rect>)>>,
    mut before: Local<Vec<(Option<Rect>, crate::camera::ViewState)>>,
) {
    use crate::viewport;
    let sketch = world
        .get_resource::<crate::sketch::SketchSession>()
        .filter(|s| !s.waiting_for_plane)
        .map(|s| s.feature);
    let drawing = world
        .get_resource::<crate::sketch_tools::SketchDraw>()
        .is_some_and(|d| d.state.is_drawing() || d.drag.is_some());
    let Some(feature) = sketch.filter(|_| world.resource::<Board>().shown()) else {
        *had = None;
        before.clear();
        return;
    };
    // (A shape is not turned from under the hand drawing it.)
    if drawing {
        return;
    }
    let Some((plane, now)) = geometry(world, feature).map(|(p, g)| (p, drawn_extent(g))) else {
        return;
    };
    let seen_before = had.replace((feature, now)).filter(|(f, _)| *f == feature);
    let was = seen_before.and_then(|(_, r)| r);
    let changed = was != now;
    // (The size, or the first shape, that made it so is undone: it is seen as it was before.)
    // So it is if a size typed wrong is put right, and all of it has room there again.
    let seen = world.resource::<ViewportView>().target();
    let size = world.resource::<viewport::ViewportRect>().0.size();
    let on_plane = |r: Rect| {
        corners_of(r).map(|p| {
            let q = plane.to_world(cadrs_sketch::Vec2::new(f64::from(p.x), f64::from(p.y)));
            Vec3::from_array(q.map(|x| x as f32))
        })
    };
    let labels_off = |view: &crate::camera::ViewState| {
        let ppm = f64::from(view.scale).recip();
        geometry(world, feature).is_some_and(|(plane, g)| {
            off_board(view, size, &viewport::dimension_points(g, &plane, ppm))
        })
    };
    let looked = world.resource::<Board>().looked_at(&seen);
    let fits_again = |view: &crate::camera::ViewState| {
        let (Some(was), Some(now)) = (was, now) else {
            return false;
        };
        was.union(now) == was
            && view.scale < seen.scale
            && !looked
            && now.size().max_element() / view.scale >= TOO_SMALL * FILL * size.min_element()
            && !off_board(view, size, &on_plane(now))
            && !labels_off(view)
    };
    let back = before.iter().rposition(|(r, v)| *r == now || fits_again(v));
    if changed && let Some(i) = back {
        let (_, view) = before[i];
        before.truncate(i);
        let mut v = world.resource_mut::<ViewportView>();
        v.drop_framed_pivot();
        v.animate_to(view);
        settled(world);
        return;
    }
    let Some(now) = now else { return };
    // (The first shape in an empty sketch grew from nothing.)
    let grew = seen_before.is_some() && was.is_none_or(|was| was.union(now) != was);
    if changed && closer(world) > 1.0 {
        before.push((was, seen));
        frame(world, FILL_SMALL);
        return;
    }
    let off = |r: Rect| off_board(&seen, size, &on_plane(r));
    let refit = if looked {
        // (Zoomed in on a corner of a plate, it stays there: only what was all in view and grew out
        // of it is followed.)
        grew && off(now) && !was.is_some_and(off)
    } else {
        // What the board was fitted to, or a size written beside it, is off it.
        grew && off(now) || changed && was.is_some() && labels_off(&seen)
    };
    if refit {
        before.push((was, seen));
        frame(world, FILL);
    }
}

fn geometry(
    world: &World,
    sketch: cadrs_core::FeatureId,
) -> Option<(cadrs_sketch::PlaneFrame, &cadrs_sketch::Sketch)> {
    let doc = world.get_resource::<crate::ActiveDocument>()?;
    let s = doc.active_element()?.feature(sketch)?.sketch()?;
    Some((s.plane?.frame(), &s.geometry))
}

fn corners_of(r: Rect) -> [Vec2; 4] {
    [
        r.min,
        Vec2::new(r.max.x, r.min.y),
        r.max,
        Vec2::new(r.min.x, r.max.y),
    ]
}

/// The box round what is drawn in a sketch, without what it only refers to: an edge of the part
/// picked for a dimension joins the sketch at its whole length, and the sketch has not grown by it.
fn drawn_extent(g: &cadrs_sketch::Sketch) -> Option<Rect> {
    use cadrs_sketch::{ConstraintOf as K, CurveRef, PointRef};
    let (mut curves, mut points) = (HashSet::new(), HashSet::new());
    for c in g.constraints.values() {
        match c {
            K::Use(CurveRef::Curve(c), _) => {
                curves.insert(*c);
            }
            K::Pierce(PointRef::Point(p), l) if l.is_point() => {
                points.insert(*p);
            }
            _ => {}
        }
    }
    for k in &curves {
        if let Some(c) = g.curves.get(*k) {
            points.extend(g.kind_points(*k, &c.kind));
        }
    }
    // (A corner of the part that something is drawn from is drawn too.)
    for (k, c) in g.curves.iter().filter(|(k, _)| !curves.contains(k)) {
        for p in g.kind_points(k, &c.kind) {
            points.remove(&p);
        }
    }
    extent_but(g, &curves, &points)
}

/// The box round a sketch's points and round curves (mm, in its plane).
fn extent(g: &cadrs_sketch::Sketch) -> Option<Rect> {
    extent_but(g, &HashSet::new(), &HashSet::new())
}

/// The same, leaving some of them out.
fn extent_but(
    g: &cadrs_sketch::Sketch,
    curves: &HashSet<cadrs_sketch::CurveId>,
    points: &HashSet<cadrs_sketch::PointId>,
) -> Option<Rect> {
    let points = g
        .points
        .iter()
        .filter(|(k, _)| !points.contains(k))
        .map(|(_, p)| Rect::from_center_size(flat(p.pos), Vec2::ZERO));
    let round = g.curves.iter().filter(|(k, _)| !curves.contains(k));
    let circles = round.filter_map(|(_, c)| match c.kind {
        cadrs_sketch::CurveKind::Circle { center, radius } => Some(Rect::from_center_half_size(
            flat(g.pos(center)),
            Vec2::splat(radius as f32),
        )),
        _ => None,
    });
    points.chain(circles).reduce(|a, b| a.union(b))
}

fn flat(p: cadrs_sketch::Vec2) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32)
}

/// How much of the 3D view the monitor shows through while the board has it.
const VEILED: f32 = 0.12;

/// The sheet over the monitor's 3D view.
#[derive(Component)]
struct Veil;

/// While the board is up, the monitor's 3D view, which shows the same sketch over again, is
/// veiled, so that the eyes have one to look at. Pointed at, the monitor is clear: its menus and
/// dialogs open over that view.
#[allow(clippy::type_complexity)]
#[allow(clippy::too_many_arguments)]
fn veil(
    board: Res<Board>,
    boards: Query<&VrPanel, With<BoardPanel>>,
    monitor: Query<(Entity, &VrPanel), (With<super::VrMonitor>, Without<BoardPanel>)>,
    hands: Query<&super::input::Aiming>,
    theme: Res<cadrs_ui::Theme>,
    mut veils: Query<(&mut Transform, &mut Visibility), With<Veil>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let (Some(shows), Some((monitor, panel))) =
        (boards.iter().next().map(|b| b.shows), monitor.iter().next())
    else {
        return;
    };
    let pointed_at = hands
        .iter()
        .any(|a| matches!(a.0, super::input::Aim::Panel { panel, .. } if panel == monitor));
    let want = if board.shown() && !pointed_at {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    let Some((mut at, mut shown)) = veils.iter_mut().next() else {
        let ground = theme.viewport_background.with_alpha(1.0 - VEILED);
        commands.spawn((
            Name::new("vr-monitor-veil"),
            Veil,
            ChildOf(monitor),
            Mesh3d(meshes.add(Rectangle::from_size(Vec2::ONE))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: ground,
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            })),
            RenderLayers::layer(VR_LAYER),
            Transform::default(),
            Visibility::Hidden,
        ));
        return;
    };
    shown.set_if_neq(want);
    // The same part of the image on the monitor, a millimetre in front of it.
    let per_px = panel.size / panel.shows.size();
    let middle = (shows.center() - panel.shows.center()) * per_px;
    let to = Transform::from_xyz(middle.x, -middle.y, 0.001)
        .with_scale((shows.size() * per_px).extend(1.0));
    at.set_if_neq(to);
}

/// The room in which a board at `at`, [`BOARD_WIDTH`] across, shows the plane through `origin`
/// (unit normal `normal`) where the view `view`, `width` px across, does.
pub fn dock(view: &ViewState, width: f32, origin: Vec3, normal: Vec3, at: &Transform) -> Stage {
    let (o, d) = view.ray(Vec2::ZERO);
    let middle = plane_hit(o, d, origin, normal).map_or(view.focus, |t| o + d * t);
    // (The view's right, up and back are the board's.)
    let rotation = view.rotation() * at.rotation.inverse();
    let mm_per_px = view.scale / view.magnification(middle);
    Stage::showing(
        middle,
        at.translation,
        rotation,
        mm_per_px * width / BOARD_WIDTH,
    )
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
            (Some(p), false) => p.layers(),
            (None, true) => RenderLayers::layer(VR_LAYER),
            (None, false) => super::room_layers(),
        };
        layers.set_if_neq(want);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sketch's box takes in its circles, not only their middles.
    #[test]
    fn a_circle_counts_to_its_rim() {
        let mut s = cadrs_sketch::Sketch::new();
        assert_eq!(extent(&s), None);
        cadrs_sketch::SketchOp::AddCircle {
            center: cadrs_sketch::Vec2::new(10.0, -5.0),
            radius: 30.0,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let want = Rect::from_center_half_size(Vec2::new(10.0, -5.0), Vec2::splat(30.0));
        assert_eq!(extent(&s), Some(want));
    }

    /// An edge of the part picked for a dimension doesn't make the sketch larger; a circle drawn
    /// from a corner of the part does.
    #[test]
    fn a_picked_edge_is_not_drawn() {
        use cadrs_sketch::{Vec2 as V, projection::Projected};
        let mut s = cadrs_sketch::Sketch::new();
        let circle = |s: &mut cadrs_sketch::Sketch, at, radius| {
            cadrs_sketch::SketchOp::AddCircle {
                center: at,
                radius,
                construction: false,
            }
            .apply(s)
            .unwrap();
        };
        circle(&mut s, V::new(10.0, 10.0), 2.0);
        let was = drawn_extent(&s);
        assert_eq!(was, extent(&s));
        let feature = uuid::Uuid::nil();
        let link = cadrs_sketch::Link::SketchCurve {
            feature,
            curve: cadrs_sketch::CurveId::default(),
        };
        s.add_projected(Projected::Line(V::new(0.0, 0.0), V::new(400.0, 0.0)), link)
            .unwrap();
        assert_ne!(extent(&s), was);
        assert_eq!(drawn_extent(&s), was);
        circle(&mut s, V::new(0.0, 0.0), 5.0);
        assert_eq!(drawn_extent(&s).unwrap().min, Vec2::splat(-5.0));
    }

    /// Every face of a box stands on the board as it does before the user, whichever way round
    /// the box is and whichever way its face's own axes run.
    #[test]
    fn a_face_stands_on_the_board_as_on_the_part() {
        let axes = [Vec3::X, Vec3::Y, Vec3::Z];
        let near = |a: Vec3, b: Vec3| assert!(a.distance(b) < 1e-5, "{a} for {b}");
        for away in [Vec3::Y, Vec3::X, -Vec3::Y, -Vec3::X] {
            for n in axes.into_iter().flat_map(|a| [a, -a]) {
                for u in axes.into_iter().flat_map(|a| [a, -a]) {
                    if u.dot(n) != 0.0 {
                        continue;
                    }
                    let to = standing(ViewState::default(), (u, n.cross(u)), true, away);
                    let q = to.rotation();
                    near(q * Vec3::Z, n);
                    near(q * Vec3::Y, if n.z == 0.0 { Vec3::Z } else { away });
                }
            }
        }
        // A plane is seen from the user's side of it; from the end, from its own.
        let front = |away| standing(ViewState::default(), (Vec3::X, Vec3::Z), false, away).back();
        near(front(Vec3::Y), -Vec3::Y);
        near(front(-Vec3::Y), Vec3::Y);
        near(front(Vec3::X), -Vec3::Y);
    }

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
