//! The hands: what each points at, the mouse pointer on the panels, picking faces on the model,
//! and moving about (grab, two-hand turn and scale, snap turn, teleport). A backend (OpenXR, or
//! the simulator) keeps each [`VrHand`]'s pose (its `Transform`, stage-local, −Z forward) and
//! buttons; everything here works from those.

use bevy::camera::RenderTarget;
use bevy::camera::NormalizedRenderTarget;
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input::ButtonState;
use bevy::picking::pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::window::{CursorMoved, PrimaryWindow};

use super::panel::{ray_quad, Quad};
use super::stage::{snap_turn, Stage};
use super::{vr_on, VrGizmos, VrHead, VrMode, VrPanel, VrRoot, VrStage, VrSurfaces};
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
#[require(Transform, Visibility, Aiming, Stick)]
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
    /// A face of the model, `at` in the world (mm), `dist` along the ray in the room (m);
    /// `desk`: where the desktop view shows it (the monitor and its pixel), when that view sees
    /// this face there too (`super::sketch_ray::Desk::seen`).
    Model {
        at: Vec3,
        part: cadrs_core::PartId,
        face: cadrs_sketch::FaceName,
        dist: f32,
        desk: Option<(Entity, Vec2)>,
    },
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

/// A thumbstick's arming: turned this push already; the teleport target while aiming one.
#[derive(Component, Clone, Copy, Default, Debug)]
pub struct Stick {
    pub turned: bool,
    pub teleport: Option<Vec3>,
}

/// The mouse pointer as the hands (and the desk's mouse) drive it on the panels.
#[derive(Resource, Default)]
pub struct VrPointer {
    /// The hand moving it (the last to click).
    pub hand: Option<Entity>,
    pub at: Option<(NormalizedRenderTarget, Vec2)>,
    pub pressed: bool,
    /// The press was on the model through the desktop view: the pointer holds still till the
    /// trigger is let go, so a hand's tremor clicks rather than drags.
    still: bool,
    scroll: f32,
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
            (aim, point, grab, stick, draw)
                .chain()
                .in_set(Systems)
                .run_if(vr_on),
        )
        .add_systems(Update, buttons.after(Systems).run_if(vr_on))
        .add_systems(Update, desk_mouse.run_if(resource_equals(VrMode::Headset)))
        .add_systems(Last, remember_buttons.run_if(vr_on));
}

/// The ray of a pose in the room: its origin and (unit) direction.
pub fn ray_of(local: &Transform) -> (Vec3, Vec3) {
    (local.translation, (local.rotation * Vec3::NEG_Z).normalize())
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

fn aim(
    mut hands: Query<(&VrHand, &GlobalTransform, &mut Aiming)>,
    panels: Query<(Entity, &VrPanel, &GlobalTransform, &InheritedVisibility)>,
    roots: Query<&GlobalTransform, With<VrRoot>>,
    cache: Option<Res<PartCache>>,
    stage: Res<VrStage>,
    desk: super::sketch_ray::Desk,
) {
    let root = root(&roots);
    let plane = desk.sketch_plane();
    for (hand, g, mut aiming) in &mut hands {
        aiming.0 = if hand.tracked {
            let local = in_room(&root, g);
            let mut a = aim_one(&root, &local, &panels, cache.as_deref(), &stage.stage);
            if let (Aim::Model { at, part, face, desk: d, .. }, Some(cache)) = (&mut a, &cache) {
                *d = desk.seen(cache, *at, *part, *face);
            }
            if let Some(plane) = &plane {
                let (o, d) = ray_of(&local);
                // Only a panel in front hides the plane: the parts don't, as the desktop
                // sketches on a plane through them.
                let near = match a {
                    Aim::Panel { at, .. } => Some(o.distance(at)),
                    _ => None,
                };
                if let Some(s) = plane.aim(&stage.stage, o, d)
                    && let Aim::Sketch { dist, .. } = s
                    && near.is_none_or(|n| dist < n)
                {
                    a = s;
                }
            }
            a
        } else {
            Aim::Nothing
        };
    }
}

fn aim_one(
    root: &GlobalTransform,
    hand: &Transform,
    panels: &Query<(Entity, &VrPanel, &GlobalTransform, &InheritedVisibility)>,
    cache: Option<&PartCache>,
    stage: &Stage,
) -> Aim {
    let (o, d) = ray_of(hand);
    let mut best: Option<(f32, Aim)> = None;
    for (e, panel, g, shown) in panels {
        if !shown.get() {
            continue;
        }
        let q = quad_of(&in_room(root, g), panel);
        if let Some((t, uv)) = ray_quad(o, d, &q)
            && best.is_none_or(|(bt, _)| t < bt)
        {
            let pixel = uv * panel.pixels.as_vec2();
            best = Some((t, Aim::Panel { panel: e, pixel, at: o + d * t }));
        }
    }
    if let Some(cache) = cache {
        let (wo, wd) = (stage.to_world(o), stage.dir_to_world(d));
        if let Some((part, face, t)) = crate::parts::pick_face_on_ray(cache, wo, wd) {
            let dist = t / stage.scale;
            if best.is_none_or(|(bt, _)| dist < bt) {
                let at = wo + wd * t;
                best = Some((dist, Aim::Model { at, part, face, dist, desk: None }));
            }
        }
    }
    best.map_or(Aim::Nothing, |(_, a)| a)
}

/// The pointer target of a panel's image.
pub fn image_target(image: &Handle<Image>) -> Option<NormalizedRenderTarget> {
    RenderTarget::Image(image.clone().into()).normalize(None)
}

/// Where a pointer goes when it is on no panel (nothing is there: hovering ends).
const NOWHERE: Vec2 = Vec2::splat(-1.0);

#[allow(clippy::too_many_arguments)]
pub(super) fn point(
    hands: Query<(Entity, &VrHand, &Aiming)>,
    panels: Query<&VrPanel>,
    mut pointer: ResMut<VrPointer>,
    mut out: MessageWriter<PointerInput>,
    mut picks: MessageWriter<crate::viewport::PickRequest>,
    mut pointed: ResMut<PointedAt>,
    time: Res<Time>,
    tool: Res<super::tools::VrTool>,
    cache: Res<crate::parts::PartCache>,
    view: Res<crate::viewport::ViewportView>,
) {
    // The hand that clicks takes the pointer; the right one has it to begin with.
    for (e, hand, _) in &hands {
        if hand.rose(|b| b.select) || pointer.hand.is_none() && hand.side == Side::Right {
            pointer.hand = Some(e);
        }
    }
    for (_, hand, aiming) in &hands {
        if let Aim::Model { part, face, at, .. } = aiming.0 {
            *pointed = PointedAt {
                hit: Some((part, face, at)),
                secs: time.elapsed_secs_f64(),
            };
            // (The other tools take the trigger on the model: `tools`.) Where the desktop view
            // sees the face, the trigger clicks there (below); where it doesn't, the face is
            // picked as a click on it would pick it, or the corner or edge the ray is beside.
            if hand.rose(|b| b.select)
                && *tool == super::tools::VrTool::Select
                && matches!(aiming.0, Aim::Model { desk: None, .. })
            {
                // A corner, else an edge, of the face near where the ray meets it, within the
                // vertex and edge picks' reach as the eye sees it there (as the desktop prefers
                // them to the face).
                let px = view.view.px_at(at);
                let vertex = crate::parts::VERTEX_PICK_PX * px;
                let edge = crate::parts::EDGE_PICK_PX * px;
                let pick = crate::parts::vertex_of_face_near(&cache, part, &face, at, vertex)
                    .map(|v| Pick::Vertex(part, v))
                    .or_else(|| {
                        crate::parts::edge_of_face_near(&cache, part, &face, at, edge)
                            .map(|e| Pick::Edge(part, e))
                    })
                    .unwrap_or(Pick::Face(part, face));
                picks.write(crate::viewport::PickRequest(Some(pick)));
            }
        }
    }
    let Some((_, hand, aiming)) = pointer.hand.and_then(|e| hands.get(e).ok()) else {
        return;
    };
    let select = *tool == super::tools::VrTool::Select;
    let on = match aiming.0 {
        Aim::Panel { panel, pixel, .. }
        | Aim::Sketch { panel, pixel, .. }
        | Aim::Model { desk: Some((panel, pixel)), .. }
            if select || !matches!(aiming.0, Aim::Model { .. }) => panels
            .get(panel)
            .ok()
            .and_then(|p| image_target(&p.image))
            .map(|t| (t, pixel)),
        _ => None,
    };
    let mut send = |at: &(NormalizedRenderTarget, Vec2), action| {
        out.write(PointerInput::new(
            PointerId::Mouse,
            Location {
                target: at.0.clone(),
                position: at.1,
            },
            action,
        ));
    };
    match (&on, pointer.at.clone()) {
        _ if pointer.pressed && pointer.still => {}
        (Some(now), before) if before.as_ref() != Some(now) => {
            let delta = before.map_or(Vec2::ZERO, |b| now.1 - b.1);
            send(now, PointerAction::Move { delta });
            pointer.at = Some(now.clone());
        }
        // Off the panels: the pointer leaves (unless a drag holds it).
        (None, Some(before)) if !pointer.pressed && before.1 != NOWHERE => {
            let away = (before.0.clone(), NOWHERE);
            send(&away, PointerAction::Move { delta: Vec2::ZERO });
            pointer.at = Some(away);
        }
        _ => {}
    }
    if hand.rose(|b| b.select)
        && let Some(now) = &on
    {
        send(now, PointerAction::Press(PointerButton::Primary));
        pointer.pressed = true;
        pointer.still = matches!(aiming.0, Aim::Model { .. });
    }
    if hand.fell(|b| b.select) && pointer.pressed {
        if let Some(at) = pointer.at.clone() {
            send(&at, PointerAction::Release(PointerButton::Primary));
        }
        pointer.pressed = false;
        pointer.still = false;
    }
    // The stick scrolls the panel pointed at.
    if let Some(now) = &on
        && hand.stick.y.abs() > STICK_OFF
    {
        pointer.scroll += hand.stick.y * SCROLL_LINES_PER_SEC * time.delta_secs();
        let lines = pointer.scroll.trunc();
        if lines != 0.0 {
            pointer.scroll -= lines;
            send(
                now,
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
            held.panels.push((e, panel, Transform::from_matrix(offset.into())));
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
        .filter(|(e, h, ..)| h.tracked && h.buttons.squeeze && !held.panels.iter().any(|p| p.0 == *e))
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

/// The stick, on a hand not pointing at a panel: left or right turns, forward aims a teleport
/// that happens when it is let go.
fn stick(
    mut hands: Query<(&VrHand, &Transform, &Aiming, &mut Stick)>,
    heads: Query<&Transform, (With<VrHead>, Without<VrHand>)>,
    mut stage: ResMut<VrStage>,
) {
    let head = heads.iter().next().copied().unwrap_or_default();
    for (hand, pose, aiming, mut s) in &mut hands {
        if matches!(aiming.0, Aim::Panel { .. }) {
            s.teleport = None;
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
    hands: Query<(&VrHand, &GlobalTransform, &Aiming, &Stick)>,
    roots: Query<&GlobalTransform, With<VrRoot>>,
    stage: Res<VrStage>,
    mode: Res<VrMode>,
    mut gizmos: Gizmos<VrGizmos>,
) {
    let root = root(&roots);
    let scale = stage.stage.scale;
    for (hand, g, aiming, s) in &hands {
        if !hand.tracked {
            continue;
        }
        let o = g.translation();
        let d = g.forward().as_vec3();
        let (end, hit) = match aiming.0 {
            Aim::Panel { at, .. } => (root.transform_point(at), true),
            Aim::Model { at, .. } | Aim::Sketch { at, .. } => (at, true),
            Aim::Nothing => (o + d * RAY_LENGTH * scale, false),
        };
        let colour = if hand.buttons.select {
            Color::srgb(0.3, 0.7, 1.0)
        } else {
            Color::srgba(1.0, 1.0, 1.0, 0.8)
        };
        // Simulated, the ray starts at the eye: only its dot shows.
        if *mode == VrMode::Headset {
            gizmos.line(o, end, colour);
        }
        if hit {
            gizmos.sphere(Isometry3d::from_translation(end), CURSOR_RADIUS * scale, colour);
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
                let life = world.resource::<VrStage>().stage.scale > super::stage::LIFE_SIZE;
                super::place(world, life);
            }
            Do::Recenter => super::recenter(world, false),
            Do::Keyboard => {
                let mut q = world.query_filtered::<&InheritedVisibility, With<super::keyboard::KeyboardPanel>>();
                let shown = q.iter(world).any(|v| v.get());
                world.resource_mut::<super::keyboard::KeyboardShown>().by_hand = Some(!shown);
            }
            Do::Undo => world.resource_mut::<super::keyboard::VrKeys>().chord("Ctrl+Z"),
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
        pointer.hand = None;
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

    #[test]
    fn a_teleport_lands_on_the_ground_ahead() {
        let stage = Stage::default();
        // A hand 1 m up pointing 45° down, forward (−Z on the stage, +Y in the world).
        let hand = Transform::from_xyz(0.0, 1.0, 0.0)
            .looking_to(Vec3::new(0.0, -1.0, -1.0), Vec3::Y);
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
