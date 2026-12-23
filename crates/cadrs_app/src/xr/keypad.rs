//! The number pad: it stands by the board, on the pointing hand's side, whenever there is a
//! value to type, and says which. Its keys are the keyboard's, so units, sums and variables
//! work in it as they do there. There is a value to type while
//! - a number has the focus (a dimension just placed, a dialog's field);
//! - a shape is being drawn: its next size ([`crate::sketch_typed`]);
//! - a feature's dialog is open: its first number (an extrude's depth, a fillet's radius), with
//!   nothing pressed first.

use bevy::input::keyboard::Key;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::text::{EditableText, TextEdit};
use cadrs_harness::keys::KeySpec;
use cadrs_ui::i18n::tr;
use cadrs_ui::prelude::*;
use cadrs_ui::{DimEditField, FeatureDialogAccept, FeatureDialogState, NumberFieldEdit, QuickDimField};

use super::keyboard::{KeyboardShown, VrKeys};
use super::{vr_on, SideInterface, Station};
use crate::sketch_typed::{Measure, TypedBox};

/// The pad: its image's size gives a key 90 px, nearly 4 cm in the room, wider than a hand's
/// tremor at that distance several times over.
const PAD: SideInterface = SideInterface {
    name: "vr-pad",
    pixels: UVec2::new(410, 590),
    width: 0.17,
    layer: 15,
    order: super::EYE_ORDER - 3,
    station: Station {
        ahead: 0.48,
        beside: 0.41,
        below: 0.34,
    },
};
const KEY: f32 = 90.0;
const GAP: f32 = 8.0;
const KEY_FONT: f32 = 32.0;
const WORD_FONT: f32 = 22.0;
const TITLE_FONT: f32 = 20.0;
const VALUE_FONT: f32 = 34.0;

/// The keys, row by row, by what follows `vr-pad-` in their names.
const ROWS: [[&str; 4]; 5] = [
    ["7", "8", "9", "backspace"],
    ["4", "5", "6", "-"],
    ["1", "2", "3", "+"],
    ["0", ".", "/", "*"],
    ["abc", "escape", "next", "ok"],
];

/// The value the pad types into.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    /// A field with the focus.
    Focused(Entity),
    /// The size of the shape being drawn, not typed in yet: its box.
    Size(Entity),
    /// The first number of the open dialog, not typed in yet: the dialog and the field.
    Dialog(Entity, Entity),
}

#[derive(Resource)]
struct Pad {
    panel: Entity,
    title: Entity,
    value: Entity,
}

pub(super) fn build(app: &mut App) {
    app.add_systems(PostStartup, spawn.run_if(vr_on))
        .add_systems(
            Update,
            show.run_if(resource_exists::<Pad>)
                .after(super::input::Systems),
        )
        .add_observer(on_key);
}

fn spawn(world: &mut World) {
    let column = Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(GAP)),
        row_gap: Val::Px(GAP),
        ..default()
    };
    let Some((ui, panel)) = PAD.spawn(world, column) else {
        return;
    };
    let theme = world.resource::<Theme>().clone();
    let mut line = |name: &'static str, size: f32, colour: Color| {
        world
            .spawn((
                Name::new(name),
                Text::new(""),
                TextFont::from_font_size(size),
                TextColor(colour),
                TextLayout::no_wrap(),
                ChildOf(ui),
            ))
            .id()
    };
    let title = line("vr-pad-title", TITLE_FONT, theme.muted_foreground);
    let value = line("vr-pad-value", VALUE_FONT, theme.foreground);
    for row in ROWS {
        let r = world
            .spawn((
                Node {
                    column_gap: Val::Px(GAP),
                    ..default()
                },
                ChildOf(ui),
            ))
            .id();
        for id in row {
            let label = match id {
                "backspace" => "⌫".to_string(),
                "escape" => String::new(),
                "next" => tr("sketch-diag-next"),
                "ok" => tr("common-ok"),
                "*" => "×".to_string(),
                "/" => "÷".to_string(),
                "-" => "−".to_string(),
                _ => id.to_string(),
            };
            let key = Button::new(format!("vr-pad-{id}"))
                .label(label)
                .large()
                .width(Val::Px(KEY));
            let key = match id {
                "ok" => key.primary(),
                "escape" => key.icon("x-bold").icon_size(KEY_FONT),
                _ => key,
            };
            let e = world.spawn((key.build(&theme), ChildOf(r))).id();
            if let Some(mut n) = world.get_mut::<Node>(e) {
                n.height = Val::Px(KEY);
            }
            let size = if matches!(id, "next" | "ok" | "abc") {
                WORD_FONT
            } else {
                KEY_FONT
            };
            super::label_size(world, e, size);
        }
    }
    world.insert_resource(Pad {
        panel,
        title,
        value,
    });
}

/// The value there is to type now, if there is one.
fn value(world: &mut World) -> Option<Value> {
    let focused = world.resource::<InputFocus>().get();
    if let Some(f) = focused
        && let Ok(e) = world.get_entity(f)
        && e.contains::<cadrs_ui::TextInputField>()
    {
        let number = e.contains::<NumberFieldEdit>()
            || e.contains::<QuickDimField>()
            || e.contains::<DimEditField>();
        // (A field for a name or a search is the keyboard's.)
        return number.then_some(Value::Focused(f));
    }
    if let Some(open) = world.resource::<TypedBox>().open {
        return Some(Value::Size(open.entity));
    }
    let dialog = super::shelf::dialog(world)?;
    first_number(world, dialog).map(|f| Value::Dialog(dialog, f))
}

/// The first number shown in a dialog that can be typed in.
fn first_number(world: &World, dialog: Entity) -> Option<Entity> {
    let mut stack = vec![dialog];
    while let Some(e) = stack.pop() {
        let shown = world
            .get::<InheritedVisibility>(e)
            .is_none_or(|v| v.get())
            && world.get::<Node>(e).is_none_or(|n| n.display != Display::None);
        if !shown {
            continue;
        }
        if world.get::<NumberFieldEdit>(e).is_some()
            && world.get::<bevy::ui::InteractionDisabled>(e).is_none()
        {
            return Some(e);
        }
        if let Some(c) = world.get::<Children>(e) {
            stack.extend(c.iter().rev());
        }
    }
    None
}

/// The field whose text the pad shows.
fn field(world: &World, value: Value) -> Option<Entity> {
    match value {
        Value::Focused(f) | Value::Dialog(_, f) => Some(f),
        Value::Size(b) => world
            .get::<Children>(b)?
            .iter()
            .find(|c| world.get::<QuickDimField>(*c).is_some()),
    }
}

/// What the value is called: the size being drawn, a dimension, or the dialog it is in.
fn title(world: &mut World) -> String {
    if let Some(open) = world.resource::<TypedBox>().open {
        return tr(match open.measure() {
            Measure::Length => "model-length",
            Measure::Width => "sheet-measure-width",
            Measure::Height => "model-height",
            Measure::Diameter => "model-diameter",
            Measure::Radius => "model-radius",
            Measure::MajorAxis => "vr-pad-major-axis",
            Measure::MinorAxis => "vr-pad-minor-axis",
            Measure::Sides => "vr-pad-sides",
        });
    }
    if let Some(d) = super::shelf::dialog(world)
        && let Some(s) = world.get::<FeatureDialogState>(d)
    {
        return s.title.clone();
    }
    tr("common-dimension")
}

/// A measured number to the micrometre: "4.99999" is 5 to a hand.
fn rounded(text: String) -> String {
    const PER_MM: f64 = 1000.0;
    match text.parse::<f64>() {
        Ok(v) => ((v * PER_MM).round() / PER_MM).to_string(),
        Err(_) => text,
    }
}

/// Shown while there is a value to type, with what it is and what is typed so far.
fn show(world: &mut World) {
    let value = value(world);
    let (panel, title_line, value_line) = {
        let p = world.resource::<Pad>();
        (p.panel, p.title, p.value)
    };
    let want = if value.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if let Some(mut v) = world.get_mut::<Visibility>(panel) {
        v.set_if_neq(want);
    }
    let Some(value) = value else { return };
    let text = field(world, value)
        .and_then(|f| world.get::<EditableText>(f))
        .map(|t| t.value().to_string())
        .unwrap_or_default();
    // A size that follows the hand is a measurement, not what was typed.
    let text = match value {
        Value::Size(_) => rounded(text),
        _ => text,
    };
    let name = title(world);
    for (line, want) in [(title_line, name), (value_line, text)] {
        if let Some(mut t) = world.get_mut::<Text>(line)
            && t.0 != want
        {
            t.0 = want;
        }
    }
}

fn on_key(a: On<Activate>, names: Query<&Name>, mut commands: Commands) {
    if let Some(id) = names
        .get(a.entity)
        .ok()
        .and_then(|n| n.as_str().strip_prefix("vr-pad-"))
    {
        let id = id.to_owned();
        commands.queue(move |world: &mut World| press(world, &id));
    }
}

/// Puts the caret in the value, all of it selected, so that what is typed replaces it.
fn take_up(world: &mut World, value: Value) {
    match value {
        Value::Focused(_) => {}
        Value::Size(b) => cadrs_ui::quick_dim_start_editing(world, b),
        Value::Dialog(_, f) => {
            if let Some(mut t) = world.get_mut::<EditableText>(f) {
                t.queue_edit(TextEdit::SelectAll);
            }
            world
                .resource_mut::<InputFocus>()
                .set(f, FocusCause::Pressed);
        }
    }
}

fn press(world: &mut World, id: &str) {
    let Some(value) = value(world) else { return };
    let named = |code: KeyCode, logical: Key| KeySpec {
        code,
        logical,
        text: None,
    };
    let key = match id {
        "abc" => {
            take_up(world, value);
            world.resource_mut::<KeyboardShown>().by_hand = Some(true);
            return;
        }
        // OK on a dialog whose number was left as it is takes the feature as it is.
        "ok" if matches!(value, Value::Dialog(..)) => {
            if let Value::Dialog(entity, _) = value {
                world.trigger(FeatureDialogAccept { entity });
            }
            return;
        }
        "ok" => named(KeyCode::Enter, Key::Enter),
        "next" => named(KeyCode::Tab, Key::Tab),
        "escape" => named(KeyCode::Escape, Key::Escape),
        "backspace" => named(KeyCode::Backspace, Key::Backspace),
        _ => {
            take_up(world, value);
            if let Some(c) = id.chars().next() {
                world.resource_mut::<VrKeys>().char(c);
            }
            return;
        }
    };
    // (✕ on a value not typed in yet is the tool's: it drops the shape, as Esc does.)
    if id != "escape" {
        take_up(world, value);
    }
    world.resource_mut::<VrKeys>().tap(key);
}

/// Speech goes into the value the pad is for (its field ready for it), if there is one.
pub fn dictate_into(world: &mut World) -> Option<Entity> {
    if !world.contains_resource::<Pad>() {
        return None;
    }
    let value = value(world)?;
    take_up(world, value);
    field(world, value)
}
