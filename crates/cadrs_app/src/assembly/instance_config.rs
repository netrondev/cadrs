//! **Configure…** on an instance's menu: the configuration form ([`crate::config_form`]) of the
//! configured studio the instances come from, beside the view.
//!
//! - It opens on the right-clicked instance, or on the selected ones where all are of one
//!   studio; with several, a change is made to each and the others' differences stay.
//! - Each change shows in the assembly at once. ✓ keeps them as one undo step; ✕ takes them
//!   back (a preset saved meanwhile stays).
//! - An input the assembly sets by an expression is shown, not set.
//!
//! Names: `configure-instance-dialog`, its form `instance-config`.

use bevy::prelude::*;
use bevy::text::FontWeight;
use cadrs_core::ElementId;
use cadrs_core::assembly::InstanceId;
use cadrs_core::configuration::ConfigureInstances;
use cadrs_ui::i18n::tr_with;
use cadrs_ui::prelude::*;
use cadrs_ui::{FeatureDialog, FeatureDialogAccept, FeatureDialogCancel};

use crate::config_form::{ConfigForm, ConfigFormChange};
use crate::viewport::ViewportArea;
use crate::{ActiveDocument, AppState};

pub struct InstanceConfigPlugin;

impl Plugin for InstanceConfigPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, sync.run_if(in_state(AppState::Document)))
            .add_systems(OnExit(AppState::Document), |mut commands: Commands| {
                commands.remove_resource::<ConfigureSession>()
            })
            .add_observer(on_change)
            .add_observer(on_accept)
            .add_observer(on_cancel);
    }
}

const FORM: &str = "instance-config";

/// The open Configure dialog.
#[derive(Resource, Debug, Clone)]
pub struct ConfigureSession {
    pub assembly: ElementId,
    pub instances: Vec<InstanceId>,
    /// The last undo step when it opened.
    step: Option<u64>,
}

#[derive(Component)]
struct ConfigureDialog;

/// Opens the dialog on `instances` of one configured studio.
pub fn open(world: &mut World, assembly: ElementId, instances: Vec<InstanceId>) {
    finish(world);
    let Some((form, name)) = form(world, assembly, &instances) else {
        return;
    };
    let mut q = world.query_filtered::<Entity, With<ViewportArea>>();
    let Some(area) = q.iter(world).next() else {
        return;
    };
    let t = world.resource::<Theme>().clone();
    let n = instances.len();
    let title = if n > 1 {
        tr_with("config-configure-several", &[("count", &n.to_string())])
    } else {
        tr_with("config-configure-title", &[("name", &name)])
    };
    let tb = t.clone();
    let dialog = world
        .spawn((
            ConfigureDialog,
            super::AssemblyDialog,
            DespawnOnExit(AppState::Document),
            FeatureDialog::new("configure-instance-dialog")
                .title(title)
                .icon("configurations")
                .plain_title()
                .width(300.0)
                .body(move |b| {
                    if n > 1 {
                        b.spawn(tb.text(
                            tr_with("config-configure-shared", &[("name", &name)]),
                            11.0,
                            FontWeight::NORMAL,
                            tb.muted_foreground,
                        ));
                    }
                    b.spawn(form.bundle());
                })
                .build(&t),
        ))
        .id();
    world.entity_mut(area).add_child(dialog);
    let step = world.resource::<ActiveDocument>().history.last_step();
    world.insert_resource(ConfigureSession {
        assembly,
        instances,
        step,
    });
}

/// The form of the instances as they are now, and the first one's name.
fn form(
    world: &World,
    assembly: ElementId,
    instances: &[InstanceId],
) -> Option<(ConfigForm, String)> {
    let (el, choice) = crate::configuration_ui::instances_studio(world, assembly, instances)?;
    let doc = &world.resource::<ActiveDocument>().doc;
    let a = doc.element(assembly)?.assembly_model()?;
    let mut f = ConfigForm::new(FORM, &el, choice).undoes();
    // (One without a configuration of its own, placed before its studio had one, shows what the
    // studio shows: setting that gives it one.)
    let mut all = instances
        .iter()
        .filter_map(|i| Some(a.instance(*i)?.configuration.as_ref().map(|c| c.choice())));
    let first = all.next().flatten();
    f.mixed = first.is_none() || all.any(|c| c != first);
    f.driven = instances
        .iter()
        .filter_map(|i| a.instance(*i))
        .flat_map(|i| i.configuration_exprs.iter().map(|(x, _)| *x))
        .collect();
    let name = world
        .get_resource::<crate::parts::PartCache>()
        .and_then(|c| c.part_name(instances.first()?.part_id()))
        .map_or_else(|| el.name.clone(), str::to_string);
    Some((f, name))
}

/// The form follows the document (undo, the author's edits); the dialog closes when its
/// instances or its tab are gone.
fn sync(
    session: Option<Res<ConfigureSession>>,
    doc: Option<Res<ActiveDocument>>,
    mut commands: Commands,
) {
    let (Some(s), Some(doc)) = (session, doc) else {
        return;
    };
    if !doc.is_changed() && !s.is_changed() {
        return;
    }
    let (assembly, instances) = (s.assembly, s.instances.clone());
    let shown = doc.active_element().is_some_and(|e| e.id == assembly);
    // (Undone past where it opened: there is nothing of its own left to keep or take back.)
    if doc.history.depth_of(s.step).is_none() {
        commands.queue(close);
        return;
    }
    commands.queue(move |world: &mut World| {
        let now = form(world, assembly, &instances).filter(|_| shown);
        let Some((now, _)) = now else {
            finish(world);
            return;
        };
        let mut q = world.query::<&mut ConfigForm>();
        for mut f in q.iter_mut(world) {
            if f.name == FORM && *f != now {
                *f = now.clone();
            }
        }
    });
}

fn on_change(ev: On<ConfigFormChange>, mut commands: Commands) {
    if ev.form != FORM {
        return;
    }
    let change = ev.change.clone();
    commands.queue(move |world: &mut World| {
        let Some(s) = world.get_resource::<ConfigureSession>().cloned() else {
            return;
        };
        let cmd = ConfigureInstances {
            assembly: s.assembly,
            instances: s.instances,
            changes: vec![change],
        };
        if cmd.changes(&world.resource::<ActiveDocument>().doc) {
            crate::configuration_ui::run(world, &cmd);
        }
    });
}

/// Closes the dialog, keeping what it did as one undo step.
pub fn finish(world: &mut World) {
    let Some(s) = world.remove_resource::<ConfigureSession>() else {
        return;
    };
    let label = "Configure instance";
    let mut doc = world.resource_mut::<ActiveDocument>();
    if let Some(mark) = doc.history.depth_of(s.step)
        && doc.history.undo_len() > mark
        && !doc.squash_since(mark, label)
    {
        doc.squash_element_since(mark, s.assembly, label);
    }
    close(world);
}

fn close(world: &mut World) {
    world.remove_resource::<ConfigureSession>();
    let mut q = world.query_filtered::<Entity, With<ConfigureDialog>>();
    for e in q.iter(world).collect::<Vec<_>>() {
        world.entity_mut(e).despawn();
    }
}

fn on_accept(
    ev: On<FeatureDialogAccept>,
    q: Query<(), With<ConfigureDialog>>,
    mut commands: Commands,
) {
    if q.contains(ev.entity) {
        commands.queue(|world: &mut World| {
            if crate::config_form::settle(world, FORM) {
                finish(world);
            }
        });
    }
}

fn on_cancel(
    ev: On<FeatureDialogCancel>,
    q: Query<(), With<ConfigureDialog>>,
    mut commands: Commands,
) {
    if !q.contains(ev.entity) {
        return;
    }
    commands.queue(|world: &mut World| {
        let Some(s) = world.remove_resource::<ConfigureSession>() else {
            return;
        };
        crate::config_form::keeping_own_presets(world, |world| {
            let mut doc = world.resource_mut::<ActiveDocument>();
            let Some(mark) = doc.history.depth_of(s.step) else {
                return;
            };
            while doc.history.undo_len() > mark && doc.undo().is_some() {}
            doc.discard_since(mark);
        });
        close(world);
    });
}
