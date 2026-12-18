//! **Configurations at the top of the feature list**, as Onshape shows them: while the Part
//! Studio has configuration inputs, a collapsible "Configurations" block above Default geometry
//! picks the configuration shown, one row per input in the Configuration panel's order: a
//! List's rows in a dropdown, a Checkbox, a Value's value typed in. Each change is one undo
//! step ([`cfg::SetActiveConfiguration`], through [`config_table::show_value`]). With presets, a
//! **Preset** row above them shows one ([`cfg::ShowPreset`]). A row right-clicked has the
//! input's menu, as its title in the Configuration panel ([`crate::configuration_ui`]):
//! **Properties…**.
//!
//! Names: the block `feature-configurations-section`, its header `feature-configurations`,
//! the presets' select `feature-config-preset`, each input's control `feature-config-<k>` (a List's select, its options
//! `feature-config-<k>-option-<row>`), `feature-config-<k>-checked`, `feature-config-<k>-value`,
//! `k` counted from 1.

use bevy::prelude::*;
use bevy::text::FontWeight;
use cadrs_core::ElementId;
use cadrs_core::configuration::{self as cfg, InputKind};
use cadrs_core::ids::ConfigInputId;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::prelude::*;
use cadrs_ui::{CheckboxChange, Select, SelectChange, SelectState, TreeToggle};

use crate::config_table::{self, ConfigElement, ConfigRole};
use crate::{ActiveDocument, AppState};

pub struct ConfigurationTreePlugin;

impl Plugin for ConfigurationTreePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ConfigTreeOpen>()
            .add_systems(Update, sync_tree.run_if(in_state(AppState::Document)))
            .add_observer(on_toggle)
            .add_observer(on_select)
            .add_observer(on_check);
    }
}

/// Whether the block is open (it stays as left across tabs and documents).
#[derive(Resource, Debug, Clone, Copy)]
struct ConfigTreeOpen(bool);

impl Default for ConfigTreeOpen {
    fn default() -> Self {
        Self(true)
    }
}

/// The block, and what its rows were last built from.
#[derive(Component, Debug, Default)]
struct ConfigTreeSection(String);

#[derive(Component, Debug, Clone, Copy)]
struct ConfigTreeHeader;

/// A List's dropdown: its Part Studio and input.
#[derive(Component, Debug, Clone, Copy)]
struct TreeList(ElementId, ConfigInputId);

/// The presets' dropdown.
#[derive(Component, Debug, Clone, Copy)]
struct TreePreset(ElementId);

/// A Checkbox's tick.
#[derive(Component, Debug, Clone, Copy)]
struct TreeCheck(ElementId, ConfigInputId);

/// The block's empty container in the feature list's pane, filled by [`sync_tree`].
pub(crate) fn section(p: &mut ChildSpawnerCommands) {
    p.spawn((
        Name::new("feature-configurations-section"),
        ConfigTreeSection::default(),
        Node {
            display: Display::None,
            flex_shrink: 0.0,
            flex_direction: FlexDirection::Column,
            ..default()
        },
    ));
}

fn sync_tree(
    doc: Option<Res<ActiveDocument>>,
    open: Res<ConfigTreeOpen>,
    q: Query<Ref<ConfigTreeSection>>,
    mut commands: Commands,
) {
    if q.iter().any(|s| s.is_added()) || doc.is_some_and(|d| d.is_changed()) || open.is_changed() {
        commands.queue(fill);
    }
}

/// What the rows show: the inputs (not their columns) and the configuration shown.
fn key_of(el: &cadrs_core::Element, open: bool) -> String {
    let inputs: Vec<_> = el
        .configuration
        .inputs
        .iter()
        .map(|i| (i.id, &i.name, &i.kind, &i.unit))
        .collect();
    let c = &el.configuration;
    let presets: Vec<_> = c.presets.iter().map(|p| (p.id, &p.name)).collect();
    let shown = c.shown_preset().map(|(p, m)| (p.id, m));
    format!(
        "{:?}{inputs:?}{:?}{presets:?}{shown:?}{open}",
        el.id, c.active
    )
}

fn fill(world: &mut World) {
    let open = world.resource::<ConfigTreeOpen>().0;
    let studio = world.get_resource::<ActiveDocument>().and_then(|d| {
        d.active_element()
            .filter(|e| e.is_studio())
            .filter(|e| !e.configuration.is_empty())
            .map(|e| (key_of(e, open), e.id, e.configuration.clone()))
    });
    let key = studio.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    let mut q = world.query::<(Entity, &mut ConfigTreeSection)>();
    let sections: Vec<Entity> = q
        .iter_mut(world)
        .filter_map(|(e, mut s)| {
            (s.0 != key).then(|| {
                s.0 = key.clone();
                e
            })
        })
        .collect();
    if sections.is_empty() {
        return;
    }
    let t = world.resource::<Theme>().clone();
    for section in sections {
        world.entity_mut(section).despawn_related::<Children>();
        let display = if studio.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        world
            .entity_mut(section)
            .entry::<Node>()
            .and_modify(move |mut n| n.display = display);
        let Some((_, element, c)) = studio.clone() else {
            continue;
        };
        world.entity_mut(section).insert(ConfigElement(element));
        let units = world.resource::<ActiveDocument>().doc.units;
        let mut commands = world.commands();
        commands.entity(section).with_children(|s| {
            s.spawn((
                TreeItem::new("feature-configurations", tr("shell-doc-configurations"))
                    .icon("configurations", 16.0)
                    .disclosure(Some(open))
                    .left(2.0)
                    .build(&t),
                ConfigTreeHeader,
            ));
            if open {
                preset_row(s, &t, element, &c);
                for (k, input) in c.inputs.iter().enumerate() {
                    input_row(s, &t, &units, element, k + 1, input, &c.active);
                }
            }
            // The line between the block and Default geometry.
            s.spawn(Node {
                height: Val::Px(1.0),
                margin: UiRect::new(Val::Px(8.0), Val::Px(12.0), Val::Px(4.0), Val::Px(4.0)),
                ..default()
            })
            .insert(BackgroundColor(t.border));
        });
        world.flush();
    }
}

/// **Preset** over the inputs, with presets.
fn preset_row(s: &mut ChildSpawnerCommands, t: &Theme, element: ElementId, c: &cfg::Configuration) {
    if c.presets.is_empty() {
        return;
    }
    s.spawn((Name::new("feature-config-preset-row"), row_node()))
        .with_children(|row| {
            name_text(row, t, tr("config-preset"));
            let shown = c.shown_preset();
            let mut sel = Select::new("feature-config-preset");
            // (What it is while it is no preset as it stands, first in the list.)
            let extra = match shown {
                None => Some(tr("config-preset-custom")),
                Some((p, true)) => Some(tr_with("config-preset-modified", &[("name", &p.name)])),
                _ => None,
            };
            let at = match (&extra, shown) {
                (None, Some((p, _))) => c.presets.iter().position(|x| x.id == p.id),
                _ => None,
            };
            if let Some(text) = extra {
                sel = sel.keyed_option("now", text, true);
            }
            for (k, p) in c.presets.iter().enumerate() {
                sel = sel.keyed_option((k + 1).to_string(), p.name.clone(), true);
            }
            row.spawn((sel.selected(at.unwrap_or(0)).build(t), TreePreset(element)));
        });
}

fn row_node() -> Node {
    Node {
        min_height: Val::Px(26.0),
        padding: UiRect::new(Val::Px(24.0), Val::Px(12.0), Val::Px(1.0), Val::Px(1.0)),
        align_items: AlignItems::Center,
        column_gap: Val::Px(8.0),
        ..default()
    }
}

fn name_text(row: &mut ChildSpawnerCommands, t: &Theme, name: String) {
    row.spawn((
        t.text(
            name.clone(),
            t.font_base,
            FontWeight::NORMAL,
            t.muted_foreground,
        ),
        cadrs_ui::ellipsis::Ellipsis::default(),
        Node {
            width: Val::Percent(45.0),
            flex_shrink: 0.0,
            ..cadrs_ui::ellipsis::Ellipsis::node()
        },
        Tooltip::new(name),
        Pickable::default(),
    ));
}

/// One input's row: its name, and what picks its value.
fn input_row(
    s: &mut ChildSpawnerCommands,
    t: &Theme,
    units: &cadrs_sketch::units::Units,
    element: ElementId,
    k: usize,
    input: &cfg::ConfigInput,
    active: &cfg::ConfigValues,
) {
    let resolved = input.resolve_value(active.get(input.id));
    s.spawn((
        Name::new(format!("feature-config-{k}-row")),
        crate::configuration_ui::InputTitle(input.id),
        ContextMenuTarget,
        row_node(),
    ))
    .with_children(|row| {
        // A Checkbox carries its name as its own label.
        if !matches!(input.kind, InputKind::Checkbox { .. }) {
            name_text(row, t, input.name.clone());
        }
        match (&input.kind, resolved) {
            (InputKind::List { rows, .. }, cfg::Resolved::Row(i)) => {
                let mut sel = Select::new(format!("feature-config-{k}"));
                for r in rows {
                    sel = sel.option(r.name.clone(), true);
                }
                row.spawn((sel.selected(i).build(t), TreeList(element, input.id)));
            }
            (InputKind::Checkbox { .. }, cfg::Resolved::Checked(on)) => {
                row.spawn((
                    Checkbox::new(format!("feature-config-{k}-checked"))
                        .label(input.name.clone())
                        .checked(on)
                        .build(t),
                    TreeCheck(element, input.id),
                ));
            }
            // (Committed by the configuration table's own handler: the block is a
            // `ConfigElement`.)
            (InputKind::Value { limits, .. }, cfg::Resolved::Number(x))
                if !limits.allowed.is_empty() =>
            {
                let mut sel = Select::new(format!("feature-config-{k}-value"));
                for a in &limits.allowed {
                    sel = sel.option(input.show(*a, Some(units)), true);
                }
                if let Some(at) = limits
                    .allowed
                    .iter()
                    .position(|a| (a - x).abs() <= 1e-9 * a.abs().max(1.0))
                {
                    sel = sel.selected(at);
                }
                row.spawn((ConfigRole::Pick(input.id), sel.build(t)));
            }
            (InputKind::Value { .. }, cfg::Resolved::Number(x)) => {
                row.spawn((
                    ConfigRole::Value(input.id),
                    TextInput::new(format!("feature-config-{k}-value"))
                        .value(input.show(x, Some(units)))
                        .width(Val::Percent(100.0))
                        .height(22.0)
                        .select_all_on_focus()
                        .build(t),
                ));
            }
            _ => {}
        }
    });
}

fn on_toggle(
    ev: On<TreeToggle>,
    q: Query<(), With<ConfigTreeHeader>>,
    mut open: ResMut<ConfigTreeOpen>,
) {
    if q.contains(ev.entity) {
        open.0 = !open.0;
    }
}

fn on_select(
    ev: On<SelectChange>,
    q: Query<&TreeList>,
    q_preset: Query<(&TreePreset, &SelectState)>,
    mut commands: Commands,
) {
    if let Ok((&TreePreset(element), state)) = q_preset.get(ev.entity) {
        let key = state.keys.get(ev.index).cloned().flatten();
        let k = key.and_then(|k| k.parse::<usize>().ok());
        commands.queue(move |world: &mut World| {
            let preset = k.and_then(|k| {
                let doc = &world.resource::<ActiveDocument>().doc;
                let c = &doc.element(element)?.configuration;
                c.presets.get(k.wrapping_sub(1)).map(|p| p.id)
            });
            if let Some(preset) = preset {
                config_table::run(world, &cfg::ShowPreset { element, preset });
            }
        });
        return;
    }
    let Ok(&TreeList(element, input)) = q.get(ev.entity) else {
        return;
    };
    let index = ev.index;
    commands.queue(move |world: &mut World| {
        let row = world
            .resource::<ActiveDocument>()
            .doc
            .element(element)
            .and_then(|e| match &e.configuration.input(input)?.kind {
                InputKind::List { rows, .. } => rows.get(index).map(|r| r.id),
                _ => None,
            });
        if let Some(row) = row {
            config_table::show_value(world, element, input, cfg::InputValue::Row(row));
        }
    });
}

fn on_check(ev: On<CheckboxChange>, q: Query<&TreeCheck>, mut commands: Commands) {
    let Ok(&TreeCheck(element, input)) = q.get(ev.entity) else {
        return;
    };
    let on = ev.checked;
    commands.queue(move |world: &mut World| {
        config_table::show_value(world, element, input, cfg::InputValue::Checked(on));
    });
}
