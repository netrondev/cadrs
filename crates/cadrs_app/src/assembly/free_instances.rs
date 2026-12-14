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
                // (With the Instances list's counts of this frame.)
                .after(super::mates_list::update_dofs)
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
    /// The names of the instances shown (the rows and the scope), made with the report: the
    /// panel names nothing on a frame where nothing changed.
    names: HashMap<InstanceId, String>,
    /// When the document, the parts and the Instances list's counts last changed, as of the
    /// last look: nothing is copied or compared until one of them changes again (issue 400: a
    /// copy of the assembly on every frame).
    seen: Option<(u32, u32, u32)>,
}

/// Opens the panel on `among` (every top-level instance when empty) of the assembly `element`.
pub fn open(world: &mut World, element: ElementId, among: Vec<InstanceId>) {
    world.insert_resource(FreeCheck {
        element,
        among,
        model: None,
        report: None,
        names: HashMap::new(),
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
    let tick = |t: bevy::ecs::change_detection::Tick| t.get();
    let seen = (
        world
            .get_resource_ref::<ActiveDocument>()
            .map(|d| tick(d.last_changed())),
        world
            .get_resource_ref::<PartCache>()
            .map(|c| tick(c.last_changed())),
        world
            .get_resource_ref::<super::mates_list::InstanceDofs>()
            .map(|d| tick(d.last_changed())),
    );
    let seen = match seen {
        (Some(d), Some(p), Some(n)) => Some((d, p, n)),
        _ => None,
    };
    if seen.is_some() && world.resource::<FreeCheck>().seen == seen {
        return;
    }
    let Some(big) = world
        .get_resource::<ActiveDocument>()
        .filter(|d| d.active == Some(element))
        .and_then(|d| d.active_element()?.studio_assembly())
        .map(|m| !super::mates_list::counts_every_instance(m))
    else {
        return;
    };
    // A big assembly is counted here, with the solver: not on every frame of a drag (counted
    // when it ends; the report shows the last count meanwhile).
    let dragging = world
        .get_resource::<super::drag::InstanceDrag>()
        .is_some_and(|d| d.dragging())
        || world
            .get_resource::<super::ViewportGrab>()
            .is_some_and(|g| g.0);
    if big && dragging {
        return;
    }
    let Some(model) = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.active_element()?.studio_assembly().cloned())
    else {
        return;
    };
    let new_model = world.resource::<FreeCheck>().model.as_ref() != Some(&model);
    if new_model {
        // (Not built yet: looked at again next frame.)
        if !super::mates_list::parts_built(world, element) {
            return;
        }
        let among = world.resource::<FreeCheck>().among.clone();
        // Nothing ties any instance to another: every free one has its six, without
        // flattening.
        let untied = model.mates.is_empty() && !model.instances.iter().any(|i| i.flexible);
        let dofs = if untied {
            HashMap::new()
        } else if !big {
            // The list's counts, once they are for this assembly (they follow within a frame).
            let Some(d) = world
                .resource::<super::mates_list::InstanceDofs>()
                .complete_for(element, &model)
            else {
                return;
            };
            d.clone()
        } else {
            // Only what the instances looked at are tied to, when those are given (as the
            // list counts its built rows); else all of it.
            let part = (!among.is_empty())
                .then(|| cadrs_core::assembly::solver::coupled_with(&model, &among))
                .and_then(|(near, own)| own.then_some(near));
            let Some((flat, solids)) =
                super::mate_dialog::model_and_solids_of(world, part.as_ref())
            else {
                return;
            };
            cadrs_core::assembly::instance_dofs(&flat, &solids)
        };
        let doc = world.resource::<ActiveDocument>();
        let report = free_instances(
            &doc.doc,
            &model,
            &dofs,
            (!among.is_empty()).then_some(&among[..]),
        );
        // (Marked changed only when the report is: a drag that leaves the counts as they were
        // doesn't rebuild the panel.)
        let mut c = world.resource_mut::<FreeCheck>();
        if c.report.as_ref() != Some(&report) {
            c.report = Some(report);
        }
    }
    // The names shown (a part renamed changes them without changing the assembly).
    let c = world.resource::<FreeCheck>();
    let shown: Vec<InstanceId> = c
        .report
        .iter()
        .flat_map(|r| r.free.iter().map(|f| f.instance))
        .chain(c.among.iter().copied())
        .collect();
    let doc = world.resource::<ActiveDocument>();
    let cache = world.resource::<PartCache>();
    let names: HashMap<InstanceId, String> = shown
        .into_iter()
        .filter_map(|id| Some((id, name_of(&doc.doc, &model, cache, id)?)))
        .collect();
    let mut c = world.resource_mut::<FreeCheck>();
    if c.names != names {
        c.names = names;
    }
    let c = c.bypass_change_detection();
    if new_model {
        c.model = Some(model);
    }
    c.seen = seen;
}

/// An instance's name as the Instances list shows it ("Hex cap screw 1/4-28 x 0.75 <5>"):
/// its built part's, else its source's with its number.
fn name_of(
    doc: &cadrs_core::Document,
    model: &Assembly,
    cache: &PartCache,
    id: InstanceId,
) -> Option<String> {
    let inst = model.instance(id)?;
    if !inst.source.is_composite()
        && let Some(n) = cache.part_name(id.part_id())
    {
        return Some(n.to_string());
    }
    Some(inst.name(&cadrs_core::assembly::source_part_name(
        doc,
        &inst.source,
        None,
    )))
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
    let unseated = match r.unseated {
        0 => return free,
        1 => tr("asm-free-unseated-one"),
        u => tr_with("asm-free-unseated-many", &[("count", &u.to_string())]),
    };
    // (One key, so a translation can order the two.)
    tr_with(
        "asm-free-summary",
        &[("free", &free), ("unseated", &unseated)],
    )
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
    let Some(c) = check.filter(|_| shown) else {
        for (e, _) in &q {
            commands.entity(e).try_despawn();
        }
        return;
    };
    // Nothing new to show (nearly every frame): the panel as it is.
    if !c.is_changed() && !theme.is_changed() && !q.is_empty() {
        return;
    }
    let name = |i: InstanceId| {
        c.names
            .get(&i)
            .cloned()
            .unwrap_or_else(|| tr("asm-instance"))
    };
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
        // (An instance deleted since is left out.)
        c.among
            .iter()
            .filter_map(|i| c.names.get(i).cloned())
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
