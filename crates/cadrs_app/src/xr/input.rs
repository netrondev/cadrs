//! The hands: what each points at, the mouse pointer on the panels, picking faces on the model,
//! and moving about (grab, two-hand turn and scale, snap turn, teleport). A backend (OpenXR, or
//! the simulator) keeps each [`VrHand`]'s pose (its `Transform`, stage-local, −Z forward) and
//! buttons; everything here works from those.

use bevy::camera::NormalizedRenderTarget;
use bevy::camera::RenderTarget;
use bevy::input::ButtonState;
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::window::{CursorMoved, PrimaryWindow};

use super::panel::{Quad, ray_quad};
use super::picker::{Picker, flat_distance, hand_view, snapped};
use super::stage::{Stage, snap_turn};
use super::steady::{DRAG_ANGLE, NUDGE_ANGLE, Steady};
use super::{VrGizmos, VrHead, VrMode, VrPanel, VrRoot, VrStage, VrSurfaces, vr_on};
use crate::parts::PartCache;
use crate::viewport::Pick;

/// A thumbstick's travel (0–1) past which it turns or teleports.
pub const STICK_ON: f32 = 0.7;
/// …and back under which it re-arms.
pub const STICK_OFF: f32 = 0.3;
/// A snap turn (radians): 30°, small enough to keep one's bearings.
pub const SNAP_TURN: f32 = std::f32::consts::PI / 6.0;
/// Lines a panel scrolls a second with the stick all the way over.
pub const SCROLL_LINES_PER_SEC: f32 = 12.0;
/// How far a ray is drawn when it meets nothing (m).
pub const RAY_LENGTH: f32 = 3.0;
/// The cursor dot's radius (m in the room).
pub const CURSOR_RADIUS: f32 = 0.004;
/// The cursor on the model: a ring this wide as seen from the eyes (radians, a third of a
/// degree), round what is aimed at rather than over it, with a white one outside it so that it
/// shows on any colour.
const RING: f32 = 0.0058;
const RING_OUTER: f32 = 1.3;
/// The ray's and the cursor's blue, and theirs while the trigger is pulled.
const RAY_BLUE: Color = Color::srgb(0.05, 0.35, 0.95);
const RAY_PULLED: Color = Color::srgb(1.0, 0.55, 0.1);
/// The teleport target ring's radius (m in the room).
pub const TELEPORT_RADIUS: f32 = 0.25;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Buttons {
    /// The trigger: click.
    pub select: bool,
    /// The trigger begun to be pulled (it is, all the while [`Self::select`] is).
    pub pulling: bool,
    /// The grip: grab.
    pub squeeze: bool,
    /// A / X.
    pub primary: bool,
    /// B / Y.
    pub secondary: bool,
    pub menu: bool,
}

/// A hand (a controller): its pose is its `Transform` (stage-local).
#[derive(Component, Clone, Debug)]
#[require(Transform, Visibility, Aiming, Stick, Steady)]
pub struct VrHand {
    pub side: Side,
    pub tracked: bool,
    pub buttons: Buttons,
    /// Last frame's.
    pub was: Buttons,
    pub stick: Vec2,
}

impl VrHand {
    pub fn new(side: Side) -> Self {
        VrHand {
            side,
            tracked: false,
            buttons: Buttons::default(),
            was: Buttons::default(),
            stick: Vec2::ZERO,
        }
    }

    pub fn rose(&self, b: fn(&Buttons) -> bool) -> bool {
        b(&self.buttons) && !b(&self.was)
    }

    pub fn fell(&self, b: fn(&Buttons) -> bool) -> bool {
        !b(&self.buttons) && b(&self.was)
    }
}

/// What a hand points at.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Aim {
    #[default]
    Nothing,
    /// A panel, at a pixel of its image; `at` in the room.
    Panel {
        panel: Entity,
        pixel: Vec2,
        at: Vec3,
    },
    /// A face of the model, `at` in the world (mm), `dist` along the ray in the room (m).
    /// `pick`: what a click there picks (the face, an edge or corner beside the ray, or
    /// nothing when the open dialog takes none of them; `super::picker`). `mark`: where the
    /// cursor is drawn, on the edge or corner picked. `desk`: where the desktop view shows it
    /// (the monitor and its pixel), when a click there picks the same.
    Model {
        at: Vec3,
        mark: Vec3,
        part: cadrs_core::PartId,
        face: cadrs_sketch::FaceName,
        dist: f32,
        pick: Option<Pick>,
        desk: Option<(Entity, Vec2)>,
    },
    /// A default plane, a sketch's region, curve or point, or an edge or corner the ray passes
    /// just outside, as [`Aim::Model`].
    Flat {
        at: Vec3,
        dist: f32,
        pick: Pick,
        desk: Option<(Entity, Vec2)>,
    },
    /// The open extrude's arrow, which the trigger takes hold of (`super::arrow`).
    Arrow { at: Vec3, dist: f32 },
    /// The open sketch's plane (`super::sketch_ray`), `at` in the world (mm): the sketch tools
    /// take it as the mouse at `pixel` of the monitor `panel`, where the desktop view shows it.
    Sketch {
        at: Vec3,
        panel: Entity,
        pixel: Vec2,
        dist: f32,
    },
}

#[derive(Component, Clone, Copy, Default, Debug)]
pub struct Aiming(pub Aim);

impl Aim {
    /// What a click there picks, and where the desktop view shows the same, when it does.
    pub fn picks(&self) -> Option<(Pick, Option<(Entity, Vec2)>)> {
        match *self {
            Aim::Model { pick, desk, .. } => pick.map(|p| (p, desk)),
            Aim::Flat { pick, desk, .. } => Some((pick, desk)),
            _ => None,
        }
    }
}

/// A thumbstick's arming: turned this push already; the teleport target while aiming one.
#[derive(Component, Clone, Copy, Default, Debug)]
pub struct Stick {
    pub turned: bool,
    pub teleport: Option<Vec3>,
}

/// The pointer on the side panels (the shelf, the number pad, the keyboard, the wrist). The
/// monitor and the drafting board are the mouse's; a hand that goes to the number pad leaves the
/// mouse where it was, on the shape being drawn, as reaching for a keypad does at a desk.
pub const SIDE_POINTER: PointerId = PointerId::Custom(uuid::Uuid::from_u128(
    0x7c1d_5a1d_e0f0_4c0b_9a57_c4d2_5000_0001,
));

type Spot = (NormalizedRenderTarget, Vec2);

/// The pointers as the hands (and the desk's mouse) drive them on the panels.
#[derive(Resource, Default)]
pub struct VrPointer {
    /// The hand moving them (the last to click).
    pub hand: Option<Entity>,
    /// Where the mouse is.
    pub at: Option<Spot>,
    /// Where the side pointer is ([`SIDE_POINTER`]).
    side: Option<Spot>,
    /// The trigger's press: which pointer it went to, and the ray then while it has hardly
    /// moved since. Till it does the pointer holds still, so that a tremor or the pull of the
    /// trigger clicks and does not drag.
    pressed: Option<(PointerId, Option<Vec3>)>,
    /// The last click: when, where and the ray then, for a second one to be on the same spot.
    clicked: Option<(f32, PointerId, Spot, Vec3)>,
    scroll: f32,
    /// Where the hand last stood still, or clicked, on the desk's panels: where the mouse goes
    /// back to when the hand reaches a side panel.
    rest: super::steady::Rest<Spot>,
    /// The desk's mouse moved since the hands did: it has the pointer, and the hands' rays were
    /// these then ([`takes_back`]).
    desk: Option<Vec<(Entity, Vec3)>>,
    /// How many of the mouse pointer's messages since [`desk_takes`] looked are the hands'.
    sent: usize,
}

impl VrPointer {
    /// Whether a hand has the pointer, not the desk's mouse.
    pub fn by_hand(&self) -> bool {
        self.hand.is_some() && self.desk.is_none()
    }

    /// Where on a side panel the hand points.
    pub(super) fn on_side(&self) -> Option<Vec2> {
        self.side.as_ref().map(|(_, at)| *at)
    }
}

/// How far (radians) a hand swings to take the pointer back from the desk's mouse: 5°, which a
/// hand lying on a desk beside a mouse does not.
const SWING: f32 = 0.087;

/// Whether a hand takes the pointer back from the desk's mouse: its trigger is touched, or it
/// points somewhere else than when the mouse took it.
fn takes_back(then: Option<Vec3>, now: Vec3, pulling: bool) -> bool {
    pulling || then.is_none_or(|then| then.angle_between(now) > SWING)
}

/// The mouse pointer moved, and not by a hand: the desk's mouse has it. (A ray, even a steady
/// one, always drifts a little; the two would pull the pointer to and fro between them.)
fn desk_takes(
    mut moves: MessageReader<PointerInput>,
    hands: Query<(Entity, &Steady), With<VrHand>>,
    mut pointer: ResMut<VrPointer>,
) {
    let mut seen = 0;
    let mut last = None;
    for m in moves.read().filter(|m| m.pointer_id == PointerId::Mouse) {
        seen += 1;
        last = Some((m.location.target.clone(), m.location.position));
    }
    let ours = std::mem::take(&mut pointer.sent);
    if seen > ours && pointer.pressed.is_none() {
        pointer.at = last;
        pointer.desk = Some(
            hands
                .iter()
                .filter_map(|(e, s)| Some((e, s.ray()?.1)))
                .collect(),
        );
    }
}

/// What the hands hold: the stage (one hand drags it, two turn and scale it) or a panel.
#[derive(Resource, Default)]
pub struct VrGrab {
    one: Option<(Entity, Vec3, Stage)>,
    two: Option<((Vec3, Vec3), Stage)>,
    panels: Vec<(Entity, Entity, Transform)>,
}

/// The last face a hand pointed at, and when (for "make this hole 10 mm" said while pointing).
#[derive(Resource, Default, Clone, Debug)]
pub struct PointedAt {
    pub hit: Option<(cadrs_core::PartId, cadrs_sketch::FaceName, Vec3)>,
    pub secs: f64,
}

/// The hands' systems: backends set the hands before them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Systems;

pub(super) fn build(app: &mut App) {
    app.init_resource::<VrPointer>()
        .init_resource::<VrGrab>()
        .init_resource::<PointedAt>()
        .add_systems(
            Update,
            (aim, desk_takes, point, grab, stick, draw)
                .chain()
                .in_set(Systems)
                .run_if(vr_on),
        )
        .add_systems(Startup, |mut c: Commands| {
            c.spawn((Name::new("vr-side-pointer"), SIDE_POINTER));
        })
        .add_systems(
            PreUpdate,
            hover_side
                .after(bevy::picking::PickingSystems::Hover)
                .run_if(vr_on),
        )
        .add_observer(keep_focus)
        .add_observer(never_focused)
        .add_systems(Update, buttons.after(Systems).run_if(vr_on))
        .init_resource::<Missed>()
        .add_systems(Update, desk_mouse.run_if(resource_equals(VrMode::Headset)))
        .add_systems(Last, remember_buttons.run_if(vr_on));
}

/// The ray of a pose in the room: its origin and (unit) direction.
pub fn ray_of(local: &Transform) -> (Vec3, Vec3) {
    (
        local.translation,
        (local.rotation * Vec3::NEG_Z).normalize(),
    )
}

/// A panel's quad in the room, from its pose there.
pub fn quad_of(local: &Transform, panel: &VrPanel) -> Quad {
    Quad {
        centre: local.translation,
        right: local.rotation * Vec3::X,
        up: local.rotation * Vec3::Y,
        size: panel.size,
    }
}

/// The pose in the room of something under the stage root.
fn in_room(root: &GlobalTransform, g: &GlobalTransform) -> Transform {
    Transform::from_matrix((root.affine().inverse() * g.affine()).into())
}

fn root(roots: &Query<&GlobalTransform, With<VrRoot>>) -> GlobalTransform {
    roots.iter().next().copied().unwrap_or_default()
}

/// Where a desktop's mouse would be over the model: the parts, the view, the picks.
#[derive(bevy::ecs::system::SystemParam)]
struct Room<'w, 's> {
    cache: Option<Res<'w, PartCache>>,
    stage: Res<'w, VrStage>,
    desk: super::sketch_ray::Desk<'w, 's>,
    picker: Picker<'w>,
    board: Res<'w, super::board::Board>,
    arrow: super::arrow::Handle<'w, 's>,
    dialogs: Query<'w, 's, (), With<cadrs_ui::DialogRoot>>,
    bare: super::sketch_ray::Bare<'w, 's>,
    head: Query<'w, 's, &'static GlobalTransform, With<VrHead>>,
}

fn aim(
    mut hands: Query<(&VrHand, &GlobalTransform, &mut Aiming, &mut Steady)>,
    panels: Query<(Entity, &VrPanel, &GlobalTransform, &InheritedVisibility)>,
    side: Query<(), With<super::keyboard::SidePanel>>,
    roots: Query<&GlobalTransform, With<VrRoot>>,
    room: Room,
    time: Res<Time>,
) {
    let root = root(&roots);
    let stage = &room.stage.stage;
    // On the drafting board the sketch is what it shows; off it, its plane in the room.
    let plane = room.desk.sketch_plane().filter(|_| !room.board.shown());
    for (hand, g, mut aiming, mut steady) in &mut hands {
        if !hand.tracked {
            aiming.0 = Aim::Nothing;
            steady.lost();
            continue;
        }
        let (o, d) = ray_of(&in_room(&root, g));
        let (o, d) = steady.follow(o, d, time.delta_secs());
        let mut a = on_panel(&root, (o, d), &panels, &side);
        // The hand's own panels are drawn over all else, and are what is meant where they are
        // seen, also where a part drawn large reaches through them.
        let own = matches!(a, Aim::Panel { panel, .. } if side.contains(panel));
        let near = match a {
            Aim::Panel { at, .. } => o.distance(at),
            _ => f32::INFINITY,
        };
        if let Some(plane) = plane.as_ref().filter(|_| !own) {
            // Only a panel in front hides the plane: the parts don't, as the desktop sketches
            // on a plane through them.
            if let Some(s) = plane.aim(stage, o, d)
                && let Aim::Sketch { dist, .. } = s
                && dist < near
            {
                a = s;
            }
        } else if !own
            && !room.board.shown()
            // A dialog that wants an answer has everything, as on the desktop.
            && room.dialogs.is_empty()
            && let Some(cache) = &room.cache
        {
            let ray = (stage.to_world(o), stage.dir_to_world(d));
            if let Some(dist) = room.arrow.under(ray, stage.scale).filter(|t| *t < near) {
                a = Aim::Arrow {
                    at: ray.0 + ray.1 * dist * stage.scale,
                    dist,
                };
            } else if let Some((dist, m)) = room.on_model(cache, ray)
                && dist < near
                // What is seen through (a default plane, a sketch's region) lets a ray through
                // to a panel behind it, unless one is asked for.
                && (matches!(m, Aim::Model { .. })
                    || !matches!(a, Aim::Panel { .. })
                    || room.picker.asked())
            {
                a = m;
            }
            // Close past the model's outline, to the hand or to the eye, the ray is beside the
            // model, not on the picture of it on the monitor behind. (A hand held near the model
            // swings far for what looks a small miss.)
            let passes = |from: Vec3, at: Vec3| {
                let far = from.distance(at);
                let ray = (stage.to_world(from), stage.dir_to_world((at - from) / far));
                super::picker::beside(cache, ray.0, ray.1).is_some_and(|t| t / stage.scale < far)
            };
            if let Aim::Panel { panel, pixel, at } = a
                && room.bare.view_at(panel, pixel)
                && (passes(o, at)
                    || room
                        .head
                        .iter()
                        .any(|h| passes(in_room(&root, h).translation, at)))
            {
                a = Aim::Nothing;
            }
        }
        aiming.0 = a;
        if hand.rose(|b| b.pulling) {
            steady.pulled = Some((a, d));
        } else if !hand.buttons.pulling {
            steady.pulled = None;
        }
    }
}

/// The panel a ray in the room meets: the nearest, but one of the hand's own (`side`), which are
/// drawn over the others, before any other.
fn on_panel(
    root: &GlobalTransform,
    (o, d): (Vec3, Vec3),
    panels: &Query<(Entity, &VrPanel, &GlobalTransform, &InheritedVisibility)>,
    side: &Query<(), With<super::keyboard::SidePanel>>,
) -> Aim {
    let mut best: Option<((bool, f32), Aim)> = None;
    for (e, panel, g, shown) in panels {
        if !shown.get() {
            continue;
        }
        let q = quad_of(&in_room(root, g), panel);
        if let Some((t, uv)) = ray_quad(o, d, &q)
            && best.is_none_or(|(b, _)| (!side.contains(e), t) < b)
        {
            let pixel = panel.pixel(uv);
            best = Some((
                (!side.contains(e), t),
                Aim::Panel {
                    panel: e,
                    pixel,
                    at: o + d * t,
                },
            ));
        }
    }
    best.map_or(Aim::Nothing, |(_, a)| a)
}

impl Room<'_, '_> {
    /// What the world ray (`o`, `d`) meets of the model, and how far off in the room (m).
    fn on_model(&self, cache: &PartCache, (o, d): (Vec3, Vec3)) -> Option<(f32, Aim)> {
        let scale = self.stage.stage.scale;
        let face = crate::parts::pick_face_on_ray(cache, o, d);
        // (Pointed at no face, picks are as far off as what is shown is.)
        let reach = face.map_or_else(|| super::board::TABLE_AWAY * scale, |(.., t)| t);
        let view = hand_view(o, d, reach);
        let edge = self.picker.asked_edge(cache, (o, d), reach);
        let pick = edge
            .map(|(p, _)| p)
            .or_else(|| self.picker.by_hand(cache, &view, Vec2::ZERO));
        if let Some(pick) = pick
            && let Some(t) = flat_distance(cache, pick, o, d)
        {
            let at = o + d * t;
            let desk = self.desk.shows(cache, &self.picker, at, pick);
            let dist = t / scale;
            return Some((
                dist,
                Aim::Flat {
                    at,
                    dist,
                    pick,
                    desk,
                },
            ));
        }
        let on = edge
            .map(|(_, at)| at)
            .or_else(|| pick.and_then(|p| snapped(cache, p, &view)));
        let Some((part, face, t)) = face else {
            // Past the outline of the part, near enough to its edge or corner to take it.
            let (pick, at) = pick.zip(on)?;
            let desk = self.desk.shows(cache, &self.picker, at, pick);
            let dist = (at - o).dot(d) / scale;
            return Some((
                dist,
                Aim::Flat {
                    at,
                    dist,
                    pick,
                    desk,
                },
            ));
        };
        let at = o + d * t;
        let mark = on.unwrap_or(at);
        let desk = pick.and_then(|p| self.desk.shows(cache, &self.picker, mark, p));
        let dist = t / scale;
        Some((
            dist,
            Aim::Model {
                at,
                mark,
                part,
                face,
                dist,
                pick,
                desk,
            },
        ))
    }
}

/// The pointer target of a panel's image.
pub fn image_target(image: &Handle<Image>) -> Option<NormalizedRenderTarget> {
    RenderTarget::Image(image.clone().into()).normalize(None)
}

/// The trigger was pulled beside everything while something is asked for.
#[derive(Resource, Default)]
pub(super) struct Missed {
    model: bool,
    /// ... or while a sketch may be on the drafting board, beside that.
    board: bool,
}

/// Says so: nothing lit up, but the hand can't tell that from a pull that was not seen.
pub(super) fn tell_missed(world: &mut World) {
    let missed = std::mem::take(&mut *world.resource_mut::<Missed>());
    let tool = world
        .get_resource::<crate::sketch::ActiveSketchTool>()
        .is_some_and(|t| t.tool != crate::sketch::SketchTool::Select);
    if missed.model {
        // (With nothing there to light up, the line says already what to do.)
        if !super::shelf::nothing_to_pick(world) {
            crate::refusal::refuse(world, cadrs_ui::i18n::tr("vr-shelf-missed"));
        }
    } else if missed.board && tool && world.resource::<super::board::Board>().shown() {
        crate::refusal::refuse(world, cadrs_ui::i18n::tr("vr-shelf-off-board"));
    }
}

/// The buttons of the hand's own panels.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Keys<'w, 's> {
    buttons: Query<
        'w,
        's,
        (
            &'static bevy::ui::ComputedNode,
            &'static bevy::ui::UiGlobalTransform,
            &'static InheritedVisibility,
            &'static bevy::ui::ComputedUiTargetCamera,
        ),
        With<bevy::ui_widgets::Button>,
    >,
    targets: Query<'w, 's, &'static RenderTarget>,
}

impl Keys<'_, '_> {
    /// Where a pull at `at` on the panel of `image` goes: between two buttons, onto the nearer.
    fn nearest(&self, image: &Handle<Image>, at: Vec2) -> Vec2 {
        let on = |camera: Entity| matches!(self.targets.get(camera), Ok(RenderTarget::Image(i)) if i.handle == *image);
        self.buttons
            .iter()
            .filter(|(.., shown, camera)| shown.get() && camera.get().is_some_and(on))
            .map(|(node, place, ..)| {
                // (Inside its edge by a pixel, which is on it whatever is rounded.)
                let half = node.size() / 2.0 - Vec2::ONE;
                at.clamp(place.translation - half, place.translation + half)
            })
            .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
            .filter(|to| to.distance(at) <= BETWEEN_KEYS)
            .unwrap_or(at)
    }
}

/// The desktop view on the monitor, as a hand points at it.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct MonitorView<'w, 's> {
    cache: Option<Res<'w, PartCache>>,
    desk: super::sketch_ray::Desk<'w, 's>,
    bare: super::sketch_ray::Bare<'w, 's>,
}

impl MonitorView<'_, '_> {
    /// Whether nothing to pick is at `pixel` of `panel`, in the view on the monitor.
    fn empty_at(&self, picker: &Picker, panel: Entity, pixel: Vec2) -> bool {
        self.bare.view_at(panel, pixel)
            && self
                .cache
                .as_ref()
                .is_some_and(|c| self.desk.is_empty_at(c, picker, pixel))
    }
}

/// How far (px) a pull may be from a button it is for: from the middle of where four meet.
const BETWEEN_KEYS: f32 = super::keyboard::KEY_GAP;

/// Where a pointer goes when it is on no panel (nothing is there: hovering ends).
const NOWHERE: Vec2 = Vec2::splat(-1.0);

#[allow(clippy::too_many_arguments)]
pub(super) fn point(
    hands: Query<(Entity, &VrHand, &Aiming, &Steady)>,
    panels: Query<(&VrPanel, Has<super::keyboard::SidePanel>)>,
    mut pointer: ResMut<VrPointer>,
    mut out: MessageWriter<PointerInput>,
    mut picks: MessageWriter<crate::viewport::PickRequest>,
    mut pointed: ResMut<PointedAt>,
    mut hover: Option<ResMut<crate::viewport::HoverOverride>>,
    mut hovered: Local<Option<Pick>>,
    time: Res<Time>,
    tool: Res<super::tools::VrTool>,
    sketch: Option<Res<crate::sketch::SketchSession>>,
    picker: super::picker::Picker,
    mut missed: ResMut<Missed>,
    keys: Keys,
    monitor: MonitorView,
) {
    // (Until its plane is chosen a sketch has no board, and the light goes with the ray.)
    let sketch = sketch.filter(|s| !s.waiting_for_plane);
    let now = time.elapsed_secs();
    // The hand that clicks takes the pointer; the right one has it to begin with.
    for (e, hand, _, steady) in &hands {
        if let (Some(desk), Some((_, ray))) = (&pointer.desk, steady.ray()) {
            let then = desk.iter().find(|(h, _)| *h == e).map(|(_, d)| *d);
            if takes_back(then, ray, hand.buttons.pulling || hand.buttons.select) {
                pointer.desk = None;
                pointer.hand = Some(e);
            }
        }
        if hand.rose(|b| b.select) || pointer.hand.is_none() && hand.side == Side::Right {
            pointer.hand = Some(e);
        }
        // (The assistant is told what a hand points at.)
        if let Ok((.., aiming, _)) = hands.get(e)
            && let Aim::Model { part, face, at, .. } = aiming.0
        {
            *pointed = PointedAt {
                hit: Some((part, face, at)),
                secs: time.elapsed_secs_f64(),
            };
        }
    }
    let Some((_, hand, aiming, steady)) = pointer.hand.and_then(|e| hands.get(e).ok()) else {
        return;
    };
    if pointer.desk.is_some() {
        return;
    }
    let ray = steady.ray().map_or(Vec3::NEG_Z, |r| r.1);
    let clicked = hand.rose(|b| b.select);
    let aim = if clicked {
        steady.click(aiming.0)
    } else {
        aiming.0
    };
    // The other tools take the trigger on the model (`tools`), and the pointer stays off it.
    let picks_model = *tool == super::tools::VrTool::Select;
    let spot = |(panel, pixel): (Entity, Vec2)| {
        let (p, side) = panels.get(panel).ok()?;
        let id = if side { SIDE_POINTER } else { PointerId::Mouse };
        let at = if side {
            keys.nearest(&p.image, pixel)
        } else {
            pixel
        };
        Some((id, (image_target(&p.image)?, at)))
    };
    let on = match aim {
        Aim::Panel { panel, pixel, .. } | Aim::Sketch { panel, pixel, .. } => spot((panel, pixel)),
        _ if picks_model => aim.picks().and_then(|(_, desk)| spot(desk?)),
        _ => None,
    };
    // What a click would pick lights up, on the model and the monitor.
    let lit = aim.picks().map(|(p, _)| p).filter(|_| picks_model);
    if *hovered != lit {
        if let Some(h) = &mut hover
            && h.0 == *hovered
        {
            h.0 = lit;
        }
        *hovered = lit;
    }
    let mut sent = 0;
    let mut send = |id: PointerId, at: &Spot, action| {
        sent += usize::from(id == PointerId::Mouse);
        out.write(PointerInput::new(
            id,
            Location {
                target: at.0.clone(),
                position: at.1,
            },
            action,
        ));
    };
    let held = match &mut pointer.pressed {
        Some((_, still)) => {
            if still.is_some_and(|from| from.angle_between(ray) > DRAG_ANGLE) {
                *still = None;
            }
            still.is_some()
        }
        None => false,
    };
    // A second click soon after the first, about where it was, is on the very spot.
    let on = match (&pointer.clicked, on) {
        (Some((at, id, spot, from)), Some((on_id, on_spot)))
            if clicked
                && now - at <= cadrs_ui::inline_edit::DOUBLE_CLICK_TIME
                && *id == on_id
                && spot.0 == on_spot.0
                && from.angle_between(ray) < NUDGE_ANGLE =>
        {
            Some((on_id, spot.clone()))
        }
        (_, on) => on,
    };
    if !held {
        if let Some((id, to)) = &on {
            let was = if *id == SIDE_POINTER {
                &mut pointer.side
            } else {
                &mut pointer.at
            };
            if was.as_ref() != Some(to) {
                let delta = was.as_ref().map_or(Vec2::ZERO, |b| to.1 - b.1);
                send(*id, to, PointerAction::Move { delta });
                *was = Some(to.clone());
            }
        }
        // Off the panels the pointers leave them (unless a drag holds one, and but for the mouse
        // while a sketch is open: what is being drawn waits where it was).
        let dragging = pointer.pressed.is_some();
        let on_side = matches!(on, Some((SIDE_POINTER, _)));
        let on_mouse = matches!(on, Some((PointerId::Mouse, _)));
        let mut leave = |id: PointerId, was: &mut Option<Spot>| {
            if let Some(b) = was
                && b.1 != NOWHERE
            {
                let away = (b.0.clone(), NOWHERE);
                send(id, &away, PointerAction::Move { delta: Vec2::ZERO });
                *was = Some(away);
            }
        };
        if !dragging && !on_side {
            leave(SIDE_POINTER, &mut pointer.side);
        }
        // (On a side panel too: the face pointed at on the way there stayed lit after OK.)
        if !dragging && !on_mouse && sketch.is_none() {
            leave(PointerId::Mouse, &mut pointer.at);
        }
        // The way to a button leads over the board. A shape being drawn followed the hand there,
        // and a line drawn upright and typed 40 long came out 40 towards the number pad.
        match &on {
            _ if sketch.is_none() => pointer.rest.forget(),
            Some((PointerId::Mouse, at)) => pointer.rest.point(now, ray, at.clone()),
            _ => {}
        }
        if !dragging
            && on_side
            && let Some(rest) = pointer.rest.at().cloned()
            && let Some(at) = &mut pointer.at
        {
            if *at != rest {
                let delta = rest.1 - at.1;
                *at = rest.clone();
                send(PointerId::Mouse, &rest, PointerAction::Move { delta });
            }
            // (Till it is back on the board: this is where it points now.)
            pointer.rest.clicked(rest);
        }
    }
    if clicked {
        if let Some((id, at)) = &on {
            send(*id, at, PointerAction::Press(PointerButton::Primary));
            pointer.pressed = Some((*id, Some(ray)));
            pointer.clicked = Some((now, *id, at.clone(), ray));
            if *id == PointerId::Mouse {
                pointer.rest.clicked(at.clone());
            }
            // (A pull on the monitor's view beside all it shows is a miss as one in the room is.)
            if let Aim::Panel { panel, pixel, .. } = aim
                && picker.asked()
                && monitor.empty_at(&picker, panel, pixel)
            {
                missed.model = true;
            }
        } else if picks_model && !matches!(aim, Aim::Arrow { .. }) {
            // What the desktop's view shows elsewhere, or not at all, is picked as a click on
            // it would pick it; a click on nothing clears the selection, as there.
            let pick = aim.picks().map(|(p, _)| p);
            if aim == Aim::Nothing {
                missed.model = picker.asked();
                missed.board = true;
            }
            picks.write(crate::viewport::PickRequest(pick));
        }
    }
    if hand.fell(|b| b.select)
        && let Some((id, _)) = pointer.pressed.take()
    {
        let at = if id == SIDE_POINTER {
            &pointer.side
        } else {
            &pointer.at
        };
        if let Some(at) = at {
            send(id, at, PointerAction::Release(PointerButton::Primary));
        }
    }
    // The stick scrolls the panel pointed at.
    if let Some((id, at)) = &on
        && hand.stick.y.abs() > STICK_OFF
    {
        pointer.scroll += hand.stick.y * SCROLL_LINES_PER_SEC * time.delta_secs();
        let lines = pointer.scroll.trunc();
        if lines != 0.0 {
            pointer.scroll -= lines;
            send(
                *id,
                at,
                PointerAction::Scroll {
                    unit: MouseScrollUnit::Line,
                    x: 0.0,
                    y: lines,
                    phase: TouchPhase::Moved,
                },
            );
        }
    } else {
        pointer.scroll = 0.0;
    }
    pointer.sent += sent;
}

/// The side panels' buttons light up under their pointer (bevy marks only what the mouse is
/// over as hovered).
fn hover_side(
    map: Res<bevy::picking::hover::HoverMap>,
    parents: Query<&ChildOf>,
    buttons: Query<(), With<bevy::picking::hover::Hovered>>,
    mut commands: Commands,
) {
    let Some(over) = map.get(&SIDE_POINTER) else {
        return;
    };
    for e in over.keys() {
        for b in std::iter::once(*e).chain(parents.iter_ancestors(*e)) {
            if buttons.contains(b) {
                commands
                    .entity(b)
                    .insert(bevy::picking::hover::Hovered(true));
            }
        }
    }
}

/// A press on a side panel leaves the keyboard with the field being typed in: its keys are for
/// that field.
fn keep_focus(
    mut ev: On<bevy::input_focus::AcquireFocus>,
    roots: Query<(), With<super::keyboard::KeepsFocus>>,
) {
    if roots.contains(ev.focused_entity) {
        ev.propagate(false);
    }
}

/// …and so its buttons never take the focus themselves.
fn never_focused(
    added: On<Add<bevy::input_focus::Focusable>>,
    parents: Query<&ChildOf>,
    roots: Query<(), With<super::keyboard::KeepsFocus>>,
    mut commands: Commands,
) {
    if parents
        .iter_ancestors(added.entity)
        .any(|e| roots.contains(e))
    {
        commands.entity(added.entity).remove::<(
            bevy::input_focus::Focusable,
            bevy::input_focus::tab_navigation::TabIndex,
        )>();
    }
}

/// The grips: on a panel, it follows the hand; elsewhere one hand drags the stage, two turn and
/// scale it.
pub(super) fn grab(
    hands: Query<(Entity, &VrHand, &Transform, &Aiming), Without<super::jog::Jogging>>,
    mut panels: Query<&mut Transform, (With<VrPanel>, Without<VrHand>)>,
    mut held: ResMut<VrGrab>,
    mut stage: ResMut<VrStage>,
) {
    for (e, hand, pose, aiming) in &hands {
        if hand.rose(|b| b.squeeze)
            && let Aim::Panel { panel, .. } = aiming.0
            && let Ok(p) = panels.get(panel)
        {
            let offset = pose.compute_affine().inverse() * p.compute_affine();
            held.panels
                .push((e, panel, Transform::from_matrix(offset.into())));
        }
        if !hand.buttons.squeeze {
            held.panels.retain(|(h, ..)| *h != e);
        }
    }
    for (hand, panel, offset) in held.panels.clone() {
        if let (Ok((_, _, pose, _)), Ok(mut p)) = (hands.get(hand), panels.get_mut(panel)) {
            *p = Transform::from_matrix((pose.compute_affine() * offset.compute_affine()).into());
        }
    }
    let grabbing: Vec<(Entity, Vec3)> = hands
        .iter()
        .filter(|(e, h, ..)| {
            h.tracked && h.buttons.squeeze && !held.panels.iter().any(|p| p.0 == *e)
        })
        .map(|(e, _, pose, _)| (e, pose.translation))
        .collect();
    match grabbing.as_slice() {
        [(_, a), (_, b), ..] => {
            held.one = None;
            let ((a0, b0), start) = *held.two.get_or_insert(((*a, *b), stage.stage));
            stage.stage = Stage::two_handed(&start, (a0, b0), (*a, *b));
        }
        [(e, p)] => {
            held.two = None;
            if held.one.is_none_or(|(h, ..)| h != *e) {
                held.one = Some((*e, *p, stage.stage));
            }
            let (_, from, start) = held.one.unwrap_or((*e, *p, stage.stage));
            stage.stage = Stage::dragged(&start, from, *p);
        }
        [] => {
            held.one = None;
            held.two = None;
        }
    }
}

/// How fast the thumbstick turns the model on the table (radians a second, all the way over)
/// and how fast it makes it larger (by a factor e to this a second).
pub const STICK_TURN_PER_SEC: f32 = 1.5;
pub const STICK_ZOOM_PER_SEC: f32 = 1.2;
/// The smallest (m) the thumbstick makes a model.
pub const STICK_LEAST: f32 = 0.05;

/// The stick over a model on the table: sideways turns it about its middle, its near side going
/// the way of the thumb, to see and reach its other sides; forward makes it larger about the
/// point aimed at, back smaller, as on the drafting board. One or the other: the way the stick
/// is pushed most. `middle` and `size` are the model's (mm).
pub fn table_stick(
    vr: &mut VrStage,
    stick: Vec2,
    dt: f32,
    aimed: Option<Vec3>,
    (middle, size): (Vec3, f32),
) {
    let Vec2 { x, y } = stick;
    if x.abs() > STICK_OFF && x.abs() > y.abs() {
        let pivot = vr.stage.to_stage(middle);
        vr.turn_model(-x * STICK_TURN_PER_SEC * dt, pivot);
    } else if y.abs() > STICK_OFF {
        let about = vr.stage.to_stage(aimed.unwrap_or(middle));
        let k = (y * STICK_ZOOM_PER_SEC * dt).exp();
        // (No smaller than a hand can still point at.)
        if k > 1.0 || size / (vr.stage.scale / k) > STICK_LEAST {
            vr.stage = vr.stage.zoomed(k, about);
        }
    }
}

/// The stick at life size, on a hand not pointing at a panel that scrolls: left or right turns the user,
/// forward aims a teleport that happens when it is let go. (On the table: [`table_stick`].)
fn stick(
    mut hands: Query<(&VrHand, &Transform, &Aiming, &mut Stick)>,
    heads: Query<&Transform, (With<VrHead>, Without<VrHand>)>,
    side: Query<(), With<super::keyboard::SidePanel>>,
    mut stage: ResMut<VrStage>,
    board: Res<super::board::Board>,
    cache: Option<Res<PartCache>>,
    time: Res<Time>,
) {
    // On the board the sketch's plane is held to it: the room neither turns nor moves.
    if board.shown() {
        return;
    }
    let head = heads.iter().next().copied().unwrap_or_default();
    for (hand, pose, aiming, mut s) in &mut hands {
        // (The hand's own panels have nothing to scroll: a hand still on the button it pulled
        // turns the model.)
        if matches!(aiming.0, Aim::Panel { panel, .. } if !side.contains(panel)) {
            s.teleport = None;
            continue;
        }
        if !stage.life {
            s.teleport = None;
            if hand.stick.abs().max_element() > STICK_OFF {
                let v = |p: [f64; 3]| Vec3::from_array(p.map(|x| x as f32));
                let bounds = cache.as_ref().and_then(|c| c.shown_bounds());
                // (Nothing built yet: the default planes.)
                let half = Vec3::splat(crate::viewport::PLANE_HALF);
                let (lo, hi) = bounds.map_or((-half, half), |(lo, hi)| (v(lo), v(hi)));
                let model = ((lo + hi) / 2.0, (hi - lo).max_element());
                let aimed = match aiming.0 {
                    Aim::Model { at, .. } | Aim::Flat { at, .. } => Some(at),
                    _ => None,
                };
                table_stick(&mut stage, hand.stick, time.delta_secs(), aimed, model);
            }
            continue;
        }
        if !s.turned
            && let Some(angle) = snap_turn(hand.stick, STICK_ON, SNAP_TURN)
        {
            stage.stage = stage.stage.turned(angle, head.translation);
            s.turned = true;
        }
        if hand.stick.x.abs() < STICK_OFF {
            s.turned = false;
        }
        if hand.stick.y > STICK_ON {
            s.teleport = teleport_target(&stage.stage, pose, aiming.0);
        } else if hand.stick.y < STICK_OFF
            && let Some(to) = s.teleport.take()
        {
            stage.stage = stage.stage.teleported(head.translation, to);
        }
    }
}

/// Where a teleport aimed along a hand lands (world mm): the face pointed at, else the ground
/// (the world's z = 0) ahead.
pub fn teleport_target(stage: &Stage, hand: &Transform, aim: Aim) -> Option<Vec3> {
    if let Aim::Model { at, .. } = aim {
        return Some(at);
    }
    let (o, d) = ray_of(hand);
    let (wo, wd) = (stage.to_world(o), stage.dir_to_world(d));
    // Only downwards, onto the ground in front.
    (wd.z < 0.0).then(|| wo + wd * (-wo.z / wd.z))
}

fn draw(
    hands: Query<(&VrHand, &Aiming, &Stick, &Steady)>,
    roots: Query<&GlobalTransform, With<VrRoot>>,
    heads: Query<&GlobalTransform, With<VrHead>>,
    stage: Res<VrStage>,
    mode: Res<VrMode>,
    mut gizmos: Gizmos<VrGizmos>,
) {
    let root = root(&roots);
    let scale = stage.stage.scale;
    let eye = heads
        .iter()
        .next()
        .map_or(root.translation(), |h| h.translation());
    for (hand, aiming, s, steady) in &hands {
        let Some((o, d)) = steady.ray().filter(|_| hand.tracked) else {
            continue;
        };
        let (o, d) = (root.transform_point(o), stage.stage.dir_to_world(d));
        let (end, hit) = match aiming.0 {
            Aim::Panel { at, .. } => (root.transform_point(at), true),
            Aim::Model { mark: at, .. }
            | Aim::Sketch { at, .. }
            | Aim::Flat { at, .. }
            | Aim::Arrow { at, .. } => (at, true),
            Aim::Nothing => (o + d * RAY_LENGTH * scale, false),
        };
        let colour = if hand.buttons.select {
            RAY_PULLED
        } else {
            RAY_BLUE
        };
        // Simulated, the ray starts at the eye: only its dot shows.
        if *mode == VrMode::Headset {
            gizmos.line(o, end, colour);
        }
        if hit {
            let to = end - eye;
            let facing = Quat::from_rotation_arc(Vec3::Z, to.normalize_or(Vec3::Z));
            let at = Isometry3d::new(end, facing);
            let r = RING * to.length();
            gizmos.circle(at, r, colour);
            gizmos.circle(at, r * RING_OUTER, Color::WHITE);
        }
        if let Some(to) = s.teleport {
            gizmos.circle(
                Isometry3d::from_translation(to),
                TELEPORT_RADIUS * scale,
                Color::srgb(0.3, 1.0, 0.5),
            );
        }
    }
}

/// The controllers' other buttons. Left: X held talks to the assistant, Y switches between the
/// table and life size, the menu button recenters. Right: A shows or hides the keyboard, B
/// undoes.
fn buttons(world: &mut World) {
    enum Do {
        Talk(bool),
        TableOrLife,
        Recenter,
        Keyboard,
        Undo,
    }
    let mut todo = Vec::new();
    let other = super::intro::other_hand(world);
    let mut q = world.query::<&VrHand>();
    for h in q.iter(world) {
        match h.side == other {
            true => {
                if h.rose(|b| b.primary) {
                    todo.push(Do::Talk(true));
                }
                if h.fell(|b| b.primary) {
                    todo.push(Do::Talk(false));
                }
                if h.rose(|b| b.secondary) {
                    todo.push(Do::TableOrLife);
                }
                if h.rose(|b| b.menu) {
                    todo.push(Do::Recenter);
                }
            }
            false => {
                if h.rose(|b| b.primary) {
                    todo.push(Do::Keyboard);
                }
                if h.rose(|b| b.secondary) {
                    todo.push(Do::Undo);
                }
            }
        }
    }
    for d in todo {
        match d {
            Do::Talk(true) => crate::ai_chat::start_listening(world, true),
            Do::Talk(false) => crate::ai_chat::release_to_talk(world),
            Do::TableOrLife => {
                let life = !world.resource::<VrStage>().life;
                super::place(world, life);
            }
            Do::Recenter => super::recenter(world, false),
            Do::Keyboard => {
                let mut q = world
                    .query_filtered::<&InheritedVisibility, With<super::keyboard::KeyboardPanel>>();
                let shown = q.iter(world).any(|v| v.get());
                world
                    .resource_mut::<super::keyboard::KeyboardShown>()
                    .by_hand = Some(!shown);
            }
            Do::Undo => {
                // (A thumb on it by accident took a feature away, and nothing said so.)
                // (On the board it is there to see, and the line says how to go on.)
                let any = crate::document::can_undo_redo(world).0
                    && !world.contains_resource::<crate::sketch::SketchSession>();
                let noted = world.get_resource::<crate::refusal::Refusal>().cloned();
                if !super::shelf::undo(world) {
                    world
                        .resource_mut::<super::keyboard::VrKeys>()
                        .chord("Ctrl+Z");
                }
                // (Unless it has been said what.)
                let said = world.get_resource::<crate::refusal::Refusal>().cloned() != noted;
                if any && !said {
                    crate::refusal::note(world, cadrs_ui::i18n::tr("vr-shelf-undone"));
                }
            }
        }
    }
}

fn remember_buttons(mut hands: Query<&mut VrHand>) {
    for mut h in &mut hands {
        h.was = h.buttons;
    }
}

/// With a headset on, the desk's mouse moves the pointer on the monitor as on a screen (the
/// window's size scaled to the monitor's).
fn desk_mouse(
    mut moved: MessageReader<CursorMoved>,
    mut buttons: MessageReader<MouseButtonInput>,
    mut wheel: MessageReader<MouseWheel>,
    windows: Query<&Window, With<PrimaryWindow>>,
    surfaces: Res<VrSurfaces>,
    mut pointer: ResMut<VrPointer>,
    mut out: MessageWriter<PointerInput>,
) {
    let Ok(window) = windows.single() else {
        return;
    };
    let Some(target) = image_target(&surfaces.monitor) else {
        return;
    };
    let scale = surfaces.size.as_vec2() / window.size().max(Vec2::ONE);
    let mut send = |position: Vec2, action| {
        out.write(PointerInput::new(
            PointerId::Mouse,
            Location {
                target: target.clone(),
                position,
            },
            action,
        ));
    };
    for m in moved.read() {
        let p = m.position * scale;
        let delta = m.delta.unwrap_or_default() * scale;
        send(p, PointerAction::Move { delta });
        pointer.at = Some((target.clone(), p));
    }
    let at = pointer.at.as_ref().map(|a| a.1).unwrap_or(NOWHERE);
    for b in buttons.read() {
        let button = match b.button {
            MouseButton::Left => PointerButton::Primary,
            MouseButton::Right => PointerButton::Secondary,
            MouseButton::Middle => PointerButton::Middle,
            _ => continue,
        };
        send(
            at,
            match b.state {
                ButtonState::Pressed => PointerAction::Press(button),
                ButtonState::Released => PointerAction::Release(button),
            },
        );
    }
    for w in wheel.read() {
        send(
            at,
            PointerAction::Scroll {
                unit: w.unit,
                x: w.x,
                y: w.y,
                phase: w.phase,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The desk's mouse keeps the pointer from a hand that trembles or lies there, not from one
    /// that swings or touches its trigger.
    #[test]
    fn a_hand_takes_the_pointer_back_by_meaning_to() {
        let then = Vec3::NEG_Z;
        let at = |deg: f32| Quat::from_rotation_y(deg.to_radians()) * then;
        assert!(!takes_back(Some(then), at(1.0), false));
        assert!(takes_back(Some(then), at(8.0), false));
        assert!(takes_back(Some(then), then, true));
        assert!(takes_back(None, then, false), "a hand that was not there");
    }

    #[test]
    fn a_teleport_lands_on_the_ground_ahead() {
        let stage = Stage::default();
        // A hand 1 m up pointing 45° down, forward (−Z on the stage, +Y in the world).
        let hand =
            Transform::from_xyz(0.0, 1.0, 0.0).looking_to(Vec3::new(0.0, -1.0, -1.0), Vec3::Y);
        let to = teleport_target(&stage, &hand, Aim::Nothing).unwrap();
        assert!(to.z.abs() < 1e-2);
        assert!((to.y - 1000.0).abs() < 1e-1);
        // Pointing up: nowhere.
        let up = Transform::from_xyz(0.0, 1.0, 0.0).looking_to(Vec3::new(0.0, 1.0, -1.0), Vec3::Y);
        assert!(teleport_target(&stage, &up, Aim::Nothing).is_none());
    }

    #[test]
    fn a_button_rises_and_falls_once() {
        let mut h = VrHand::new(Side::Left);
        h.buttons.select = true;
        assert!(h.rose(|b| b.select) && !h.fell(|b| b.select));
        h.was = h.buttons;
        assert!(!h.rose(|b| b.select));
        h.buttons.select = false;
        assert!(h.fell(|b| b.select));
    }
}
