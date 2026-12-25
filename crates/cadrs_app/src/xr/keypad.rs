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
use bevy::ui::InteractionDisabled;
use cadrs_harness::keys::KeySpec;
use cadrs_sketch::DimensionKind;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::prelude::*;
use cadrs_ui::{
    DimEditField, FeatureDialogAccept, FeatureDialogState, NumberFieldEdit, QuickDimField,
};

use super::keyboard::{KeyboardShown, VrKeys};
use super::{SideInterface, Station, vr_on};
use crate::sketch_typed::{Measure, TypedBox};

/// The pad: its image's size gives a key 90 px, nearly 4 cm in the room, wider than a hand's
/// tremor at that distance several times over.
pub(super) const PAD: SideInterface = SideInterface {
    name: "vr-pad",
    pixels: UVec2::new(410, 736),
    width: 0.17,
    layer: 15,
    order: super::EYE_ORDER - 3,
    station: Station {
        ahead: 0.48,
        beside: 0.41,
        below: 0.36,
    },
};
const KEY: f32 = 90.0;
const GAP: f32 = 8.0;
const KEY_FONT: f32 = 32.0;
const WORD_FONT: f32 = 22.0;
const TITLE_FONT: f32 = 20.0;
const VALUE_FONT: f32 = 34.0;
/// A line's height, of its font's size (Bevy's).
const LINE: f32 = 1.2;

/// The keys, row by row, by what follows `vr-pad-` in their names.
const ROWS: [[&str; 4]; 6] = [
    ["7", "8", "9", "backspace"],
    ["4", "5", "6", "-"],
    ["1", "2", "3", "+"],
    ["0", ".", "/", "*"],
    ["mm", "in", "deg", "#"],
    ["abc", "clear", "next", "ok"],
];
/// The keys that say what a number is in: they go after it, in place of the unit there.
const UNITS: [&str; 3] = ["mm", "in", "deg"];
/// How long a number rests before the model shows it (s): the pause after a digit that another
/// doesn't follow.
const REST: f32 = 0.5;

/// The value the pad types into.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Value {
    /// A field with the focus.
    Focused(Entity),
    /// A dimension's open value that has lost the focus (its own box was pulled on): its field.
    Open(Entity),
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
    ok: Entity,
    next: Entity,
    /// The field being typed in, with what it held before.
    was: Option<(Entity, String)>,
    /// What is in it now and since when (s), until the model has been shown it.
    typed: Option<(String, f32)>,
    /// The undo step the number being typed has made: showing it further along goes into it, so
    /// that one Undo takes back the number and not its last digit.
    step: Option<u64>,
    /// The field whose number was asked for and is still up: it can't be, and the next digit
    /// begins another.
    refused: Option<Entity>,
    /// Undo was asked for with this number up: for so many frames more it follows the model.
    follows: Option<(Entity, u8)>,
}

/// How many frames it takes a dialog to show what the model has come back to.
const FOLLOWS: u8 = 4;

/// How far (m) the panel's inner edge is to the side of the middle.
#[cfg(test)]
pub(super) fn inner_edge() -> f32 {
    PAD.inner_edge()
}

pub(super) fn build(app: &mut App) {
    app.add_systems(PostStartup, spawn.run_if(vr_on))
        .add_systems(
            Update,
            show.run_if(resource_exists::<Pad>)
                .after(super::input::Systems),
        )
        .add_observer(on_key)
        .add_observer(on_refused_ok);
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
    // (As tall empty as with a number in it: the keys under it stay where they are.)
    // (And the title has three lines, for why a value can't be.)
    for (e, height) in [(title, TITLE_FONT * 3.0), (value, VALUE_FONT)] {
        if let Some(mut n) = world.get_mut::<Node>(e) {
            n.height = Val::Px(height * LINE);
            n.flex_shrink = 0.0;
        }
    }
    if let Some(mut l) = world.get_mut::<TextLayout>(title) {
        *l = TextLayout::new(Justify::Left, LineBreak::WordBoundary);
    }
    let (mut ok, mut next) = (ui, ui);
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
                "clear" => tr("vr-pad-clear"),
                "deg" => "°".to_string(),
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
                _ => key,
            };
            let e = world.spawn((key.build(&theme), ChildOf(r))).id();
            match id {
                "ok" => ok = e,
                "next" => next = e,
                _ => {}
            }
            if let Some(mut n) = world.get_mut::<Node>(e) {
                n.height = Val::Px(KEY);
            }
            let size = if matches!(id, "next" | "ok" | "abc" | "clear") {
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
        ok,
        next,
        was: None,
        typed: None,
        step: None,
        refused: None,
        follows: None,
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
    let edited = world
        .get_resource::<crate::sketch_dimension::DimensionEditor>()
        .and_then(|e| e.open);
    if let Some(f) = edited.and_then(|o| field_of(world, o.entity)) {
        return Some(Value::Open(f));
    }
    if let Some(open) = world.resource::<TypedBox>().open {
        return Some(Value::Size(open.entity));
    }
    let dialog = super::shelf::dialog(world)?;
    first_number(world, dialog).map(|f| Value::Dialog(dialog, f))
}

/// The field of a dimension's editor.
fn field_of(world: &World, editor: Entity) -> Option<Entity> {
    let mut stack = vec![editor];
    while let Some(e) = stack.pop() {
        if world.get::<DimEditField>(e).is_some() {
            return Some(e);
        }
        if let Some(c) = world.get::<Children>(e) {
            stack.extend(c.iter());
        }
    }
    None
}

/// The first number shown in a dialog that can be typed in.
fn first_number(world: &World, dialog: Entity) -> Option<Entity> {
    numbers(world, dialog).next()
}

/// There is another value than this one: the shape's next size (after the last, the first
/// again), or another number in the dialog. (With one alone, "Next" would be a second OK.)
fn has_next(world: &mut World, value: Value) -> bool {
    if let Some(open) = world.resource::<TypedBox>().open {
        let d = world.resource::<crate::sketch_tools::SketchDraw>();
        return open.field() > 0 || crate::sketch_typed::fields(d.state, d.square).len() > 1;
    }
    match value {
        Value::Dialog(d, _) => numbers(world, d).nth(1).is_some(),
        Value::Focused(_) => {
            super::shelf::dialog(world).is_some_and(|d| numbers(world, d).nth(1).is_some())
        }
        Value::Open(_) | Value::Size(_) => false,
    }
}

/// The size open is the last of its shape's, and not the only one.
fn returns(world: &World) -> bool {
    let d = world.resource::<crate::sketch_tools::SketchDraw>();
    let sizes = crate::sketch_typed::fields(d.state, d.square).len();
    let open = world.resource::<TypedBox>().open;
    open.is_some_and(|o| o.field() > 0 && o.field() + 1 == sizes)
}

/// The numbers shown in a dialog that can be typed in, from the top.
fn numbers(world: &World, dialog: Entity) -> impl Iterator<Item = Entity> {
    let mut stack = vec![dialog];
    std::iter::from_fn(move || {
        while let Some(e) = stack.pop() {
            let shown = world.get::<InheritedVisibility>(e).is_none_or(|v| v.get())
                && world
                    .get::<Node>(e)
                    .is_none_or(|n| n.display != Display::None);
            if !shown {
                continue;
            }
            if world.get::<NumberFieldEdit>(e).is_some()
                && world.get::<InteractionDisabled>(e).is_none()
            {
                return Some(e);
            }
            if let Some(c) = world.get::<Children>(e) {
                stack.extend(c.iter().rev());
            }
        }
        None
    })
}

/// The field whose text the pad shows.
fn field(world: &World, value: Value) -> Option<Entity> {
    match value {
        Value::Focused(f) | Value::Open(f) | Value::Dialog(_, f) => Some(f),
        Value::Size(b) => world
            .get::<Children>(b)?
            .iter()
            .find(|c| world.get::<QuickDimField>(*c).is_some()),
    }
}

/// The words beside a dialog's number: "Depth".
fn label(world: &World, field: Entity) -> Option<String> {
    let &NumberFieldEdit(row) = world.get::<NumberFieldEdit>(field)?;
    let mut stack = vec![row];
    while let Some(e) = stack.pop() {
        if e == field {
            return None;
        }
        if let Some(t) = world.get::<Text>(e).filter(|t| !t.0.trim().is_empty()) {
            return Some(t.0.clone());
        }
        if let Some(c) = world.get::<Children>(e) {
            stack.extend(c.iter().rev());
        }
    }
    None
}

/// What the value is called: the size being drawn, a dimension, or the dialog it is in.
fn title(world: &mut World, on: Option<Entity>) -> String {
    // (A slot's width is kept as the diameter of its ends.)
    if super::shelf::asks_slot_width(world) {
        return tr("sheet-measure-width");
    }
    if let Some(open) = world.resource::<TypedBox>().open {
        // (Drawn round the circle, a polygon is wider than its diameter.)
        let inside = world
            .get_resource::<crate::sketch::ActiveSketchTool>()
            .is_some_and(|t| t.tool == crate::sketch::SketchTool::Polygon);
        return tr(match open.measure() {
            Measure::Diameter if inside => "vr-pad-inner-circle",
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
    // A dialog's number goes by its label there.
    if let Some(label) = on.and_then(|f| label(world, f)) {
        return label;
    }
    let edited = world
        .get_resource::<crate::sketch_dimension::DimensionEditor>()
        .and_then(|e| e.open)
        .map(|o| o.id);
    // (The first size typed in a sketch scales all of it.)
    if super::shelf::scales_all(world) {
        return tr("vr-pad-first");
    }
    let edited = edited
        .or_else(|| {
            use crate::sketch_tools::{QuickDimFlow, QuickDimTarget};
            match world.get_resource::<QuickDimFlow>()?.open.as_ref()?.target {
                QuickDimTarget::Dim(id) => Some(id),
                _ => None,
            }
        })
        .and_then(|id| {
            Some(
                crate::sketch_tools::world_sketch(world)?
                    .dimensions
                    .get(id)?
                    .kind,
            )
        });
    if let Some(kind) = edited {
        return tr(match kind {
            DimensionKind::Radius { .. } => "model-radius",
            DimensionKind::Diameter { .. } | DimensionKind::Diametral { .. } => "model-diameter",
            DimensionKind::Aligned { .. } => "model-length",
            DimensionKind::Horizontal { .. } => "sheet-measure-width",
            DimensionKind::Vertical { .. } => "model-height",
            DimensionKind::PointLine { .. }
            | DimensionKind::LineCircle { .. }
            | DimensionKind::PointCircle { .. }
            | DimensionKind::CircleCircle { .. }
            | DimensionKind::OriginAligned { .. } => "common-distance",
            DimensionKind::Angle { .. } | DimensionKind::ArcAngle { .. } => "common-angle",
            DimensionKind::Offset { .. } => "common-distance",
            _ => "common-dimension",
        });
    }
    if let Some(d) = super::shelf::dialog(world)
        && let Some(s) = world.get::<FeatureDialogState>(d)
    {
        return s.title.clone();
    }
    // (How far off a copy goes.)
    let offset = world.resource::<crate::sketch::ActiveSketchTool>().tool
        == crate::sketch::SketchTool::Offset;
    tr(if offset {
        "common-distance"
    } else {
        "common-dimension"
    })
}

/// A measured number to the micrometre: "4.99999" is 5 to a hand.
fn rounded(text: String) -> String {
    const PER_MM: f64 = 1000.0;
    let (number, unit) = match text.split_once(' ') {
        Some((n, u)) if u.chars().all(char::is_alphabetic) => (n, Some(u)),
        _ => (text.as_str(), None),
    };
    let Ok(v) = number.parse::<f64>() else {
        return text;
    };
    let v = (v * PER_MM).round() / PER_MM;
    unit.map_or(v.to_string(), |u| format!("{v} {u}"))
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
    let Some(value) = value else {
        world.resource_mut::<Pad>().was = None;
        return;
    };
    let on = field(world, value);
    if let Some(on) = on {
        follow_model(world, on);
    }
    // (A pull on the board or the shelf asks for the number too.)
    let refusal = world.get_resource_ref::<crate::refusal::Refusal>();
    if refusal.is_some_and(|r| r.is_changed() && r.why.is_some() && !r.note) {
        world.resource_mut::<Pad>().refused = on;
    }
    let text = on
        .and_then(|f| world.get::<EditableText>(f))
        .map(|t| t.value().to_string())
        .unwrap_or_default();
    if let Some(on) = on {
        remember(world, value, on, &text);
    }
    // The extrude's arrow is being pulled: how far, as it goes.
    let text = super::arrow::pulled_to(world).unwrap_or(text);
    // A size that follows the hand is a measurement, not what was typed.
    let text = match value {
        Value::Size(_) => rounded(text),
        // (Nor is what a field opened with.)
        Value::Focused(_)
            if world
                .resource::<Pad>()
                .was
                .as_ref()
                .is_some_and(|(_, w)| *w == text) =>
        {
            rounded(text)
        }
        _ => text,
    };
    // OK takes a dialog as it is when nothing is being typed: it is lit when that can be done.
    // While a number is typed it is lit too, until the dialog has seen it and can't take it.
    let seen = |t: &str| {
        let typed = &world.resource::<Pad>().typed;
        typed
            .as_ref()
            .is_some_and(|(s, at)| s == t && at.is_infinite())
    };
    let ok = match value {
        Value::Dialog(d, _) => super::shelf::acceptable(world, d),
        _ if super::shelf::lacks_pick(world) || names_variable(world) => false,
        _ if unbegun(&text) => false,
        Value::Focused(_) if seen(&text) => {
            super::shelf::dialog(world).is_none_or(|d| super::shelf::acceptable(world, d))
        }
        _ => true,
    };
    let next = ok && has_next(world, value);
    let p = world.resource::<Pad>();
    for (button, on) in [(p.ok, ok), (p.next, next)] {
        if world.get::<InteractionDisabled>(button).is_some() == on {
            let mut b = world.entity_mut(button);
            if on {
                b.remove::<InteractionDisabled>();
            } else {
                b.insert(InteractionDisabled);
            }
        }
    }
    let refused = super::shelf::refused_value(world);
    let theme = world.resource::<Theme>();
    let colour = if refused.is_some() {
        theme.danger
    } else {
        theme.muted_foreground
    };
    if let Some(mut c) = world.get_mut::<TextColor>(title_line) {
        c.set_if_neq(TextColor(colour));
    }
    let name = refused.unwrap_or_else(|| title(world, on));
    for (line, want) in [(title_line, name), (value_line, text)] {
        if let Some(mut t) = world.get_mut::<Text>(line)
            && t.0 != want
        {
            t.0 = want;
        }
    }
}

/// Notes what the field held before it was typed in, and shows the model a number that rests:
/// a dialog's feature follows what is typed before OK, and says so if it can't be made.
fn remember(world: &mut World, value: Value, on: Entity, text: &str) {
    let now = world.resource::<Time>().elapsed_secs();
    let fails = super::shelf::edited_fails(world);
    let mut pad = world.resource_mut::<Pad>();
    let typing = matches!(value, Value::Focused(_));
    let known = pad.was.as_ref().is_some_and(|(f, _)| *f == on);
    // (A size the feature can't be made with is nothing to go back to.)
    if !typing && known && fails {
        return;
    }
    if !typing || !known {
        pad.was = Some((on, text.to_string()));
        pad.typed = None;
        pad.step = None;
        if typing {
            crate::extrude_dialog::typing_begins(world);
        }
        return;
    }
    // (What is only half typed isn't shown, nor called wrong.)
    if unfinished(text) {
        pad.typed = None;
        return;
    }
    let held = pad.was.as_ref().is_some_and(|(_, w)| w == text);
    match &pad.typed {
        None if held => {}
        Some((t, since)) if t == text => {
            // (Nothing more follows a unit: what is no length is said at once.)
            let ends = UNITS.iter().any(|u| text.trim_end().ends_with(u));
            if !ends && now - since < REST {
                return;
            }
            // (Shown: not again until it changes.)
            pad.typed = Some((text.to_string(), f32::INFINITY));
            if let Some(&NumberFieldEdit(entity)) = world.get::<NumberFieldEdit>(on) {
                let step = |world: &World| {
                    world
                        .get_resource::<crate::ActiveDocument>()
                        .and_then(|d| d.history.last_step())
                };
                let before = step(world);
                world.trigger(cadrs_ui::NumberFieldCommit {
                    entity,
                    text: text.to_string(),
                    enter: false,
                });
                world.flush();
                let after = step(world);
                if after != before {
                    let onto = world.resource::<Pad>().step.filter(|s| Some(*s) == before);
                    let joined = onto.is_some_and(|s| {
                        world.resource_mut::<crate::ActiveDocument>().join_last(s)
                    });
                    if !joined {
                        world.resource_mut::<Pad>().step = after;
                    }
                }
            }
        }
        _ => pad.typed = Some((text.to_string(), now)),
    }
}

/// A pull on an OK that can't be: the number was refused.
fn on_refused_ok(
    click: On<bevy::picking::events::PointerClick>,
    pad: Option<Res<Pad>>,
    disabled: Query<(), With<InteractionDisabled>>,
    mut commands: Commands,
) {
    if pad.is_some_and(|p| p.ok == click.entity && disabled.contains(p.ok)) {
        commands.queue(|world: &mut World| {
            if let Some(Value::Focused(f)) = value(world) {
                world.resource_mut::<Pad>().refused = Some(f);
            }
        });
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
        Value::Open(f) | Value::Dialog(_, f) => {
            if let Some(mut t) = world.get_mut::<EditableText>(f) {
                t.queue_edit(TextEdit::SelectAll);
            }
            world
                .resource_mut::<InputFocus>()
                .set(f, FocusCause::Pressed);
        }
    }
}

/// Undo, with a number on the pad: what was typed goes, and with it what the model showed of it.
/// The pad has the model's number again, and the next digit begins another. True when that is
/// what there was to take back.
pub(super) fn take_back(world: &mut World) -> bool {
    if !world.contains_resource::<Pad>() {
        return false;
    }
    let Some(value) = value(world) else {
        return false;
    };
    let editor = world
        .get_resource::<crate::sketch_dimension::DimensionEditor>()
        .and_then(|e| e.open.map(|o| (o.id, e.placed.is_some())));
    let begun = world.resource::<Pad>().was.clone();
    let back_to = |world: &mut World, text: String| {
        let says = tr_with("vr-shelf-number-back", &[("size", &rounded(text))]);
        crate::refusal::note(world, says);
    };
    if let Some((id, placed)) = editor {
        // (One just placed is taken away.)
        if !placed {
            let text = begun.map(|(_, text)| text).unwrap_or_default();
            crate::sketch_dimension::leave_as_it_was(world, id);
            back_to(world, text);
        }
        return !placed;
    }
    let Value::Focused(f) = value else {
        return false;
    };
    let text = world.get::<EditableText>(f).map(|t| t.value().to_string());
    let typed = begun.filter(|(of, was)| *of == f && Some(was) != text.as_ref());
    if let Some(open) = world.resource::<TypedBox>().open {
        // (The size typed for a shape before the shape itself, the last one first.)
        if cadrs_ui::quick_dim_typed_text(world, open.entity).is_some() {
            crate::sketch_typed::clear_box(world);
            return true;
        }
        if open.field() > 0 {
            crate::sketch_typed::go_back(world);
            return true;
        }
        return false;
    }
    if world.get::<QuickDimField>(f).is_some() {
        if typed.is_some() {
            clear(world, value);
        }
        return typed.is_some();
    }
    if world.get::<NumberFieldEdit>(f).is_none() {
        return false;
    }
    let step = world.resource::<Pad>().step;
    let last = world
        .get_resource::<crate::ActiveDocument>()
        .and_then(|d| d.history.last_step());
    // (Something else was changed since: that goes first, and the number stays.)
    let since = step.is_some() && step != last;
    if typed.is_some() && since {
        return false;
    }
    if typed.is_some() && step.is_some() {
        crate::document::undo_step(world);
    }
    let mut pad = world.resource_mut::<Pad>();
    pad.follows = Some((f, FOLLOWS));
    (pad.was, pad.typed, pad.step, pad.refused) = (None, None, None, None);
    let done = typed.is_some();
    if let Some((_, was)) = typed {
        back_to(world, was);
    }
    done
}

/// There is a number to take back: one is typed, or a size there already is open.
pub(super) fn can_take_back(world: &mut World) -> bool {
    if !world.contains_resource::<Pad>() {
        return false;
    }
    let editor = world.get_resource::<crate::sketch_dimension::DimensionEditor>();
    if let Some(e) = editor.filter(|e| e.open.is_some()) {
        return e.placed.is_none();
    }
    let Some(Value::Focused(f)) = value(world) else {
        return false;
    };
    // (With nothing typed, Undo takes back the start of the shape.)
    if world.resource::<TypedBox>().open.is_some() {
        return true;
    }
    let text = world.get::<EditableText>(f).map(|t| t.value().to_string());
    let was = world.resource::<Pad>().was.as_ref();
    was.is_some_and(|(of, was)| *of == f && Some(was) != text.as_ref())
}

/// Undo was asked for: the number being typed in is the model's, all of it selected.
fn follow_model(world: &mut World, on: Entity) {
    let Some((f, left)) = world.resource::<Pad>().follows else {
        return;
    };
    let mut pad = world.resource_mut::<Pad>();
    pad.follows = (left > 0).then(|| (f, left.saturating_sub(1)));
    (pad.was, pad.typed) = (None, None);
    let Some(&NumberFieldEdit(row)) = world.get::<NumberFieldEdit>(f).filter(|_| f == on) else {
        world.resource_mut::<Pad>().follows = None;
        return;
    };
    let Some(mut state) = world.get_mut::<cadrs_ui::NumberFieldState>(row) else {
        return;
    };
    state.error = false;
    let text = state.text.clone();
    if world
        .get::<EditableText>(f)
        .is_some_and(|t| t.value() != text)
    {
        retype(world, f, &text, true);
    }
}

fn press(world: &mut World, id: &str) {
    let Some(value) = value(world) else { return };
    let on = field(world, value);
    let refused = {
        let mut pad = world.resource_mut::<Pad>();
        // (Answered, the value goes, and its field with it.)
        let asked = matches!(id, "ok" | "next").then_some(on).flatten();
        std::mem::replace(&mut pad.refused, asked).is_some_and(|f| Some(f) == on)
    };
    let named = |code: KeyCode, logical: Key| KeySpec {
        code,
        logical,
        text: None,
    };
    let key = match id {
        "abc" => {
            take_up(world, value);
            // (Again, and it goes: it stands before the part.)
            let mut k = world.resource_mut::<KeyboardShown>();
            if k.by_hand == Some(true) {
                *k = default();
            } else {
                letters(world, value);
            }
            return;
        }
        "clear" => {
            clear(world, value);
            return;
        }
        _ if UNITS.contains(&id) => {
            let Some(f) = field(world, value) else { return };
            let text = world
                .get::<EditableText>(f)
                .map(|t| t.value().to_string())
                .unwrap_or_default();
            let text = if matches!(value, Value::Size(_)) {
                rounded(text)
            } else {
                text
            };
            take_up(world, value);
            retype(world, f, &in_unit(&text, id), false);
            return;
        }
        // OK on a dialog whose number was left as it is takes the feature as it is.
        "ok" if matches!(value, Value::Dialog(..)) => {
            if let Value::Dialog(entity, _) = value {
                world.trigger(FeatureDialogAccept { entity });
            }
            return;
        }
        // After a shape's last size comes its first again: a width was typed wrong.
        "next" if returns(world) => {
            crate::sketch_typed::go_back(world);
            return;
        }
        // A unit went in at one press, and comes out at one.
        "backspace" if let Some((f, text)) = without_unit(world, on) => {
            take_up(world, value);
            retype(world, f, &text, false);
            return;
        }
        "ok" => named(KeyCode::Enter, Key::Enter),
        "next" => named(KeyCode::Tab, Key::Tab),
        "backspace" => named(KeyCode::Backspace, Key::Backspace),
        _ => {
            take_up(world, value);
            // (After a refused 30, a 5 made 305.)
            if refused && let Some(mut t) = on.and_then(|f| world.get_mut::<EditableText>(f)) {
                t.queue_edit(TextEdit::SelectAll);
            }
            if let Some(c) = id.chars().next() {
                world.resource_mut::<VrKeys>().char(c);
            }
            // (A variable's name follows.)
            if id == "#" {
                letters(world, value);
            }
            return;
        }
    };
    take_up(world, value);
    world.resource_mut::<VrKeys>().tap(key);
}

/// The keyboard comes up for the letters of `value`, and goes with it.
fn letters(world: &mut World, value: Value) {
    let f = field(world, value);
    let mut k = world.resource_mut::<KeyboardShown>();
    k.by_hand = Some(true);
    k.for_value = f;
}

/// `text` in place of what the field holds, all of it selected if `selected`.
fn retype(world: &mut World, field: Entity, text: &str, selected: bool) {
    if let Some(mut t) = world.get_mut::<EditableText>(field) {
        t.queue_edit(TextEdit::SelectAll);
        t.queue_edit(TextEdit::Insert(text.into()));
        if selected {
            t.queue_edit(TextEdit::SelectAll);
        }
    }
}

/// The number being typed was set another way: the pad has `text` for it, all of it selected.
/// (A field not being typed in follows the model by itself.)
pub(super) fn follow(world: &mut World, text: &str) {
    if let Some(Value::Focused(f)) = value(world) {
        retype(world, f, text, true);
    }
}

/// `text` with its number in `unit`, in place of the unit it had.
fn in_unit(text: &str, unit: &str) -> String {
    let number =
        text.trim_end_matches(|c: char| c.is_alphabetic() || matches!(c, '°' | '"' | '\'' | ' '));
    format!("{number} {unit}")
}

/// The field `on` and its text without the unit at its end, if it has one.
fn without_unit(world: &World, on: Option<Entity>) -> Option<(Entity, String)> {
    let on = on?;
    let text = world.get::<EditableText>(on)?.value().to_string();
    let number = UNITS
        .iter()
        .find_map(|u| text.trim_end().strip_suffix(u))?
        .trim_end();
    // (Not the end of a variable's name.)
    let numeric = number.ends_with(|c: char| c.is_ascii_digit() || matches!(c, '.' | ')'));
    numeric.then(|| (on, number.to_string()))
}

/// Empties the value, to type another. What was typed for a shape being drawn, or for a size
/// just drawn, goes: it is what the hand gives again.
fn clear(world: &mut World, value: Value) {
    // (This size alone: Esc forgets the shape's others too.)
    if world.resource::<TypedBox>().open.is_some() {
        crate::sketch_typed::clear_box(world);
        return;
    }
    // (A dialog's number has let the focus go once OK was refused.)
    let (Value::Focused(f) | Value::Open(f) | Value::Dialog(_, f)) = value else {
        return;
    };
    if world.get::<QuickDimField>(f).is_some() {
        let esc = KeySpec {
            code: KeyCode::Escape,
            logical: Key::Escape,
            text: None,
        };
        world.resource_mut::<VrKeys>().tap(esc);
        return;
    }
    take_up(world, value);
    retype(world, f, "", false);
    // (Shown red when it was refused: nothing is wrong with nothing.)
    if let Some(&NumberFieldEdit(row)) = world.get::<NumberFieldEdit>(f)
        && let Some(mut s) = world.get_mut::<cadrs_ui::NumberFieldState>(row)
        && s.error
    {
        s.error = false;
    }
}

/// The number refused is 0.
pub(super) fn is_zero(world: &World) -> bool {
    let shown = world.get::<Text>(world.resource::<Pad>().value);
    shown.is_some_and(|t| {
        let number = t.0.trim_end_matches(|c: char| !c.is_ascii_digit());
        number.trim().parse::<f64>() == Ok(0.0)
    })
}

/// What is refused has a unit of the other kind: degrees for a length (true), or a length for an
/// angle (false).
pub(super) fn wrong_unit(world: &World) -> Option<bool> {
    let shown = world.get::<Text>(world.resource::<Pad>().value)?;
    let units = &world.get_resource::<crate::WorkspaceUnits>()?.0;
    use cadrs_sketch::units::Quantity;
    let reads = |as_a| units.eval(&shown.0, as_a).is_ok();
    match (reads(Quantity::Length), reads(Quantity::Angle)) {
        (false, true) => Some(true),
        (true, false) => Some(false),
        _ => None,
    }
}

/// A number is being typed that the model doesn't show yet: what is wrong with the one before is
/// not wrong with it.
pub(super) fn unshown(world: &World) -> bool {
    let typed = world.get_resource::<Pad>().and_then(|p| p.typed.as_ref());
    typed.is_some_and(|(_, since)| since.is_finite())
}

/// No digit of a number is typed yet: nothing, or its minus alone.
fn unbegun(text: &str) -> bool {
    text.trim().trim_start_matches(['-', '−']).is_empty()
}

/// More is to follow what is typed before it is a number: nothing is typed yet, or a 0 that a
/// point or a digit may follow, or it ends in a sign, a point or an open bracket.
fn unfinished(text: &str) -> bool {
    let text = text.trim();
    let open = text.matches('(').count() > text.matches(')').count();
    unbegun(text)
        || open
        || text.ends_with(['+', '-', '−', '*', '×', '/', '÷', '.', ','])
        || text
            .chars()
            .all(|c| matches!(c, '0' | '.' | ',' | '-' | '−'))
}

/// OK, pulled on the shelf, with a number half typed on the pad: the pad's OK says what is wrong
/// with it, and nothing is made with another. True when it was.
pub(super) fn ok_to_half_a_number(world: &mut World) -> bool {
    if !world.contains_resource::<Pad>() {
        return false;
    }
    let Some(Value::Focused(f)) = value(world) else {
        return false;
    };
    let half = world.get::<NumberFieldEdit>(f).is_some()
        && world
            .get::<EditableText>(f)
            .is_some_and(|t| unfinished(t.value().as_ref()));
    if half {
        press(world, "ok");
    }
    half
}

/// The number pad's field stands empty: a number is to be typed before OK.
pub(super) fn waits(world: &World) -> bool {
    let on = world
        .get_resource::<InputFocus>()
        .and_then(InputFocus::get)
        .filter(|f| world.get::<NumberFieldEdit>(*f).is_some());
    let blank = |f: Entity| {
        world
            .get::<EditableText>(f)
            .is_some_and(|t| unbegun(t.value().to_string().as_str()))
    };
    // (Emptied, then left for a pick on the part: it is still to be typed.)
    let left = || {
        let was = world.get_resource::<Pad>()?.was.as_ref()?.0;
        let NumberFieldEdit(row) = *world.get::<NumberFieldEdit>(was)?;
        world
            .get::<cadrs_ui::NumberFieldState>(row)?
            .error
            .then_some(was)
    };
    on.or_else(left).is_some_and(blank)
}

/// What is typed ends in the # of a variable whose name is to follow.
pub(super) fn names_variable(world: &World) -> bool {
    let on = world.get_resource::<InputFocus>().and_then(InputFocus::get);
    on.filter(|f| world.get::<NumberFieldEdit>(*f).is_some())
        .and_then(|f| world.get::<EditableText>(f))
        .is_some_and(|t| t.value().to_string().trim_end().ends_with('#'))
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A number half typed is not one that can't be: every beginning of these is a number that is
    /// not zero, or more is to follow.
    #[test]
    fn half_a_number_is_not_wrong() {
        for whole in ["0.5", "15+5", "-0.25", "(1+2)*3", "10/4", "1.05"] {
            assert!(!unfinished(whole), "{whole}");
            for n in 0..whole.len() {
                let part = &whole[..n];
                let number = part.parse::<f64>().is_ok_and(|v| v != 0.0);
                let sum = part.contains(['+', '*', '/'])
                    && part.ends_with(|c: char| c.is_ascii_digit() || c == ')');
                assert!(unfinished(part) || number || sum, "{part}");
            }
        }
        assert!(!unfinished("0 mm") && !unfinished("100"));
    }

    /// A unit key gives the number that unit, whatever it had; a formula keeps all but the unit
    /// at its end.
    #[test]
    fn a_unit_replaces_the_unit() {
        for text in ["12.5", "12.5 mm", "12.5mm", "12.5 in ", "12.5 \""] {
            assert_eq!(in_unit(text, "in"), "12.5 in");
        }
        assert_eq!(in_unit("45°", "deg"), "45 deg");
        assert_eq!(in_unit("10 mm + 5", "mm"), "10 mm + 5 mm");
    }

    #[test]
    fn a_measured_size_is_shown_to_the_micrometre() {
        assert_eq!(rounded("4.99999".into()), "5");
        assert_eq!(rounded("12.3456".into()), "12.346");
        assert_eq!(rounded("23.09401 mm".into()), "23.094 mm");
        assert_eq!(rounded("#width".into()), "#width");
        assert_eq!(rounded("10.12345 + 5".into()), "10.12345 + 5");
    }
}
