//! The wrist panel: on the left hand, what the assistant is doing and last said, and the toasts,
//! so a user away from the monitor still hears back. Its own small interface, drawn into an
//! image the panel shows. Simulated (no left hand), it stands beside the monitor.

use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::ui::UiTargetCamera;
use cadrs_ui::{Theme, i18n::tr};

use super::input::VrHand;
use super::{VR_LAYER, VrMode, VrMonitor, VrPanel, side_material, target_image, vr_on};

/// The panel's image (px): about a phone's screen, held at a hand's distance.
pub const WRIST_PIXELS: UVec2 = UVec2::new(480, 360);
/// Its width in the room (m).
pub const WRIST_WIDTH: f32 = 0.16;
/// Where it sits on the hand (m, the hand's frame: up and back along the forearm).
pub const WRIST_OFFSET: Vec3 = Vec3::new(0.0, 0.05, 0.12);
/// How far it is tilted to face the eyes when the wrist is turned up (radians).
pub const WRIST_TILT: f32 = -1.0;
/// The most characters of the last reply shown (its end, where the answer is).
pub const WRIST_REPLY_CHARS: usize = 360;
/// A layer nothing else is on: the wrist's UI camera draws no meshes or sprites.
pub const WRIST_LAYER: usize = 13;
/// Simulated, how far right of the monitor's centre it stands (m).
pub const SIM_BESIDE: f32 = 0.62;
/// The text's size in its image (px).
pub const WRIST_FONT: f32 = 18.0;
pub const WRIST_TITLE_FONT: f32 = 22.0;
/// The gap round and between its texts (px).
pub const WRIST_PAD: f32 = 12.0;

#[derive(Component)]
pub struct WristPanel;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Line {
    Status,
    Heard,
    Reply,
    Toasts,
}

pub(super) fn build(app: &mut App) {
    app.add_systems(PostStartup, spawn.run_if(vr_on))
        .add_observer(on_confirm)
        .add_systems(Update, (attach, fill, show_confirm).run_if(vr_on));
}

/// The row asking for a yes to the assistant's tool call (an export, a delete): away from the
/// monitor, the wrist answers it.
#[derive(Component)]
struct ConfirmRow;
#[derive(Component)]
struct ConfirmText;

fn confirm_row(theme: &Theme) -> impl Bundle {
    let button = |key: &'static str, label: &'static str| {
        cadrs_ui::Button::new(key)
            .label(tr(label))
            .small()
            .build(theme)
    };
    (
        Name::new("vr-wrist-confirm"),
        ConfirmRow,
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(WRIST_PAD / 2.0),
            padding: UiRect::all(Val::Px(WRIST_PAD / 2.0)),
            flex_shrink: 0.0,
            display: Display::None,
            ..default()
        },
        BackgroundColor(theme.warning_background),
        children![
            (
                ConfirmText,
                Text::new(""),
                TextFont::from_font_size(WRIST_FONT),
                TextColor(theme.foreground),
            ),
            (
                Node {
                    column_gap: Val::Px(WRIST_PAD / 2.0),
                    ..default()
                },
                children![
                    button("vr-wrist-allow", "ai-chat-allow"),
                    button("vr-wrist-deny", "ai-chat-deny"),
                ],
            ),
        ],
    )
}

fn on_confirm(a: On<bevy::ui_widgets::Activate>, names: Query<&Name>, mut commands: Commands) {
    let allow = match names.get(a.entity).map(Name::as_str) {
        Ok("vr-wrist-allow") => true,
        Ok("vr-wrist-deny") => false,
        _ => return,
    };
    commands.queue(move |w: &mut World| crate::ai_chat::answer(w, allow));
}

fn show_confirm(
    world: &World,
    rows: Query<(Entity, &Node), With<ConfirmRow>>,
    texts: Query<(Entity, &Text), With<ConfirmText>>,
    mut commands: Commands,
) {
    let awaiting = crate::ai_chat::awaiting(world);
    let display = if awaiting.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    for (e, n) in &rows {
        if n.display != display {
            let mut n = n.clone();
            n.display = display;
            commands.entity(e).insert(n);
        }
    }
    if let Some(name) = awaiting {
        let want = cadrs_ui::i18n::tr_with("ai-chat-confirm", &[("tool", name.as_str())]);
        for (e, t) in &texts {
            if t.0 != want {
                commands.entity(e).insert(Text::new(want.clone()));
            }
        }
    }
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
    let image = images.add(target_image(WRIST_PIXELS));
    let camera = commands
        .spawn((
            Name::new("vr-wrist-camera"),
            Camera2d,
            RenderTarget::Image(image.clone().into()),
            Camera {
                order: super::EYE_ORDER - 1,
                clear_color: ClearColorConfig::Custom(theme.popover),
                ..default()
            },
            RenderLayers::layer(WRIST_LAYER),
        ))
        .id();
    let text = |line: Line, size: f32| {
        (
            Name::new("vr-wrist-line"),
            line,
            Text::new(""),
            TextFont::from_font_size(size),
            TextColor(theme.foreground),
        )
    };
    commands.spawn((
        Name::new("vr-wrist"),
        super::keyboard::KeepsFocus,
        UiTargetCamera(camera),
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(Val::Px(WRIST_PAD)),
            row_gap: Val::Px(WRIST_PAD),
            overflow: Overflow::clip(),
            ..default()
        },
        children![
            (
                Name::new("vr-wrist-tools"),
                Node {
                    column_gap: Val::Px(WRIST_PAD / 2.0),
                    row_gap: Val::Px(WRIST_PAD / 2.0),
                    flex_wrap: FlexWrap::Wrap,
                    flex_shrink: 0.0,
                    ..default()
                },
                children![
                    tool_button(&theme, super::tools::BUTTONS[0]),
                    tool_button(&theme, super::tools::BUTTONS[1]),
                    tool_button(&theme, super::tools::BUTTONS[2]),
                    tool_button(&theme, super::tools::BUTTONS[3]),
                    tool_button(&theme, super::tools::BUTTONS[4]),
                    tool_button(&theme, super::tools::BUTTONS[5]),
                ],
            ),
            confirm_row(&theme),
            super::scrub::row(&theme),
            text(Line::Status, WRIST_TITLE_FONT),
            text(Line::Heard, WRIST_FONT),
            text(Line::Reply, WRIST_FONT),
            text(Line::Toasts, WRIST_FONT),
        ],
    ));
    let shows = VrPanel::whole(image.clone(), WRIST_PIXELS, WRIST_WIDTH);
    let size = shows.size;
    commands.spawn((
        Name::new("vr-wrist-panel"),
        WristPanel,
        shows,
        super::keyboard::SidePanel,
        ChildOf(root),
        Mesh3d(meshes.add(Rectangle::from_size(size))),
        MeshMaterial3d(materials.add(side_material(image))),
        RenderLayers::layer(VR_LAYER),
        Transform::default(),
    ));
}

/// On the other hand (the one that does not point) while it is tracked; simulated, beside the
/// monitor.
fn attach(
    mut commands: Commands,
    mode: Res<VrMode>,
    prefs: Option<Res<crate::preferences_ui::LocalPreferences>>,
    panels: Query<(Entity, Option<&ChildOf>), With<WristPanel>>,
    hands: Query<(Entity, &VrHand)>,
    monitors: Query<&Transform, (With<VrMonitor>, Without<WristPanel>)>,
    mut poses: Query<&mut Transform, With<WristPanel>>,
) {
    let Some((panel, parent)) = panels.iter().next() else {
        return;
    };
    let other = super::intro::other_of(prefs.as_deref());
    let left = hands
        .iter()
        .find(|(_, h)| h.side == other && h.tracked)
        .map(|(e, _)| e);
    match (left, *mode) {
        (Some(hand), VrMode::Headset) => {
            if parent.map(|p| p.parent()) != Some(hand) {
                commands.entity(panel).insert((
                    ChildOf(hand),
                    Transform::from_translation(WRIST_OFFSET)
                        .with_rotation(Quat::from_rotation_x(WRIST_TILT)),
                ));
            }
        }
        _ => {
            let Some(m) = monitors.iter().next() else {
                return;
            };
            if let Ok(mut t) = poses.get_mut(panel) {
                let beside = m.translation + m.rotation * Vec3::X * SIM_BESIDE;
                let want = Transform::from_translation(beside).with_rotation(m.rotation);
                if *t != want {
                    *t = want;
                }
            }
        }
    }
}

/// A tool's button: named, and labelled, as its catalog key.
fn tool_button(theme: &Theme, key: &'static str) -> impl Bundle {
    cadrs_ui::Button::new(key)
        .label(tr(key))
        .small()
        .build(theme)
}

/// The assistant's state, what it heard, its last reply, and the toasts on screen.
fn fill(
    chat: Option<Res<crate::ai_chat::AiChat>>,
    jog: Option<Res<super::jog::VrJog>>,
    tool: Res<super::tools::VrTool>,
    toasts: Query<Entity, With<cadrs_ui::toast::Toast>>,
    children: Query<&Children>,
    texts: Query<&Text, Without<Line>>,
    mut lines: Query<(&Line, &mut Text)>,
) {
    let status = match chat.as_deref() {
        // A jog in hand: the axes as they read.
        _ if jog.is_some() => jog
            .as_deref()
            .map(|j| j.readout.clone())
            .unwrap_or_default(),
        // Measuring or cutting: what the tool says.
        _ if tool.readout().is_some() => tool.readout().unwrap_or_default(),
        Some(c) if c.recording() => tr("vr-wrist-listening"),
        Some(c) if c.transcribing() => tr("ai-chat-transcribing"),
        Some(c) if c.busy() => tr("ai-chat-thinking"),
        _ => tr("vr-wrist-hint"),
    };
    let (heard, reply) = chat.as_deref().map_or_else(Default::default, last_exchange);
    let mut shown = Vec::new();
    for t in &toasts {
        for e in children.iter_descendants(t) {
            if let Ok(text) = texts.get(e)
                && !text.0.trim().is_empty()
            {
                shown.push(text.0.clone());
            }
        }
    }
    for (line, mut text) in &mut lines {
        let want = match line {
            Line::Status => status.clone(),
            Line::Heard => heard.clone(),
            Line::Reply => reply.clone(),
            Line::Toasts => shown.join("\n"),
        };
        if text.0 != want {
            text.0 = want;
        }
    }
}

/// The last thing the user said or typed, and the end of the assistant's last reply.
fn last_exchange(chat: &crate::ai_chat::AiChat) -> (String, String) {
    use cadrs_ai::transcript::Entry;
    let entries = &chat.transcript.entries;
    let heard = entries
        .iter()
        .rev()
        .find_map(|e| match e {
            Entry::User { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let reply = entries
        .iter()
        .rev()
        .find_map(|e| match e {
            Entry::Assistant { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    (heard, tail(&reply, WRIST_REPLY_CHARS))
}

/// The last `n` characters of `s`, with an ellipsis when cut.
pub fn tail(s: &str, n: usize) -> String {
    let count = s.chars().count();
    if count <= n {
        return s.to_owned();
    }
    let cut: String = s.chars().skip(count - n).collect();
    format!("…{}", cut.trim_start())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_the_end() {
        assert_eq!(tail("short", 10), "short");
        assert_eq!(tail("abcdefghij", 4), "…ghij");
        // Counts characters, not bytes.
        assert_eq!(tail("ééééé", 2), "…éé");
    }
}
