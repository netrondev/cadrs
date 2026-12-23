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
pub mod feel;
pub mod comfort;
pub mod keypad;
pub mod picker;
pub mod scrub;
pub mod shelf;
pub mod steady;
pub mod sketch_ray;
pub mod input;
pub mod intro;
pub mod jog;
pub mod keyboard;
#[cfg(feature = "xr")]
pub mod openxr;
pub mod panel;
pub mod presence;
pub mod sim;
pub mod stage;
pub mod tools;
pub mod wrist;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::RenderTarget;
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
    /// Spawns the camera, the interface's root (named `name`, laid out by `node`) and the
    /// panel (named `name-panel`, hidden); the root and the panel.
    pub fn spawn(
        &self,
        world: &mut World,
        node: Node,
    ) -> Option<(Entity, Entity)> {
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
                (place_for_model, follow_head_until_placed, tell_opened, headset_pixel)
                    .run_if(vr_on),
            )
            .add_systems(
                Update,
                tell_refused.run_if(resource_exists::<VrRefused>),
            )
            .add_systems(
                PostUpdate,
                apply_stage
                    .before(bevy::transform::TransformSystems::Propagate)
                    .run_if(vr_on),
            );
        input::build(app);
        board::build(app);
        arrow::build(app);
        feel::build(app);
        keypad::build(app);
        shelf::build(app);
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
    RenderLayers::from_layers(&[0, VR_LAYER])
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

/// The two later passes of a view whose main pass is drawn at `order` into `target`.
pub fn eye_passes(target: RenderTarget, projection: Projection, order: isize) -> [impl Bundle; 2] {
    use crate::viewport::{OCCLUDED_LAYER, OVERLAY_LAYER};
    let pass = move |name: &'static str, layer: usize, k: isize, depth| {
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
            projection.clone(),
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
        ),
        pass(
            "vr-overlay-pass",
            OVERLAY_LAYER,
            2,
            bevy::camera::Camera3dDepthLoadOp::Clear(0.0),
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
            .spawn((Name::new("vr-root"), VrRoot, Transform::default(), Visibility::default()))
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
    let spectator = commands.spawn((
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
        crate::part_batches::render::DrawsPartBatches::default(),
        Tonemapping::None,
        DebandDither::Disabled,
        Transform::from_translation(eyes),
    )).id();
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
        in_front_of(Transform::from_translation(eyes), MONITOR_DISTANCE, MONITOR_DROP),
    ));
}

/// How much nearer than it is a side panel is drawn, in steps of a 32-bit depth: 2²³ of them add
/// the depth's own power of two, so twice that draws it at less than half its distance. The
/// ground's grid, at the table's height, would else be drawn over the foot of the panels that
/// reach below it. (Nothing stands between them and the eyes.)
const SIDE_DEPTH_BIAS: f32 = (1u32 << 24) as f32;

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
    Vec3::new(f.x, 0.0, f.z).try_normalize().unwrap_or(Vec3::NEG_Z)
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
/// part is 2 cm); a larger one smaller, to what two arms span.
pub const TABLE_SIZES: (f32, f32) = (0.32, 0.6);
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
    let Some((lo, hi)) = shown_box(world) else {
        return false;
    };
    let head = head(world);
    let forward = level_forward(head.rotation);
    // The stage turned so the model's front (−Y, as the Front view shows it) faces the user.
    let yaw = facing_yaw(forward);
    let floor = Vec3::new(head.translation.x, 0.0, head.translation.z);
    let stage = if life {
        match machine_tool_at_home(world) {
            // A machine: on the floor, its spindle at home an arm's length ahead, in reach of
            // the grip that jogs it (`jog`).
            Some(tool) => Stage::life_size(
                Vec3::new(tool.x, tool.y, lo.z),
                floor + forward * OPERATOR_REACH,
                yaw,
            ),
            None => {
                let base = Vec3::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0, lo.z);
                Stage::life_size(base, floor + forward * LIFE_DISTANCE, yaw)
            }
        }
    } else {
        let centre = (lo + hi) / 2.0;
        let size = (hi - lo).max_element();
        // The model's box sits on the table: its centre half its height above.
        let scale = stage::table_scale(size, TABLE_SIZES);
        let lift = (hi.z - lo.z) / 2.0 / scale;
        let table = table_height(head.translation.y);
        let at = floor + forward * TABLE_REACH + Vec3::Y * (table + lift);
        Stage::fit(centre, size, at, TABLE_SIZES, yaw)
    };
    let boarded = world.resource_mut::<board::Board>().put(stage);
    let mut vr = world.resource_mut::<VrStage>();
    if !boarded {
        vr.stage = stage;
    }
    vr.life = life;
    true
}

/// The box (world mm) round what the open tab shows in 3D: its parts, else its sketches and
/// the default planes, so that a new document is on the table to begin on. `None` when the tab
/// has no 3D view or its parts are still being built.
fn shown_box(world: &World) -> Option<(Vec3, Vec3)> {
    use crate::viewport::{ActiveKind, PLANE_HALF};
    let v = |p: [f64; 3]| Vec3::from_array(p.map(|x| x as f32));
    let cache = world.get_resource::<crate::parts::PartCache>()?;
    if let Some((lo, hi)) = cache.shown_bounds() {
        return Some((v(lo), v(hi)));
    }
    let empty = *world.get_resource::<ActiveKind>()? == ActiveKind::PartStudio && !cache.rebuilding;
    if !empty {
        return None;
    }
    let (mut lo, mut hi) = (Vec3::splat(-PLANE_HALF), Vec3::splat(PLANE_HALF));
    for r in &cache.regions {
        for p in r.regions.iter().flat_map(|g| &g.outer) {
            let w = v(r.frame.to_world(*p));
            (lo, hi) = (lo.min(w), hi.max(w));
        }
    }
    Some((lo, hi))
}

/// Where the active assembly's machine has its tool mount (the spindle's nose) at home, if
/// the tab is a working machine.
pub fn machine_tool_at_home(world: &World) -> Option<Vec3> {
    let element = world.get_resource::<crate::ActiveDocument>().and_then(|d| {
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
    let order = if *mode == VrMode::Headset { EYE_ORDER } else { SPECTATOR_ORDER };
    let viewer = cameras.iter().find(|c| c.order == order);
    let per = viewer.and_then(|c| {
        let height = c.physical_viewport_size()?.y as f32;
        pixel_per_distance(c.clip_from_view(), height)
    });
    let eye = heads.iter().next().map(|h| stage.stage.to_world(h.translation));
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
        cadrs_ui::toast::Notification::warning(why).seconds(8.0).name("vr-refused-toast"),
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
            args.push(if cfg!(feature = "xr") { "--xr" } else { "--xr-sim" }.into());
        }
        let started = std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args(&args).spawn());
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

    #[test]
    fn the_monitor_faces_the_head() {
        let head = Transform::from_xyz(0.2, 1.3, 0.1).looking_to(Vec3::new(1.0, -0.3, -1.0), Vec3::Y);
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
        let after = cap_moved(s, &head, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0], Some(model)).to_stage(model);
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
