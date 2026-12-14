//! **Configurations at the top of the feature list**, as Onshape shows them: while the Part
//! Studio has configuration inputs, a collapsible "Configurations" block above Default geometry
//! picks the configuration shown, one row per input in the Configuration panel's order: a
//! List's rows in a dropdown, a Checkbox, a Value's value typed in. Each change is one undo
//! step ([`cfg::SetActiveConfiguration`], through [`config_table::show_value`]).
//!
//! Names: the block `feature-configurations-section`, its header `feature-configurations`,
//! each input's control `feature-config-<k>` (a List's select, its options
//! `feature-config-<k>-option-<row>`), `feature-config-<k>-checked`, `feature-config-<k>-value`,
//! `k` counted from 1.

use bevy::prelude::*;
use bevy::text::FontWeight;
use cadrs_core::ElementId;
use cadrs_core::configuration::{self as cfg, InputKind};
use cadrs_core::ids::ConfigInputId;
use cadrs_ui::i18n::tr;
use cadrs_ui::prelude::*;
use cadrs_ui::{CheckboxChange, Select, SelectChange, TreeToggle};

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
fn key_of(el: &cadrs_core::Element, open: bool, refusals: config_table::ConfigRefusals) -> String {
    let inputs: Vec<_> = el
        .configuration
        .inputs
        .iter()
        .map(|i| (i.id, &i.name, &i.kind))
        .collect();
    // (A refused value typed in is put back: [`config_table::ConfigRefusals`].)
    format!(
        "{:?}{inputs:?}{:?}{open}{refusals:?}",
        el.id, el.configuration.active
    )
}

fn fill(world: &mut World) {
    let open = world.resource::<ConfigTreeOpen>().0;
    let refusals = world
        .get_resource::<config_table::ConfigRefusals>()
        .copied()
        .unwrap_or_default();
    let studio = world.get_resource::<ActiveDocument>().and_then(|d| {
        d.active_element()
            .filter(|e| e.is_studio())
            .filter(|e| !e.configuration.is_empty())
            .map(|e| (key_of(e, open, refusals), e.id, e.configuration.clone()))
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
        Node {
            min_height: Val::Px(26.0),
            padding: UiRect::new(Val::Px(24.0), Val::Px(12.0), Val::Px(1.0), Val::Px(1.0)),
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        },
    ))
    .with_children(|row| {
        // A Checkbox carries its name as its own label.
        if !matches!(input.kind, InputKind::Checkbox { .. }) {
            row.spawn((
                t.text(
                    input.name.clone(),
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
                Tooltip::new(input.name.clone()),
                Pickable::default(),
            ));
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
            // Allowed values (#850): a dropdown (picked through the table's own handler too).
            (InputKind::Value { .. }, cfg::Resolved::Number(x))
                if !matches!(&input.kind, InputKind::Value { allowed, .. } if allowed.is_empty()) =>
            {
                if let Some(sel) = config_table::allowed_select(
                    format!("feature-config-{k}-value"),
                    &input.kind,
                    x,
                    units,
                ) {
                    row.spawn((ConfigRole::Value(input.id), sel.build(t)));
                }
            }
            (InputKind::Value { kind, .. }, cfg::Resolved::Number(x)) => {
                row.spawn((
                    ConfigRole::Value(input.id),
                    TextInput::new(format!("feature-config-{k}-value"))
                        .value(units.with_unit(x, kind.quantity()))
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

fn on_select(ev: On<SelectChange>, q: Query<&TreeList>, mut commands: Commands) {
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
