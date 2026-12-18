//! The author's **Presets** in the Configuration panel, and the **Preview** of what those who
//! use the studio see.
//!
//! - **[+]** names the configuration shown as a preset. A row clicked shows its preset (✓), and
//!   reads "V8 (modified)" once a value is changed, with **Update** (the preset takes the values
//!   shown) and **Revert** under it.
//! - A row's menu: **Show**, **Set to the values shown**, **Edit…** (its name and description),
//!   **Set as default**, **Duplicate**, **Move up**, **Move down**, **Delete**.
//! - **Users pick**: presets and their own values, presets only, or values only
//!   ([`Offer`]); and whether they may save presets of their own.
//! - **Preview** opens the configuration form ([`crate::config_form`]) beside the view, with
//!   nothing changed by it.
//!
//! Names: `configuration-presets`, `configuration-preset-add`, the rows
//! `configuration-preset-<k>` (from 1), `configuration-preset-update`,
//! `configuration-preset-revert`, `configuration-offer`, `configuration-own-presets`, the popup
//! `configuration-preset-popup`; `configuration-preview` and its `config-preview-dialog` (the
//! form `config-preview`).

use bevy::prelude::*;
use bevy::text::FontWeight;
use cadrs_core::ElementId;
use cadrs_core::configuration::{Configuration, Offer, Preset, ShowPreset};
use cadrs_core::ids::PresetId;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::menu::ContextMenuAnchor;
use cadrs_ui::prelude::*;
use cadrs_ui::{
    CheckboxChange, FeatureDialog, FeatureDialogAccept, FeatureDialogCancel, NamePopup,
    NamePopupCommit, Select, SelectChange,
};

use crate::config_form::{ConfigForm, ConfigFormChange};
use crate::configuration_ui::{SHOWN_CHECK, below, edit, run, studio};
use crate::viewport::ViewportArea;
use crate::{ActiveDocument, AppState};

pub struct ConfigPresetsPlugin;

impl Plugin for ConfigPresetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sync_preview.run_if(in_state(AppState::Document)))
            .add_observer(on_button)
            .add_observer(on_context_menu)
            .add_observer(on_menu_action)
            .add_observer(on_popup_commit)
            .add_observer(on_select)
            .add_observer(on_check)
            .add_observer(on_preview_change)
            .add_observer(on_preview_accept)
            .add_observer(on_preview_cancel);
    }
}

/// A preset's row.
#[derive(Component, Debug, Clone, Copy)]
struct PresetRow(PresetId);

#[derive(Component, Debug, Clone, Copy)]
struct PresetMenu(PresetId);

/// The popup naming a preset: the one edited, or a new one.
#[derive(Component, Debug, Clone, Copy)]
struct PresetName(Option<PresetId>);

/// **Presets** over the inputs in the panel.
pub(crate) fn section(b: &mut ChildSpawner, t: &Theme, c: &Configuration) {
    let shown = c.shown_preset().map(|(p, modified)| (p.id, modified));
    b.spawn((
        Name::new("configuration-presets"),
        Node {
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            max_width: Val::Px(360.0),
            padding: UiRect::bottom(Val::Px(8.0)),
            margin: UiRect::bottom(Val::Px(4.0)),
            border: UiRect::bottom(Val::Px(1.0)),
            ..default()
        },
        BorderColor::all(t.border),
    ))
    .with_children(|b| {
        b.spawn(Node {
            height: Val::Px(26.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        })
        .with_children(|r| {
            r.spawn(t.text(
                tr("config-presets"),
                t.font_sm,
                FontWeight::BOLD,
                t.foreground,
            ));
            r.spawn(
                IconButton::new("configuration-preset-add", "plus")
                    .icon_size(14.0)
                    .tooltip(tr("config-preset-add-tooltip"))
                    .build(t),
            );
        });
        if c.presets.is_empty() {
            b.spawn((
                Name::new("configuration-presets-empty"),
                t.text(
                    tr("config-presets-empty"),
                    11.5,
                    FontWeight::NORMAL,
                    t.muted_foreground,
                ),
                Node {
                    margin: UiRect::bottom(Val::Px(4.0)),
                    ..default()
                },
            ))
            .insert(TextLayout::default());
        }
        for (k, p) in c.presets.iter().enumerate() {
            let at = shown.filter(|s| s.0 == p.id);
            let name = match at {
                Some((_, true)) => tr_with("config-preset-modified", &[("name", &p.name)]),
                _ => p.name.clone(),
            };
            let (icon, color) = match at {
                Some((_, false)) => ("check", SHOWN_CHECK),
                Some(_) => ("edit", t.muted_foreground),
                None => ("list-details", t.muted_foreground),
            };
            let tag = (c.default_preset == Some(p.id)).then(|| tr("config-default-tag"));
            let tip = if p.description.is_empty() {
                tr("config-preset-tooltip")
            } else {
                p.description.clone()
            };
            b.spawn((
                TreeItem::new(format!("configuration-preset-{}", k + 1), name)
                    .icon(icon, 14.0)
                    .icon_color(color)
                    .left(0.0)
                    .selected(at.is_some())
                    .trailing(tag, t.muted_foreground)
                    .build(t),
                PresetRow(p.id),
                ContextMenuTarget,
                Tooltip::new(tip),
            ));
            if let Some((_, true)) = at {
                b.spawn(Node {
                    column_gap: Val::Px(4.0),
                    padding: UiRect::new(Val::Px(18.0), Val::ZERO, Val::Px(2.0), Val::Px(4.0)),
                    ..default()
                })
                .with_children(|r| {
                    r.spawn(
                        cadrs_ui::Button::new("configuration-preset-update")
                            .label(tr_with("config-preset-update", &[("name", &p.name)]))
                            .small()
                            .build(t),
                    );
                    r.spawn(
                        cadrs_ui::Button::new("configuration-preset-revert")
                            .label(tr("config-preset-revert"))
                            .small()
                            .ghost()
                            .build(t),
                    );
                });
            }
        }
        // What those who use it pick from.
        b.spawn(Node {
            min_height: Val::Px(28.0),
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|r| {
            r.spawn((
                t.text(
                    tr("config-offer"),
                    t.font_sm,
                    FontWeight::NORMAL,
                    t.muted_foreground,
                ),
                Tooltip::new(tr("config-offer-tooltip")),
                Pickable::default(),
            ))
            .insert(TextLayout::no_wrap());
            let sel = Offer::ALL
                .iter()
                .fold(Select::new("configuration-offer"), |s, o| {
                    // (Presets only needs one.)
                    let on = *o != Offer::PresetsOnly || !c.presets.is_empty();
                    s.keyed_option(o.key(), offer_label(*o), on)
                });
            r.spawn(sel.selected_key(c.offer.key()).build(t));
        });
        if c.offer != Offer::PresetsOnly {
            b.spawn(
                Checkbox::new("configuration-own-presets")
                    .label(tr("config-own-presets"))
                    .checked(!c.no_own_presets)
                    .build(t),
            );
        }
    });
}

fn offer_label(o: Offer) -> String {
    tr(match o {
        Offer::PresetsAndValues => "config-offer-both",
        Offer::PresetsOnly => "config-offer-presets",
        Offer::ValuesOnly => "config-offer-values",
    })
}

// ---------------------------------------------------------------------------------------------
// Edits

/// The preset takes the values shown, and is the one shown.
fn update(world: &mut World, id: PresetId) {
    edit(world, "Update preset", |c, _| {
        let values = c.complete(&c.active);
        c.active_preset = Some(id);
        match c.preset_mut(id) {
            Some(p) => {
                p.values = values;
                true
            }
            None => false,
        }
    });
}

fn show(world: &mut World, preset: PresetId) {
    if let Some((element, _)) = studio(world) {
        run(world, &ShowPreset { element, preset });
    }
}

fn on_button(a: On<Activate>, q: Query<&Name>, q_row: Query<&PresetRow>, mut commands: Commands) {
    let e = a.entity;
    if let Ok(&PresetRow(id)) = q_row.get(e) {
        commands.queue(move |world: &mut World| show(world, id));
        return;
    }
    let Ok(name) = q.get(e) else { return };
    let what = name.as_str().to_string();
    if !what.starts_with("configuration-pre") {
        return;
    }
    commands.queue(move |world: &mut World| {
        let Some((_, el)) = studio(world) else { return };
        let shown = el.configuration.shown_preset().map(|(p, _)| p.id);
        match (what.as_str(), shown) {
            ("configuration-preset-add", _) => {
                let at = below(world, e).unwrap_or_default() - Vec2::new(200.0, 0.0);
                open_popup(world, at.max(Vec2::splat(8.0)), None, None);
            }
            ("configuration-preset-update", Some(id)) => update(world, id),
            ("configuration-preset-revert", Some(id)) => show(world, id),
            ("configuration-preview", _) => open_preview(world),
            _ => {}
        }
    });
}

/// `again`: the name and description typed in one that was refused, and why.
fn open_popup(
    world: &mut World,
    at: Vec2,
    id: Option<PresetId>,
    again: Option<(String, String, String)>,
) {
    let Some((_, el)) = studio(world) else { return };
    let c = &el.configuration;
    let (title, name, description) = match id.and_then(|id| c.preset(id)) {
        Some(p) => (
            "config-preset-edit-title",
            p.name.clone(),
            p.description.clone(),
        ),
        None => (
            "config-preset-save-title",
            c.fresh_preset_name(&[], &tr("config-preset")),
            String::new(),
        ),
    };
    let (name, description, error) = again.unwrap_or((name, description, String::new()));
    let theme = world.resource::<Theme>().clone();
    let mut commands = world.commands();
    let popup = NamePopup::new("configuration-preset-popup", tr(title), at)
        .value(name)
        .description(tr("config-preset-description"))
        .description_value(description)
        .error(error)
        .spawn(&mut commands, &theme);
    commands
        .entity(popup)
        .insert((PresetName(id), DespawnOnExit(AppState::Document)));
    world.flush();
}

fn on_popup_commit(
    ev: On<NamePopupCommit>,
    q: Query<(&PresetName, &Node)>,
    mut commands: Commands,
) {
    let Ok((&PresetName(id), node)) = q.get(ev.entity) else {
        return;
    };
    let at = crate::config_form::popup_place(node);
    let (name, description) = (ev.value.clone(), ev.description.clone());
    commands.queue(move |world: &mut World| {
        let label = if id.is_some() {
            "Edit preset"
        } else {
            "Add preset"
        };
        let Some((element, el)) = studio(world) else {
            return;
        };
        let mut c = el.configuration.clone();
        let of = id.unwrap_or_else(|| {
            let p = Preset::new("", c.complete(&c.active));
            let id = p.id;
            c.presets.push(p);
            c.active_preset = Some(id);
            id
        });
        let Some(p) = c.preset_mut(of) else { return };
        (p.name, p.description) = (name.clone(), description.clone());
        let r = world.resource_mut::<ActiveDocument>().execute(
            &cadrs_core::configuration::EditConfiguration {
                element,
                configuration: c,
                label: label.into(),
            },
        );
        if let Err(e) = r {
            let why = crate::config_form::sentence(&e.to_string());
            open_popup(world, at, id, Some((name, description, why)));
        }
    });
}

fn on_context_menu(ev: On<ContextMenuRequested>, q: Query<&PresetRow>, mut commands: Commands) {
    let Ok(&PresetRow(id)) = q.get(ev.entity) else {
        return;
    };
    let at = ev.position;
    commands.queue(move |world: &mut World| {
        let Some((_, el)) = studio(world) else { return };
        let c = &el.configuration;
        let Some((k, p)) = c.presets.iter().enumerate().find(|(_, p)| p.id == id) else {
            return;
        };
        let same = c.complete(&p.values) == c.complete(&c.active);
        let item =
            |name: &str, key: &str| MenuItem::new(format!("configuration-preset-{name}"), tr(key));
        let menu = Menu::new("configuration-preset-menu")
            .min_width(190.0)
            .item_height(22.0)
            .item(item("show", "config-show"))
            .item(item("set", "config-preset-set").disabled(same))
            .item(item("edit", "common-edit-ellipsis"))
            .item(item("default", "config-set-default").checked(c.default_preset == Some(id)))
            .item(item("duplicate", "common-duplicate"))
            .separator()
            .item(item("up", "config-move-up").disabled(k == 0))
            .item(item("down", "config-move-down").disabled(k + 1 == c.presets.len()))
            .separator()
            .item(item("delete", "common-delete").icon("remove-circle"));
        let theme = world.resource::<Theme>().clone();
        let mut commands = world.commands();
        let anchor = open_context_menu(&mut commands, at, menu.build(&theme));
        commands
            .entity(anchor)
            .insert((PresetMenu(id), DespawnOnExit(AppState::Document)));
        world.flush();
    });
}

fn on_menu_action(
    ev: On<MenuAction>,
    q: Query<(&PresetMenu, &Node), With<ContextMenuAnchor>>,
    mut commands: Commands,
) {
    let Ok((&PresetMenu(id), node)) = q.get(ev.entity) else {
        return;
    };
    let px = |v: Val| if let Val::Px(x) = v { x } else { 100.0 };
    let at = Vec2::new(px(node.left), px(node.top));
    let item = ev.item.clone();
    commands.queue(
        move |world: &mut World| match item.strip_prefix("configuration-preset-") {
            Some("show") => show(world, id),
            Some("set") => update(world, id),
            Some("edit") => open_popup(world, at, Some(id), None),
            Some("default") => edit(world, "Set default preset", |c, _| {
                c.default_preset = (c.default_preset != Some(id)).then_some(id);
                true
            }),
            Some("duplicate") => edit(world, "Duplicate preset", |c, _| {
                let Some(k) = c.presets.iter().position(|p| p.id == id) else {
                    return false;
                };
                let mut p = c.presets[k].clone();
                p.id = PresetId::new();
                p.name = c.fresh_preset_name(&[], &p.name);
                c.presets.insert(k + 1, p);
                true
            }),
            Some(way @ ("up" | "down")) => edit(world, "Move preset", |c, _| {
                let Some(k) = c.presets.iter().position(|p| p.id == id) else {
                    return false;
                };
                let to = if way == "up" {
                    k.wrapping_sub(1)
                } else {
                    k + 1
                };
                if to >= c.presets.len() {
                    return false;
                }
                c.presets.swap(k, to);
                true
            }),
            Some("delete") => edit(world, "Delete preset", |c, _| {
                c.presets.retain(|p| p.id != id);
                true
            }),
            _ => {}
        },
    );
}

fn on_select(ev: On<SelectChange>, q: Query<&Name>, mut commands: Commands) {
    if !q
        .get(ev.entity)
        .is_ok_and(|n| n.as_str() == "configuration-offer")
    {
        return;
    }
    let offer = Offer::ALL[ev.index.min(2)];
    commands.queue(move |world: &mut World| {
        edit(world, "Change what users pick", |c, _| {
            let was = std::mem::replace(&mut c.offer, offer);
            was != offer
        })
    });
}

fn on_check(ev: On<CheckboxChange>, q: Query<&Name>, mut commands: Commands) {
    if !q
        .get(ev.entity)
        .is_ok_and(|n| n.as_str() == "configuration-own-presets")
    {
        return;
    }
    let on = ev.checked;
    commands.queue(move |world: &mut World| {
        edit(world, "Change what users pick", |c, _| {
            c.no_own_presets = !on;
            true
        })
    });
}

// ---------------------------------------------------------------------------------------------
// Preview

const PREVIEW: &str = "config-preview";

/// The open preview, of this studio.
#[derive(Component, Debug, Clone, Copy)]
struct PreviewDialog(ElementId);

fn previews(world: &mut World) -> Vec<(Entity, ElementId)> {
    let mut q = world.query::<(Entity, &PreviewDialog)>();
    q.iter(world).map(|(e, p)| (e, p.0)).collect()
}

fn open_preview(world: &mut World) {
    let open = previews(world);
    for (e, _) in &open {
        world.entity_mut(*e).despawn();
    }
    let mut q = world.query_filtered::<Entity, With<ViewportArea>>();
    let Some(area) = q.iter(world).next() else {
        return;
    };
    // (Its button again closes it.)
    let Some((element, el)) = studio(world).filter(|_| open.is_empty()) else {
        return;
    };
    let mut form = ConfigForm::new(PREVIEW, &el, el.configuration.starting());
    form.preview = true;
    let t = world.resource::<Theme>().clone();
    let tb = t.clone();
    let name = el.name.clone();
    let dialog = world
        .spawn((
            PreviewDialog(element),
            crate::assembly::AssemblyDialog,
            DespawnOnExit(AppState::Document),
            FeatureDialog::new("config-preview-dialog")
                .title(tr_with("config-configure-title", &[("name", &name)]))
                .icon("configurations")
                .plain_title()
                .width(300.0)
                .body(move |b| {
                    b.spawn((
                        tb.text(
                            tr("config-preview-note"),
                            11.0,
                            FontWeight::NORMAL,
                            tb.muted_foreground,
                        ),
                        Node {
                            margin: UiRect::bottom(Val::Px(4.0)),
                            ..default()
                        },
                    ))
                    .insert(TextLayout::default());
                    b.spawn(form.bundle());
                })
                .build(&t),
        ))
        .id();
    world.entity_mut(area).add_child(dialog);
}

/// The preview follows the author's edits, and goes with its tab.
fn sync_preview(
    doc: Option<Res<ActiveDocument>>,
    q: Query<(Entity, &PreviewDialog)>,
    mut q_form: Query<&mut ConfigForm>,
    mut commands: Commands,
) {
    let Some(doc) = doc.filter(|d| d.is_changed()) else {
        return;
    };
    for (e, p) in &q {
        let now = doc
            .active_element()
            .filter(|el| el.id == p.0 && !el.configuration.is_empty());
        let Some(el) = now else {
            commands.entity(e).try_despawn();
            continue;
        };
        for mut f in &mut q_form {
            if f.name == PREVIEW && f.configuration != el.configuration {
                // (What was picked stays where its inputs still take it.)
                let picked = el.configuration.complete(&f.choice.values);
                let fits = el
                    .configuration
                    .check_choice(&[], &[], &picked, &doc.doc.units)
                    .is_ok();
                f.configuration = el.configuration.clone();
                if fits {
                    f.choice.values = picked;
                } else {
                    f.choice = el.configuration.starting();
                }
            }
        }
    }
}

fn on_preview_change(ev: On<ConfigFormChange>, mut q: Query<&mut ConfigForm>) {
    if ev.form == PREVIEW
        && let Ok(mut f) = q.get_mut(ev.entity)
    {
        f.choice = ev.choice.clone();
    }
}

fn on_preview_accept(
    ev: On<FeatureDialogAccept>,
    q: Query<(), With<PreviewDialog>>,
    mut commands: Commands,
) {
    if q.contains(ev.entity) {
        commands.entity(ev.entity).try_despawn();
    }
}

fn on_preview_cancel(
    ev: On<FeatureDialogCancel>,
    q: Query<(), With<PreviewDialog>>,
    mut commands: Commands,
) {
    if q.contains(ev.entity) {
        commands.entity(ev.entity).try_despawn();
    }
}
