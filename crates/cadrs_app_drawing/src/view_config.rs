//! Configurations in drawings: the view menu's **Configuration ▸** for a view of a configured
//! Part Studio: **Configure…** (a dialog, `view-config-dialog`, with the configuration form
//! [`ConfigForm`]; OK applies it), its presets, each List's rows (✓ on the view's) and each
//! Checkbox. Picking one shows the
//! view, and the views projected from it, in that configuration: they reference the studio's
//! copy in it ([`cadrs_core::configuration`]), the drawing records its state the first time,
//! and the drawing keeps the configuration ([`WithConfiguration`]), in one undoable step. The
//! Insert view dialog picks the configuration of new views ([`super::view_tools`]).

use bevy::prelude::*;
use bevy::text::FontWeight;
use cadrs_core::ElementId;
use cadrs_core::configuration::{
    self as cfg, ConfigValues, InstanceConfiguration, WithConfiguration,
};
use cadrs_core::document::Element;
use cadrs_drawing::{DrawingOp, View, ViewId};
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::prelude::*;
use cadrs_ui::{Button, Dialog, DialogClose, MenuEntry};

use super::active_drawing;
use cadrs_app::config_form::{ConfigForm, ConfigFormChange};
use cadrs_app::configuration_ui::{config_entries, config_entry_change};
use cadrs_app::{ActiveDocument, AppState};

/// The configured Part Studio view `v` shows and the configuration it shows it in (its copy's,
/// else the studio's active one).
fn shown(doc: &cadrs_core::Document, v: &View) -> Option<(Element, ConfigValues)> {
    let shown = ElementId(v.reference.element);
    let tab = cfg::tab_of(doc, shown);
    let el = doc.elements.iter().find(|e| e.id == tab)?;
    if el.configuration.is_empty() || !matches!(el.kind, cadrs_core::ElementKind::PartStudio { .. })
    {
        return None;
    }
    let values = cfg::configuration_of(doc, shown)
        .map(|c| c.values)
        .unwrap_or_else(|| el.configuration.active.clone());
    Some((el.clone(), values))
}

/// The presets offered for `el`: the author's, then one's own.
fn presets(doc: &cadrs_core::Document, el: &Element) -> Vec<cfg::Preset> {
    let c = &el.configuration;
    let mut all = c.offered_presets().to_vec();
    if c.takes_own_presets() {
        all.extend(cfg::own_presets(doc, el.id));
    }
    all
}

/// **Configuration ▸** for view `v` (`None` unless its studio is configured): **Configure…**
/// (`view-config-open`), its presets (`view-config-preset-<k>`, from 1), each List's rows
/// (`view-config-<k>-<r>`), each Checkbox (`view-config-<k>-toggle`).
pub fn menu_item(doc: &cadrs_core::Document, v: &View) -> Option<MenuItem> {
    let (el, values) = shown(doc, v)?;
    let c = &el.configuration;
    let mut entries: Vec<MenuEntry> = vec![
        MenuItem::new("view-config-open", tr("config-configure-open"))
            .icon("configurations")
            .into(),
    ];
    let now = c.complete(&values);
    for (k, p) in presets(doc, &el).iter().enumerate() {
        if k == 0 {
            entries.push(MenuEntry::Separator);
        }
        entries.push(
            MenuItem::new(format!("view-config-preset-{}", k + 1), p.name.clone())
                .checked(c.complete(&p.values) == now)
                .into(),
        );
    }
    entries.extend(config_entries(c, &values, "view-config"));
    Some(
        MenuItem::new("view-config", tr("config-instance-configuration"))
            .icon("configurations")
            .submenu(entries),
    )
}

/// A `view-config-…` item picked for view `id`. Returns whether it was one.
pub fn menu_action(world: &mut World, id: ViewId, item: &str) -> bool {
    let Some(rest) = item.strip_prefix("view-config-") else {
        return false;
    };
    let Some((el, values, _)) = view_shown(world, id) else {
        return true;
    };
    if rest == "open" {
        open(world, id, &el, values);
        return true;
    }
    let doc = &world.resource::<ActiveDocument>().doc;
    let c = &el.configuration;
    let change = match rest.strip_prefix("preset-") {
        Some(k) => k.parse::<usize>().ok().and_then(|k| {
            presets(doc, &el)
                .get(k.wrapping_sub(1))
                .map(|p| cfg::ConfigChange::Preset(p.id))
        }),
        None => config_entry_change(c, &values, rest),
    };
    let Some(change) = change else { return true };
    let own = cfg::own_presets(doc, el.id);
    match c.change(&own, &values.into(), &change, &doc.units) {
        Ok(choice) => apply(world, id, choice.values),
        Err(e) => {
            let t = world.resource::<Theme>().clone();
            cadrs_ui::show_toast(&mut world.commands(), &t, e);
            world.flush();
        }
    }
    true
}

/// View `id`'s configured studio, the values it is shown in, and the view.
fn view_shown(world: &World, id: ViewId) -> Option<(Element, ConfigValues, View)> {
    let doc = world.get_resource::<ActiveDocument>()?;
    let (_, d) = active_drawing(doc)?;
    let (_, v) = d.view(id)?;
    let (el, values) = shown(&doc.doc, v)?;
    Some((el, values, v.clone()))
}

fn apply(world: &mut World, id: ViewId, values: ConfigValues) {
    if let Some((el, _, v)) = view_shown(world, id) {
        let values = el.configuration.complete(&values);
        set_configuration(world, &v, InstanceConfiguration::new(el.id, values));
    }
}

// ---------------------------------------------------------------------------------------------
// Configure…

const FORM: &str = "view-config-form";

/// The open dialog, for this view.
#[derive(Component, Debug, Clone, Copy)]
struct ViewConfigDialog(ViewId);

pub(super) fn plugin(app: &mut App) {
    app.add_observer(on_change).add_observer(on_button);
}

fn open(world: &mut World, id: ViewId, el: &Element, values: ConfigValues) {
    let t = world.resource::<Theme>().clone();
    let tf = t.clone();
    let form = ConfigForm::new(FORM, el, values.into()).by_values();
    world.spawn((
        ViewConfigDialog(id),
        DespawnOnExit(AppState::Document),
        Dialog::new("view-config-dialog")
            .width(380.0)
            .title(tr_with("config-configure-title", &[("name", &el.name)]))
            .title_font(t.font_lg, FontWeight::NORMAL)
            .body(move |b| {
                b.spawn(form.bundle());
            })
            .footer(move |f| {
                f.spawn(
                    Button::new("view-config-ok")
                        .label(tr("common-ok"))
                        .primary()
                        .build(&tf),
                );
                f.spawn(
                    Button::new("view-config-cancel")
                        .label(tr("common-cancel"))
                        .build(&tf),
                );
            })
            .build(&t),
    ));
}

/// What is chosen stays in the form until OK.
fn on_change(ev: On<ConfigFormChange>, mut q: Query<&mut ConfigForm>) {
    if ev.form == FORM
        && let Ok(mut f) = q.get_mut(ev.entity)
    {
        f.choice = ev.choice.clone();
    }
}

fn on_button(a: On<Activate>, q: Query<&Name>, mut commands: Commands) {
    let ok = match q.get(a.entity).map(|n| n.as_str()) {
        Ok("view-config-ok") => true,
        Ok("view-config-cancel") => false,
        _ => return,
    };
    commands.queue(move |world: &mut World| {
        if ok && !cadrs_app::config_form::settle(world, FORM) {
            return;
        }
        let mut q = world.query::<(Entity, &ViewConfigDialog)>();
        let Some((e, id)) = q.iter(world).map(|(e, d)| (e, d.0)).next() else {
            return;
        };
        let mut q = world.query::<&ConfigForm>();
        let values = q
            .iter(world)
            .find(|f| f.name == FORM)
            .map(|f| f.choice.values.clone());
        world.trigger(DialogClose { entity: e });
        world.flush();
        if let Some(values) = values.filter(|_| ok) {
            apply(world, id, values);
        }
    });
}

/// Shows view `v` and the views projected from it (with the same reference) in configuration
/// `c`, recording the copy's state in the drawing if it has none yet.
fn set_configuration(world: &mut World, v: &View, c: InstanceConfiguration) {
    let copy = c.copy_id();
    let old = v.reference.element;
    if old == copy.0 {
        return;
    }
    let Some(doc) = world.get_resource::<ActiveDocument>() else {
        return;
    };
    let Some((drawing, d)) = active_drawing(doc) else {
        return;
    };
    // The view and its descendants that show the same thing.
    let all: Vec<&View> = d.sheets.iter().flat_map(|s| s.views.iter()).collect();
    let mut family = vec![v.id];
    loop {
        let more: Vec<ViewId> = all
            .iter()
            .filter(|x| {
                !family.contains(&x.id)
                    && x.reference.element == old
                    && x.parent.is_some_and(|p| family.contains(&p))
            })
            .map(|x| x.id)
            .collect();
        if more.is_empty() {
            break;
        }
        family.extend(more);
    }
    let with = cfg::with_copy(&doc.doc, &c);
    let model = with.as_ref().unwrap_or(&doc.doc);
    let mut ops = Vec::new();
    let src = match d.source(copy.0) {
        Some(s) => Some(s.clone()),
        None => {
            let s = cadrs_core::drawing_source::live_source(model, copy);
            if let Some(s) = &s {
                ops.push(DrawingOp::SetSource(s.clone()));
            }
            s
        }
    };
    let label = "Change view configuration".to_string();
    for x in all.iter().filter(|x| family.contains(&x.id)) {
        let mut nv = (*x).clone();
        nv.reference.element = copy.0;
        nv.source_hash = src.as_ref().and_then(|s| s.view_hash(&nv));
        ops.push(DrawingOp::SetView {
            view: nv,
            label: label.clone(),
        });
    }
    // A sheet whose title block reads the old reference follows when all its views moved.
    for s in &d.sheets {
        if let Some(r) = s.reference
            && r.element == old
            && s.views
                .iter()
                .all(|x| x.reference.element != old || family.contains(&x.id))
        {
            let mut props = s.props();
            props.reference = Some(cadrs_drawing::ObjectRef {
                element: copy.0,
                part: r.part,
            });
            ops.push(DrawingOp::SetSheetProps { id: s.id, props });
        }
    }
    let cmd = WithConfiguration {
        element: drawing,
        configuration: c,
        command: cadrs_core::commands::EditDrawing {
            element: drawing,
            op: DrawingOp::Batch { ops, label },
        },
    };
    if let Err(e) = world.resource_mut::<ActiveDocument>().execute(&cmd) {
        warn!("drawing edit refused: {e}");
    }
}

/// The configuration a view's reference names ("M5, Chamfered"), if it is a configured copy.
pub fn describe(doc: &cadrs_core::Document, element: uuid::Uuid) -> Option<String> {
    cfg::copy_of(doc, ElementId(element))?;
    Some(cfg::describe_element(doc, ElementId(element)))
}
