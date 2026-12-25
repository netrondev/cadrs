//! VR through OpenXR (the `xr` feature, `--xr`): the controllers' actions and aim poses become
//! the [`VrHand`]s, the eye cameras draw the room, and the spectator follows the left eye.
//!
//! Bindings are suggested for the common controllers (Touch, Index, Vive, Windows Mixed
//! Reality, and the simple controller every runtime has); the runtime maps others onto one.

use std::time::Duration;

use bevy::camera::RenderTarget;
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::math::Isometry3d;
use bevy::prelude::*;
use bevy_mod_openxr::action_binding::{OxrSendActionBindings, OxrSuggestActionBinding};
use bevy_mod_openxr::action_set_attaching::OxrAttachActionSet;
use bevy_mod_openxr::action_set_syncing::{OxrActionSetSyncSet, OxrSyncActionSet};
use bevy_mod_openxr::resources::OxrInstance;
use bevy_mod_openxr::session::OxrSession;
use bevy_mod_openxr::{openxr_session_available, openxr_session_running};
use bevy_mod_xr::camera::XrCamera;
use bevy_mod_xr::session::{XrSessionCreated, XrState, XrTrackingRoot};
use bevy_mod_xr::spaces::{XrSpaceLocationFlags, XrSpaceSyncSet};

use super::feel::{Tick, Ticks};
use super::input::{Side, VrHand};
use super::{EYE_ORDER, VrHead, VrRoot, room_layers};

/// A trigger or grip counts as pressed past half its travel, where runtimes put a click.
pub const PRESSED: f32 = 0.5;
/// …and has begun to be pulled past this: just past what a resting finger does.
pub const PULLING: f32 = 0.1;

#[derive(Resource)]
struct Actions {
    set: openxr::ActionSet,
    aim: openxr::Action<openxr::Posef>,
    select: openxr::Action<f32>,
    squeeze: openxr::Action<f32>,
    primary: openxr::Action<bool>,
    secondary: openxr::Action<bool>,
    menu: openxr::Action<bool>,
    stick: openxr::Action<openxr::Vector2f>,
    feel: openxr::Action<openxr::Haptic>,
    hands: [openxr::Path; 2],
}

/// Whether a headset is there: OpenXR found a runtime and a system (`XrState` past
/// `Unavailable`). Without one the app runs on the desktop.
pub fn available(app: &App) -> bool {
    app.world()
        .get_resource::<XrState>()
        .is_some_and(|s| *s != XrState::Unavailable)
}

pub(super) fn build(app: &mut App) {
    // The tracking root is the stage root.
    let roots: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<XrTrackingRoot>>()
        .iter(app.world())
        .collect();
    for r in roots {
        app.world_mut()
            .entity_mut(r)
            .insert((Name::new("vr-root"), VrRoot));
    }
    app.add_systems(Startup, create_actions.run_if(openxr_session_available))
        .add_systems(OxrSendActionBindings, suggest)
        .add_systems(XrSessionCreated, (spawn_hands, attach))
        .add_systems(
            PreUpdate,
            sync.before(OxrActionSetSyncSet)
                .run_if(openxr_session_running),
        )
        .add_systems(
            PreUpdate,
            read_hands
                .after(OxrActionSetSyncSet)
                .after(XrSpaceSyncSet)
                .run_if(openxr_session_running),
        )
        .add_systems(Update, (eyes, follow_eye).before(super::input::Systems))
        .add_systems(PostUpdate, tick.run_if(openxr_session_running));
}

fn create_actions(instance: Res<OxrInstance>, mut commands: Commands) {
    let made = (|| -> openxr::Result<Actions> {
        let hands = [
            instance.string_to_path("/user/hand/left")?,
            instance.string_to_path("/user/hand/right")?,
        ];
        let set = instance.create_action_set("cadrs", "cadrs", 0)?;
        Ok(Actions {
            aim: set.create_action("aim", "Aim", &hands)?,
            select: set.create_action("select", "Select", &hands)?,
            squeeze: set.create_action("grab", "Grab", &hands)?,
            primary: set.create_action("primary", "Talk, keyboard", &hands)?,
            secondary: set.create_action("secondary", "Table, undo", &hands)?,
            menu: set.create_action("menu", "Recenter", &hands)?,
            stick: set.create_action("stick", "Turn, teleport, scroll", &hands)?,
            feel: set.create_action("feel", "Ticks", &hands)?,
            set,
            hands,
        })
    })();
    match made {
        Ok(a) => commands.insert_resource(a),
        Err(e) => error!("VR: cannot make the controllers' actions: {e}"),
    }
}

/// Where the controllers' motors are.
const FEEL: [&str; 2] = [
    "/user/hand/left/output/haptic",
    "/user/hand/right/output/haptic",
];

/// How strong a tick is (0 to 1), and how long, by what it says: both short, so that a ray drawn
/// across a row of buttons gives a tick for each and not a buzz.
fn strength(tick: Tick) -> (f32, Duration) {
    match tick {
        Tick::On => (0.2, Duration::from_millis(8)),
        Tick::Taken => (0.6, Duration::from_millis(16)),
    }
}

/// Gives the hands' ticks to the controllers.
fn tick(actions: Option<Res<Actions>>, session: Res<OxrSession>, mut ticks: ResMut<Ticks>) {
    let Some(a) = actions else {
        return;
    };
    for (side, tick) in ticks.0.drain(..) {
        let path = a.hands[match side {
            Side::Left => 0,
            Side::Right => 1,
        }];
        let (amplitude, long) = strength(tick);
        let event = openxr::HapticVibration::new()
            .amplitude(amplitude)
            .frequency(openxr::FREQUENCY_UNSPECIFIED)
            .duration(openxr::Duration::from_nanos(long.as_nanos() as i64));
        // (A controller without a motor, or asleep, feels nothing.)
        let _ = a.feel.apply_feedback(&session, path, &event);
    }
}

/// A controller profile's path, and each action's input paths (both hands).
type Profile = (&'static str, [(&'static str, &'static [&'static str]); 7]);

/// Per controller profile, the input paths of each action.
fn bindings() -> Vec<Profile> {
    const AIM: &[&str] = &[
        "/user/hand/left/input/aim/pose",
        "/user/hand/right/input/aim/pose",
    ];
    const TRIGGER: &[&str] = &[
        "/user/hand/left/input/trigger/value",
        "/user/hand/right/input/trigger/value",
    ];
    const GRIP: &[&str] = &[
        "/user/hand/left/input/squeeze/value",
        "/user/hand/right/input/squeeze/value",
    ];
    const STICK: &[&str] = &[
        "/user/hand/left/input/thumbstick",
        "/user/hand/right/input/thumbstick",
    ];
    vec![
        (
            "/interaction_profiles/oculus/touch_controller",
            [
                ("aim", AIM),
                ("select", TRIGGER),
                ("grab", GRIP),
                (
                    "primary",
                    &[
                        "/user/hand/left/input/x/click",
                        "/user/hand/right/input/a/click",
                    ],
                ),
                (
                    "secondary",
                    &[
                        "/user/hand/left/input/y/click",
                        "/user/hand/right/input/b/click",
                    ],
                ),
                ("menu", &["/user/hand/left/input/menu/click"]),
                ("stick", STICK),
            ],
        ),
        (
            "/interaction_profiles/valve/index_controller",
            [
                ("aim", AIM),
                ("select", TRIGGER),
                (
                    "grab",
                    &[
                        "/user/hand/left/input/squeeze/force",
                        "/user/hand/right/input/squeeze/force",
                    ],
                ),
                (
                    "primary",
                    &[
                        "/user/hand/left/input/a/click",
                        "/user/hand/right/input/a/click",
                    ],
                ),
                (
                    "secondary",
                    &[
                        "/user/hand/left/input/b/click",
                        "/user/hand/right/input/b/click",
                    ],
                ),
                ("menu", &["/user/hand/left/input/system/click"]),
                ("stick", STICK),
            ],
        ),
        (
            "/interaction_profiles/microsoft/motion_controller",
            [
                ("aim", AIM),
                ("select", TRIGGER),
                (
                    "grab",
                    &[
                        "/user/hand/left/input/squeeze/click",
                        "/user/hand/right/input/squeeze/click",
                    ],
                ),
                (
                    "primary",
                    &[
                        "/user/hand/left/input/trackpad/click",
                        "/user/hand/right/input/trackpad/click",
                    ],
                ),
                ("secondary", &["/user/hand/right/input/thumbstick/click"]),
                ("menu", &["/user/hand/left/input/menu/click"]),
                ("stick", STICK),
            ],
        ),
        (
            "/interaction_profiles/htc/vive_controller",
            [
                ("aim", AIM),
                ("select", TRIGGER),
                (
                    "grab",
                    &[
                        "/user/hand/left/input/squeeze/click",
                        "/user/hand/right/input/squeeze/click",
                    ],
                ),
                (
                    "primary",
                    &[
                        "/user/hand/left/input/trackpad/click",
                        "/user/hand/right/input/trackpad/click",
                    ],
                ),
                ("secondary", &["/user/hand/right/input/menu/click"]),
                ("menu", &["/user/hand/left/input/menu/click"]),
                (
                    "stick",
                    &[
                        "/user/hand/left/input/trackpad",
                        "/user/hand/right/input/trackpad",
                    ],
                ),
            ],
        ),
        (
            "/interaction_profiles/khr/simple_controller",
            [
                ("aim", AIM),
                (
                    "select",
                    &[
                        "/user/hand/left/input/select/click",
                        "/user/hand/right/input/select/click",
                    ],
                ),
                ("grab", &[]),
                ("primary", &[]),
                ("secondary", &[]),
                (
                    "menu",
                    &[
                        "/user/hand/left/input/menu/click",
                        "/user/hand/right/input/menu/click",
                    ],
                ),
                ("stick", &[]),
            ],
        ),
    ]
}

fn suggest(actions: Option<Res<Actions>>, mut out: MessageWriter<OxrSuggestActionBinding>) {
    let Some(a) = actions else {
        return;
    };
    for (profile, list) in bindings() {
        // (Every one of the controllers has it.)
        out.write(OxrSuggestActionBinding {
            action: a.feel.as_raw(),
            interaction_profile: profile.into(),
            bindings: FEEL.iter().map(|p| (*p).into()).collect(),
        });
        for (name, paths) in list {
            if paths.is_empty() {
                continue;
            }
            let action = match name {
                "aim" => a.aim.as_raw(),
                "select" => a.select.as_raw(),
                "grab" => a.squeeze.as_raw(),
                "primary" => a.primary.as_raw(),
                "secondary" => a.secondary.as_raw(),
                "menu" => a.menu.as_raw(),
                _ => a.stick.as_raw(),
            };
            out.write(OxrSuggestActionBinding {
                action,
                interaction_profile: profile.into(),
                bindings: paths.iter().map(|p| (*p).into()).collect(),
            });
        }
    }
}

fn attach(actions: Option<Res<Actions>>, mut out: MessageWriter<OxrAttachActionSet>) {
    if let Some(a) = actions {
        out.write(OxrAttachActionSet(a.set.clone()));
    }
}

fn sync(actions: Option<Res<Actions>>, mut out: MessageWriter<OxrSyncActionSet>) {
    if let Some(a) = actions {
        out.write(OxrSyncActionSet(a.set.clone()));
    }
}

/// A hand per controller, at its aim pose (the runtime moves it, `XrSpace`).
fn spawn_hands(
    actions: Option<Res<Actions>>,
    session: Res<OxrSession>,
    roots: Query<Entity, With<VrRoot>>,
    hands: Query<Entity, With<VrHand>>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(a), Some(root)) = (actions, roots.iter().next()) else {
        return;
    };
    // A new session (the headset put back on): new spaces.
    for h in &hands {
        commands.entity(h).despawn();
    }
    let mesh = meshes.add(Cuboid::new(HAND_SIZE.x, HAND_SIZE.y, HAND_SIZE.z));
    let material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.87, 0.9),
        // (Held before a panel, it is seen before it.)
        depth_bias: super::SIDE_DEPTH_BIAS,
        ..default()
    });
    for (side, path, name) in [
        (Side::Left, a.hands[0], "vr-hand-left"),
        (Side::Right, a.hands[1], "vr-hand-right"),
    ] {
        match session.create_action_space(&a.aim, path, Isometry3d::IDENTITY) {
            Ok(space) => {
                commands.spawn((
                    Name::new(name),
                    VrHand::new(side),
                    space,
                    XrSpaceLocationFlags::default(),
                    ChildOf(root),
                    children![(
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(material.clone()),
                        bevy::camera::visibility::RenderLayers::layer(super::VR_LAYER),
                        // Behind the aim point, along the controller.
                        Transform::from_xyz(0.0, 0.0, HAND_SIZE.z / 2.0),
                    )],
                ));
            }
            Err(e) => error!("VR: no space for the {name}: {e}"),
        }
    }
}

/// A controller's stand-in (m): a stick about a controller's size.
pub const HAND_SIZE: Vec3 = Vec3::new(0.03, 0.03, 0.12);

fn read_hands(
    actions: Option<Res<Actions>>,
    session: Res<OxrSession>,
    mut hands: Query<(&mut VrHand, &XrSpaceLocationFlags)>,
) {
    let Some(a) = actions else {
        return;
    };
    for (mut hand, flags) in &mut hands {
        let path = a.hands[match hand.side {
            Side::Left => 0,
            Side::Right => 1,
        }];
        let f = |x: &openxr::Action<f32>| {
            x.state(&session, path)
                .map(|s| s.is_active && s.current_state > PRESSED)
                .unwrap_or(false)
        };
        let b = |x: &openxr::Action<bool>| {
            x.state(&session, path)
                .map(|s| s.is_active && s.current_state)
                .unwrap_or(false)
        };
        hand.tracked = flags.position_tracked || flags.rotation_tracked;
        hand.buttons.select = f(&a.select);
        hand.buttons.pulling = a
            .select
            .state(&session, path)
            .is_ok_and(|s| s.is_active && s.current_state > PULLING);
        hand.buttons.squeeze = f(&a.squeeze);
        hand.buttons.primary = b(&a.primary);
        hand.buttons.secondary = b(&a.secondary);
        hand.buttons.menu = b(&a.menu);
        hand.stick = a
            .stick
            .state(&session, path)
            .ok()
            .filter(|s| s.is_active)
            .map_or(Vec2::ZERO, |s| {
                Vec2::new(s.current_state.x, s.current_state.y)
            });
    }
}

/// The eyes draw the room (the model, panels and hands), after the interface's image is drawn.
/// Each eye draws the room and the model, then the viewport's hidden-edge and overlay passes
/// (`super::eye_passes`). The passes are eyes to the OpenXR plugin too (`XrCamera`): it gives
/// them the eye's view, projection and late pose, so the three passes line up.
fn eyes(
    mut commands: Commands,
    mut added: Query<
        (Entity, &XrCamera, &mut Camera, &RenderTarget),
        (Added<XrCamera>, Without<super::EyePass>),
    >,
) {
    for (e, eye, mut camera, target) in &mut added {
        let order = EYE_ORDER + super::PASSES * eye.0 as isize;
        camera.order = order;
        commands.entity(e).insert((
            room_layers(),
            super::lines::draws_batches(),
            Tonemapping::None,
            DebandDither::Disabled,
        ));
        let projection = Projection::custom(bevy_mod_xr::camera::XrProjection::default());
        for pass in super::eye_passes(target.clone(), projection.clone(), order) {
            commands.spawn((pass, XrCamera(eye.0)));
        }
    }
}

/// The spectator sees what the left eye sees.
fn follow_eye(
    eyes: Query<(&XrCamera, &Transform), Without<VrHead>>,
    mut heads: Query<&mut Transform, With<VrHead>>,
) {
    let Some((_, eye)) = eyes.iter().find(|(c, _)| c.0 == 0) else {
        return;
    };
    for mut h in &mut heads {
        if *h != *eye {
            *h = *eye;
        }
    }
}
