//! **Configurations** in the app (Onshape's Configuration panel; the model is
//! [`cadrs_core::configuration`]).
//!
//! - **The Configuration panel** (the tab bar's `panel-configuration`, icon `configurations`;
//!   studios only) docks beside the viewport. **Add input** adds a **List**, a **Value** or a
//!   **Checkbox**, its name open for editing. The **Presets** come first, and **Preview** shows
//!   what those who use the studio see ([`crate::config_presets`]). Each input has its title (a
//!   menu: **Properties…**, its limits, default and who sets it
//!   ([`crate::config_input_dialog`]), **Rename**, **Move up**, **Move down**, **Delete**, and
//!   for a Checkbox **Checked by default**) and its
//!   configuration table, the same one the node view's input nodes show
//!   ([`crate::config_table`]): a column per configuration (click one to show it: its ✓ and
//!   its column tinted), a row per configured parameter, + Output.
//!
//!   Values typed in are Variable features (or a Variable Studio's): a List's column can set a
//!   Variable feature's value.
//! - **The feature list's Configurations block** ([`crate::configuration_tree`]): each input's
//!   value picked above Default geometry, with the panel open or not.
//! - **Configure ▸** on a feature's menu ([`configure_entries`]): its fields, a sketch's
//!   dimensions or a Variable's value, each adding a column to a List or Checkbox (a ✓ on the
//!   configured ones: picking one again removes its column). Dynamic suppression ▸
//!   **Suppress by configuration** configures whether it is suppressed. With no List or
//!   Checkbox yet, a List named "Configuration" is made, with the row "Default". **Expose as
//!   input ▸** makes a Value input of a field, at the value it has.
//! - **Configure ▸** on a part's menu in the Parts list ([`configure_property_entries`]): its
//!   Name, Part number, Description, Revision, Vendor, Category, custom properties, Material
//!   (a drop-down of the libraries' materials) and Appearance (`#RRGGBB`, optionally ` 50%`),
//!   each a text column "Part 1 · Part number" (an empty cell: not set). The Properties dialog then edits the configuration shown.
//! - **Properties** in the panel of a studio that places instances ([`on_button`]): the
//!   studio's own Part number, Description, Revision, Vendor, Category and custom properties
//!   as an assembly, each a text column "Gearbox · Part number": what its row in a parent's
//!   BOM reads in each configuration.
//! - **Assembly instances**: the instance menu's **Configuration ▸** ([`instance_menu_item`])
//!   opens **Configure…** ([`crate::assembly::instance_config`]) for the selected instances of
//!   the same studio, or picks a preset, a List's row or a Checkbox at once.
//! - **The Insert dialog** shows the configuration form of the picked studio
//!   ([`crate::config_form`]); instances take what is chosen in it.
//! - **A value a feature can't take** ([`reveal_problem`]): a sketch dimension typed as
//!   `#testcircle` while that output is 0 mm in the configuration shown opens the panel and the
//!   node view at its cell, outlined red in both, the panel's focused to be typed in.
//!
//! Names: the panel `configuration-panel` (`configuration-panel-close`), `configuration-add-input`
//! (its menu's `configuration-add-list`, `-checkbox`, `-value`), `configuration-properties` (its menu's
//! `configuration-property-configure-<p>`), the scrolled tables
//! `configuration-scroll`, each input's title `configuration-input-<k>`, its table's controls
//! `configuration-config-<input>-…` and `configuration-output-<name>-…`
//! ([`crate::config_table`]), the name editor `configuration-name`.

use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::text::FontWeight;
use cadrs_core::ElementId;
use cadrs_core::assembly::InstanceSource;
use cadrs_core::configuration::{
    self as cfg, Choice, ConfigChange, ConfigInput, Configuration, EditConfiguration, InputKind,
    InputValue, ParamTarget, UnconfigureParameter,
};
use cadrs_core::document::Element;
use cadrs_core::{ConfigInputId, FeatureId};
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::menu::{ContextMenuAnchor, MenuEntry};
use cadrs_ui::prelude::*;
use cadrs_ui::{InlineEditOptions, TextInputField, begin_inline_edit};

use crate::config_form::{ConfigForm, ConfigFormChange};
use crate::config_table::{self, ConfigElement, ConfigRole};
use crate::side_panel::{SidePanel, side_panel_header, side_panel_node};
use crate::viewport::ActiveKind;
use crate::{ActiveDocument, AppState};

pub struct ConfigurationPlugin;

impl Plugin for ConfigurationPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (sync_panel, sync_button, reveal_problem_cell)
                .chain()
                .after(crate::parts::PartsSet)
                .run_if(in_state(AppState::Document)),
        )
        .init_resource::<PanelWidth>()
        .add_observer(on_panel_resized)
        .add_observer(on_button)
        .add_observer(on_rename)
        .add_observer(on_context_menu)
        .add_observer(on_menu_action)
        .add_observer(on_insert_change);
    }
}

#[derive(Component)]
struct ConfigurationPanel;

/// What the panel was built from.
#[derive(Component, Debug, Clone, PartialEq)]
struct PanelKey(String);

/// An input's title row.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct InputTitle(pub ConfigInputId);

/// What an open menu of the panel is for.
#[derive(Component, Debug, Clone, Copy)]
enum PanelMenu {
    AddInput,
    /// The studio's own properties as an assembly.
    Properties,
    Input(ConfigInputId),
}

/// An input whose name is to open for editing once the panel shows it (one just added).
#[derive(Resource, Debug, Clone, Copy)]
struct PendingName(ConfigInputId);

/// A configuration value a feature can't take (a sketch dimension typed as `#testcircle` while
/// that output is 0 mm in the configuration shown), set by [`reveal_problem`]: its field is
/// outlined red in the panel and the node view until the dimension's editor closes.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct ConfigProblem {
    pub element: ElementId,
    pub at: ProblemAt,
    /// The panel's field is still to be scrolled to and focused.
    focus: bool,
}

/// Where a [`ConfigProblem`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProblemAt {
    /// Output `param`'s value in configuration `row` of a List or Checkbox.
    Cell {
        input: ConfigInputId,
        row: usize,
        param: usize,
    },
    /// A Value input's value.
    Value(ConfigInputId),
}

/// Where the problem is in `element`, if there is one.
pub fn problem_in(world: &World, element: ElementId) -> Option<ProblemAt> {
    world
        .get_resource::<ConfigProblem>()
        .filter(|p| p.element == element)
        .map(|p| p.at)
}

/// Whether `name` is a variable of the active Part Studio's configuration (an output's, a
/// Value's or a Checkbox's).
pub fn is_config_variable(world: &World, name: &str) -> bool {
    studio(world).is_some_and(|(_, el)| el.configuration.names().iter().any(|n| n == name))
}

/// Shows where `#name`, a configuration's variable, has the value a feature can't take: the
/// Configuration panel and the node view open, its cell in the configuration shown (or the
/// Value's field) outlined red in both, the panel's scrolled to and focused to be typed in.
/// Whether `name` is an output's or a Value's.
pub fn reveal_problem(world: &mut World, name: &str) -> bool {
    let Some((element, el)) = studio(world) else {
        return false;
    };
    let c = &el.configuration;
    let resolved = c.resolve(&c.active);
    let at = if let Some((input, _)) = c.column_named(name) {
        let (Some(k), Some(param)) = (
            c.inputs.iter().position(|i| i.id == input.id),
            input.params.iter().position(|p| p.name == name),
        ) else {
            return false;
        };
        let row = match resolved.get(k) {
            Some(cfg::Resolved::Row(i)) => *i,
            Some(cfg::Resolved::Checked(b)) => usize::from(*b),
            _ => return false,
        };
        ProblemAt::Cell {
            input: input.id,
            row,
            param,
        }
    } else if let Some(i) = c
        .input_named(name)
        .filter(|i| matches!(i.kind, InputKind::Value { .. }))
    {
        ProblemAt::Value(i.id)
    } else {
        return false;
    };
    world.insert_resource(ConfigProblem {
        element,
        at,
        focus: true,
    });
    if let Some(mut open) = world.get_resource_mut::<SidePanel>() {
        *open = SidePanel::Configuration;
    }
    if let Some(mut view) = world.get_resource_mut::<crate::node_view::NodeView>() {
        view.set(element, true);
    }
    true
}

/// Takes away the problem's red outline (its editor closed).
pub fn clear_problem(world: &mut World) {
    world.remove_resource::<ConfigProblem>();
}

/// The ✓ on the configuration shown.
pub(crate) const SHOWN_CHECK: Color = Color::srgb_u8(0x2e, 0x9e, 0x44);

/// The panel's left edge, dragged to make it wider or narrower.
const PANEL_EDGE: &str = "configuration-panel-edge";

/// The panel's width as its left edge was last dragged to (kept for the session); `None`: as
/// wide as its widest table.
#[derive(Resource, Debug, Clone, Copy, Default)]
struct PanelWidth(Option<f32>);

fn on_panel_resized(
    ev: On<cadrs_ui::SplitterMoved>,
    q: Query<&Name>,
    mut width: ResMut<PanelWidth>,
) {
    if q.get(ev.entity).is_ok_and(|n| n.as_str() == PANEL_EDGE) {
        width.0 = Some(ev.height);
    }
}

/// The left inset of an input's title and table (px).
const INSET: f32 = 10.0;

/// The active Part Studio, if it is one.
pub(crate) fn studio(world: &World) -> Option<(ElementId, Element)> {
    let d = world.get_resource::<ActiveDocument>()?;
    let el = d.active_element()?;
    el.is_studio().then(|| (el.id, el.clone()))
}

/// Runs a command; an error shows as a toast. Whether it was applied.
pub(crate) fn run(world: &mut World, cmd: &dyn cadrs_core::Command) -> bool {
    match world.resource_mut::<ActiveDocument>().execute(cmd) {
        Ok(()) => true,
        Err(e) => {
            crate::linked::error_toast(world, e.to_string());
            false
        }
    }
}

/// Edits the active Part Studio's configuration as one undo step (`f` false: nothing to do).
pub(crate) fn edit(
    world: &mut World,
    label: &str,
    f: impl FnOnce(&mut Configuration, &Element) -> bool,
) {
    let Some((element, el)) = studio(world) else {
        return;
    };
    let mut c = el.configuration.clone();
    if !f(&mut c, &el) {
        return;
    }
    let cmd = EditConfiguration {
        element,
        configuration: c,
        label: label.into(),
    };
    if !run(world, &cmd) {
        refused(world);
    }
}

/// Builds the panel again after an edit was refused: its controls say what is, not what was
/// picked.
pub(crate) fn refused(world: &mut World) {
    let mut q = world.query::<&mut PanelKey>();
    for mut k in q.iter_mut(world) {
        k.0.clear();
    }
    world.resource_mut::<ActiveDocument>().set_changed();
}

// ---- The panel ---------------------------------------------------------------------------

fn sync_panel(
    doc: Option<Res<ActiveDocument>>,
    open: Res<SidePanel>,
    kind: Res<ActiveKind>,
    problem: Option<Res<ConfigProblem>>,
    mut last_problem: Local<Option<ProblemAt>>,
    q_panel: Query<Entity, With<ConfigurationPanel>>,
    mut commands: Commands,
) {
    let now = problem.as_ref().map(|p| p.at);
    let problem_changed = *last_problem != now;
    *last_problem = now;
    let want = *open == SidePanel::Configuration
        && matches!(*kind, ActiveKind::PartStudio | ActiveKind::Assembly)
        && doc
            .as_ref()
            .is_some_and(|d| d.active_element().is_some_and(|e| e.is_studio()));
    if !want {
        for e in &q_panel {
            commands.entity(e).try_despawn();
        }
        return;
    }
    if doc.as_ref().is_some_and(|d| d.is_changed())
        || open.is_changed()
        || kind.is_changed()
        || problem_changed
        || q_panel.is_empty()
    {
        commands.queue(rebuild);
    }
}

/// The tab bar's Configuration button shows in studios only (set on every button when the
/// tab kind changes, and on one just spawned).
fn sync_button(
    kind: Res<ActiveKind>,
    mut q: Query<(Ref<Name>, &mut Node)>,
    q_new: Query<&Name, Added<Name>>,
) {
    let fresh = q_new.iter().any(|n| n.as_str() == "panel-configuration");
    if !kind.is_changed() && !fresh {
        return;
    }
    let d = if matches!(*kind, ActiveKind::PartStudio | ActiveKind::Assembly) {
        Display::Flex
    } else {
        Display::None
    };
    for (n, mut node) in &mut q {
        if n.as_str() == "panel-configuration" && node.display != d {
            node.display = d;
        }
    }
}

/// A column's heading ("Extrude 1 · Depth", "Part 1 · Part number"): parts named as the Parts
/// list shows them. For the MCP server's configuration tools, which a page doesn't run.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn target_label(world: &World, el: &Element, target: &ParamTarget) -> String {
    let settings = world
        .get_resource::<ActiveDocument>()
        .map(|d| d.doc.properties.clone())
        .unwrap_or_default();
    let cache = world.get_resource::<crate::parts::PartCache>();
    let name = |part: cadrs_core::PartId| {
        cache
            .and_then(|c| c.part_name(part))
            .map(str::to_string)
            .or_else(|| el.part_prop(part).and_then(|p| p.name.clone()))
            .unwrap_or_else(|| tr("view-part-fallback-name"))
    };
    if let ParamTarget::FolderSuppressed { folder, .. } = target {
        let folder = el.folders().iter().find(|f| f.id == *folder);
        return format!(
            "{} · Suppressed",
            folder.map_or("(deleted)", |f| f.name.as_str())
        );
    }
    target.label(el.features(), &settings, &name)
}

/// The headings of an input's columns: a target's own label, and an instance's input by its
/// instance ("Spindle <1> · Power").
pub(crate) fn column_labels(world: &World, element: ElementId, input: &ConfigInput) -> Vec<String> {
    let doc = &world.resource::<ActiveDocument>().doc;
    let Some(el) = doc.element(element) else {
        return Vec::new();
    };
    let none = |_: cadrs_core::PartId| String::new();
    input
        .params
        .iter()
        .map(|p| match p.target {
            ParamTarget::InstanceInput { .. } => cfg::label_in(&p.target, doc, el, &none),
            _ => p.target.label(el.features(), &doc.properties, &none),
        })
        .collect()
}

/// Each column's choices: an instance's Value input with allowed values offers them, as typed
/// ("100 mm"); empty, any value.
pub(crate) fn column_choices(
    world: &World,
    element: ElementId,
    input: &ConfigInput,
) -> Vec<Vec<String>> {
    let doc = &world.resource::<ActiveDocument>().doc;
    let el = doc.element(element);
    input
        .params
        .iter()
        .map(|p| {
            if let ParamTarget::Property {
                key: cadrs_core::properties::PropertyKey::Material,
                ..
            } = p.target
            {
                return material_names(doc);
            }
            let ParamTarget::InstanceInput {
                instance,
                input: of,
                ..
            } = p.target
            else {
                return Vec::new();
            };
            let Some(child) = el
                .and_then(|e| e.assembly.instance(instance))
                .and_then(|i| cfg::assembly_targets::source_configuration(doc, i))
            else {
                return Vec::new();
            };
            match child.input(of).map(|i| &i.kind) {
                Some(InputKind::Value { limits, .. }) => limits
                    .allowed
                    .iter()
                    .filter_map(|a| Some(child.input(of)?.show(*a, Some(&doc.units))))
                    .collect(),
                _ => Vec::new(),
            }
        })
        .collect()
}

/// The materials a Material column offers: the bundled library's, then the document's
/// libraries'.
fn material_names(doc: &cadrs_core::Document) -> Vec<String> {
    let mut out: Vec<String> = cadrs_core::material::search("")
        .iter()
        .map(|m| m.name.to_string())
        .collect();
    for l in &doc.material_libraries {
        for m in &l.materials {
            if !out.contains(&m.name) {
                out.push(m.name.clone());
            }
        }
    }
    out
}

fn rebuild(world: &mut World) {
    let Some((element, el)) = studio(world) else {
        return;
    };
    let c = el.configuration.clone();
    let resolved = c.resolve(&c.active);
    let units = world.resource::<ActiveDocument>().doc.units;
    let problem = problem_in(world, element);
    let theme_key = format!("{:?}", world.resource::<Theme>().background);
    // (A custom property's column is headed by its name: #494, "(deleted property)" before.)
    let settings = world.resource::<ActiveDocument>().doc.properties.clone();
    let labels: Vec<Vec<String>> = c
        .inputs
        .iter()
        .map(|i| column_labels(world, element, i))
        .collect();
    let choices: Vec<Vec<Vec<String>>> = c
        .inputs
        .iter()
        .map(|i| column_choices(world, element, i))
        .collect();
    // (An output's kind and label follow the feature it configures.)
    let outputs: Vec<(cfg::ColumnKind, &String)> = c
        .inputs
        .iter()
        .flat_map(|i| &i.params)
        .zip(labels.iter().flatten())
        .map(|(p, label)| (p.kind(el.features()), label))
        .collect();
    let own = cfg::assembly_targets::configurable_own(&el, &settings);
    // (What reads a Value is listed under it.)
    let readers: Vec<Vec<String>> = c
        .inputs
        .iter()
        .map(|i| {
            cfg::readers_of(el.features(), &i.name)
                .iter()
                .map(|p| p.label(el.features(), &settings, &|_| String::new()))
                .collect()
        })
        .collect();
    let key = PanelKey(format!(
        "{readers:?}{c:?}{units:?}{problem:?}{theme_key}{outputs:?}{choices:?}{}",
        own.len()
    ));
    let mut q = world.query_filtered::<(Entity, &PanelKey), With<ConfigurationPanel>>();
    let panels: Vec<(Entity, PanelKey)> = q.iter(world).map(|(e, k)| (e, k.clone())).collect();
    if panels.iter().any(|(_, k)| *k == key) {
        open_pending(world);
        return;
    }
    for (e, _) in panels {
        world.entity_mut(e).despawn();
    }
    let t = world.resource::<Theme>().clone();
    let widest = c
        .inputs
        .iter()
        .map(config_table::table_width)
        .fold(0.0, f32::max);
    let width = world
        .resource::<PanelWidth>()
        .0
        .unwrap_or_else(|| (widest + 2.0 * INSET + 16.0).clamp(280.0, 760.0));
    let panel = world
        .spawn((
            Name::new("configuration-panel"),
            ConfigurationPanel,
            ConfigElement(element),
            key,
            DespawnOnExit(AppState::Document),
            side_panel_node(&t),
        ))
        .id();
    world
        .entity_mut(panel)
        .entry::<Node>()
        .and_modify(move |mut n| {
            n.width = Val::Px(width);
            n.flex_direction = FlexDirection::Column;
            // (Not clipped: its left edge's grip reaches into the gap beside it. The tables
            // scroll and clip themselves.)
            n.overflow = Overflow::visible();
        });
    let mut body = None;
    let mut commands = world.commands();
    commands.entity(panel).with_children(|p| {
        p.spawn(cadrs_ui::left_edge(
            PANEL_EDGE,
            panel,
            crate::document::PANEL_GAP + 1.0,
            320.0,
            240.0,
        ));
        side_panel_header(p, &t, &tr("config-title"), "configuration-panel-close");
        p.spawn(Node {
            padding: UiRect::new(Val::Px(8.0), Val::Px(8.0), Val::Px(6.0), Val::Px(6.0)),
            column_gap: Val::Px(6.0),
            ..default()
        })
        .with_children(|r| {
            r.spawn(
                cadrs_ui::Button::new("configuration-add-input")
                    .label(tr("config-add-input"))
                    .icon("plus")
                    .small()
                    .build(&t),
            )
            .insert(Tooltip::new(tr("config-add-input-tooltip")));
            if !own.is_empty() {
                r.spawn(
                    cadrs_ui::Button::new("configuration-properties")
                        .label(tr("config-properties"))
                        .icon("configure-properties")
                        .small()
                        .build(&t),
                )
                .insert(Tooltip::new(tr("config-properties-tooltip")));
            }
            if !c.inputs.is_empty() {
                r.spawn(
                    cadrs_ui::Button::new("configuration-preview")
                        .label(tr("config-preview"))
                        .icon("visible")
                        .small()
                        .build(&t),
                )
                .insert(Tooltip::new(tr("config-preview-tooltip")));
            }
        });
        if c.inputs.is_empty() {
            p.spawn((
                Name::new("configuration-empty"),
                t.text(
                    tr("config-empty"),
                    11.5,
                    FontWeight::NORMAL,
                    t.muted_foreground,
                ),
                Node {
                    margin: UiRect::all(Val::Px(10.0)),
                    ..default()
                },
            ))
            .insert(TextLayout::default());
            return;
        }
        body = Some(
            p.spawn((
                Name::new("configuration-scroll"),
                Node {
                    flex_direction: FlexDirection::Column,
                    overflow: Overflow::scroll(),
                    flex_grow: 1.0,
                    min_height: Val::Px(0.0),
                    padding: UiRect::new(Val::Px(INSET), Val::Px(INSET), Val::ZERO, Val::Px(8.0)),
                    ..default()
                },
            ))
            .id(),
        );
    });
    world.flush();
    // The inputs, each its title and its table (built in the world, as the node view's are).
    if let Some(body) = body {
        let features = el.features().to_vec();
        world.entity_mut(body).with_children(|b| {
            crate::config_presets::section(b, &t, &c);
            for (k, (input, r)) in c.inputs.iter().zip(&resolved).enumerate() {
                title(b, &t, k, input);
                config_table::spawn_table(
                    b,
                    &t,
                    &config_table::TableSpec {
                        prefix: "configuration",
                        input,
                        resolved: *r,
                        features: &features,
                        settings: &settings,
                        labels: &labels[k],
                        choices: &choices[k],
                        units,
                        problem,
                        link: config_table::ColumnsLink {
                            element,
                            input: input.id,
                            panel: true,
                        },
                    },
                );
            }
            if !c.inputs.is_empty() {
                config_table::spawn_rules(b, &t, &c);
            }
        });
    }
    let mut q_area =
        world.query_filtered::<(Entity, &ChildOf), With<crate::side_panel::SideDock>>();
    let Some((area, parent)) = q_area.iter(world).next().map(|(e, c)| (e, c.parent())) else {
        return;
    };
    let at = world
        .get::<Children>(parent)
        .and_then(|c| c.iter().position(|e| e == area))
        .map_or(0, |i| i + 1);
    world.entity_mut(parent).insert_children(at, &[panel]);
    open_pending(world);
}

/// An input's title: its name (renamed in place), its kind, its menu.
fn title(b: &mut ChildSpawner, t: &Theme, k: usize, input: &ConfigInput) {
    let icon = match input.kind {
        InputKind::List { .. } => "list",
        InputKind::Checkbox { .. } => "check",
        InputKind::Value { .. } => "variables",
    };
    let kind = input.kind.label().to_string();
    let trailing = if input.access.is_public() {
        kind
    } else {
        let access = crate::config_input_dialog::access_label(input.access);
        format!("{kind} · {access}")
    };
    let tip = if input.description.is_empty() {
        tr_with("config-input-tooltip", &[("name", &input.name)])
    } else {
        input.description.clone()
    };
    let mut title = b.spawn((
        TreeItem::new(format!("configuration-input-{}", k + 1), input.name.clone())
            .icon(icon, 15.0)
            .icon_color(t.muted_foreground)
            .left(0.0)
            .weight(FontWeight::MEDIUM)
            .editable()
            .trailing(Some(trailing), t.muted_foreground)
            .build(t),
        InputTitle(input.id),
        ContextMenuTarget,
        Tooltip::new(tip),
    ));
    if let Some(mut n) = title.get_mut::<Node>() {
        n.height = Val::Px(28.0);
        n.margin.top = Val::Px(if k == 0 { 2.0 } else { 10.0 });
        n.flex_shrink = 0.0;
    }
}

/// Puts the problem's field in the panel in view and gives it the focus, once the panel shows
/// it (given up after a second).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn reveal_problem_cell(
    problem: Option<ResMut<ConfigProblem>>,
    mut frames: Local<u32>,
    q_panel: Query<Entity, With<ConfigurationPanel>>,
    q_roles: Query<(
        Entity,
        &ConfigRole,
        &Children,
        &ComputedNode,
        &bevy::ui::UiGlobalTransform,
    )>,
    q_parent: Query<&ChildOf>,
    q_field: Query<(), With<TextInputField>>,
    mut q_scroll: Query<(
        &Name,
        &ComputedNode,
        &bevy::ui::UiGlobalTransform,
        &mut ScrollPosition,
    )>,
    mut focus: ResMut<InputFocus>,
) {
    let Some(mut problem) = problem.filter(|p| p.focus) else {
        *frames = 0;
        return;
    };
    *frames += 1;
    if *frames > 60 {
        problem.focus = false;
        return;
    }
    let Ok(panel) = q_panel.single() else {
        return;
    };
    let at = problem.at;
    // (The node view has the same field: the panel's.)
    let found = q_roles
        .iter()
        .filter(|(_, r, ..)| match (r, at) {
            (ConfigRole::Cell(i, j, k), ProblemAt::Cell { input, row, param }) => {
                *i == input && *j == param && *k == row
            }
            (ConfigRole::Value(i), ProblemAt::Value(v)) => *i == v,
            _ => false,
        })
        .find(|(e, ..)| q_parent.iter_ancestors(*e).any(|a| a == panel));
    let Some((_, _, kids, node, at)) = found else {
        return;
    };
    if node.size().x <= 0.0 {
        return;
    }
    if let Some((_, view, view_at, mut pos)) = q_scroll
        .iter_mut()
        .find(|(n, ..)| n.as_str() == "configuration-scroll")
    {
        let s = view.inverse_scale_factor();
        let rect = |n: &ComputedNode, g: &bevy::ui::UiGlobalTransform| {
            Rect::from_center_size(g.translation * s, n.size() * s)
        };
        let (cell, shown) = (rect(node, at), rect(view, view_at));
        let max = ((view.content_size() - view.size()) * s).max(Vec2::ZERO);
        // (Room above it for its configuration's heading, and as little scrolled sideways as
        // will show it, so the outputs' names stay in view where they can.)
        let (before, after) = (
            Vec2::new(16.0, 48.0).min(shown.size() / 3.0),
            Vec2::new(16.0, 16.0),
        );
        let mut want = pos.0;
        for axis in 0..2 {
            let (lo, hi) = (
                shown.min[axis] + before[axis],
                shown.max[axis] - after[axis],
            );
            if cell.min[axis] < lo {
                want[axis] -= lo - cell.min[axis];
            } else if cell.max[axis] > hi {
                want[axis] += cell.max[axis] - hi;
            }
            want[axis] = want[axis].clamp(0.0, max[axis]);
        }
        if want != pos.0 {
            pos.0 = want;
        }
    }
    if let Some(field) = kids.iter().find(|k| q_field.contains(*k)) {
        focus.set(field, FocusCause::Navigated);
    }
    problem.focus = false;
}

/// Opens the name of an input just added, once the panel shows it.
fn open_pending(world: &mut World) {
    let Some(PendingName(id)) = world.get_resource::<PendingName>().copied() else {
        return;
    };
    let Some(e) = panel_title(world, id) else {
        return;
    };
    world.remove_resource::<PendingName>();
    let name = studio(world)
        .and_then(|(_, el)| el.configuration.input(id).map(|i| i.name.clone()))
        .unwrap_or_default();
    begin_rename(world, e, name);
}

fn begin_rename(world: &mut World, e: Entity, name: String) {
    let theme = world.resource::<Theme>().clone();
    let mut opts = InlineEditOptions::new("configuration-name");
    opts.width = Val::Px(160.0);
    opts.height = 22.0;
    opts.font_size = Some(theme.font_sm);
    opts.weight = FontWeight::MEDIUM;
    opts.padding = Some(2.0);
    let mut commands = world.commands();
    begin_inline_edit(&mut commands, &theme, e, name, opts);
    world.flush();
}

// ---- Edits ---------------------------------------------------------------------------------

/// A name not yet taken: `base`, then `base2`, `base3`, ….
fn free_name(taken: &[String], base: &str) -> String {
    if !taken.iter().any(|n| n == base) {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base}{n}"))
        .find(|n| !taken.contains(n))
        .unwrap_or_default()
}

/// Adds an input of kind `kind` ("list", "variable", "checkbox"), its name open for editing.
pub fn add_input(world: &mut World, kind: &str) -> Option<ConfigInputId> {
    let (_, el) = studio(world)?;
    let taken: Vec<String> = el
        .configuration
        .inputs
        .iter()
        .map(|i| i.name.clone())
        .collect();
    let input = match kind {
        "list" => ConfigInput::list(&free_name(&taken, "Configuration"), &["Default"]),
        "value" => ConfigInput::value(&free_name(&taken, "Value"), cfg::ValueKind::Length, 0.0),
        _ => ConfigInput::checkbox(&free_name(&taken, "Checkbox"), false),
    };
    let id = input.id;
    let mut done = false;
    edit(world, "Add configuration input", |c, _| {
        c.inputs.push(input);
        done = true;
        true
    });
    if done {
        world.insert_resource(PendingName(id));
    }
    Some(id)
}

fn move_input(c: &mut Configuration, input: ConfigInputId, by: isize) -> bool {
    let Some(k) = c.inputs.iter().position(|i| i.id == input) else {
        return false;
    };
    let to = k as isize + by;
    if to < 0 || to as usize >= c.inputs.len() {
        return false;
    }
    c.inputs.swap(k, to as usize);
    true
}

// ---- Observers -----------------------------------------------------------------------------

fn on_button(a: On<Activate>, q: Query<&Name>, mut commands: Commands) {
    let Ok(n) = q.get(a.entity) else { return };
    let e = a.entity;
    if n.as_str() == "configuration-properties" {
        commands.queue(move |world: &mut World| {
            let Some((_, el)) = studio(world) else {
                return;
            };
            let at = below(world, e).unwrap_or_default();
            let doc = &world.resource::<ActiveDocument>().doc;
            let targets = cfg::assembly_targets::configurable_own(&el, &doc.properties);
            let mut menu = Menu::new("configuration-properties-menu")
                .min_width(160.0)
                .item_height(22.0);
            for (p, t) in targets.iter().enumerate() {
                menu = menu.item(
                    MenuItem::new(
                        format!("configuration-property-configure-{p}"),
                        t.label(el.features(), &doc.properties, &|_| String::new()),
                    )
                    .checked(el.configuration.param(t).is_some()),
                );
            }
            open_menu_at(world, at, menu, PanelMenu::Properties);
        });
        return;
    }
    if n.as_str() != "configuration-add-input" {
        return;
    }
    commands.queue(move |world: &mut World| {
        let at = below(world, e).unwrap_or_default();
        let menu = Menu::new("configuration-add-input-menu")
            .min_width(160.0)
            .item_height(22.0)
            .item(MenuItem::new("configuration-add-list", tr("config-list")).icon("list"))
            .item(MenuItem::new("configuration-add-checkbox", tr("config-checkbox")).icon("check"))
            .item(MenuItem::new("configuration-add-value", tr("config-value")).icon("variables"));
        open_menu_at(world, at, menu, PanelMenu::AddInput);
    });
}

/// Just under an entity's left edge, in logical pixels.
pub(crate) fn below(world: &World, e: Entity) -> Option<Vec2> {
    let r = world.get_entity(e).ok()?;
    let n = r.get::<ComputedNode>()?;
    let t = r.get::<bevy::ui::UiGlobalTransform>()?;
    let s = n.inverse_scale_factor();
    let size = n.size() * s;
    let c = t.translation * s;
    Some(Vec2::new(c.x - size.x / 2.0, c.y + size.y / 2.0))
}

fn open_menu_at(world: &mut World, at: Vec2, menu: Menu, what: PanelMenu) {
    let theme = world.resource::<Theme>().clone();
    let mut commands = world.commands();
    let anchor = open_context_menu(&mut commands, at, menu.build(&theme));
    commands
        .entity(anchor)
        .insert((what, DespawnOnExit(AppState::Document)));
    world.flush();
}

/// An input's title renamed in place (a Value's or Checkbox's `#name` wherever it is read).
fn on_rename(ev: On<InlineEditCommit>, q_title: Query<&InputTitle>, mut commands: Commands) {
    let Ok(t) = q_title.get(ev.entity).copied() else {
        return;
    };
    let name = ev.value.trim().to_string();
    if name.is_empty() {
        return;
    }
    commands.queue(move |world: &mut World| {
        if let Some((element, _)) = studio(world) {
            config_table::rename_input(world, element, t.0, name);
        }
    });
}

fn on_context_menu(
    ev: On<ContextMenuRequested>,
    q_title: Query<&InputTitle>,
    mut commands: Commands,
) {
    let at = ev.position;
    let Ok(t) = q_title.get(ev.entity).copied() else {
        return;
    };
    let id = t.0;
    commands.queue(move |world: &mut World| {
        let Some((_, el)) = studio(world) else { return };
        let c = &el.configuration;
        let Some(i) = c.input(id) else { return };
        let k = c.inputs.iter().position(|x| x.id == id).unwrap_or(0);
        let mut m = Menu::new("configuration-menu")
            .min_width(180.0)
            .item_height(22.0)
            .item(
                MenuItem::new("configuration-input-properties", tr("common-properties"))
                    .icon("properties"),
            )
            .item(MenuItem::new(
                "configuration-input-rename",
                tr("common-rename"),
            ))
            .item(MenuItem::new("configuration-input-up", tr("config-move-up")).disabled(k == 0))
            .item(
                MenuItem::new("configuration-input-down", tr("config-move-down"))
                    .disabled(k + 1 == c.inputs.len()),
            );
        if let InputKind::Checkbox { default } = i.kind {
            m = m.item(
                MenuItem::new(
                    "configuration-input-default-checked",
                    tr("config-checked-by-default"),
                )
                .checked(default),
            );
        }
        let m = m.separator().item(
            MenuItem::new("configuration-input-delete", tr("common-delete")).icon("remove-circle"),
        );
        open_menu_at(world, at, m, PanelMenu::Input(id));
    });
}

fn on_menu_action(
    ev: On<MenuAction>,
    q: Query<&PanelMenu, With<ContextMenuAnchor>>,
    mut commands: Commands,
) {
    let Ok(what) = q.get(ev.entity).copied() else {
        return;
    };
    let item = ev.item.clone();
    commands.queue(move |world: &mut World| menu_action(world, what, &item));
}

/// An input's title in the panel (its row in the feature list has the same menu).
fn panel_title(world: &mut World, id: ConfigInputId) -> Option<Entity> {
    let mut q = world.query_filtered::<(Entity, &InputTitle), With<cadrs_ui::InlineEdit>>();
    q.iter(world).find(|(_, t)| t.0 == id).map(|(e, _)| e)
}

fn menu_action(world: &mut World, what: PanelMenu, item: &str) {
    match (what, item) {
        (PanelMenu::AddInput, "configuration-add-list") => {
            add_input(world, "list");
        }
        (PanelMenu::AddInput, "configuration-add-checkbox") => {
            add_input(world, "checkbox");
        }
        (PanelMenu::AddInput, "configuration-add-value") => {
            add_input(world, "value");
        }
        (PanelMenu::Properties, item) => {
            let Some((_, el)) = studio(world) else {
                return;
            };
            let settings = world.resource::<ActiveDocument>().doc.properties.clone();
            let targets = cfg::assembly_targets::configurable_own(&el, &settings);
            configure_assembly_action(world, &targets, item);
        }
        (PanelMenu::Input(id), "configuration-input-properties") => {
            if let Some((element, _)) = studio(world) {
                crate::config_input_dialog::open(world, element, id);
            }
        }
        (PanelMenu::Input(id), "configuration-input-rename") => {
            // (From the feature list: where its title is.)
            *world.resource_mut::<SidePanel>() = SidePanel::Configuration;
            rebuild(world);
            let name = studio(world)
                .and_then(|(_, el)| el.configuration.input(id).map(|i| i.name.clone()));
            if let (Some(e), Some(name)) = (panel_title(world, id), name) {
                begin_rename(world, e, name);
            }
        }
        (PanelMenu::Input(id), "configuration-input-up" | "configuration-input-down") => {
            let by = if item.ends_with("up") { -1 } else { 1 };
            edit(world, "Move configuration input", |c, _| {
                move_input(c, id, by)
            });
        }
        (PanelMenu::Input(id), "configuration-input-default-checked") => {
            edit(world, "Edit configuration input", |c, _| {
                match c.input_mut(id).map(|i| &mut i.kind) {
                    Some(InputKind::Checkbox { default }) => {
                        *default = !*default;
                        true
                    }
                    _ => false,
                }
            });
        }
        (PanelMenu::Input(id), "configuration-input-delete") => {
            edit(world, "Delete configuration input", |c, _| {
                let n = c.inputs.len();
                c.inputs.retain(|i| i.id != id);
                c.inputs.len() != n
            });
        }
        _ => {}
    }
}

// ---- Configure ▸ (the feature menu) --------------------------------------------------------

/// The inputs a parameter can be configured by (every List and Checkbox).
fn table_inputs(c: &Configuration) -> Vec<&ConfigInput> {
    c.inputs.iter().collect()
}

/// The inputs `target` can be configured by, with their index in [`table_inputs`]: a Value input
/// only for a parameter with a quantity (a length, an angle, a number), never for a property
/// such as Material or for suppression.
fn inputs_for<'a>(
    c: &'a Configuration,
    target: &ParamTarget,
    features: &[cadrs_core::Feature],
) -> Vec<(usize, &'a ConfigInput)> {
    let numeric = target.quantity(features).is_some();
    table_inputs(c)
        .into_iter()
        .enumerate()
        .filter(|(_, i)| numeric || !matches!(i.kind, InputKind::Value { .. }))
        .collect()
}

/// A parameter's label in the Configure menu ("Depth", "D3", "Value").
fn param_label(target: &ParamTarget, el: &Element) -> String {
    let full = target.label(el.features(), &Default::default(), &|_| String::new());
    full.split_once(" · ")
        .map_or(full.clone(), |(_, l)| l.to_string())
}

/// The feature menu's **Configure ▸** entries for `feature` (none when it has nothing to
/// configure): item `feature-configure-<p>` (or `feature-configure-<p>-<i>` with several
/// Lists and Checkboxes), `p` indexing [`cfg::configurable`] and `i` the table inputs; then
/// **Expose as input ▸** (`feature-expose-<p>`).
pub fn configure_entries(
    el: &Element,
    feature: FeatureId,
    units: &cadrs_sketch::units::Units,
) -> Option<MenuItem> {
    let f = el.feature(feature)?;
    let c = &el.configuration;
    let inputs = table_inputs(c);
    let mut entries: Vec<MenuEntry> = cfg::configurable(f)
        .iter()
        .enumerate()
        .filter(|(_, t)| !matches!(t, ParamTarget::Suppressed { .. }))
        .map(|(p, t)| {
            let label = param_label(t, el);
            let by = c.param(t).map(|(i, _)| i.id).or_else(|| {
                c.inputs
                    .iter()
                    .find(|i| cfg::reads_input(el, t, i.id))
                    .map(|i| i.id)
            });
            // (A Value is named even alone: it is joined, not made a table of.)
            let joins = |i: &&ConfigInput| matches!(i.kind, InputKind::Value { .. });
            if inputs.len() > 1 || inputs.first().is_some_and(joins) {
                MenuItem::new(format!("feature-configure-{p}"), label)
                    .checked(by.is_some())
                    .submenu(
                        inputs
                            .iter()
                            .enumerate()
                            .map(|(k, i)| {
                                MenuItem::new(format!("feature-configure-{p}-{k}"), i.name.clone())
                                    .checked(by == Some(i.id))
                                    .into()
                            })
                            .collect(),
                    )
                    .into()
            } else {
                MenuItem::new(format!("feature-configure-{p}"), label)
                    .checked(by.is_some())
                    .into()
            }
        })
        .collect();
    if entries.is_empty() {
        return None;
    }
    // **Expose as input ▸**: a Value input of its own, at the value the field has.
    // Fields that can't be exposed are shown greyed with why: a List column already, or an
    // expression rather than a plain value.
    let expose: Vec<MenuEntry> = cfg::configurable(f)
        .iter()
        .enumerate()
        .filter(|(_, t)| t.quantity(el.features()).is_some())
        .map(|(p, t)| {
            let item = MenuItem::new(format!("feature-expose-{p}"), param_label(t, el));
            if cfg::exposable(el, t, units) {
                item
            } else if let Some((i, _)) = c.param(t) {
                item.disabled(true).tooltip(tr_with(
                    "config-expose-configured",
                    &[("input", i.name.as_str())],
                ))
            } else {
                item.disabled(true).tooltip(tr("config-expose-not-plain"))
            }
            .into()
        })
        .collect();
    if !expose.is_empty() {
        entries.push(MenuEntry::Separator);
        entries.push(
            MenuItem::new("feature-expose", tr("config-expose"))
                .submenu(expose)
                .into(),
        );
    }
    Some(
        MenuItem::new("feature-configure", tr("config-configure"))
            .icon("configurations")
            .submenu(entries),
    )
}

/// Dynamic suppression ▸ **Suppress by configuration**'s entry: a submenu of the Lists and
/// Checkboxes when there are several (`feature-suppress-by-configuration-<i>`).
pub fn suppress_entry(el: &Element, feature: FeatureId) -> MenuItem {
    let c = &el.configuration;
    let target = ParamTarget::Suppressed { feature };
    let inputs = inputs_for(c, &target, el.features());
    let by = c.param(&target).map(|(i, _)| i.id);
    let item = MenuItem::new(
        "feature-suppress-by-configuration",
        tr("shell-doc-suppress-by-configuration"),
    )
    .checked(by.is_some());
    if inputs.len() > 1 {
        item.submenu(
            inputs
                .iter()
                .map(|(k, i)| {
                    MenuItem::new(
                        format!("feature-suppress-by-configuration-{k}"),
                        i.name.clone(),
                    )
                    .checked(by == Some(i.id))
                    .into()
                })
                .collect(),
        )
    } else {
        item
    }
}

/// A Configure ▸ item picked on `feature`'s menu (`item`: `feature-configure-…` or
/// `feature-suppress-by-configuration…`): configures the parameter (making a List first when
/// there is no List or Checkbox), or removes its column when it is configured already. Opens
/// the Configuration panel.
pub fn configure_action(world: &mut World, feature: FeatureId, item: &str) {
    let Some((element, el)) = studio(world) else {
        return;
    };
    let Some(f) = el.feature(feature) else { return };
    if let Some(p) = item.strip_prefix("feature-expose-") {
        if let Some(t) = p
            .parse::<usize>()
            .ok()
            .and_then(|p| cfg::configurable(f).get(p).cloned())
        {
            crate::config_input_dialog::expose(world, element, t);
        }
        return;
    }
    let (target, input) = if let Some(rest) = item.strip_prefix("feature-configure-") {
        let mut it = rest.split('-').map(|s| s.parse::<usize>().ok());
        let (Some(Some(p)), k) = (it.next(), it.next().flatten()) else {
            return;
        };
        let Some(t) = cfg::configurable(f).get(p).cloned() else {
            return;
        };
        (t, k)
    } else if let Some(rest) = item.strip_prefix("feature-suppress-by-configuration") {
        let k = rest.strip_prefix('-').and_then(|s| s.parse::<usize>().ok());
        (ParamTarget::Suppressed { feature }, k)
    } else {
        return;
    };
    configure_target(world, element, &el, target, input);
}

/// A feature folder's **Configure suppression**: one column suppressing all its features, or
/// removed when there is one (#850).
pub fn configure_folder(world: &mut World, folder: FeatureId) {
    let Some((element, el)) = studio(world) else {
        return;
    };
    let features = cfg::folder_members(el.folders(), folder);
    if features.is_empty() {
        return;
    }
    let target = ParamTarget::FolderSuppressed { folder, features };
    configure_target(world, element, &el, target, None);
}

/// Configures `target` by the `input`th table input (any when `None`; a new List when there is
/// none), or removes its column when it is configured already; opens the Configuration panel.
fn configure_target(
    world: &mut World,
    element: ElementId,
    el: &Element,
    target: ParamTarget,
    input: Option<usize>,
) {
    let fit = inputs_for(&el.configuration, &target, el.features());
    let named = input.and_then(|k| fit.iter().find(|(j, _)| *j == k).map(|(_, i)| i.id));
    let first = fit.first().map(|(_, i)| i.id);
    // A Value input: the parameter reads its `#name` (or no longer does).
    let value = named.or(first).filter(|id| {
        matches!(
            el.configuration.input(*id).map(|i| &i.kind),
            Some(InputKind::Value { .. })
        )
    });
    if let Some(input) = value {
        if run(
            world,
            &cfg::ConnectValue {
                element,
                input,
                target,
            },
        ) {
            *world.resource_mut::<SidePanel>() = SidePanel::Configuration;
        }
        return;
    }
    // Configured already (by this input, or by any when none is named): removed.
    if let Some((by, _)) = el.configuration.param(&target)
        && named.is_none_or(|i| i == by.id)
    {
        run(world, &UnconfigureParameter { element, target });
        return;
    }
    // Else one step: off any other input, onto this one (a new List when there is none),
    // each row starting with the value it has now.
    let now = cfg::current_in(&target, &world.resource::<ActiveDocument>().doc, el);
    let Some(now) = now else {
        return;
    };
    let mut new_input = None;
    let mut done = false;
    edit(world, "Configure parameter", |c, _| {
        for i in &mut c.inputs {
            i.params.retain(|p| p.target != target);
        }
        let id = match named.or(first) {
            Some(id) => id,
            None => {
                let taken: Vec<String> = c.inputs.iter().map(|i| i.name.clone()).collect();
                let list = ConfigInput::list(&free_name(&taken, "Configuration"), &["Default"]);
                let id = list.id;
                c.inputs.push(list);
                new_input = Some(id);
                id
            }
        };
        let Some(i) = c.input_mut(id) else {
            return false;
        };
        let n = i.row_count();
        // (Named after the parameter by the edit: `#Extrude_1_Depth`.)
        i.params.push(cfg::ConfiguredParam {
            target,
            values: vec![now; n],
            name: String::new(),
        });
        done = true;
        true
    });
    if done {
        *world.resource_mut::<SidePanel>() = SidePanel::Configuration;
        if let Some(id) = new_input {
            world.insert_resource(PendingName(id));
        }
    }
}

/// An instance's or a mate's menu's **Configure ▸** entries (`<prefix>-configure-<p>`, `p`
/// indexing `targets`), checked where the table has the column already.
pub fn configure_assembly_entries(
    doc: &cadrs_core::Document,
    el: &Element,
    targets: &[ParamTarget],
    prefix: &str,
) -> MenuItem {
    let entries: Vec<MenuEntry> = targets
        .iter()
        .enumerate()
        .map(|(p, t)| {
            let full = cfg::label_in(t, doc, el, &|_| String::new());
            let label = full
                .split_once(" · ")
                .map_or(full.clone(), |(_, l)| l.to_string());
            MenuItem::new(format!("{prefix}-configure-{p}"), label)
                .checked(el.configuration.param(t).is_some())
                .into()
        })
        .collect();
    MenuItem::new(format!("{prefix}-configure"), tr("config-configure"))
        .icon("configurations")
        .disabled(entries.is_empty())
        .submenu(entries)
}

/// A [`configure_assembly_entries`] item picked: the column is made, or removed if it is there.
pub fn configure_assembly_action(world: &mut World, targets: &[ParamTarget], item: &str) {
    let Some((element, el)) = studio(world) else {
        return;
    };
    let Some(t) = item
        .rsplit_once("-configure-")
        .and_then(|(_, p)| targets.get(p.parse::<usize>().ok()?))
    else {
        return;
    };
    configure_target(world, element, &el, t.clone(), None);
}

// ---- Configure ▸ (the part menu) -----------------------------------------------------------

/// The part menu's **Configure ▸** entries for `part`'s properties (Name, Part number, …,
/// custom ones, Material, Appearance; not Mass or Unit of measure): item `part-configure-<p>`
/// (or `part-configure-<p>-<i>` with several Lists and Checkboxes), `p` indexing
/// [`cfg::configurable_properties`] and `i` the table inputs. A ✓ on the configured ones.
pub fn configure_property_entries(
    el: &Element,
    settings: &cadrs_core::properties::PropertySettings,
    part: cadrs_core::PartId,
) -> MenuItem {
    let c = &el.configuration;
    let entries: Vec<MenuEntry> = cfg::configurable_properties(part, settings)
        .iter()
        .enumerate()
        .map(|(p, t)| {
            let ParamTarget::Property { key, .. } = t else {
                unreachable!("configurable_properties gives properties")
            };
            let label = key.label(settings);
            let by = c.param(t).map(|(i, _)| i.id);
            let inputs = inputs_for(c, t, el.features());
            let item = MenuItem::new(format!("part-configure-{p}"), label).checked(by.is_some());
            if inputs.len() > 1 {
                item.submenu(
                    inputs
                        .iter()
                        .map(|(k, i)| {
                            MenuItem::new(format!("part-configure-{p}-{k}"), i.name.clone())
                                .checked(by == Some(i.id))
                                .into()
                        })
                        .collect(),
                )
                .into()
            } else {
                item.into()
            }
        })
        .collect();
    MenuItem::new("part-configure", tr("config-configure"))
        .icon("configurations")
        .submenu(entries)
}

/// A part menu's Configure ▸ item (`part-configure-<p>[-<i>]`): configures the property (or
/// removes its column), as [`configure_action`] does for a feature's parameter.
pub fn configure_property_action(world: &mut World, part: cadrs_core::PartId, item: &str) {
    let Some((element, el)) = studio(world) else {
        return;
    };
    let Some(rest) = item.strip_prefix("part-configure-") else {
        return;
    };
    let mut it = rest.split('-').map(|s| s.parse::<usize>().ok());
    let (Some(Some(p)), k) = (it.next(), it.next().flatten()) else {
        return;
    };
    let settings = world.resource::<ActiveDocument>().doc.properties.clone();
    let Some(target) = cfg::configurable_properties(part, &settings)
        .get(p)
        .cloned()
    else {
        return;
    };
    configure_target(world, element, &el, target, k);
}

// ---- Assembly instances ---------------------------------------------------------------------

/// The configured Part Studio of the instances (all of the same one), and their values (the
/// first's).
pub(crate) fn instances_studio(
    world: &World,
    assembly: ElementId,
    instances: &[cadrs_core::assembly::InstanceId],
) -> Option<(Element, Choice)> {
    let doc = &world.get_resource::<ActiveDocument>()?.doc;
    let a = doc.element(assembly)?.assembly_model()?;
    let mut studio: Option<ElementId> = None;
    let mut values = None;
    for id in instances {
        let i = a.instance(*id)?;
        let s = match &i.configuration {
            Some(c) => c.studio,
            None => i.source.element(),
        };
        if studio.is_some_and(|x| x != s) {
            return None;
        }
        studio = Some(s);
        if values.is_none() {
            values = Some(i.configuration.as_ref().map(|c| c.choice()));
        }
    }
    let el = doc.elements.iter().find(|e| Some(e.id) == studio)?;
    if el.configuration.is_empty() || !el.is_studio() {
        return None;
    }
    let values = values
        .flatten()
        .unwrap_or_else(|| el.configuration.active.clone().into());
    Some((el.clone(), values))
}

/// The instance menu's **Configuration ▸** for instances of a configured studio:
/// **Configure…** (`asm-config-open`, [`crate::assembly::instance_config`]), and to pick
/// without it, its presets (`asm-config-preset-<k>`, from 1), each List's rows
/// (`asm-config-<k>-<r>`) and each Checkbox (`asm-config-<k>-toggle`), ✓ on the instances'.
pub fn instance_menu_item(
    world: &World,
    assembly: ElementId,
    instances: &[cadrs_core::assembly::InstanceId],
) -> Option<MenuItem> {
    let (el, choice) = instances_studio(world, assembly, instances)?;
    let c = &el.configuration;
    let own = own_of(world, &el);
    let mut entries: Vec<MenuEntry> = vec![
        MenuItem::new("asm-config-open", tr("config-configure-open"))
            .icon("configurations")
            .into(),
    ];
    let now = c.preset_of(&own, &choice).filter(|(_, m)| !m);
    let now = now.map(|(p, _)| p.id);
    let presets: Vec<MenuEntry> = c
        .offered_presets()
        .iter()
        .chain(&own)
        .enumerate()
        .map(|(k, p)| {
            MenuItem::new(format!("asm-config-preset-{}", k + 1), p.name.clone())
                .checked(now == Some(p.id))
                .into()
        })
        .collect();
    if !presets.is_empty() {
        entries.push(MenuEntry::Separator);
        entries.extend(presets);
    }
    let entries = entries
        .into_iter()
        .chain(config_entries(c, &choice.values, "asm-config"))
        .collect();
    Some(
        MenuItem::new("asm-config", tr("config-instance-configuration"))
            .icon("configurations")
            .submenu(entries),
    )
}

fn own_of(world: &World, el: &Element) -> Vec<cfg::Preset> {
    if !el.configuration.takes_own_presets() {
        return Vec::new();
    }
    cfg::own_presets(&world.resource::<ActiveDocument>().doc, el.id)
}

/// The Lists (`<prefix>-<k>`, rows `<prefix>-<k>-<r>`) and Checkboxes (`<prefix>-<k>-toggle`)
/// those who use the studio set, as menu entries after a separator.
pub fn config_entries(
    c: &Configuration,
    values: &cfg::ConfigValues,
    prefix: &str,
) -> Vec<MenuEntry> {
    let mut entries: Vec<MenuEntry> = Vec::new();
    for (k, (input, r)) in c.inputs.iter().zip(c.resolve(values)).enumerate() {
        if !c.sets(input) {
            continue;
        }
        match (&input.kind, r) {
            (InputKind::List { rows, .. }, cfg::Resolved::Row(cur)) => entries.push(
                MenuItem::new(format!("{prefix}-{k}"), input.name.clone())
                    .submenu(
                        rows.iter()
                            .enumerate()
                            .map(|(j, row)| {
                                MenuItem::new(format!("{prefix}-{k}-{j}"), row.name.clone())
                                    .checked(j == cur)
                                    .into()
                            })
                            .collect(),
                    )
                    .into(),
            ),
            (InputKind::Checkbox { .. }, cfg::Resolved::Checked(on)) => entries.push(
                MenuItem::new(format!("{prefix}-{k}-toggle"), input.name.clone())
                    .checked(on)
                    .into(),
            ),
            _ => {}
        }
    }
    if !entries.is_empty() {
        entries.insert(0, MenuEntry::Separator);
    }
    entries
}

/// The change a [`config_entries`] item makes (`rest`: after the prefix and its "-").
pub fn config_entry_change(
    c: &Configuration,
    values: &cfg::ConfigValues,
    rest: &str,
) -> Option<ConfigChange> {
    let (k, what) = rest.split_once('-')?;
    let input = c.inputs.get(k.parse::<usize>().ok()?)?;
    let value = match &input.kind {
        InputKind::Checkbox { .. } if what == "toggle" => {
            let on = input.resolve_value(values.get(input.id));
            InputValue::Checked(!matches!(on, cfg::Resolved::Checked(true)))
        }
        InputKind::List { rows, .. } => InputValue::Row(rows.get(what.parse::<usize>().ok()?)?.id),
        _ => return None,
    };
    Some(ConfigChange::Input(input.id, value))
}

/// An `asm-config-…` item of the instance menu picked.
pub fn instance_menu_action(
    world: &mut World,
    assembly: ElementId,
    instances: Vec<cadrs_core::assembly::InstanceId>,
    item: &str,
) {
    let Some(rest) = item.strip_prefix("asm-config-") else {
        return;
    };
    if rest == "open" {
        crate::assembly::instance_config::open(world, assembly, instances);
        return;
    }
    let Some((el, choice)) = instances_studio(world, assembly, &instances) else {
        return;
    };
    let c = &el.configuration;
    let change = match rest.strip_prefix("preset-") {
        Some(k) => {
            let own = own_of(world, &el);
            k.parse::<usize>().ok().and_then(|k| {
                let mut all = c.offered_presets().iter().chain(&own);
                all.nth(k.wrapping_sub(1))
                    .map(|p| ConfigChange::Preset(p.id))
            })
        }
        None => config_entry_change(c, &choice.values, rest),
    };
    if let Some(change) = change {
        run(
            world,
            &cfg::ConfigureInstances {
                assembly,
                instances,
                changes: vec![change],
            },
        );
    }
}

// ---- The Insert dialog ----------------------------------------------------------------------
//
// Picking an item of a configured studio shows the configuration form under the tree
// (`insert-configuration`; the form `insert-config`, [`crate::config_form`]). It starts at the
// default preset, else the inputs' defaults; what is chosen is kept per studio while the dialog
// is open. The ghost follows it (the studio built in that configuration) and each instance
// inserted takes it, as Onshape's Insert dialog does.

/// The Insert dialog's configuration section (filled while the picked item is configured).
#[derive(Component)]
pub(crate) struct InsertConfigPanel;

const INSERT_FORM: &str = "insert-config";

/// The configured studio a source comes from (a tab of this document with a configuration,
/// placed as a part, rigid or whole; not a linked copy or a board).
fn configured_studio(world: &World, source: &InstanceSource) -> Option<Element> {
    let element = match source {
        InstanceSource::Part { element, .. }
        | InstanceSource::Assembly { element }
        | InstanceSource::Studio {
            element,
            board: None,
        } => *element,
        _ => return None,
    };
    let doc = &world.get_resource::<ActiveDocument>()?.doc;
    doc.elements
        .iter()
        .find(|e| e.id == element && !e.configuration.is_empty())
        .cloned()
}

/// The configuration chosen in the Insert dialog for `studio` (what the author has it start
/// from until another is picked).
fn insert_choice(world: &World, studio: &Element) -> Choice {
    let c = &studio.configuration;
    let picked = world
        .get_resource::<crate::assembly::insert::InsertSession>()
        .and_then(|s| s.configs.iter().find(|(e, _)| *e == studio.id))
        .map(|(_, v)| v.clone());
    match picked {
        Some(mut v) => {
            v.values = c.complete(&v.values);
            v
        }
        None => c.starting(),
    }
}

/// The configuration an instance of `source` inserted from the dialog takes.
pub(crate) fn insert_configuration(
    world: &World,
    source: &InstanceSource,
) -> Option<cfg::InstanceConfiguration> {
    let studio = configured_studio(world, source)?;
    let choice = insert_choice(world, &studio);
    Some(cfg::InstanceConfiguration::chosen(studio.id, choice))
}

/// `source` as a ghost shows it: from the studio built in the chosen configuration (made for
/// the preview, [`crate::assembly::AssemblyParts::extra`], until an instance uses it).
pub(crate) fn ghost_source(world: &mut World, source: InstanceSource) -> InstanceSource {
    let Some(c) = insert_configuration(world, &source) else {
        return source;
    };
    let id = c.copy_id();
    let exists = world.resource::<ActiveDocument>().doc.element(id).is_some()
        || world
            .resource::<crate::assembly::AssemblyParts>()
            .extra
            .iter()
            .any(|e| e.id == id);
    if !exists {
        let doc = &world.resource::<ActiveDocument>().doc;
        let Some(studio) = doc.elements.iter().find(|e| e.id == c.studio) else {
            return source;
        };
        let el = cfg::generate(studio, &c.values, id, &doc.units);
        world
            .resource_mut::<crate::assembly::AssemblyParts>()
            .extra
            .push(el);
    }
    let mut s = source;
    match &mut s {
        InstanceSource::Part { element, .. } | InstanceSource::Studio { element, .. } => {
            *element = id
        }
        InstanceSource::Assembly { .. } => {}
    }
    s
}

/// Fills the Insert dialog's configuration section for the picked item.
pub(crate) fn sync_insert_panel(world: &mut World, mut key: Local<String>) {
    let Some(s) = world
        .get_resource::<crate::assembly::insert::InsertSession>()
        .cloned()
    else {
        key.clear();
        return;
    };
    let mut q = world.query_filtered::<Entity, With<InsertConfigPanel>>();
    let Some(panel) = q.iter(world).next() else {
        return;
    };
    let studio = s
        .armed
        .as_ref()
        .filter(|i| i.link.is_none() && !s.standard)
        .and_then(|i| i.sources.first())
        .and_then(|src| configured_studio(world, src));
    let form = studio.as_ref().map(|e| {
        let choice = insert_choice(world, e);
        (e.name.clone(), ConfigForm::new(INSERT_FORM, e, choice))
    });
    let now = format!("{form:?}");
    if *key == now {
        return;
    }
    *key = now;
    // (The same studio's: the form takes what is chosen, and its focus stays.)
    if let Some((_, form)) = &form {
        let mut q = world.query::<&mut ConfigForm>();
        if let Some(mut f) = q
            .iter_mut(world)
            .find(|f| f.name == INSERT_FORM && f.studio == form.studio)
        {
            *f = form.clone();
            return;
        }
    }
    world.entity_mut(panel).despawn_related::<Children>();
    let shown = form.is_some();
    world
        .entity_mut(panel)
        .entry::<Node>()
        .and_modify(move |mut n| {
            n.display = if shown { Display::Flex } else { Display::None };
        });
    let Some((name, form)) = form else { return };
    let t = world.resource::<Theme>().clone();
    world.entity_mut(panel).with_children(|p| {
        p.spawn(t.text(
            tr_with("config-insert-title", &[("name", &name)]),
            11.5,
            FontWeight::BOLD,
            t.foreground,
        ));
        p.spawn(form.bundle());
    });
}

/// What the Insert dialog inserts the studio in from now on.
fn on_insert_change(
    ev: On<ConfigFormChange>,
    q: Query<&ConfigForm>,
    session: Option<ResMut<crate::assembly::insert::InsertSession>>,
) {
    if ev.form != INSERT_FORM {
        return;
    }
    if let (Ok(f), Some(mut s)) = (q.get(ev.entity), session) {
        s.configs.retain(|(e, _)| *e != f.studio);
        s.configs.push((f.studio, ev.choice.clone()));
    }
}
