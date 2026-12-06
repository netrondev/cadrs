//! The node view's nodes of what a studio places and mates: each **instance** is a Studio node
//! (the part or studio it comes from as one node, that studio's configuration inputs its input
//! sockets; opened, it is the box of that studio's own nodes), each **mate** a node the
//! instances it holds are wired into. Their wires are expressions too: a wire into an
//! instance's input writes `#name` there (`SetInstanceExpressions`), one into **Enabled** is a
//! suppression variable.

use cadrs_core::assembly::commands::{SetInstanceExpressions, SetMateFeature, SetMateSuppressBy};
use cadrs_core::assembly::mate::{MateFeature, MateId, MateKind, OffsetSlot};
use cadrs_core::assembly::{Instance, InstanceId};
use cadrs_core::configuration::assembly_targets as targets;
use cadrs_core::variables::SuppressByVariable;

use super::*;

/// The shown studio's instances' names ([`crate::assembly::instance_names`]).
pub(super) type Names = HashMap<InstanceId, String>;

fn name_in(names: &Names, doc: &cadrs_core::Document, i: &Instance) -> String {
    names
        .get(&i.id)
        .cloned()
        .unwrap_or_else(|| targets::instance_name(doc, i))
}

/// An instance's node, and what it was built from.
#[derive(Component, Debug, Clone)]
pub(super) struct StudioNode {
    pub instance: InstanceId,
    key: StudioKey,
}

/// A mate's node, and what it was built from.
#[derive(Component, Debug, Clone)]
pub(super) struct MateNode {
    pub mate: MateId,
    key: MateKey,
}

/// The button that opens or closes an instance's node.
#[derive(Component, Debug, Clone, Copy)]
pub(super) struct ExpandButton(InstanceId, bool);

/// One input of the studio an instance comes from, as its node shows it.
#[derive(Debug, Clone, PartialEq)]
struct InputRow {
    input: ConfigInputId,
    name: String,
    ty: u32,
    /// The value the instance has now, or the expression it reads.
    value: String,
}

/// What an instance's node's look depends on.
#[derive(Debug, Clone, PartialEq)]
struct StudioKey {
    index: usize,
    title: String,
    /// The studio it comes from, by name.
    source: String,
    icon: &'static str,
    suppressed: bool,
    inputs: Vec<InputRow>,
    /// Open: the network of the studio it comes from.
    inner: Option<studio_box::BoxGraph>,
    switches: bool,
    theme: u64,
}

/// What a mate's node's look depends on.
#[derive(Debug, Clone, PartialEq)]
struct MateKey {
    index: usize,
    title: String,
    icon: &'static str,
    suppressed: bool,
    /// The instances it holds, by name.
    holds: Vec<(InstanceId, String)>,
    /// Its offset's fields, each with its expression or value.
    slots: Vec<(OffsetSlot, String)>,
    switches: bool,
    theme: u64,
}

const STUDIO_W: f32 = NODE_W;
const MATE_W: f32 = 200.0;

fn studio_color() -> Color {
    Color::srgba_u8(0x3f, 0x8f, 0xd6, 0x40)
}

fn mate_color() -> Color {
    Color::srgba_u8(0xd6, 0x8a, 0x3f, 0x40)
}

pub(super) fn slot_label(slot: OffsetSlot) -> &'static str {
    match slot {
        OffsetSlot::X => "node-view-offset-x",
        OffsetSlot::Y => "node-view-offset-y",
        OffsetSlot::Z => "node-view-offset-z",
        OffsetSlot::Angle => "node-view-offset-angle",
    }
}

pub(super) fn slot_slug(slot: OffsetSlot) -> &'static str {
    match slot {
        OffsetSlot::X => "x",
        OffsetSlot::Y => "y",
        OffsetSlot::Z => "z",
        OffsetSlot::Angle => "angle",
    }
}

fn slot_type(slot: OffsetSlot) -> u32 {
    if slot == OffsetSlot::Angle {
        ANGLE
    } else {
        LENGTH
    }
}

/// A mate's offset fields that take an expression (none without an offset).
pub(super) fn mate_slots(f: &MateFeature) -> Vec<OffsetSlot> {
    match &f.kind {
        MateKind::Mate(m) if m.offset.is_some() => {
            vec![
                OffsetSlot::X,
                OffsetSlot::Y,
                OffsetSlot::Z,
                OffsetSlot::Angle,
            ]
        }
        _ => Vec::new(),
    }
}

pub(super) fn mate_icon(f: &MateFeature) -> &'static str {
    match &f.kind {
        MateKind::Mate(m) => crate::assembly::mates_list::type_icon(Some(m.mate_type)),
        MateKind::Group { .. } => "group",
        MateKind::Relation(_) => "relations",
        MateKind::Replicate(_) => "replicate",
        MateKind::Variable(_) => "variables",
    }
}

/// The socket type of an input of an instance's studio.
fn input_type(kind: &InputKind) -> u32 {
    match kind {
        InputKind::List { .. } => NUMBER,
        InputKind::Checkbox { .. } => BOOLEAN,
        InputKind::Value { kind, .. } => quantity_type(kind.quantity()),
    }
}

/// A node's height before it is laid out.
pub(super) fn studio_height(doc: &cadrs_core::Document, el: &Element, i: &Instance) -> f32 {
    let inputs = targets::source_configuration(doc, i).map_or(0, |c| c.inputs.len());
    let inner = opened(doc, el, i).map_or(0.0, |g| g.height());
    34.0 + 28.0 * (inputs + 2) as f32 + 16.0 + inner
}

/// The network an instance's node shows while it is open.
fn opened(doc: &cadrs_core::Document, el: &Element, i: &Instance) -> Option<studio_box::BoxGraph> {
    el.node_layout()
        .is_some_and(|l| l.expanded.contains(&i.id))
        .then(|| studio_box::BoxGraph::of(doc, i))
}

/// An instance's node's width: wider while it is open, to hold its network.
fn studio_width(inner: Option<&studio_box::BoxGraph>) -> f32 {
    inner.map_or(STUDIO_W, |g| g.width().max(STUDIO_W))
}

pub(super) fn mate_height(f: &MateFeature) -> f32 {
    34.0 + 28.0 * (f.instances().len().max(1) + mate_slots(f).len()) as f32 + 16.0
}

/// Whether a switch can be wired here: the configuration has a Checkbox or a Boolean column.
fn has_switches(el: &Element) -> bool {
    el.configuration()
        .is_some_and(|c| c.names().iter().any(|n| config_type(el, n) == BOOLEAN))
}

fn studio_key(
    doc: &cadrs_core::Document,
    el: &Element,
    index: usize,
    i: &Instance,
    theme: u64,
    names: &Names,
) -> StudioKey {
    let child = targets::source_configuration(doc, i);
    let inputs = child
        .map(|c| {
            c.inputs
                .iter()
                .map(|input| {
                    let target = cfg::ParamTarget::InstanceInput {
                        instance: i.id,
                        input: input.id,
                        kind: match &input.kind {
                            InputKind::List { .. } => cfg::ColumnKind::Text,
                            InputKind::Checkbox { .. } => cfg::ColumnKind::Boolean,
                            InputKind::Value { kind, .. } => cfg::ColumnKind::of(kind.quantity()),
                        },
                    };
                    let value = match cfg::current_in(&target, doc, el) {
                        Some(cfg::CellValue::Expr(e)) => e,
                        Some(cfg::CellValue::Bool(b)) => {
                            tr(if b { "common-yes" } else { "common-no" })
                        }
                        None => String::new(),
                    };
                    InputRow {
                        input: input.id,
                        name: input.name.clone(),
                        ty: input_type(&input.kind),
                        value,
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    StudioKey {
        index,
        title: name_in(names, doc, i),
        source: doc
            .element(targets::studio_of(i))
            .map(|e| e.name.clone())
            .unwrap_or_default(),
        icon: if i.source.is_assembly() {
            "assembly"
        } else {
            "part"
        },
        suppressed: i.suppressed,
        inputs,
        inner: opened(doc, el, i),
        switches: has_switches(el) || i.suppress_by.is_some(),
        theme,
    }
}

fn mate_key(
    doc: &cadrs_core::Document,
    el: &Element,
    index: usize,
    f: &MateFeature,
    theme: u64,
    names: &Names,
) -> MateKey {
    let asm = &el.assembly;
    let holds = f
        .instances()
        .into_iter()
        .map(|id| {
            let name = asm
                .instance(id)
                .map(|i| name_in(names, doc, i))
                .unwrap_or_default();
            (id, name)
        })
        .collect();
    let slots = mate_slots(f)
        .into_iter()
        .map(|slot| {
            let target = cfg::ParamTarget::MateValue { mate: f.id, slot };
            let value = match cfg::current_in(&target, doc, el) {
                Some(cfg::CellValue::Expr(e)) => e,
                _ => String::new(),
            };
            (slot, value)
        })
        .collect();
    MateKey {
        index,
        title: f.name.clone(),
        icon: mate_icon(f),
        suppressed: f.suppressed,
        holds,
        slots,
        switches: has_switches(el) || f.suppress_by.is_some(),
        theme,
    }
}

/// A row of a node: a label and, greyed, a value.
fn label_row(
    b: &mut bevy::ecs::relationship::RelatedSpawner<ChildOf>,
    t: &Theme,
    name: String,
    label: String,
    value: String,
    dim: bool,
) {
    b.spawn((Name::new(name), row())).with_children(|r| {
        r.spawn((
            t.text(
                label,
                t.font_sm,
                bevy::text::FontWeight::MEDIUM,
                if dim {
                    t.muted_foreground
                } else {
                    t.foreground
                },
            ),
            Node {
                margin: UiRect::left(Val::Px(8.0)),
                flex_grow: 1.0,
                ..default()
            },
        ));
        if !value.is_empty() {
            r.spawn((
                t.text(
                    value,
                    t.font_sm,
                    bevy::text::FontWeight::NORMAL,
                    t.muted_foreground,
                ),
                Node {
                    margin: UiRect::right(Val::Px(10.0)),
                    ..default()
                },
            ));
        }
    });
}

fn spawn_studio_node(world: &mut World, key: StudioKey, id: InstanceId, pos: Vec2, parent: Entity) {
    let t = world.resource::<Theme>().clone();
    let k = key.index;
    let root = world
        .spawn((
            GraphNode::bundle(format!("node-instance-{k}"), pos),
            StudioNode {
                instance: id,
                key: key.clone(),
            },
            ChildOf(parent),
        ))
        .id();
    let tb = t.clone();
    let body = key.clone();
    let card = FeatureDialog::new(format!("node-instance-{k}-card"))
        .static_copy()
        .width(studio_width(key.inner.as_ref()))
        .icon(key.icon)
        .kind(key.source.clone())
        .title(key.title.clone())
        .header_color(studio_color())
        .body(move |b| {
            let t = &tb;
            for (j, input) in body.inputs.iter().enumerate() {
                label_row(
                    b,
                    t,
                    format!("node-instance-{k}-input-{j}"),
                    input.name.clone(),
                    input.value.clone(),
                    body.suppressed,
                );
            }
            // Open: the studio's own network, in a box.
            if let Some(inner) = &body.inner {
                inner.spawn(b, t, &format!("node-instance-{k}"));
            }
            b.spawn((Name::new(format!("node-instance-{k}-output")), row()))
                .with_children(|r| {
                    r.spawn((
                        IconButton::new(
                            format!("node-instance-{k}-expand"),
                            if body.inner.is_some() {
                                "chevron-down"
                            } else {
                                "chevron-right"
                            },
                        )
                        .tooltip(tr(if body.inner.is_some() {
                            "node-view-hide-nodes"
                        } else {
                            "node-view-show-nodes"
                        }))
                        .build(t),
                        ExpandButton(id, body.inner.is_none()),
                    ));
                    r.spawn(Node {
                        flex_grow: 1.0,
                        ..default()
                    });
                    r.spawn((
                        t.text(
                            body.title.clone(),
                            t.font_sm,
                            bevy::text::FontWeight::MEDIUM,
                            t.foreground,
                        ),
                        Node {
                            margin: UiRect::right(Val::Px(10.0)),
                            ..default()
                        },
                    ));
                });
        });
    let card = world.spawn((card.build(&t), ChildOf(root))).id();
    if let Some(h) = world.get::<Children>(card).and_then(|c| c.first().copied()) {
        world.entity_mut(h).insert(GraphNodeHandle);
    }
    let named = named_descendants(world, card);
    let find = |want: String| {
        let want = squash(&want);
        named.iter().find(|(n, _)| *n == want).map(|(_, e)| *e)
    };
    for (j, input) in key.inputs.iter().enumerate() {
        let Some(row) = find(format!("node-instance-{k}-input-{j}")) else {
            continue;
        };
        world.spawn((
            SocketKey::InstanceInput(id, input.input),
            Socket::bundle(
                format!("node-instance-{k}-input-{j}-in"),
                SocketSide::In,
                input.ty,
                Some(row),
                socket_color(input.ty),
                &t,
            ),
            ChildOf(root),
        ));
    }
    if let Some(row) = find(format!("node-instance-{k}-output")) {
        world.spawn((
            SocketKey::InstanceOut(id),
            cadrs_ui::node_graph::ReadOnlySocket,
            Socket::bundle(
                format!("node-instance-{k}-out"),
                SocketSide::Out,
                GEOMETRY,
                Some(row),
                socket_color(GEOMETRY),
                &t,
            ),
            ChildOf(root),
        ));
    }
    if key.switches {
        let bypass = world
            .spawn((
                SocketKey::InstanceBypass(id),
                Socket::bundle(
                    format!("node-instance-{k}-bypass"),
                    SocketSide::In,
                    BOOLEAN,
                    None,
                    socket_color(BOOLEAN),
                    &t,
                ),
                cadrs_ui::Tooltip::new(tr("node-view-enabled")),
                ChildOf(root),
            ))
            .id();
        if let Some(mut n) = world.get_mut::<Node>(bypass) {
            n.top = Val::Px(10.0);
        }
    }
    if let Some(mut n) = world.get_mut::<Node>(root) {
        n.width = Val::Px(studio_width(key.inner.as_ref()));
    }
}

fn spawn_mate_node(world: &mut World, key: MateKey, id: MateId, pos: Vec2, parent: Entity) {
    let t = world.resource::<Theme>().clone();
    let k = key.index;
    let root = world
        .spawn((
            GraphNode::bundle(format!("node-mate-{k}"), pos),
            MateNode {
                mate: id,
                key: key.clone(),
            },
            ChildOf(parent),
        ))
        .id();
    let tb = t.clone();
    let body = key.clone();
    let card = FeatureDialog::new(format!("node-mate-{k}-card"))
        .static_copy()
        .width(MATE_W)
        .icon(key.icon)
        .title(key.title.clone())
        .header_color(mate_color())
        .body(move |b| {
            let t = &tb;
            for (j, (_, name)) in body.holds.iter().enumerate() {
                label_row(
                    b,
                    t,
                    format!("node-mate-{k}-holds-{j}"),
                    name.clone(),
                    String::new(),
                    body.suppressed,
                );
            }
            for (slot, value) in &body.slots {
                label_row(
                    b,
                    t,
                    format!("node-mate-{k}-{}", slot_slug(*slot)),
                    tr(slot_label(*slot)),
                    value.clone(),
                    body.suppressed,
                );
            }
        });
    let card = world.spawn((card.build(&t), ChildOf(root))).id();
    if let Some(h) = world.get::<Children>(card).and_then(|c| c.first().copied()) {
        world.entity_mut(h).insert(GraphNodeHandle);
    }
    let named = named_descendants(world, card);
    let find = |want: String| {
        let want = squash(&want);
        named.iter().find(|(n, _)| *n == want).map(|(_, e)| *e)
    };
    for (j, _) in key.holds.iter().enumerate() {
        let Some(row) = find(format!("node-mate-{k}-holds-{j}")) else {
            continue;
        };
        world.spawn((
            SocketKey::MateHolds(id, j),
            cadrs_ui::node_graph::ReadOnlySocket,
            Socket::bundle(
                format!("node-mate-{k}-holds-{j}-in"),
                SocketSide::In,
                GEOMETRY,
                Some(row),
                socket_color(GEOMETRY),
                &t,
            ),
            ChildOf(root),
        ));
    }
    for (slot, _) in &key.slots {
        let Some(row) = find(format!("node-mate-{k}-{}", slot_slug(*slot))) else {
            continue;
        };
        let ty = slot_type(*slot);
        world.spawn((
            SocketKey::MateSlot(id, slot_slug(*slot)),
            Socket::bundle(
                format!("node-mate-{k}-{}-in", slot_slug(*slot)),
                SocketSide::In,
                ty,
                Some(row),
                socket_color(ty),
                &t,
            ),
            ChildOf(root),
        ));
    }
    if key.switches && !matches!(key.icon, "variables") {
        let bypass = world
            .spawn((
                SocketKey::MateBypass(id),
                Socket::bundle(
                    format!("node-mate-{k}-bypass"),
                    SocketSide::In,
                    BOOLEAN,
                    None,
                    socket_color(BOOLEAN),
                    &t,
                ),
                cadrs_ui::Tooltip::new(tr("node-view-enabled")),
                ChildOf(root),
            ))
            .id();
        if let Some(mut n) = world.get_mut::<Node>(bypass) {
            n.top = Val::Px(10.0);
        }
    }
    if let Some(mut n) = world.get_mut::<Node>(root) {
        n.width = Val::Px(MATE_W);
    }
}

/// Where the instances' and mates' nodes go: their saved places, or two columns right of the
/// features (`right`: the features' right edge), the instances then the mates. Returns the
/// right edge of them all.
pub(super) fn layout(
    doc: &cadrs_core::Document,
    el: &Element,
    right: f32,
) -> (HashMap<InstanceId, Vec2>, HashMap<MateId, Vec2>, f32) {
    let saved = el.node_layout();
    let mut instances = HashMap::new();
    let mut mates = HashMap::new();
    let mut edge = right;
    let mut x = right + 90.0;
    let mut y = 0.0;
    let mut any = false;
    let mut widest = STUDIO_W;
    for i in el.assembly.placed() {
        let p = saved
            .and_then(|l| l.instances.get(&i.id))
            .map_or(Vec2::new(x, y), |p| Vec2::from_array(*p));
        y += studio_height(doc, el, i) + 24.0;
        let w = studio_width(opened(doc, el, i).as_ref());
        widest = widest.max(w);
        edge = edge.max(p.x + w);
        instances.insert(i.id, p);
        any = true;
    }
    if any {
        x += widest + 90.0;
    }
    y = 0.0;
    for f in el.assembly.mates.iter() {
        let p = saved
            .and_then(|l| l.mates.get(&f.id))
            .map_or(Vec2::new(x, y), |p| Vec2::from_array(*p));
        y += mate_height(f) + 24.0;
        edge = edge.max(p.x + MATE_W);
        mates.insert(f.id, p);
    }
    (instances, mates, edge)
}

/// Brings the instances' and mates' nodes up to the studio; returns whether one changed.
pub(super) fn sync(
    world: &mut World,
    el: &Element,
    parent: Entity,
    instances: &HashMap<InstanceId, Vec2>,
    mates: &HashMap<MateId, Vec2>,
    theme: u64,
    names: &Names,
) -> bool {
    let (studios, mate_keys) = {
        let doc = &world.resource::<ActiveDocument>().doc;
        let studios: Vec<(InstanceId, StudioKey)> = el
            .assembly
            .placed()
            .enumerate()
            .map(|(k, i)| (i.id, studio_key(doc, el, k, i, theme, names)))
            .collect();
        let mates: Vec<(MateId, MateKey)> = el
            .assembly
            .mates
            .iter()
            .enumerate()
            .map(|(k, f)| (f.id, mate_key(doc, el, k, f, theme, names)))
            .collect();
        (studios, mates)
    };
    let mut changed = false;
    let mut q = world.query::<(Entity, &StudioNode, &ChildOf)>();
    let have: Vec<(Entity, StudioNode)> = q
        .iter(world)
        .filter(|(_, _, p)| p.parent() == parent)
        .map(|(e, n, _)| (e, n.clone()))
        .collect();
    let mut kept: HashSet<Entity> = HashSet::new();
    for (id, key) in studios {
        let pos = instances.get(&id).copied().unwrap_or_default();
        match have.iter().find(|(_, n)| n.instance == id) {
            Some((e, n)) if n.key == key => {
                place(world, *e, pos);
                kept.insert(*e);
            }
            _ => {
                spawn_studio_node(world, key, id, pos, parent);
                changed = true;
            }
        }
    }
    for (e, _) in &have {
        if !kept.contains(e) {
            world.entity_mut(*e).despawn();
            changed = true;
        }
    }
    let mut q = world.query::<(Entity, &MateNode, &ChildOf)>();
    let have: Vec<(Entity, MateNode)> = q
        .iter(world)
        .filter(|(_, _, p)| p.parent() == parent)
        .map(|(e, n, _)| (e, n.clone()))
        .collect();
    let mut kept: HashSet<Entity> = HashSet::new();
    for (id, key) in mate_keys {
        let pos = mates.get(&id).copied().unwrap_or_default();
        match have.iter().find(|(_, n)| n.mate == id) {
            Some((e, n)) if n.key == key => {
                place(world, *e, pos);
                kept.insert(*e);
            }
            _ => {
                spawn_mate_node(world, key, id, pos, parent);
                changed = true;
            }
        }
    }
    for (e, _) in &have {
        if !kept.contains(e) {
            world.entity_mut(*e).despawn();
            changed = true;
        }
    }
    changed
}

/// The wires of a studio's instances and mates: each instance into the mates that hold it (a
/// part of the studio's own from the feature that last changed it) and into the Parts node,
/// and the expressions that name an input or a Variable into what reads them.
pub(super) fn wires(
    el: &Element,
    parts: &[cadrs_core::Part],
) -> Vec<(SocketKey, SocketKey, Color, bool)> {
    let asm = &el.assembly;
    let features = el.features();
    let mut out: Vec<(SocketKey, SocketKey, Color, bool)> = Vec::new();
    // (An instance or a mate comes after the features: any Variable reaches it.)
    let source = |name: &str| -> Option<SocketKey> {
        if let Some(g) = features
            .iter()
            .rev()
            .find(|g| matches!(&g.kind, FeatureKind::Variable(v) if v.name == name))
        {
            return Some(SocketKey::Variable(g.id));
        }
        el.configuration()?
            .names()
            .contains(&name.to_string())
            .then(|| SocketKey::Input(name.to_string()))
    };
    let mut value = |expr: &str, to: SocketKey, ty: u32, plain: bool| {
        let names = cadrs_sketch::units::variable_names(expr);
        let exact = plain && names.len() == 1 && expr.trim() == format!("#{}", names[0]);
        for n in names {
            if let Some(src) = source(&n) {
                out.push((src, to.clone(), socket_color(ty), !exact));
            }
        }
    };
    for i in asm.placed() {
        if let Some(rule) = &i.suppress_by {
            value(
                &rule.expr,
                SocketKey::InstanceBypass(i.id),
                BOOLEAN,
                !rule.invert,
            );
        }
        for (input, e) in &i.configuration_exprs {
            value(e, SocketKey::InstanceInput(i.id, *input), NUMBER, true);
        }
    }
    for f in asm.mates.iter() {
        if let Some(rule) = &f.suppress_by {
            value(
                &rule.expr,
                SocketKey::MateBypass(f.id),
                BOOLEAN,
                !rule.invert,
            );
        }
        for (slot, e) in &f.exprs {
            value(
                e,
                SocketKey::MateSlot(f.id, slot_slug(*slot)),
                slot_type(*slot),
                true,
            );
        }
    }
    for f in asm.mates.iter() {
        for (j, id) in f.instances().into_iter().enumerate() {
            let Some(i) = asm.instance(id) else { continue };
            let from = if i.own {
                // The studio's own part: the feature that last changed it.
                let part = match i.source {
                    cadrs_core::assembly::InstanceSource::Part { part, .. } => part,
                    _ => continue,
                };
                let Some(g) = parts
                    .iter()
                    .find(|p| p.id == part)
                    .and_then(|p| last_feature_of(features, p))
                else {
                    continue;
                };
                SocketKey::GeoOut(g)
            } else {
                SocketKey::InstanceOut(id)
            };
            out.push((
                from,
                SocketKey::MateHolds(f.id, j),
                socket_color(GEOMETRY),
                false,
            ));
        }
    }
    for i in asm.placed() {
        out.push((
            SocketKey::InstanceOut(i.id),
            SocketKey::Placed(i.id),
            socket_color(GEOMETRY),
            false,
        ));
    }
    out
}

/// The command a wire of `#name` dropped on an instance's or a mate's socket runs.
pub(super) fn wire(
    el: &Element,
    dst: &SocketKey,
    name: &str,
) -> Option<Box<dyn cadrs_core::Command>> {
    connect(el, dst, Some(name))
}

/// The command that takes the wire off an instance's or a mate's socket (what read the name
/// keeps the value it shows).
pub(super) fn unwire(el: &Element, dst: &SocketKey) -> Option<Box<dyn cadrs_core::Command>> {
    connect(el, dst, None)
}

fn connect(
    el: &Element,
    dst: &SocketKey,
    name: Option<&str>,
) -> Option<Box<dyn cadrs_core::Command>> {
    let element = el.id;
    let asm = &el.assembly;
    match dst {
        SocketKey::InstanceBypass(id) => {
            let i = asm.instance(*id)?;
            Some(Box::new(SetInstanceExpressions {
                element,
                instance: *id,
                suppress_by: name.map(SuppressByVariable::variable),
                configuration: i.configuration_exprs.clone(),
            }))
        }
        SocketKey::InstanceInput(id, input) => {
            let i = asm.instance(*id)?;
            let mut configuration: Vec<(ConfigInputId, String)> = i
                .configuration_exprs
                .iter()
                .filter(|(x, _)| x != input)
                .cloned()
                .collect();
            if let Some(name) = name {
                configuration.push((*input, format!("#{name}")));
            }
            Some(Box::new(SetInstanceExpressions {
                element,
                instance: *id,
                suppress_by: i.suppress_by.clone(),
                configuration,
            }))
        }
        SocketKey::MateBypass(id) => Some(Box::new(SetMateSuppressBy {
            element,
            mate: *id,
            by: name.map(SuppressByVariable::variable),
        })),
        SocketKey::MateSlot(id, slug) => {
            let mut f = asm.mate(*id)?.clone();
            let slot = mate_slots(&f)
                .into_iter()
                .find(|s| slot_slug(*s) == *slug)?;
            f.exprs.retain(|(s, _)| *s != slot);
            if let Some(name) = name {
                f.exprs.push((slot, format!("#{name}")));
            }
            Some(Box::new(SetMateFeature {
                element,
                feature: f,
                poses: Vec::new(),
            }))
        }
        _ => None,
    }
}

/// Whether a socket is an instance's or a mate's.
pub(super) fn is_ours(key: &SocketKey) -> bool {
    matches!(
        key,
        SocketKey::InstanceBypass(_)
            | SocketKey::InstanceInput(..)
            | SocketKey::MateBypass(_)
            | SocketKey::MateSlot(..)
    )
}

pub(super) fn on_expand(
    a: On<Activate>,
    q: Query<&ExpandButton>,
    doc: Option<Res<ActiveDocument>>,
    mut commands: Commands,
) {
    let (Ok(b), Some(doc)) = (q.get(a.entity), doc) else {
        return;
    };
    let Some(element) = doc.active_element().map(|e| e.id) else {
        return;
    };
    let (instance, expanded) = (b.0, b.1);
    commands.queue(move |world: &mut World| {
        run(
            world,
            &cfg::SetStudioNodeExpanded {
                element,
                instance,
                expanded,
            },
        );
    });
}

/// The instances' and mates' nodes of the MCP's `get_node_graph`, named as the features' are.
pub(super) fn json(
    doc: &cadrs_core::Document,
    el: &Element,
    names: &Names,
) -> Vec<serde_json::Value> {
    let saved = el.node_layout();
    let mut out = Vec::new();
    for (k, i) in el.assembly.placed().enumerate() {
        let key = studio_key(doc, el, k, i, 0, names);
        out.push(serde_json::json!({
            "node": key.title,
            "type": "Studio",
            "studio": key.source,
            "ui_name": format!("node-instance-{k}"),
            "position": saved.and_then(|l| l.instances.get(&i.id).copied()),
            "suppressed": key.suppressed,
            "expanded": key.inner.is_some(),
            "nodes": key.inner.as_ref().map(|g| {
                g.nodes.iter().map(|n| n.name.clone()).collect::<Vec<_>>()
            }),
            "wires": key.inner.as_ref().map(|g| {
                g.wires
                    .iter()
                    .map(|(a, b)| [g.nodes[*a].name.clone(), g.nodes[*b].name.clone()])
                    .collect::<Vec<_>>()
            }),
            "inputs": key.inputs.iter().map(|r| serde_json::json!({
                "field": r.name,
                "expression": r.value,
            })).collect::<Vec<_>>(),
            "bypass": i.suppress_by.as_ref().map(|r| r.expr.clone()),
        }));
    }
    for (k, f) in el.assembly.mates.iter().enumerate() {
        let key = mate_key(doc, el, k, f, 0, names);
        out.push(serde_json::json!({
            "node": key.title,
            "type": "Mate",
            "ui_name": format!("node-mate-{k}"),
            "position": saved.and_then(|l| l.mates.get(&f.id).copied()),
            "suppressed": key.suppressed,
            "holds": key.holds.iter().map(|(_, n)| n.clone()).collect::<Vec<_>>(),
            "inputs": key.slots.iter().map(|(s, v)| serde_json::json!({
                "field": slot_slug(*s),
                "expression": v,
            })).collect::<Vec<_>>(),
            "bypass": f.suppress_by.as_ref().map(|r| r.expr.clone()),
        }));
    }
    out
}

/// A socket of an instance's or a mate's node as `get_node_graph` names a wire's end.
pub(super) fn socket_json(
    doc: &cadrs_core::Document,
    el: &Element,
    key: &SocketKey,
    names: &Names,
) -> Option<(String, String)> {
    let asm = &el.assembly;
    let instance = |id: &InstanceId| asm.instance(*id).map(|i| name_in(names, doc, i));
    let mate = |id: &MateId| asm.mate(*id).map(|f| f.name.clone());
    Some(match key {
        SocketKey::InstanceOut(id) => (instance(id)?, "geometry out".into()),
        SocketKey::InstanceBypass(id) => (instance(id)?, "bypass".into()),
        SocketKey::InstanceInput(id, input) => {
            let i = asm.instance(*id)?;
            let name = targets::source_configuration(doc, i)?
                .inputs
                .iter()
                .find(|x| x.id == *input)?
                .name
                .clone();
            (instance(id)?, name)
        }
        SocketKey::MateHolds(id, j) => (mate(id)?, format!("holds {}", j + 1)),
        SocketKey::MateSlot(id, slug) => (mate(id)?, slug.to_string()),
        SocketKey::MateBypass(id) => (mate(id)?, "bypass".into()),
        SocketKey::Placed(id) => ("Parts".into(), instance(id)?),
        _ => return None,
    })
}
