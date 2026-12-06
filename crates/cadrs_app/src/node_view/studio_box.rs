//! An opened Studio node's box: the network of the studio the instance comes from, small and
//! read-only, its inputs on the left and its parts as the last node.

use cadrs_core::assembly::Instance;
use cadrs_core::assembly::InstanceId;
use cadrs_core::assembly::mate::MateId;
use cadrs_core::configuration::assembly_targets as targets;

use super::*;

/// A node's width, px.
const CHIP_W: f32 = 124.0;
const CHIP_H: f32 = 22.0;
/// From one column's left edge to the next's.
const COL: f32 = CHIP_W + 28.0;
/// From one row's top to the next's.
const ROW: f32 = CHIP_H + 6.0;
/// The box's border and padding, each side.
const PAD: f32 = 7.0;
/// The box's margin in the node, each side.
const MARGIN: f32 = 8.0;

/// A node of the box.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct BoxNode {
    pub icon: &'static str,
    pub name: String,
    col: usize,
    row: usize,
}

/// The network an opened Studio node shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct BoxGraph {
    pub nodes: Vec<BoxNode>,
    /// From a node's output to another's input, by index.
    pub wires: Vec<(usize, usize)>,
    cols: usize,
    rows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Id {
    Input(String),
    Feature(FeatureId),
    Instance(InstanceId),
    Mate(MateId),
    Out,
}

/// The node a socket of the full view is on.
fn node_of(key: &SocketKey) -> Id {
    match key {
        SocketKey::GeoOut(f)
        | SocketKey::GeoIn(f)
        | SocketKey::Scope(f)
        | SocketKey::Slot(f, _)
        | SocketKey::Bypass(f)
        | SocketKey::Variable(f)
        | SocketKey::Dimension(f, _)
        | SocketKey::DriveDimension(f) => Id::Feature(*f),
        SocketKey::Input(name) => Id::Input(name.clone()),
        SocketKey::InstanceOut(i)
        | SocketKey::InstanceBypass(i)
        | SocketKey::InstanceInput(i, _) => Id::Instance(*i),
        SocketKey::MateHolds(m, _) | SocketKey::MateSlot(m, _) | SocketKey::MateBypass(m) => {
            Id::Mate(*m)
        }
        SocketKey::Part(_) | SocketKey::Placed(_) => Id::Out,
    }
}

impl BoxGraph {
    /// The network of the studio `i` comes from, with the wires the full view draws there.
    pub fn of(doc: &cadrs_core::Document, i: &Instance) -> Self {
        let Some(src) = doc.element(i.source.element()) else {
            return Self::default();
        };
        let mut ids: Vec<Id> = Vec::new();
        let mut nodes: Vec<(&'static str, String)> = Vec::new();
        for input in &src.configuration.inputs {
            let icon = match input.kind {
                InputKind::List { .. } => "list",
                InputKind::Checkbox { .. } => "check",
                InputKind::Value { .. } => "variables",
            };
            ids.push(Id::Input(input.name.clone()));
            nodes.push((icon, input.name.clone()));
        }
        for f in src.features() {
            ids.push(Id::Feature(f.id));
            nodes.push((crate::document::feature_icon(&f.kind), f.name.clone()));
        }
        for c in src.assembly.placed() {
            let icon = if c.source.is_assembly() {
                "assembly"
            } else {
                "part"
            };
            ids.push(Id::Instance(c.id));
            nodes.push((icon, targets::instance_name(doc, c)));
        }
        for m in src.assembly.mates.iter() {
            ids.push(Id::Mate(m.id));
            nodes.push((studio_nodes::mate_icon(m), m.name.clone()));
        }
        let out = ids.len();
        ids.push(Id::Out);
        nodes.push(("part", tr("node-view-parts")));

        let at = |id: &Id| ids.iter().position(|x| x == id);
        let mut wires: Vec<(usize, usize)> = Vec::new();
        for (a, b, _, _) in graph_wires(src, &[], &HashMap::new()) {
            if let (Some(a), Some(b)) = (at(&node_of(&a)), at(&node_of(&b)))
                && a != b
                && !wires.contains(&(a, b))
            {
                wires.push((a, b));
            }
        }
        // What nothing else takes is what the studio hands on: its parts and placed instances.
        for (n, id) in ids.iter().enumerate().take(out) {
            let hands_on = match id {
                Id::Feature(f) => src
                    .feature(*f)
                    .is_some_and(|f| !matches!(f.kind, FeatureKind::Variable(_))),
                Id::Instance(_) | Id::Mate(_) => true,
                Id::Input(_) | Id::Out => false,
            };
            if hands_on && !wires.iter().any(|(a, _)| *a == n) {
                wires.push((n, out));
            }
        }
        // A node's column: one right of the rightmost node wired into it.
        let mut col = vec![0usize; ids.len()];
        for _ in 0..ids.len() {
            let mut moved = false;
            for (a, b) in &wires {
                if col[*b] < col[*a] + 1 && col[*a] + 1 < ids.len() {
                    col[*b] = col[*a] + 1;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        col[out] = col[..out].iter().max().map_or(0, |c| c + 1).max(col[out]);
        let cols = col[out] + 1;
        let mut filled = vec![0usize; cols];
        let nodes: Vec<BoxNode> = nodes
            .into_iter()
            .zip(&col)
            .map(|((icon, name), c)| {
                let row = filled[*c];
                filled[*c] += 1;
                BoxNode {
                    icon,
                    name,
                    col: *c,
                    row,
                }
            })
            .collect();
        Self {
            nodes,
            wires,
            cols,
            rows: filled.into_iter().max().unwrap_or(0),
        }
    }

    fn inner_width(&self) -> f32 {
        self.cols as f32 * COL - (COL - CHIP_W)
    }

    fn inner_height(&self) -> f32 {
        self.rows as f32 * ROW - (ROW - CHIP_H)
    }

    /// The width a Studio node needs to hold the box.
    pub fn width(&self) -> f32 {
        self.inner_width() + 2.0 * (PAD + MARGIN)
    }

    /// The height the box adds to its Studio node.
    pub fn height(&self) -> f32 {
        self.inner_height() + 2.0 * PAD + 8.0
    }

    /// The box, in a Studio node's body. `name`: the Studio node's ("node-instance-0").
    pub fn spawn(&self, b: &mut ChildSpawner, t: &Theme, name: &str) {
        let top_left = |n: &BoxNode| Vec2::new(n.col as f32 * COL, n.row as f32 * ROW);
        b.spawn((
            Name::new(format!("{name}-box")),
            Node {
                margin: UiRect::axes(Val::Px(MARGIN), Val::Px(4.0)),
                padding: UiRect::all(Val::Px(PAD - 1.0)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                flex_shrink: 0.0,
                ..default()
            },
            BorderColor::all(t.border),
        ))
        .with_children(|bx| {
            bx.spawn((
                Name::new(format!("{name}-network")),
                Node {
                    width: Val::Px(self.inner_width()),
                    height: Val::Px(self.inner_height()),
                    flex_shrink: 0.0,
                    ..default()
                },
            ))
            .with_children(|net| {
                // Wires first: the nodes they pass behind cover them.
                for (w, (a, b)) in self.wires.iter().enumerate() {
                    let (na, nb) = (&self.nodes[*a], &self.nodes[*b]);
                    if nb.col <= na.col {
                        continue;
                    }
                    let from = top_left(na) + Vec2::new(CHIP_W, CHIP_H / 2.0);
                    let to = top_left(nb) + Vec2::new(0.0, CHIP_H / 2.0);
                    // (Each wire turns in its own lane of the gap before the node it enters.)
                    let lane = 6.0 + (w % 5) as f32 * 4.0;
                    let turn = to.x - lane;
                    let legs = [
                        (from, Vec2::new(turn, from.y)),
                        (Vec2::new(turn, from.y), Vec2::new(turn, to.y)),
                        (Vec2::new(turn, to.y), to),
                    ];
                    for (l, (p, q)) in legs.into_iter().enumerate() {
                        let (min, max) = (p.min(q), p.max(q));
                        net.spawn((
                            Name::new(format!("{name}-wire-{w}-{l}")),
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(min.x - 0.75),
                                top: Val::Px(min.y - 0.75),
                                width: Val::Px(max.x - min.x + 1.5),
                                height: Val::Px(max.y - min.y + 1.5),
                                ..default()
                            },
                            BackgroundColor(t.muted_foreground),
                        ));
                    }
                }
                for (n, node) in self.nodes.iter().enumerate() {
                    let at = top_left(node);
                    net.spawn((
                        Name::new(format!("{name}-inner-{n}")),
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Px(at.x),
                            top: Val::Px(at.y),
                            width: Val::Px(CHIP_W),
                            height: Val::Px(CHIP_H),
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(5.0),
                            padding: UiRect::horizontal(Val::Px(5.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(t.popover),
                        BorderColor::all(t.border_strong),
                        cadrs_ui::Tooltip::new(node.name.clone()),
                    ))
                    .with_children(|r| {
                        r.spawn(cadrs_ui::icon::icon(node.icon, 13.0, t.tool_foreground));
                        r.spawn(t.text(
                            ellipsize(&node.name, 15),
                            t.font_sm,
                            bevy::text::FontWeight::NORMAL,
                            t.foreground,
                        ));
                    });
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadrs_core::samples::with_hole as wh;

    /// The Bench's box (`wh::bench_in`): its Variant input first, each wire running to a
    /// column further right, and the Parts node alone in the last column, taking the base
    /// and the mate.
    #[test]
    fn a_box_follows_its_studios_wires() {
        let mut d = cadrs_core::Document::new("Bench");
        let plate = d.elements[0].id;
        let mut h = cadrs_core::History::default();
        let bench = wh::bench_in(
            &mut cadrs_core::samples::gear_cover::DocHistory(&mut d, &mut h),
            plate,
        )
        .unwrap();
        let top = Instance::new(
            InstanceId::new(),
            cadrs_core::assembly::InstanceSource::Assembly { element: bench },
            cadrs_core::assembly::Pose::IDENTITY,
        );
        let g = BoxGraph::of(&d, &top);
        let names: Vec<&str> = g.nodes.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names.first(), Some(&"Variant"), "{names:?}");
        assert!(
            names.contains(&"Extrude 1") && names.contains(&"Fastened 1"),
            "{names:?}"
        );
        assert!(!g.wires.is_empty());
        for (a, b) in &g.wires {
            assert!(
                g.nodes[*a].col < g.nodes[*b].col,
                "{} → {}",
                names[*a],
                names[*b]
            );
        }
        let out = g.nodes.len() - 1;
        assert_eq!(g.nodes[out].col + 1, g.cols);
        assert!(g.nodes[..out].iter().all(|n| n.col < g.nodes[out].col));
        let into_out: Vec<&str> = g
            .wires
            .iter()
            .filter(|(_, b)| *b == out)
            .map(|(a, _)| names[*a])
            .collect();
        assert!(into_out.contains(&"Extrude 1"), "{into_out:?}");
        assert!(into_out.contains(&"Fastened 1"), "{into_out:?}");
        // No two nodes share a place.
        let mut places: Vec<(usize, usize)> = g.nodes.iter().map(|n| (n.col, n.row)).collect();
        places.sort();
        places.dedup();
        assert_eq!(places.len(), g.nodes.len());
        assert!(g.width() > CHIP_W && g.height() > CHIP_H);
    }
}
