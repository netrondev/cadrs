//! A simulated headset (`--xr-sim`): the window is the headset's view and the mouse the right
//! hand, so VR can be tried and tested without one. Left button: the trigger; middle: the grip
//! (drag the stage); right button held: look around; the wheel scrolls a panel, or zooms the
//! model about what it points at.
//!
//! Scenarios drive it with script commands (`xr-…`, [`script`]), the same in VR with a headset.

use bevy::input::mouse::{AccumulatedMouseMotion, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::picking::pointer::{Location, PointerAction, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use super::input::{Aim, Aiming, Buttons, Side, VrHand, VrPointer};
use super::intro::pointing_of;
use super::{VrHead, VrMode, VrRoot, VrStage, vr_on};
use crate::preferences_ui::LocalPreferences;

/// How far ahead of the eye the simulated hand is (m): its ray starts there, and dragging with
/// it moves the stage as a hand that far out would.
pub const SIM_REACH: f32 = 0.35;
/// Radians the view turns per pixel the mouse moves while looking around.
pub const LOOK_PER_PIXEL: f32 = 0.004;
/// How far up or down the view can look (radians): just short of straight up or down.
pub const LOOK_PITCH_MAX: f32 = 1.5;

/// How many frames a command's hand takes from what it aimed at to what it aims at next: it
/// sweeps over all that lies between, as a real one does. (While it jumped, no scenario saw that
/// a line being drawn went along with the hand to the number pad.)
const SWEEP_FRAMES: u32 = 4;

/// A command's hand on its way: from where, to where and how many frames of the way it has gone.
#[derive(Clone, Copy)]
struct Sweep {
    from: Vec3,
    to: Vec3,
    gone: u32,
}

impl Sweep {
    fn dir(&self) -> Vec3 {
        let way = self.gone as f32 / SWEEP_FRAMES as f32;
        // (Straight across the view, not over the back of the head.)
        self.from.lerp(self.to, way).normalize_or(self.to)
    }

    /// The next frame's, aiming at `to`.
    fn on(self, to: Vec3) -> Self {
        // (The head turned to see it is a frame behind: the same aim still.)
        const SAME: f32 = 1e-4;
        let from = if self.to.angle_between(to) > SAME {
            Sweep {
                from: self.dir(),
                to,
                gone: 0,
            }
        } else {
            Sweep { to, ..self }
        };
        Sweep {
            gone: (from.gone + 1).min(SWEEP_FRAMES),
            ..from
        }
    }
}

/// How far down the simulated head looks to begin with (radians): at the table and the
/// monitor, as a seated person does.
pub const START_PITCH: f32 = -0.35;

/// The simulated head's bearing and the mouse's aim.
#[derive(Resource, Clone, Copy, Debug)]
pub struct SimHead {
    pub yaw: f32,
    pub pitch: f32,
    /// Where the right hand aims, in the spectator's view (px); the window's cursor when there
    /// is one.
    pub aim: Option<Vec2>,
    /// Turned from its bearing to see what a command aims at (yaw, pitch), as a user turns to
    /// what is beside them.
    pub turned: Option<(f32, f32)>,
    /// The right hand held at this point of the model (mm) and not out along the aim: for
    /// taking hold of things there (`xr-hand-at`).
    pub hold: Option<Vec3>,
}

impl Default for SimHead {
    fn default() -> Self {
        SimHead {
            yaw: 0.0,
            pitch: START_PITCH,
            aim: None,
            turned: None,
            hold: None,
        }
    }
}

pub(super) fn build(app: &mut App) {
    let simulated = || resource_equals(VrMode::Simulated);
    app.init_resource::<SimHead>()
        .add_systems(Startup, spawn_hands.after(super::Setup).run_if(simulated()))
        .add_systems(
            Update,
            (mouse, look, aim_hand)
                .chain()
                .before(super::input::Systems)
                .run_if(simulated()),
        )
        .add_systems(Update, script.before(super::input::Systems).run_if(vr_on));
}

fn spawn_hands(mut commands: Commands, roots: Query<Entity, With<VrRoot>>) {
    let Some(root) = roots.iter().next() else {
        return;
    };
    let mut right = VrHand::new(Side::Right);
    right.tracked = true;
    commands.spawn((Name::new("vr-hand-right"), right, ChildOf(root)));
    commands.spawn((
        Name::new("vr-hand-left"),
        VrHand::new(Side::Left),
        ChildOf(root),
    ));
}

/// The mouse's buttons are the pointing hand's, the right button looks around, the wheel scrolls
/// or zooms.
#[allow(clippy::too_many_arguments)]
fn mouse(
    windows: Query<&Window, With<PrimaryWindow>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut wheel: MessageReader<MouseWheel>,
    mut head: ResMut<SimHead>,
    mut hands: Query<(&mut VrHand, &Transform, &Aiming)>,
    pointer: Res<VrPointer>,
    prefs: Option<Res<LocalPreferences>>,
    mut stage: ResMut<VrStage>,
    mut out: MessageWriter<PointerInput>,
) {
    // Headless, no window has a cursor: the scenario's commands aim.
    let Some(cursor) = windows.single().ok().and_then(|w| w.cursor_position()) else {
        return;
    };
    head.aim = Some(cursor);
    head.turned = None;
    if buttons.pressed(MouseButton::Right) {
        head.yaw -= motion.delta.x * LOOK_PER_PIXEL;
        head.pitch =
            (head.pitch - motion.delta.y * LOOK_PER_PIXEL).clamp(-LOOK_PITCH_MAX, LOOK_PITCH_MAX);
    }
    let Some((mut hand, pose, aiming)) = hands
        .iter_mut()
        .find(|h| h.0.side == pointing_of(prefs.as_deref()))
    else {
        return;
    };
    hand.buttons.select = buttons.pressed(MouseButton::Left);
    hand.buttons.pulling = hand.buttons.select;
    hand.buttons.squeeze = buttons.pressed(MouseButton::Middle);
    for w in wheel.read() {
        let lines = match w.unit {
            MouseScrollUnit::Line => w.y,
            MouseScrollUnit::Pixel => w.y / cadrs_ui::gesture::LINE_PX,
        };
        match (aiming.0, &pointer.at) {
            (Aim::Panel { .. }, Some(at)) => {
                out.write(PointerInput::new(
                    PointerId::Mouse,
                    Location {
                        target: at.0.clone(),
                        position: at.1,
                    },
                    PointerAction::Scroll {
                        unit: w.unit,
                        x: w.x,
                        y: w.y,
                        phase: TouchPhase::Moved,
                    },
                ));
            }
            _ => {
                // About the point aimed at (or the hand's own), towards it as the wheel turns up.
                let about = match aiming.0 {
                    Aim::Model { at, .. } | Aim::Flat { at, .. } => stage.stage.to_stage(at),
                    _ => pose.translation,
                };
                // (As much as a line zooms the desktop's view.)
                stage.stage = stage
                    .stage
                    .zoomed(crate::camera::ZOOM_PER_LINE.powf(lines), about);
            }
        }
    }
}

/// The head's turn at a yaw and pitch (radians).
fn bearing(yaw: f32, pitch: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0)
}

fn look(head: Res<SimHead>, mut heads: Query<&mut Transform, With<VrHead>>) {
    for mut t in &mut heads {
        let (yaw, pitch) = head.turned.unwrap_or((head.yaw, head.pitch));
        let r = bearing(yaw, pitch);
        if t.rotation != r {
            t.rotation = r;
        }
    }
}

/// The hand that points sits on the ray from the eye through where it aims.
#[allow(clippy::too_many_arguments)]
fn aim_hand(
    head: Res<SimHead>,
    cameras: Query<(&Camera, &GlobalTransform, &Transform), With<VrHead>>,
    roots: Query<&GlobalTransform, With<VrRoot>>,
    mut hands: Query<(&VrHand, &mut Transform), Without<VrHead>>,
    stage: Res<VrStage>,
    prefs: Option<Res<LocalPreferences>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut sweep: Local<Option<Sweep>>,
) {
    let Some((camera, g, local)) = cameras.iter().next() else {
        return;
    };
    let root = roots.iter().next().copied().unwrap_or_default();
    // Through the aim, or straight ahead.
    let dir = head
        .aim
        .and_then(|p| camera.viewport_to_world(g, p).ok())
        .map(|ray| {
            root.affine()
                .inverse()
                .transform_vector3(*ray.direction)
                .normalize()
        })
        .unwrap_or(local.rotation * Vec3::NEG_Z);
    // (A mouse is itself a hand moving.)
    let mouse = windows
        .single()
        .is_ok_and(|w| w.cursor_position().is_some());
    let next = match *sweep {
        Some(s) if !mouse => s.on(dir),
        _ => Sweep {
            from: dir,
            to: dir,
            gone: SWEEP_FRAMES,
        },
    };
    *sweep = Some(next);
    let dir = next.dir();
    let at = head.hold.map_or(local.translation + dir * SIM_REACH, |p| {
        stage.stage.to_stage(p)
    });
    for (hand, mut t) in &mut hands {
        if hand.side == pointing_of(prefs.as_deref()) {
            *t = Transform::from_translation(at).looking_to(dir, Vec3::Y);
        }
    }
}

/// The scenario's (and anyone's) commands:
/// - `xr-aim <x> <y>`: the pointing hand aims at that pixel of the spectator's view. Whatever it
///   is told to aim at, it sweeps there in a few frames ([`SWEEP_FRAMES`]).
/// - `xr-look <yaw°> <pitch°>`: the simulated head turns to that bearing.
/// - `xr-button <left|right> <select|squeeze|primary|secondary|menu> <on|off>`.
/// - `xr-stick <left|right> <x> <y>`.
/// - `xr-aim-ui <name>`: aims at the middle of a UI element on the monitor (through the
///   monitor's quad and the spectator's camera, as a hand's ray would come back).
/// - `xr-aim-world <x> <y> <z>`: aims at a point of the model (mm).
/// - `xr-hand-at <x> <y> <z>`: holds the pointing hand at a point of the model (mm);
///   `xr-hand-at here` where it is; `xr-hand-at spindle` at the active machine's spindle nose where it is now;
///   `xr-hand-at` alone puts it back out along the aim.
/// - `xr-hand-move <dx> <dy> <dz>`: moves the held hand (mm).
/// - `xr-place <table|life>`, `xr-recenter`.
fn script(mut msgs: MessageReader<cadrs_ui::ScriptCommand>, mut commands: Commands) {
    for m in msgs.read() {
        let words: Vec<String> = m.0.split_whitespace().map(str::to_owned).collect();
        if words.first().is_some_and(|w| w.starts_with("xr-")) {
            commands.queue(move |w: &mut World| run(w, &words));
        }
    }
}

fn run(world: &mut World, words: &[String]) {
    let num = |i: usize| words.get(i).and_then(|w| w.parse::<f32>().ok());
    let side = |i: usize| match words.get(i).map(String::as_str) {
        Some("left") => Some(Side::Left),
        Some("right") => Some(Side::Right),
        _ => None,
    };
    match words[0].as_str() {
        "xr-aim" => {
            if let (Some(x), Some(y)) = (num(1), num(2)) {
                world.resource_mut::<SimHead>().aim = Some(Vec2::new(x, y));
            }
        }
        "xr-look" => {
            if let (Some(yaw), Some(pitch)) = (num(1), num(2)) {
                let mut h = world.resource_mut::<SimHead>();
                h.yaw = yaw.to_radians();
                h.pitch = pitch.to_radians().clamp(-LOOK_PITCH_MAX, LOOK_PITCH_MAX);
                h.turned = None;
            }
        }
        "xr-button" => {
            let Some(s) = side(1) else { return };
            let on = words.get(3).map(String::as_str) == Some("on");
            let set: fn(&mut Buttons, bool) = match words.get(2).map(String::as_str) {
                Some("select") => |b, v| {
                    b.select = v;
                    b.pulling = v;
                },
                Some("squeeze") => |b, v| b.squeeze = v,
                Some("primary") => |b, v| b.primary = v,
                Some("secondary") => |b, v| b.secondary = v,
                Some("menu") => |b, v| b.menu = v,
                _ => return warn!("xr-button: no such button in {words:?}"),
            };
            for_hand(world, s, |h| {
                h.tracked = true;
                set(&mut h.buttons, on);
            });
        }
        "xr-stick" => {
            if let (Some(s), Some(x), Some(y)) = (side(1), num(2), num(3)) {
                for_hand(world, s, |h| h.stick = Vec2::new(x, y));
            }
        }
        "xr-aim-ui" => {
            let Some(name) = words.get(1) else { return };
            match ui_point(world, name) {
                Some(p) => aim_at(world, p),
                None => warn!("xr-aim-ui: {name:?} is not on a panel"),
            }
        }
        "xr-aim-world" => {
            let (Some(x), Some(y), Some(z)) = (num(1), num(2), num(3)) else {
                return;
            };
            aim_at(world, Vec3::new(x, y, z));
        }
        "xr-hand-at" => {
            let at = match (words.get(1).map(String::as_str), num(1), num(2), num(3)) {
                (Some("spindle"), ..) => machine_spindle(world),
                (Some("here"), ..) => {
                    let stage = world.resource::<VrStage>().stage;
                    let side = pointing_of(world.get_resource::<LocalPreferences>());
                    let mut q = world.query::<(&VrHand, &Transform)>();
                    let mut hands = q.iter(world).filter(|(h, _)| h.side == side);
                    hands.next().map(|(_, t)| stage.to_world(t.translation))
                }
                (_, Some(x), Some(y), Some(z)) => Some(Vec3::new(x, y, z)),
                _ => None,
            };
            world.resource_mut::<SimHead>().hold = at;
        }
        "xr-hand-move" => {
            if let (Some(x), Some(y), Some(z)) = (num(1), num(2), num(3)) {
                let mut h = world.resource_mut::<SimHead>();
                if let Some(p) = h.hold.as_mut() {
                    *p += Vec3::new(x, y, z);
                }
            }
        }
        "xr-place" => {
            let life = words.get(1).map(String::as_str) == Some("life");
            if super::place(world, life) {
                world.resource_mut::<VrStage>().placed = true;
            }
        }
        "xr-recenter" => super::recenter(world, false),
        _ => warn!("unknown VR command {words:?}"),
    }
}

/// Where the active machine's spindle nose is now (model mm).
fn machine_spindle(world: &World) -> Option<Vec3> {
    let element = world
        .get_resource::<crate::ActiveDocument>()?
        .active_element()?
        .id;
    let draft = crate::mcp_machine::machine_draft(world, element).ok()?;
    let (tool, _) = draft.resolved.as_ref()?.mounts(&draft.values());
    Some(Vec3::from_array(tool?.origin.map(|x| x as f32)))
}

/// Where in the world (mm) the middle of the UI element `name` shows: on the monitor, or on
/// the panel (the wrist, the keyboard) whose image its interface is drawn into.
fn ui_point(world: &mut World, name: &str) -> Option<Vec3> {
    let mut q = world.query::<(
        Entity,
        &Name,
        &bevy::ui::UiGlobalTransform,
        &InheritedVisibility,
    )>();
    let (node, pixel) = q
        .iter(world)
        .find(|(_, n, _, v)| n.as_str() == name && v.get())
        .map(|(e, _, t, _)| (e, t.translation))?;
    // The camera its interface draws with (none: the main interface's, on the monitor).
    let mut camera = None;
    let mut at = Some(node);
    while let Some(e) = at {
        if let Some(c) = world.get::<bevy::ui::UiTargetCamera>(e) {
            camera = Some(c.entity());
            break;
        }
        at = world.get::<ChildOf>(e).map(ChildOf::parent);
    }
    let image = camera
        .and_then(|c| world.get::<bevy::camera::RenderTarget>(c))
        .and_then(|t| match t {
            bevy::camera::RenderTarget::Image(i) => Some(i.handle.id()),
            _ => None,
        });
    // The monitor's elements in the 3D view are on the drafting board too while it is up,
    // which is nearer.
    let monitor = world.get_resource::<super::VrSurfaces>()?.monitor.id();
    let mut panels = world.query::<(
        &super::VrPanel,
        &GlobalTransform,
        &InheritedVisibility,
        Has<super::VrMonitor>,
    )>();
    let (panel, g, ..) = panels
        .iter(world)
        .filter(|(p, _, shown, _)| {
            shown.get() && p.image.id() == image.unwrap_or(monitor) && p.shows.contains(pixel)
        })
        .min_by_key(|(.., is_monitor)| *is_monitor)?;
    let uv = (pixel - panel.shows.min) / panel.shows.size();
    let local = Vec3::new(
        (uv.x - 0.5) * panel.size.x,
        (0.5 - uv.y) * panel.size.y,
        0.0,
    );
    Some(g.transform_point(local))
}

/// Aims the right hand at a world point, the head turned to it if it is out of view.
fn aim_at(world: &mut World, p: Vec3) {
    let stage = world.resource::<VrStage>().stage;
    let head = *world.resource::<SimHead>();
    let mut q = world.query_filtered::<(&Camera, &Transform), With<VrHead>>();
    let Some((camera, at)) = q.iter(world).next() else {
        return;
    };
    let from =
        Transform::from_translation(at.translation).with_rotation(bearing(head.yaw, head.pitch));
    let to = stage.to_stage(p) - at.translation;
    // (The room is its own world here: the camera sees by angles, not by size.)
    let px = camera
        .world_to_viewport(&GlobalTransform::from(from), at.translation + to)
        .ok()
        .filter(|px| {
            camera
                .logical_viewport_size()
                .is_some_and(|size| Rect::from_corners(Vec2::ZERO, size).contains(*px))
        });
    let mut head = world.resource_mut::<SimHead>();
    head.aim = px;
    head.turned = px.is_none().then(|| {
        let d = to.normalize_or(Vec3::NEG_Z);
        ((-d.x).atan2(-d.z), d.y.asin())
    });
}

fn for_hand(world: &mut World, side: Side, f: impl Fn(&mut VrHand)) {
    let mut q = world.query::<&mut VrHand>();
    for mut h in q.iter_mut(world) {
        if h.side == side {
            f(&mut h);
        }
    }
}
