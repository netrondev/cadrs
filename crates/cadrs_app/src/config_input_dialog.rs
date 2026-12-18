//! **Properties…** of a configuration input, from its right-click menu in the Configuration
//! panel and the feature list: what the author says of it, in one dialog.
//!
//! - **Any input**: its name, its description, and **Access**: who sees and sets it
//!   ([`cfg::Access`]).
//! - **A Value**: its type, the unit shown after a Number ("cc"), whole numbers only, its
//!   default, minimum, maximum and allowed values (empty: none). Changing the type keeps the
//!   numbers.
//! - **A List**: its default row. **A Checkbox**: checked by default.
//!
//! **OK** is one undo step. What can't be kept (a minimum above the maximum, a preset or a
//! placed instance outside the new limits) is said in red in the dialog, which stays open. The
//! value the studio shows moves into new limits by itself, and a toast says so.
//!
//! Names: `config-input-dialog`, its fields `config-input-name`, `-description`, `-access`,
//! `-type`, `-unit`, `-whole`, `-default`, `-min`, `-max`, `-allowed`, the error
//! `config-input-error`, and `config-input-ok`, `config-input-cancel`.

use bevy::prelude::*;
use bevy::text::{EditableText, FontWeight};
use cadrs_core::ElementId;
use cadrs_core::configuration::{
    self as cfg, Access, ConfigInput, EditConfiguration, InputKind, InputValue, RenameConfigName,
    Resolved, ValueKind, ValueLimits,
};
use cadrs_core::ids::ConfigInputId;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::prelude::*;
use cadrs_ui::{
    CheckboxState, Dialog, DialogClose, Select, SelectChange, SelectState, TextSubmit, form_row,
};

use crate::{ActiveDocument, AppState};

pub struct ConfigInputDialogPlugin;

impl Plugin for ConfigInputDialogPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_select)
            .add_observer(on_button)
            .add_observer(on_submit);
    }
}

#[derive(Component, Debug, Clone, Copy)]
struct InputDialog {
    element: ElementId,
    input: ConfigInputId,
    /// The type its numbers are written in.
    kind: Option<ValueKind>,
}

const LABEL_W: f32 = 120.0;

pub(crate) fn access_label(a: Access) -> String {
    tr(match a {
        Access::Public => "config-access-public",
        Access::Document => "config-access-document",
        Access::ReadOnly => "config-access-read-only",
        Access::Private => "config-access-private",
    })
}

fn access_hint(a: Access) -> String {
    tr(match a {
        Access::Public => "config-access-public-hint",
        Access::Document => "config-access-document-hint",
        Access::ReadOnly => "config-access-read-only-hint",
        Access::Private => "config-access-private-hint",
    })
}

/// Opens the dialog for `input` of `element`'s configuration.
pub fn open(world: &mut World, element: ElementId, input: ConfigInputId) {
    let doc = &world.resource::<ActiveDocument>().doc;
    let Some((i, units)) = doc
        .element(element)
        .and_then(|e| e.configuration.input(input))
        .map(|i| (i.clone(), doc.units))
    else {
        return;
    };
    let t = world.resource::<Theme>().clone();
    let (tb, tf) = (t.clone(), t.clone());
    let kind = match i.kind {
        InputKind::Value { kind, .. } => Some(kind),
        _ => None,
    };
    world.spawn((
        InputDialog {
            element,
            input,
            kind,
        },
        DespawnOnExit(AppState::Document),
        Dialog::new("config-input-dialog")
            .width(460.0)
            .title(tr_with("config-input-title", &[("name", &i.name)]))
            .title_font(t.font_lg, FontWeight::NORMAL)
            .body(move |b| body(b, &tb, &i, &units))
            .footer(move |f| {
                f.spawn(
                    cadrs_ui::Button::new("config-input-ok")
                        .label(tr("common-ok"))
                        .primary()
                        .build(&tf),
                );
                f.spawn(
                    cadrs_ui::Button::new("config-input-cancel")
                        .label(tr("common-cancel"))
                        .build(&tf),
                );
            })
            .build(&t),
    ));
}

fn body(b: &mut ChildSpawner, t: &Theme, i: &ConfigInput, units: &cadrs_sketch::units::Units) {
    b.spawn((
        Name::new("config-input-fields"),
        Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(2.0),
            ..default()
        },
    ))
    .with_children(|b| {
        let text = |b: &mut ChildSpawner, name: &str, key: &str, value: String, hint: &str| {
            let first = name == "name";
            let mut field = TextInput::new(format!("config-input-{name}"))
                .value(value)
                .width(Val::Percent(100.0))
                .height(26.0)
                .select_all_on_focus();
            if !hint.is_empty() {
                field = field.placeholder(tr(hint));
            }
            if first {
                field = field.autofocus();
            }
            b.spawn(form_row(
                t,
                format!("config-input-{name}-row"),
                tr(key),
                LABEL_W,
            ))
            .with_children(|r| {
                r.spawn(field.build(t));
            });
        };
        let select = |b: &mut ChildSpawner, name: &str, key: &str, options: Vec<String>, at| {
            b.spawn(form_row(
                t,
                format!("config-input-{name}-row"),
                tr(key),
                LABEL_W,
            ))
            .with_children(|r| {
                let sel = options
                    .into_iter()
                    .fold(Select::new(format!("config-input-{name}")), |s, o| {
                        s.option(o, true)
                    });
                r.spawn(sel.bordered().selected(at).build(t));
            });
        };
        let check = |b: &mut ChildSpawner, name: &str, key: &str, on: bool| {
            b.spawn(form_row(
                t,
                format!("config-input-{name}-row"),
                String::new(),
                LABEL_W,
            ))
            .with_children(|r| {
                r.spawn(
                    Checkbox::new(format!("config-input-{name}"))
                        .label(tr(key))
                        .checked(on)
                        .build(t),
                );
            });
        };
        text(b, "name", "common-name", i.name.clone(), "");
        text(
            b,
            "description",
            "common-description",
            i.description.clone(),
            "config-input-description-hint",
        );
        match &i.kind {
            InputKind::Value {
                kind,
                default,
                limits,
            } => {
                let number = *kind == ValueKind::Number;
                let show = |x: f64| i.show(x, Some(units));
                let one = |x: Option<f64>| x.map(show).unwrap_or_default();
                select(
                    b,
                    "type",
                    "common-type",
                    ValueKind::ALL
                        .iter()
                        .map(|k| tr(crate::config_table::kind_key(*k)))
                        .collect(),
                    ValueKind::ALL.iter().position(|k| k == kind).unwrap_or(0),
                );
                text(
                    b,
                    "unit",
                    "config-input-unit",
                    i.unit.clone(),
                    "config-input-unit-hint",
                );
                check(b, "whole", "config-input-whole", limits.whole);
                text(b, "default", "config-input-default", show(*default), "");
                text(
                    b,
                    "min",
                    "config-input-min",
                    one(limits.min),
                    "config-input-none",
                );
                text(
                    b,
                    "max",
                    "config-input-max",
                    one(limits.max),
                    "config-input-none",
                );
                let allowed: Vec<String> = limits.allowed.iter().map(|a| show(*a)).collect();
                text(
                    b,
                    "allowed",
                    "config-input-allowed",
                    allowed.join("; "),
                    "config-input-allowed-hint",
                );
                if !number {
                    hide_number_rows(b);
                }
            }
            InputKind::List { rows, default } => select(
                b,
                "default",
                "config-input-default",
                rows.iter().map(|r| r.name.clone()).collect(),
                *default,
            ),
            InputKind::Checkbox { default } => {
                check(b, "checked", "config-checked-by-default", *default);
            }
        }
        select(
            b,
            "access",
            "config-access",
            Access::ALL.iter().map(|a| access_label(*a)).collect(),
            Access::ALL.iter().position(|a| *a == i.access).unwrap_or(0),
        );
        b.spawn((
            Name::new("config-input-access-hint"),
            t.text(
                access_hint(i.access),
                t.font_sm,
                FontWeight::NORMAL,
                t.muted_foreground,
            ),
            Node {
                margin: UiRect::left(Val::Px(LABEL_W + 12.0)),
                ..default()
            },
        ));
        b.spawn((
            Name::new("config-input-error"),
            t.text("", t.font_sm, FontWeight::MEDIUM, t.danger),
            Node {
                display: Display::None,
                margin: UiRect::top(Val::Px(6.0)),
                ..default()
            },
        ))
        .insert(TextLayout::default());
    });
}

/// The rows a Number alone has: its unit and whole numbers.
const NUMBER_ROWS: [&str; 2] = ["config-input-unit-row", "config-input-whole-row"];

fn hide_number_rows(b: &mut ChildSpawner) {
    show_rows(b.world_mut(), &NUMBER_ROWS, false);
}

fn show_rows(world: &mut World, rows: &[&str], on: bool) {
    let mut q = world.query::<(&Name, &mut Node)>();
    for (n, mut node) in q.iter_mut(world) {
        if rows.contains(&n.as_str()) {
            node.display = if on { Display::Flex } else { Display::None };
        }
    }
}

fn set_text(world: &mut World, name: &str, text: String) {
    let mut q = world.query::<(&Name, &mut Text, &mut Node)>();
    for (n, mut t, mut node) in q.iter_mut(world) {
        if n.as_str() == name {
            node.display = if text.is_empty() {
                Display::None
            } else {
                Display::Flex
            };
            t.0 = text.clone();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Reading the fields

fn field(world: &mut World, name: &str) -> String {
    let name = format!("config-input-{name}-field");
    let mut q = world.query::<(&Name, &EditableText)>();
    q.iter(world)
        .find(|(n, _)| n.as_str() == name)
        .map(|(_, t)| t.value().to_string().trim().to_string())
        .unwrap_or_default()
}

fn selected(world: &mut World, name: &str) -> usize {
    let name = format!("config-input-{name}");
    let mut q = world.query::<(&Name, &SelectState)>();
    q.iter(world)
        .find(|(n, _)| n.as_str() == name)
        .map_or(0, |(_, s)| s.selected)
}

fn checked(world: &mut World, name: &str) -> bool {
    let name = format!("config-input-{name}");
    let mut q = world.query::<(&Name, &CheckboxState)>();
    q.iter(world).any(|(n, s)| n.as_str() == name && s.checked)
}

fn dialog(world: &mut World) -> Option<(Entity, InputDialog)> {
    let mut q = world.query::<(Entity, &InputDialog)>();
    q.iter(world).next().map(|(e, d)| (e, *d))
}

/// The allowed values in `text`: split at ";", or at "," where there is none.
fn split_allowed(text: &str) -> impl Iterator<Item = &str> {
    let sep = if text.contains(';') { ';' } else { ',' };
    text.split(sep).map(str::trim).filter(|p| !p.is_empty())
}

/// The input as the fields say, from `old` (`used`: the values it has in presets and as shown).
fn read(
    world: &mut World,
    old: &ConfigInput,
    used: &[f64],
    units: &cadrs_sketch::units::Units,
) -> Result<ConfigInput, String> {
    let mut i = old.clone();
    i.name = field(world, "name");
    i.description = field(world, "description");
    i.access = Access::ALL[selected(world, "access").min(3)];
    match &old.kind {
        InputKind::List { rows, .. } => {
            let default = selected(world, "default").min(rows.len().saturating_sub(1));
            i.kind = InputKind::List {
                rows: rows.clone(),
                default,
            };
        }
        InputKind::Checkbox { .. } => {
            i.kind = InputKind::Checkbox {
                default: checked(world, "checked"),
            };
        }
        InputKind::Value {
            kind: was,
            default,
            limits,
        } => {
            let was = *was;
            let known: Vec<f64> = std::iter::once(*default)
                .chain(limits.min)
                .chain(limits.max)
                .chain(limits.allowed.iter().copied())
                .chain(used.iter().copied())
                .collect();
            let kind = ValueKind::ALL[selected(world, "type").min(ValueKind::ALL.len() - 1)];
            let number = kind == ValueKind::Number;
            i.unit = if number {
                field(world, "unit")
            } else {
                String::new()
            };
            // (Parsed as this type.)
            i.kind = InputKind::Value {
                kind,
                default: 0.0,
                limits: ValueLimits::default(),
            };
            let said = |key: &str, e: String| {
                // ("Length: …" names the input; the field says more here.)
                let e = e.split_once(": ").map_or(e.clone(), |(_, e)| e.to_string());
                format!("{}: {e}", tr(key))
            };
            // What is shown rounded is kept as it is: a field not edited, or a limit typed as a
            // value of the input's reads (its presets', the one shown).
            let near = |x: f64| -> f64 {
                let is = |k: &&f64| {
                    kind == was && (old.show(**k, Some(units)) == old.show(x, Some(units)))
                };
                known.iter().find(is).copied().unwrap_or(x)
            };
            let mut one = |name: &str, key: &str| -> Result<Option<f64>, String> {
                let text = field(world, name);
                if text.is_empty() {
                    return Ok(None);
                }
                let x = i.parse(&text, units).map_err(|e| said(key, e))?;
                Ok(Some(near(x)))
            };
            let min = one("min", "config-input-min")?;
            let max = one("max", "config-input-max")?;
            let default = one("default", "config-input-default")?.unwrap_or(0.0);
            let allowed = split_allowed(&field(world, "allowed"))
                .map(|p| i.parse(p, units).map(near))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| said("config-input-allowed", e))?;
            let limits = ValueLimits {
                min,
                max,
                allowed,
                whole: number && checked(world, "whole"),
            };
            let show = |x: f64| i.show(x, Some(units));
            if let Some(e) = limits.problem(&show) {
                return Err(e);
            }
            limits
                .check(default, &show)
                .map_err(|e| format!("{}: {e}", tr("config-input-default")))?;
            i.kind = InputKind::Value {
                kind,
                default,
                limits,
            };
        }
    }
    Ok(i)
}

/// OK: the input as the fields say, its name wherever it is read, as one undo step.
fn accept(world: &mut World) {
    let Some((e, d)) = dialog(world) else { return };
    match apply(world, &d) {
        Ok(moved) => {
            world.trigger(DialogClose { entity: e });
            world.flush();
            if let Some(text) = moved {
                crate::config_table::toast(world, text);
            }
        }
        Err(why) => {
            let why = crate::config_form::sentence(&why);
            set_text(world, "config-input-error", why);
        }
    }
}

/// What the toast says: the value shown, moved into the limits.
fn apply(world: &mut World, d: &InputDialog) -> Result<Option<String>, String> {
    let doc = &world.resource::<ActiveDocument>().doc;
    let units = doc.units;
    let gone = || tr("config-input-gone");
    let old = doc
        .element(d.element)
        .and_then(|e| e.configuration.input(d.input))
        .cloned()
        .ok_or_else(gone)?;
    let used: Vec<f64> = doc
        .element(d.element)
        .map(|e| &e.configuration)
        .into_iter()
        .flat_map(|c| c.presets.iter().map(|p| &p.values).chain([&c.active]))
        .filter_map(|v| match v.get(d.input) {
            Some(InputValue::Number(x)) => Some(*x),
            _ => None,
        })
        .collect();
    let new = read(world, &old, &used, &units)?;
    if new == old {
        return Ok(None);
    }
    let mut doc = world.resource_mut::<ActiveDocument>();
    let mark = doc.history.undo_len();
    let opened = doc.history.last_step();
    let renamed = new.name != old.name;
    // (A List's name is its title alone.)
    if renamed && old.defines_variable() {
        doc.execute(&RenameConfigName {
            element: d.element,
            from: old.name.clone(),
            to: new.name.clone(),
        })
        .map_err(|e| e.to_string())?;
    }
    let mut c = doc
        .doc
        .element(d.element)
        .map(|e| e.configuration.clone())
        .ok_or_else(gone)?;
    let mut moved = None;
    // A value shown at the default stays at it; one the limits don't allow moves into them.
    let at_default = match (&old.kind, &new.kind) {
        (InputKind::Value { default: was, .. }, InputKind::Value { default, .. }) => {
            let shown = old.resolve_value(c.active.get(d.input));
            (shown == Resolved::Number(*was)).then_some(*default)
        }
        _ => None,
    };
    if let Some(x) = at_default {
        c.active.set(d.input, InputValue::Number(x));
    } else if let InputKind::Value { limits, .. } = &new.kind
        && let Resolved::Number(x) = old.resolve_value(c.active.get(d.input))
        && limits.check(x, &|x| x.to_string()).is_err()
    {
        let x = limits.nearest(x);
        c.active.set(d.input, InputValue::Number(x));
        moved = Some(tr_with(
            "config-input-moved",
            &[("name", &new.name), ("value", &new.show(x, Some(&units)))],
        ));
    }
    let label = format!("Edit {}", new.name);
    if let Some(i) = c.input_mut(d.input) {
        // (Its columns as the rename left them.)
        let params = std::mem::take(&mut i.params);
        *i = ConfigInput { params, ..new };
    }
    let r = doc.execute(&EditConfiguration {
        element: d.element,
        configuration: c,
        label: label.clone(),
    });
    if let Err(e) = r {
        while doc.history.undo_len() > mark && doc.undo().is_some() {}
        doc.discard_since(mark);
        return Err(e.to_string());
    }
    // (An input closed to instances undoes in their assemblies too: not one scope.)
    if renamed && !doc.squash_since(mark, label) {
        let first = doc.history.undo_len().saturating_sub(1) > mark;
        let onto = first.then(|| doc.history.step_at(mark)).flatten();
        if let Some(onto) = onto.filter(|s| Some(*s) != opened) {
            doc.history.join_last(onto);
        }
    }
    Ok(moved)
}

// ---------------------------------------------------------------------------------------------
// Observers

fn on_select(ev: On<SelectChange>, q: Query<&Name>, mut commands: Commands) {
    let Ok(name) = q.get(ev.entity) else { return };
    let index = ev.index;
    match name.as_str() {
        "config-input-access" => commands.queue(move |world: &mut World| {
            let a = Access::ALL[index.min(3)];
            set_text(world, "config-input-access-hint", access_hint(a));
        }),
        "config-input-type" => commands.queue(move |world: &mut World| retype(world, index)),
        _ => {}
    }
}

/// The fields' numbers written in another type ("3 mm", "3 deg", "3").
fn retype(world: &mut World, index: usize) {
    let (Some((e, d)), Some(to)) = (dialog(world), ValueKind::ALL.get(index).copied()) else {
        return;
    };
    let Some(from) = d.kind.filter(|k| *k != to) else {
        return;
    };
    let units = world.resource::<ActiveDocument>().doc.units;
    let unit = field(world, "unit");
    let of = |kind: ValueKind| {
        let mut i = ConfigInput::value("", kind, 0.0);
        if kind == ValueKind::Number {
            i.unit = unit.clone();
        }
        i
    };
    let (a, b) = (of(from), of(to));
    for name in ["default", "min", "max", "allowed"] {
        let text = field(world, name);
        // (One that isn't a number stays as typed.)
        let new: Option<Vec<String>> = split_allowed(&text)
            .map(|p| a.parse(p, &units).ok().map(|x| b.show(x, Some(&units))))
            .collect();
        if let Some(new) = new.filter(|n| !n.is_empty()) {
            let name = format!("config-input-{name}-field");
            cadrs_ui::input::set_field_text(world, &name, &new.join("; "));
        }
    }
    show_rows(world, &NUMBER_ROWS, to == ValueKind::Number);
    if let Some(mut d) = world.get_mut::<InputDialog>(e) {
        d.kind = Some(to);
    }
}

fn on_button(a: On<Activate>, q: Query<&Name>, mut commands: Commands) {
    match q.get(a.entity).map(|n| n.as_str()) {
        Ok("config-input-ok") => commands.queue(accept),
        Ok("config-input-cancel") => commands.queue(|world: &mut World| {
            if let Some((e, _)) = dialog(world) {
                world.trigger(DialogClose { entity: e });
            }
        }),
        _ => {}
    }
}

fn on_submit(ev: On<TextSubmit>, q: Query<&Name>, mut commands: Commands) {
    if q.get(ev.entity)
        .is_ok_and(|n| n.as_str().starts_with("config-input-"))
    {
        commands.queue(accept);
    }
}

/// Makes a Value input of `target`, at the value it has now, and opens its properties.
pub(crate) fn expose(world: &mut World, element: ElementId, target: cfg::ParamTarget) {
    let doc = &world.resource::<ActiveDocument>().doc;
    let Some(name) = doc
        .element(element)
        .map(|el| cfg::exposed_name(doc, el, &target))
    else {
        return;
    };
    let input = ConfigInputId::new();
    if crate::configuration_ui::run(
        world,
        &cfg::ExposeParameter {
            element,
            input,
            target,
            name,
        },
    ) {
        *world.resource_mut::<crate::side_panel::SidePanel>() =
            crate::side_panel::SidePanel::Configuration;
        open(world, element, input);
    }
}
