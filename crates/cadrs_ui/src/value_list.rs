//! A text field's list of remembered values: once something is typed in the field (or Down is
//! pressed in it), the values that match what it holds show under it, those starting with it
//! first, ignoring case, in the owner's order (most recently used first). Up/Down move the
//! highlight, Enter or a click puts the highlighted value in place of the text, Esc closes the
//! list. Each row's × forgets its value: the row goes and [`ValueForget`] tells the owner.
//!
//! - [`ValueList`] goes on the field (the entity with the `EditableText`, a [`crate::TextInput`]'s
//!   `<name>-field`): the values offered and which of the field's ancestors the list opens under.
//! - While a list is open, Esc is its own: [`crate::Dialog`] doesn't close on it ([`EscapeTaken`]).
//! - The list is a popover over everything (not clipped by a dialog's scroll area).
//!
//! Names, for a list named `<name>`: the list `<name>-values`, its rows `<name>-value-<i>` and
//! their × `<name>-value-<i>-forget`, `i` counted from the top.

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{AcquireFocus, FocusCause, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy::text::{EditableText, FontWeight, TextEdit};
use bevy::ui::OverrideClip;
use bevy::ui_widgets::popover::{Popover, PopoverAlign, PopoverPlacement, PopoverSide};

use crate::icon::icon;
use crate::shortcut_key::ShortcutKey;
use crate::theme::Theme;
use crate::z;

pub struct ValueListPlugin;

impl Plugin for ValueListPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EscapeTaken>()
            .add_observer(on_key)
            .add_observer(on_row_click)
            .add_observer(on_forget_click)
            .add_observer(on_row_over)
            .add_observer(keep_focus_in_list)
            .add_systems(Update, update_lists)
            .add_systems(PostUpdate, show_lists.before(bevy::ui::UiSystems::Prepare))
            .add_systems(Last, |mut e: ResMut<EscapeTaken>| e.0 = false);
    }
}

/// A row's × was pressed: the value is gone from the field's [`ValueList`], and the owner
/// forgets it too. Targets the field and bubbles.
#[derive(EntityEvent, Clone, Debug)]
#[entity_event(propagate, auto_propagate)]
pub struct ValueForget {
    pub entity: Entity,
    pub value: String,
}

/// Esc was taken this frame (it closed a value list, or left a field whose text it dropped), so
/// whatever else reads it (a dialog's close) leaves it.
#[derive(Resource, Default, Debug)]
pub struct EscapeTaken(pub bool);

/// A field's list of remembered values (on the entity with its `EditableText`).
#[derive(Component, Debug, Clone, PartialEq)]
pub struct ValueList {
    /// The values offered, in the order they're listed in (the owner may change them).
    pub values: Vec<String>,
    /// The list opens under the field's ancestor this many levels up (0: the field).
    under: usize,
    /// Its nodes' names start with this; the field's name if empty.
    name: String,
    /// The list's least width (a percentage would be of the window: it is laid out over all).
    min_width: f32,
    state: State,
    /// The list's node, while it is open.
    node: Option<Entity>,
}

#[derive(Debug, Clone, Default, PartialEq)]
struct State {
    /// The field's text as last seen while it had the keyboard (`None`: it hasn't).
    seen: Option<String>,
    /// Typing (or Down) opened it; Esc, a pick or leaving the field close it.
    open: bool,
    /// The values listed (indices into [`ValueList::values`]).
    rows: Vec<usize>,
    /// The highlighted row, if any (Enter picks only a highlighted one).
    hi: Option<usize>,
    /// A value was just put in: the list stays closed on the text that makes.
    closing: bool,
}

impl ValueList {
    pub fn new(values: Vec<String>) -> Self {
        Self {
            values,
            under: 0,
            name: String::new(),
            min_width: LIST_MIN_WIDTH,
            state: State::default(),
            node: None,
        }
    }

    /// Opens the list under the field's ancestor `levels` up (1: a text input's frame).
    pub fn under(mut self, levels: usize) -> Self {
        self.under = levels;
        self
    }

    /// Names the list's nodes `{name}-values`, `{name}-value-<i>` (the field's name by default).
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Makes the list at least `px` wide (the field's width, so its edges line up).
    pub fn min_width(mut self, px: f32) -> Self {
        self.min_width = px;
        self
    }

    /// The list is showing.
    pub fn is_open(&self) -> bool {
        self.state.open && !self.state.closing && !self.state.rows.is_empty()
    }
}

/// The most values a list shows, its row height, its narrowest by default and its widest.
const LIST_MAX: usize = 10;
const LIST_MIN_WIDTH: f32 = 200.0;
const LIST_ROW: f32 = 24.0;
const LIST_MAX_WIDTH: f32 = 480.0;

/// The values matching `typed` (ignoring case): those starting with it, then those containing
/// it, each in the given order, at most [`LIST_MAX`]; a value that is the whole text isn't one.
fn matching(values: &[String], typed: &str) -> Vec<usize> {
    let typed = typed.trim().to_lowercase();
    let lower: Vec<String> = values.iter().map(|v| v.to_lowercase()).collect();
    let starts = (0..values.len()).filter(|&i| lower[i].starts_with(&typed));
    let contains =
        (0..values.len()).filter(|&i| !lower[i].starts_with(&typed) && lower[i].contains(&typed));
    starts
        .chain(contains)
        .filter(|&i| lower[i] != typed)
        .take(LIST_MAX)
        .collect()
}

/// The highlighted value, in place of the field's text; the list closes.
fn pick(list: &mut ValueList, text: &mut EditableText) {
    let s = &mut list.state;
    if let Some(v) =
        s.hi.and_then(|h| s.rows.get(h))
            .and_then(|&i| list.values.get(i))
    {
        text.queue_edit(TextEdit::SelectAll);
        text.queue_edit(TextEdit::Insert(v.clone().into()));
        s.closing = true;
    }
    s.open = false;
}

fn on_key(
    mut ev: On<FocusedInput<KeyboardInput>>,
    mut q_field: Query<(&mut ValueList, &mut EditableText)>,
    mut taken: ResMut<EscapeTaken>,
    mut commands: Commands,
) {
    let field = ev.focused_entity;
    let Ok((mut list, mut text)) = q_field.get_mut(field) else {
        return;
    };
    if ev.input.state != ButtonState::Pressed || text.is_composing() {
        return;
    }
    let code = ev.input.shortcut_code();
    let open = list.is_open();
    let n = list.state.rows.len();
    let s = &mut list.state;
    match code {
        KeyCode::ArrowDown | KeyCode::ArrowUp => {
            if !open {
                if code == KeyCode::ArrowUp || s.closing {
                    return;
                }
                s.open = true;
                s.hi = Some(0);
            } else {
                s.hi = Some(match (s.hi, code == KeyCode::ArrowDown) {
                    (None, true) => 0,
                    (None, false) => n - 1,
                    (Some(h), true) => (h + 1) % n,
                    (Some(h), false) => (h + n - 1) % n,
                });
            }
            // The text input moves the caret to the line's start or end on these: not here.
            commands.queue(move |world: &mut World| {
                if let Some(mut t) = world.get_mut::<EditableText>(field) {
                    t.pending_edits
                        .retain(|e| !matches!(e, TextEdit::Up(_) | TextEdit::Down(_)));
                }
            });
            ev.propagate(false);
        }
        KeyCode::Enter | KeyCode::NumpadEnter if open && s.hi.is_some() => {
            pick(&mut list, &mut text);
            ev.propagate(false);
        }
        KeyCode::Escape if open => {
            s.open = false;
            taken.0 = true;
            ev.propagate(false);
        }
        _ => {}
    }
}

/// Opens a field's list when its text changes while it has the keyboard, filtered by that
/// text; closes it when the field loses the keyboard.
fn update_lists(
    mut q_field: Query<(Entity, &EditableText, &mut ValueList)>,
    focus: Res<InputFocus>,
) {
    for (field, text, mut list) in &mut q_field {
        let mut s = list.state.clone();
        if focus.get() != Some(field) {
            s = State::default();
        } else if !text.is_composing() {
            let value = text.value().to_string();
            if s.closing {
                if text.pending_edits.is_empty() {
                    s.closing = false;
                    s.seen = Some(value.clone());
                }
            } else if s.seen.as_ref().is_some_and(|t| *t != value) {
                s.open = true;
                s.seen = Some(value.clone());
            } else if s.seen.is_none() {
                s.seen = Some(value.clone());
            }
            let rows = matching(&list.values, &value);
            if rows != s.rows {
                s.hi = None;
            }
            s.rows = rows;
        }
        if list.state != s {
            list.state = s;
        }
    }
}

/// A value list's node; points at its field.
#[derive(Component, Debug, Clone, Copy)]
pub struct ValueListNode(pub Entity);

/// A row of a value list: its field and place in the list.
#[derive(Component, Debug, Clone, Copy)]
struct ValueRow {
    field: Entity,
    index: usize,
}

/// A row's ×.
#[derive(Component, Debug, Clone, Copy)]
struct ForgetButton(ValueRow);

/// What a list shows, so its rows are rebuilt only when that changes.
#[derive(Component, Debug, Clone, PartialEq)]
struct Shown(Vec<String>);

/// Opens, fills and closes the lists of the fields whose lists changed.
fn show_lists(
    mut q_field: Query<(Entity, &mut ValueList, Option<&Name>), Changed<ValueList>>,
    q_parent: Query<&ChildOf>,
    q_children: Query<&Children>,
    q_shown: Query<&Shown>,
    mut q_row: Query<(&ValueRow, &mut BackgroundColor)>,
    theme: Res<Theme>,
    mut commands: Commands,
) {
    for (field, mut list, name) in &mut q_field {
        if !list.is_open() {
            if let Some(node) = list.bypass_change_detection().node.take() {
                commands.entity(node).try_despawn();
            }
            continue;
        }
        let label = match (&list.name, name) {
            (n, _) if !n.is_empty() => n.clone(),
            (_, Some(n)) => n.as_str().to_string(),
            _ => "field".to_string(),
        };
        let node = match list.node {
            Some(n) => n,
            None => {
                let mut under = field;
                for _ in 0..list.under {
                    under = q_parent.get(under).map_or(under, ChildOf::parent);
                }
                let n = commands
                    .spawn((
                        list_node(&theme, &label, field, list.min_width),
                        ChildOf(under),
                    ))
                    .id();
                list.bypass_change_detection().node = Some(n);
                n
            }
        };
        let want: Vec<String> = list
            .state
            .rows
            .iter()
            .map(|&i| list.values[i].clone())
            .collect();
        let hi = list.state.hi;
        let shown = Shown(want.clone());
        if q_shown.get(node).ok() != Some(&shown) {
            commands.entity(node).despawn_children().insert(shown);
            for (i, v) in want.iter().enumerate() {
                let r = ValueRow { field, index: i };
                commands.spawn((
                    row(&theme, format!("{label}-value-{i}"), r, hi == Some(i), v),
                    ChildOf(node),
                ));
            }
            continue;
        }
        // Same rows: only the highlight moved.
        for r in q_children.get(node).into_iter().flatten() {
            if let Ok((row, mut bg)) = q_row.get_mut(*r) {
                let want = if Some(row.index) == hi {
                    theme.menu_hover
                } else {
                    Color::NONE
                };
                bg.set_if_neq(BackgroundColor(want));
            }
        }
    }
}

/// A list's node: a popover under its parent (above it when there's no room below), over the
/// dialogs and not clipped by their scroll areas.
fn list_node(theme: &Theme, label: &str, field: Entity, min_width: f32) -> impl Bundle {
    let placement = |side| PopoverPlacement {
        side,
        align: PopoverAlign::Start,
        gap: 2.0,
    };
    (
        Name::new(format!("{label}-values")),
        ValueListNode(field),
        OverrideClip,
        Node {
            position_type: PositionType::Absolute,
            // Laid out up and left from the parent's bottom-right corner, so it doesn't make a
            // scroll area it sits in scrollable; the popover then moves it to its place.
            right: Val::Px(0.0),
            bottom: Val::Px(0.0),
            min_width: Val::Px(min_width),
            max_width: Val::Px(LIST_MAX_WIDTH),
            flex_direction: FlexDirection::Column,
            padding: UiRect::vertical(Val::Px(4.0)),
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::all(Val::Px(2.0)),
            ..default()
        },
        Popover {
            positions: vec![placement(PopoverSide::Bottom), placement(PopoverSide::Top)],
            window_margin: 4.0,
        },
        BackgroundColor(theme.popover),
        BorderColor::all(theme.border),
        BoxShadow::new(
            theme.shadow,
            Val::Px(0.0),
            Val::Px(2.0),
            Val::Px(0.0),
            Val::Px(6.0),
        ),
        GlobalZIndex(z::MENU),
    )
}

fn row(theme: &Theme, name: String, row: ValueRow, hi: bool, value: &str) -> impl Bundle {
    let font = theme.font(13.0, FontWeight::NORMAL);
    (
        Name::new(name.clone()),
        row,
        Node {
            height: Val::Px(LIST_ROW),
            padding: UiRect::new(Val::Px(8.0), Val::Px(4.0), Val::ZERO, Val::ZERO),
            column_gap: Val::Px(6.0),
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(if hi { theme.menu_hover } else { Color::NONE }),
        children![
            (
                Text::new(value),
                font,
                TextColor(theme.foreground),
                TextLayout::no_wrap(),
                Node {
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    overflow: Overflow::clip_x(),
                    ..default()
                },
                Pickable::IGNORE,
            ),
            (
                Name::new(format!("{name}-forget")),
                ForgetButton(row),
                Node {
                    width: Val::Px(18.0),
                    height: Val::Px(18.0),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                crate::Tooltip::new(crate::i18n::tr("ui-value-list-forget")),
                children![(
                    icon("close", 12.0, theme.muted_foreground),
                    Pickable::IGNORE
                )],
            ),
        ],
    )
}

/// A press in a list leaves the keyboard with the text field (the press would otherwise look for
/// something focusable up to the window, and the list would close before the click).
fn keep_focus_in_list(mut ev: On<AcquireFocus>, q_list: Query<(), With<ValueListNode>>) {
    if q_list.contains(ev.focused_entity) {
        ev.propagate(false);
    }
}

/// Gives `field` the keyboard back (a click in its list may have moved it).
fn refocus(commands: &mut Commands, field: Entity) {
    commands.queue(move |world: &mut World| {
        if let Some(mut focus) = world.get_resource_mut::<InputFocus>() {
            focus.set(field, FocusCause::Pressed);
        }
    });
}

fn on_row_click(
    mut click: On<PointerClick>,
    q_row: Query<&ValueRow>,
    mut q_field: Query<(&mut ValueList, &mut EditableText)>,
    mut commands: Commands,
) {
    let Ok(&ValueRow { field, index }) = q_row.get(click.entity) else {
        return;
    };
    click.propagate(false);
    let Ok((mut list, mut text)) = q_field.get_mut(field) else {
        return;
    };
    list.state.hi = Some(index);
    pick(&mut list, &mut text);
    refocus(&mut commands, field);
}

fn on_forget_click(
    mut click: On<PointerClick>,
    q_forget: Query<&ForgetButton>,
    mut q_list: Query<&mut ValueList>,
    mut commands: Commands,
) {
    let Ok(&ForgetButton(ValueRow { field, index })) = q_forget.get(click.entity) else {
        return;
    };
    click.propagate(false);
    let Ok(mut list) = q_list.get_mut(field) else {
        return;
    };
    let Some(&i) = list.state.rows.get(index) else {
        return;
    };
    let value = list.values.remove(i);
    let typed = list.state.seen.clone().unwrap_or_default();
    list.state.rows = matching(&list.values, &typed);
    list.state.hi = None;
    commands.trigger(ValueForget {
        entity: field,
        value,
    });
    refocus(&mut commands, field);
}

fn on_row_over(over: On<PointerOver>, q_row: Query<&ValueRow>, mut q_list: Query<&mut ValueList>) {
    let Ok(&ValueRow { field, index }) = q_row.get(over.entity) else {
        return;
    };
    if let Ok(mut list) = q_list.get_mut(field)
        && list.state.hi != Some(index)
    {
        list.state.hi = Some(index);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn values_starting_with_the_text_come_first_in_their_order() {
        let v = values(&["Bolt Oy", "Acme", "Steel bolts", "boltworks"]);
        assert_eq!(matching(&v, ""), vec![0, 1, 2, 3]);
        assert_eq!(matching(&v, "bolt"), vec![0, 3, 2]);
        assert_eq!(matching(&v, "ACM"), vec![1]);
        assert_eq!(matching(&v, "x"), Vec::<usize>::new());
    }

    #[test]
    fn the_value_already_typed_is_not_offered() {
        let v = values(&["Acme", "Acme Oy"]);
        assert_eq!(matching(&v, "acme"), vec![1]);
    }

    #[test]
    fn the_list_shows_at_most_its_maximum() {
        let v: Vec<String> = (0..30).map(|i| format!("v{i}")).collect();
        assert_eq!(matching(&v, "v").len(), LIST_MAX);
    }

    /// Typing in a field opens its list under the field's frame, and leaving the field closes it.
    #[test]
    fn typing_opens_the_list_and_leaving_closes_it() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Theme>()
            .init_resource::<InputFocus>()
            .add_systems(Update, update_lists)
            .add_systems(PostUpdate, show_lists);
        let frame = app.world_mut().spawn(Node::default()).id();
        let field = app
            .world_mut()
            .spawn((
                EditableText::new(""),
                ValueList::new(values(&["Acme", "Bolt Oy"]))
                    .under(1)
                    .named("props-vendor"),
                ChildOf(frame),
            ))
            .id();
        app.world_mut()
            .resource_mut::<InputFocus>()
            .set(field, FocusCause::Pressed);
        app.update();
        assert!(app.world().get::<ValueList>(field).unwrap().node.is_none());
        app.world_mut()
            .get_mut::<EditableText>(field)
            .unwrap()
            .editor_mut()
            .set_text("b");
        app.update();
        let node = app.world().get::<ValueList>(field).unwrap().node.unwrap();
        assert_eq!(app.world().get::<ChildOf>(node).unwrap().parent(), frame);
        let rows: Vec<String> = app
            .world()
            .get::<Children>(node)
            .unwrap()
            .iter()
            .map(|r| app.world().get::<Name>(r).unwrap().to_string())
            .collect();
        assert_eq!(rows, ["props-vendor-value-0"]);
        app.world_mut().resource_mut::<InputFocus>().clear();
        app.update();
        assert!(app.world().get_entity(node).is_err());
    }
}
