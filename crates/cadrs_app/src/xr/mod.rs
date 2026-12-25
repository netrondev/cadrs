//! VR: cadrs in a headset, or in a simulated one on the desktop (`--xr-sim`) to try it without.
//!
//! The app's whole interface draws into an image shown in VR as a virtual monitor, so every
//! studio works there as it does on the desktop; the model is drawn in stereo around the user.
//! Each hand's ray points at panels (it is the mouse on them) or at the model (it picks faces);
//! the grips move, turn and scale the stage ([`stage`]). The desktop window shows the spectator's
//! view (what the headset shows), or, simulated, is the headset.
//!
//! Everything in the room (panels, hands, rays) is a child of the stage root, in metres; the model
//! stays where it is in millimetres, and the root's transform says where the room is in it.

pub mod arrow;
pub mod board;
pub mod comfort;
pub mod feel;
mod fits;
pub mod input;
pub mod intro;
pub mod jog;
pub mod keyboard;
pub mod keypad;
pub mod lines;
#[cfg(feature = "xr")]
pub mod openxr;
pub mod panel;
pub mod picker;
mod plane_names;
pub mod presence;
pub mod scrub;
pub mod shelf;
pub mod sim;
pub mod sketch_ray;
pub mod stage;
pub mod steady;
pub mod tools;
pub mod wrist;

use bevy::asset::RenderAssetUsages;
use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use cadrs_ui::RenderSurface;

pub use stage::Stage;

/// The render layer only the headset's eyes and the spectator see: panels, hands, rays.
pub const VR_LAYER: usize = 12;
/// What the eyes see in the room over everything, and the desktop's view doesn't (it has its
/// own): what a hand must find though a part is in front of it.
pub const VR_OVERLAY_LAYER: usize = 17;

/// The virtual monitor's width (m): about a 27" screen's.
pub const MONITOR_WIDTH: f32 = 0.9;
/// How far in front of the eyes the monitor is put (m): arm's length, as a desk's screen.
pub const MONITOR_DISTANCE: f32 = 0.75;
/// How far below the eyes its centre is (m): eyes rest a little below level, and the model on
/// the table hides no more than its lower edge.
pub const MONITOR_DROP: f32 = 0.06;
/// A seated head's height above the floor (m), until the headset says where it is.
pub const SEATED_EYES: f32 = 1.2;
/// The spectator's vertical field of view (degrees), about a headset's.
pub const SPECTATOR_FOV_DEG: f32 = 75.0;
/// The spectator's near plane (m, in the room): closer than a hand held to the face.
pub const SPECTATOR_NEAR: f32 = 0.05;
/// Cameras drawn after the interface's (whose image the monitor shows): eyes, then spectator.
pub const EYE_ORDER: isize = 10;
pub const SPECTATOR_ORDER: isize = 20;

/// Whether and how the app is in VR (chosen at launch: OpenXR makes the GPU device).
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum VrMode {
    #[default]
    Off,
    /// No headset: the window is the headset, the mouse the right hand (`--xr-sim`).
    Simulated,
    /// A headset through OpenXR (`--xr`).
    Headset,
}

impl VrMode {
    pub fn on(self) -> bool {
        self != VrMode::Off
    }
}

/// True while the app is in VR.
pub fn vr_on(mode: Option<Res<VrMode>>) -> bool {
    mode.is_some_and(|m| m.on())
}

/// The images VR draws: the interface (the monitor's), and what the spectator's camera draws to
/// (the window, or the harness's image headless).
#[derive(Resource, Clone)]
pub struct VrSurfaces {
    pub monitor: Handle<Image>,
    pub size: UVec2,
    pub spectator: RenderTarget,
}

/// Where the room is in the model's world, and whether it was placed for the model yet.
#[derive(Resource, Default, Clone, Copy, Debug)]
pub struct VrStage {
    pub stage: Stage,
    pub placed: bool,
    /// Placed standing at life size, not on the table.
    pub life: bool,
    /// How the model was last put on the table.
    pub table: Option<OnTable>,
}

/// A model put on the table: it is kept there as it grows and shrinks, until a hand moves it
/// ([`keep_on_table`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnTable {
    /// The stage that shows it there.
    pub stage: Stage,
    /// The head the table was put in front of.
    pub seat: Transform,
    /// How far the model has been turned on it (radians, as [`Stage::turned`]).
    pub turn: f32,
    /// It lies on what is its top, the underside up.
    pub over: bool,
}

impl VrStage {
    /// The model is on the table as it was put there: no hand has moved it.
    fn untouched(&self) -> Option<OnTable> {
        self.table.filter(|t| !self.life && t.stage == self.stage)
    }

    /// Turns the model on the table about its middle (`pivot`, stage m).
    pub(super) fn turn_model(&mut self, angle: f32, pivot: Vec3) {
        let on = self.untouched();
        self.stage = self.stage.turned(angle, pivot);
        if let Some(t) = on {
            self.table = Some(OnTable {
                stage: self.stage,
                turn: t.turn + angle,
                ..t
            });
        }
    }
}

/// The stage root: the room's frame (`XrTrackingRoot` with a headset).
#[derive(Component)]
pub struct VrRoot;

/// The head (stage-local): the spectator's camera, which follows the left eye in a headset.
#[derive(Component)]
pub struct VrHead;

/// The virtual monitor.
#[derive(Component)]
pub struct VrMonitor;

/// A flat panel in the room showing an image the interface (or a part of it) draws into; rays
/// point at it as the mouse.
#[derive(Component, Clone, Debug)]
pub struct VrPanel {
    pub image: Handle<Image>,
    /// The part of the image it shows (px).
    pub shows: Rect,
    /// The panel's size (m).
    pub size: Vec2,
}

impl VrPanel {
    /// One that shows all of `image`, `pixels` large, `width` m across.
    pub fn whole(image: Handle<Image>, pixels: UVec2, width: f32) -> VrPanel {
        let px = pixels.as_vec2().max(Vec2::ONE);
        VrPanel {
            image,
            shows: Rect::from_corners(Vec2::ZERO, px),
            size: Vec2::new(width, width * px.y / px.x),
        }
    }

    /// The pixel of the image at `uv` (0 to 1, from its top left) of the panel.
    pub fn pixel(&self, uv: Vec2) -> Vec2 {
        self.shows.min + uv * self.shows.size()
    }
}

/// Where the user works: eyes level, at the place and bearing the room was last set out for
/// (when the model was put down, or recentred). The panels stand about it ([`Station`]) and
/// stay put while the head moves.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Workplace(pub Transform);

impl Default for Workplace {
    fn default() -> Self {
        Workplace(Transform::from_xyz(0.0, SEATED_EYES, 0.0))
    }
}

/// Where a panel stands from the eyes (m); it faces them. `beside` is towards the pointing
/// hand. Put there when it is made and when the room is set out again, so a panel moved by its
/// grip stays where it was put.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub ahead: f32,
    pub beside: f32,
    pub below: f32,
}

impl Station {
    /// Its pose for eyes at `eyes`; `hand`: 1 for one who points with the right hand, -1 with
    /// the left.
    pub fn pose(&self, eyes: &Transform, hand: f32) -> Transform {
        let forward = level_forward(eyes.rotation);
        let right = forward.cross(Vec3::Y);
        let way = forward * self.ahead + right * (self.beside * hand) - Vec3::Y * self.below;
        // (A quad's front is its +Z.)
        Transform::from_translation(eyes.translation + way).looking_to(way, Vec3::Y)
    }
}

/// Sets the size (px) of the text in a button: a panel's is read from further off than a
/// screen's.
pub(crate) fn label_size(world: &mut World, button: Entity, size: f32) {
    let mut stack = vec![button];
    while let Some(e) = stack.pop() {
        if let Some(mut f) = world.get_mut::<TextFont>(e) {
            f.font_size = TextFont::from_font_size(size).font_size;
        }
        if let Some(c) = world.get::<Children>(e) {
            stack.extend(c.iter());
        }
    }
}

/// Sets the panels out about the user.
fn set_out(
    place: Res<Workplace>,
    prefs: Option<Res<crate::preferences_ui::LocalPreferences>>,
    mut panels: Query<(Ref<Station>, &mut Transform)>,
) {
    let hand = match intro::other_of(prefs.as_deref()) {
        input::Side::Left => 1.0,
        input::Side::Right => -1.0,
    };
    let again = place.is_changed() || prefs.is_some_and(|p| p.is_changed());
    for (station, mut t) in &mut panels {
        if again || station.is_changed() {
            *t = station.pose(&place.0, hand);
        }
    }
}

/// A panel with an interface of its own (the number pad, the shelf): the image its camera
/// draws, and the panel that shows it.
pub struct SideInterface {
    pub name: &'static str,
    pub pixels: UVec2,
    /// Its width in the room (m).
    pub width: f32,
    /// The layer its camera draws, which nothing else is on.
    pub layer: usize,
    /// Its camera's order: before the eyes', each its own.
    pub order: isize,
    pub station: Station,
}

impl SideInterface {
    /// How far (m) its inner edge is to the side of the middle: it faces the eyes, so its width
    /// lies square to the way it is off.
    #[cfg(test)]
    fn inner_edge(&self) -> f32 {
        let Station { ahead, beside, .. } = self.station;
        beside.abs() - self.width / 2.0 * ahead / ahead.hypot(beside)
    }

    /// Spawns the camera, the interface's root (named `name`, laid out by `node`) and the
    /// panel (named `name-panel`, hidden); the root and the panel.
    pub fn spawn(&self, world: &mut World, node: Node) -> Option<(Entity, Entity)> {
        let root = world
            .query_filtered::<Entity, With<VrRoot>>()
            .iter(world)
            .next()?;
        let ground = world.resource::<cadrs_ui::Theme>().popover;
        let image = world
            .resource_mut::<Assets<Image>>()
            .add(target_image(self.pixels));
        let camera = world
            .spawn((
                Name::new(format!("{}-camera", self.name)),
                Camera2d,
                RenderTarget::Image(image.clone().into()),
                Camera {
                    order: self.order,
                    clear_color: ClearColorConfig::Custom(ground),
                    ..default()
                },
                RenderLayers::layer(self.layer),
            ))
            .id();
        let ui = world
            .spawn((
                Name::new(self.name),
                keyboard::KeepsFocus,
                bevy::ui::UiTargetCamera(camera),
                node,
            ))
            .id();
        let panel = VrPanel::whole(image.clone(), self.pixels, self.width);
        let mesh = world
            .resource_mut::<Assets<Mesh>>()
            .add(Rectangle::from_size(panel.size));
        let material = world
            .resource_mut::<Assets<StandardMaterial>>()
            .add(side_material(image));
        let panel = world
            .spawn((
                Name::new(format!("{}-panel", self.name)),
                keyboard::SidePanel,
                self.station,
                panel,
                Mesh3d(mesh),
                MeshMaterial3d(material),
                ChildOf(root),
                RenderLayers::layer(VR_LAYER),
                Transform::default(),
                Visibility::Hidden,
            ))
            .id();
        Some((ui, panel))
    }
}

/// The rays, cursors and teleport arc: drawn only for the eyes and the spectator.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct VrGizmos;

/// Sets the app up for VR after the harness made the render surface and before the app's
/// plugins spawn cameras: the interface draws into a new image (the monitor's), and what was
/// the surface (the window, or the harness's image) becomes the spectator's view, which
/// screenshots take.
pub fn prepare(app: &mut App, mode: VrMode) {
    if !mode.on() {
        return;
    }
    ON.store(true, std::sync::atomic::Ordering::Relaxed);
    let surface = app.world().resource::<RenderSurface>().clone();
    let image = target_image(surface.size);
    let monitor = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(RenderSurface {
        target: RenderTarget::Image(monitor.clone().into()),
        ..surface.clone()
    })
    .insert_resource(VrSurfaces {
        monitor,
        size: surface.size,
        spectator: surface.target.clone(),
    })
    .insert_resource(cadrs_ui::ShotTarget(surface.target))
    .insert_resource(mode)
    // The system's file dialog would open on the desktop, out of sight: the in-app picker
    // shows on the monitor.
    .insert_resource(cadrs_ui::file_picker::NativeFileDialogs(false))
    // The mouse is ours: it drives the pointer on the panels ([`input::desk_mouse`]).
    .insert_resource(bevy::picking::input::PointerInputSettings {
        is_touch_enabled: true,
        is_mouse_enabled: false,
    });
}

/// An image cameras draw into and panels show.
pub fn target_image(size: UVec2) -> Image {
    let mut image = Image::new_fill(
        Extent3d {
            width: size.x.max(1),
            height: size.y.max(1),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[255, 255, 255, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING
        | TextureUsages::COPY_SRC
        | TextureUsages::COPY_DST
        | TextureUsages::RENDER_ATTACHMENT;
    image
}

pub struct VrPlugin;

/// The room's making at startup (the root, the monitor, the spectator).
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Setup;

impl Plugin for VrPlugin {
    fn build(&self, app: &mut App) {
        let on = app.world().get_resource::<VrMode>().is_some_and(|m| m.on());
        if on {
            app.init_resource::<SpaceMouseStage>()
                .add_systems(Update, space_mouse.before(input::Systems));
        }
        app.init_resource::<VrMode>()
            .init_resource::<VrStage>()
            .init_resource::<Workplace>()
            .add_systems(Update, set_out.before(input::Systems).run_if(vr_on))
            .init_gizmo_group::<VrGizmos>()
            .add_systems(
                Startup,
                (gizmo_layers, setup).chain().in_set(Setup).run_if(vr_on),
            )
            .add_systems(
                Update,
                (
                    place_for_model,
                    follow_head_until_placed,
                    tell_opened,
                    headset_pixel,
                )
                    .run_if(vr_on),
            )
            .add_systems(
                Update,
                keep_on_table
                    .after(place_for_model)
                    .after(input::Systems)
                    .run_if(vr_on),
            )
            .add_systems(Update, tell_refused.run_if(resource_exists::<VrRefused>))
            .add_systems(
                PostUpdate,
                apply_stage
                    .before(bevy::transform::TransformSystems::Propagate)
                    .run_if(vr_on),
            );
        input::build(app);
        board::build(app);
        arrow::build(app);
        plane_names::build(app);
        feel::build(app);
        keypad::build(app);
        shelf::build(app);
        fits::build(app);
        lines::build(app);
        sim::build(app);
        wrist::build(app);
        keyboard::build(app);
        jog::build(app);
        comfort::build(app);
        scrub::build(app);
        tools::build(app);
        intro::build(app);
        presence::build(app);
        #[cfg(feature = "xr")]
        openxr::build(app);
    }
}

fn gizmo_layers(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<VrGizmos>();
    config.render_layers = RenderLayers::layer(VR_LAYER);
    config.depth_bias = -1.0;
    config.line.width = 3.0;
}

/// The spectator's camera, and the camera's layers every view of the room draws.
pub fn room_layers() -> RenderLayers {
    RenderLayers::from_layers(&[0, VR_LAYER, lines::ROOM_LAYER])
}

/// One of a view's later passes (as `viewport.rs` draws its trio): over an eye or the
/// spectator, into the same target, after it. The occluded pass loads the main pass's depth
/// (what it draws hides behind the parts); the overlay pass draws over everything.
#[derive(Component)]
pub struct EyePass(
    /// The render layer it draws (its own, or the desktop's and the room's together:
    /// [`EyePass::layers`]).
    pub usize,
);

impl EyePass {
    pub fn layers(&self) -> RenderLayers {
        match self.0 {
            crate::viewport::OVERLAY_LAYER => {
                RenderLayers::from_layers(&[self.0, VR_OVERLAY_LAYER])
            }
            l => RenderLayers::layer(l),
        }
    }
}

/// How much nearer an eye's occluded pass draws than its main one: a sketch's filled regions
/// and a preview lie in the very planes of the parts' faces, and which of the two a pixel got
/// was down to rounding (wedges of one through the other). A ten thousandth of the distance is
/// far more than the rounding of 32-bit depths and far less than a pixel (about a thousandth),
/// so nothing shows through anything an eye can see the thickness of.
const OCCLUDED_NEARER: f32 = 1.0001;

/// `projection` for a later pass that draws `k` times as near: its depth is the near plane's
/// distance over the point's, so the near plane is that much farther.
fn nearer(projection: &Projection, k: f32) -> Projection {
    let mut p = projection.clone();
    match &mut p {
        Projection::Perspective(p) => p.near *= k,
        #[cfg(feature = "xr")]
        Projection::Custom(p) => {
            if let Some(p) = p.get_mut::<bevy_mod_xr::camera::XrProjection>() {
                p.near *= k;
            }
        }
        _ => {}
    }
    p
}

/// The two later passes of a view whose main pass is drawn at `order` into `target`.
pub fn eye_passes(target: RenderTarget, projection: Projection, order: isize) -> [impl Bundle; 2] {
    use crate::viewport::{OCCLUDED_LAYER, OVERLAY_LAYER};
    let pass = move |name: &'static str, layer: usize, k: isize, depth, projection| {
        (
            Name::new(name),
            EyePass(layer),
            Camera3d {
                depth_load_op: depth,
                ..default()
            },
            target.clone(),
            Camera {
                order: order + k,
                clear_color: ClearColorConfig::None,
                ..default()
            },
            projection,
            EyePass(layer).layers(),
            Tonemapping::None,
            DebandDither::Disabled,
            Transform::default(),
        )
    };
    [
        pass(
            "vr-occluded-pass",
            OCCLUDED_LAYER,
            1,
            bevy::camera::Camera3dDepthLoadOp::Load,
            nearer(&projection, OCCLUDED_NEARER),
        ),
        pass(
            "vr-overlay-pass",
            OVERLAY_LAYER,
            2,
            bevy::camera::Camera3dDepthLoadOp::Clear(0.0),
            projection.clone(),
        ),
    ]
}

/// The orders a view's three passes take: each view has its own three in a row.
pub const PASSES: isize = 3;

fn setup(
    mut commands: Commands,
    surfaces: Res<VrSurfaces>,
    roots: Query<Entity, With<VrRoot>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let root = match roots.iter().next() {
        Some(r) => r,
        None => commands
            .spawn((
                Name::new("vr-root"),
                VrRoot,
                Transform::default(),
                Visibility::default(),
            ))
            .id(),
    };
    let eyes = Vec3::new(0.0, SEATED_EYES, 0.0);
    let projection = Projection::Perspective(PerspectiveProjection {
        fov: SPECTATOR_FOV_DEG.to_radians(),
        near: SPECTATOR_NEAR,
        // Culling only (the projection is infinite): past anything in the room or model.
        far: f32::MAX.sqrt(),
        ..default()
    });
    let spectator = commands
        .spawn((
            Name::new("vr-spectator"),
            VrHead,
            ChildOf(root),
            Camera3d::default(),
            surfaces.spectator.clone(),
            Camera {
                order: SPECTATOR_ORDER,
                ..default()
            },
            projection.clone(),
            room_layers(),
            lines::draws_batches(),
            Tonemapping::None,
            DebandDither::Disabled,
            Transform::from_translation(eyes),
        ))
        .id();
    for pass in eye_passes(surfaces.spectator.clone(), projection, SPECTATOR_ORDER) {
        commands.spawn((pass, ChildOf(spectator)));
    }
    let panel = VrPanel::whole(surfaces.monitor.clone(), surfaces.size, MONITOR_WIDTH);
    let size = panel.size;
    commands.spawn((
        Name::new("vr-monitor"),
        VrMonitor,
        panel,
        ChildOf(root),
        Mesh3d(meshes.add(Rectangle::from_size(size))),
        MeshMaterial3d(materials.add(panel_material(surfaces.monitor.clone()))),
        RenderLayers::layer(VR_LAYER),
        in_front_of(
            Transform::from_translation(eyes),
            MONITOR_DISTANCE,
            MONITOR_DROP,
        ),
    ));
}

/// How much nearer than it is a side panel is drawn, in steps of a 32-bit depth: 2²³ of them add
/// the depth's own power of two, so four times that draws it at a third of its distance or less.
/// The ground's grid, at the table's height, would else be drawn over the foot of the panels that
/// reach below it, and a plane whose corner comes by the eyes over their words. (Only the
/// controllers stand between them and the eyes, and are drawn as much nearer.)
pub(super) const SIDE_DEPTH_BIAS: f32 = (1u32 << 25) as f32;

/// A panel's look: the image as it is, unlit.
pub fn panel_material(image: Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        base_color_texture: Some(image),
        unlit: true,
        ..default()
    }
}

/// A side panel's look ([`keyboard::SidePanel`]).
pub fn side_material(image: Handle<Image>) -> StandardMaterial {
    StandardMaterial {
        depth_bias: SIDE_DEPTH_BIAS,
        ..panel_material(image)
    }
}

/// A pose `distance` ahead of `head` on the level and `drop` below it, facing back at it.
pub fn in_front_of(head: Transform, distance: f32, drop: f32) -> Transform {
    let forward = level_forward(head.rotation);
    let at = head.translation + forward * distance - Vec3::Y * drop;
    // (A quad's front is its +Z: its −Z, where it "looks", points away from the head.)
    Transform::from_translation(at).looking_to(forward, Vec3::Y)
}

/// Where a rotation looks, on the level (stage Y up); straight ahead (−Z) when it looks up or
/// down.
pub fn level_forward(rotation: Quat) -> Vec3 {
    let f = rotation * Vec3::NEG_Z;
    Vec3::new(f.x, 0.0, f.z)
        .try_normalize()
        .unwrap_or(Vec3::NEG_Z)
}

fn apply_stage(stage: Res<VrStage>, mut roots: Query<&mut Transform, With<VrRoot>>) {
    for mut t in &mut roots {
        let root = stage.stage.root();
        if *t != root {
            *t = root;
        }
    }
}

/// Until the stage is placed for a model, the monitor follows the head (a headset's first
/// frames report where it is).
fn follow_head_until_placed(
    stage: Res<VrStage>,
    heads: Query<&Transform, (With<VrHead>, Changed<Transform>)>,
    mut monitors: Query<&mut Transform, (With<VrMonitor>, Without<VrHead>)>,
    mut place: ResMut<Workplace>,
) {
    if stage.placed {
        return;
    }
    let Some(head) = heads.iter().next() else {
        return;
    };
    for mut m in &mut monitors {
        *m = in_front_of(*head, MONITOR_DISTANCE, MONITOR_DROP);
    }
    place.0 = *head;
}

/// The table a model is put on in front of the user (m above the floor): a desk's height.
pub const TABLE_HEIGHT: f32 = 0.75;

/// Where the table is for eyes at `eyes` (m above the floor): as far below them as a desk is
/// below a seated head, so it is as near the hands seated or standing, on a low chair or a high
/// one; never under the floor.
pub fn table_height(eyes: f32) -> f32 {
    (eyes - (SEATED_EYES - TABLE_HEIGHT)).max(0.0)
}
/// How far in front of the head the table's centre is (m): within reach.
pub const TABLE_REACH: f32 = 0.5;
/// The least and the most (m) a model is across on the table. A smaller one is shown larger
/// than it is, big enough to point at its edges with a hand's ray (a 5 mm fillet on an 80 mm
/// part is 1.6 cm); a larger one smaller, to stand clear of the tool shelf and the number pad on
/// either side of it (their inner edges are some 33 cm from the middle).
pub const TABLE_SIZES: (f32, f32) = (0.32, 0.4);
/// How far in front a model shown life size stands (m): a step or two away.
pub const LIFE_DISTANCE: f32 = 1.5;
/// How far ahead (m) a machine's spindle is put at life size: an arm's length, so a hand can
/// take it.
pub const OPERATOR_REACH: f32 = 0.6;

/// Puts the model on the table in front of the user, once there is one.
fn place_for_model(world: &mut World) {
    if world.resource::<VrStage>().placed {
        return;
    }
    if place(world, false) {
        world.resource_mut::<VrStage>().placed = true;
    }
}

/// Which model was last kept on the table: the tab, and how many edits its document had.
type Kept = Option<(cadrs_core::ElementId, usize)>;
/// How long after an edit (s) an assembly still changes for it: its parts are built meanwhile.
const EDIT_SHOWN: f32 = 1.0;

/// Keeps the model on the table: put there once, it grows, shrinks and moves off the middle as it
/// is built, and is put back when it no longer fits. Not from under a hand: not once it was
/// moved by one, nor while one holds something or a sketch is on the board. Another tab's model
/// is another model, and is placed anew.
fn keep_on_table(
    world: &mut World,
    mut kept: Local<Kept>,
    mut edited: Local<f32>,
    mut built: Local<bool>,
) {
    let Some(now) = world
        .get_resource::<crate::ActiveDocument>()
        .and_then(|d| Some((d.active_element()?.id, d.history.undo_len())))
    else {
        return;
    };
    // (The only shape of an extrude left out, there is no part until it or another is taken: the
    // shapes stay where the hand is. The one put back jumped from under it.)
    let choosing = world.contains_resource::<crate::extrude::ExtrudeSession>();
    let parts = world
        .get_resource::<crate::parts::PartCache>()
        .is_some_and(|c| c.shown_bounds().is_some());
    *built = choosing && (*built || parts);
    let vr = *world.resource::<VrStage>();
    let busy = world.resource::<board::Board>().shown()
        || arrow::pulled_to(world).is_some()
        || (*built && !parts)
        || world
            .query::<&input::VrHand>()
            .iter(world)
            .any(|h| h.buttons.squeeze)
        || world
            .get_resource::<crate::parts::PartCache>()
            .is_none_or(|c| c.rebuilding);
    if !vr.placed || vr.life || busy {
        return;
    }
    let secs = world.resource::<Time>().elapsed_secs();
    if *kept != Some(now) {
        // (Until it is built, there is nothing of the other tab to place.)
        if kept.is_some_and(|(e, _)| e != now.0) && !fit_on_table(world) {
            return;
        }
        *kept = Some(now);
        *edited = secs;
    }
    let Some(on) = vr.untouched() else { return };
    // A machine or a mate moves its parts without changing the model: only an edit counts there.
    let studio = world.get_resource::<crate::viewport::ActiveKind>()
        == Some(&crate::viewport::ActiveKind::PartStudio);
    if !studio && secs - *edited > EDIT_SHOWN {
        return;
    }
    let Some(shown) = shown_box(world) else {
        return;
    };
    if !fits_table(&on, shown) {
        put_on_table(world, on.seat, on.turn, on.over);
    }
}

/// Puts the model in front of the user's place, where the board and the panels are: they may be
/// looking aside, at the button that asked for it.
pub fn fit_on_table(world: &mut World) -> bool {
    let seat = world.resource::<Workplace>().0;
    put_on_table(world, seat, 0.0, false)
}

/// How large the shown model looks (m, its largest extent), how far its middle is (m, level)
/// from the table's before the user's place, and how far it was turned on it (radians).
pub fn on_the_table(world: &World) -> Option<(f32, f32, f32)> {
    let (lo, hi) = shown_box(world)?;
    let vr = world.resource::<VrStage>();
    let aside = vr.stage.to_stage((lo + hi) / 2.0) - table_top(&world.resource::<Workplace>().0);
    Some((
        (hi - lo).max_element() / vr.stage.scale,
        Vec2::new(aside.x, aside.z).length(),
        vr.table.map_or(0.0, |t| t.turn),
    ))
}

/// The middle of the table's top (stage m) for a head at `seat`.
fn table_top(seat: &Transform) -> Vec3 {
    let floor = Vec3::new(seat.translation.x, 0.0, seat.translation.z);
    floor + level_forward(seat.rotation) * TABLE_REACH + Vec3::Y * table_height(seat.translation.y)
}

/// The stage that shows the box `lo` to `hi` (mm) on the table in front of `seat`, its front
/// (−Y, as the Front view shows it) to the user but for `turn`, or turned `over`.
fn on_table((lo, hi): (Vec3, Vec3), seat: Transform, turn: f32, over: bool) -> OnTable {
    let size = (hi - lo).max_element();
    let scale = stage::table_scale(size, TABLE_SIZES);
    // The box sits on the table: its middle half its height above.
    let at = table_top(&seat) + Vec3::Y * ((hi.z - lo.z) / 2.0 / scale);
    let yaw = facing_yaw(level_forward(seat.rotation));
    let stage = Stage::fit((lo + hi) / 2.0, size, at, TABLE_SIZES, yaw);
    let stage = if over {
        stage.turned_over(across(&seat), at)
    } else {
        stage
    };
    OnTable {
        stage: stage.turned(turn, at),
        seat,
        turn,
        over,
    }
}

/// The level line from side to side for a head at `seat`.
fn across(seat: &Transform) -> Vec3 {
    level_forward(seat.rotation).cross(Vec3::Y)
}

/// Turns the model over, where it is: its underside comes up, or its top again.
pub fn turn_over(world: &mut World) {
    let vr = *world.resource::<VrStage>();
    if let Some(on) = vr.untouched() {
        put_on_table(world, on.seat, on.turn, !on.over);
        return;
    }
    if let Some((lo, hi)) = shown_box(world) {
        let pivot = vr.stage.to_stage((lo + hi) / 2.0);
        let across = across(&world.resource::<Workplace>().0);
        put_stage(world, vr.stage.turned_over(across, pivot), vr.life);
    }
}

/// Whether the box `lo` to `hi` (mm), on the table as `on`, is still well shown there: on it,
/// not over its edges (however it is turned) or under it, and as large as it would be put there.
fn fits_table(on: &OnTable, (lo, hi): (Vec3, Vec3)) -> bool {
    let (stage, top) = (on.stage, table_top(&on.seat));
    let size = (hi - lo) / stage.scale;
    let middle = stage.to_stage((lo + hi) / 2.0) - top;
    let aside = Vec2::new(middle.x, middle.z).length() + size.x.max(size.y) / 2.0;
    let (below, above) = (middle.y - size.z / 2.0, middle.y + size.z / 2.0);
    let least = (hi - lo).max_element() / stage::table_scale((hi - lo).max_element(), TABLE_SIZES);
    // (What rounding leaves of a box just put there.)
    let slack = TABLE_SIZES.1 * 1e-3;
    aside <= TABLE_SIZES.1 / 2.0 + slack
        && below >= -slack
        && above <= TABLE_SIZES.1 + slack
        && size.max_element() >= least.min(TABLE_SIZES.0) - slack
}

fn put_on_table(world: &mut World, seat: Transform, turn: f32, over: bool) -> bool {
    let Some(shown) = shown_box(world) else {
        return false;
    };
    let on = on_table(shown, seat, turn, over);
    put_stage(world, on.stage, false);
    world.resource_mut::<VrStage>().table = Some(on);
    true
}

/// The room is where `stage` says, now or once the board is down.
fn put_stage(world: &mut World, stage: Stage, life: bool) {
    let boarded = world.resource_mut::<board::Board>().put(stage);
    let mut vr = world.resource_mut::<VrStage>();
    if !boarded {
        vr.stage = stage;
    }
    vr.life = life;
}

/// The head's pose in the room.
pub fn head(world: &mut World) -> Transform {
    let mut q = world.query_filtered::<&Transform, With<VrHead>>();
    q.iter(world)
        .next()
        .copied()
        .unwrap_or(Transform::from_xyz(0.0, SEATED_EYES, 0.0))
}

/// Places the stage so the shown model is in front of the user: on the table (larger models
/// made smaller to fit), or `life` size standing ahead. False when there is nothing shown.
pub fn place(world: &mut World, life: bool) -> bool {
    let head = head(world);
    if !life {
        return put_on_table(world, head, 0.0, false);
    }
    let Some((lo, hi)) = shown_box(world) else {
        return false;
    };
    let forward = level_forward(head.rotation);
    // The stage turned so the model's front (−Y, as the Front view shows it) faces the user.
    let yaw = facing_yaw(forward);
    let floor = Vec3::new(head.translation.x, 0.0, head.translation.z);
    let stage = match machine_tool_at_home(world) {
        // A machine: on the floor, its spindle at home an arm's length ahead, in reach of the
        // grip that jogs it (`jog`).
        Some(tool) => Stage::life_size(
            Vec3::new(tool.x, tool.y, lo.z),
            floor + forward * OPERATOR_REACH,
            yaw,
        ),
        None => {
            let base = Vec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, lo.z);
            Stage::life_size(base, floor + forward * LIFE_DISTANCE, yaw)
        }
    };
    put_stage(world, stage, true);
    true
}

/// The box (world mm) round what the open tab shows in 3D: its parts, else its sketches and
/// the default planes, so that a new document is on the table to begin on. `None` when the tab
/// has no 3D view or its parts are still being built.
fn shown_box(world: &World) -> Option<(Vec3, Vec3)> {
    use crate::viewport::{ActiveKind, PLANE_HALF};
    let v = |p: [f64; 3]| Vec3::from_array(p.map(|x| x as f32));
    let cache = world.get_resource::<crate::parts::PartCache>()?;
    let shapes = |(lo, hi): (Vec3, Vec3)| {
        cache
            .regions
            .iter()
            .flat_map(|r| {
                r.regions
                    .iter()
                    .flat_map(|g| &g.outer)
                    .map(|p| v(r.frame.to_world(*p)))
            })
            .fold((lo, hi), |(lo, hi), w| (lo.min(w), hi.max(w)))
    };
    if let Some((lo, hi)) = cache.shown_bounds() {
        let part = (v(lo), v(hi));
        // While shapes are chosen to be extruded or turned, those left out are still there to be
        // taken: leaving one out doesn't bring the rest closer, and it out of reach.
        let choosing = world.contains_resource::<crate::extrude::ExtrudeSession>();
        return Some(if choosing { shapes(part) } else { part });
    }
    let empty = *world.get_resource::<ActiveKind>()? == ActiveKind::PartStudio && !cache.rebuilding;
    if !empty {
        return None;
    }
    Some(shapes((Vec3::splat(-PLANE_HALF), Vec3::splat(PLANE_HALF))))
}

/// Where the active assembly's machine has its tool mount (the spindle's nose) at home, if
/// the tab is a working machine.
pub fn machine_tool_at_home(world: &World) -> Option<Vec3> {
    let element = world
        .get_resource::<crate::ActiveDocument>()
        .and_then(|d| {
            let e = d.active_element()?;
            e.assembly_model()?.machine.as_ref()?;
            Some(e.id)
        })?;
    let mut draft = crate::mcp_machine::machine_draft(world, element).ok()?;
    draft.go_home();
    let (tool, _) = draft.resolved.as_ref()?.mounts(&draft.values());
    Some(Vec3::from_array(tool?.origin.map(|x| x as f32)))
}

/// How large a pixel of a camera is per unit away from it (the tangent of the angle it
/// subtends), from its projection and its height in pixels: a frustum `tan(up) − tan(down)`
/// tall over that many pixels, and `clip_from_view`'s second diagonal entry is
/// `2 / (tan(up) − tan(down))`, symmetric or not (an OpenXR eye's is not).
pub fn pixel_per_distance(clip_from_view: Mat4, height: f32) -> Option<f32> {
    let m11 = clip_from_view.y_axis.y;
    (m11 > 0.0 && height > 0.0).then(|| 2.0 / (m11 * height))
}

/// The overlays drawn a number of pixels large (arrows, triads, connector glyphs: see
/// `ViewState::px_at`) are sized for the eyes: the viewer's camera (the first eye in a
/// headset, the spectator simulated) and where the head is in the model.
fn headset_pixel(
    mode: Res<VrMode>,
    stage: Res<VrStage>,
    heads: Query<&Transform, With<VrHead>>,
    cameras: Query<&Camera>,
) {
    let order = if *mode == VrMode::Headset {
        EYE_ORDER
    } else {
        SPECTATOR_ORDER
    };
    let viewer = cameras.iter().find(|c| c.order == order);
    let per = viewer.and_then(|c| {
        let height = c.physical_viewport_size()?.y as f32;
        pixel_per_distance(c.clip_from_view(), height)
    });
    let eye = heads
        .iter()
        .next()
        .map(|h| stage.stage.to_world(h.translation));
    crate::camera::set_headset_pixel(eye.zip(per));
}

/// Puts the monitor back in front of the head (and the model, if `model`): at the eyes' height
/// as they are, seated or standing.
pub fn recenter(world: &mut World, model: bool) {
    let head = head(world);
    let mut q = world.query_filtered::<&mut Transform, With<VrMonitor>>();
    for mut m in q.iter_mut(world) {
        *m = in_front_of(head, MONITOR_DISTANCE, MONITOR_DROP);
    }
    world.resource_mut::<Workplace>().0 = head;
    if model {
        let life = world.resource::<VrStage>().life;
        place(world, life);
    }
}

/// Why `--xr` ran on the desktop (no headset, or a build without VR): told once, as a toast.
#[derive(Resource, Clone, Debug)]
pub struct VrRefused(pub String);

/// Links opened while in VR (they open in the desktop's browser), for a toast. Filled by
/// [`crate::open_url`] from wherever it is called, which has no world.
static OPENED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
/// VR is on in this process ([`prepare`]).
static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether this process is in VR, where there is no world to ask.
pub fn on() -> bool {
    ON.load(std::sync::atomic::Ordering::Relaxed)
}

/// Notes, in VR, that `url` was opened on the desktop.
pub fn opened_on_desktop(url: &str) {
    if on()
        && let Ok(mut o) = OPENED.lock()
    {
        o.push(url.to_string());
    }
}

/// The links opened on the desktop, as toasts on the monitor (and so on the wrist).
fn tell_opened(world: &mut World) {
    let opened: Vec<String> = match OPENED.lock() {
        Ok(mut o) if !o.is_empty() => o.drain(..).collect(),
        _ => return,
    };
    let theme = world.resource::<cadrs_ui::Theme>().clone();
    let mut c = world.commands();
    for url in opened {
        cadrs_ui::toast::show_notification(
            &mut c,
            &theme,
            cadrs_ui::toast::Notification::info(cadrs_ui::i18n::tr_with(
                "vr-opened-on-desktop",
                &[("url", url.as_str())],
            ))
            .seconds(6.0),
        );
    }
}

fn tell_refused(world: &mut World) {
    let Some(VrRefused(why)) = world.remove_resource::<VrRefused>() else {
        return;
    };
    let theme = world.resource::<cadrs_ui::Theme>().clone();
    let mut c = world.commands();
    cadrs_ui::toast::show_notification(
        &mut c,
        &theme,
        cadrs_ui::toast::Notification::warning(why)
            .seconds(8.0)
            .name("vr-refused-toast"),
    );
}

/// Saves the document, and starts cadrs again in VR (`into`) or out of it, in the same document
/// (the one modified last) and the same store; this one then closes. OpenXR makes the GPU
/// device at launch, so changing over needs a new process.
pub fn relaunch(world: &mut World, into: bool) {
    crate::thumbnail::then(world, move |world| {
        let mut args = vec!["--quick-start".to_string()];
        if let Some(store) = world.get_resource::<crate::DocumentStore>() {
            let root = store.0.root().to_path_buf();
            if cadrs_core::Store::default_root().as_deref() != Some(root.as_path()) {
                args.push("--data-dir".into());
                args.push(root.display().to_string());
            }
        }
        if into {
            // A build without OpenXR tries VR in the simulator.
            args.push(
                if cfg!(feature = "xr") {
                    "--xr"
                } else {
                    "--xr-sim"
                }
                .into(),
            );
        }
        let started = std::env::current_exe()
            .and_then(|exe| std::process::Command::new(exe).args(&args).spawn());
        match started {
            Ok(_) => {
                world.write_message(AppExit::Success);
            }
            Err(e) => {
                let why = cadrs_ui::i18n::tr_with("vr-relaunch-failed", &[("why", &e.to_string())]);
                world.insert_resource(VrRefused(why));
            }
        }
    });
}

/// The SpaceMouse's motion while in VR (only then is this resource there): the desk's way of
/// moving the model. Pushing the cap moves the model with it (right, toward you, down),
/// twisting it turns the model about its middle, tilting it toward you makes it larger.
#[derive(Resource, Default, Debug)]
pub struct SpaceMouseStage {
    /// Axes (−1..1) times seconds, summed since last applied.
    moved: [f32; 6],
}

impl SpaceMouseStage {
    pub fn push(&mut self, axes: [f32; 6], dt: f32) {
        for (m, a) in self.moved.iter_mut().zip(axes) {
            *m += a * dt;
        }
    }
}

/// How fast the cap all the way over moves the model (m/s), turns it (rad/s) and scales it
/// (e-fold a second): a table-top model crosses the table in a second or two.
pub const CAP_METRES_PER_SEC: f32 = 0.5;
pub const CAP_TURN_PER_SEC: f32 = 1.0;
pub const CAP_ZOOM_PER_SEC: f32 = 1.0;

fn space_mouse(world: &mut World) {
    let moved = std::mem::take(&mut world.resource_mut::<SpaceMouseStage>().moved);
    if moved.iter().all(|m| *m == 0.0) {
        return;
    }
    let head = head(world);
    let centre = model_centre(world);
    let s = world.resource::<VrStage>().stage;
    world.resource_mut::<VrStage>().stage = cap_moved(s, &head, moved, centre);
}

/// The stage after the cap moved by `moved` (axes × seconds) for a user at `head`, turning and
/// scaling about the model's middle `centre` (world mm), or the head without a model.
pub fn cap_moved(mut s: Stage, head: &Transform, moved: [f32; 6], centre: Option<Vec3>) -> Stage {
    let [tx, ty, tz, rx, _ry, rz] = moved;
    let forward = level_forward(head.rotation);
    let right = forward.cross(Vec3::Y);
    // The model moves by `d` in the room (right, toward the user, down): the stage the other way.
    let d = (right * tx - forward * ty - Vec3::Y * tz) * CAP_METRES_PER_SEC;
    s.anchor -= s.rotation() * (s.scale * d);
    // Turned about the model's middle as on the desktop: the model turns by −rz, the view +rz.
    let pivot = centre.map_or(head.translation, |c| s.to_stage(c));
    s = s.turned(rz * CAP_TURN_PER_SEC, pivot);
    s.zoomed((rx * CAP_ZOOM_PER_SEC).exp(), pivot)
}

/// The stage's yaw that shows the model's front (its −Y side, the Front view's) to a user
/// looking along `forward` (level, in the room).
pub fn facing_yaw(forward: Vec3) -> f32 {
    forward.x.atan2(-forward.z)
}

/// The middle of the shown model's box (world mm).
pub fn model_centre(world: &World) -> Option<Vec3> {
    let (lo, hi) = shown_box(world)?;
    Some((lo + hi) / 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing else is drawn on a panel's image: each interface has a layer and an order of its
    /// own. (The depth beside the arrow had the sketch's lines across it.)
    #[test]
    fn each_interface_has_a_layer_of_its_own() {
        let names = plane_names::TAGS.map(|(.., t)| (t.layer, t.order));
        let panels = [keypad::PAD, shelf::SHELF, arrow::READOUT].map(|p| (p.layer, p.order));
        let own: Vec<(usize, isize)> = names.into_iter().chain(panels).collect();
        let mut layers = vec![
            VR_LAYER,
            VR_OVERLAY_LAYER,
            lines::DESK_LAYER,
            lines::ROOM_LAYER,
            wrist::WRIST_LAYER,
            keyboard::KEYBOARD_LAYER,
        ];
        layers.extend(own.iter().map(|o| o.0));
        let all = layers.len();
        layers.sort_unstable();
        layers.dedup();
        assert_eq!(layers.len(), all);
        let mut orders: Vec<isize> = own.iter().map(|o| o.1).collect();
        orders.sort_unstable();
        orders.dedup();
        assert_eq!(orders.len(), own.len());
    }

    /// A box just put on the table fits it, whatever its size and place and however the user has
    /// turned it; and one that grew off it, or is a speck there, doesn't.
    #[test]
    fn a_model_is_kept_on_the_table_until_it_outgrows_it() {
        let seat = Transform::from_xyz(0.2, 1.1, -0.4).with_rotation(Quat::from_rotation_y(0.6));
        let boxes = [
            (Vec3::splat(-50.0), Vec3::splat(50.0)),
            (Vec3::ZERO, Vec3::new(150.0, 80.0, 10.0)),
            (
                Vec3::new(-200.0, -125.0, -100.0),
                Vec3::new(200.0, 125.0, 0.0),
            ),
            (Vec3::new(900.0, 0.0, 30.0), Vec3::new(906.0, 4.0, 33.0)),
            (Vec3::splat(3.0), Vec3::splat(3.01)),
            (Vec3::ZERO, Vec3::new(4000.0, 1800.0, 9000.0)),
        ];
        for (lo, hi) in boxes {
            for (turn, over) in [
                (0.0, false),
                (0.8, false),
                (2.5, false),
                (0.0, true),
                (0.8, true),
            ] {
                let on = on_table((lo, hi), seat, turn, over);
                assert!(fits_table(&on, (lo, hi)), "{lo} {hi} turned {turn}");
                // Its foot is on the table's top, in the middle: its top, when it is turned over.
                let z = if over { hi.z } else { lo.z };
                let foot = on.stage.to_stage(((lo + hi) / 2.0).with_z(z));
                assert!(foot.distance(table_top(&seat)) < 1e-3, "{foot}");
                // Twice as long, one end where it was, it is over the edge.
                let long = lo + (hi - lo) * Vec3::new(2.0, 1.0, 1.0);
                // (A speck is as large as it can be shown, and there is room for two.)
                let size = hi - lo;
                let fills =
                    size.max_element() == size.x && size.x / on.stage.scale > TABLE_SIZES.0 * 0.99;
                assert!(!fills || !fits_table(&on, (lo, long)));
            }
        }
        // A new document's planes, then a plate drawn from the origin, or a small part.
        let new = on_table(boxes[0], seat, 0.0, false);
        for other in [boxes[1], boxes[2], (Vec3::ZERO, Vec3::new(6.0, 4.0, 3.0))] {
            assert!(!fits_table(&new, other), "{other:?}");
        }
    }

    /// The model on the table is clear of the panels on either side of it.
    #[test]
    fn the_table_is_clear_of_the_panels() {
        let inner = shelf::inner_edge().min(keypad::inner_edge());
        assert!(TABLE_SIZES.1 / 2.0 < inner, "{inner}");
    }

    /// The thumbstick turns the model about its middle, and it is still kept on the table; made
    /// larger by it, the point aimed at stays put, and it is left as the user has it.
    #[test]
    fn the_stick_turns_and_zooms_the_model_on_the_table() {
        let seat = Transform::from_xyz(0.0, 1.2, 0.0);
        let (lo, hi) = (Vec3::ZERO, Vec3::new(150.0, 80.0, 10.0));
        let model = ((lo + hi) / 2.0, 150.0);
        let on = on_table((lo, hi), seat, 0.0, false);
        let mut vr = VrStage {
            stage: on.stage,
            placed: true,
            life: false,
            table: Some(on),
        };
        let front = Vec3::new(75.0, 0.0, 5.0);
        let (middle, was) = (on.stage.to_stage(model.0), on.stage.to_stage(front));
        input::table_stick(&mut vr, Vec2::X, 0.1, None, model);
        assert!(vr.stage.to_stage(model.0).distance(middle) < 1e-4);
        assert!(
            vr.stage.to_stage(front).x > was.x,
            "the near side goes with the thumb"
        );
        assert!(vr.untouched().is_some_and(|t| t.turn != 0.0));
        let at = vr.stage.to_stage(hi);
        let scale = vr.stage.scale;
        input::table_stick(&mut vr, Vec2::Y, 0.1, Some(hi), model);
        assert!(vr.stage.scale < scale && vr.stage.to_stage(hi).distance(at) < 1e-4);
        assert!(vr.untouched().is_none());
        // Pulled back for long, it stays large enough to find.
        for _ in 0..1000 {
            input::table_stick(&mut vr, Vec2::NEG_Y, 0.1, None, model);
        }
        assert!(150.0 / vr.stage.scale >= input::STICK_LEAST);
    }

    #[test]
    fn the_monitor_faces_the_head() {
        let head =
            Transform::from_xyz(0.2, 1.3, 0.1).looking_to(Vec3::new(1.0, -0.3, -1.0), Vec3::Y);
        let m = in_front_of(head, 0.8, 0.1);
        // Level with the head's gaze, `distance` away on the floor plane, `drop` lower.
        let flat = Vec3::new(m.translation.x - 0.2, 0.0, m.translation.z - 0.1);
        assert!((flat.length() - 0.8).abs() < 1e-5);
        assert!((m.translation.y - 1.2).abs() < 1e-5);
        // Its front (+Z of the quad) points back at the head.
        let front = m.rotation * Vec3::Z;
        assert!(front.dot(-flat.normalize()) > 0.999);
    }

    #[test]
    fn the_model_faces_the_user_whichever_way_they_look() {
        for angle in [0.0f32, 0.8, 2.0, -2.5] {
            let forward = Quat::from_rotation_y(angle) * Vec3::NEG_Z;
            let s = Stage {
                rotation: Stage::level(facing_yaw(forward)),
                ..Stage::default()
            };
            // Looking ahead, the user looks along the world's +Y: at the model's front.
            assert!((s.dir_to_world(forward) - Vec3::Y).length() < 1e-5);
        }
    }

    #[test]
    fn pushing_the_cap_right_moves_the_model_right() {
        let head = Transform::from_xyz(0.0, 1.2, 0.0);
        let s = Stage {
            scale: 4000.0,
            ..Stage::default()
        };
        let model = Vec3::new(100.0, 200.0, 0.0);
        let before = s.to_stage(model);
        let after =
            cap_moved(s, &head, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0], Some(model)).to_stage(model);
        // A second at full deflection: the model half a metre to the user's right (+X).
        assert!((after - before - Vec3::X * CAP_METRES_PER_SEC).length() < 1e-4);
        // Twisting turns it about its own middle: it stays where it is.
        let twisted = cap_moved(s, &head, [0.0, 0.0, 0.0, 0.0, 0.0, 0.5], Some(model));
        assert!((twisted.to_stage(model) - before).length() < 1e-4);
    }

    /// Seated, the table is at a desk's height; standing (or on a higher chair) it rises with
    /// the eyes, the same gap below them.
    #[test]
    fn the_table_keeps_its_gap_below_the_eyes() {
        assert!((table_height(SEATED_EYES) - TABLE_HEIGHT).abs() < 1e-6);
        let standing = 1.7;
        assert!(((standing - table_height(standing)) - (SEATED_EYES - TABLE_HEIGHT)).abs() < 1e-6);
        assert_eq!(table_height(0.1), 0.0);
    }

    /// A 90° view 1000 pixels tall: a pixel is 2·tan 45° / 1000 of the distance; off-centre
    /// (40° up, 10° down) the frustum's height over the pixels just the same.
    #[test]
    fn a_pixel_is_the_frustum_over_the_pixels() {
        // A symmetric frustum's entry: 1 / tan(half the field of view).
        let mut p = Mat4::IDENTITY;
        p.y_axis.y = 1.0 / 45f32.to_radians().tan();
        let k = pixel_per_distance(p, 1000.0).unwrap();
        assert!((k - 2.0 * 45f32.to_radians().tan() / 1000.0).abs() < 1e-7);
        let (up, down) = (40f32.to_radians().tan(), 10f32.to_radians().tan());
        let mut skew = Mat4::IDENTITY;
        skew.y_axis.y = 2.0 / (up + down);
        skew.z_axis.y = (up - down) / (up + down);
        let k = pixel_per_distance(skew, 800.0).unwrap();
        assert!((k - (up + down) / 800.0).abs() < 1e-7);
        assert!(pixel_per_distance(p, 0.0).is_none());
    }

    #[test]
    fn level_forward_ignores_pitch() {
        let r = Quat::from_rotation_x(-0.6);
        assert!((level_forward(r) - Vec3::NEG_Z).length() < 1e-6);
        // Straight down: ahead.
        let down = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
        assert!(level_forward(down).dot(Vec3::NEG_Z) > 0.99);
    }
}
