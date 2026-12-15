//! **Check interference** (P3B.9, `intro-to-assemblies.md` X15;
//! [`cadrs_core::assembly::interference`]): the instance menu's (and the empty-space menu's)
//! **Check interference** intersects the parts on the kernel thread and opens a panel at the top
//! left of the view listing each pair that overlaps with the volume they share ("Block <1> ×
//! Block <2> · 3000.000 mm³"); the parts of those pairs are drawn see-through, and the volume
//! each pair shares solid red inside them. On instances, only the
//! pairs with one of them are checked; on empty space, every pair. A click on a row selects its
//! two instances; the panel checks again when the assembly changes (a drag, a mate); ✕ or Esc
//! closes it.
//!
//! In a Part Studio (issue #854), a part's menu in the Parts list has **Check interference**: the
//! part (or the selected parts it is among) against the studio's other solids as the view has
//! them (none past the rollback bar; hidden ones too); the panel says "Parts: …" and checks again when the parts
//! change (a feature edited or suppressed, the rollback bar moved, a variable changed).
//!
//! Pairs the kernel could not check (a part it cannot build, an intersection that fails) are
//! listed at the foot under **Not checked (n)**, each with the reason; the pairs that were
//! checked are still reported, and with no interference among them the status says so ("No
//! interference in the pairs checked", with a warning) rather than "No interference found".
//!
//! Names: `interference-dialog`, `interference-status`, rows `interference-row-<k>`, and
//! `interference-unchecked` over rows `interference-unchecked-<k>`.

use std::collections::HashMap;

use bevy::prelude::*;
use bevy::text::FontWeight;
use cadrs_core::assembly::interference::{self, Clash, Reason, Report};
use cadrs_core::assembly::{Assembly, InstanceId};
use cadrs_core::rebuild::PendingJob;
use cadrs_core::{ElementId, PartId};
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::prelude::*;
use cadrs_ui::{FeatureDialogCancel, Spinner};

use crate::parts::{FaceBase, PartCache};
use crate::viewport::{Pick, Selection, ViewportArea};
use crate::{ActiveDocument, AppState};

pub struct InterferencePlugin;

impl Plugin for InterferencePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (poll_check, sync_panel, tint_clashes, draw_clash_volumes)
                .chain()
                .after(crate::parts::PartsSet)
                .run_if(in_state(AppState::Document)),
        )
        .add_systems(OnExit(AppState::Document), |mut commands: Commands| {
            commands.remove_resource::<InterferenceCheck>()
        })
        .add_observer(on_cancel);
    }
}

/// What a check is of.
#[derive(Debug, Clone, PartialEq)]
pub enum Scope {
    /// An assembly's top-level instances against the rest (every pair when empty).
    Instances(Vec<InstanceId>),
    /// A Part Studio's parts, as its view knows them, against its other parts (every pair when
    /// empty).
    Parts(Vec<PartId>),
}

/// The open Check interference panel.
#[derive(Resource)]
pub struct InterferenceCheck {
    pub element: ElementId,
    pub scope: Scope,
    /// The assembly and the view's parts ([`crate::parts::Tracked::version`]) the result is
    /// for: checked again when either changes (a drag, a mate, a feature edited, suppressed or
    /// rolled back, a variable that resizes a part).
    model: Option<(Assembly, u64)>,
    pending: Option<PendingJob<Result<Report, String>>>,
    pub result: Option<Result<Report, String>>,
}

/// Starts checking `among` (every pair when empty) in the assembly `element`.
pub fn check(world: &mut World, element: ElementId, among: Vec<InstanceId>) {
    open(world, element, Scope::Instances(among));
}

/// Starts checking the parts `parts` of the Part Studio `element` against its other parts
/// (issue #854; every pair when empty).
pub fn check_parts(world: &mut World, element: ElementId, parts: Vec<PartId>) {
    open(world, element, Scope::Parts(parts));
}

fn open(world: &mut World, element: ElementId, scope: Scope) {
    world.insert_resource(InterferenceCheck {
        element,
        scope,
        model: None,
        pending: None,
        result: None,
    });
}

/// Starts the check, and again when what it is of changes; takes its result when it is done.
fn poll_check(
    doc: Option<Res<ActiveDocument>>,
    check: Option<ResMut<InterferenceCheck>>,
    cache: Res<PartCache>,
) {
    let (Some(doc), Some(mut c)) = (doc, check) else {
        return;
    };
    // (Only while its tab is active: the view's parts below are the active tab's. Coming back,
    // the view is made again, so it checks again; that also catches a source studio edited
    // meanwhile.)
    if doc.active != Some(c.element) {
        return;
    }
    let Some(el) = doc.doc.element(c.element).filter(|e| e.is_studio()) else {
        return;
    };
    // An assembly's own instances (with the parts a studio's own features build, as ground: an
    // instance can run into one). A Part Studio's own parts come from its view instead, and
    // `child_assembly` would find them by a rebuild of its whole feature list.
    let asm = match c.scope {
        Scope::Instances(_) => cadrs_core::assembly::structure::child_assembly(&doc.doc, el.id),
        Scope::Parts(_) => el.studio_assembly().map(std::borrow::Cow::Borrowed),
    };
    let Some(asm) = asm else {
        return;
    };
    let version = cache.parts.version();
    let same = c
        .model
        .as_ref()
        .is_some_and(|(a, v)| *a == *asm && *v == version);
    if !same && c.pending.is_none() {
        let items = match &c.scope {
            Scope::Instances(_) => interference::items(&doc.doc, &asm),
            // (The studio's solids as its view shows them, to the rollback bar.)
            Scope::Parts(_) => {
                let solids: Vec<PartId> = cache
                    .parts
                    .iter()
                    .filter(|p| p.kind == cadrs_core::parts::PartKind::Solid)
                    .filter(|p| !cadrs_core::assembly::context::is_context(p.feature))
                    .map(|p| p.id)
                    .collect();
                interference::studio_items(&doc.doc, el.id, &solids)
            }
        };
        let (items, among) = plan(items, &c.scope);
        c.pending = Some(interference::check(items, among));
        c.model = Some((asm.into_owned(), version));
        return;
    }
    if let Some(p) = &c.pending
        && let Some(r) = p.poll()
    {
        c.result = Some(r.unwrap_or_else(|| Err(tr("asm-kernel-thread-stopped"))));
        c.pending = None;
    }
}

/// What to check for `scope`: the items, and the top-level instances their pairs are taken with
/// (every pair when empty). An assembly's top-level instances as asked. A Part Studio's chosen
/// parts each on its own (every item its own top, made from its view part): one solid of a
/// multi-part instance the studio places is checked, not that whole instance nor the other
/// solids of its occurrence. Chosen parts that are no longer there (suppressed, deleted) leave
/// nothing to check against, never every pair.
fn plan(
    mut items: Vec<interference::Item>,
    scope: &Scope,
) -> (Vec<interference::Item>, Vec<InstanceId>) {
    let parts = match scope {
        Scope::Instances(among) => return (items, among.clone()),
        Scope::Parts(parts) => parts,
    };
    // (Its occurrence stays: two solids of one occurrence are still not paired.)
    for i in &mut items {
        i.top = cadrs_core::assembly::structure::own_part_instance(i.view_part);
    }
    if parts.is_empty() {
        return (items, Vec::new());
    }
    let mut among: Vec<InstanceId> = items
        .iter()
        .filter(|i| parts.contains(&i.view_part))
        .map(|i| i.top)
        .collect();
    among.sort();
    among.dedup();
    if among.is_empty() {
        items.clear();
    }
    (items, among)
}

/// The clashing parts in red (in the studio the panel is for). Runs on every frame in every
/// studio, writing the tints only when they change.
fn tint_clashes(
    doc: Option<Res<ActiveDocument>>,
    check: Option<Res<InterferenceCheck>>,
    mut cache: ResMut<PartCache>,
) {
    let Some(doc) = doc else { return };
    if !doc.active_element().is_some_and(|e| e.is_studio()) {
        return;
    }
    let clashes: &[Clash] = match &check {
        Some(c) if doc.active == Some(c.element) => match &c.result {
            Some(Ok(report)) => &report.clashes[..],
            _ => &[],
        },
        _ => &[],
    };
    let tints = tints_with(&cache.tints, clashes);
    // (Only where they differ: taking the cache to write marks it changed, and everything
    // that follows the parts would start over on every frame of every assembly.)
    if cache.tints != tints {
        cache.set_tints(tints);
    }
}

/// The tints to draw with `clashes`: the parts of each see-through, so the shared volume
/// (drawn red, `draw_clash_volumes`) shows inside them (Final part 3: the Plate × Pin volume
/// was buried in the plate). A Part Studio's assembly context keeps its own (`super::in_context`);
/// clash tints from an earlier check go.
fn tints_with(now: &HashMap<PartId, FaceBase>, clashes: &[Clash]) -> HashMap<PartId, FaceBase> {
    let mut tints: HashMap<PartId, FaceBase> = now
        .iter()
        .filter(|(p, _)| cadrs_core::assembly::context::is_context(p.feature))
        .map(|(p, b)| (*p, *b))
        .collect();
    for k in clashes {
        for p in [k.a, k.b] {
            tints.insert(
                p,
                FaceBase {
                    rgb: [236.0, 150.0, 140.0],
                    alpha: 0.3,
                    share: [0; 2],
                },
            );
        }
    }
    tints
}

/// A shared volume's red mesh.
#[derive(Component)]
struct ClashVolume;

/// Each clash's shared volume, solid red inside its see-through parts (as Onshape shows it).
fn draw_clash_volumes(
    doc: Option<Res<ActiveDocument>>,
    check: Option<Res<InterferenceCheck>>,
    q: Query<Entity, With<ClashVolume>>,
    mut last: Local<Option<Vec<Clash>>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let want: Option<Vec<Clash>> = match (doc.as_deref(), check.as_deref()) {
        (Some(d), Some(c)) if d.active == Some(c.element) => match &c.result {
            Some(Ok(r)) => Some(r.clashes.clone()),
            _ => None,
        },
        _ => None,
    };
    if *last == want {
        return;
    }
    for e in &q {
        commands.entity(e).try_despawn();
    }
    if let Some(clashes) = &want {
        let positions: Vec<[f32; 3]> = clashes
            .iter()
            .flat_map(|k| k.triangles.iter().flat_map(|t| t.iter().copied()))
            .collect();
        if !positions.is_empty() {
            let mut mesh = Mesh::new(
                bevy::mesh::PrimitiveTopology::TriangleList,
                bevy::asset::RenderAssetUsages::default(),
            )
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.compute_flat_normals();
            commands.spawn((
                Name::new("interference-volume"),
                ClashVolume,
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(StandardMaterial {
                    base_color: Color::srgb_u8(0xe0, 0x2a, 0x1f),
                    perceptual_roughness: 0.7,
                    double_sided: true,
                    cull_mode: None,
                    // Its faces lie on the parts' own: in front of them (no z-fighting), and of
                    // the selection's tint (Final part 4: interference 03/05).
                    depth_bias: 2000.0,
                    ..default()
                })),
                Transform::IDENTITY,
                DespawnOnExit(AppState::Document),
            ));
        }
    }
    *last = want;
}

#[derive(Component)]
struct InterferencePanel(String);

#[derive(Component, Clone, Copy)]
struct ClashRow(PartId, PartId);

/// A row of the panel: its two parts, "A × B", and the volume they share (a clash) or why
/// they were not checked.
#[derive(Debug, Clone, PartialEq)]
struct Row {
    a: PartId,
    b: PartId,
    label: String,
    detail: String,
}

/// Why a pair was not checked, in words.
fn reason_text(reason: &Reason, name: impl Fn(PartId) -> String) -> String {
    match reason {
        Reason::Placement { part, error } => tr_with(
            "asm-interference-unchecked-placement",
            &[("part", &name(*part)), ("error", error)],
        ),
        Reason::Intersection(error) => tr_with(
            "asm-interference-unchecked-intersection",
            &[("error", error)],
        ),
    }
}

/// The status line of a finished check: how many pairs interfere, and with none, whether
/// every pair was checked.
fn status_text(report: &Report) -> String {
    match report.clashes.len() {
        0 if report.pairs == 0 => tr("asm-interference-nothing-to-check"),
        // (Not "none found" while pairs are left unchecked.)
        0 if !report.unchecked.is_empty() => tr("asm-interference-none-in-checked"),
        0 => tr("asm-interference-none"),
        1 => tr("asm-interference-one"),
        n => tr_with("asm-interference-many", &[("count", &n.to_string())]),
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_panel(
    doc: Option<Res<ActiveDocument>>,
    check: Option<Res<InterferenceCheck>>,
    cache: Res<PartCache>,
    units: Res<crate::WorkspaceUnits>,
    theme: Res<Theme>,
    keys: Res<ButtonInput<KeyCode>>,
    q: Query<(Entity, &InterferencePanel)>,
    q_area: Query<Entity, With<ViewportArea>>,
    mut commands: Commands,
) {
    let shown = check
        .as_ref()
        .is_some_and(|c| doc.as_ref().is_some_and(|d| d.active == Some(c.element)));
    if check.is_some() && shown && keys.just_pressed(KeyCode::Escape) {
        commands.remove_resource::<InterferenceCheck>();
        return;
    }
    let Some(c) = check.filter(|_| shown) else {
        for (e, _) in &q {
            commands.entity(e).try_despawn();
        }
        return;
    };
    // (An instance whose part is not built, such as one a check could not place, by the
    // Instances list's name for it; worked out only when one is needed.)
    let placed = std::cell::OnceCell::new();
    let name = |p: PartId| {
        cache.part_name(p).map(str::to_string).unwrap_or_else(|| {
            placed
                .get_or_init(|| match (&c.model, doc.as_deref()) {
                    (Some((asm, _)), Some(d)) => super::instance_names(&d.doc, asm, &cache),
                    _ => HashMap::new(),
                })
                .get(&InstanceId::of_part(p))
                .cloned()
                .unwrap_or_else(|| tr("asm-part-fallback"))
        })
    };
    let pair = |a: PartId, b: PartId| format!("{} × {}", name(a), name(b));
    // (status line, whether it warns, the clashes, the pairs not checked)
    let (status, warn, rows, unchecked): (String, bool, Vec<Row>, Vec<Row>) = match &c.result {
        _ if c.pending.is_some() && c.result.is_none() => (
            tr("asm-interference-checking"),
            false,
            Vec::new(),
            Vec::new(),
        ),
        None => (
            tr("asm-interference-checking"),
            false,
            Vec::new(),
            Vec::new(),
        ),
        Some(Err(e)) => (
            tr_with("asm-interference-failed", &[("error", &e.to_string())]),
            true,
            Vec::new(),
            Vec::new(),
        ),
        Some(Ok(r)) => (
            status_text(r),
            !r.unchecked.is_empty(),
            r.clashes
                .iter()
                .map(|k| Row {
                    a: k.a,
                    b: k.b,
                    label: pair(k.a, k.b),
                    detail: units.0.volume(k.volume),
                })
                .collect(),
            r.unchecked
                .iter()
                .map(|u| Row {
                    a: u.a,
                    b: u.b,
                    label: pair(u.a, u.b),
                    detail: reason_text(&u.reason, name),
                })
                .collect(),
        ),
    };
    let scope = match &c.scope {
        Scope::Instances(among) if among.is_empty() => tr_with(
            "asm-interference-instances",
            &[("instances", &tr("asm-interference-all-instances"))],
        ),
        Scope::Instances(among) => {
            let names: Vec<String> = among.iter().map(|i| name(i.part_id())).collect();
            tr_with(
                "asm-interference-instances",
                &[("instances", &names.join(", "))],
            )
        }
        Scope::Parts(parts) if parts.is_empty() => tr_with(
            "asm-interference-parts",
            &[("parts", &tr("asm-interference-all-parts"))],
        ),
        Scope::Parts(parts) => {
            let names: Vec<String> = parts.iter().map(|p| name(*p)).collect();
            tr_with("asm-interference-parts", &[("parts", &names.join(", "))])
        }
    };
    // (Not started yet counts as checking.)
    let busy = c.pending.is_some() || c.result.is_none();
    let key = format!("{status}{rows:?}{unchecked:?}{scope}{busy}");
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
    let select_tip = tr(match c.scope {
        Scope::Instances(_) => "asm-interference-select-instances",
        Scope::Parts(_) => "asm-interference-select-parts",
    });
    let clash = !rows.is_empty();
    let d = commands
        .spawn((
            InterferencePanel(key),
            super::AssemblyDialog,
            DespawnOnExit(AppState::Document),
            FeatureDialog::new("interference-dialog")
                .title(tr("asm-interference-title"))
                .valid(false)
                .plain_title()
                .width(330.0)
                .body(move |b| {
                    b.spawn((
                        t.text(scope.clone(), 11.5, FontWeight::NORMAL, t.muted_foreground),
                        Node {
                            margin: UiRect::bottom(Val::Px(4.0)),
                            ..default()
                        },
                    ));
                    b.spawn((
                        Name::new("interference-status"),
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(6.0),
                            margin: UiRect::bottom(Val::Px(4.0)),
                            ..default()
                        },
                    ))
                    .with_children(|r| {
                        if busy {
                            r.spawn(
                                Spinner::new("interference-spinner")
                                    .size(14.0)
                                    .thickness(2.0)
                                    .build(&t),
                            );
                        } else {
                            r.spawn(icon(
                                if clash || warn {
                                    "warning-filled"
                                } else {
                                    "check"
                                },
                                14.0,
                                if clash {
                                    red
                                } else if warn {
                                    t.warning_icon
                                } else {
                                    Color::srgb_u8(0x2e, 0x9e, 0x44)
                                },
                            ))
                            // (A finished check, for scripts to wait on.)
                            .insert(Name::new("interference-done"));
                        }
                        r.spawn(t.text(status.clone(), 12.0, FontWeight::SEMIBOLD, t.foreground));
                    });
                    for (k, row) in rows.iter().enumerate() {
                        b.spawn((
                            Name::new(format!("interference-row-{}", k + 1)),
                            ClashRow(row.a, row.b),
                            Node {
                                height: Val::Px(24.0),
                                padding: UiRect::horizontal(Val::Px(6.0)),
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(6.0),
                                border_radius: BorderRadius::all(Val::Px(3.0)),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            row_visuals(&t),
                            Tooltip::new(select_tip.clone()),
                        ))
                        .observe(select_pair)
                        .with_children(|r| {
                            r.spawn((
                                Node {
                                    width: Val::Px(10.0),
                                    height: Val::Px(10.0),
                                    border_radius: BorderRadius::all(Val::Px(2.0)),
                                    ..default()
                                },
                                BackgroundColor(red),
                                Pickable::IGNORE,
                            ));
                            r.spawn((
                                t.text(row.label.clone(), 12.0, FontWeight::NORMAL, t.foreground),
                                Node {
                                    flex_grow: 1.0,
                                    overflow: Overflow::clip(),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ));
                            r.spawn((
                                t.text(row.detail.clone(), 12.0, FontWeight::MEDIUM, t.foreground),
                                Pickable::IGNORE,
                            ));
                        });
                    }
                    if unchecked.is_empty() {
                        return;
                    }
                    // Issue #854: the pairs not checked, each with why, under the clashes.
                    b.spawn((
                        Name::new("interference-unchecked"),
                        t.text(
                            tr_with(
                                "asm-interference-unchecked-heading",
                                &[("count", &unchecked.len().to_string())],
                            ),
                            11.5,
                            FontWeight::SEMIBOLD,
                            t.muted_foreground,
                        ),
                        Node {
                            margin: UiRect::new(
                                Val::Px(0.0),
                                Val::Px(0.0),
                                Val::Px(8.0),
                                Val::Px(2.0),
                            ),
                            ..default()
                        },
                    ));
                    for (k, row) in unchecked.iter().enumerate() {
                        b.spawn((
                            Name::new(format!("interference-unchecked-{}", k + 1)),
                            ClashRow(row.a, row.b),
                            Node {
                                flex_direction: FlexDirection::Column,
                                padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)),
                                row_gap: Val::Px(1.0),
                                border_radius: BorderRadius::all(Val::Px(3.0)),
                                ..default()
                            },
                            BackgroundColor(Color::NONE),
                            row_visuals(&t),
                            Tooltip::new(select_tip.clone()),
                        ))
                        .observe(select_pair)
                        .with_children(|r| {
                            r.spawn((
                                Node {
                                    align_items: AlignItems::Center,
                                    column_gap: Val::Px(6.0),
                                    ..default()
                                },
                                Pickable::IGNORE,
                            ))
                            .with_children(|line| {
                                line.spawn((
                                    icon("warning-filled", 10.0, t.warning_icon),
                                    Pickable::IGNORE,
                                ));
                                line.spawn((
                                    t.text(
                                        row.label.clone(),
                                        12.0,
                                        FontWeight::NORMAL,
                                        t.foreground,
                                    ),
                                    Pickable::IGNORE,
                                ));
                            });
                            r.spawn((
                                t.text(
                                    row.detail.clone(),
                                    11.0,
                                    FontWeight::NORMAL,
                                    t.muted_foreground,
                                ),
                                Node {
                                    margin: UiRect::left(Val::Px(16.0)),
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

/// A row's hover and press colours.
fn row_visuals(t: &Theme) -> cadrs_ui::Visuals {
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
    }
}

/// A row's click: its two parts selected.
fn select_pair(click: On<PointerClick>, q: Query<&ClashRow>, mut sel: ResMut<Selection>) {
    if let Ok(r) = q.get(click.entity) {
        sel.0 = vec![Pick::Part(r.0), Pick::Part(r.1)];
    }
}

fn on_cancel(
    ev: On<FeatureDialogCancel>,
    q: Query<(), With<InterferencePanel>>,
    mut commands: Commands,
) {
    if q.contains(ev.entity) {
        commands.remove_resource::<InterferenceCheck>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadrs_core::FeatureId;
    use cadrs_core::assembly::interference::Unchecked;

    fn part(n: u128) -> PartId {
        PartId::new(FeatureId::from_u128(n), 0)
    }

    #[test]
    fn no_interference_reads_as_incomplete_while_pairs_are_unchecked() {
        let mut r = Report::default();
        assert_eq!(status_text(&r), tr("asm-interference-nothing-to-check"));
        r.pairs = 3;
        assert_eq!(status_text(&r), tr("asm-interference-none"));
        r.unchecked.push(Unchecked {
            a: part(1),
            b: part(2),
            reason: Reason::Intersection("the shells did not close".into()),
        });
        assert_eq!(status_text(&r), tr("asm-interference-none-in-checked"));
        r.clashes.push(Clash {
            a: part(1),
            b: part(3),
            volume: 1.0,
            triangles: Vec::new(),
        });
        assert_eq!(status_text(&r), tr("asm-interference-one"));
    }

    fn item(n: u128) -> interference::Item {
        interference::Item {
            occurrence: InstanceId::from_u128(n),
            top: InstanceId::from_u128(n),
            view_part: part(n),
            features: Vec::new(),
            part: part(n),
            pose: cadrs_core::assembly::Pose::IDENTITY,
        }
    }

    fn view_parts(items: &[interference::Item]) -> Vec<PartId> {
        items.iter().map(|i| i.view_part).collect()
    }

    #[test]
    fn a_part_studio_checks_the_chosen_parts_each_on_its_own() {
        // Two parts of one placed instance (top 7) and a studio's own part.
        let mut a = item(1);
        let mut b = item(2);
        a.top = InstanceId::from_u128(7);
        b.top = InstanceId::from_u128(7);
        let all = || vec![a.clone(), b.clone(), item(3)];
        let own = cadrs_core::assembly::structure::own_part_instance;
        let (items, among) = plan(all(), &Scope::Parts(vec![part(1)]));
        assert_eq!(view_parts(&items), vec![part(1), part(2), part(3)]);
        // Part 1 alone, not its whole instance (whose part 2 is not chosen).
        assert_eq!(among, vec![own(part(1))]);
        assert!(items.iter().all(|i| i.top == own(i.view_part)));
        // Two solids of one occurrence (a placed studio's): the chosen one alone, and the two
        // still one occurrence, never paired with each other.
        let mut b2 = item(5);
        b2.occurrence = a.occurrence;
        let (items, among) = plan(vec![a.clone(), b2, item(3)], &Scope::Parts(vec![part(5)]));
        assert_eq!(among, vec![own(part(5))]);
        assert_eq!(items[0].occurrence, items[1].occurrence);
        // Every pair.
        let (items, among) = plan(all(), &Scope::Parts(vec![]));
        assert_eq!(items.len(), 3);
        assert!(among.is_empty());
        // An assembly's top-level instances as asked.
        let (items, among) = plan(all(), &Scope::Instances(vec![InstanceId::from_u128(7)]));
        assert_eq!(items[0].top, InstanceId::from_u128(7));
        assert_eq!(among, vec![InstanceId::from_u128(7)]);
    }

    #[test]
    fn a_chosen_part_no_longer_there_is_not_every_pair() {
        // Part 4 chosen, then suppressed (or deleted): nothing to check, rather than every
        // other pair.
        let (items, among) = plan(
            vec![item(1), item(2), item(3)],
            &Scope::Parts(vec![part(4)]),
        );
        assert!(items.is_empty() && among.is_empty());
    }

    #[test]
    fn clash_tints_keep_the_assembly_context_s() {
        let base = FaceBase {
            rgb: [1.0; 3],
            alpha: 0.5,
            share: [0; 2],
        };
        let context = PartId::new(
            cadrs_core::assembly::context::context_id(0, InstanceId::from_u128(5)),
            0,
        );
        let now: HashMap<PartId, FaceBase> = [(context, base), (part(9), base)].into();
        let clash = Clash {
            a: part(1),
            b: part(2),
            volume: 1.0,
            triangles: Vec::new(),
        };
        let tints = tints_with(&now, std::slice::from_ref(&clash));
        assert_eq!(tints.get(&context), Some(&base), "the context's stays");
        assert!(!tints.contains_key(&part(9)), "an earlier clash's goes");
        assert_eq!(tints[&part(1)].alpha, 0.3);
        assert!(tints.contains_key(&part(2)));
        // No check: only the context's.
        assert_eq!(tints_with(&now, &[]).len(), 1);
    }

    #[test]
    fn a_reason_names_the_part_that_failed() {
        let text = reason_text(
            &Reason::Placement {
                part: part(7),
                error: "the part no longer exists".into(),
            },
            |_| "Pin".into(),
        );
        assert!(text.contains("Pin"), "{text}");
        assert!(text.contains("the part no longer exists"), "{text}");
        let text = reason_text(
            &Reason::Intersection("the shells did not close".into()),
            |_| unreachable!("an intersection names no part"),
        );
        assert!(text.contains("the shells did not close"), "{text}");
        assert_ne!(text, "asm-interference-unchecked-intersection");
    }
}
