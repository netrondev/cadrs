//! Altium boards (`.PcbDoc`) and Gerber fab outputs (X2 layers, Excellon drills, a `.gbrjob`)
//! read as [`cadrs_eda`] boards.
//!
//! The files are read by Dutchman Electronics' readers into its neutral board model
//! (millimetres, Y up, angles counter-clockwise, as cadrs's boards are); [`convert`] turns that
//! into a [`Design`]:
//!
//! | board model | cadrs |
//! |---|---|
//! | outline and cutouts | lines, arcs and circles on [`Layer::Outline`] |
//! | track, track arc | [`Track`] (an arc by its midpoint), with its net |
//! | via | [`Via`], blind when it stops short of an outer layer |
//! | component | [`PlacedFootprint`] with the pads it owns, designator and comment as fields |
//! | pad of no component | one board-only footprint, "Free pads", holding them all |
//! | region (a pour's copper) | [`Zone`] of its outline, filled with the file's copper |
//! | graphic line, arc, path | [`BoardShape`], or the footprint's shape when a component owns it |
//! | filled area | a filled polygon; its holes are left out, and a warning says how many |
//! | text | [`BoardText`]; a component's designator text places its reference field |
//! | embedded STEP model | [`Model3d`] named by [`EmbeddedModel::id`], for the caller to store |
//!
//! The model keeps a net on tracks only, so a via or pad takes the net of a track that ends on
//! it, and pads are numbered in file order.

use std::collections::HashMap;

use board_model::{
    Board as Source, Contour, CopperItem, Graphic, Hole, HorizontalAnchor, InputFormat, LayerKind,
    ModelSource, PadShape as SourceShape, Placement, Point, ReadOutcome, Segment, Severity,
    VerticalAnchor,
};
use cadrs_eda::Design;
use cadrs_eda::board::{
    Board, BoardShape, BoardText, PlacedFootprint, Polygon, Ring, Stackup, Track, Via, ViaKind,
    Zone, ZoneFill,
};
use cadrs_eda::footprint::{
    Drill, Footprint, FootprintPlacement, FpShape, Model3d, MountKind, Pad, PadKind, PadShape,
    new_footprint, new_pad,
};
use cadrs_eda::graphics::{Fill, Geom, HAlign, Shape, Stroke, Text, TextStyle, VAlign};
use cadrs_eda::layer::{Layer, LayerSet, Side};
use cadrs_eda::symbol::fields;
use cadrs_eda::units::{Nm, Pt, Size, mm, normalize_deg};
use uuid::Uuid;

/// The extension of an Altium board, lower case.
pub const ALTIUM_EXTENSION: &str = "pcbdoc";

/// Extensions a Gerber set's files go by, lower case: the job file, layers and drills.
pub const GERBER_EXTENSIONS: [&str; 16] = [
    "gbrjob", "gbr", "gtl", "gbl", "gts", "gbs", "gto", "gbo", "gtp", "gbp", "gm1", "gko", "g1",
    "g2", "drl", "xnc",
];

/// How far a tessellated arc's chords may fall from it, in mm.
const CHORD_ERROR: f64 = 0.002;

/// The width outline strokes are drawn with, in mm.
const OUTLINE_WIDTH: f64 = 0.1;

/// A 3D model file the board holds, for the caller to store; [`Model3d::source`] of the
/// footprints that use it is its `id` until then.
#[derive(Clone, Debug, PartialEq)]
pub struct EmbeddedModel {
    pub id: String,
    /// The model's file name in the board ("R0603.step").
    pub name: String,
    pub step: Vec<u8>,
}

/// A board read into cadrs.
#[derive(Clone, Debug)]
pub struct Imported {
    pub name: String,
    pub design: Design,
    /// What was left out or may be wrong, for the user.
    pub warnings: Vec<String>,
    pub models: Vec<EmbeddedModel>,
}

/// Reads an Altium `.PcbDoc`. `name` names the board when the file doesn't.
pub fn read_altium(name: &str, bytes: &[u8]) -> Result<Imported, String> {
    let outcome = altium_pcbdoc::Altium
        .read(bytes)
        .map_err(|e| e.to_string())?;
    Ok(convert(name, outcome))
}

/// Whether a file's first bytes are a Gerber job, layer or drill file.
pub fn is_gerber(head: &[u8]) -> bool {
    gerber::is_set_file(head)
}

/// Reads a Gerber set: `entry` is the file picked (a job file, or one layer), `files` every
/// file of its folder by name, of which the reader takes the ones that belong.
pub fn read_gerber(entry: &str, files: Vec<(String, Vec<u8>)>) -> Result<Imported, String> {
    let files: Vec<gerber::SetFile> = files
        .into_iter()
        .map(|(name, bytes)| gerber::SetFile { name, bytes })
        .collect();
    let outcome = gerber::read_set(entry, &files).map_err(|e| e.to_string())?;
    let stem = entry.rsplit_once('.').map_or(entry, |(s, _)| s);
    Ok(convert(stem.trim_end_matches("-job"), outcome))
}

/// What a source layer is in cadrs.
#[derive(Clone, Copy, PartialEq)]
enum On {
    One(Layer),
    /// A layer that stands for all copper at once (Altium's Multi-Layer).
    AllCopper,
}

impl On {
    /// The one layer something drawn there goes on.
    fn layer(self) -> Layer {
        match self {
            On::One(l) => l,
            On::AllCopper => Layer::TopCopper,
        }
    }
}

/// The cadrs layer of each source layer, and how many copper layers the board has.
fn layers(b: &Source) -> (Vec<On>, u8) {
    let is_copper = |k: LayerKind| matches!(k, LayerKind::Copper | LayerKind::Plane);
    // Inner copper in stack order: by depth where the file gives one, else in file order.
    let mut inner: Vec<usize> = (0..b.layers.len())
        .filter(|&i| {
            let l = &b.layers[i];
            is_copper(l.kind) && l.side.is_none() && l.position.is_some()
        })
        .collect();
    inner.sort_by(|&x, &y| {
        let d = |i: usize| b.layers[i].position.map_or(0.0, |p| p.depth);
        d(x).total_cmp(&d(y))
    });
    let map = b
        .layers
        .iter()
        .enumerate()
        .map(|(i, l)| {
            use board_model::Side::{Bottom, Top};
            let sided = |top: Layer, bottom: Layer| match l.side {
                Some(Bottom) => On::One(bottom),
                _ => On::One(top),
            };
            match (l.kind, l.side) {
                (k, Some(Top)) if is_copper(k) => On::One(Layer::TopCopper),
                (k, Some(Bottom)) if is_copper(k) => On::One(Layer::BottomCopper),
                (k, None) if is_copper(k) => match inner.iter().position(|&j| j == i) {
                    Some(n) => On::One(Layer::Inner(n as u8 + 1)),
                    None => On::AllCopper,
                },
                (LayerKind::Silkscreen, _) => sided(Layer::TopSilk, Layer::BottomSilk),
                (LayerKind::SolderMask, _) => sided(Layer::TopMask, Layer::BottomMask),
                (LayerKind::Paste, _) => sided(Layer::TopPaste, Layer::BottomPaste),
                (LayerKind::Outline, _) => On::One(Layer::Outline),
                (_, Some(Top)) => On::One(Layer::TopFab),
                (_, Some(Bottom)) => On::One(Layer::BottomFab),
                _ => On::One(Layer::Drawings),
            }
        })
        .collect();
    (map, inner.len() as u8 + 2)
}

fn pt(p: Point) -> Pt {
    Pt::mm(p.x, p.y)
}

fn polar(center: Point, radius: f64, deg: f64) -> Point {
    let (s, c) = deg.to_radians().sin_cos();
    Point {
        x: center.x + radius * c,
        y: center.y + radius * s,
    }
}

/// An arc as cadrs draws one: through its start, middle and end, or a circle when whole.
fn arc_geom(center: Point, radius: f64, start_deg: f64, sweep_deg: f64) -> Geom {
    if sweep_deg.abs() >= 360.0 - 1e-9 {
        return Geom::Circle {
            center: pt(center),
            radius: mm(radius),
        };
    }
    Geom::Arc {
        start: pt(polar(center, radius, start_deg)),
        mid: pt(polar(center, radius, start_deg + sweep_deg / 2.0)),
        end: pt(polar(center, radius, start_deg + sweep_deg)),
    }
}

/// One contour segment as a shape's geometry.
fn segment_geom(s: &Segment) -> Geom {
    match *s {
        Segment::Line { from, to } => Geom::Line {
            a: pt(from),
            b: pt(to),
        },
        Segment::Arc {
            center,
            radius,
            start_deg,
            ..
        } => arc_geom(center, radius, start_deg, s.sweep_deg().unwrap_or(360.0)),
    }
}

/// A contour's corners, its arcs as chords within [`CHORD_ERROR`].
fn ring(c: &Contour) -> Ring {
    let mut out: Ring = Vec::new();
    let mut push = |p: Pt| {
        if out.last() != Some(&p) {
            out.push(p);
        }
    };
    for s in &c.segments {
        match *s {
            Segment::Line { from, to } => {
                push(pt(from));
                push(pt(to));
            }
            Segment::Arc {
                center,
                radius,
                start_deg,
                ..
            } => {
                let sweep = s.sweep_deg().unwrap_or(360.0);
                let step = 2.0 * (1.0 - CHORD_ERROR / radius.max(CHORD_ERROR)).acos();
                let n = ((sweep.abs().to_radians() / step.max(1e-3)).ceil() as usize).max(2);
                for k in 0..=n {
                    let deg = start_deg + sweep * k as f64 / n as f64;
                    push(pt(polar(center, radius, deg)));
                }
            }
        }
    }
    if out.len() > 1 && out.first() == out.last() {
        out.pop();
    }
    out
}

fn stroked(geom: Geom, width: f64) -> Shape {
    Shape {
        geom,
        stroke: Stroke::width(mm(width)),
        fill: Fill::None,
    }
}

fn filled(ring: Ring) -> Shape {
    Shape {
        geom: Geom::Polyline {
            pts: ring,
            closed: true,
        },
        stroke: Stroke::width(0),
        fill: Fill::Outline,
    }
}

/// A footprint being gathered: its placement, and the pads numbered so far.
struct Gathered {
    placed: PlacedFootprint,
    pads: usize,
}

impl Gathered {
    fn bottom(&self) -> bool {
        self.placed.placement.side == Side::Bottom
    }

    /// A board point in the footprint's own frame ([`FootprintPlacement::apply`] undone).
    fn local(&self, p: Pt) -> Pt {
        let pl = &self.placed.placement;
        let q = (p - pl.at).rotated(-pl.angle);
        if self.bottom() { q.flip_y() } else { q }
    }

    /// A board angle in the footprint's own frame ([`FootprintPlacement::apply_angle`] undone).
    fn local_angle(&self, deg: f64) -> f64 {
        let d = deg - self.placed.placement.angle;
        normalize_deg(if self.bottom() { -d } else { d })
    }

    /// A board layer as the footprint stores it: as seen from the top.
    fn local_layer(&self, l: Layer) -> Layer {
        if self.bottom() { l.flipped() } else { l }
    }

    fn local_layers(&self, s: LayerSet) -> LayerSet {
        if self.bottom() { s.flipped() } else { s }
    }
}

fn gathered(p: &Placement, on_board: bool) -> Gathered {
    let mut fp = new_footprint(
        &p.footprint,
        "",
        MountKind::Smd,
        Pt::mm(0.0, 1.5),
        Pt::mm(0.0, -1.5),
        Pt::ZERO,
    );
    set_field(&mut fp, fields::REFERENCE, &p.designator);
    set_field(&mut fp, fields::VALUE, &p.comment);
    // Shown only where the board has a text for it (`texts`).
    if let Some(f) = fp.field_mut(fields::REFERENCE) {
        f.text.text.visible = false;
    }
    fp.attrs.dnp = !p.fitted;
    fp.attrs.board_only = !on_board;
    fp.attrs.exclude_from_bom = !on_board;
    fp.attrs.exclude_from_pos = !on_board;
    Gathered {
        placed: PlacedFootprint {
            id: Uuid::new_v4(),
            footprint: fp,
            placement: FootprintPlacement {
                at: pt(p.at),
                angle: normalize_deg(p.rotation_deg),
                side: match p.side {
                    board_model::Side::Top => Side::Top,
                    board_model::Side::Bottom => Side::Bottom,
                },
            },
            locked: false,
            symbol: None,
        },
        pads: 0,
    }
}

fn set_field(fp: &mut Footprint, name: &str, value: &str) {
    if let Some(f) = fp.field_mut(name) {
        f.text.text.text = value.into();
    }
}

/// A hole as a pad's drill, round or a slot along the pad's X or Y; `None` with a warning's
/// text for a shape cadrs can't drill.
fn drill(hole: &Hole) -> (Drill, Option<&'static str>) {
    let size = |x: f64, y: f64| Drill {
        size: Size::mm(x, y),
        offset: Pt::ZERO,
    };
    match *hole {
        Hole::Round { diameter } => (size(diameter, diameter), None),
        Hole::Square { side, .. } => (size(side, side), Some("a square hole is drilled round")),
        Hole::Slot {
            width,
            length,
            rotation_deg,
        } => {
            let turn = normalize_deg(rotation_deg) % 180.0;
            if turn.abs() < 1e-6 {
                (size(length, width), None)
            } else if (turn - 90.0).abs() < 1e-6 {
                (size(width, length), None)
            } else {
                (
                    size(width, width),
                    Some("a slot turned on its pad is drilled round"),
                )
            }
        }
    }
}

/// The layers a pad's copper, mask and paste are on.
fn pad_layers(on: On, hole: bool, tented: [Option<bool>; 2]) -> LayerSet {
    let mut set = match on {
        On::AllCopper => {
            LayerSet::ALL_COPPER.union(LayerSet::of(&[Layer::TopMask, Layer::BottomMask]))
        }
        On::One(Layer::BottomCopper) => {
            LayerSet::of(&[Layer::BottomCopper, Layer::BottomMask, Layer::BottomPaste])
        }
        On::One(Layer::TopCopper) => {
            LayerSet::of(&[Layer::TopCopper, Layer::TopMask, Layer::TopPaste])
        }
        On::One(l) => LayerSet::of(&[l]),
    };
    if hole {
        set.remove(Layer::TopPaste);
        set.remove(Layer::BottomPaste);
    }
    if tented[0] == Some(true) {
        set.remove(Layer::TopMask);
    }
    if tented[1] == Some(true) {
        set.remove(Layer::BottomMask);
    }
    set
}

/// A track's end: where, on which layer, and its net's index.
type End = (Pt, On, usize);

/// Track ends by net, to give vias and pads the net of a track that ends on them.
#[derive(Default)]
struct Ends {
    cells: HashMap<(i64, i64), Vec<End>>,
    nets: Vec<String>,
}

impl Ends {
    /// The side of a cell, in nm.
    const CELL: Nm = 1_000_000;

    fn net(&mut self, name: &str) -> usize {
        match self.nets.iter().position(|n| n == name) {
            Some(i) => i,
            None => {
                self.nets.push(name.into());
                self.nets.len() - 1
            }
        }
    }

    fn add(&mut self, p: Pt, on: On, net: &str) {
        let n = self.net(net);
        self.cells
            .entry((p.x.div_euclid(Self::CELL), p.y.div_euclid(Self::CELL)))
            .or_default()
            .push((p, on, n));
    }

    /// The net of a track end on one of `layers` (any copper when `None`) for which `inside`
    /// holds, among those within `reach` of `at`.
    fn at(
        &self,
        at: Pt,
        reach: Nm,
        layers: Option<LayerSet>,
        inside: impl Fn(Pt) -> bool,
    ) -> Option<&str> {
        let cell = |v: Nm| v.div_euclid(Self::CELL);
        for cx in cell(at.x - reach)..=cell(at.x + reach) {
            for cy in cell(at.y - reach)..=cell(at.y + reach) {
                for (p, on, n) in self.cells.get(&(cx, cy)).into_iter().flatten() {
                    let layer_ok = match (layers, on) {
                        (None, _) | (_, On::AllCopper) => true,
                        (Some(set), On::One(l)) => set.contains(*l),
                    };
                    if layer_ok && inside(*p) {
                        return Some(&self.nets[*n]);
                    }
                }
            }
        }
        None
    }
}

/// The neutral board as a cadrs design. `name` names it when the file doesn't.
pub fn convert(name: &str, outcome: ReadOutcome) -> Imported {
    let src = &outcome.board;
    let (map, copper) = layers(src);
    let on = |i: usize| map.get(i).copied().unwrap_or(On::One(Layer::Drawings));
    let mut warnings: Vec<String> = outcome
        .notes
        .iter()
        .filter(|n| n.severity != Severity::Info)
        .map(|n| n.message.clone())
        .collect();
    let mut warn = |w: String| {
        if !warnings.contains(&w) {
            warnings.push(w);
        }
    };
    let mut board = Board {
        copper_layers: copper,
        ..Default::default()
    };
    if let Some(t) = src.thickness.filter(|t| t.is_finite() && *t > 0.0) {
        board.thickness = mm(t);
    }
    board.stackup = Stackup::standard(copper, board.thickness);

    for c in std::iter::once(&src.outline.outer).chain(&src.outline.cutouts) {
        for s in &c.segments {
            board.shapes.push(BoardShape {
                id: Uuid::new_v4(),
                shape: stroked(segment_geom(s), OUTLINE_WIDTH),
                layer: Layer::Outline,
                locked: false,
                net: String::new(),
            });
        }
    }

    // Components first, so pads, graphics and texts find their owner.
    let mut parts: Vec<Gathered> = src.components.iter().map(|p| gathered(p, true)).collect();
    let owner: HashMap<&str, usize> = src
        .components
        .iter()
        .enumerate()
        .rev()
        .map(|(i, p)| (p.designator.as_str(), i))
        .collect();
    let free = parts.len();
    parts.push(gathered(
        &Placement {
            designator: String::new(),
            footprint: "Free pads".into(),
            at: Point { x: 0.0, y: 0.0 },
            rotation_deg: 0.0,
            side: board_model::Side::Top,
            models: Vec::new(),
            models_hidden: false,
            source_kind: String::new(),
            comment: String::new(),
            fitted: true,
            height: None,
        },
        false,
    ));
    for f in &mut parts[free].placed.footprint.fields {
        f.text.text.visible = false;
    }
    parts[free].placed.footprint.texts.clear();

    let mut ends = Ends::default();
    for item in &src.copper {
        match item {
            CopperItem::Track {
                layer,
                from,
                to,
                width,
                net,
            } => {
                let (a, b) = (pt(*from), pt(*to));
                if let Some(net) = net.as_deref().filter(|n| !n.is_empty()) {
                    ends.add(a, on(*layer), net);
                    ends.add(b, on(*layer), net);
                }
                board.tracks.push(Track {
                    id: Uuid::new_v4(),
                    a,
                    mid: None,
                    b,
                    width: mm(*width),
                    layer: on(*layer).layer(),
                    net: net.clone().unwrap_or_default(),
                    locked: false,
                });
            }
            CopperItem::TrackArc {
                layer,
                center,
                radius,
                start_deg,
                end_deg,
                width,
                net,
            } => {
                let sweep = (end_deg - start_deg).rem_euclid(360.0);
                let sweep = if sweep < 1e-9 { 360.0 } else { sweep };
                // A whole circle has no midpoint that tells it from a point: two halves.
                let halves = if sweep >= 360.0 - 1e-9 { 2 } else { 1 };
                for k in 0..halves {
                    let part = sweep / halves as f64;
                    let s = start_deg + part * k as f64;
                    let (a, b) = (
                        pt(polar(*center, *radius, s)),
                        pt(polar(*center, *radius, s + part)),
                    );
                    if let Some(net) = net.as_deref().filter(|n| !n.is_empty()) {
                        ends.add(a, on(*layer), net);
                        ends.add(b, on(*layer), net);
                    }
                    board.tracks.push(Track {
                        id: Uuid::new_v4(),
                        a,
                        mid: Some(pt(polar(*center, *radius, s + part / 2.0))),
                        b,
                        width: mm(*width),
                        layer: on(*layer).layer(),
                        net: net.clone().unwrap_or_default(),
                        locked: false,
                    });
                }
            }
            CopperItem::Via {
                at,
                diameter,
                drill,
                tented,
                layers,
                ..
            } => {
                let (from, to) = match layers {
                    Some((a, b)) => (on(*a).layer(), on(*b).layer()),
                    None => (Layer::TopCopper, Layer::BottomCopper),
                };
                let through = from == Layer::TopCopper && to == Layer::BottomCopper;
                board.vias.push(Via {
                    id: Uuid::new_v4(),
                    at: pt(*at),
                    diameter: mm(*diameter),
                    drill: mm(*drill),
                    kind: if through {
                        ViaKind::Through
                    } else {
                        ViaKind::Blind
                    },
                    from,
                    to,
                    net: String::new(),
                    locked: false,
                    tented: (tented[0].is_some() || tented[1].is_some())
                        .then(|| (tented[0].unwrap_or(false), tented[1].unwrap_or(false))),
                });
            }
            CopperItem::Pad {
                layer,
                at,
                shape,
                size_x,
                size_y,
                rotation_deg,
                hole,
                plated,
                owner: of,
                tented,
                ..
            } => {
                let g = &mut parts[of
                    .as_deref()
                    .and_then(|d| owner.get(d).copied())
                    .unwrap_or(free)];
                let shape = match *shape {
                    SourceShape::Round if (size_x - size_y).abs() < 1e-9 => PadShape::Circle,
                    SourceShape::Round | SourceShape::Oval => PadShape::Oval,
                    SourceShape::Rectangle => PadShape::Rect,
                    SourceShape::RoundedRectangle { radius_ratio } => PadShape::RoundRect {
                        ratio: radius_ratio,
                    },
                };
                g.pads += 1;
                let mut pad = new_pad(
                    &g.pads.to_string(),
                    shape,
                    g.local(pt(*at)),
                    Size::mm(*size_x, *size_y),
                    None,
                );
                pad.angle = g.local_angle(*rotation_deg);
                finish_pad(&mut pad, g, on(*layer), hole, *plated, *tented, &mut warn);
                g.placed.footprint.pads.push(pad);
            }
            CopperItem::PolygonPad {
                layer,
                at,
                shapes,
                hole,
                plated,
                owner: of,
                tented,
                ..
            } => {
                let g = &mut parts[of
                    .as_deref()
                    .and_then(|d| owner.get(d).copied())
                    .unwrap_or(free)];
                let center = g.local(pt(*at));
                let drawn: Vec<Shape> = shapes
                    .iter()
                    .map(|c| filled(ring(c).into_iter().map(|p| g.local(p) - center).collect()))
                    .collect();
                // The anchor is copper too: no wider than the hole it surrounds.
                let anchor = hole.as_ref().map_or(0.01, Hole::width);
                g.pads += 1;
                let mut pad = new_pad(
                    &g.pads.to_string(),
                    PadShape::Custom {
                        anchor_rect: false,
                        shapes: drawn,
                    },
                    center,
                    Size::mm(anchor, anchor),
                    None,
                );
                finish_pad(&mut pad, g, on(*layer), hole, *plated, *tented, &mut warn);
                g.placed.footprint.pads.push(pad);
            }
            CopperItem::Region {
                layer,
                contour,
                holes,
            } => {
                let l = on(*layer).layer();
                let outer = ring(contour);
                if outer.len() < 3 {
                    continue;
                }
                board.zones.push(Zone {
                    id: Uuid::new_v4(),
                    name: String::new(),
                    net: String::new(),
                    layers: LayerSet::of(&[l]),
                    priority: 0,
                    outline: vec![outer.clone()],
                    fill: ZoneFill::default(),
                    keepout: None,
                    locked: false,
                    filled: vec![(
                        l,
                        vec![Polygon {
                            outer,
                            holes: holes.iter().map(ring).filter(|r| r.len() > 2).collect(),
                        }],
                    )],
                });
            }
        }
    }

    let mut holes_left_out = 0;
    for g in &src.graphics {
        let (layer, of, drawn): (usize, &Option<String>, Vec<Shape>) = match g {
            Graphic::Line {
                layer,
                from,
                to,
                width,
                owner,
            } => (
                *layer,
                owner,
                vec![stroked(
                    Geom::Line {
                        a: pt(*from),
                        b: pt(*to),
                    },
                    *width,
                )],
            ),
            Graphic::Arc {
                layer,
                center,
                radius,
                start_deg,
                end_deg,
                width,
                owner,
            } => {
                let sweep = (end_deg - start_deg).rem_euclid(360.0);
                let sweep = if sweep < 1e-9 { 360.0 } else { sweep };
                (
                    *layer,
                    owner,
                    vec![stroked(
                        arc_geom(*center, *radius, *start_deg, sweep),
                        *width,
                    )],
                )
            }
            Graphic::Path {
                layer,
                contour,
                width,
                owner,
            } => (
                *layer,
                owner,
                contour
                    .segments
                    .iter()
                    .map(|s| stroked(segment_geom(s), *width))
                    .collect(),
            ),
            Graphic::Area {
                layer,
                contour,
                holes,
                owner,
            } => {
                holes_left_out += holes.len();
                (*layer, owner, vec![filled(ring(contour))])
            }
        };
        let l = on(layer).layer();
        match of.as_deref().and_then(|d| owner.get(d).copied()) {
            Some(i) => {
                let g = &mut parts[i];
                for s in drawn {
                    let shape = Shape {
                        geom: s.geom.map(|p| g.local(p)),
                        ..s
                    };
                    let layer = g.local_layer(l);
                    g.placed.footprint.shapes.push(FpShape {
                        id: Uuid::new_v4(),
                        shape,
                        layer,
                    });
                }
            }
            None => board
                .shapes
                .extend(drawn.into_iter().map(|shape| BoardShape {
                    id: Uuid::new_v4(),
                    shape,
                    layer: l,
                    locked: false,
                    net: String::new(),
                })),
        }
    }
    if holes_left_out > 0 {
        warn(format!(
            "{holes_left_out} holes in filled drawings were left out: the areas are drawn whole"
        ));
    }

    for t in &src.texts {
        let l = on(t.layer).layer();
        let style = TextStyle {
            size: Size::mm(t.height, t.height),
            mirrored: t.mirrored,
            h_align: match t.anchor.horizontal {
                HorizontalAnchor::Left => HAlign::Left,
                HorizontalAnchor::Center => HAlign::Center,
                HorizontalAnchor::Right => HAlign::Right,
            },
            v_align: match t.anchor.vertical {
                VerticalAnchor::Top => VAlign::Top,
                VerticalAnchor::Center => VAlign::Center,
                _ => VAlign::Bottom,
            },
            ..Default::default()
        };
        // A component's designator text is its reference field, placed where the text is.
        if let Some(g) = t.component.and_then(|i| parts.get_mut(i))
            && t.content == g.placed.reference()
        {
            let (at, angle, layer) = (
                g.local(pt(t.at)),
                g.local_angle(t.rotation_deg),
                g.local_layer(l),
            );
            if let Some(f) = g.placed.footprint.field_mut(fields::REFERENCE) {
                f.text.layer = layer;
                f.text.keep_upright = false;
                f.text.text = Text {
                    text: t.content.clone(),
                    at,
                    angle,
                    style,
                    visible: true,
                };
            }
            continue;
        }
        board.texts.push(BoardText {
            id: Uuid::new_v4(),
            text: Text {
                text: t.content.clone(),
                at: pt(t.at),
                angle: normalize_deg(t.rotation_deg),
                style,
                visible: true,
            },
            layer: l,
            locked: false,
            knockout: t.knockout,
        });
    }

    // Models: a file the board holds, a file it only names, or a box for an extruded body.
    let mut models: Vec<EmbeddedModel> = Vec::new();
    for (g, p) in parts.iter_mut().zip(&src.components) {
        for m in &p.models {
            let mut model = Model3d::file(&m.name);
            model.offset = m.offset;
            model.rotation = m.rotation_deg;
            model.scale = m.scale;
            model.visible = !p.models_hidden;
            model.opacity = m.opacity.unwrap_or(1.0);
            match &m.source {
                ModelSource::Embedded { id } => {
                    model.source = id.clone();
                    if !models.iter().any(|e| &e.id == id)
                        && let Some(e) = outcome.models.iter().find(|e| &e.id == id)
                    {
                        models.push(EmbeddedModel {
                            id: e.id.clone(),
                            name: e.name.clone(),
                            step: e.step.clone(),
                        });
                    }
                }
                ModelSource::External { file, .. } => {
                    model.source = file.clone();
                    warn(format!(
                        "the board names the model {file} but doesn't hold it"
                    ));
                }
                ModelSource::Extruded {
                    outline,
                    standoff,
                    height,
                } => {
                    let r = ring(outline);
                    let (xs, ys) = (r.iter().map(|p| p.x), r.iter().map(|p| p.y));
                    let (Some(x0), Some(x1), Some(y0), Some(y1)) =
                        (xs.clone().min(), xs.max(), ys.clone().min(), ys.max())
                    else {
                        continue;
                    };
                    let nm = cadrs_eda::units::to_mm;
                    let color = m
                        .color
                        .map_or(cadrs_eda::model3d::colors::PLASTIC, |c| [c.r, c.g, c.b]);
                    let mut body = cadrs_eda::model3d::Body::default();
                    body.cuboid(
                        [nm(x0), nm(y0), *standoff],
                        [nm(x1), nm(y1), *height],
                        color,
                    );
                    model.body = Some(body);
                }
                ModelSource::Sphere { .. } => continue,
            }
            g.placed.footprint.models.push(model);
        }
    }

    // Nets: the tracks', and through them the vias' and pads'.
    for via in &mut board.vias {
        let r = via.diameter / 2;
        let at = via.at;
        if let Some(net) = ends.at(at, r, None, |p| p.dist(at) <= r as f64) {
            via.net = net.into();
        }
    }
    for g in &mut parts {
        let placement = g.placed.placement;
        for pad in &mut g.placed.footprint.pads {
            let at = placement.apply(pad.at);
            let turn = placement.apply_angle(pad.angle);
            let (hx, hy) = (pad.size.w / 2, pad.size.h / 2);
            let reach = hx.max(hy);
            let layers = placement.layers(pad.layers).copper();
            let inside = |p: Pt| {
                let q = (p - at).rotated(-turn);
                q.x.abs() <= hx && q.y.abs() <= hy
            };
            if let Some(net) = ends.at(at, reach, Some(layers), inside) {
                pad.net = Some(net.into());
            }
        }
    }
    board.nets = ends.nets.clone();
    board.nets.sort();

    board.footprints = parts
        .into_iter()
        .enumerate()
        .filter(|(i, g)| *i != free || !g.placed.footprint.pads.is_empty())
        .map(|(_, mut g)| {
            let through = g.placed.footprint.pads.iter().any(|p| p.drill.is_some());
            if through {
                g.placed.footprint.attrs.mount = MountKind::ThroughHole;
            }
            g.placed
        })
        .collect();

    let mut design = Design::new();
    design.board = board;
    Imported {
        name: if src.name.is_empty() {
            name.into()
        } else {
            src.name.clone()
        },
        design,
        warnings,
        models,
    }
}

/// The hole, kind and layers of a pad made by [`new_pad`] without a drill.
fn finish_pad(
    pad: &mut Pad,
    g: &Gathered,
    on: On,
    hole: &Option<Hole>,
    plated: bool,
    tented: [Option<bool>; 2],
    warn: &mut impl FnMut(String),
) {
    if let Some(h) = hole {
        let (d, lost) = drill(h);
        pad.drill = Some(d);
        if let Some(lost) = lost {
            warn(lost.into());
        }
    }
    pad.kind = match (hole.is_some(), plated) {
        (false, _) => PadKind::Smd,
        (true, true) => PadKind::ThroughHole,
        (true, false) => PadKind::NonPlated,
    };
    pad.layers = g.local_layers(pad_layers(on, hole.is_some(), tented));
}
