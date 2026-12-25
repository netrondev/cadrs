//! Typing in VR: a soft keyboard panel under the monitor (it shows when a text field takes the
//! focus, or with the right hand's A), and a queue of key presses sent one a frame, so a chord's
//! modifier is down before its key (the controller's undo is Ctrl+Z).

use std::collections::VecDeque;

use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui::UiTargetCamera;
use bevy::window::PrimaryWindow;
use cadrs_harness::keys::{KeySpec, char_key, parse_chord};
use cadrs_ui::prelude::*;

use super::{VR_LAYER, VrPanel, side_material, target_image, vr_on};

/// The keyboard's image (px): four rows of eleven keys, and the space bar's.
pub const KEYBOARD_PIXELS: UVec2 = UVec2::new(1100, 400);
/// Its width in the room (m): what is between the shelf and the number pad, so that both can be
/// reached while it is there. Its keys are 4.5 cm.
pub const KEYBOARD_WIDTH: f32 = 0.55;
/// Where it is from the eyes: nearer than the board and the model on the table, and over
/// their near edge.
pub const KEYBOARD_STATION: super::Station = super::Station {
    ahead: 0.40,
    beside: 0.0,
    below: 0.44,
};
/// A key's size in its image (px), and the gap between keys.
pub const KEY_PX: f32 = 90.0;
pub const KEY_GAP: f32 = 8.0;
/// A key's height (the five rows and their gaps fill the image) and its letter's size (px).
const KEY_HEIGHT: f32 = 70.0;
const KEY_FONT: f32 = 34.0;
/// A layer nothing else is on (its UI camera draws no meshes or sprites).
pub const KEYBOARD_LAYER: usize = 14;

const ROWS: [&str; 4] = ["1234567890-", "qwertyuiop'", "asdfghjkl;/", "zxcvbnm,.@"];

/// Key presses and releases waiting to be sent, one a frame.
#[derive(Resource, Default)]
pub struct VrKeys(VecDeque<(KeySpec, ButtonState)>);

impl VrKeys {
    /// A character typed: its key down and up.
    pub fn char(&mut self, c: char) {
        let mut k = char_key(c);
        k.text = Some(c.to_string());
        if let Key::Character(_) = k.logical {
            k.logical = Key::Character(c.to_string().into());
        }
        self.tap(k);
    }

    pub fn tap(&mut self, k: KeySpec) {
        self.0.push_back((k.clone(), ButtonState::Pressed));
        self.0.push_back((k, ButtonState::Released));
    }

    /// A chord such as "Ctrl+Z": the modifiers down, the key down and up, the modifiers up.
    pub fn chord(&mut self, chord: &str) {
        let Ok(c) = parse_chord(chord) else {
            return warn!("VR keys: no chord {chord:?}");
        };
        for m in &c.modifiers {
            self.0.push_back((m.clone(), ButtonState::Pressed));
        }
        self.tap(c.key);
        for m in c.modifiers.iter().rev() {
            self.0.push_back((m.clone(), ButtonState::Released));
        }
    }
}

/// A panel beside the monitor and the board, with a pointer of its own
/// ([`super::input::SIDE_POINTER`]).
#[derive(Component)]
pub struct SidePanel;

/// The root of an interface whose buttons leave the keyboard with the field being typed in.
#[derive(Component)]
pub struct KeepsFocus;

/// The keyboard panel, shown or not.
#[derive(Component)]
pub struct KeyboardPanel;

/// Whether the keyboard is wanted (A toggles it; a focused text field asks for it).
#[derive(Resource, Default)]
pub struct KeyboardShown {
    pub by_hand: Option<bool>,
    /// Asked for by the number pad, for the letters of this field: it goes with the field.
    pub for_value: Option<Entity>,
    shift: bool,
}

pub(super) fn build(app: &mut App) {
    app.init_resource::<VrKeys>()
        .init_resource::<KeyboardShown>()
        .add_systems(PostStartup, spawn.run_if(vr_on))
        .add_systems(First, send_keys.run_if(vr_on))
        .add_systems(Update, show.run_if(vr_on))
        .add_observer(on_key);
}

fn send_keys(
    mut keys: ResMut<VrKeys>,
    windows: Query<Entity, With<PrimaryWindow>>,
    mut out: MessageWriter<KeyboardInput>,
) {
    let Some((k, state)) = keys.0.pop_front() else {
        return;
    };
    let text = (state == ButtonState::Pressed)
        .then(|| k.text.clone())
        .flatten();
    out.write(KeyboardInput {
        key_code: k.code,
        logical_key: k.logical,
        state,
        text: text.map(Into::into),
        repeat: false,
        window: windows.iter().next().unwrap_or(Entity::PLACEHOLDER),
    });
}

fn spawn(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    theme: Res<Theme>,
    roots: Query<Entity, With<super::VrRoot>>,
) {
    let Some(root) = roots.iter().next() else {
        return;
    };
    let image = images.add(target_image(KEYBOARD_PIXELS));
    let camera = commands
        .spawn((
            Name::new("vr-keyboard-camera"),
            Camera2d,
            RenderTarget::Image(image.clone().into()),
            Camera {
                order: super::EYE_ORDER - 2,
                clear_color: ClearColorConfig::Custom(theme.popover),
                ..default()
            },
            RenderLayers::layer(KEYBOARD_LAYER),
        ))
        .id();
    let key = |name: String, label: String, width: f32| {
        Button::new(name).label(label).width(Val::Px(width))
    };
    let row_node = || Node {
        flex_direction: FlexDirection::Row,
        column_gap: Val::Px(KEY_GAP),
        justify_content: JustifyContent::Center,
        ..default()
    };
    let keys_root = commands
        .spawn((
            Name::new("vr-keyboard"),
            KeepsFocus,
            UiTargetCamera(camera),
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(KEY_GAP),
                ..default()
            },
        ))
        .id();
    for row in ROWS {
        let r = commands.spawn((row_node(), ChildOf(keys_root))).id();
        for c in row.chars() {
            commands.spawn((
                key(format!("vr-key-{c}"), c.to_string(), KEY_PX).build(&theme),
                ChildOf(r),
            ));
        }
    }
    let last = commands.spawn((row_node(), ChildOf(keys_root))).id();
    for (name, label, width) in [
        ("vr-key-shift", "⇧", KEY_PX * 1.2),
        // (What a formula or a variable's name takes besides letters and digits.)
        ("vr-key-#", "#", KEY_PX),
        ("vr-key-(", "(", KEY_PX),
        ("vr-key-)", ")", KEY_PX),
        ("vr-key-_", "_", KEY_PX),
        ("vr-key-space", "", KEY_PX * 2.5),
        ("vr-key-backspace", "⌫", KEY_PX * 1.2),
        ("vr-key-enter", "⏎", KEY_PX * 1.2),
        ("vr-key-hide", "", KEY_PX),
    ] {
        let mut b = key(name.into(), label.into(), width);
        if name == "vr-key-hide" {
            b = b.icon("x-bold");
        }
        commands.spawn((b.build(&theme), ChildOf(last)));
    }
    commands.queue(move |world: &mut World| {
        let mut keys = world.query::<(Entity, &Name)>();
        let keys: Vec<Entity> = keys
            .iter(world)
            .filter(|(_, n)| n.as_str().starts_with("vr-key-"))
            .map(|(e, _)| e)
            .collect();
        for e in keys {
            if let Some(mut n) = world.get_mut::<Node>(e) {
                n.height = Val::Px(KEY_HEIGHT);
            }
            super::label_size(world, e, KEY_FONT);
        }
    });
    let shows = VrPanel::whole(image.clone(), KEYBOARD_PIXELS, KEYBOARD_WIDTH);
    let size = shows.size;
    commands.spawn((
        Name::new("vr-keyboard-panel"),
        KeyboardPanel,
        KEYBOARD_STATION,
        shows,
        SidePanel,
        ChildOf(root),
        Mesh3d(meshes.add(Rectangle::from_size(size))),
        MeshMaterial3d(materials.add(side_material(image))),
        RenderLayers::layer(VR_LAYER),
        Transform::default(),
        Visibility::Hidden,
    ));
}

fn on_key(
    a: On<Activate>,
    names: Query<&Name>,
    mut keys: ResMut<VrKeys>,
    mut shown: ResMut<KeyboardShown>,
) {
    let Some(id) = names
        .get(a.entity)
        .ok()
        .and_then(|n| n.as_str().strip_prefix("vr-key-"))
    else {
        return;
    };
    let named = |code: KeyCode, logical: Key| KeySpec {
        code,
        logical,
        text: None,
    };
    match id {
        "shift" => shown.shift = !shown.shift,
        "space" => keys.char(' '),
        "backspace" => keys.tap(named(KeyCode::Backspace, Key::Backspace)),
        "enter" => keys.tap(named(KeyCode::Enter, Key::Enter)),
        "hide" => shown.by_hand = Some(false),
        _ => {
            let Some(c) = id.chars().next() else { return };
            let c = if shown.shift {
                shown.shift = false;
                c.to_uppercase().next().unwrap_or(c)
            } else {
                c
            };
            keys.char(c);
        }
    }
}

/// Shown while A says so, else while a text field on the monitor has the focus (a number has
/// the number pad, whose "abc" asks for this one).
#[allow(clippy::type_complexity)]
fn show(
    focus: Res<InputFocus>,
    fields: Query<
        (),
        (
            With<cadrs_ui::input::TextInputField>,
            // (A number is typed on the number pad.)
            Without<cadrs_ui::NumberFieldEdit>,
            Without<cadrs_ui::QuickDimField>,
            Without<cadrs_ui::DimEditField>,
        ),
    >,
    mut shown: ResMut<KeyboardShown>,
    mut panels: Query<&mut Visibility, With<KeyboardPanel>>,
    mut was_typing: Local<bool>,
) {
    let typing = focus.get().is_some_and(|e| fields.contains(e));
    if shown.for_value.is_some() && shown.for_value != focus.get() {
        shown.for_value = None;
        shown.by_hand = None;
    }
    // A new field taking the focus asks again, whatever A said last.
    if typing && !*was_typing {
        shown.by_hand = None;
    }
    *was_typing = typing;
    let want = shown.by_hand.unwrap_or(typing);
    for mut v in &mut panels {
        let to = if want {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *v != to {
            *v = to;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chord_holds_its_modifier_round_the_key() {
        let mut k = VrKeys::default();
        k.chord("Ctrl+Z");
        let seq: Vec<(KeyCode, ButtonState)> = k.0.iter().map(|(s, b)| (s.code, *b)).collect();
        assert_eq!(seq.len(), 4);
        assert_eq!(seq[0].1, ButtonState::Pressed);
        assert_eq!(seq[1], (KeyCode::KeyZ, ButtonState::Pressed));
        assert_eq!(seq[2], (KeyCode::KeyZ, ButtonState::Released));
        assert_eq!((seq[3].0, seq[3].1), (seq[0].0, ButtonState::Released));
    }

    /// Every key of the keyboard types its own character.
    #[test]
    fn every_key_types_its_character() {
        for c in ROWS.iter().flat_map(|r| r.chars()).chain("#()_".chars()) {
            let mut k = VrKeys::default();
            k.char(c);
            assert_eq!(k.0[0].0.text, Some(c.to_string()));
        }
    }

    #[test]
    fn a_typed_capital_carries_its_text() {
        let mut k = VrKeys::default();
        k.char('Q');
        let (spec, state) = &k.0[0];
        assert_eq!(*state, ButtonState::Pressed);
        assert_eq!(spec.code, KeyCode::KeyQ);
        assert_eq!(spec.text.as_deref(), Some("Q"));
    }
}
