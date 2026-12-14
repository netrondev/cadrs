//! **Free instances** (#857; [`cadrs_core::assembly::free`]): the empty-space menu's (and the
//! instance menu's) **Free instances** opens a panel at the top left of the view listing the
//! instances that are not fixed and can still move: a summary ("5 free instances, 2 unseated
//! fasteners"), then one row per instance with its degrees of freedom and how many mates hold
//! it ("Bolt <2> · 6 DOF · no mates"). A standard fastener that no mate seats on another part is
//! flagged with a red warning: dropped in and never mated. On instances, only those are
//! looked at; on empty space, every top-level instance.
//!
//! A click on a row selects the instance and zooms to it. The panel follows the assembly (a new
//! mate, a fix, a drag) and counts again; ✕ or Esc closes it. The degrees of freedom are the
//! solver's, as the Instances list's triad icons show them.
//!
//! Names: `free-instances-dialog`, `free-instances-status`, rows `free-instance-row-<k>` (and
//! `…-dof`, `…-mates`, `…-unseated`).

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::text::FontWeight;
use cadrs_core::ElementId;
use cadrs_core::assembly::free::{FreeReport, free_instances};
use cadrs_core::assembly::{Assembly, InstanceId};
use cadrs_ui::FeatureDialogCancel;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::prelude::*;

use crate::parts::PartCache;
use crate::viewport::{Pick, Selection, ViewportArea};
use crate::{ActiveDocument, AppState};

pub struct FreeInstancesPlugin;

impl Plugin for FreeInstancesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (count_free, sync_panel)
                .chain()
                .after(crate::parts::PartsSet)
                .run_if(in_state(AppState::Document)),
        )
        .add_systems(OnExit(AppState::Document), |mut commands: Commands| {
            commands.remove_resource::<FreeCheck>()
        })
        .add_observer(on_cancel);
    }
}

/// The open Free instances panel.
#[derive(Resource)]
pub struct FreeCheck {
    pub element: ElementId,
    /// The top-level instances looked at (all of them when empty).
    pub among: Vec<InstanceId>,
    /// The assembly the report is for (counted again when it changes).
    model: Option<Assembly>,
    pub report: Option<FreeReport>,
    /// When the document and the parts last changed, as of the last look: nothing is copied
    /// or compared until one of them changes again (issue 400: a copy of the assembly on every
    /// frame).
    seen: Option<(u32, u32)>,
}

/// Opens the panel on `among` (every top-level instance when empty) of the assembly `element`.
pub fn open(world: &mut World, element: ElementId, among: Vec<InstanceId>) {
    world.insert_resource(FreeCheck {
        element,
        among,
        model: None,
        report: None,
        seen: None,
    });
}

/// Makes the report when the assembly changed: with the Instances list's counts of the
/// degrees of freedom ([`super::mates_list::InstanceDofs`], the solver's) once they are for the
/// assembly as it is; in an assembly too big for those to cover every instance, counted here.
fn count_free(world: &mut World) {
    let Some(element) = world.get_resource::<FreeCheck>().map(|c| c.element) else {
        return;
    };
    let seen = world
        .get_resource_ref::<ActiveDocument>()
        .map(|d| d.last_changed().get())
        .zip(
            world
                .get_resource_ref::<PartCache>()
                .map(|c| c.last_changed().get()),
        )
        .zip(
            world
                .get_resource_ref::<super::mates_list::InstanceDofs>()
                .map(|d| d.last_changed().get()),
        )
        .map(|((d, p), n)| (d.max(n), p));
    if seen.is_some() && world.resource::<FreeCheck>().seen == seen {
        return;
    }
    let Some(model) = world
        .get_resource::<ActiveDocument>()
        .filter(|d| d.active == Some(element))
        .and_then(|d| d.active_element()?.studio_assembly().cloned())
    else {
        return;
    };
    if world.resource::<FreeCheck>().model.as_ref() == Some(&model) {
        world.resource_mut::<FreeCheck>().seen = seen;
        return;
    }
    // (Not built yet: looked at again next frame.)
    if !super::mates_list::parts_built(world, element) {
        return;
    }
    // Nothing ties any instance to another: every free one has its six, without flattening.
    let untied = model.mates.is_empty() && !model.instances.iter().any(|i| i.flexible);
    let dofs = if untied {
        HashMap::new()
    } else if super::mates_list::counts_every_instance(&model) {
        // The list's counts, once they are for this assembly (they follow within a frame).
        let Some(d) = world
            .resource::<super::mates_list::InstanceDofs>()
            .complete_for(element, &model)
        else {
            return;
        };
        d.clone()
    } else {
        let Some((flat, solids)) = super::mate_dialog::model_and_solids(world) else {
            return;
        };
        cadrs_core::assembly::instance_dofs(&flat, &solids)
    };
    let doc = world.resource::<ActiveDocument>();
    let among = world.resource::<FreeCheck>().among.clone();
    let report = free_instances(
        &doc.doc,
        &model,
        &dofs,
        (!among.is_empty()).then_some(&among[..]),
    );
    let mut c = world.resource_mut::<FreeCheck>();
    c.report = Some(report);
    c.model = Some(model);
    c.seen = seen;
}

#[derive(Component)]
struct FreePanel(String);

#[derive(Component, Clone, Copy)]
struct FreeRow(InstanceId);

/// One row as shown: the instance, its name, "6 DOF", "no mates", unseated.
type Row = (InstanceId, String, String, String, bool);

/// The summary line: "5 free instances, 2 unseated fasteners", "1 free instance", or none.
fn summary(r: &FreeReport) -> String {
    let n = r.free.len();
    if n == 0 {
        return tr("asm-free-none");
    }
    let free = if n == 1 {
        tr("asm-free-one")
    } else {
        tr_with("asm-free-many", &[("count", &n.to_string())])
    };
    match r.unseated {
        0 => free,
        1 => format!("{free}, {}", tr("asm-free-unseated-one")),
        u => format!(
            "{free}, {}",
            tr_with("asm-free-unseated-many", &[("count", &u.to_string())])
        ),
    }
}

/// A row's mate count: "no mates", "1 mate", "3 mates".
fn mates_text(n: usize) -> String {
    match n {
        0 => tr("asm-free-mates-none"),
        1 => tr("asm-free-mates-one"),
        n => tr_with("asm-free-mates-many", &[("count", &n.to_string())]),
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_panel(
    doc: Option<Res<ActiveDocument>>,
    check: Option<Res<FreeCheck>>,
    cache: Res<PartCache>,
    theme: Res<Theme>,
    keys: Res<ButtonInput<KeyCode>>,
    q: Query<(Entity, &FreePanel)>,
    q_area: Query<Entity, With<ViewportArea>>,
    mut commands: Commands,
) {
    let shown = check
        .as_ref()
        .is_some_and(|c| doc.as_ref().is_some_and(|d| d.active == Some(c.element)));
    if check.is_some() && shown && keys.just_pressed(KeyCode::Escape) {
        commands.remove_resource::<FreeCheck>();
        return;
    }
    let (Some(c), Some(doc)) = (check.filter(|_| shown), doc) else {
        for (e, _) in &q {
            commands.entity(e).try_despawn();
        }
        return;
    };
    let names = c
        .model
        .as_ref()
        .map(|m| super::instance_names(&doc.doc, m, &cache))
        .unwrap_or_default();
    let name = |i: InstanceId| names.get(&i).cloned().unwrap_or_else(|| tr("asm-instance"));
    let (status, rows, unseated): (String, Vec<Row>, bool) = match &c.report {
        None => (tr("asm-free-counting"), Vec::new(), false),
        Some(r) => (
            summary(r),
            r.free
                .iter()
                .map(|f| {
                    (
                        f.instance,
                        name(f.instance),
                        tr_with("asm-free-dof", &[("count", &f.dof.to_string())]),
                        mates_text(f.mates),
                        f.unseated,
                    )
                })
                .collect(),
            r.unseated > 0,
        ),
    };
    let scope = if c.among.is_empty() {
        tr("asm-interference-all-instances")
    } else {
        c.among
            .iter()
            .map(|i| name(*i))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let key = format!("{status}{rows:?}{scope}");
    if let Some((e, p)) = q.iter().next() {
        if p.0 == key {
            return;
        }
        commands.entity(e).try_despawn();
    }
    let Some(area) = q_area.iter().next() else {
        return;
    };
    let t = theme.clone();
    let red = Color::srgb_u8(0xd2, 0x3c, 0x32);
    let any = !rows.is_empty();
    let d = commands
        .spawn((
            FreePanel(key),
            super::AssemblyDialog,
            DespawnOnExit(AppState::Document),
            FeatureDialog::new("free-instances-dialog")
                .title(tr("asm-free-title"))
                .valid(false)
                .plain_title()
                .width(340.0)
                .body(move |b| {
                    b.spawn((
                        t.text(
                            tr_with("asm-interference-instances", &[("instances", &scope)]),
                            11.5,
                            FontWeight::NORMAL,
                            t.muted_foreground,
                        ),
                        Node {
                            margin: UiRect::bottom(Val::Px(4.0)),
                            ..default()
                        },
                    ));
                    b.spawn((
                        Name::new("free-instances-status"),
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(6.0),
                            margin: UiRect::bottom(Val::Px(4.0)),
                            ..default()
                        },
                    ))
                    .with_children(|r| {
                        // Unseated fasteners: red; free instances only: a neutral triad (they
                        // may be meant to move); none: the green check.
                        let (glyph, color) = if unseated {
                            ("warning-filled", red)
                        } else if any {
                            ("instance-dof", t.muted_foreground)
                        } else {
                            ("check", Color::srgb_u8(0x2e, 0x9e, 0x44))
                        };
                        r.spawn(icon(glyph, 14.0, color));
                        r.spawn(t.text(status.clone(), 12.0, FontWeight::SEMIBOLD, t.foreground));
                    });
                    for (k, (id, label, dof, mates, loose)) in rows.iter().enumerate() {
                        let row = format!("free-instance-row-{}", k + 1);
                        b.spawn((
                            Name::new(row.clone()),
                            FreeRow(*id),
                            Node {
                                height: Val::Px(24.0),
                                padding: UiRect::horizontal(Val::Px(6.0)),
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(6.0),
                                border_radius: BorderRadius::all(Val::Px(3.0)),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            cadrs_ui::Visuals {
                                background: cadrs_ui::StateColors::new(
                                    Color::NONE,
                                    t.list_hover,
                                    t.list_active,
                                    Color::NONE,
                                ),
                                border: cadrs_ui::StateColors::all(Color::NONE),
                                foreground: cadrs_ui::StateColors::all(t.foreground),
                                focus_ring: t.focus_ring,
                            },
                            Tooltip::new(tr("asm-free-select-instance")),
                        ))
                        .observe(
                            |click: On<PointerClick>,
                             q: Query<&FreeRow>,
                             mut commands: Commands| {
                                if let Ok(r) = q.get(click.entity) {
                                    let id = r.0;
                                    commands.queue(move |world: &mut World| {
                                        world.resource_mut::<Selection>().0 =
                                            vec![Pick::Part(id.part_id())];
                                        crate::view_options::zoom_to_selection(world);
                                    });
                                }
                            },
                        )
                        .with_children(|r| {
                            if *loose {
                                r.spawn((
                                    Name::new(format!("{row}-unseated")),
                                    icon("warning-filled", 12.0, red),
                                    Tooltip::new(tr("asm-free-unseated-tip")),
                                ));
                            }
                            r.spawn((
                                t.text(label.clone(), 12.0, FontWeight::NORMAL, t.foreground),
                                Node {
                                    flex_grow: 1.0,
                                    overflow: Overflow::clip(),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ));
                            r.spawn((
                                Name::new(format!("{row}-mates")),
                                t.text(mates.clone(), 11.5, FontWeight::NORMAL, t.muted_foreground),
                                Pickable::IGNORE,
                            ));
                            r.spawn((
                                Name::new(format!("{row}-dof")),
                                t.text(dof.clone(), 12.0, FontWeight::MEDIUM, t.foreground),
                                Node {
                                    min_width: Val::Px(44.0),
                                    justify_content: JustifyContent::FlexEnd,
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ));
                        });
                    }
                })
                .build(&theme),
        ))
        .id();
    commands.entity(area).add_child(d);
}

fn on_cancel(ev: On<FeatureDialogCancel>, q: Query<(), With<FreePanel>>, mut commands: Commands) {
    if q.contains(ev.entity) {
        commands.remove_resource::<FreeCheck>();
    }
}
