//! Other CAD programs' files imported with their design history: cadmpeg
//! ([`cadrs_cadmpeg`]) reads a file's design into its neutral CADIR v11 document, and this crate
//! turns the records it holds into cadrs features, through the command layer, as a person would
//! draw them.
//!
//! - **What it reads.** The CADIR document's wire form (JSON, as `cadmpeg dump` writes it): its
//!   `design` arenas (the timeline container's features in order, their sketches, sketch
//!   entities and parameters). It is cadmpeg's versioned exchange format, so cadmpeg's internal
//!   types can change without this crate following.
//! - **What it builds.** Planar sketches (lines, arcs, circles, ellipses, points, cubic
//!   Béziers), datum planes, extrudes, revolves and the holes that own their sketches
//!   (CATIA's); every other feature is listed in the [`Report`] as not imported yet, with the
//!   kind cadmpeg gave it.
//! - **Checked against the saved body.** The file's geometry (cadmpeg's STEP) is imported into a
//!   Part Studio of its own, and the history's result compared with it ([`Shape`]).
//! - **Coordinates.** CADIR keeps the source's axes. SolidWorks, Fusion and Inventor model +Y
//!   up, cadrs +Z up: their `(x, y, z)` is cadrs's `(x, −z, y)`, which puts their Front, Top
//!   and Right planes on cadrs's (as the SolidWorks import does). CATIA and FreeCAD model +Z
//!   up, as cadrs does.

mod fcstd;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use cadrs_core::command::{Command, CommandError, History};
use cadrs_core::commands::{
    AddElement, AddFeature, AddSketch, EditSketch, NewElementKind, RenameFeature,
};
use cadrs_core::document::{
    AxisRef, BooleanOp, Document, EndCondition, EndType, ExtrudeFeature, FeatureKind, Offset,
    RevolveFeature, RevolveType,
};
use cadrs_core::ids::{ElementId, FeatureId};
use cadrs_core::import::AddImport;
use cadrs_core::parts::Part;
use cadrs_core::plane::{PlaneFeature, PlaneType};
use cadrs_sketch::{CurveId, PlaneFrame, PlaneRef, Sketch, SketchOp, Vec2, Vec3};
use serde_json::Value;

/// A document being built: its commands go through the undo layer, as a person's would.
pub struct Studio {
    pub doc: Document,
    history: History,
}

impl Studio {
    pub fn new(doc: Document) -> Self {
        Self {
            doc,
            history: History::new(1),
        }
    }

    pub fn run(&mut self, c: &dyn Command) -> Result<(), CommandError> {
        self.history.execute(&mut self.doc, c)
    }

    /// Takes the last command back; whether there was one.
    pub fn undo(&mut self) -> bool {
        self.history.undo(&mut self.doc).is_some()
    }

    /// `element`'s features rebuilt, as the Part Studio shows them.
    pub fn build(&self, element: ElementId) -> Option<Arc<cadrs_core::rebuild::Build>> {
        let el = self.doc.element(element)?;
        // What the Part Studio shows: above its rollback bar, not suppressed (by a
        // configuration too), after its configuration's values.
        Some(cadrs_core::rebuild::build(&el.active_features()))
    }

    /// The parts `element`'s features build, as a rebuild makes them.
    pub fn parts(&self, element: ElementId) -> Vec<Part> {
        self.build(element)
            .map(|b| b.parts.clone())
            .unwrap_or_default()
    }

    /// Feature `id`'s rebuild error in `element`, if it has one.
    pub fn error(&self, element: ElementId, id: FeatureId) -> Option<String> {
        self.build(element)?
            .errors
            .iter()
            .find(|(f, _)| *f == id)
            .map(|(_, e)| e.to_string())
    }
}

/// A body's volume, faces and extent: what a history's result is compared by with the saved
/// body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// The solids' volume (mm³), or (`sheet`) the sheets' area (mm²).
    pub volume: f64,
    /// No solid, only sheets: `volume` is their area.
    pub sheet: bool,
    /// The mesh's area (mm²): what a sheet and a closed shell are compared by.
    pub area: f64,
    /// The solids' faces, together.
    pub faces: usize,
    /// min x, y, z, max x, y, z (mm).
    pub bbox: [f64; 6],
}

impl Shape {
    pub fn of(parts: &[Part]) -> Option<Self> {
        let solids: Vec<&Part> = parts
            .iter()
            .filter(|p| p.kind == cadrs_core::parts::PartKind::Solid && p.solid.volume() > 0.0)
            .collect();
        if solids.is_empty() {
            return Self::of_sheets(parts);
        }
        let volume = solids
            .iter()
            .map(|p| {
                // (the exact volume, unless its integration gave none: then the mesh's)
                p.mass
                    .as_ref()
                    .map(|m| m.volume)
                    .filter(|&v| v > 0.0)
                    .unwrap_or_else(|| p.solid.volume())
            })
            .sum();
        let mut bbox = [
            f64::INFINITY,
            f64::INFINITY,
            f64::INFINITY,
            -f64::INFINITY,
            -f64::INFINITY,
            -f64::INFINITY,
        ];
        for p in &solids {
            let Some((lo, hi)) = p.solid.bounds() else {
                continue;
            };
            for k in 0..3 {
                bbox[k] = bbox[k].min(lo[k]);
                bbox[k + 3] = bbox[k + 3].max(hi[k]);
            }
        }
        let faces = solids.iter().map(|p| p.solid.faces.len()).sum();
        let area = Self::of_sheets(parts).map_or(0.0, |s| s.area);
        Some(Self {
            volume,
            sheet: false,
            area,
            faces,
            bbox,
        })
    }

    /// Sheets alone (no solid): their mesh's area, faces and extent.
    fn of_sheets(parts: &[Part]) -> Option<Self> {
        let tris = triangles(parts);
        if tris.is_empty() {
            return None;
        }
        let area = tris
            .iter()
            .map(|[a, b, c]| {
                let n = cross(sub(*b, *a), sub(*c, *a));
                0.5 * dot(n, n).sqrt()
            })
            .sum();
        let mut bbox = [
            f64::INFINITY,
            f64::INFINITY,
            f64::INFINITY,
            -f64::INFINITY,
            -f64::INFINITY,
            -f64::INFINITY,
        ];
        for t in &tris {
            for p in t {
                for k in 0..3 {
                    bbox[k] = bbox[k].min(p[k]);
                    bbox[k + 3] = bbox[k + 3].max(p[k]);
                }
            }
        }
        Some(Self {
            volume: area,
            sheet: true,
            area,
            faces: parts.iter().map(|p| p.solid.faces.len()).sum(),
            bbox,
        })
    }

    fn dv_db(&self, other: &Shape) -> (f64, f64) {
        // (a sheet against anything: by area)
        let (a, b) = if self.sheet || other.sheet {
            (self.area, other.area)
        } else {
            (self.volume, other.volume)
        };
        let dv = (a - b).abs() / a.abs().max(1e-9);
        let db = self
            .bbox
            .iter()
            .zip(&other.bbox)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        (dv, db)
    }

    /// Whether `other` is the same shape: as many faces, volume within 0.1 % and extent within
    /// 0.05 mm (the display mesh the extent comes from sags on curved faces).
    pub fn matches(&self, other: &Shape) -> bool {
        let (dv, db) = self.dv_db(other);
        dv < 1e-3 && db < 0.05 && self.faces == other.faces
    }

    /// Whether `other` is the same shape with its faces split otherwise: the same extent and the
    /// volume within a millionth (a feature left out, however small, changes it more).
    pub fn same_but_faces(&self, other: &Shape) -> bool {
        let (dv, db) = self.dv_db(other);
        dv < 1e-6 && db < 0.05
    }

    /// Whether `other` is the same design built another way: the same extent, and as many faces
    /// with the volume within 0.5 %, or the volume within a millionth whatever the faces.
    pub fn close(&self, other: &Shape) -> bool {
        let (dv, db) = self.dv_db(other);
        db < 0.05 && ((dv < 5e-3 && self.faces == other.faces) || dv < 1e-6)
    }
}

/// What became of one of the file's features.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    /// Built as a cadrs feature.
    Built,
    /// Built, with something of it left out (said why).
    Partial(String),
    /// Not imported (said why: the kind cadmpeg gave it, or what's missing).
    Skipped(String),
}

/// One of the file's features and what became of it.
#[derive(Debug, Clone)]
pub struct Row {
    pub name: String,
    /// The CADIR operation's kind ("sketch", "extrude", "unresolved", …), or the format's
    /// own name for it ([`Native::kind`]).
    pub kind: String,
    pub outcome: Outcome,
}

/// How an import went.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub file_name: String,
    /// cadmpeg's name for the format ("sldprt", "f3d", …).
    pub format: String,
    pub rows: Vec<Row>,
    /// The saved body (cadmpeg's geometry).
    pub exact: Option<Shape>,
    /// What the history builds.
    pub replayed: Option<Shape>,
    pub notes: Vec<String>,
}

impl Report {
    /// Whether the history builds the saved body.
    pub fn matches(&self) -> bool {
        matches!((self.exact, self.replayed), (Some(a), Some(b)) if a.matches(&b) || a.same_but_faces(&b))
    }

    pub fn count(&self, f: impl Fn(&Outcome) -> bool) -> usize {
        self.rows.iter().filter(|r| f(&r.outcome)).count()
    }

    /// The report as text, for a console.
    pub fn text(&self) -> String {
        let mut s = format!("{} ({})\n", self.file_name, self.format);
        for r in &self.rows {
            let o = match &r.outcome {
                Outcome::Built => "built".to_string(),
                Outcome::Partial(w) => format!("partly: {w}"),
                Outcome::Skipped(w) => format!("not imported: {w}"),
            };
            s += &format!("  {:<28} {:<12} {o}\n", r.name, r.kind);
        }
        for n in &self.notes {
            s += &format!("  note: {n}\n");
        }
        let shape = |x: &Option<Shape>| match x {
            Some(x) if x.sheet => format!("sheets of {:.3} mm², {} faces", x.volume, x.faces),
            Some(x) => format!("{:.3} mm³, {} faces", x.volume, x.faces),
            None => "none".into(),
        };
        s += &format!(
            "  {} of {} features built ({} partly); saved body {}; history {}; {}\n",
            self.count(|o| matches!(o, Outcome::Built)),
            self.rows.len(),
            self.count(|o| matches!(o, Outcome::Partial(_))),
            shape(&self.exact),
            shape(&self.replayed),
            if self.matches() {
                "the history builds the part"
            } else if self.exact.is_none() && self.replayed.is_none() {
                "no body saved or built"
            } else {
                "the history does not build the part"
            }
        );
        s
    }
}

/// An imported document: a Part Studio with the saved body, and one with the history.
pub struct Imported {
    pub doc: Document,
    pub report: Report,
}

/// Whether a format models +Y up.
pub fn y_up(format: &str) -> bool {
    matches!(
        format,
        "sldprt" | "f3d" | "inventor" | "solidedge" | "alibre"
    )
}

/// A format's own reading of the records cadmpeg leaves untyped (CADIR's native layer), built
/// through the [`Builder`]: `cadrs_fusion` is Fusion's.
pub trait Native<'a> {
    /// Why feature `f` is not in the saved state (after Fusion's timeline marker), if it isn't.
    fn left_out(&self, _f: &Value) -> Option<String> {
        None
    }

    /// Before the features: what the whole history uses (Fusion's user parameters as
    /// variables).
    fn begin(&mut self, _b: &mut Builder<'a>, _report: &mut Report) {}

    /// The format's own name for feature `f`'s kind (Fusion's "Extrude", "C-Pattern"), for
    /// the report; `None` keeps CADIR's.
    fn kind(&self, _f: &Value) -> Option<String> {
        None
    }

    /// Builds feature `f` (CADIR operation `op` of `kind`); `None` leaves it to CADIR's own
    /// reading.
    fn feature(
        &mut self,
        b: &mut Builder<'a>,
        f: &Value,
        name: &str,
        kind: &str,
        op: &Value,
    ) -> Option<Result<Outcome, String>>;
}

/// Imports the file `bytes` (named `file_name`) with its design history, as CADIR types it.
pub fn import(file_name: &str, bytes: &[u8]) -> Result<Imported, String> {
    import_with(file_name, bytes, |_| None)
}

/// The file's CADIR v11 document (JSON), as cadmpeg reads it.
pub fn cadir(file_name: &str, bytes: &[u8]) -> Result<Vec<u8>, String> {
    Ok(cadrs_cadmpeg::to_design(file_name, bytes)?.cadir)
}

/// [`import`], with `native` (made from the CADIR document) reading the format's own records.
pub fn import_with(
    file_name: &str,
    bytes: &[u8],
    native: impl for<'a> FnOnce(&'a Value) -> Option<Box<dyn Native<'a> + 'a>>,
) -> Result<Imported, String> {
    let d = cadrs_cadmpeg::to_design(file_name, bytes)?;
    let ir: Value =
        serde_json::from_slice(&d.cadir).map_err(|e| format!("{file_name}: CADIR: {e}"))?;
    let stem = stem_of(file_name);
    let mut s = Studio::new(Document::empty(stem.clone()));
    let mut report = Report {
        file_name: file_name.to_string(),
        format: d.format.clone(),
        ..Default::default()
    };
    let up = y_up(&d.format);
    let mut saved_tris: Vec<[Vec3; 3]> = Vec::new();

    // The saved body, in a Part Studio of its own.
    if !d.step.is_empty() {
        let el = ElementId::new();
        run(
            &mut s,
            &AddElement {
                id: el,
                kind: NewElementKind::PartStudio,
                name: Some(stem.clone()),
                after: None,
            },
        )?;
        let id = FeatureId::new();
        run(
            &mut s,
            &AddImport {
                element: el,
                feature: id,
                file_name: format!("{stem}.step"),
                bytes: Arc::new(d.step.clone()),
                y_axis_up: up,
                units: None,
            },
        )?;
        run(
            &mut s,
            &RenameFeature {
                element: el,
                feature: id,
                name: "Saved body".into(),
            },
        )?;
        report.exact = Shape::of(&s.parts(el));
        saved_tris = triangles(&s.parts(el));
        if let Some(e) = s.error(el, id) {
            report.notes.push(format!("the saved body: {e}"));
        }
    }

    // The history.
    let el = ElementId::new();
    run(
        &mut s,
        &AddElement {
            id: el,
            kind: NewElementKind::PartStudio,
            name: Some(format!("{stem} (history)")),
            after: None,
        },
    )?;
    let mut b = Builder::new(&mut s, el, &ir, up);
    b.saved_step = &d.step;
    b.saved_tris = saved_tris;
    b.exact = report.exact;
    b.archive = bytes;
    b.format = native(&ir);
    b.run(&mut report);
    drop(b);
    report.replayed = Shape::of(&s.parts(el));
    Ok(Imported { doc: s.doc, report })
}

pub fn run(s: &mut Studio, c: &dyn Command) -> Result<(), String> {
    s.run(c).map_err(|e| e.to_string())
}

/// A file name without its folders and extension.
pub fn stem_of(file_name: &str) -> String {
    let leaf = file_name.rsplit(['/', '\\']).next().unwrap_or(file_name);
    std::path::Path::new(leaf)
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("Imported part")
        .to_string()
}

// Geometry ---------------------------------------------------------------------------------

pub fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn add_scaled(a: Vec3, b: Vec3, k: f64) -> Vec3 {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

/// A sketch's frame in cadrs's model space: its origin and in-plane axes.
#[derive(Debug, Clone, Copy)]
pub struct Frame {
    pub origin: Vec3,
    pub x: Vec3,
    pub y: Vec3,
}

impl Frame {
    pub fn normal(&self) -> Vec3 {
        cross(self.x, self.y)
    }
    pub fn world(&self, u: f64, v: f64) -> Vec3 {
        add_scaled(add_scaled(self.origin, self.x, u), self.y, v)
    }
}

/// The point at `u` of a B-spline of any degree (`knots` of length `pts.len() + deg + 1`),
/// rational with `weights` (one per point; none: polynomial). De Boor's algorithm on the
/// points times their weights.
fn nurbs_point(deg: usize, knots: &[f64], pts: &[Vec2], weights: &[f64], u: f64) -> Vec2 {
    let n = pts.len();
    let k = (deg..n)
        .rev()
        .find(|&k| knots[k] <= u)
        .unwrap_or(deg)
        .min(n - 1);
    let w = |i: usize| weights.get(i).copied().unwrap_or(1.0);
    let mut d: Vec<[f64; 3]> = (k - deg..=k)
        .map(|i| [pts[i].x * w(i), pts[i].y * w(i), w(i)])
        .collect();
    for r in 1..=deg {
        for j in (r..=deg).rev() {
            let i = k - deg + j;
            let span = knots[i + deg + 1 - r] - knots[i];
            let al = if span.abs() < 1e-300 {
                0.0
            } else {
                (u - knots[i]) / span
            };
            for c in 0..3 {
                d[j][c] = (1.0 - al) * d[j - 1][c] + al * d[j][c];
            }
        }
    }
    Vec2::new(d[deg][0] / d[deg][2], d[deg][1] / d[deg][2])
}

/// Points along a B-spline of any degree, rational or not ([`nurbs_point`]'s arguments), for a
/// sketch spline through them: `per_span` to each stretch between two knots (fewer for a curve
/// of many stretches), its ends included, none closer to the one before than a thousandth of
/// the curve's length. cadrs has no sketch curve for a spline over degree 3
/// or with weights, and one spline through close points is one curve where the exact Bézier
/// pieces ([`bezier_pieces`]) are one curve each. `None` for a spline that is not well formed.
pub fn nurbs_samples(
    deg: usize,
    knots: &[f64],
    pts: &[Vec2],
    weights: &[f64],
    per_span: usize,
) -> Option<Vec<Vec2>> {
    let n = pts.len();
    if deg == 0 || n <= deg || knots.len() != n + deg + 1 {
        return None;
    }
    if knots.windows(2).any(|w| w[1] < w[0]) || (!weights.is_empty() && weights.len() != n) {
        return None;
    }
    if weights.iter().any(|w| *w <= 0.0) {
        return None;
    }
    let (a, b) = (knots[deg], knots[n]);
    if b <= a {
        return None;
    }
    let eps = 1e-12 * (b - a);
    let mut breaks: Vec<f64> = Vec::new();
    for &u in &knots[deg..=n] {
        if breaks.last().is_none_or(|&l| u - l > eps) {
            breaks.push(u);
        }
    }
    let per_span = per_span.min(400 / (breaks.len() - 1).max(1)).max(2);
    let mut out = Vec::with_capacity((breaks.len() - 1) * per_span + 1);
    for w in breaks.windows(2) {
        for i in 0..per_span {
            let u = w[0] + (w[1] - w[0]) * i as f64 / per_span as f64;
            out.push(nurbs_point(deg, knots, pts, weights, u));
        }
    }
    out.push(nurbs_point(deg, knots, pts, weights, b));
    // Stretches between knots a hair apart (an offset curve's) give points closer than a
    // sketch tells apart: one of each such cluster, the ends kept.
    let length: f64 = out.windows(2).map(|w| w[0].distance(w[1])).sum();
    let gap = 1e-3 * length;
    let last = out.len() - 1;
    let mut kept: Vec<Vec2> = Vec::with_capacity(out.len());
    for (i, p) in out.iter().enumerate() {
        let far = kept.last().is_none_or(|q| q.distance(*p) >= gap);
        if i == last {
            // (the end stands in for a point just before it)
            if !far && kept.len() > 1 {
                kept.pop();
            }
            kept.push(*p);
        } else if far {
            kept.push(*p);
        }
    }
    Some(kept)
}

/// A polynomial B-spline (degree 1 to 3, `knots` of length `pts.len() + deg + 1`, clamped or
/// not, a periodic one written out) as cubic Bézier pieces: each knot in its domain inserted up
/// to the degree (Boehm), each span then a Bézier, raised to cubic.
pub fn bezier_pieces(deg: usize, knots: &[f64], pts: &[Vec2]) -> Option<Vec<[Vec2; 4]>> {
    let n = pts.len();
    if !(1..=3).contains(&deg) || n <= deg || knots.len() != n + deg + 1 {
        return None;
    }
    if knots.windows(2).any(|w| w[1] < w[0]) {
        return None;
    }
    let (a, b) = (knots[deg], knots[n]);
    let eps = 1e-12 * (b - a).abs().max(1.0);
    let mut t = knots.to_vec();
    let mut c = pts.to_vec();
    let mut distinct: Vec<f64> = Vec::new();
    for &u in &knots[deg..=n] {
        if distinct.last().is_none_or(|&l| (u - l).abs() > eps) {
            distinct.push(u);
        }
    }
    for &u in &distinct {
        let m = t.iter().filter(|&&x| (x - u).abs() <= eps).count();
        for _ in m..deg {
            // the span holding u: t[k] <= u < t[k+1]
            // (at the domain's end, the span before it: t[k] < u <= t[k+1])
            let last = c.len() - 1;
            let k = (0..t.len() - 1)
                .rev()
                .find(|&k| k <= last && t[k] <= u + eps && u + eps < t[k + 1])
                .or_else(|| {
                    (0..t.len() - 1)
                        .rev()
                        .find(|&k| k <= last && t[k] < u - eps && u <= t[k + 1] + eps)
                })?;
            if k < deg {
                return None;
            }
            let mut q = Vec::with_capacity(deg);
            for i in k + 1 - deg..=k {
                let d = t[i + deg] - t[i];
                let al = if d.abs() < eps { 0.0 } else { (u - t[i]) / d };
                q.push(Vec2::new(
                    (1.0 - al) * c[i - 1].x + al * c[i].x,
                    (1.0 - al) * c[i - 1].y + al * c[i].y,
                ));
            }
            let mut nc = c[..=k - deg].to_vec();
            nc.extend(q);
            nc.extend_from_slice(&c[k..]);
            c = nc;
            t.insert(k + 1, u);
        }
    }
    let lerp = |p: Vec2, q: Vec2, s: f64| Vec2::new(p.x + (q.x - p.x) * s, p.y + (q.y - p.y) * s);
    let mut out = Vec::new();
    for j in deg..t.len() - deg - 1 {
        if t[j] + eps < a || t[j + 1] > b + eps || t[j + 1] - t[j] <= eps {
            continue;
        }
        let s = &c[j - deg..=j];
        out.push(match deg {
            1 => [
                s[0],
                lerp(s[0], s[1], 1.0 / 3.0),
                lerp(s[0], s[1], 2.0 / 3.0),
                s[1],
            ],
            2 => [
                s[0],
                lerp(s[0], s[1], 2.0 / 3.0),
                lerp(s[2], s[1], 2.0 / 3.0),
                s[2],
            ],
            _ => [s[0], s[1], s[2], s[3]],
        });
    }
    Some(out)
}

/// The triangles of `parts`' meshes.
pub fn triangles(parts: &[Part]) -> Vec<[Vec3; 3]> {
    parts
        .iter()
        .flat_map(|p| {
            let s = &p.solid;
            s.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| {
                    [
                        s.positions[t[0] as usize],
                        s.positions[t[1] as usize],
                        s.positions[t[2] as usize],
                    ]
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

pub fn point_triangle_distance(p: Vec3, t: &[Vec3; 3]) -> f64 {
    let [a, b, c] = *t;
    let (ab, ac, ap) = (sub(b, a), sub(c, a), sub(p, a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    let closest = |q: Vec3| norm3(sub(p, q));
    if d1 <= 0.0 && d2 <= 0.0 {
        return closest(a);
    }
    let bp = sub(p, b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return closest(b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return closest(add(a, scale3(ab, v)));
    }
    let cp = sub(p, c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return closest(c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return closest(add(a, scale3(ac, w)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return closest(add(b, scale3(sub(c, b), w)));
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    closest(add(a, add(scale3(ab, v), scale3(ac, w))))
}

pub fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn scale3(a: Vec3, k: f64) -> Vec3 {
    [a[0] * k, a[1] * k, a[2] * k]
}

pub fn norm3(a: Vec3) -> f64 {
    dot(a, a).sqrt()
}

pub fn fmt_num(x: f64) -> String {
    let r = (x * 1e9).round() / 1e9;
    let s = format!("{r}");
    if s == "-0" { "0".into() } else { s }
}

/// A rigid placement in CADIR's space: the rows of its rotation and its translation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rigid {
    pub r: [[f64; 3]; 3],
    pub t: Vec3,
}

impl Rigid {
    pub const IDENTITY: Rigid = Rigid {
        r: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        t: [0.0; 3],
    };

    /// A CADIR transform: three rows of rotation and translation.
    pub fn read(t: &Value) -> Option<Rigid> {
        let rows: Vec<Vec<f64>> = t
            .as_array()?
            .iter()
            .map(|r| {
                r.as_array()
                    .map(|r| r.iter().filter_map(|x| x.as_f64()).collect())
                    .unwrap_or_default()
            })
            .collect();
        if rows.len() != 3 || rows.iter().any(|r| r.len() != 4) {
            return None;
        }
        Some(Rigid {
            r: std::array::from_fn(|i| std::array::from_fn(|j| rows[i][j])),
            t: std::array::from_fn(|i| rows[i][3]),
        })
    }

    /// `inner` applied first, then this.
    pub fn then(&self, inner: &Rigid) -> Rigid {
        let apply = |v: Vec3| -> Vec3 { std::array::from_fn(|i| dot(self.r[i], v)) };
        Rigid {
            r: std::array::from_fn(|i| {
                std::array::from_fn(|j| (0..3).map(|k| self.r[i][k] * inner.r[k][j]).sum())
            }),
            t: add(apply(inner.t), self.t),
        }
    }

    /// In cadrs's model space (`up`: CADIR's Y is up; `scale` mm per CADIR length): the turns
    /// about X, then Y, then Z (degrees, counter-clockwise from each axis's tip) and the move
    /// after them.
    pub fn in_model(&self, up: bool, scale: f64) -> ([f64; 3], Vec3) {
        // (CADIR's axes as the model's: x, -z, y)
        let s: [[f64; 3]; 3] = if up {
            [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]]
        } else {
            Rigid::IDENTITY.r
        };
        let m: [[f64; 3]; 3] = std::array::from_fn(|i| {
            std::array::from_fn(|j| {
                (0..3)
                    .flat_map(|a| (0..3).map(move |b| (a, b)))
                    .map(|(a, b)| s[i][a] * self.r[a][b] * s[j][b])
                    .sum()
            })
        });
        let t: Vec3 = std::array::from_fn(|i| dot(s[i], self.t) * scale);
        // m = Rz(c) Ry(b) Rx(a)
        let b = (-m[2][0]).clamp(-1.0, 1.0).asin();
        let (a, c) = if m[2][0].abs() < 1.0 - 1e-12 {
            (m[2][1].atan2(m[2][2]), m[1][0].atan2(m[0][0]))
        } else {
            // (looking along Y: the turn about X taken up by the one about Z)
            (0.0, (-m[0][1]).atan2(m[1][1]))
        };
        ([a.to_degrees(), b.to_degrees(), c.to_degrees()], t)
    }
}

// The builder ------------------------------------------------------------------------------

/// A sketch drawn in cadrs: its feature, plane, frame and each CADIR entity's curve.
pub struct Drawn {
    pub feature: FeatureId,
    pub curves: HashMap<String, CurveId>,
    /// Its cadrs plane faces against the file's (a default plane of cadrs's own).
    pub mirrored: bool,
}

pub struct Builder<'a> {
    pub s: &'a mut Studio,
    pub el: ElementId,
    pub up: bool,
    /// mm per CADIR length unit.
    pub scale: f64,
    pub features: Vec<&'a Value>,
    pub sketches: HashMap<&'a str, &'a Value>,
    /// Each sketch's entities.
    pub entities: HashMap<&'a str, Vec<&'a Value>>,
    /// Each parameter's value (in CADIR units: lengths in its length unit, angles in radians).
    pub params: HashMap<&'a str, f64>,
    pub drawn: HashMap<String, Drawn>,
    /// Each built CADIR feature's cadrs feature.
    pub built: HashMap<String, FeatureId>,
    /// FreeCAD's objects (CADIR's native layer), by id.
    pub native: HashMap<&'a str, fcstd::NativeObject<'a>>,
    /// Each native sketch object's CADIR sketch.
    pub native_sketches: HashMap<&'a str, &'a str>,
    /// The format's own reading of what cadmpeg leaves untyped.
    pub format: Option<Box<dyn Native<'a> + 'a>>,
    /// The cadrs features added, in order.
    pub order: Vec<FeatureId>,
    /// The saved body (STEP), for a stored shape that is the part's only body.
    pub saved_step: &'a [u8],
    /// The CADIR document.
    pub ir: &'a Value,
    /// The saved body's shape, to choose among readings of what the records don't settle.
    pub exact: Option<Shape>,
    /// The file itself (a FreeCAD archive's stored shapes are read from it).
    pub archive: &'a [u8],
    /// The bodies tessellated into meshes (none in cadrs, nor in the saved body) until a
    /// conversion makes them solids.
    pub meshed: Vec<cadrs_core::ids::PartId>,
    /// The saved body's triangles, to find the edges a feature rounded off it.
    pub saved_tris: Vec<[Vec3; 3]>,
    /// Each cadrs feature's component (CADIR's `component` of the feature it was built for).
    pub component_of: HashMap<FeatureId, String>,
}

pub fn s<'v>(v: &'v Value, path: &[&str]) -> Option<&'v Value> {
    let mut v = v;
    for k in path {
        v = v.get(*k)?;
    }
    Some(v)
}
pub fn st<'v>(v: &'v Value, path: &[&str]) -> Option<&'v str> {
    s(v, path)?.as_str()
}
pub fn num(v: &Value, path: &[&str]) -> Option<f64> {
    s(v, path)?.as_f64()
}
pub fn arr<'v>(v: &'v Value, path: &[&str]) -> &'v [Value] {
    s(v, path)
        .and_then(|x| x.as_array())
        .map_or(&[], |a| a.as_slice())
}

impl<'a> Builder<'a> {
    pub fn new(s: &'a mut Studio, el: ElementId, ir: &'a Value, up: bool) -> Self {
        let scale = match st(ir, &["units", "length"]) {
            Some("meter") => 1000.0,
            Some("centimeter") => 10.0,
            Some("inch") => 25.4,
            Some("foot") => 304.8,
            _ => 1.0,
        };
        let design = s_or_null(ir, "design");
        let mut by_feature = HashMap::new();
        for f in arr(design, &["features"]) {
            if let Some(id) = st(f, &["id"]) {
                by_feature.insert(id, f);
            }
        }
        let mut sketches = HashMap::new();
        for k in arr(design, &["sketches"]) {
            if let Some(id) = st(k, &["id"]) {
                sketches.insert(id, k);
            }
        }
        let mut entities: HashMap<&str, Vec<&Value>> = HashMap::new();
        for e in arr(design, &["sketch_entities"]) {
            if let Some(k) = st(e, &["sketch"]) {
                entities.entry(k).or_default().push(e);
            }
        }
        let mut params = HashMap::new();
        for p in arr(design, &["parameters"]) {
            if let (Some(id), Some(v)) = (st(p, &["id"]), num(p, &["value", "value"])) {
                params.insert(id, v);
            }
        }
        // The history's order: the ordered containers' members, depth first; then the features
        // no container lists, in the arena's order.
        let containers: HashMap<&str, &Value> = arr(design, &["containers"])
            .iter()
            .filter_map(|c| Some((st(c, &["value", "id"])?, c)))
            .collect();
        let mut order: Vec<&str> = Vec::new();
        fn walk<'v>(
            c: &'v Value,
            containers: &HashMap<&str, &'v Value>,
            out: &mut Vec<&'v str>,
            depth: usize,
        ) {
            if depth > 64 {
                return;
            }
            for m in arr(c, &["value", "members"]) {
                match (st(m, &["kind"]), st(m, &["value"])) {
                    (Some("feature"), Some(id)) => out.push(id),
                    (Some("container"), Some(id)) => {
                        if let Some(c) = containers.get(id) {
                            walk(c, containers, out, depth + 1);
                        }
                    }
                    _ => {}
                }
            }
        }
        let roots: Vec<&str> = arr(design, &["scopes"])
            .iter()
            .flat_map(|sc| arr(sc, &["roots"]).iter().filter_map(|r| r.as_str()))
            .collect();
        for r in &roots {
            if let Some(c) = containers.get(r)
                && st(c, &["kind"]) == Some("ordered")
            {
                walk(c, &containers, &mut order, 0);
            }
        }
        let mut features: Vec<&Value> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for id in order {
            if let Some(f) = by_feature.get(id)
                && seen.insert(id)
            {
                features.push(f);
            }
        }
        for f in arr(design, &["features"]) {
            if let Some(id) = st(f, &["id"])
                && seen.insert(id)
            {
                features.push(f);
            }
        }
        // (FreeCAD's objects outside a body come in the file's order: each after the objects it
        // depends on)
        let features = fcstd::dependency_order(ir, features);
        // (a sketch feature's native object, for the features that name it natively)
        let mut native_sketches = HashMap::new();
        for f in arr(design, &["features"]) {
            if st(f, &["definition", "operation", "kind"]) == Some("sketch")
                && let (Some(n), Some(k)) = (
                    st(f, &["native_ref"]),
                    st(f, &["definition", "operation", "value"]),
                )
            {
                native_sketches.insert(n, k);
            }
        }
        Self {
            s,
            el,
            up,
            scale,
            features,
            sketches,
            entities,
            params,
            drawn: HashMap::new(),
            built: HashMap::new(),
            native: fcstd::objects(ir),
            native_sketches,
            format: None,
            order: Vec::new(),
            saved_step: &[],
            saved_tris: Vec::new(),
            ir,
            exact: None,
            archive: &[],
            meshed: Vec::new(),
            component_of: HashMap::new(),
        }
    }

    /// A CADIR point (its units, its axes) in cadrs's model space.
    pub fn point(&self, p: &Value) -> Option<Vec3> {
        let (x, y, z) = (num(p, &["x"])?, num(p, &["y"])?, num(p, &["z"])?);
        let k = self.scale;
        Some(if self.up {
            [x * k, -z * k, y * k]
        } else {
            [x * k, y * k, z * k]
        })
    }

    /// A CADIR direction in cadrs's model space.
    pub fn dir(&self, p: &Value) -> Option<Vec3> {
        let (x, y, z) = (num(p, &["x"])?, num(p, &["y"])?, num(p, &["z"])?);
        Some(if self.up { [x, -z, y] } else { [x, y, z] })
    }

    pub fn run(&mut self, report: &mut Report) {
        self.run_features(report);
        // (where the parts already are the saved body, its occurrences hold them in place)
        let now = Shape::of(&self.s.parts(self.el));
        let in_place = report
            .exact
            .zip(now)
            .is_some_and(|(e, g)| e.matches(&g) || e.same_but_faces(&g));
        if in_place {
            if !arr(self.ir, &["model", "occurrences"]).is_empty() {
                report.notes.push(
                    "the components' occurrence placements left out: the saved body has their bodies in place"
                        .into(),
                );
            }
        } else {
            self.place_occurrences(report);
        }
    }

    /// The parts the features of component `c` made.
    pub fn parts_of(&self, c: &str) -> Vec<cadrs_core::ids::PartId> {
        self.s
            .parts(self.el)
            .iter()
            .map(|p| p.id)
            .filter(|p| self.component_of.get(&p.feature).is_some_and(|x| x == c))
            .collect()
    }

    /// Where each definition's bodies stand in the model: one placement for each way down the
    /// tree of occurrences to it, each the product of the occurrences' transforms on the way.
    /// (An occurrence no definition lists is the root's.)
    fn placements(&self) -> Vec<(&'a str, Rigid)> {
        let occurrences: HashMap<&str, (&str, Rigid)> = arr(self.ir, &["model", "occurrences"])
            .iter()
            .filter_map(|o| {
                Some((
                    st(o, &["id"])?,
                    (st(o, &["prototype"])?, Rigid::read(o.get("transform")?)?),
                ))
            })
            .collect();
        let definitions = arr(self.ir, &["model", "product_definitions"]);
        let listed = |d: &'a Value| {
            arr(d, &["occurrences"])
                .iter()
                .filter_map(|o| o.as_str())
                .collect::<Vec<&str>>()
        };
        let held: HashSet<&str> = definitions.iter().flat_map(listed).collect();
        let children: HashMap<&str, Vec<&str>> = definitions
            .iter()
            .filter_map(|d| Some((st(d, &["id"])?, listed(d))))
            .collect();
        let mut out = Vec::new();
        // (from the occurrences no definition holds, and those of definitions nothing places)
        let placed: HashSet<&str> = occurrences.values().map(|(p, _)| *p).collect();
        let mut stack: Vec<(&str, Rigid, usize)> = arr(self.ir, &["model", "occurrences"])
            .iter()
            .filter_map(|o| st(o, &["id"]))
            .filter(|id| {
                !held.contains(id)
                    || children
                        .iter()
                        .any(|(d, os)| os.contains(id) && !placed.contains(d))
            })
            .map(|id| (id, Rigid::IDENTITY, 0))
            .collect();
        while let Some((id, above, depth)) = stack.pop() {
            let Some((prototype, own)) = occurrences.get(id) else {
                continue;
            };
            let world = above.then(own);
            out.push((*prototype, world));
            if depth < 32 {
                for child in children.get(prototype).into_iter().flatten() {
                    stack.push((child, world, depth + 1));
                }
            }
        }
        out
    }

    /// Each component's bodies placed as its occurrences place it: moved for the first one,
    /// copied for each further one (Fusion's components, made in their own space). A placement
    /// is a turn about the model's X, then Y, then Z, then a move.
    pub fn place_occurrences(&mut self, report: &mut Report) {
        use cadrs_core::document::{AxisRef, OriginAxis};
        use cadrs_core::transform::{TransformFeature, TransformType};
        let mut by_component: Vec<(&str, Vec<Rigid>)> = Vec::new();
        for (c, t) in self.placements() {
            match by_component.iter_mut().find(|(x, _)| *x == c) {
                Some((_, v)) => v.push(t),
                None => by_component.push((c, vec![t])),
            }
        }
        for (c, ts) in by_component {
            let parts = self.parts_of(c);
            if parts.is_empty() {
                continue;
            }
            // (the copies first, of the bodies where their features made them)
            let order: Vec<usize> = (1..ts.len()).chain([0]).collect();
            for k in order {
                let (angles, d) = ts[k].in_model(self.up, self.scale);
                let mut steps: Vec<TransformFeature> =
                    [OriginAxis::X, OriginAxis::Y, OriginAxis::Z]
                        .into_iter()
                        .zip(angles)
                        .filter(|(_, a)| a.abs() > 1e-9)
                        .map(|(axis, a)| TransformFeature {
                            transform_type: TransformType::Rotate,
                            axis: Some(AxisRef::Origin(axis)),
                            angle: a,
                            angle_expr: format!("{} deg", fmt_num(a)),
                            ..TransformFeature::default()
                        })
                        .collect();
                if d.iter().any(|v| v.abs() > 1e-9) {
                    steps.push(TransformFeature {
                        transform_type: TransformType::TranslateXyz,
                        dx: d[0],
                        dx_expr: format!("{} mm", fmt_num(d[0])),
                        dy: d[1],
                        dy_expr: format!("{} mm", fmt_num(d[1])),
                        dz: d[2],
                        dz_expr: format!("{} mm", fmt_num(d[2])),
                        ..TransformFeature::default()
                    });
                }
                if steps.is_empty() && k > 0 {
                    steps.push(TransformFeature {
                        transform_type: TransformType::CopyInPlace,
                        ..TransformFeature::default()
                    });
                }
                let mut moving = parts.clone();
                let mut outcome = Outcome::Built;
                for (n, mut step) in steps.into_iter().enumerate() {
                    // (a further occurrence: its first step copies, the rest move the copy)
                    step.copy = k > 0 && n == 0;
                    step.parts = moving.clone();
                    let id = FeatureId::new();
                    let name = format!("Occurrence {}", k + 1);
                    let added = run(
                        self.s,
                        &AddFeature {
                            element: self.el,
                            feature: id,
                            base_name: "Transform".into(),
                            kind: FeatureKind::Transform(step),
                        },
                    );
                    if let Err(e) = added {
                        outcome = Outcome::Skipped(e);
                        break;
                    }
                    self.rename(id, &name);
                    if let Some(e) = self.error(id) {
                        outcome = Outcome::Partial(format!("rebuild error: {e}"));
                        break;
                    }
                    if k > 0 && n == 0 {
                        moving = self
                            .s
                            .parts(self.el)
                            .iter()
                            .filter(|p| p.feature == id)
                            .map(|p| p.id)
                            .collect();
                    }
                }
                report.rows.push(Row {
                    name: format!("Occurrence {}", k + 1),
                    kind: "occurrence".into(),
                    outcome,
                });
            }
        }
    }

    /// The edges of the bodies there now that lie off the saved body (a blend of `r` takes
    /// them away): what a fillet or chamfer the file names by its own topology rounds.
    pub fn edges_off_saved(&self, r: f64) -> Result<Vec<cadrs_core::applied::EdgeOrFace>, String> {
        use cadrs_core::applied::EdgeOrFace;
        if self.saved_tris.is_empty() {
            return Err("no saved body to find its edges on".into());
        }
        let away = (0.1 * r).max(1e-3);
        let mut entities = Vec::new();
        for part in self.s.parts(self.el) {
            for e in &part.solid.edges {
                if e.points.is_empty() {
                    continue;
                }
                let m = e.midpoint();
                let d = self
                    .saved_tris
                    .iter()
                    .map(|t| point_triangle_distance(m, t))
                    .fold(f64::INFINITY, f64::min);
                if d > away {
                    entities.push(EdgeOrFace::Edge(cadrs_core::document::EdgeRef {
                        part: part.id,
                        edge: e.name,
                        seed: m,
                    }));
                }
            }
        }
        if entities.is_empty() {
            return Err("none of its edges was found off the saved body".into());
        }
        Ok(entities)
    }

    /// How far the parts `feature` made stand off the saved body's surface (the farthest of
    /// their mesh's points, mm): about nothing for a part the saved body holds as it is.
    pub fn off_saved(&self, feature: FeatureId) -> Option<f64> {
        if self.saved_tris.is_empty() {
            return None;
        }
        let parts = self.s.parts(self.el);
        let mut made = parts.iter().filter(|p| p.feature == feature).peekable();
        made.peek()?;
        Some(
            made.flat_map(|p| p.solid.positions.iter())
                .map(|m| {
                    self.saved_tris
                        .iter()
                        .map(|t| point_triangle_distance(*m, t))
                        .fold(f64::INFINITY, f64::min)
                })
                .fold(0.0, f64::max),
        )
    }

    /// The faces of the parts so far that the saved body lacks (a shell's openings): those
    /// whose middle is further than a tenth of `t` from it.
    pub fn faces_off_saved(&self, t: f64) -> Result<Vec<cadrs_core::document::FaceRef>, String> {
        if self.saved_tris.is_empty() {
            return Err("no saved body to find its faces on".into());
        }
        let away = (0.1 * t).max(1e-3);
        let mut faces = Vec::new();
        for part in self.s.parts(self.el) {
            for f in &part.solid.faces {
                // (its exact centroid, else the mean of its outline)
                let outline: Vec<Vec3> = f.loops.iter().flatten().copied().collect();
                let Some(m) = f.center.or_else(|| {
                    let n = outline.len() as f64;
                    (n > 0.0).then(|| {
                        let s = outline.iter().fold([0.0; 3], |a, p| add(a, *p));
                        [s[0] / n, s[1] / n, s[2] / n]
                    })
                }) else {
                    continue;
                };
                let d = self
                    .saved_tris
                    .iter()
                    .map(|t| point_triangle_distance(m, t))
                    .fold(f64::INFINITY, f64::min);
                if d > away {
                    faces.push(cadrs_core::document::FaceRef {
                        part: part.id,
                        face: f.name,
                        seed: m,
                    });
                }
            }
        }
        if faces.is_empty() {
            return Err("none of its faces was found off the saved body".into());
        }
        Ok(faces)
    }

    /// Runs `c` on the document, through its undo layer.
    pub fn exec(&mut self, c: &dyn Command) -> Result<(), String> {
        run(self.s, c)
    }

    pub fn run_features(&mut self, report: &mut Report) {
        if let Some(mut h) = self.format.take() {
            h.begin(self, report);
            self.format = Some(h);
        }
        let features = self.features.clone();
        for f in features {
            let name = st(f, &["name"]).unwrap_or("").to_string();
            let op = s(f, &["definition", "operation"]).unwrap_or(&Value::Null);
            let kind = st(op, &["kind"]).unwrap_or("?").to_string();
            let suppressed = s(f, &["suppressed", "value"]).and_then(|v| v.as_bool()) == Some(true);
            let left_out = self.format.as_ref().and_then(|h| h.left_out(f));
            let outcome = if suppressed {
                Outcome::Skipped("suppressed".into())
            } else if let Some(why) = left_out {
                Outcome::Skipped(why)
            } else {
                match self.feature(f, &name, &kind, op) {
                    Ok(o) => o,
                    Err(e) => Outcome::Skipped(e),
                }
            };
            let kind = self.format.as_ref().and_then(|h| h.kind(f)).unwrap_or(kind);
            // (CATIA's features come without their names: the record's number in its id)
            let number = st(f, &["id"])
                .filter(|id| name.is_empty() && id.starts_with("catia:"))
                .and_then(|id| id.rsplit('-').next());
            let name = number.map_or(name, |n| n.trim_start_matches('0').to_string());
            report.rows.push(Row {
                name,
                kind,
                outcome,
            });
        }
    }

    pub fn feature(
        &mut self,
        f: &Value,
        name: &str,
        kind: &str,
        op: &Value,
    ) -> Result<Outcome, String> {
        let v = s(op, &["value"]).unwrap_or(&Value::Null);
        // (taken out while it runs: it builds through this builder)
        if let Some(mut h) = self.format.take() {
            let r = h.feature(self, f, name, kind, op);
            self.format = Some(h);
            if let Some(r) = r {
                return r;
            }
        }
        match kind {
            "sketch" => {
                let id = v.as_str().ok_or("its sketch is not named")?;
                self.sketch(id, name)
            }
            "datum" => self.datum(f, name, v),
            "extrude" => self.extrude(f, name, v),
            "revolve" => self.revolve(f, name, v),
            "hole" => self.hole(f, name, v),
            "pattern" => self.pattern(f, name, v),
            "stored" => self.stored(f, name),
            "native" => Err(format!(
                "{} (not typed by cadmpeg)",
                st(v, &["kind"]).unwrap_or("a native feature")
            )),
            "unresolved" => match st(f, &["native_ref"]) {
                Some(n) if n.starts_with("fcstd:native:object#") => {
                    let n = n.to_string();
                    self.fcstd(f, name, &n)
                }
                _ => Err("not typed by cadmpeg".into()),
            },
            k => Err(format!("{k} is not imported yet")),
        }
    }

    // Sketches -------------------------------------------------------------------------------

    /// The plane a sketch in `frame` is drawn on: a default plane through it, else a fixed
    /// plane feature (named after the sketch).
    pub fn plane_for(&mut self, frame: &Frame, name: &str) -> Result<PlaneRef, String> {
        let n = frame.normal();
        if let Some(d) = PlaneRef::ALL.into_iter().find(|p| {
            let pn = p.frame().normal();
            dot(pn, n).abs() > 1.0 - 1e-9 && dot(frame.origin, pn).abs() < 1e-6
        }) {
            return Ok(d);
        }
        let id = FeatureId::new();
        run(
            self.s,
            &AddFeature {
                element: self.el,
                feature: id,
                base_name: "Plane".into(),
                kind: FeatureKind::Plane(PlaneFeature {
                    kind: PlaneType::Fixed,
                    fixed: Some(PlaneFrame {
                        origin: frame.origin,
                        u: frame.x,
                        v: frame.y,
                    }),
                    ..PlaneFeature::default()
                }),
            },
        )?;
        self.rename(id, &format!("{name} plane"));
        let b = self.s.build(self.el).ok_or("no rebuild")?;
        let pf = *b.planes.get(&id).ok_or("the plane did not build")?;
        Ok(PlaneRef::Feature(cadrs_sketch::FeaturePlane::new(id.0, pf)))
    }

    pub fn rename(&mut self, id: FeatureId, name: &str) {
        if !name.is_empty() {
            let _ = self.s.run(&RenameFeature {
                element: self.el,
                feature: id,
                name: name.to_string(),
            });
        }
    }

    pub fn geometry(&self, sketch: FeatureId) -> Option<Sketch> {
        self.s
            .doc
            .element(self.el)?
            .feature(sketch)?
            .sketch()
            .map(|s| s.geometry.clone())
    }

    pub fn add_curve(
        &mut self,
        sketch: FeatureId,
        op: SketchOp,
    ) -> Result<Option<CurveId>, String> {
        let before: std::collections::HashSet<CurveId> = self
            .geometry(sketch)
            .map(|g| g.curves.keys().collect())
            .unwrap_or_default();
        run(
            self.s,
            &EditSketch {
                element: self.el,
                feature: sketch,
                op,
            },
        )?;
        Ok(self
            .geometry(sketch)
            .and_then(|g| g.curves.keys().find(|c| !before.contains(c))))
    }

    /// Draws CADIR sketch `id` (once).
    pub fn sketch(&mut self, id: &str, name: &str) -> Result<Outcome, String> {
        if self.drawn.contains_key(id) {
            return Ok(Outcome::Built);
        }
        let sk = *self
            .sketches
            .get(id)
            .ok_or("its sketch is not in the document")?;
        let r = s(sk, &["plane", "resolved"]).ok_or("its plane is not resolved")?;
        let frame = Frame {
            origin: self
                .point(s(r, &["origin"]).ok_or("no plane origin")?)
                .ok_or("bad origin")?,
            x: self
                .dir(s(r, &["x_axis"]).ok_or("no plane axis")?)
                .ok_or("bad axis")?,
            y: self
                .dir(s(r, &["y_axis"]).ok_or("no plane axis")?)
                .ok_or("bad axis")?,
        };
        let name = if name.is_empty() {
            st(sk, &["name"]).unwrap_or("Sketch").to_string()
        } else {
            name.to_string()
        };
        let plane = self.plane_for(&frame, &name)?;
        let feature = FeatureId::new();
        run(
            self.s,
            &AddSketch {
                element: self.el,
                feature,
                plane: Some(plane),
            },
        )?;
        self.rename(feature, &name);
        let pf = plane.frame();
        // A plane facing the other way sees the sketch's counter-clockwise arcs clockwise.
        let mirrored = dot(cross(pf.u, pf.v), frame.normal()) < 0.0;
        let k = self.scale;
        let to2 = |u: f64, v: f64| -> Vec2 {
            let w = sub(frame.world(u * k, v * k), pf.origin);
            Vec2::new(dot(w, pf.u), dot(w, pf.v))
        };
        let uv = |p: &Value| -> Option<Vec2> { Some(to2(num(p, &["u"])?, num(p, &["v"])?)) };
        let mut curves = HashMap::new();
        let mut left = 0usize;
        let entities = self.entities.get(id).cloned().unwrap_or_default();
        for e in entities {
            let eid = st(e, &["id"]).unwrap_or("").to_string();
            let construction = s(e, &["construction"])
                .and_then(|c| c.as_bool())
                .unwrap_or(false);
            let g = s(e, &["definition", "value"]).unwrap_or(&Value::Null);
            if st(e, &["definition", "kind"]) != Some("free") {
                left += 1;
                continue;
            }
            let gv = s(g, &["value"]).unwrap_or(&Value::Null);
            let op = match st(g, &["kind"]) {
                Some("line") => {
                    let (Some(a), Some(b)) =
                        (s(gv, &["start"]).and_then(uv), s(gv, &["end"]).and_then(uv))
                    else {
                        left += 1;
                        continue;
                    };
                    if a.distance(b) < 1e-9 {
                        continue;
                    }
                    SketchOp::AddPolyline {
                        points: vec![a, b],
                        closed: false,
                        construction,
                        label: "Add line",
                    }
                }
                Some("circle") => {
                    let (Some(c), Some(r)) =
                        (s(gv, &["center"]).and_then(uv), num(gv, &["radius"]))
                    else {
                        left += 1;
                        continue;
                    };
                    SketchOp::AddCircle {
                        center: c,
                        radius: r * k,
                        construction,
                    }
                }
                Some("arc") => {
                    let (Some(cu), Some(cv), Some(r), Some(a0), Some(a1)) = (
                        num(gv, &["center", "u"]),
                        num(gv, &["center", "v"]),
                        num(gv, &["radius"]),
                        num(gv, &["start"]),
                        num(gv, &["end"]),
                    ) else {
                        left += 1;
                        continue;
                    };
                    let c = to2(cu, cv);
                    let p0 = to2(cu + r * a0.cos(), cv + r * a0.sin());
                    let p1 = to2(cu + r * a1.cos(), cv + r * a1.sin());
                    if (a1 - a0).abs() >= std::f64::consts::TAU - 1e-9 {
                        SketchOp::AddCircle {
                            center: c,
                            radius: r * k,
                            construction,
                        }
                    } else {
                        let (start, end) = if mirrored { (p1, p0) } else { (p0, p1) };
                        SketchOp::AddArc {
                            center: c,
                            start,
                            end,
                            construction,
                        }
                    }
                }
                Some("ellipse") => {
                    let (Some(cu), Some(cv)) =
                        (num(gv, &["center", "u"]), num(gv, &["center", "v"]))
                    else {
                        left += 1;
                        continue;
                    };
                    let f = |a: &[Value], i: usize| a.get(i).and_then(|x| x.as_f64());
                    let (major, radii) = (arr(gv, &["major"]), arr(gv, &["radii"]));
                    let (Some(mx), Some(my), Some(r0), Some(r1)) =
                        (f(major, 0), f(major, 1), f(radii, 0), f(radii, 1))
                    else {
                        left += 1;
                        continue;
                    };
                    // (the point at parameter `t`: `r0 cos t` along `major`, `r1 sin t` a
                    // quarter turn counter-clockwise from it)
                    let at = |t: f64| {
                        let (a, b) = (r0 * t.cos(), r1 * t.sin());
                        to2(cu + a * mx - b * my, cv + a * my + b * mx)
                    };
                    let q = std::f64::consts::FRAC_PI_2;
                    let (tip, minor) = if r0 >= r1 { (at(0.0), r1) } else { (at(q), r0) };
                    let range = arr(gv, &["range"]);
                    match (f(range, 0), f(range, 1)) {
                        (Some(t0), Some(t1)) if (t1 - t0).abs() < std::f64::consts::TAU - 1e-9 => {
                            let (p0, p1) = (at(t0), at(t1));
                            let (start, end) = if mirrored { (p1, p0) } else { (p0, p1) };
                            SketchOp::AddEllipseArc {
                                center: to2(cu, cv),
                                major: tip,
                                minor: minor * k,
                                start,
                                end,
                                construction,
                            }
                        }
                        _ => SketchOp::AddEllipse {
                            center: to2(cu, cv),
                            major: tip,
                            minor: minor * k,
                            construction,
                            axes: false,
                        },
                    }
                }
                Some("point") => {
                    // (a curve's end is its curve's: only a point of its own is drawn)
                    if !arr(e, &["roles"]).is_empty() {
                        continue;
                    }
                    let Some(p) = uv(gv) else {
                        left += 1;
                        continue;
                    };
                    // (a second point where one is would be refused)
                    if self
                        .geometry(feature)
                        .is_some_and(|g| g.points.values().any(|q| q.pos.distance(p) < 1e-9))
                    {
                        continue;
                    }
                    SketchOp::AddPoint { pos: p }
                }
                Some("nurbs") => {
                    let poles = arr(gv, &["poles", "points"]);
                    let deg = num(gv, &["degree"]).unwrap_or(0.0) as usize;
                    let weights_one = poles
                        .iter()
                        .all(|p| num(p, &["weight"]).is_none_or(|w| (w - 1.0).abs() < 1e-12));
                    let pts: Vec<Vec2> = poles
                        .iter()
                        .filter_map(|p| s(p, &["point"]).or(Some(p)).and_then(uv))
                        .collect();
                    let knots: Vec<f64> = arr(gv, &["knots"])
                        .iter()
                        .filter_map(|k| k.as_f64())
                        .collect();
                    // (one cubic Bézier as it is; any polynomial B-spline up to cubic as its
                    // Bézier pieces, an affine map keeping it the same curve)
                    let pieces = if deg == 3 && pts.len() == 4 && knots.is_empty() {
                        Some(vec![[pts[0], pts[1], pts[2], pts[3]]])
                    } else if weights_one && pts.len() == poles.len() {
                        bezier_pieces(deg, &knots, &pts)
                    } else {
                        None
                    };
                    let Some(mut pieces) = pieces.filter(|v| !v.is_empty()) else {
                        left += 1;
                        continue;
                    };
                    let last = pieces.pop().unwrap();
                    for points in pieces {
                        if self
                            .add_curve(
                                feature,
                                SketchOp::AddBezier {
                                    points: points.to_vec(),
                                    construction,
                                },
                            )
                            .is_err()
                        {
                            left += 1;
                        }
                    }
                    SketchOp::AddBezier {
                        points: last.to_vec(),
                        construction,
                    }
                }
                _ => {
                    left += 1;
                    continue;
                }
            };
            match self.add_curve(feature, op) {
                Ok(Some(c)) => {
                    curves.insert(eid, c);
                }
                Ok(None) => {}
                Err(_) => left += 1,
            }
        }
        self.drawn.insert(
            id.to_string(),
            Drawn {
                feature,
                curves,
                mirrored,
            },
        );
        if let Some(owner) = st(sk, &["owner"]) {
            self.built.insert(owner.to_string(), feature);
        }
        Ok(if left > 0 {
            Outcome::Partial(format!("{left} entities not drawn"))
        } else {
            Outcome::Built
        })
    }

    /// The sketches a profile names, drawn (once): their cadrs features.
    pub fn profile_sketches(&mut self, v: &Value) -> Result<Vec<FeatureId>, String> {
        let mut out = Vec::new();
        for p in arr(v, &["profile", "picks", "value"]) {
            match (st(p, &["target", "kind"]), st(p, &["target", "value"])) {
                (Some("sketch"), Some(id)) => {
                    let id = id.to_string();
                    self.sketch(&id, "")?;
                    if let Some(d) = self.drawn.get(&id)
                        && !out.contains(&d.feature)
                    {
                        out.push(d.feature);
                    }
                }
                (k, _) => return Err(format!("a profile pick of kind {k:?} is not imported yet")),
            }
        }
        if out.is_empty() {
            return Err("its profile is not read".into());
        }
        Ok(out)
    }

    /// A length or angle as CADIR gives it: a literal, or a parameter's value.
    pub fn amount(&self, a: &Value) -> Option<f64> {
        match st(a, &["kind"]) {
            Some("parameter") => self.params.get(st(a, &["value"])?).copied(),
            Some("literal") | Some("number") => num(a, &["value"]),
            _ => num(a, &["value", "value"]).or_else(|| a.as_f64()),
        }
    }

    pub fn boolean(v: &Value) -> BooleanOp {
        match st(v, &["output", "boolean", "op", "kind"]) {
            Some("join") | Some("add") | Some("union") => BooleanOp::Add,
            Some("cut") | Some("subtract") | Some("remove") => BooleanOp::Remove,
            Some("intersect") => BooleanOp::Intersect,
            _ => BooleanOp::New,
        }
    }

    pub fn add(
        &mut self,
        f: &Value,
        name: &str,
        base: &str,
        kind: FeatureKind,
    ) -> Result<FeatureId, String> {
        let id = FeatureId::new();
        run(
            self.s,
            &AddFeature {
                element: self.el,
                feature: id,
                base_name: base.into(),
                kind,
            },
        )?;
        self.rename(id, name);
        if let Some(fid) = st(f, &["id"]) {
            self.built.insert(fid.to_string(), id);
        }
        self.order.push(id);
        // (a feature of a referenced document is its product definition's)
        let referenced = || {
            let doc = st(f, &["id"])?.strip_prefix("f3d:")?.split_once("@")?.0;
            Some(format!("f3d:xref:product-definition#{doc}"))
        };
        if let Some(c) = st(f, &["component"])
            .map(str::to_string)
            .or_else(referenced)
        {
            self.component_of.insert(id, c);
        }
        Ok(id)
    }

    pub fn error(&self, id: FeatureId) -> Option<String> {
        self.s.error(self.el, id)
    }

    pub fn outcome(&self, id: FeatureId, partial: Option<String>) -> Outcome {
        match (self.error(id), partial) {
            (Some(e), _) => Outcome::Partial(format!("rebuild error: {e}")),
            (None, Some(p)) => Outcome::Partial(p),
            (None, None) => Outcome::Built,
        }
    }

    // Features -------------------------------------------------------------------------------

    pub fn datum(&mut self, _f: &Value, _name: &str, v: &Value) -> Result<Outcome, String> {
        let el = s(v, &["element"]).ok_or("no datum element")?;
        match st(el, &["kind"]) {
            // The origin and the default planes and axes are cadrs's own.
            Some(k) if is_principal(el) => Err(format!("the default {k} (cadrs's own)")),
            Some(k) => Err(format!("a datum {k} is not imported yet")),
            None => Err("no datum kind".into()),
        }
    }

    pub fn extrude(&mut self, f: &Value, name: &str, v: &Value) -> Result<Outcome, String> {
        let sketches = self.profile_sketches(v)?;
        let span = s(v, &["span"]).ok_or("its limits are not read")?;
        let mut partial = None;
        let k = self.scale;
        let mut x = ExtrudeFeature {
            sketches,
            op: Self::boolean(v),
            ..ExtrudeFeature::default()
        };
        if st(v, &["direction", "kind"]).is_some_and(|d| d != "profile_normal") {
            partial = Some(format!(
                "its direction ({}) taken as the sketch's normal",
                st(v, &["direction", "kind"]).unwrap_or("")
            ));
        }
        // (cadrs extrudes along its own plane's normal)
        x.flip = self
            .drawn
            .values()
            .any(|d| d.mirrored && x.sketches.first() == Some(&d.feature));
        let reversed = s(v, &["direction", "reversed"]);
        if reversed.is_some_and(truth)
            || s(v, &["direction", "flip"]).and_then(|b| b.as_bool()) == Some(true)
        {
            x.flip = !x.flip;
        }
        match st(span, &["kind"]) {
            Some("between") => {
                // (the material lies from `start` against the direction to `end` along it)
                let start = s(span, &["start"]).ok_or("no start")?;
                let back = match st(start, &["kind"]) {
                    Some("at_origin") => Some(0.0),
                    Some("amount") => Some(
                        self.amount(s(start, &["value"]).ok_or("no start offset")?)
                            .ok_or("its start offset is not read")?
                            * k,
                    ),
                    _ => None,
                };
                let end = s(span, &["end"]).ok_or("no end")?;
                match st(end, &["kind"]) {
                    Some("amount") => {
                        let d = self
                            .amount(s(end, &["value"]).ok_or("no depth")?)
                            .ok_or("its depth is not read")?
                            * k;
                        let back = back.unwrap_or_else(|| {
                            partial = Some("its start limit is not imported yet".into());
                            0.0
                        });
                        let (mut lo, mut hi) = ((-back).min(d), (-back).max(d));
                        if hi - lo < 1e-9 {
                            return Err("its two limits are the same".into());
                        }
                        if hi <= 1e-9 {
                            x.flip = !x.flip;
                            (lo, hi) = (-hi, -lo);
                        }
                        x.end = EndType::Blind;
                        if lo > 1e-9 {
                            x.start_offset = Some(Offset {
                                value: lo,
                                expr: format!("{} mm", fmt_num(lo)),
                                flip: false,
                            });
                            hi -= lo;
                        } else if lo < -1e-9 {
                            x.second = Some(EndCondition {
                                depth: -lo,
                                depth_expr: format!("{} mm", fmt_num(-lo)),
                                ..EndCondition::default()
                            });
                        }
                        x.depth = hi;
                        x.depth_expr = format!("{} mm", fmt_num(hi));
                    }
                    Some("through_all") => {
                        if back != Some(0.0) {
                            partial = Some("its start offset is not imported yet".into());
                        }
                        x.end = EndType::ThroughAll;
                    }
                    Some(e) => return Err(format!("an end {e} is not imported yet")),
                    None => return Err("no end kind".into()),
                }
            }
            Some("symmetric") => {
                let mut d = self
                    .amount(s(span, &["amount"]).ok_or("no depth")?)
                    .ok_or("its depth is not read")?
                    * k;
                if st(span, &["measure"]) == Some("half") {
                    d *= 2.0;
                }
                x.end = EndType::Blind;
                x.symmetric = true;
                x.depth = d.abs();
                x.depth_expr = format!("{} mm", fmt_num(d.abs()));
            }
            Some(e) => return Err(format!("a span {e} is not imported yet")),
            None => return Err("no span kind".into()),
        }
        let id = self.add(f, name, "Extrude", FeatureKind::Extrude(x.clone()))?;
        // A direction the file does not state is tried the other way when the first fails to
        // rebuild.
        if self.error(id).is_some() && !x.symmetric && reversed.is_none() {
            let mut y = x.clone();
            y.flip = !y.flip;
            self.set_kind(id, FeatureKind::Extrude(y));
            if self.error(id).is_some() {
                self.set_kind(id, FeatureKind::Extrude(x));
            }
        }
        Ok(self.outcome(id, partial))
    }

    /// A hole the file gives no position pick for, from the two sketches it owns (CATIA's): one
    /// on the face it starts at, and its half section drawn from its start (`u` the depth along
    /// its axis, `v` the radius).
    pub fn hole(&mut self, f: &Value, name: &str, v: &Value) -> Result<Outcome, String> {
        use cadrs_core::applied::HoleFeature;
        use cadrs_core::hole::{HoleEnd, HoleSpec, HoleStart, HoleStyle, Length};
        let fid = st(f, &["id"]).ok_or("no id")?;
        let k = self.scale;
        let frame_of = |b: &Self, sk: &Value| -> Option<Frame> {
            let r = s(sk, &["plane", "resolved"])?;
            Some(Frame {
                origin: b.point(s(r, &["origin"])?)?,
                x: b.dir(s(r, &["x_axis"])?)?,
                y: b.dir(s(r, &["y_axis"])?)?,
            })
        };
        let mut owned: Vec<(&str, &Value)> = self
            .sketches
            .iter()
            .filter(|(_, sk)| st(sk, &["owner"]) == Some(fid))
            .map(|(id, sk)| (*id, *sk))
            .collect();
        owned.sort_by_key(|(id, _)| *id);
        let drawn = |b: &Self, id: &str| b.entities.get(id).is_some_and(|e| !e.is_empty());
        let (Some(&(section_id, section)), Some(&(face_id, face))) = (
            owned.iter().find(|(id, _)| drawn(self, id)),
            owned.iter().find(|(id, _)| !drawn(self, id)),
        ) else {
            return Err(if owned.is_empty() {
                "hole is not imported yet".into()
            } else {
                "where it is drilled is not read".into()
            });
        };
        if owned.len() != 2 {
            return Err("where it is drilled is not read".into());
        }
        let (section_frame, face_frame) = (
            frame_of(self, section).ok_or("its section's plane is not resolved")?,
            frame_of(self, face).ok_or("its face's plane is not resolved")?,
        );
        let (at, axis, n) = (section_frame.origin, section_frame.x, face_frame.normal());
        if dot(axis, n) > -1.0 + 1e-9 || dot(sub(at, face_frame.origin), n).abs() > 1e-6 {
            return Err("its section does not start on its face, along the face's normal".into());
        }
        // The section's corners, from the face down.
        let mut lines: Vec<[[f64; 2]; 2]> = Vec::new();
        for e in &self.entities[section_id] {
            let g = s(e, &["definition", "value"]).unwrap_or(&Value::Null);
            let p =
                |end: &str| Some([num(g, &["value", end, "u"])?, num(g, &["value", end, "v"])?]);
            match st(g, &["kind"]) {
                Some("line") => lines.push([
                    p("start").ok_or("its section is not read")?,
                    p("end").ok_or("its section is not read")?,
                ]),
                Some("point") => {}
                _ => return Err("its section is not of lines".into()),
            }
        }
        let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]) < 1e-6;
        let first = lines
            .iter()
            .flat_map(|l| l.iter())
            .copied()
            .find(|p| p[0].abs() < 1e-9 && p[1] > 0.0)
            .ok_or("its section does not start at its face")?;
        let mut path = vec![first];
        while let Some(i) = lines
            .iter()
            .position(|l| l.iter().any(|p| near(*p, path[path.len() - 1])))
        {
            let l = lines.swap_remove(i);
            let last = path[path.len() - 1];
            path.push(if near(l[0], last) { l[1] } else { l[0] });
        }
        if !lines.is_empty() {
            return Err("its section is not one run of lines".into());
        }
        // (the full diameter's wall, then the drill point: a cone, or flat)
        let level = |a: [f64; 2], b: [f64; 2]| (a[1] - b[1]).abs() < 1e-9 && b[0] > a[0];
        let step = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && b[1] < a[1];
        let mut spec = HoleSpec::new(String::new());
        let (wall, tip) = match path.as_slice() {
            [a, b, rest @ ..] if level(*a, *b) => match rest {
                [c, d, rest @ ..] if step(*b, *c) && level(*c, *d) => {
                    spec.style = HoleStyle::Counterbore;
                    spec.cbore_diameter = Length::mm(2.0 * a[1] * k);
                    spec.cbore_depth = Length::mm(b[0] * k);
                    (*d, rest)
                }
                _ => (*b, rest),
            },
            _ => return Err("its section is not a hole's".into()),
        };
        let tip_angle = match tip {
            [] => 180.0,
            [t] if t[1].abs() < 1e-9 && (t[0] - wall[0]).abs() < 1e-9 => 180.0,
            [t] if t[1].abs() < 1e-9 && t[0] > wall[0] => {
                2.0 * (wall[1] / (t[0] - wall[0])).atan().to_degrees()
            }
            _ => return Err("its section is not a hole's".into()),
        };
        spec.diameter = Length::mm(2.0 * wall[1] * k);
        spec.size = spec.diameter.expr.clone();
        spec.depth = Length::mm(wall[0] * k);
        spec.tip_angle = Length::deg(tip_angle);
        spec.start = HoleStart::SketchPlane;
        spec.end = HoleEnd::Blind;
        if let Some(d) = s(v, &["shape", "diameter"]).and_then(|d| self.amount(d))
            && (d * k - spec.diameter.value).abs() > 1e-6
        {
            return Err("its section is not of its diameter".into());
        }
        // Its point, on a sketch of its own on the face.
        let label = if name.is_empty() { "Hole" } else { name };
        self.sketch(face_id, &format!("{label} point"))?;
        let sketch = self.drawn[face_id].feature;
        let pf = self
            .s
            .doc
            .element(self.el)
            .and_then(|e| e.feature(sketch))
            .and_then(|f| f.sketch())
            .and_then(|sk| sk.plane)
            .ok_or("its sketch has no plane")?
            .frame();
        let w = sub(at, pf.origin);
        self.exec(&EditSketch {
            element: self.el,
            feature: sketch,
            op: SketchOp::AddPoint {
                pos: Vec2::new(dot(w, pf.u), dot(w, pf.v)),
            },
        })?;
        let x = HoleFeature {
            sketches: vec![sketch],
            // (drilled against the sketch's normal: a plane of cadrs's own may face the other way)
            flip: dot(pf.normal(), axis) > 0.0,
            spec,
            renamed: !name.is_empty(),
            ..HoleFeature::default()
        };
        let id = self.add(f, name, "Hole", FeatureKind::Hole(x))?;
        Ok(self.outcome(
            id,
            Some("placed by its own sketches (what it is drilled into, its limit and its thread are not read)".into()),
        ))
    }

    /// A linear pattern of bodies: each direction (its resolved vector, as the default plane
    /// facing that way), count and pitch. The seed bodies a format names natively (Fusion's
    /// operand groups) are taken as the only body there is.
    pub fn pattern(&mut self, f: &Value, name: &str, v: &Value) -> Result<Outcome, String> {
        use cadrs_core::document::DirectionRef;
        use cadrs_core::pattern::{LinearDirection, PatternFeature, PatternKind, PatternType};
        let seeds_kind = st(v, &["seeds", "kind"]);
        if !matches!(seeds_kind, Some("bodies" | "features")) {
            return Err(format!(
                "a pattern of {} is not imported yet",
                seeds_kind.unwrap_or("?")
            ));
        }
        // (features: the cadrs features of those picked)
        let seed_features: Vec<FeatureId> = arr(v, &["seeds", "features", "picks", "value"])
            .iter()
            .filter_map(|p| st(p, &["target", "value"]))
            .filter_map(|id| self.built.get(id).copied())
            .collect();
        if seeds_kind == Some("features") && seed_features.is_empty() {
            return Err("the features it patterns were not built".into());
        }
        if st(v, &["layout", "kind"]) != Some("linear") {
            return Err(format!(
                "a {} pattern is not imported yet",
                st(v, &["layout", "kind"]).unwrap_or("?")
            ));
        }
        let parts = self.s.parts(self.el);
        // (bodies named natively: the only one there is, else (several) each alone and then all,
        // the set that builds the saved body chosen once the pattern is in)
        let mut seed_sets: Vec<Vec<cadrs_core::ids::PartId>> = Vec::new();
        let seed = match (seeds_kind, parts.as_slice()) {
            (Some("features"), _) => None,
            (_, [seed]) => Some(seed.id),
            (_, many) if many.len() > 1 && many.len() <= 8 && self.exact.is_some() => {
                seed_sets = many.iter().map(|p| vec![p.id]).collect();
                seed_sets.push(many.iter().map(|p| p.id).collect());
                // (else the latest body, as Fusion's selection would have it)
                Some(many[many.len() - 1].id)
            }
            _ => {
                return Err(format!(
                    "its seed bodies are not named ({} bodies)",
                    parts.len()
                ));
            }
        };
        let lay = s(v, &["layout", "value"]).unwrap_or(&Value::Null);
        let dir_of = |b: &Self, d: &Value| -> Option<(DirectionRef, bool)> {
            let r = b.dir(s(d, &["direction", "resolved"])?)?;
            let k = (0..3).find(|&k| r[k].abs() > 1.0 - 1e-9)?;
            let plane = match k {
                0 => PlaneRef::Right,
                1 => PlaneRef::Front,
                _ => PlaneRef::Top,
            };
            let n = plane.frame().normal();
            Some((DirectionRef::PlaneNormal(plane), dot(n, r) < 0.0))
        };
        let run_of = |b: &Self, d: &Value| -> Option<(u32, f64)> {
            let sp = s(d, &["run", "spacing"])?;
            let count = b.amount(s(sp, &["value", "count"])?)? as u32;
            // (a pitch between instances, or the span from the first to the last)
            let pitch = match st(sp, &["kind"])? {
                "pitch" => b.amount(s(sp, &["value", "pitch"])?)?,
                // (a symmetric run's span given per side: the whole is twice it)
                "span" if count > 1 => {
                    let per_side = st(d, &["run", "sides", "kind"]) == Some("symmetric")
                        && st(d, &["run", "sides", "value", "extent"]) == Some("per_side");
                    let span = b.amount(s(sp, &["value", "span"])?)?;
                    (if per_side { 2.0 * span } else { span }) / f64::from(count - 1)
                }
                "span" => 0.0,
                _ => return None,
            } * b.scale;
            Some((count, pitch))
        };
        // (spread both ways from the seed: the count the total, else each side's)
        let centered = |d: &Value| -> (bool, bool) {
            let sym = st(d, &["run", "sides", "kind"]) == Some("symmetric");
            let total = st(d, &["run", "sides", "value", "count"]) != Some("per_side");
            (sym, total)
        };
        let both = |count: u32, d: &Value| -> (u32, bool) {
            match centered(d) {
                (true, true) => (count, true),
                (true, false) => (2 * count - 1, true),
                _ => (count, false),
            }
        };
        let mut swapped = false;
        let mut first = s(lay, &["first"]).ok_or("its first direction is not read")?;
        let mut second_dir = s(lay, &["second"]);
        // (a first direction of one instance, the pattern all along the second: the second
        // taken as the first)
        if run_of(self, first).is_some_and(|(c, _)| c <= 1)
            && let Some(sd) = second_dir
            && run_of(self, sd).is_some_and(|(c, _)| c > 1)
        {
            first = sd;
            second_dir = None;
            swapped = true;
        }
        let (dir, flip) = dir_of(self, first).ok_or("its direction is not an axis")?;
        let (count, pitch) = run_of(self, first).ok_or("its spacing is not read")?;
        let (count, centered1) = both(count, first);
        let mut x = PatternFeature {
            kind: PatternKind::Linear,
            pattern_type: if seed.is_some() {
                PatternType::Part
            } else {
                PatternType::Feature
            },
            parts: seed.into_iter().collect(),
            features: seed_features,
            first: LinearDirection {
                direction: Some(dir),
                distance: pitch,
                distance_expr: format!("{} mm", fmt_num(pitch)),
                count,
                flip,
                centered: centered1,
                ..LinearDirection::default()
            },
            ..PatternFeature::default()
        };
        if let Some(second) = second_dir
            && let Some((c2, p2)) = run_of(self, second)
            && c2 > 1
        {
            let (d2, f2) = dir_of(self, second).ok_or("its second direction is not an axis")?;
            let (c2, centered2) = both(c2, second);
            x.second_on = true;
            x.second = LinearDirection {
                direction: Some(d2),
                distance: p2,
                distance_expr: format!("{} mm", fmt_num(p2)),
                count: c2,
                flip: f2,
                centered: centered2,
                ..LinearDirection::default()
            };
        }
        // (the instances left out: CADIR counts each from the seed, cadrs from the run's start)
        let place = |d: &LinearDirection, from_seed: i64| {
            let shift = if d.centered {
                (d.count.max(1) - 1) / 2
            } else {
                0
            };
            u32::try_from(from_seed + i64::from(shift)).ok()
        };
        x.skipped = arr(v, &["instances", "value"])
            .iter()
            .filter(|i| st(i, &["change", "kind"]) == Some("skipped"))
            .filter_map(|i| {
                let at = |k: usize| i["index"].get(k).and_then(Value::as_i64).unwrap_or(0);
                let (a, b) = if swapped { (at(1), 0) } else { (at(0), at(1)) };
                Some([place(&x.first, a)?, place(&x.second, b)?])
            })
            .collect();
        x.skip_on = !x.skipped.is_empty();
        let id = self.add(f, name, "Pattern", FeatureKind::Pattern(x.clone()))?;
        let mut partial = None;
        if !seed_sets.is_empty()
            && let Some(want) = self.exact
        {
            let mut found = false;
            for set in &seed_sets {
                let mut y = x.clone();
                y.parts = set.clone();
                self.set_kind(id, FeatureKind::Pattern(y));
                if Shape::of(&self.s.parts(self.el)).is_some_and(|g| want.matches(&g)) {
                    found = true;
                    break;
                }
            }
            if found {
                partial = Some("the bodies it patterns chosen against the saved body".into());
            } else {
                self.set_kind(id, FeatureKind::Pattern(x));
                partial = Some("the bodies it patterns are not named: the latest taken".into());
            }
        }
        Ok(self.outcome(id, partial))
    }

    /// A shape stored as it is (no history of its own): where it's the part's only feature that
    /// makes a body, the saved body (an Import).
    pub fn stored(&mut self, f: &Value, name: &str) -> Result<Outcome, String> {
        let n = self
            .features
            .iter()
            .filter(|x| {
                !matches!(
                    st(x, &["definition", "operation", "kind"]),
                    Some("sketch" | "datum" | "spreadsheet" | "place")
                )
            })
            .count();
        if n != 1 || self.saved_step.is_empty() {
            // (a FreeCAD object's own shape, stored beside the document)
            if let Some(obj) = st(f, &["native_ref"]).filter(|o| self.native.contains_key(o)) {
                return self.stored_brp(f, name, obj);
            }
            return Err("a stored shape among other features is not imported yet".into());
        }
        let id = FeatureId::new();
        run(
            self.s,
            &AddImport {
                element: self.el,
                feature: id,
                file_name: format!("{name}.step"),
                bytes: Arc::new(self.saved_step.to_vec()),
                y_axis_up: self.up,
                units: None,
            },
        )?;
        self.rename(id, name);
        if let Some(fid) = st(f, &["id"]) {
            self.built.insert(fid.to_string(), id);
        }
        self.order.push(id);
        Ok(self.outcome(id, Some("a stored shape: the saved body".into())))
    }

    pub fn set_kind(&mut self, id: FeatureId, kind: FeatureKind) {
        let Some(mut feature) = self
            .s
            .doc
            .element(self.el)
            .and_then(|e| e.feature(id))
            .cloned()
        else {
            return;
        };
        feature.kind = kind;
        let _ = self.s.run(&cadrs_core::commands::ReplaceFeature {
            element: self.el,
            feature,
            label: "Edit".into(),
        });
    }

    pub fn revolve(&mut self, f: &Value, name: &str, v: &Value) -> Result<Outcome, String> {
        let sketches = self.profile_sketches(v)?;
        let mut partial = None;
        // Its axis: a sketch line of the profile's, else its resolved line.
        let axis = arr(v, &["axis", "inputs"])
            .iter()
            .find_map(|i| {
                arr(i, &["reference", "value", "picks", "value"])
                    .iter()
                    .find_map(|p| {
                        (st(p, &["target", "kind"]) == Some("sketch_entity"))
                            .then(|| st(p, &["target", "value"]))
                            .flatten()
                    })
            })
            .and_then(|eid| {
                self.drawn.values().find_map(|d| {
                    d.curves.get(eid).map(|&c| AxisRef::SketchCurve {
                        sketch: d.feature,
                        curve: c,
                    })
                })
            });
        let axis = match axis {
            Some(a) => a,
            None => {
                let r = s(v, &["axis", "resolved"]).ok_or("its axis is not read")?;
                let o = self
                    .point(s(r, &["origin"]).ok_or("no axis origin")?)
                    .ok_or("bad axis")?;
                let d = self
                    .dir(s(r, &["direction"]).ok_or("no axis direction")?)
                    .ok_or("bad axis")?;
                // The model's axes through the origin.
                let on_origin = o.iter().all(|c| c.abs() < 1e-6);
                let k = (0..3).find(|&k| d[k].abs() > 1.0 - 1e-9);
                match (on_origin, k) {
                    (true, Some(0)) => AxisRef::Origin(cadrs_core::document::OriginAxis::X),
                    (true, Some(1)) => AxisRef::Origin(cadrs_core::document::OriginAxis::Y),
                    (true, Some(2)) => AxisRef::Origin(cadrs_core::document::OriginAxis::Z),
                    _ => return Err("its axis is not a sketch line or a model axis".into()),
                }
            }
        };
        let span = s(v, &["span"]).ok_or("no span")?;
        let (kind, angle) = match st(span, &["kind"]) {
            Some("full") | Some("full_turn") => (RevolveType::Full, 360.0),
            Some("between") => {
                let end = s(span, &["end"]).ok_or("no end")?;
                let a = self
                    .amount(s(end, &["value"]).ok_or("no angle")?)
                    .ok_or("its angle is not read")?
                    .to_degrees();
                if (a.abs() - 360.0).abs() < 1e-9 {
                    (RevolveType::Full, 360.0)
                } else {
                    (RevolveType::Blind, a)
                }
            }
            Some("symmetric") => {
                partial = Some("symmetric revolve taken one way".into());
                let a = self
                    .amount(s(span, &["amount"]).ok_or("no angle")?)
                    .ok_or("its angle is not read")?
                    .to_degrees();
                (RevolveType::Blind, a)
            }
            Some(e) => return Err(format!("a revolve span {e} is not imported yet")),
            None => return Err("no span kind".into()),
        };
        let x = RevolveFeature {
            sketches,
            op: Self::boolean(v),
            axis: Some(axis),
            kind,
            angle: angle.abs(),
            angle_expr: format!("{} deg", fmt_num(angle.abs())),
            flip: angle < 0.0,
            ..RevolveFeature::default()
        };
        let id = self.add(f, name, "Revolve", FeatureKind::Revolve(x.clone()))?;
        if self.error(id).is_some() && kind != RevolveType::Full {
            let mut y = x.clone();
            y.flip = !y.flip;
            self.set_kind(id, FeatureKind::Revolve(y));
            if self.error(id).is_some() {
                self.set_kind(id, FeatureKind::Revolve(x));
            }
        }
        Ok(self.outcome(id, partial))
    }
}

/// A CADIR flag: a bare boolean, or a literal one.
fn truth(v: &Value) -> bool {
    v.as_bool()
        .or_else(|| s(v, &["value"]).and_then(|b| b.as_bool()))
        .unwrap_or(false)
}

fn s_or_null<'v>(v: &'v Value, k: &str) -> &'v Value {
    static NULL: Value = Value::Null;
    v.get(k).unwrap_or(&NULL)
}

/// Whether a datum element names only the model's principal entities (its origin, its default
/// planes and axes).
fn is_principal(el: &Value) -> bool {
    let picks: Vec<&Value> = arr(el, &["value"])
        .iter()
        .flat_map(|x| arr(x, &["inputs"]))
        .flat_map(|i| arr(i, &["reference", "value", "picks", "value"]))
        .collect();
    !picks.is_empty()
        && picks
            .iter()
            .all(|p| st(p, &["target", "kind"]) == Some("principal"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval_bezier(b: &[Vec2; 4], t: f64) -> Vec2 {
        let m = 1.0 - t;
        let w = [m * m * m, 3.0 * m * m * t, 3.0 * m * t * t, t * t * t];
        Vec2::new(
            (0..4).map(|i| w[i] * b[i].x).sum(),
            (0..4).map(|i| w[i] * b[i].y).sum(),
        )
    }

    /// A periodic quadratic B-spline (FreeCAD's, written out) becomes four Bézier pieces that
    /// join end to end, each from one edge's middle to the next's.
    #[test]
    fn periodic_quadratic_bspline_as_bezier_pieces() {
        let p = |x: f64, y: f64| Vec2::new(x, y);
        let pts = [
            p(-10., -10.),
            p(10., -10.),
            p(10., 10.),
            p(-10., 10.),
            p(-10., -10.),
            p(10., -10.),
        ];
        let knots = [-2.0, -1.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let pieces = bezier_pieces(2, &knots, &pts).unwrap();
        assert_eq!(pieces.len(), 4);
        for w in pieces.windows(2) {
            assert!((w[0][3].x - w[1][0].x).abs() < 1e-9 && (w[0][3].y - w[1][0].y).abs() < 1e-9);
        }
        assert!((pieces[0][0].x - 0.0).abs() < 1e-9 && (pieces[0][0].y + 10.0).abs() < 1e-9);
        // (a quadratic piece's middle: a quarter of each end and half its control point)
        let mid = eval_bezier(&pieces[0], 0.5);
        assert!(
            (mid.x - 7.5).abs() < 1e-9 && (mid.y + 7.5).abs() < 1e-9,
            "{mid:?}"
        );
    }

    /// A clamped cubic with one interior knot: two pieces through the same ends.
    #[test]
    fn clamped_cubic_bspline_as_bezier_pieces() {
        let p = |x: f64, y: f64| Vec2::new(x, y);
        let pts = [p(0., 0.), p(1., 2.), p(3., 2.), p(4., 0.), p(6., -1.)];
        let knots = [0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.0, 1.0, 1.0];
        let pieces = bezier_pieces(3, &knots, &pts).unwrap();
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0][0], pts[0]);
        assert_eq!(pieces[1][3], pts[4]);
    }
}
