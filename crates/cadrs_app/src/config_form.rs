//! The **configuration form**: how someone who uses a configured studio picks its
//! configuration. One form, wherever a studio is used: the Insert dialog, an instance's
//! **Configure…** ([`crate::instance_config`]), a Derived feature, a drawing view, a Render
//! Studio, and the author's **Preview** ([`crate::config_presets`]).
//!
//! - **Preset**: the author's presets and one's own (saved in this document). Once a value is
//!   changed it reads "V8 (modified)", ↺ puts it back. Its ⋯ menu: **Save as preset…**, and for
//!   one's own **Update**, **Rename…** and **Delete**; **Reset to defaults**.
//! - **The inputs** the author lets one see ([`cfg::Access`], [`cfg::Offer`]): a List's or an
//!   allowed value's dropdown, a Checkbox, a Value typed with its range under it. One that can't
//!   be set shows its value with a lock.
//! - **A value that can't be taken** stays in its field, with why in red under it.
//!
//! A host spawns a [`ConfigForm`] ([`ConfigForm::bundle`]), which fills itself, and hears of
//! each change by [`ConfigFormChange`], already checked ([`cfg::Configuration::change`]). It
//! then gives the form the new choice (or spawns another).
//!
//! Names, from the form's own `<form>`: `<form>-preset` (options `-option-<k>`, `k` from 1),
//! `<form>-preset-reset`, `<form>-preset-more`; an input's `<form>-<k>` (a dropdown or a
//! field), `<form>-<k>-checked`, `<form>-<k>-hint`; `<form>-save`, `<form>-reset`; the name
//! popup `config-preset-popup`.

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::FocusedInput;
use bevy::prelude::*;
use bevy::text::{EditableText, FontWeight};
use cadrs_core::configuration::{
    self as cfg, Choice, ConfigChange, Configuration, EditOwnPreset, InputKind, InputValue,
    OwnPresetEdit, Preset, Resolved,
};
use cadrs_core::document::Element;
use cadrs_core::ids::{ConfigInputId, PresetId};
use cadrs_core::{Document, ElementId};
use cadrs_sketch::units::Units;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::menu::ContextMenuAnchor;
use cadrs_ui::prelude::*;
use cadrs_ui::shortcut_key::ShortcutKey;
use cadrs_ui::{
    CheckboxChange, FeatureDialogAccept, FeatureDialogState, NamePopup, NamePopupCommit, Select,
    SelectChange,
};

use crate::config_table::{self, ConfigElement, ConfigRole};
use crate::{ActiveDocument, AppState};

pub struct ConfigFormPlugin;

impl Plugin for ConfigFormPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostUpdate, fill_forms.before(bevy::ui::UiSystems::Prepare))
            .init_resource::<TakenKeys>()
            .add_systems(Last, do_taken_keys)
            .add_observer(on_taken_key)
            .add_observer(on_escape)
            .add_observer(on_select)
            .add_observer(on_check)
            .add_observer(on_button)
            .add_observer(on_menu_action)
            .add_observer(on_popup_commit);
    }
}

/// A form: the studio, what is chosen, and how it is shown.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct ConfigForm {
    /// The start of its names.
    pub name: String,
    pub studio: ElementId,
    pub configuration: Configuration,
    pub choice: Choice,
    /// Inputs the assembly sets by an expression: shown, not set here.
    pub driven: Vec<ConfigInputId>,
    /// The author's preview: no presets of one's own.
    pub preview: bool,
    /// The host keeps the values alone: what has a preset's values reads as that preset.
    pub by_values: bool,
    /// The host takes each change as a step of the document: Ctrl+Z undoes it.
    pub undoes: bool,
    /// It is for several that differ, or for one that has no configuration of its own yet: what the form shows already still changes some, so the
    /// host hears of it too.
    pub mixed: bool,
}

impl ConfigForm {
    pub fn new(name: impl Into<String>, studio: &Element, choice: Choice) -> Self {
        Self::of(name, studio.id, studio.configuration.clone(), choice)
    }

    pub fn of(
        name: impl Into<String>,
        studio: ElementId,
        configuration: Configuration,
        choice: Choice,
    ) -> Self {
        Self {
            name: name.into(),
            studio,
            configuration,
            choice,
            driven: Vec::new(),
            preview: false,
            by_values: false,
            undoes: false,
            mixed: false,
        }
    }

    pub fn by_values(mut self) -> Self {
        self.by_values = true;
        self
    }

    pub fn undoes(mut self) -> Self {
        self.undoes = true;
        self
    }

    /// The preset chosen, and whether it was modified.
    fn preset<'a>(&'a self, own: &'a [Preset]) -> Option<(&'a Preset, bool)> {
        let c = &self.configuration;
        c.preset_of(own, &self.choice).or_else(|| {
            let like = || c.preset_like(own, &self.choice.values);
            self.by_values.then(like)?.map(|p| (p, false))
        })
    }

    /// The form as a column, filled by itself.
    pub fn bundle(self) -> impl Bundle {
        (
            Name::new(self.name.clone()),
            ConfigElement(self.studio),
            self,
            Node {
                flex_direction: FlexDirection::Column,
                width: Val::Percent(100.0),
                row_gap: Val::Px(3.0),
                ..default()
            },
        )
    }

    /// One's own presets of the studio, where they can be picked.
    fn own(&self, doc: &Document) -> Vec<Preset> {
        if self.preview || !self.configuration.takes_own_presets() {
            return Vec::new();
        }
        cfg::own_presets(doc, self.studio)
    }
}

/// A choice changed in a form. Targets the form.
#[derive(EntityEvent, Debug, Clone)]
pub struct ConfigFormChange {
    pub entity: Entity,
    /// The form's name.
    pub form: String,
    pub change: ConfigChange,
    /// What is chosen now.
    pub choice: Choice,
}

/// A part of a form, built again by itself: typing in one input's field goes on while another's
/// change is taken.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
enum Part {
    Preset,
    Input(ConfigInputId),
    Foot,
}

/// What a [`Part`] was built from.
#[derive(Component, Debug, PartialEq)]
struct PartKey(String);

/// A [`Hint`] saying why what is typed above it was refused.
#[derive(Component)]
struct Refused;

/// A control of form `.0`.
#[derive(Component, Debug, Clone, Copy)]
struct Control(Entity, What);

#[derive(Debug, Clone, Copy, PartialEq)]
enum What {
    Preset,
    /// A List's rows, or a Value's allowed values.
    Pick(ConfigInputId),
    Check(ConfigInputId),
    More,
    Save,
    /// The preset as it is again.
    ResetPreset,
    Reset,
}

/// An input's range or error, under its control.
#[derive(Component, Debug, Clone, Copy)]
struct Hint(Entity, ConfigInputId);

/// What the name popup or the ⋯ menu is for: the form's name, and the own preset renamed.
#[derive(Component, Debug, Clone)]
struct PresetPopup(String, Option<PresetId>);

#[derive(Component, Debug, Clone)]
struct MoreMenu(String);

const LABEL_W: f32 = 92.0;

// ---------------------------------------------------------------------------------------------
// The rows

fn fill_forms(
    doc: Option<Res<ActiveDocument>>,
    q: Query<(Entity, Ref<ConfigForm>)>,
    mut commands: Commands,
) {
    let all = doc.is_some_and(|d| d.is_changed());
    let forms: Vec<Entity> = q
        .iter()
        .filter(|(_, f)| all || f.is_changed())
        .map(|(e, _)| e)
        .collect();
    if !forms.is_empty() {
        commands.queue(move |world: &mut World| forms.into_iter().for_each(|f| fill(world, f)));
    }
}

/// Builds the parts of the form that changed.
fn fill(world: &mut World, form: Entity) {
    let Some(f) = world.get::<ConfigForm>(form).cloned() else {
        return;
    };
    let Some(doc) = world.get_resource::<ActiveDocument>().map(|d| &d.doc) else {
        return;
    };
    let (own, units) = (f.own(doc), doc.units);
    let theme = world.resource::<Theme>().clone();
    let c = &f.configuration;
    let common = format!("{units:?}{:?}{}", theme.background, f.mixed);
    let whole = format!("{f:?}{own:?}{common}");
    let mut parts = vec![(Part::Preset, whole.clone())];
    let resolved = c.resolve(&f.choice.values);
    if c.offer != cfg::Offer::PresetsOnly {
        let rows = c.inputs.iter().zip(&resolved).enumerate();
        parts.extend(
            rows.filter(|(_, (i, _))| i.access.visible())
                .map(|(k, (i, r))| {
                    let driven = f.driven.contains(&i.id);
                    (
                        Part::Input(i.id),
                        format!("{k}{i:?}{r:?}{driven}{:?}{common}", c.offer),
                    )
                }),
        );
    }
    parts.push((Part::Foot, whole));

    let children = |w: &World| -> Vec<(Entity, Part)> {
        let all = w.get::<Children>(form).into_iter().flat_map(|c| c.iter());
        all.filter_map(|e| Some((e, *w.get::<Part>(e)?))).collect()
    };
    let mut now = children(world);
    if !now.iter().map(|(_, p)| p).eq(parts.iter().map(|(p, _)| p)) {
        world.entity_mut(form).despawn_related::<Children>();
        world.entity_mut(form).with_children(|b| {
            for (p, _) in &parts {
                b.spawn((
                    *p,
                    PartKey(String::new()),
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(3.0),
                        ..default()
                    },
                ));
            }
        });
        now = children(world);
    }
    for ((e, part), (_, key)) in now.into_iter().zip(parts) {
        if world.get::<PartKey>(e).is_some_and(|k| k.0 == key) {
            continue;
        }
        let focused = focused_in(world, e);
        world
            .entity_mut(e)
            .insert(PartKey(key))
            .despawn_related::<Children>();
        let mut commands = world.commands();
        commands.entity(e).with_children(|b| match part {
            Part::Preset => preset_row(b, &theme, form, &f, &own),
            Part::Input(id) => {
                let rows = c.inputs.iter().zip(&resolved).enumerate();
                for (k, (i, r)) in rows.filter(|(_, (i, _))| i.id == id) {
                    input_row(b, &theme, form, &f, k + 1, i, *r, &units);
                }
            }
            Part::Foot => foot(b, &theme, form, &f, &own),
        });
        world.flush();
        let empty = world.get::<Children>(e).is_none_or(|c| c.is_empty());
        if let Some(mut n) = world.get_mut::<Node>(e) {
            n.display = if empty { Display::None } else { Display::Flex };
        }
        // Enter took the value: the new field has the focus the old one had.
        if let Some(name) = focused {
            let mut q = world
                .query_filtered::<(Entity, &Name, &EditableText), With<cadrs_ui::TextInputField>>();
            let field = q
                .iter(world)
                .find(|(_, n, _)| **n == name)
                .map(|(e, _, t)| (e, Taken(t.value().to_string())));
            if let Some((field, taken)) = field {
                world.entity_mut(field).insert(taken);
                world
                    .resource_mut::<bevy::input_focus::InputFocus>()
                    .set(field, bevy::input_focus::FocusCause::Navigated);
            }
        }
    }
}

/// The name of the focused field, if it is in `part`.
fn focused_in(world: &World, part: Entity) -> Option<Name> {
    let focus = world
        .get_resource::<bevy::input_focus::InputFocus>()?
        .get()?;
    let mut e = focus;
    while e != part {
        e = world.get::<ChildOf>(e)?.parent();
    }
    world.get::<Name>(focus).cloned()
}

/// A focused field whose value was taken, with its text. Until something is typed, Enter is the
/// dialog's ✓, and Ctrl+Z and Ctrl+Y are the document's where it holds the value
/// ([`ConfigForm::undoes`]).
#[derive(Component)]
struct Taken(String);

/// What a key on a [`Taken`] field of a form (`.0`) asks for: done at the end of the frame, when
/// no one else reads the key any more.
#[derive(Resource, Debug, Default)]
struct TakenKeys(Vec<(Entity, TakenKey)>);

#[derive(Debug, Clone, Copy)]
enum TakenKey {
    Accept,
    Undo,
    Redo,
}

fn on_taken_key(
    ev: On<FocusedInput<KeyboardInput>>,
    q: Query<(&EditableText, &Taken)>,
    keys: Res<ButtonInput<KeyCode>>,
    (q_up, q_forms): (Query<&ChildOf>, Query<(), With<ConfigForm>>),
    mut asked: ResMut<TakenKeys>,
) {
    let Ok((text, taken)) = q.get(ev.focused_entity) else {
        return;
    };
    if ev.input.state != ButtonState::Pressed || text.value() != taken.0.as_str() {
        return;
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let key = match ev.input.shortcut_code() {
        KeyCode::Enter | KeyCode::NumpadEnter if !ev.input.repeat => TakenKey::Accept,
        KeyCode::KeyZ if ctrl && shift => TakenKey::Redo,
        KeyCode::KeyZ if ctrl => TakenKey::Undo,
        KeyCode::KeyY if ctrl => TakenKey::Redo,
        _ => return,
    };
    // (Of the form: the field itself may be built again before the frame ends.)
    let mut up = q_up.iter_ancestors(ev.focused_entity);
    if let Some(form) = up.find(|e| q_forms.contains(*e)) {
        asked.0.push((form, key));
    }
}

fn do_taken_keys(world: &mut World) {
    for (form, key) in std::mem::take(&mut world.resource_mut::<TakenKeys>().0) {
        let Some(undoes) = world.get::<ConfigForm>(form).map(|f| f.undoes) else {
            continue;
        };
        match key {
            TakenKey::Accept => {
                let up =
                    std::iter::successors(Some(form), |e| Some(world.get::<ChildOf>(*e)?.parent()));
                let valid =
                    |e: &Entity| world.get::<FeatureDialogState>(*e).is_some_and(|d| d.valid);
                let dialog = up.into_iter().find(valid);
                if let Some(entity) = dialog {
                    world.trigger(FeatureDialogAccept { entity });
                    world.flush();
                }
            }
            TakenKey::Undo if undoes => crate::document::undo_step(world),
            TakenKey::Redo if undoes => crate::document::redo_step(world),
            _ => {}
        }
    }
}

/// The offered and own presets, in the order they are listed.
fn listed<'a>(f: &'a ConfigForm, own: &'a [Preset]) -> Vec<&'a Preset> {
    f.configuration
        .offered_presets()
        .iter()
        .chain(own)
        .collect()
}

fn label(r: &mut ChildSpawnerCommands, t: &Theme, text: String, tip: &str) {
    let tip = if tip.is_empty() {
        text.clone()
    } else {
        tip.to_string()
    };
    r.spawn((
        t.text(text, t.font_sm, FontWeight::NORMAL, t.muted_foreground),
        cadrs_ui::ellipsis::Ellipsis::default(),
        Node {
            width: Val::Px(LABEL_W),
            flex_shrink: 0.0,
            ..cadrs_ui::ellipsis::Ellipsis::node()
        },
        Tooltip::new(tip),
        Pickable::default(),
    ));
}

fn line() -> Node {
    Node {
        min_height: Val::Px(26.0),
        align_items: AlignItems::Center,
        column_gap: Val::Px(6.0),
        ..default()
    }
}

fn note(b: &mut ChildSpawnerCommands, t: &Theme, text: String, left: f32) {
    b.spawn((
        t.text(text, 11.0, FontWeight::NORMAL, t.muted_foreground),
        Node {
            margin: UiRect::left(Val::Px(left)),
            ..default()
        },
    ))
    .insert(TextLayout::default());
}

/// **Preset**: what is picked, ↺ when it was modified, ⋯.
fn preset_row(
    b: &mut ChildSpawnerCommands,
    t: &Theme,
    form: Entity,
    f: &ConfigForm,
    own: &[Preset],
) {
    let all = listed(f, own);
    if all.is_empty() {
        return;
    }
    let now = f.preset(own);
    b.spawn(line()).with_children(|r| {
        label(r, t, tr("config-preset"), "");
        let mut sel = Select::new(format!("{}-preset", f.name));
        // What it is while it is no preset as it stands, first in the list.
        match now {
            None => sel = sel.keyed_option("now", tr("config-preset-custom"), true),
            Some((p, true)) => {
                let text = tr_with("config-preset-modified", &[("name", &p.name)]);
                sel = sel.keyed_option("now", text, true);
            }
            _ => {}
        }
        for (k, p) in all.iter().enumerate() {
            let text = if own.iter().any(|o| o.id == p.id) {
                tr_with("config-preset-mine", &[("name", &p.name)])
            } else {
                p.name.clone()
            };
            sel = sel.keyed_option((k + 1).to_string(), text, true);
        }
        if let Some((p, false)) = now
            && let Some(k) = all.iter().position(|a| a.id == p.id)
        {
            sel = sel.selected_key(&(k + 1).to_string());
        }
        r.spawn((sel.build(t), Control(form, What::Preset)))
            .insert_if(cadrs_ui::SelectRepeats, || f.mixed);
        if let Some((p, true)) = now {
            r.spawn((
                IconButton::new(format!("{}-preset-reset", f.name), "undo")
                    .icon_size(14.0)
                    .tooltip(tr_with("config-preset-reset", &[("name", &p.name)]))
                    .build(t),
                Control(form, What::ResetPreset),
            ));
        }
        if !f.preview && f.configuration.takes_own_presets() {
            r.spawn((
                IconButton::new(format!("{}-preset-more", f.name), "more-horizontal")
                    .icon_size(14.0)
                    .tooltip(tr("config-preset-more"))
                    .build(t),
                Control(form, What::More),
            ));
        }
    });
    if let Some((p, modified)) = now {
        // (Said in full: the list is narrow.)
        if modified {
            let text = tr_with("config-preset-differs", &[("name", &p.name)]);
            note(b, t, text, LABEL_W + 6.0);
        }
        if !p.description.is_empty() {
            note(b, t, p.description.clone(), LABEL_W + 6.0);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn input_row(
    b: &mut ChildSpawnerCommands,
    t: &Theme,
    form: Entity,
    f: &ConfigForm,
    k: usize,
    input: &cfg::ConfigInput,
    r: Resolved,
    units: &Units,
) {
    let name = format!("{}-{k}", f.name);
    let driven = f.driven.contains(&input.id);
    let open = f.configuration.sets(input) && !driven;
    let tip = input.description.as_str();
    b.spawn((Name::new(format!("{name}-row")), line()))
        .with_children(|row| {
            // (A Checkbox carries its name as its own label.)
            if let (true, InputKind::Checkbox { .. }, Resolved::Checked(on)) =
                (open, &input.kind, r)
            {
                row.spawn((
                    Checkbox::new(format!("{name}-checked"))
                        .label(input.name.clone())
                        .checked(on)
                        .build(t),
                    Control(form, What::Check(input.id)),
                ))
                .insert_if(Tooltip::new(tip), || !tip.is_empty());
                return;
            }
            label(row, t, input.name.clone(), tip);
            if !open {
                locked(row, t, &name, value_text(input, r, units), driven);
                return;
            }
            match (&input.kind, r) {
                (InputKind::List { rows, .. }, Resolved::Row(i)) => {
                    let sel = rows.iter().fold(Select::new(name.clone()), |s, r| {
                        s.option(r.name.clone(), true)
                    });
                    row.spawn((
                        sel.selected(i).build(t),
                        Control(form, What::Pick(input.id)),
                    ))
                    .insert_if(cadrs_ui::SelectRepeats, || f.mixed);
                }
                (InputKind::Value { limits, .. }, Resolved::Number(x)) => {
                    if limits.allowed.is_empty() {
                        row.spawn((
                            ConfigRole::Form(form, input.id),
                            TextInput::new(name.clone())
                                .value(input.show(x, Some(units)))
                                .width(Val::Percent(100.0))
                                .height(24.0)
                                .select_all_on_focus()
                                .build(t),
                        ));
                        return;
                    }
                    let at = limits
                        .allowed
                        .iter()
                        .position(|a| (a - x).abs() <= 1e-9 * a.abs().max(1.0));
                    let mut sel = Select::new(name.clone());
                    // (One picked before the author's list changed.)
                    if at.is_none() {
                        sel = sel.keyed_option("now", input.show(x, Some(units)), true);
                    }
                    for (j, a) in limits.allowed.iter().enumerate() {
                        sel = sel.keyed_option(j.to_string(), input.show(*a, Some(units)), true);
                    }
                    row.spawn((
                        sel.selected(at.unwrap_or(0)).build(t),
                        Control(form, What::Pick(input.id)),
                    ))
                    .insert_if(cadrs_ui::SelectRepeats, || f.mixed);
                }
                _ => {}
            }
        });
    // Its range under it, and there why a value typed can't be taken.
    let hint = open.then(|| range_text(input, units)).flatten();
    b.spawn((
        Name::new(format!("{name}-hint")),
        t.text(
            hint.clone().unwrap_or_default(),
            11.0,
            FontWeight::NORMAL,
            t.muted_foreground,
        ),
        Node {
            margin: UiRect::left(Val::Px(LABEL_W + 6.0)),
            display: if hint.is_some() {
                Display::Flex
            } else {
                Display::None
            },
            ..default()
        },
        Hint(form, input.id),
    ))
    .insert(TextLayout::default());
}

/// Why something was refused, as a sentence starts.
pub(crate) fn sentence(why: &str) -> String {
    let mut chars = why.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// The value of an input that can't be set here, with a lock.
fn locked(r: &mut ChildSpawnerCommands, t: &Theme, name: &str, value: String, driven: bool) {
    r.spawn((
        Name::new(name.to_string()),
        Node {
            align_items: AlignItems::Center,
            column_gap: Val::Px(5.0),
            padding: UiRect::left(Val::Px(6.0)),
            ..default()
        },
        Tooltip::new(tr(if driven {
            "config-driven"
        } else {
            "config-read-only"
        })),
        Pickable::default(),
    ))
    .with_children(|v| {
        v.spawn((
            t.text(value, t.font_base, FontWeight::MEDIUM, t.foreground),
            Pickable::IGNORE,
        ));
        v.spawn((
            cadrs_ui::icon(
                if driven { "variables" } else { "lock-filled" },
                11.0,
                t.muted_foreground,
            ),
            Pickable::IGNORE,
        ));
    });
}

/// An input's value in words: its row, Yes or No, its number.
pub fn value_text(input: &cfg::ConfigInput, r: Resolved, units: &Units) -> String {
    match (r, &input.kind) {
        (Resolved::Row(i), InputKind::List { rows, .. }) => {
            rows.get(i).map(|r| r.name.clone()).unwrap_or_default()
        }
        (Resolved::Checked(on), _) => tr(if on { "config-yes" } else { "config-no" }),
        (Resolved::Number(x), _) => input.show(x, Some(units)),
        _ => String::new(),
    }
}

/// "1 to 12", "at least 5 mm" (`None`: any value, or one of a list).
pub fn range_text(input: &cfg::ConfigInput, units: &Units) -> Option<String> {
    let InputKind::Value { limits, .. } = &input.kind else {
        return None;
    };
    if !limits.allowed.is_empty() {
        return None;
    }
    let text = match input.range(units) {
        Some((Some(a), Some(b))) => Some(tr_with("config-range", &[("min", &a), ("max", &b)])),
        Some((Some(a), None)) => Some(tr_with("config-range-min", &[("min", &a)])),
        Some((None, Some(b))) => Some(tr_with("config-range-max", &[("max", &b)])),
        _ => None,
    };
    match (text, limits.whole) {
        (Some(range), true) => Some(tr_with("config-range-whole", &[("range", &range)])),
        (None, true) => Some(tr("config-whole")),
        (text, false) => text,
    }
}

/// **Save as preset…** where no preset is listed yet, and **Reset to defaults** once something
/// differs from them.
fn foot(b: &mut ChildSpawnerCommands, t: &Theme, form: Entity, f: &ConfigForm, own: &[Preset]) {
    let c = &f.configuration;
    let changed = c.complete(&f.choice.values) != c.complete(&c.starting().values);
    let save = changed && !f.preview && c.takes_own_presets() && listed(f, own).is_empty();
    if !changed && !f.mixed {
        return;
    }
    b.spawn(Node {
        column_gap: Val::Px(4.0),
        flex_wrap: FlexWrap::Wrap,
        ..default()
    })
    .with_children(|r| {
        for (on, name, key, what) in [
            (save, "save", "config-preset-save-as", What::Save),
            (true, "reset", "config-reset", What::Reset),
        ] {
            if on {
                r.spawn((
                    cadrs_ui::Button::new(format!("{}-{name}", f.name))
                        .label(tr(key))
                        .small()
                        .ghost()
                        .build(t),
                    Control(form, what),
                ));
            }
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Changes

/// The form called `name`, if it is shown.
fn form_named(world: &mut World, name: &str) -> Option<Entity> {
    let mut q = world.query::<(Entity, &ConfigForm)>();
    q.iter(world).find(|(_, f)| f.name == name).map(|(e, _)| e)
}

/// Makes `change` in the form: the host hears of it, or why it can't be shows under the input.
fn make(world: &mut World, form: Entity, change: ConfigChange) {
    let Some(f) = world.get::<ConfigForm>(form).cloned() else {
        return;
    };
    let doc = &world.resource::<ActiveDocument>().doc;
    let (own, units) = (f.own(doc), doc.units);
    match (
        f.configuration.change(&own, &f.choice, &change, &units),
        &change,
    ) {
        (Err(why), ConfigChange::Input(id, _)) => show_error(world, form, *id, why),
        (Err(why), _) => {
            config_table::toast(world, why);
            refill(world, form, None);
        }
        (Ok(choice), _) => {
            let input = match &change {
                ConfigChange::Input(id, _) => Some(*id),
                _ => None,
            };
            if f.mixed || choice != f.choice {
                world.trigger(ConfigFormChange {
                    entity: form,
                    form: f.name,
                    change,
                    choice,
                });
                world.flush();
            }
            refill(world, form, input);
        }
    }
}

/// Escape in a field of a form: what was typed goes, and the field shows the value again.
/// The dialog around it stays: this Escape is the field's.
fn on_escape(
    ev: On<cadrs_ui::TextCancel>,
    q: Query<&ConfigRole>,
    mut taken: ResMut<cadrs_ui::EscapeTaken>,
    mut commands: Commands,
) {
    let Ok(&ConfigRole::Form(form, input)) = q.get(ev.entity) else {
        return;
    };
    taken.0 = true;
    commands.queue(move |world: &mut World| {
        config_table::drop_typed(world);
        // (Left, so the next Escape is the dialog's.)
        world
            .resource_mut::<bevy::input_focus::InputFocus>()
            .clear();
        refill(world, form, Some(input));
    });
}

/// Builds `input`'s row, or every one, again as chosen (what was typed or refused goes).
fn refill(world: &mut World, form: Entity, input: Option<ConfigInputId>) {
    let parts: Vec<Entity> = world
        .get::<Children>(form)
        .map(|c| c.iter().collect())
        .unwrap_or_default();
    for e in parts {
        let part = world.get::<Part>(e);
        if input.is_none_or(|i| part == Some(&Part::Input(i)))
            && let Some(mut k) = world.get_mut::<PartKey>(e)
        {
            k.0.clear();
        }
    }
    fill(world, form);
}

/// Takes what is typed in the form called `name` as Enter does (a dialog's ✓ calls it first).
/// `false`: something in it was refused, as it says under the field, and the dialog stays.
pub fn settle(world: &mut World, name: &str) -> bool {
    config_table::commit_typed(world);
    world.flush();
    let Some(form) = form_named(world, name) else {
        return true;
    };
    let mut q = world.query_filtered::<&Hint, With<Refused>>();
    !q.iter(world).any(|h| h.0 == form)
}

fn show_error(world: &mut World, form: Entity, input: ConfigInputId, why: String) {
    let danger = world.resource::<Theme>().danger;
    let mut q = world.query::<(Entity, &Hint, &mut Text, &mut TextColor, &mut Node)>();
    let mut refused = Vec::new();
    for (e, h, mut text, mut color, mut node) in q.iter_mut(world) {
        if h.0 == form && h.1 == input {
            text.0 = sentence(&why);
            color.0 = danger;
            node.display = Display::Flex;
            refused.push(e);
        }
    }
    for e in refused {
        world.entity_mut(e).insert(Refused);
    }
}

/// A Value typed in a form's field (Enter, or the field left).
pub(crate) fn typed(world: &mut World, form: Entity, input: ConfigInputId, text: &str) {
    let Some(f) = world.get::<ConfigForm>(form) else {
        return;
    };
    let Some(i) = f.configuration.input(input) else {
        return;
    };
    let units = world.resource::<ActiveDocument>().doc.units;
    match i.parse(text, &units) {
        Ok(x) => make(
            world,
            form,
            ConfigChange::Input(input, InputValue::Number(x)),
        ),
        Err(why) => show_error(world, form, input, why),
    }
}

fn on_select(
    ev: On<SelectChange>,
    q: Query<(&Control, &cadrs_ui::SelectState)>,
    mut commands: Commands,
) {
    let Ok((&Control(form, what), state)) = q.get(ev.entity) else {
        return;
    };
    // (The first option says what it is now; a List's rows have no key.)
    let key = state.keys.get(ev.index).cloned().flatten();
    let k = match key.as_deref() {
        Some("now") => return,
        Some(k) => k.parse::<usize>().ok(),
        None => Some(ev.index),
    };
    let Some(k) = k else { return };
    commands.queue(move |world: &mut World| {
        let Some(f) = world.get::<ConfigForm>(form).cloned() else {
            return;
        };
        let change = match what {
            What::Preset => {
                let own = f.own(&world.resource::<ActiveDocument>().doc);
                listed(&f, &own)
                    .get(k.wrapping_sub(1))
                    .map(|p| ConfigChange::Preset(p.id))
            }
            What::Pick(id) => f
                .configuration
                .input(id)
                .and_then(|i| match &i.kind {
                    InputKind::List { rows, .. } => rows.get(k).map(|r| InputValue::Row(r.id)),
                    InputKind::Value { limits, .. } => {
                        limits.allowed.get(k).map(|x| InputValue::Number(*x))
                    }
                    InputKind::Checkbox { .. } => None,
                })
                .map(|v| ConfigChange::Input(id, v)),
            _ => None,
        };
        if let Some(c) = change {
            make(world, form, c);
        }
    });
}

fn on_check(ev: On<CheckboxChange>, q: Query<&Control>, mut commands: Commands) {
    let Ok(&Control(form, What::Check(id))) = q.get(ev.entity) else {
        return;
    };
    let on = ev.checked;
    commands.queue(move |world: &mut World| {
        make(
            world,
            form,
            ConfigChange::Input(id, InputValue::Checked(on)),
        )
    });
}

fn on_button(a: On<Activate>, q: Query<&Control>, mut commands: Commands) {
    let Ok(&Control(form, what)) = q.get(a.entity) else {
        return;
    };
    let e = a.entity;
    commands.queue(move |world: &mut World| match what {
        What::Reset => make(world, form, ConfigChange::Reset),
        What::ResetPreset => reset_preset(world, form),
        What::Save => open_popup(world, form, e, None),
        What::More => open_more(world, form, e),
        _ => {}
    });
}

/// The preset chosen in the form, whether it was modified, and whether it is one's own.
fn chosen(world: &World, form: Entity) -> Option<(Preset, bool, bool)> {
    let f = world.get::<ConfigForm>(form)?;
    let own = f.own(&world.resource::<ActiveDocument>().doc);
    let (p, modified) = f.preset(&own)?;
    Some((p.clone(), modified, own.iter().any(|o| o.id == p.id)))
}

fn reset_preset(world: &mut World, form: Entity) {
    if let Some((p, ..)) = chosen(world, form) {
        make(world, form, ConfigChange::Preset(p.id));
    }
}

fn open_more(world: &mut World, form: Entity, button: Entity) {
    let Some(f) = world.get::<ConfigForm>(form).map(|f| f.name.clone()) else {
        return;
    };
    let now = chosen(world, form);
    let mut menu = Menu::new("config-preset-menu")
        .min_width(180.0)
        .item_height(22.0)
        .item(MenuItem::new(
            "config-preset-save",
            tr("config-preset-save-as"),
        ));
    if let Some((p, modified, true)) = &now {
        menu = menu
            .item(
                MenuItem::new(
                    "config-preset-update",
                    tr_with("config-preset-update", &[("name", &p.name)]),
                )
                .disabled(!modified),
            )
            .item(MenuItem::new(
                "config-preset-rename",
                tr("common-rename-ellipsis"),
            ))
            .item(MenuItem::new("config-preset-delete", tr("common-delete")).icon("remove-circle"));
    }
    menu = menu
        .separator()
        .item(MenuItem::new("config-preset-defaults", tr("config-reset")));
    let at = crate::configuration_ui::below(world, button).unwrap_or_default();
    let theme = world.resource::<Theme>().clone();
    let mut commands = world.commands();
    let anchor = open_context_menu(&mut commands, at, menu.build(&theme));
    commands
        .entity(anchor)
        .insert((MoreMenu(f), DespawnOnExit(AppState::Document)));
    world.flush();
}

fn on_menu_action(
    ev: On<MenuAction>,
    q: Query<&MoreMenu, With<ContextMenuAnchor>>,
    mut commands: Commands,
) {
    let Ok(MoreMenu(name)) = q.get(ev.entity).cloned() else {
        return;
    };
    let item = ev.item.clone();
    commands.queue(move |world: &mut World| {
        let Some(form) = form_named(world, &name) else {
            return;
        };
        let now = chosen(world, form);
        match (item.as_str(), now) {
            ("config-preset-save", _) => open_popup(world, form, form, None),
            ("config-preset-defaults", _) => make(world, form, ConfigChange::Reset),
            ("config-preset-rename", Some((p, _, true))) => {
                open_popup(world, form, form, Some(p));
            }
            ("config-preset-update", Some((mut p, _, true))) => {
                let Some(f) = world.get::<ConfigForm>(form) else {
                    return;
                };
                p.values = f.choice.values.clone();
                let (studio, id) = (f.studio, p.id);
                let edit = OwnPresetEdit::Save(p);
                if run(world, &EditOwnPreset { studio, edit }) {
                    make(world, form, ConfigChange::Preset(id));
                }
            }
            ("config-preset-delete", Some((p, _, true))) => {
                if let Some(studio) = world.get::<ConfigForm>(form).map(|f| f.studio) {
                    let edit = OwnPresetEdit::Delete(p.id);
                    run(world, &EditOwnPreset { studio, edit });
                }
            }
            _ => {}
        }
    });
}

/// Names a preset: a new one of what is chosen, or `renamed`.
fn open_popup(world: &mut World, form: Entity, near: Entity, renamed: Option<Preset>) {
    let at = crate::configuration_ui::below(world, near).unwrap_or_default();
    let at = if near == form {
        at - Vec2::new(0.0, 60.0)
    } else {
        at
    };
    spawn_popup(world, form, at, renamed, None);
}

/// The popup at `at`; `again`: what was typed in one that was refused, and why.
fn spawn_popup(
    world: &mut World,
    form: Entity,
    at: Vec2,
    renamed: Option<Preset>,
    again: Option<(String, String, String)>,
) {
    let Some(f) = world.get::<ConfigForm>(form).cloned() else {
        return;
    };
    let own = f.own(&world.resource::<ActiveDocument>().doc);
    let (title, name, description) = match &renamed {
        Some(p) => (
            tr("config-preset-rename-title"),
            p.name.clone(),
            p.description.clone(),
        ),
        None => (
            tr("config-preset-save-title"),
            f.configuration
                .fresh_preset_name(&own, &tr("config-preset-my")),
            String::new(),
        ),
    };
    let (name, description, error) = again.unwrap_or((name, description, String::new()));
    let theme = world.resource::<Theme>().clone();
    let mut commands = world.commands();
    let popup = NamePopup::new("config-preset-popup", title, at)
        .value(name)
        .description(tr("config-preset-description"))
        .description_value(description)
        .error(error)
        .spawn(&mut commands, &theme);
    commands.entity(popup).insert((
        PresetPopup(f.name, renamed.map(|p| p.id)),
        DespawnOnExit(AppState::Document),
    ));
    world.flush();
}

fn on_popup_commit(
    ev: On<NamePopupCommit>,
    q: Query<(&PresetPopup, &Node)>,
    mut commands: Commands,
) {
    let Ok((PresetPopup(name, renamed), node)) = q.get(ev.entity).map(|(p, n)| (p.clone(), n))
    else {
        return;
    };
    let at = popup_place(node);
    let (title, description) = (ev.value.trim().to_string(), ev.description.clone());
    commands.queue(move |world: &mut World| {
        let Some(form) = form_named(world, &name) else {
            return;
        };
        let Some(f) = world.get::<ConfigForm>(form).cloned() else {
            return;
        };
        let own = f.own(&world.resource::<ActiveDocument>().doc);
        let mut p = match renamed {
            Some(id) => match own.iter().find(|p| p.id == id).cloned() {
                Some(p) => p,
                None => return,
            },
            None => Preset::new("", f.choice.values.clone()),
        };
        (p.name, p.description) = (title.clone(), description.clone());
        let id = p.id;
        let edit = OwnPresetEdit::Save(p);
        let studio = f.studio;
        let r = world
            .resource_mut::<ActiveDocument>()
            .execute(&EditOwnPreset { studio, edit });
        match r {
            Ok(()) if renamed.is_none() => make(world, form, ConfigChange::Preset(id)),
            Ok(()) => {}
            Err(e) => {
                let renamed = renamed.and_then(|id| own.into_iter().find(|p| p.id == id));
                let again = (title, description, sentence(&e.to_string()));
                spawn_popup(world, form, at, renamed, Some(again));
            }
        }
    });
}

/// Where a name popup stands, to open it again there.
pub(crate) fn popup_place(node: &Node) -> Vec2 {
    let px = |v: Val| if let Val::Px(x) = v { x } else { 0.0 };
    Vec2::new(px(node.left), px(node.top))
}

/// Runs a command; an error shows as a toast. Whether it was applied.
fn run(world: &mut World, cmd: &dyn cadrs_core::Command) -> bool {
    let r = world.resource_mut::<ActiveDocument>().execute(cmd);
    if let Err(e) = &r {
        config_table::toast(world, e.to_string());
    }
    r.is_ok()
}

/// Runs `undo` (a dialog cancelled, its steps taken back) and keeps one's own presets as they
/// are, saved or deleted meanwhile: they aren't the dialog's.
pub(crate) fn keeping_own_presets(world: &mut World, undo: impl FnOnce(&mut World)) {
    let own = |w: &World| {
        w.get_resource::<ActiveDocument>()
            .map(|d| d.doc.own_presets.clone())
            .unwrap_or_default()
    };
    let before = own(world);
    undo(world);
    let after = own(world);
    let gone = |o: &cfg::OwnPreset| !before.iter().any(|b| b.preset.id == o.preset.id);
    for o in after.iter().filter(|o| gone(o)) {
        let edit = OwnPresetEdit::Delete(o.preset.id);
        run(
            world,
            &EditOwnPreset {
                studio: o.studio,
                edit,
            },
        );
    }
    for o in before.into_iter().filter(|o| !after.contains(o)) {
        run(
            world,
            &EditOwnPreset {
                studio: o.studio,
                edit: OwnPresetEdit::Save(o.preset),
            },
        );
    }
}
