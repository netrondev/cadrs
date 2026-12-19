//! Sketch tools that make new geometry from existing geometry (`intro-to-sketching.md` S19):
//!
//! - **Mirror** ([`mirror`]): copies of curves mirrored in a line, each linked to its source by
//!   a Symmetric constraint, so editing the source moves the copy. Ends on the mirror line are
//!   shared with the copy, and a mirrored end that lands on an existing point shares it. One
//!   that lands on another curve's circle or line near that curve's free end joins that end
//!   (the solver then moves the end onto the image): mirroring an arc that ends on one end of
//!   a symmetric arc joins the copy to its other end, "coincident + tangent" as in
//!   `intro-to-sketching.md` S15 step 11.
//! - **Offset** ([`offset`]): a chain of curves copied at a distance to one side, or to both
//!   ([`OffsetOptions`]). Lines stay parallel to their sources; circles and arcs share their
//!   source's center. The first piece gets the driving offset dimension and the others (the
//!   other side's too) keep the same distance ([`ConstraintOf::EqualOffset`]); pieces that met
//!   still meet. The copies take their sources' construction flags, or are all construction.
//! - **Scale** ([`scale`]): the whole sketch about a point (the first dimension of a sketch
//!   scales it, S13.3).

use std::collections::{HashMap, HashSet};

use crate::constraint::{ConstraintOf, CurveRef, PointRef};
use crate::geom::{ArcGeom, mirror_point};
use crate::infer::{circle_circle, line_circle, line_line};
use crate::{
    Curve, CurveId, CurveKind, Dimension, DimensionKind, MERGE_EPS, PointId, Sketch, Vec2,
};

/// Points closer than this (mm) to a mirror line lie on it (and are shared with the copy); a
/// mirrored point this close to an existing point shares it.
const ON_AXIS: f64 = 1e-6;

/// True if curve `c` already has a mirror image in `axis`: it was mirrored there, or is
/// itself a copy mirrored there.
pub fn mirrored_in(s: &Sketch, axis: CurveRef, c: CurveId) -> bool {
    let c = CurveRef::Curve(c);
    s.constraints.values().any(
        |x| matches!(*x, ConstraintOf::SymmetricCurves(a, b, l) if l == axis && (a == c || b == c)),
    )
}

/// Mirrors `curves` in the line (or sketch axis) `axis`. Returns the copies (source, copy) in
/// order. Curves already mirrored in it (and their copies) are left alone, so mirroring them
/// again doesn't stack copies.
pub fn mirror(
    s: &mut Sketch,
    axis: CurveRef,
    curves: &[CurveId],
) -> Result<Vec<(CurveId, CurveId)>, String> {
    let Some((p0, p1)) = crate::dimension::line_ends(s, axis) else {
        return Err("the mirror line is not a line".into());
    };
    if p0.distance(p1) < 1e-9 {
        return Err("the mirror line has no length".into());
    }
    let mut map: HashMap<PointId, PointId> = HashMap::new();
    let curves: Vec<CurveId> = curves
        .iter()
        .copied()
        .filter(|c| !mirrored_in(s, axis, *c))
        .collect();
    let sources: Vec<CurveId> = curves.clone();
    let mut image = |s: &mut Sketch, p: PointId| -> PointId {
        if let Some(q) = map.get(&p) {
            return *q;
        }
        let pos = s.pos(p);
        let m = mirror_point(pos, p0, p1);
        let q = if m.distance(pos) < 2.0 * ON_AXIS {
            p
        } else if let Some(q) = s.point_at(m, ON_AXIS) {
            q
        } else if let Some(q) = free_end_near(s, m, &sources, axis) {
            // The free end slides along its own curve onto the image.
            if let Some(pt) = s.points.get_mut(q) {
                pt.pos = m;
            }
            q
        } else {
            s.add_point(m)
        };
        map.insert(p, q);
        q
    };
    let mut out = Vec::new();
    for &c in &curves {
        if CurveRef::Curve(c) == axis {
            continue;
        }
        let Some(curve) = s.curves.get(c).copied() else {
            continue;
        };
        let mut spline_copy = None;
        let mut bezier_copy = None;
        let kind = match curve.kind {
            CurveKind::Spline { start, end } => {
                let Some(mut d) = s.splines.get(c).cloned() else {
                    continue;
                };
                let u = (p1 - p0).normalize();
                let reflect = |v: Vec2| u * (2.0 * v.dot(u)) - v;
                d.points = d.points.iter().map(|p| image(s, *p)).collect();
                d.start_tangent = d.start_tangent.map(reflect);
                d.end_tangent = d.end_tangent.map(reflect);
                let k = CurveKind::Spline {
                    start: image(s, start),
                    end: image(s, end),
                };
                spline_copy = Some(d);
                k
            }
            CurveKind::Line { a, b } => {
                let (ma, mb) = (image(s, a), image(s, b));
                if ma == a && mb == b {
                    // On the mirror line: its own image.
                    continue;
                }
                CurveKind::Line { a: ma, b: mb }
            }
            CurveKind::Circle { center, radius } => CurveKind::Circle {
                center: image(s, center),
                radius,
            },
            // Mirroring turns an arc around: counter-clockwise from the image of its end.
            CurveKind::Arc { center, start, end } => CurveKind::Arc {
                center: image(s, center),
                start: image(s, end),
                end: image(s, start),
            },
            // Mirroring turns the minor axis to the major axis's other side: the same ellipse.
            CurveKind::Ellipse {
                center,
                major,
                minor,
            } => CurveKind::Ellipse {
                center: image(s, center),
                major: image(s, major),
                minor,
            },
            CurveKind::EllipseOffset {
                center,
                major,
                minor,
                distance,
            } => CurveKind::EllipseOffset {
                center: image(s, center),
                major: image(s, major),
                minor,
                distance,
            },
            // The same ellipse, turned around like an arc.
            CurveKind::EllipseArc {
                center,
                major,
                minor,
                start,
                end,
            } => CurveKind::EllipseArc {
                center: image(s, center),
                major: image(s, major),
                minor,
                start: image(s, end),
                end: image(s, start),
            },
            CurveKind::Bezier { a, c1, c2, b } => {
                if let Some(d) = s.beziers.get(c).cloned() {
                    bezier_copy = Some(d.iter().map(|p| image(s, *p)).collect::<Vec<_>>());
                }
                CurveKind::Bezier {
                    a: image(s, a),
                    c1: image(s, c1),
                    c2: image(s, c2),
                    b: image(s, b),
                }
            }
        };
        let copy = s.curves.insert(Curve {
            kind,
            construction: curve.construction,
        });
        if let Some(d) = spline_copy {
            s.splines.insert(copy, d);
        }
        if let Some(d) = bezier_copy {
            s.beziers.insert(copy, d);
        }
        s.add_constraint(ConstraintOf::SymmetricCurves(
            CurveRef::Curve(c),
            CurveRef::Curve(copy),
            axis,
        ));
        out.push((c, copy));
    }
    if out.is_empty() {
        return Err("nothing to mirror".into());
    }
    Ok(out)
}

/// A free end (used by one curve only) of a line or arc, not being mirrored, whose carrier
/// passes through `m` and which is near it (within a quarter of the curve's size).
fn free_end_near(s: &Sketch, m: Vec2, skip: &[CurveId], axis: CurveRef) -> Option<PointId> {
    let tol = 1e-6 * (1.0 + m.length());
    let mut best: Option<(PointId, f64)> = None;
    for (k, c) in &s.curves {
        if skip.contains(&k) || CurveRef::Curve(k) == axis {
            continue;
        }
        let (on_carrier, size) = match c.kind {
            CurveKind::Line { a, b } => {
                let (pa, pb) = (s.pos(a), s.pos(b));
                let f = crate::dimension::foot(m, pa, pb);
                (f.distance(m) < tol, pa.distance(pb))
            }
            CurveKind::Arc { .. } => match s.arc_geom(k) {
                Some(g) => ((m.distance(g.center) - g.radius).abs() < tol, g.radius),
                None => continue,
            },
            CurveKind::Circle { .. }
            | CurveKind::Ellipse { .. }
            | CurveKind::EllipseOffset { .. }
            | CurveKind::EllipseArc { .. }
            | CurveKind::Spline { .. }
            | CurveKind::Bezier { .. } => continue,
        };
        if !on_carrier {
            continue;
        }
        let Some((a, b)) = s.curve_ends(k) else {
            continue;
        };
        for e in [a, b] {
            let d = s.pos(e).distance(m);
            if s.curves_at(e).count() == 1 && d < 0.25 * size && best.is_none_or(|(_, bd)| d < bd) {
                best = Some((e, d));
            }
        }
    }
    best.map(|(e, _)| e)
}

/// The chain through `curve`: the lines and arcs joined end to end with it (through points
/// where exactly two of them meet), in order, each with whether it runs backwards (from its
/// end to its start). A circle is a chain of its own. Also returns true if the chain is closed.
/// Ends at the same place join even as separate points (used part edges keep their own points,
/// so a used loop is one chain, to offset say).
pub fn chain_of(s: &Sketch, curve: CurveId) -> (Vec<(CurveId, bool)>, bool) {
    let Some(c0) = s.curves.get(curve) else {
        return (Vec::new(), false);
    };
    let Some((a0, b0)) = s.curve_ends(curve) else {
        return (vec![(curve, false)], true);
    };
    let construction = c0.construction;
    let joined = |p: PointId, q: PointId| p == q || s.pos(p).distance(s.pos(q)) < 1e-7;
    // The single other chain curve at a point, if exactly one continues there: it, and whether
    // it is its end (not its start) that is there.
    let next_at = |p: PointId, from: CurveId| -> Option<(CurveId, bool)> {
        let others: Vec<(CurveId, bool)> = s
            .curves
            .iter()
            .filter(|(k, c)| *k != from && c.construction == construction)
            .filter_map(|(k, _)| {
                let (x, y) = s.curve_ends(k)?;
                if joined(x, p) {
                    Some((k, false))
                } else if joined(y, p) {
                    Some((k, true))
                } else {
                    None
                }
            })
            .collect();
        (others.len() == 1).then(|| others[0])
    };
    // Walk forward from the end, then backward from the start.
    let mut forward: Vec<(CurveId, bool)> = vec![(curve, false)];
    let (mut at, mut from) = (b0, curve);
    let mut closed = false;
    while let Some((k, at_end)) = next_at(at, from) {
        if k == curve {
            closed = true;
            break;
        }
        if forward.iter().any(|(x, _)| *x == k) {
            break;
        }
        let (x, y) = s.curve_ends(k).unwrap_or((at, at));
        // Its end is here: it runs backwards to carry on.
        forward.push((k, at_end));
        at = if at_end { x } else { y };
        from = k;
    }
    if closed {
        return (forward, true);
    }
    let mut backward: Vec<(CurveId, bool)> = Vec::new();
    let (mut at, mut from) = (a0, curve);
    while let Some((k, at_end)) = next_at(at, from) {
        if k == curve || forward.iter().chain(&backward).any(|(x, _)| *x == k) {
            break;
        }
        let (x, y) = s.curve_ends(k).unwrap_or((at, at));
        // Walking backwards: the curve should end where we are to run forwards.
        let reversed = !at_end;
        backward.push((k, reversed));
        at = if reversed { y } else { x };
        from = k;
    }
    backward.reverse();
    backward.extend(forward);
    (backward, false)
}

/// One offset piece before it is added to the sketch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OffsetShape {
    /// From the start to the end of the chain's direction of travel.
    Line(Vec2, Vec2),
    /// Counter-clockwise, around the source's center point.
    Arc {
        center: PointId,
        geom: ArcGeom,
    },
    Circle {
        center: PointId,
        radius: f64,
    },
    /// An ellipse offset (P3.7): the ellipse with the source's center and major point and this
    /// minor radius, `distance` outside it.
    Ellipse {
        center: PointId,
        major: PointId,
        minor: f64,
        distance: f64,
    },
}

impl OffsetShape {
    /// Points along it (for previews).
    pub fn polyline(&self, s: &Sketch) -> Vec<Vec2> {
        match *self {
            OffsetShape::Line(a, b) => vec![a, b],
            OffsetShape::Arc { geom, .. } => geom.tessellate(std::f64::consts::PI / 90.0, 8),
            OffsetShape::Circle { center, radius } => ArcGeom {
                center: s.pos(center),
                radius,
                start_angle: 0.0,
                sweep: std::f64::consts::TAU,
            }
            .tessellate(std::f64::consts::PI / 90.0, 16),
            OffsetShape::Ellipse {
                center,
                major,
                minor,
                distance,
            } => crate::geom::EllipseGeom::new(s.pos(center), s.pos(major), minor)
                .with_offset(distance)
                .tessellate(std::f64::consts::PI / 90.0, 16),
        }
    }
}

/// The offset of a chain (from [`chain_of`]) by `distance`, to the left of its direction of
/// travel (or the right): one shape per piece, with neighbouring pieces meeting where their
/// offsets cross (or touch).
pub fn offset_geometry(
    s: &Sketch,
    chain: &[(CurveId, bool)],
    distance: f64,
    left: bool,
) -> Result<Vec<OffsetShape>, String> {
    if !(distance.is_finite() && distance > 0.0) {
        return Err("an offset must be positive".into());
    }
    let side = if left { distance } else { -distance };
    let mut out: Vec<OffsetShape> = Vec::new();
    for &(c, reversed) in chain {
        let curve = s.curves.get(c).ok_or("the curve is gone")?;
        out.push(match curve.kind {
            CurveKind::Line { a, b } => {
                let (p, q) = if reversed {
                    (s.pos(b), s.pos(a))
                } else {
                    (s.pos(a), s.pos(b))
                };
                let n = (q - p).normalize().perp();
                OffsetShape::Line(p + n * side, q + n * side)
            }
            CurveKind::Arc { center, .. } => {
                let g = s.arc_geom(c).ok_or("not an arc")?;
                // Running counter-clockwise, left is toward the center.
                let r = if reversed {
                    g.radius + side
                } else {
                    g.radius - side
                };
                if r <= 1e-9 {
                    return Err("the offset is larger than the arc's radius".into());
                }
                OffsetShape::Arc {
                    center,
                    geom: ArcGeom { radius: r, ..g },
                }
            }
            CurveKind::Circle { center, radius } => {
                let r = if reversed {
                    radius + side
                } else {
                    radius - side
                };
                if r <= 1e-9 {
                    return Err("the offset is larger than the circle's radius".into());
                }
                OffsetShape::Circle { center, radius: r }
            }
            // P3.7: an ellipse's offset is an offset curve of the same ellipse (not an ellipse);
            // offsetting an offset ellipse offsets that ellipse further.
            CurveKind::Ellipse {
                center,
                major,
                minor,
            }
            | CurveKind::EllipseOffset {
                center,
                major,
                minor,
                ..
            } => {
                let d0 = match curve.kind {
                    CurveKind::EllipseOffset { distance, .. } => distance,
                    _ => 0.0,
                };
                // The parameter runs counter-clockwise for a positive minor radius; left of a
                // counter-clockwise run is inside.
                let ccw = minor > 0.0;
                let d = if ccw != reversed {
                    d0 - side
                } else {
                    d0 + side
                };
                let g = crate::geom::EllipseGeom::new(s.pos(center), s.pos(major), minor)
                    .with_offset(d);
                if !g.offset_is_smooth() {
                    return Err(
                        "the offset is larger than the ellipse's smallest radius of curvature"
                            .into(),
                    );
                }
                OffsetShape::Ellipse {
                    center,
                    major,
                    minor,
                    distance: d,
                }
            }
            CurveKind::Spline { .. } => return Err("a spline can't be offset yet".into()),
            CurveKind::Bezier { .. } => return Err("a Bézier curve can't be offset".into()),
            CurveKind::EllipseArc { .. } => {
                return Err("an elliptical arc can't be offset yet".into());
            }
        });
    }
    // Where consecutive pieces meet (chains of lines and arcs).
    let n = out.len();
    let closed = n > 1 && {
        let first = s.curve_ends(chain[0].0);
        let last = s.curve_ends(chain[n - 1].0);
        let start_of =
            |e: Option<(PointId, PointId)>, rev: bool| e.map(|(a, b)| if rev { b } else { a });
        let end_of =
            |e: Option<(PointId, PointId)>, rev: bool| e.map(|(a, b)| if rev { a } else { b });
        // (The same point, or separate ones at the same place: a used loop.)
        match (start_of(first, chain[0].1), end_of(last, chain[n - 1].1)) {
            (Some(p), Some(q)) => p == q || s.pos(p).distance(s.pos(q)) < 1e-7,
            _ => false,
        }
    };
    let joints = if closed { n } else { n.saturating_sub(1) };
    for i in 0..joints {
        let j = (i + 1) % n;
        // Lines already follow chain traversal, but arcs retain their stored CCW
        // direction. A reversed arc enters at its end and leaves at its start.
        let reversed_i = chain[i].1 && matches!(out[i], OffsetShape::Arc { .. });
        let reversed_j = chain[j].1 && matches!(out[j], OffsetShape::Arc { .. });
        let end_i = if reversed_i {
            start_of_shape(&out[i], s)
        } else {
            end_of_shape(&out[i], s)
        };
        let start_j = if reversed_j {
            end_of_shape(&out[j], s)
        } else {
            start_of_shape(&out[j], s)
        };
        let (Some(e), Some(st)) = (end_i, start_j) else {
            continue;
        };
        let meet = if e.distance(st) < 1e-9 {
            e
        } else {
            meeting_point(s, &out[i], &out[j], e.midpoint(st)).unwrap_or(e.midpoint(st))
        };
        if reversed_i {
            set_start(&mut out[i], s, meet);
        } else {
            set_end(&mut out[i], s, meet);
        }
        if reversed_j {
            set_end(&mut out[j], s, meet);
        } else {
            set_start(&mut out[j], s, meet);
        }
    }
    Ok(out)
}

fn start_of_shape(sh: &OffsetShape, _s: &Sketch) -> Option<Vec2> {
    match *sh {
        OffsetShape::Line(a, _) => Some(a),
        OffsetShape::Arc { geom, .. } => Some(geom.start()),
        OffsetShape::Circle { .. } | OffsetShape::Ellipse { .. } => None,
    }
}

fn end_of_shape(sh: &OffsetShape, _s: &Sketch) -> Option<Vec2> {
    match *sh {
        OffsetShape::Line(_, b) => Some(b),
        OffsetShape::Arc { geom, .. } => Some(geom.end()),
        OffsetShape::Circle { .. } | OffsetShape::Ellipse { .. } => None,
    }
}

/// Where two offset pieces' carriers cross, nearest `near`.
fn meeting_point(s: &Sketch, a: &OffsetShape, b: &OffsetShape, near: Vec2) -> Option<Vec2> {
    enum C {
        L(Vec2, Vec2),
        O(Vec2, f64),
    }
    let carrier = |sh: &OffsetShape| match *sh {
        OffsetShape::Line(p, q) => Some(C::L(p, (q - p).normalize())),
        OffsetShape::Arc { geom, .. } => Some(C::O(geom.center, geom.radius)),
        OffsetShape::Circle { center, radius } => Some(C::O(s.pos(center), radius)),
        OffsetShape::Ellipse { .. } => None,
    };
    let pts: Vec<Vec2> = match (carrier(a)?, carrier(b)?) {
        (C::L(p, d), C::L(q, e)) => line_line(p, d, q, e).into_iter().collect(),
        (C::L(p, d), C::O(c, r)) | (C::O(c, r), C::L(p, d)) => line_circle(p, d, c, r),
        (C::O(c0, r0), C::O(c1, r1)) => circle_circle(c0, r0, c1, r1),
    };
    pts.into_iter()
        .min_by(|x, y| x.distance(near).total_cmp(&y.distance(near)))
}

fn set_start(sh: &mut OffsetShape, _s: &Sketch, p: Vec2) {
    match sh {
        OffsetShape::Line(a, _) => *a = p,
        OffsetShape::Arc { geom, .. } => {
            let a0 = geom.start_angle;
            let a1 = a0 + geom.sweep;
            let new0 = (p - geom.center).angle();
            let sweep = crate::geom::norm_angle(a1 - new0);
            geom.start_angle = new0;
            geom.sweep = if sweep < 1e-9 {
                std::f64::consts::TAU
            } else {
                sweep
            };
        }
        OffsetShape::Circle { .. } | OffsetShape::Ellipse { .. } => {}
    }
}

fn set_end(sh: &mut OffsetShape, _s: &Sketch, p: Vec2) {
    match sh {
        OffsetShape::Line(_, b) => *b = p,
        OffsetShape::Arc { geom, .. } => {
            let new1 = (p - geom.center).angle();
            let sweep = crate::geom::norm_angle(new1 - geom.start_angle);
            geom.sweep = if sweep < 1e-9 {
                std::f64::consts::TAU
            } else {
                sweep
            };
        }
        OffsetShape::Circle { .. } | OffsetShape::Ellipse { .. } => {}
    }
}

/// How [`offset`] copies a chain, besides its side and distance (#802). The default is the
/// plain one-sided offset whose copies take their sources' construction flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OffsetOptions {
    /// Offsets the chain to both sides by the one distance. The side the offset is asked for
    /// (`left`, in the tool the side the pointer is on, where the dimension's label goes)
    /// holds the driving dimension; the other side's copies are tied to it with
    /// [`ConstraintOf::EqualOffset`], so editing the dimension moves both sides.
    pub symmetric: bool,
    /// Makes the copies construction geometry whatever their sources are (off: each copy is
    /// construction if its source is).
    pub construction: bool,
}

/// Adds the offset of a chain to the sketch (see [`offset_geometry`]) with its constraints and
/// its driving offset dimension (`label`: the dimension's `offset` and `along`). With
/// [`OffsetOptions::symmetric`] the other side is added too, held at the same distance; an
/// offset either side can't take refuses both. Returns the new curves in chain order, the
/// `left` side's first.
pub fn offset(
    s: &mut Sketch,
    chain: &[(CurveId, bool)],
    distance: f64,
    left: bool,
    label: (f64, f64),
    options: OffsetOptions,
) -> Result<Vec<CurveId>, String> {
    let mut sides = vec![offset_geometry(s, chain, distance, left)?];
    if options.symmetric {
        // (Said so: the side refused may not be the one the pointer is on.)
        let other = offset_geometry(s, chain, distance, !left)
            .map_err(|e| format!("on the other side, {e}"))?;
        sides.push(other);
    }
    if sides[0].is_empty() {
        return Err("nothing to offset".into());
    }
    let mut made: Vec<CurveId> = Vec::new();
    for shapes in &sides {
        made.extend(add_offset_side(s, chain, shapes, options.construction));
    }
    // Every piece but the first (both sides') keeps the first piece's distance. (Each side
    // has one copy per piece of the chain, in its order.)
    debug_assert_eq!(made.len(), chain.len() * sides.len());
    let lead = (chain[0].0, made[0]);
    for (&(src, _), &id) in chain.iter().cycle().zip(&made).skip(1) {
        s.add_constraint(ConstraintOf::EqualOffset(
            CurveRef::Curve(lead.0),
            CurveRef::Curve(lead.1),
            CurveRef::Curve(src),
            CurveRef::Curve(id),
        ));
    }
    let dim = Dimension {
        kind: DimensionKind::Offset {
            source: lead.0,
            target: lead.1,
        },
        value: distance,
        offset: label.0,
        along: label.1,
        driven: false,
    };
    s.dimensions.insert(dim);
    Ok(made)
}

/// Adds one side of an offset ([`offset_geometry`]'s `shapes` for `chain`): the copies, their
/// corners shared, each line Parallel to its source. Returns the copies in chain order.
fn add_offset_side(
    s: &mut Sketch,
    chain: &[(CurveId, bool)],
    shapes: &[OffsetShape],
    construction: bool,
) -> Vec<CurveId> {
    let mut made: Vec<CurveId> = Vec::new();
    // Joints are shared: the end of one piece is the start of the next.
    let point = |s: &mut Sketch, p: Vec2| -> PointId {
        s.point_at(p, MERGE_EPS).unwrap_or_else(|| s.add_point(p))
    };
    for (&(src, reversed), shape) in chain.iter().zip(shapes) {
        let construction = construction || s.curves.get(src).is_some_and(|c| c.construction);
        let kind = match *shape {
            OffsetShape::Line(a, b) => {
                let (pa, pb) = (point(s, a), point(s, b));
                // Stored the way the source runs.
                if reversed {
                    CurveKind::Line { a: pb, b: pa }
                } else {
                    CurveKind::Line { a: pa, b: pb }
                }
            }
            OffsetShape::Arc { center, geom } => {
                let (st, en) = (point(s, geom.start()), point(s, geom.end()));
                CurveKind::Arc {
                    center,
                    start: st,
                    end: en,
                }
            }
            OffsetShape::Circle { center, radius } => CurveKind::Circle { center, radius },
            OffsetShape::Ellipse {
                center,
                major,
                minor,
                distance,
            } => CurveKind::EllipseOffset {
                center,
                major,
                minor,
                distance,
            },
        };
        let id = s.curves.insert(Curve { kind, construction });
        if matches!(kind, CurveKind::Line { .. }) {
            s.add_constraint(ConstraintOf::Parallel(
                CurveRef::Curve(src),
                CurveRef::Curve(id),
            ));
        }
        made.push(id);
    }
    made
}

/// Scales the whole sketch about `center` by `factor`: points, circle radii and where the
/// dimension labels sit. Dimension values are left as they are (the caller sets the one it
/// scales to).
pub fn scale(s: &mut Sketch, center: Vec2, factor: f64) -> Result<(), String> {
    if !(factor.is_finite() && factor > 0.0) {
        return Err("a scale must be positive".into());
    }
    for p in s.points.values_mut() {
        p.pos = center + (p.pos - center) * factor;
    }
    for c in s.curves.values_mut() {
        if let Some(r) = c.kind.scalar() {
            c.kind.set_scalar(r * factor);
        }
    }
    // (Lengths per unit parameter: unscaled, an open spline's ends would change shape.)
    for d in s.splines.values_mut() {
        d.start_tangent = d.start_tangent.map(|t| t * factor);
        d.end_tangent = d.end_tangent.map(|t| t * factor);
    }
    let radial: Vec<bool> = s.dimensions.values().map(|d| d.kind.radial(s)).collect();
    for (d, radial) in s.dimensions.values_mut().zip(radial) {
        match d.kind {
            // The offset is the leader's angle: only the label's distance scales.
            DimensionKind::Diameter { .. }
            | DimensionKind::Radius { .. }
            | DimensionKind::EllipseRadius { .. }
            | DimensionKind::Sides { .. } => d.along *= factor,
            // The offset is the radius of the dimension arc.
            DimensionKind::Angle { .. }
            | DimensionKind::ArcLength { .. }
            | DimensionKind::ArcAngle { .. } => d.offset *= factor,
            _ if radial => d.along *= factor,
            _ => {
                d.offset *= factor;
                d.along *= factor;
            }
        }
    }
    Ok(())
}

/// The edit that gives dimension `id` the value `value`. For a sketch's first dimension
/// (`first`: the one just placed when the sketch had none), the whole sketch is scaled to it as
/// well (S13.3: "the first dimension scales the whole sketch"), in the same step, about
/// [`scale_center`]. Not when something in the sketch is fixed (a Fix, or a curve Used from
/// outside the sketch, which can't move), or for an angle.
pub fn set_value_op(
    s: &Sketch,
    id: crate::DimensionId,
    value: f64,
    first: bool,
) -> crate::SketchOp {
    let set = crate::SketchOp::SetDimensionValue { id, value };
    let Some(d) = s.dimensions.get(id) else {
        return set;
    };
    let fixed = s.constraints.values().any(|c| {
        matches!(
            c,
            ConstraintOf::FixPoint(_) | ConstraintOf::FixCurve(_) | ConstraintOf::Use(..)
        )
    });
    let measured = crate::dimension::measure(s, d.kind).unwrap_or(0.0);
    if !first || fixed || d.kind.quantity() != crate::units::Quantity::Length || measured <= 1e-9 {
        return set;
    }
    // (A negative first value: its size scales, the value itself flips the side, #96.)
    let factor = value.abs() / measured;
    if (factor - 1.0).abs() < 1e-12 {
        return set;
    }
    let center = scale_center(s, &d.kind);
    crate::SketchOp::Batch(vec![set, crate::SketchOp::Scale { center, factor }])
}

/// Where the first dimension scales a sketch about: the origin if the sketch is attached to it
/// (a constraint to the origin or a plane axis), otherwise the dimension's first point (or its
/// circle's center).
pub fn scale_center(s: &Sketch, d: &DimensionKind) -> Vec2 {
    let attached = s.constraints.values().any(|c| {
        c.points().contains(&PointRef::Origin)
            || c.curves()
                .iter()
                .any(|r| matches!(r, CurveRef::XAxis | CurveRef::YAxis))
    }) || matches!(
        d,
        DimensionKind::PointLine {
            p: PointRef::Origin,
            ..
        } | DimensionKind::PointLine {
            line: CurveRef::XAxis | CurveRef::YAxis,
            ..
        }
    );
    if attached {
        return Vec2::ZERO;
    }
    if let Some(p) = d.points().first() {
        return s.pos(*p);
    }
    for c in d.curves() {
        match s.curves.get(c).map(|c| c.kind) {
            Some(
                CurveKind::Circle { center, .. }
                | CurveKind::Arc { center, .. }
                | CurveKind::Ellipse { center, .. }
                | CurveKind::EllipseOffset { center, .. }
                | CurveKind::EllipseArc { center, .. },
            ) => {
                return s.pos(center);
            }
            Some(
                CurveKind::Line { a, .. }
                | CurveKind::Spline { start: a, .. }
                | CurveKind::Bezier { a, .. },
            ) => return s.pos(a),
            None => {}
        }
    }
    Vec2::ZERO
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solve::{self, Status};
    use crate::{SketchOp, geom::ArcGeom};

    fn v(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    /// Holds a curve where it is (so the solver moves the others).
    fn fix(s: &mut Sketch, c: CurveId) {
        s.add_constraint(ConstraintOf::FixCurve(CurveRef::Curve(c)));
    }

    fn line(s: &mut Sketch, a: Vec2, b: Vec2, construction: bool) -> CurveId {
        SketchOp::AddPolyline {
            points: vec![a, b],
            closed: false,
            construction,
            label: "Add line",
        }
        .apply(s)
        .unwrap();
        let (pa, pb) = (s.point_at(a, 1e-9).unwrap(), s.point_at(b, 1e-9).unwrap());
        s.curves
            .keys()
            .find(|k| s.curve_ends(*k) == Some((pa, pb)))
            .unwrap()
    }

    #[test]
    fn mirror_copies_follow_their_sources() {
        let mut s = Sketch::new();
        let axis = line(&mut s, v(0.0, -50.0), v(0.0, 50.0), true);
        fix(&mut s, axis);
        let l = line(&mut s, v(10.0, 0.0), v(30.0, 20.0), false);
        SketchOp::AddArc {
            center: v(20.0, -20.0),
            start: v(30.0, -20.0),
            end: v(20.0, -10.0),
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let arc = s.curves.keys().find(|k| s.arc_geom(*k).is_some()).unwrap();
        SketchOp::Mirror {
            axis: CurveRef::Curve(axis),
            curves: vec![l, arc],
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.curves.len(), 5);
        assert_eq!(
            s.constraints
                .values()
                .filter(|c| matches!(c, ConstraintOf::SymmetricCurves(..)))
                .count(),
            2
        );
        // The copies are the mirror images.
        assert!(s.point_at(v(-10.0, 0.0), 1e-9).is_some());
        assert!(s.point_at(v(-30.0, 20.0), 1e-9).is_some());
        let copy_arc = s
            .curves
            .keys()
            .filter(|k| *k != arc)
            .find(|k| s.arc_geom(*k).is_some())
            .unwrap();
        let g = s.arc_geom(copy_arc).unwrap();
        assert!(g.center.distance(v(-20.0, -20.0)) < 1e-9);
        assert!((g.sweep - std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        // Moving the source moves the copy (the Symmetric constraint).
        let p = s.point_at(v(30.0, 20.0), 1e-9).unwrap();
        SketchOp::MovePoints {
            moves: vec![(p, v(40.0, 25.0))],
        }
        .apply(&mut s)
        .unwrap();
        let moved = s.pos(p);
        let (a, b) = s.curve_ends(l).unwrap();
        let other = if a == p { b } else { a };
        let image = |q: Vec2| v(-q.x, q.y);
        assert!(s.point_at(image(moved), 1e-6).is_some(), "{moved:?}");
        assert!(s.point_at(image(s.pos(other)), 1e-6).is_some());
        // Undoable as one step through the command layer is tested in cadrs_core; here: the
        // arc copy's radius follows too.
        let g2 = s.arc_geom(copy_arc).unwrap();
        assert!((g2.radius - s.arc_geom(arc).unwrap().radius).abs() < 1e-6);
    }

    #[test]
    fn mirroring_again_stacks_no_copies() {
        let mut s = Sketch::new();
        let axis = line(&mut s, v(0.0, -50.0), v(0.0, 50.0), true);
        let l = line(&mut s, v(10.0, 0.0), v(30.0, 20.0), false);
        let m = SketchOp::Mirror {
            axis: CurveRef::Curve(axis),
            curves: vec![l],
        };
        m.apply(&mut s).unwrap();
        let copy = s.curves.keys().find(|k| *k != axis && *k != l).unwrap();
        let (curves, constraints) = (s.curves.len(), s.constraints.len());
        // The source, its copy, or both: nothing to mirror.
        for again in [vec![l], vec![copy], vec![l, copy]] {
            assert!(
                SketchOp::Mirror {
                    axis: CurveRef::Curve(axis),
                    curves: again
                }
                .apply(&mut s.clone())
                .is_err()
            );
        }
        // A new curve among them is still mirrored, on its own.
        let n = line(&mut s, v(5.0, 30.0), v(15.0, 40.0), false);
        SketchOp::Mirror {
            axis: CurveRef::Curve(axis),
            curves: vec![l, copy, n],
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.curves.len(), curves + 2);
        assert_eq!(s.constraints.len(), constraints + 1);
    }

    #[test]
    fn mirror_in_a_plane_axis() {
        // #31: an edge-on default plane (the sketch Y axis) as the mirror line.
        let mut s = Sketch::new();
        let l = line(&mut s, v(10.0, 0.0), v(30.0, 20.0), false);
        SketchOp::Mirror {
            axis: CurveRef::YAxis,
            curves: vec![l],
        }
        .apply(&mut s)
        .unwrap();
        let copy = s.curves.keys().find(|k| *k != l).unwrap();
        let (a, b) = s.curve_ends(copy).unwrap();
        let mut ends = [s.pos(a), s.pos(b)];
        ends.sort_by(|p, q| p.y.total_cmp(&q.y));
        assert!(ends[0].distance(v(-10.0, 0.0)) < 1e-9 && ends[1].distance(v(-30.0, 20.0)) < 1e-9);
        assert!(s.constraints.values().any(|c| *c
            == ConstraintOf::SymmetricCurves(
                CurveRef::Curve(l),
                CurveRef::Curve(copy),
                CurveRef::YAxis
            )));
        // The copy follows its source.
        let end = s.point_at(v(30.0, 20.0), 1e-9).unwrap();
        SketchOp::MovePoints {
            moves: vec![(end, v(40.0, 25.0))],
        }
        .apply(&mut s)
        .unwrap();
        let p = s.pos(end);
        assert!(
            [a, b]
                .iter()
                .any(|q| s.pos(*q).distance(v(-p.x, p.y)) < 1e-6)
        );
    }

    #[test]
    fn plane_axes_are_line_picks_for_constraints() {
        use crate::SketchEntity as E;
        use crate::constraint::{ConstraintKind, Fit, fit};
        let mut s = Sketch::new();
        let l1 = line(&mut s, v(2.0, 1.0), v(5.0, 5.0), false);
        let l2 = line(&mut s, v(-2.0, 1.0), v(-6.0, 5.0), false);
        let Fit::Complete(cs) = fit(
            ConstraintKind::Symmetric,
            &s,
            &[E::YAxis, E::Curve(l1), E::Curve(l2)],
        ) else {
            panic!("symmetric about the Y axis")
        };
        assert_eq!(
            cs,
            vec![ConstraintOf::SymmetricCurves(
                CurveRef::Curve(l1),
                CurveRef::Curve(l2),
                CurveRef::YAxis
            )]
        );
        assert!(matches!(
            fit(ConstraintKind::Parallel, &s, &[E::Curve(l1), E::XAxis]),
            Fit::Complete(_)
        ));
    }

    #[test]
    fn mirror_shares_points_on_the_axis_and_existing_points() {
        let mut s = Sketch::new();
        let axis = line(&mut s, v(0.0, 0.0), v(0.0, 100.0), true);
        // A base half-line from the axis, and a side line up from its end.
        let base = line(&mut s, v(0.0, 0.0), v(-60.0, 0.0), false);
        let side = line(&mut s, v(-60.0, 0.0), v(-60.0, 50.0), false);
        // A point already where the side's top mirrors to.
        let lone = line(&mut s, v(60.0, 50.0), v(80.0, 90.0), false);
        let before = s.points.len();
        SketchOp::Mirror {
            axis: CurveRef::Curve(axis),
            curves: vec![base, side],
        }
        .apply(&mut s)
        .unwrap();
        // Only (60, 0) is new: (0, 0) is on the axis and (60, 50) existed.
        assert_eq!(s.points.len(), before + 1);
        let origin = s.point_at(v(0.0, 0.0), 1e-9).unwrap();
        assert_eq!(s.curves_at(origin).count(), 3);
        let top = s.point_at(v(60.0, 50.0), 1e-9).unwrap();
        assert!(s.curves_at(top).count() == 2 && s.curve_points(lone).contains(&top));
        // A closed outline: base, sides and copies plus a top line make a region.
        assert!(solve::conflicts(&s).is_empty());
    }

    #[test]
    fn symmetric_constraint_solves_points_and_circles() {
        let mut s = Sketch::new();
        let axis = line(&mut s, v(0.0, 0.0), v(10.0, 10.0), false);
        fix(&mut s, axis);
        let a = s.add_point(v(5.0, 0.0));
        let b = s.add_point(v(1.0, 3.0));
        s.add_constraint(ConstraintOf::SymmetricPoints(
            PointRef::Point(a),
            PointRef::Point(b),
            CurveRef::Curve(axis),
        ));
        SketchOp::AddCircle {
            center: v(20.0, 5.0),
            radius: 3.0,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        SketchOp::AddCircle {
            center: v(4.0, 18.0),
            radius: 5.0,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let circles: Vec<CurveId> = s
            .curves
            .iter()
            .filter(|(_, c)| matches!(c.kind, CurveKind::Circle { .. }))
            .map(|(k, _)| k)
            .collect();
        SketchOp::AddConstraint {
            constraints: vec![ConstraintOf::SymmetricCurves(
                CurveRef::Curve(circles[0]),
                CurveRef::Curve(circles[1]),
                CurveRef::Curve(axis),
            )],
            label: "Add symmetric",
        }
        .apply(&mut s)
        .unwrap();
        let (l0, l1) = crate::dimension::line_ends(&s, CurveRef::Curve(axis)).unwrap();
        let (pa, pb) = (s.pos(a), s.pos(b));
        assert!(
            mirror_point(pa, l0, l1).distance(pb) < 1e-7,
            "{pa:?} {pb:?}"
        );
        let geo = |c: CurveId| match s.curves[c].kind {
            CurveKind::Circle { center, radius } => (s.pos(center), radius),
            _ => unreachable!(),
        };
        let ((c0, r0), (c1, r1)) = (geo(circles[0]), geo(circles[1]));
        assert!(mirror_point(c0, l0, l1).distance(c1) < 1e-7);
        assert!((r0 - r1).abs() < 1e-7);
        assert!(solve::conflicts(&s).is_empty());
    }

    #[test]
    fn symmetric_fit_takes_the_axis_first_or_anywhere() {
        use crate::SketchEntity as E;
        use crate::constraint::{ConstraintKind, Fit, fit};
        let mut s = Sketch::new();
        let axis = line(&mut s, v(0.0, 0.0), v(0.0, 10.0), false);
        fix(&mut s, axis);
        let l1 = line(&mut s, v(2.0, 0.0), v(5.0, 5.0), false);
        let l2 = line(&mut s, v(-2.0, 0.0), v(-6.0, 5.0), false);
        let p = s.add_point(v(3.0, 3.0));
        let k = ConstraintKind::Symmetric;
        assert_eq!(fit(k, &s, &[E::Curve(axis)]), Fit::Partial);
        assert_eq!(fit(k, &s, &[E::Curve(axis), E::Curve(l1)]), Fit::Partial);
        assert!(matches!(
            fit(k, &s, &[E::Curve(axis), E::Curve(l1), E::Curve(l2)]),
            Fit::Complete(_)
        ));
        // A line and a point are not the same type, whichever line is the axis. A point first
        // waits for its pair and the axis (the axis may come in any position, #798).
        assert_eq!(
            fit(k, &s, &[E::Curve(axis), E::Curve(l1), E::Point(p)]),
            Fit::Invalid
        );
        assert_eq!(fit(k, &s, &[E::Point(p)]), Fit::Partial);
        // Solving two lines symmetric.
        let Fit::Complete(cs) = fit(k, &s, &[E::Curve(axis), E::Curve(l1), E::Curve(l2)]) else {
            unreachable!()
        };
        SketchOp::AddConstraint {
            constraints: cs,
            label: "Add symmetric",
        }
        .apply(&mut s)
        .unwrap();
        let (a1, b1) = s.curve_ends(l1).unwrap();
        for q in [a1, b1] {
            let m = mirror_point(s.pos(q), v(0.0, 0.0), v(0.0, 10.0));
            assert!(
                s.curve_points(l2)
                    .iter()
                    .any(|x| s.pos(*x).distance(m) < 1e-7)
            );
        }
    }

    #[test]
    fn offset_line_arc_circle_and_flip() {
        // A line: offset to the left (up for a line running +X), then to the right.
        let mut s = Sketch::new();
        let l = line(&mut s, v(0.0, 0.0), v(40.0, 0.0), false);
        fix(&mut s, l);
        let chain = chain_of(&s, l).0;
        let up = offset_geometry(&s, &chain, 5.0, true).unwrap();
        assert_eq!(up, vec![OffsetShape::Line(v(0.0, 5.0), v(40.0, 5.0))]);
        let down = offset_geometry(&s, &chain, 5.0, false).unwrap();
        assert_eq!(down, vec![OffsetShape::Line(v(0.0, -5.0), v(40.0, -5.0))]);
        SketchOp::Offset {
            chain: chain.clone(),
            distance: 7.0,
            left: false,
            label: (3.0, 0.0),
            symmetric: false,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        assert!(s.point_at(v(0.0, -7.0), 1e-9).is_some());
        let d = s.dimensions.values().next().unwrap();
        assert!(matches!(d.kind, DimensionKind::Offset { .. }));
        assert!((crate::dimension::measure(&s, d.kind).unwrap() - 7.0).abs() < 1e-9);
        // Changing the distance moves the offset line (it stays parallel).
        let id = s.dimensions.keys().next().unwrap();
        SketchOp::SetDimensionValue { id, value: 12.0 }
            .apply(&mut s)
            .unwrap();
        let copy = s.curves.keys().find(|k| *k != l).unwrap();
        let (a, b) = s.curve_ends(copy).unwrap();
        assert!((s.pos(a).y + 12.0).abs() < 1e-7 && (s.pos(b).y + 12.0).abs() < 1e-7);

        // An arc offset inward keeps its center and angles; a circle outward.
        let mut s = Sketch::new();
        SketchOp::AddArc {
            center: v(0.0, 200.0),
            start: v(75.0, 200.0),
            end: v(-75.0, 200.0),
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let arc = s.curves.keys().next().unwrap();
        let chain = chain_of(&s, arc).0;
        // Running counter-clockwise, left is toward the center.
        SketchOp::Offset {
            chain,
            distance: 40.0,
            left: true,
            label: (std::f64::consts::FRAC_PI_2, 0.0),
            symmetric: false,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let inner = s.curves.keys().find(|k| *k != arc).unwrap();
        let g = s.arc_geom(inner).unwrap();
        assert!((g.radius - 35.0).abs() < 1e-9 && g.center.distance(v(0.0, 200.0)) < 1e-9);
        assert_eq!(
            s.curve_points(inner)[0],
            s.curve_points(arc)[0],
            "shares the center"
        );
        let d = *s.dimensions.values().next().unwrap();
        assert!(d.kind.radial(&s));
        assert!((crate::dimension::measure(&s, d.kind).unwrap() - 40.0).abs() < 1e-9);
        // The offset arc's radius is defined (it is black), its ends slide (blue).
        let a = solve::analyze(&s);
        let (_, st, _) = match s.curves[inner].kind {
            CurveKind::Arc { center, start, end } => (center, start, end),
            _ => unreachable!(),
        };
        assert_eq!(a.point(st), Status::Under);

        let mut s = Sketch::new();
        SketchOp::AddCircle {
            center: v(0.0, 0.0),
            radius: 10.0,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let c = s.curves.keys().next().unwrap();
        let (chain, closed) = chain_of(&s, c);
        assert!(closed);
        let out = offset_geometry(&s, &chain, 3.0, false).unwrap();
        assert!(
            matches!(out[0], OffsetShape::Circle { radius, .. } if (radius - 13.0).abs() < 1e-12)
        );
        assert!(offset_geometry(&s, &chain, 30.0, true).is_err());
    }

    /// P3.7 (X13, PS21.2 and PS21.4): the Funnel's rim. A 6 × 4 ellipse (a = 3, b = 2) offset
    /// 0.125 inward is an offset curve sharing the ellipse's center and major point; the two
    /// make a band and a disc. For a convex curve of area A and perimeter L, the curve d inside
    /// encloses A − L·d + π·d² (Steiner), so the band is L·d − π·d². Changing the dimension to
    /// 0.2 moves it; an offset of the offset 0.05 outward lies 0.075 inside the ellipse; and an
    /// inward offset past the smallest radius of curvature (b²/a = 4/3) is refused.
    #[test]
    fn offset_ellipse_makes_an_offset_curve() {
        let mut s = Sketch::new();
        SketchOp::AddEllipse {
            center: v(0.0, 0.0),
            major: v(3.0, 0.0),
            minor: 2.0,
            construction: false,
            axes: false,
        }
        .apply(&mut s)
        .unwrap();
        let e = s.curves.keys().next().unwrap();
        let (chain, closed) = chain_of(&s, e);
        assert!(closed);
        // Running counter-clockwise, left is inside.
        SketchOp::Offset {
            chain,
            distance: 0.125,
            left: true,
            label: (0.0, 0.0),
            symmetric: false,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let rim = s.curves.keys().find(|k| *k != e).unwrap();
        let CurveKind::EllipseOffset {
            center,
            major,
            minor,
            distance,
        } = s.curves[rim].kind
        else {
            panic!("an offset ellipse");
        };
        assert_eq!(
            (center, major),
            (s.curve_points(e)[0], s.curve_points(e)[1]),
            "shares the ellipse's points"
        );
        assert!((minor - 2.0).abs() < 1e-12 && (distance + 0.125).abs() < 1e-12);
        let g = s.ellipse_geom(rim).unwrap();
        assert!((g.point_at(0.0) - v(2.875, 0.0)).length() < 1e-12);
        assert!((g.point_at(std::f64::consts::FRAC_PI_2) - v(0.0, 1.875)).length() < 1e-12);
        let base = s.ellipse_geom(e).unwrap();
        let (area, l) = (base.area(), base.perimeter());
        let d = 0.125;
        let mut regions = crate::region::regions(&s);
        regions.sort_by(|a, b| a.area().total_cmp(&b.area()));
        assert_eq!(regions.len(), 2);
        assert!(
            (regions[0].area() - (l * d - std::f64::consts::PI * d * d)).abs() < 1e-9,
            "{}",
            regions[0].area()
        );
        assert!((regions[1].area() - (area - l * d + std::f64::consts::PI * d * d)).abs() < 1e-9);
        // The dimension drives it.
        let dim = s.dimensions.keys().next().unwrap();
        assert!(
            (crate::dimension::measure(&s, s.dimensions[dim].kind).unwrap() - 0.125).abs() < 1e-12
        );
        SketchOp::SetDimensionValue {
            id: dim,
            value: 0.2,
        }
        .apply(&mut s)
        .unwrap();
        assert!(
            matches!(s.curves[rim].kind, CurveKind::EllipseOffset { distance, .. } if (distance + 0.2).abs() < 1e-12)
        );
        // The ellipse's minor radius changes: the offset follows.
        SketchOp::SetDimensionValue {
            id: dim,
            value: 0.125,
        }
        .apply(&mut s)
        .unwrap();
        if let CurveKind::Ellipse { minor, .. } = &mut s.curves[e].kind {
            *minor = 2.5;
        }
        crate::solve::solve(&mut s);
        assert!(
            matches!(s.curves[rim].kind, CurveKind::EllipseOffset { minor, .. } if (minor - 2.5).abs() < 1e-12)
        );
        if let CurveKind::Ellipse { minor, .. } = &mut s.curves[e].kind {
            *minor = 2.0;
        }
        crate::solve::solve(&mut s);
        // An offset of the offset, 0.05 outward (the Funnel's Sketch 2).
        let (chain, _) = chain_of(&s, rim);
        SketchOp::Offset {
            chain,
            distance: 0.05,
            left: false,
            label: (0.0, 0.0),
            symmetric: false,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let band = s.curves.keys().find(|k| *k != e && *k != rim).unwrap();
        assert!(
            matches!(s.curves[band].kind, CurveKind::EllipseOffset { distance, .. } if (distance + 0.075).abs() < 1e-12)
        );
        let (chain, _) = chain_of(&s, e);
        assert!(offset_geometry(&s, &chain, 1.4, true).is_err());
        assert!(offset_geometry(&s, &chain, 1.3, true).is_ok());
    }

    #[test]
    fn offset_chain_meets_at_corners_and_keeps_one_distance() {
        // An L: along +X then up. Its offset to the left (inside the corner) meets at (35, 5).
        let mut s = Sketch::new();
        let a = line(&mut s, v(0.0, 0.0), v(40.0, 0.0), false);
        let _b = line(&mut s, v(40.0, 0.0), v(40.0, 30.0), false);
        fix(&mut s, a);
        fix(&mut s, _b);
        let (chain, closed) = chain_of(&s, a);
        assert!(!closed);
        assert_eq!(chain.len(), 2);
        let shapes = offset_geometry(&s, &chain, 5.0, true).unwrap();
        assert_eq!(shapes[0], OffsetShape::Line(v(0.0, 5.0), v(35.0, 5.0)));
        assert_eq!(shapes[1], OffsetShape::Line(v(35.0, 5.0), v(35.0, 30.0)));
        // Picking the other piece gives the same chain.
        assert_eq!(chain_of(&s, _b).0.len(), 2);
        SketchOp::Offset {
            chain,
            distance: 5.0,
            left: true,
            label: (2.0, 0.0),
            symmetric: false,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.curves.len(), 4);
        // Both offsets follow a new distance.
        let id = s.dimensions.keys().next().unwrap();
        SketchOp::SetDimensionValue { id, value: 8.0 }
            .apply(&mut s)
            .unwrap();
        assert!(s.point_at(v(32.0, 8.0), 1e-6).is_some(), "{:?}", s.points);
        // A tangent chain: a line and an arc continuing it.
        let mut s = Sketch::new();
        let l = line(&mut s, v(0.0, 0.0), v(20.0, 0.0), false);
        SketchOp::AddArc {
            center: v(20.0, 10.0),
            start: v(20.0, 0.0),
            end: v(30.0, 10.0),
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let (chain, _) = chain_of(&s, l);
        assert_eq!(chain.len(), 2);
        let shapes = offset_geometry(&s, &chain, 2.0, true).unwrap();
        match shapes[1] {
            OffsetShape::Arc { geom, .. } => {
                assert!((geom.radius - 8.0).abs() < 1e-9);
                assert!(geom.start().distance(v(20.0, 2.0)) < 1e-9);
            }
            _ => panic!("{shapes:?}"),
        }
        let _ = ArcGeom::ccw(v(0.0, 0.0), v(1.0, 0.0), v(0.0, 1.0));
    }

    /// #802: a symmetric offset copies a line to both sides with one driving dimension, and
    /// editing the dimension moves both copies.
    #[test]
    fn symmetric_offset_of_a_line_moves_both_sides() {
        let mut s = Sketch::new();
        let l = line(&mut s, v(0.0, 0.0), v(40.0, 0.0), false);
        fix(&mut s, l);
        SketchOp::Offset {
            chain: chain_of(&s, l).0,
            distance: 5.0,
            left: true,
            label: (3.0, 0.0),
            symmetric: true,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.curves.len(), 3);
        assert_eq!(s.dimensions.len(), 1, "one driving dimension");
        for y in [5.0, -5.0] {
            assert!(s.point_at(v(0.0, y), 1e-9).is_some(), "a copy at y = {y}");
        }
        let id = s.dimensions.keys().next().unwrap();
        SketchOp::SetDimensionValue { id, value: 8.0 }
            .apply(&mut s)
            .unwrap();
        for y in [8.0, -8.0] {
            assert!(
                s.point_at(v(0.0, y), 1e-6).is_some() && s.point_at(v(40.0, y), 1e-6).is_some(),
                "a copy at y = {y}: {:?}",
                s.points
            );
        }
        assert!(solve::conflicts(&s).is_empty());
    }

    /// #802: a symmetric offset of a closed chain (a rectangle) makes its outline inside and
    /// outside it, each pair of pieces meeting at its corners; one dimension drives both.
    /// An inward side the chain can't take (a circle smaller than the distance) refuses the
    /// whole offset and leaves the sketch as it was.
    #[test]
    fn symmetric_offset_of_a_closed_chain_and_refusal() {
        let mut s = Sketch::new();
        SketchOp::AddPolyline {
            points: vec![v(0.0, 0.0), v(40.0, 0.0), v(40.0, 20.0), v(0.0, 20.0)],
            closed: true,
            construction: false,
            label: "Add rectangle",
        }
        .apply(&mut s)
        .unwrap();
        let sources: Vec<CurveId> = s.curves.keys().collect();
        for &c in &sources {
            fix(&mut s, c);
        }
        let (chain, closed) = chain_of(&s, sources[0]);
        assert!(closed && chain.len() == 4);
        let made = offset(
            &mut s,
            &chain,
            2.0,
            true,
            (0.0, 0.0),
            OffsetOptions {
                symmetric: true,
                construction: false,
            },
        )
        .unwrap();
        assert_eq!(made.len(), 8);
        assert_eq!(s.dimensions.len(), 1);
        let corners = |s: &Sketch, d: f64| {
            [
                v(-d, -d),
                v(40.0 + d, -d),
                v(40.0 + d, 20.0 + d),
                v(-d, 20.0 + d),
                v(d, d),
                v(40.0 - d, d),
                v(40.0 - d, 20.0 - d),
                v(d, 20.0 - d),
            ]
            .iter()
            .all(|p| s.point_at(*p, 1e-6).is_some())
        };
        assert!(corners(&s, 2.0), "{:?}", s.points);
        let id = s.dimensions.keys().next().unwrap();
        SketchOp::SetDimensionValue { id, value: 3.0 }
            .apply(&mut s)
            .unwrap();
        assert!(corners(&s, 3.0), "{:?}", s.points);

        let mut s = Sketch::new();
        SketchOp::AddCircle {
            center: v(0.0, 0.0),
            radius: 4.0,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let c = s.curves.keys().next().unwrap();
        let before = s.clone();
        let err = SketchOp::Offset {
            chain: chain_of(&s, c).0,
            distance: 5.0,
            left: false,
            label: (0.0, 0.0),
            symmetric: true,
            construction: false,
        }
        .apply(&mut s)
        .unwrap_err();
        assert_eq!(
            err,
            "on the other side, the offset is larger than the circle's radius"
        );
        assert_eq!(s.curves.len(), before.curves.len());
        assert!(s.dimensions.is_empty());
    }

    /// #802: with Construction the copies are construction geometry whatever their sources
    /// are; without it each copy takes its source's flag, as before.
    #[test]
    fn construction_offset_makes_construction_copies() {
        for (source, option, copy) in [
            (false, true, true),
            (false, false, false),
            (true, false, true),
            (true, true, true),
        ] {
            let mut s = Sketch::new();
            let l = line(&mut s, v(0.0, 0.0), v(40.0, 0.0), source);
            let chain = chain_of(&s, l).0;
            let made = offset(
                &mut s,
                &chain,
                5.0,
                true,
                (0.0, 0.0),
                OffsetOptions {
                    symmetric: true,
                    construction: option,
                },
            )
            .unwrap();
            assert_eq!(made.len(), 2);
            for c in made {
                assert_eq!(s.curves[c].construction, copy, "{source} {option}");
            }
            assert_eq!(s.curves[l].construction, source, "the source is left alone");
        }
    }

    /// #802: an Offset edit recorded before Symmetric and Construction existed (hard-coded in
    /// the form it was saved in) loads as a one-sided offset that keeps its sources' flags; a
    /// plain one is still saved without them, and options that are on round-trip.
    #[test]
    fn offset_options_default_off_in_saved_edits() {
        let plain = SketchOp::Offset {
            chain: vec![],
            distance: 1.0,
            left: true,
            label: (0.0, 0.0),
            symmetric: false,
            construction: false,
        };
        let old = r#"(type: "offset", chain: [], distance: 1.0, left: true, label: (0.0, 0.0))"#;
        assert_eq!(ron::from_str::<SketchOp>(old).unwrap(), plain);
        // (Saved compactly, without the spaces.)
        assert_eq!(ron::to_string(&plain).unwrap(), old.replace(' ', ""));
        let both = SketchOp::Offset {
            chain: vec![],
            distance: 1.0,
            left: true,
            label: (0.0, 0.0),
            symmetric: true,
            construction: true,
        };
        let text = ron::to_string(&both).unwrap();
        assert_eq!(ron::from_str::<SketchOp>(&text).unwrap(), both);
    }

    /// #802: a symmetric offset of an ellipse gives an offset curve on each side, and editing
    /// the one dimension moves both (an offset ellipse is not a solver unknown: the other
    /// side follows the dimension through its EqualOffset tie, [`solve::sync_offsets`]).
    #[test]
    fn symmetric_offset_of_an_ellipse_follows_the_dimension_on_both_sides() {
        let mut s = Sketch::new();
        SketchOp::AddEllipse {
            center: v(0.0, 0.0),
            major: v(3.0, 0.0),
            minor: 2.0,
            construction: false,
            axes: false,
        }
        .apply(&mut s)
        .unwrap();
        let e = s.curves.keys().next().unwrap();
        SketchOp::Offset {
            chain: chain_of(&s, e).0,
            distance: 0.125,
            left: true,
            label: (0.0, 0.0),
            symmetric: true,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let distances = |s: &Sketch| {
            let mut d: Vec<f64> = s
                .curves
                .values()
                .filter_map(|c| match c.kind {
                    CurveKind::EllipseOffset { distance, .. } => Some(distance),
                    _ => None,
                })
                .collect();
            d.sort_by(f64::total_cmp);
            d
        };
        assert_eq!(distances(&s), vec![-0.125, 0.125]);
        let id = s.dimensions.keys().next().unwrap();
        SketchOp::SetDimensionValue { id, value: 0.5 }
            .apply(&mut s)
            .unwrap();
        assert_eq!(distances(&s), vec![-0.5, 0.5]);
    }

    #[test]
    fn offset_tangent_line_arc_line_preserves_quarter_arc_in_both_directions() {
        for reverse_lines in [false, true] {
            let mut s = Sketch::new();
            let a = v(0.0, 0.0);
            let b = v(20.0, 0.0);
            let c = v(30.0, 10.0);
            let d = v(30.0, 30.0);
            let first = if reverse_lines {
                line(&mut s, b, a, false)
            } else {
                line(&mut s, a, b, false)
            };
            SketchOp::AddArc {
                center: v(20.0, 10.0),
                start: b,
                end: c,
                construction: false,
            }
            .apply(&mut s)
            .unwrap();
            let last = if reverse_lines {
                line(&mut s, d, c, false)
            } else {
                line(&mut s, c, d, false)
            };
            // Picking either end may traverse the stored CCW arc backwards.
            for seed in [first, last] {
                let (chain, closed) = chain_of(&s, seed);
                assert!(!closed);
                assert_eq!(chain.len(), 3);
                for left in [false, true] {
                    let shapes = offset_geometry(&s, &chain, 2.0, left).unwrap();
                    let OffsetShape::Arc { geom, .. } = shapes[1] else {
                        panic!("missing arc")
                    };
                    assert!(
                        (geom.sweep - std::f64::consts::FRAC_PI_2).abs() < 1e-8,
                        "{chain:?}: {geom:?}"
                    );
                    let endpoints = [geom.start(), geom.end()];
                    for shape in [shapes[0], shapes[2]] {
                        let OffsetShape::Line(p, q) = shape else {
                            panic!("missing line")
                        };
                        assert!(
                            endpoints
                                .iter()
                                .any(|e| e.distance(p).min(e.distance(q)) < 1e-8)
                        );
                        let tangent = (q - p).normalize();
                        let joint = endpoints
                            .iter()
                            .find(|e| e.distance(p).min(e.distance(q)) < 1e-8)
                            .unwrap();
                        assert!(tangent.dot(*joint - geom.center).abs() < 1e-8);
                    }
                    let mut placed = s.clone();
                    let made = offset(
                        &mut placed,
                        &chain,
                        2.0,
                        left,
                        (2.0, 0.0),
                        OffsetOptions::default(),
                    )
                    .unwrap();
                    assert!(
                        (placed.arc_geom(made[1]).unwrap().sweep - std::f64::consts::FRAC_PI_2)
                            .abs()
                            < 1e-8
                    );
                }
            }
        }
    }

    #[test]
    fn new_symmetric_and_offset_edits_move_only_the_second_entity() {
        use crate::SketchEntity as E;
        use crate::constraint::{ConstraintKind, Fit, fit};
        // Nothing fixed: applying Symmetric keeps the first line and the axis where they are.
        let mut s = Sketch::new();
        let axis = line(&mut s, v(0.0, 0.0), v(0.0, 10.0), true);
        let l1 = line(&mut s, v(-10.0, 0.0), v(-4.0, 8.0), false);
        let l2 = line(&mut s, v(3.0, -2.0), v(12.0, 6.0), false);
        let before: Vec<Vec2> = [axis, l1]
            .iter()
            .flat_map(|c| s.curve_points(*c))
            .map(|p| s.pos(p))
            .collect();
        let Fit::Complete(cs) = fit(
            ConstraintKind::Symmetric,
            &s,
            &[E::Curve(axis), E::Curve(l1), E::Curve(l2)],
        ) else {
            unreachable!()
        };
        SketchOp::AddConstraint {
            constraints: cs,
            label: "Add symmetric",
        }
        .apply(&mut s)
        .unwrap();
        let after: Vec<Vec2> = [axis, l1]
            .iter()
            .flat_map(|c| s.curve_points(*c))
            .map(|p| s.pos(p))
            .collect();
        assert_eq!(before, after, "the first line and the axis stay");
        assert!(
            s.point_at(v(10.0, 0.0), 1e-7).is_some() && s.point_at(v(4.0, 8.0), 1e-7).is_some()
        );
        // Nothing fixed: typing an offset distance moves the copy, not the source.
        let mut s = Sketch::new();
        let l = line(&mut s, v(0.0, 0.0), v(40.0, 0.0), false);
        SketchOp::Offset {
            chain: vec![(l, false)],
            distance: 5.0,
            left: true,
            label: (3.0, 0.0),
            symmetric: false,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let id = s.dimensions.keys().next().unwrap();
        SketchOp::SetDimensionValue { id, value: 12.0 }
            .apply(&mut s)
            .unwrap();
        let (a, b) = s.curve_ends(l).unwrap();
        assert_eq!(
            (s.pos(a), s.pos(b)),
            (v(0.0, 0.0), v(40.0, 0.0)),
            "the source stays"
        );
        assert!(s.point_at(v(0.0, 12.0), 1e-7).is_some());
    }

    #[test]
    fn scaling_keeps_the_shape() {
        let mut s = Sketch::new();
        let l = line(&mut s, v(10.0, 0.0), v(30.0, 0.0), false);
        SketchOp::AddCircle {
            center: v(0.0, 0.0),
            radius: 5.0,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        SketchOp::Scale {
            center: v(0.0, 0.0),
            factor: 2.0,
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.line_length(l), Some(40.0));
        assert!(s.point_at(v(20.0, 0.0), 1e-9).is_some());
        assert!(
            s.curves
                .values()
                .any(|c| matches!(c.kind, CurveKind::Circle { radius, .. } if radius == 10.0))
        );
    }
}

/// Pastes `src`'s points, curves, constraints and dimensions into `dst`, moved by `offset`
/// (P3D.1: the feature menu's Copy sketch, then Ctrl+V in another sketch). The copies get new
/// ids, and what is drawn without glyphs ([`Sketch::quiet`]) stays so; Use and Pierce links
/// and text boxes stay behind (the pasted geometry is free), as do imprints and the formulas
/// typed into dimensions (their values stay). Returns the new curves.
///
/// `equal_to` pairs curves of `src` with curves of `dst` their copies stay Equal to: those a
/// copied selection left behind, when it is pasted back where it came from (#804,
/// [`left_behind_equals`]). A pair that says nothing new is left out (the copies, or the curves
/// left behind, may be Equal to one another already), as is one whose curve is gone. A pasted
/// dimension that says again what such an Equal holds is driven, as any dimension that would
/// over-define the sketch is created.
pub fn paste(
    dst: &mut Sketch,
    src: &Sketch,
    offset: Vec2,
    equal_to: &[(CurveId, CurveId)],
) -> Vec<CurveId> {
    let mut points: HashMap<PointId, PointId> = HashMap::new();
    for (k, p) in &src.points {
        let new = dst.add_point(p.pos + offset);
        if src.quiet.points.contains(&k) {
            dst.quiet.points.insert(new);
        }
        points.insert(k, new);
    }
    let pt = |p: PointId| points.get(&p).copied();
    let mut curves: HashMap<CurveId, CurveId> = HashMap::new();
    for (k, c) in &src.curves {
        let kind = match c.kind {
            CurveKind::Line { a, b } => CurveKind::Line {
                a: points[&a],
                b: points[&b],
            },
            CurveKind::Circle { center, radius } => CurveKind::Circle {
                center: points[&center],
                radius,
            },
            CurveKind::Arc { center, start, end } => CurveKind::Arc {
                center: points[&center],
                start: points[&start],
                end: points[&end],
            },
            CurveKind::Ellipse {
                center,
                major,
                minor,
            } => CurveKind::Ellipse {
                center: points[&center],
                major: points[&major],
                minor,
            },
            CurveKind::EllipseOffset {
                center,
                major,
                minor,
                distance,
            } => CurveKind::EllipseOffset {
                center: points[&center],
                major: points[&major],
                minor,
                distance,
            },
            CurveKind::EllipseArc {
                center,
                major,
                minor,
                start,
                end,
            } => CurveKind::EllipseArc {
                center: points[&center],
                major: points[&major],
                minor,
                start: points[&start],
                end: points[&end],
            },
            CurveKind::Spline { start, end } => CurveKind::Spline {
                start: points[&start],
                end: points[&end],
            },
            CurveKind::Bezier { a, c1, c2, b } => CurveKind::Bezier {
                a: points[&a],
                c1: points[&c1],
                c2: points[&c2],
                b: points[&b],
            },
        };
        let new = dst.curves.insert(crate::Curve {
            kind,
            construction: c.construction,
        });
        if let Some(d) = src.splines.get(k) {
            let mut d = d.clone();
            d.points = d.points.iter().map(|p| points[p]).collect();
            dst.splines.insert(new, d);
        }
        if let Some(d) = src.beziers.get(k) {
            dst.beziers
                .insert(new, d.iter().map(|p| points[p]).collect());
        }
        curves.insert(k, new);
    }
    let cv = |c: CurveId| curves.get(&c).copied();
    let pref = |p: PointRef| match p {
        PointRef::Point(k) => pt(k).map(PointRef::Point),
        PointRef::Origin => Some(PointRef::Origin),
    };
    let cref = |c: CurveRef| match c {
        CurveRef::Curve(k) => cv(k).map(CurveRef::Curve),
        other => Some(other),
    };
    for (k, c) in &src.constraints {
        if matches!(
            c,
            ConstraintOf::Use(..)
                | ConstraintOf::Pierce(..)
                | ConstraintOf::TextAspect(_)
                // A sketch pattern's ties name a pattern of the source sketch (#346): the
                // pasted copies are free geometry.
                | ConstraintOf::Patterned(..)
                | ConstraintOf::PatternedRadius(..)
        ) {
            continue;
        }
        if let Some(m) = c.map(pref, cref) {
            let new = dst.constraints.insert(m);
            // A slot's or polygon's own constraints stay without glyphs.
            if src.quiet.constraints.contains(&k) {
                dst.quiet.constraints.insert(new);
            }
        }
    }
    let mut tied = false;
    for (copied, original) in equal_to {
        if let Some(new) = cv(*copied)
            && same_class(dst, new, *original)
            && !already_equal(dst, new, *original)
        {
            tied |= dst.add_constraint(ConstraintOf::Equal(
                CurveRef::Curve(*original),
                CurveRef::Curve(new),
            ));
        }
    }
    for d in src.dimensions.values() {
        if let Some(kind) = d.kind.map_ids(pt, cv) {
            let mut d = crate::Dimension { kind, ..*d };
            d.driven |= tied && crate::dimension::over_defines(dst, &d);
            dst.dimensions.insert(d);
        }
    }
    curves.values().copied().collect()
}

/// True if Equal can tie the two curves: both lines, both circles or arcs, or both ellipses or
/// elliptical arcs.
fn same_class(s: &Sketch, a: CurveId, b: CurveId) -> bool {
    use CurveKind as K;
    let (Some(a), Some(b)) = (s.curves.get(a), s.curves.get(b)) else {
        return false;
    };
    matches!(
        (a.kind, b.kind),
        (K::Line { .. }, K::Line { .. })
            | (
                K::Circle { .. } | K::Arc { .. },
                K::Circle { .. } | K::Arc { .. }
            )
            | (
                K::Ellipse { .. } | K::EllipseArc { .. },
                K::Ellipse { .. } | K::EllipseArc { .. }
            )
    )
}

/// True if a chain of Equal constraints makes the two curves equal.
fn already_equal(s: &Sketch, a: CurveId, b: CurveId) -> bool {
    let mut reached = HashSet::from([a]);
    let mut next = vec![a];
    while let Some(c) = next.pop() {
        for x in s.constraints.values() {
            if let ConstraintOf::Equal(CurveRef::Curve(p), CurveRef::Curve(q)) = *x
                && (p == c || q == c)
            {
                let other = if p == c { q } else { p };
                if reached.insert(other) {
                    next.push(other);
                }
            }
        }
    }
    reached.contains(&b)
}

/// The Equal constraints between the curves of `src` a copy takes ([`copyable`]'s of `curves`)
/// and those it leaves behind, as (copied, left behind): [`extract`] drops them, and a paste
/// into the same sketch keeps them ([`paste`]'s `equal_to`), so a copied hole keeps the size of
/// the hole it was made equal to (#804), and a copied fillet the radius of the first fillet made
/// with it. The quiet ones ([`Sketch::quiet`]) too, such as that fillet's: the paste shows them.
pub fn left_behind_equals(src: &Sketch, curves: &[CurveId]) -> Vec<(CurveId, CurveId)> {
    let copied: HashSet<CurveId> = copyable(src, curves, &[]).0.into_iter().collect();
    src.constraints
        .values()
        .filter_map(|c| match *c {
            ConstraintOf::Equal(CurveRef::Curve(a), CurveRef::Curve(b)) => {
                match (copied.contains(&a), copied.contains(&b)) {
                    (true, false) => Some((a, b)),
                    (false, true) => Some((b, a)),
                    _ => None,
                }
            }
            _ => None,
        })
        .collect()
}

/// What of the picked `curves` and `points` can be copied out of `src` (#804; see
/// [`extract`]), and so what Cut deletes: the curves that exist, but not a text's box (the text
/// isn't copied, and would go with its box) or hidden reference geometry
/// ([`Sketch::references`], which Ctrl+A selects too); and the points that exist, aren't
/// references and hold no curve left behind (a box select picks the end of a line that leaves
/// the box: copying it would paste a stray point, and deleting it would delete the line), with
/// the hidden points of a copied composite that no curve holds (an inscribed polygon's touch
/// points), picked or not.
pub fn copyable(
    src: &Sketch,
    curves: &[CurveId],
    points: &[PointId],
) -> (Vec<CurveId>, Vec<PointId>) {
    let boxes: HashSet<CurveId> = src.texts.values().flat_map(|t| t.lines).collect();
    let curves: Vec<CurveId> = curves
        .iter()
        .copied()
        .filter(|c| {
            src.curves.contains_key(*c) && !boxes.contains(c) && !src.is_reference_curve(*c)
        })
        .collect();
    let copied: HashSet<CurveId> = curves.iter().copied().collect();
    let references = src.reference_points();
    // Points on a curve left behind, and points on any curve.
    let (mut held, mut on_curves) = (HashSet::new(), HashSet::new());
    for (k, c) in &src.curves {
        let pts = src.kind_points(k, &c.kind);
        if !copied.contains(&k) {
            held.extend(pts.iter().copied());
        }
        on_curves.extend(pts);
    }
    let mut points: Vec<PointId> = points
        .iter()
        .copied()
        .filter(|p| src.points.contains_key(*p) && !references.contains(p) && !held.contains(p))
        .collect();
    // A composite's hidden points that no curve holds, tied only to the copy (an inscribed
    // polygon's touch points, held on its sides and its circle): they come with the curves
    // they belong to, picked or not.
    let ours = |p: PointRef| match p {
        PointRef::Point(k) => on_curves.contains(&k) && !held.contains(&k),
        PointRef::Origin => false,
    };
    for &p in &src.quiet.points {
        if on_curves.contains(&p) || points.contains(&p) {
            continue;
        }
        let mut ties = src
            .constraints
            .values()
            .filter(|c| constraint_points(c).contains(&PointRef::Point(p)));
        let mut any = false;
        let tied = ties.all(|c| {
            any = true;
            c.map(
                |q| (q == PointRef::Point(p) || ours(q)).then_some(q),
                |c| matches!(c, CurveRef::Curve(k) if copied.contains(&k)).then_some(c),
            )
            .is_some()
        });
        if any && tied {
            points.push(p);
        }
    }
    (curves, points)
}

/// The points a constraint refers to.
fn constraint_points(c: &crate::Constraint) -> Vec<PointRef> {
    let mut out = Vec::new();
    let _ = c.map(
        |p| {
            out.push(p);
            Some(p)
        },
        Some,
    );
    out
}

/// The part of `src` made of `curves` and `points` (those [`copyable`] keeps), as a sketch of
/// its own, for the sketch clipboard (#804: Ctrl+C and Ctrl+X on a selection, pasted with
/// [`paste`]). It keeps the curves with every point that defines them (a spline's through
/// points too) and the points picked on their own, under the same ids, and the constraints and
/// dimensions that refer to nothing else. Those that also refer to geometry left behind, to the
/// origin or to a sketch axis are dropped, so the copy is free to be placed and constrained
/// again (an Equal to a curve left behind too: [`left_behind_equals`] has those, for a paste
/// into the same sketch). So are what [`paste`] leaves behind:
/// Use and Pierce links, text boxes' aspect ties and sketch patterns; and a polygon's side
/// count unless the whole polygon is copied. Formulas typed into the dimensions aren't copied
/// either (their values are).
pub fn extract(src: &Sketch, curves: &[CurveId], points: &[PointId]) -> Sketch {
    let (curves, points) = copyable(src, curves, points);
    let curves: HashSet<CurveId> = curves.into_iter().collect();
    let points: HashSet<PointId> = points
        .into_iter()
        .chain(curves.iter().flat_map(|c| src.curve_points(*c)))
        .collect();
    // Only the copied geometry: the origin and the axes are outside it.
    let pref = |p: PointRef| match p {
        PointRef::Point(k) => points.contains(&k).then_some(p),
        PointRef::Origin => None,
    };
    let cref = |c: CurveRef| match c {
        CurveRef::Curve(k) => curves.contains(&k).then_some(c),
        CurveRef::XAxis | CurveRef::YAxis => None,
    };
    let mut out = src.clone();
    out.points.retain(|k, _| points.contains(&k));
    out.curves.retain(|k, _| curves.contains(&k));
    out.splines.retain(|k, _| curves.contains(&k));
    out.constraints.retain(|_, c| {
        !matches!(
            c,
            ConstraintOf::Use(..)
                | ConstraintOf::Pierce(..)
                | ConstraintOf::TextAspect(_)
                | ConstraintOf::Patterned(..)
                | ConstraintOf::PatternedRadius(..)
        ) && c.map(pref, cref).is_some()
    });
    // A polygon's side count rebuilds the polygon from its constraints: only with all of it.
    let whole_polygon = |circle: CurveId, inscribed: bool| {
        crate::entity::polygon_parts(src, circle, inscribed).is_some_and(|parts| {
            parts.sides.iter().all(|c| curves.contains(c))
                && parts
                    .corners
                    .iter()
                    .chain(&parts.touch)
                    .all(|p| points.contains(p))
        })
    };
    out.dimensions.retain(|_, d| {
        d.kind.map_refs(pref, cref).is_some()
            && match d.kind {
                DimensionKind::Sides { circle, inscribed } => whole_polygon(circle, inscribed),
                _ => true,
            }
    });
    let constraints = &out.constraints;
    out.quiet
        .constraints
        .retain(|k| constraints.contains_key(*k));
    out.quiet.points.retain(|k| points.contains(k));
    // The copy is free geometry: nothing of it is used from outside the sketch.
    out.carriers.clear();
    out.references = Default::default();
    out.expressions.clear();
    out.texts.clear();
    out.patterns.clear();
    out.imprint.clear();
    out.broken.clear();
    out
}

#[cfg(test)]
mod paste_tests {
    use super::*;
    use crate::{Dimension, DimensionKind, SketchOp};

    /// #799: scaling a sketch moves an arc's length and angle dimensions out with it (their
    /// offset is the radius of their dimension arc); their values stay for the caller to set.
    #[test]
    fn scaling_moves_arc_dimensions_out() {
        let mut s = Sketch::new();
        SketchOp::AddArc {
            center: Vec2::ZERO,
            start: Vec2::new(10.0, 0.0),
            end: Vec2::new(0.0, 10.0),
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let arc = s.curves.keys().next().unwrap();
        for kind in [
            DimensionKind::ArcLength { curve: arc },
            DimensionKind::ArcAngle { curve: arc },
        ] {
            s.dimensions.insert(Dimension::new(kind, 1.0, 15.0));
        }
        scale(&mut s, Vec2::ZERO, 2.0).unwrap();
        for d in s.dimensions.values() {
            assert_eq!((d.offset, d.along, d.value), (30.0, 0.0, 1.0));
        }
        assert!((s.arc_geom(arc).unwrap().radius - 20.0).abs() < 1e-9);
    }

    /// P3D.1 (Copy sketch): a pasted rectangle with a width dimension keeps its constraints and
    /// dimension on the copies, moved by the offset.
    #[test]
    fn paste_copies_geometry_constraints_and_dimensions() {
        let mut src = Sketch::new();
        let v = Vec2::new;
        SketchOp::AddPolyline {
            points: vec![v(0.0, 0.0), v(10.0, 0.0), v(10.0, 5.0), v(0.0, 5.0)],
            closed: true,
            construction: false,
            label: "r",
        }
        .apply(&mut src)
        .unwrap();
        let bottom = src.curves.keys().next().unwrap();
        src.constraints
            .insert(ConstraintOf::Horizontal(crate::Orient::Line(
                CurveRef::Curve(bottom),
            )));
        let (a, b) = src.curve_ends(bottom).unwrap();
        src.dimensions.insert(Dimension::new(
            DimensionKind::Horizontal { a, b },
            10.0,
            -3.0,
        ));
        let mut dst = Sketch::new();
        SketchOp::Paste {
            sketch: Box::new(src.clone()),
            offset: v(20.0, 0.0),
            equal_to: vec![],
        }
        .apply(&mut dst)
        .unwrap();
        assert_eq!(dst.curves.len(), 4);
        assert_eq!(dst.constraints.len(), 1);
        assert_eq!(dst.dimensions.len(), 1);
        assert!(dst.point_at(v(30.0, 5.0), 1e-9).is_some());
        assert!(crate::solve::conflicts(&dst).is_empty());
    }

    /// #804: a rectangle copied out of a sketch keeps its own constraints and dimensions, and
    /// drops what ties it to the circle left behind and to the origin; pasted back into the
    /// same sketch, its width dimension drives the copy and not the original.
    #[test]
    fn extracted_rectangle_survives_a_round_trip() {
        let v = Vec2::new;
        let mut s = Sketch::new();
        SketchOp::AddPolyline {
            points: vec![v(0.0, 0.0), v(10.0, 0.0), v(10.0, 5.0), v(0.0, 5.0)],
            closed: true,
            construction: false,
            label: "r",
        }
        .apply(&mut s)
        .unwrap();
        let rect: Vec<CurveId> = s.curves.keys().collect();
        let bottom = rect[0];
        let (a, b) = s.curve_ends(bottom).unwrap();
        s.constraints
            .insert(ConstraintOf::Horizontal(crate::Orient::Line(
                CurveRef::Curve(bottom),
            )));
        s.constraints.insert(ConstraintOf::Coincident(
            PointRef::Point(a),
            PointRef::Origin,
        ));
        s.dimensions.insert(Dimension::new(
            DimensionKind::Horizontal { a, b },
            10.0,
            -3.0,
        ));
        SketchOp::AddCircle {
            center: v(30.0, 2.5),
            radius: 2.0,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let circle = s.curves.keys().find(|c| !rect.contains(c)).unwrap();
        let center = s.curve_points(circle)[0];
        s.dimensions.insert(Dimension::new(
            DimensionKind::Horizontal { a: b, b: center },
            20.0,
            -3.0,
        ));
        s.dimensions.insert(Dimension::new(
            DimensionKind::PointLine {
                p: PointRef::Point(b),
                line: CurveRef::YAxis,
            },
            10.0,
            -6.0,
        ));

        let copy = extract(&s, &rect, &[]);
        assert_eq!(copy.curves.len(), 4);
        assert_eq!(copy.points.len(), 4, "the corners, shared by the lines");
        assert_eq!(
            copy.constraints.len(),
            1,
            "Horizontal stays; Coincident to the origin goes"
        );
        assert_eq!(
            copy.dimensions.len(),
            1,
            "the width stays; to the circle and to the axis go"
        );
        assert!(copy.curves.contains_key(bottom), "ids are kept");

        let mut dst = s.clone();
        SketchOp::Paste {
            sketch: Box::new(copy),
            offset: v(0.0, 20.0),
            equal_to: vec![],
        }
        .apply(&mut dst)
        .unwrap();
        assert_eq!(dst.curves.len(), 9);
        assert_eq!(dst.dimensions.len(), 4);
        assert!(crate::solve::conflicts(&dst).is_empty());
        let pasted = dst
            .dimensions
            .iter()
            .find(|(k, _)| !s.dimensions.contains_key(*k))
            .map(|(k, _)| k)
            .unwrap();
        SketchOp::SetDimensionValue {
            id: pasted,
            value: 16.0,
        }
        .apply(&mut dst)
        .unwrap();
        assert_eq!(dst.line_length(bottom), Some(10.0), "the original stays");
        let copied_bottom = dst
            .curves
            .keys()
            .filter(|c| !s.curves.contains_key(*c))
            .find(|c| dst.line_length(*c).is_some_and(|l| (l - 16.0).abs() < 1e-6));
        assert!(copied_bottom.is_some(), "the copy is 16 wide");
    }

    /// #804: a spline comes with its through points, and a point picked on its own with
    /// nothing else. What ties the copy to the rest stays behind: a box select's end of a line
    /// that leaves the box (deleting it would delete the line), a text's box, an Equal to a
    /// circle left behind and a point held on the X axis.
    #[test]
    fn extract_takes_defining_points_and_leaves_ties_behind() {
        let v = Vec2::new;
        let mut s = Sketch::new();
        crate::SketchOp::AddText {
            origin: v(0.0, -30.0),
            dir: v(1.0, 0.0),
            height: 10.0,
            style: crate::text::TextStyle::new("A"),
        }
        .apply(&mut s)
        .unwrap();
        let text_box = s.texts.values().next().unwrap().lines;
        let spline = s
            .add_spline(
                &[v(0.0, 0.0), v(5.0, 3.0), v(10.0, 0.0)],
                false,
                None,
                None,
                false,
            )
            .unwrap();
        let lone = s.add_point(v(20.0, 20.0));
        let end = s.add_point(v(30.0, 20.0));
        let other = s.add_point(v(50.0, 20.0));
        let line = s.curves.insert(Curve {
            kind: CurveKind::Line { a: end, b: other },
            construction: false,
        });
        s.constraints
            .insert(ConstraintOf::Horizontal(crate::Orient::Line(
                CurveRef::Curve(line),
            )));
        let circle = |s: &mut Sketch, x: f64| {
            let center = s.add_point(v(x, 0.0));
            s.curves.insert(Curve {
                kind: CurveKind::Circle {
                    center,
                    radius: 2.0,
                },
                construction: false,
            })
        };
        let (kept, left) = (circle(&mut s, 40.0), circle(&mut s, 60.0));
        let kept_center = s.curve_points(kept)[0];
        s.constraints.insert(ConstraintOf::Equal(
            CurveRef::Curve(kept),
            CurveRef::Curve(left),
        ));
        s.constraints.insert(ConstraintOf::PointOnCurve(
            PointRef::Point(kept_center),
            CurveRef::XAxis,
        ));

        let picked_curves = [spline, kept, text_box[0]];
        let (curves, points) = copyable(&s, &picked_curves, &[lone, end]);
        assert_eq!(curves, vec![spline, kept], "not the text's box");
        assert_eq!(points, vec![lone], "not the line's end");
        let copy = extract(&s, &picked_curves, &[lone, end]);
        assert_eq!(copy.curves.len(), 2);
        assert_eq!(
            copy.points.len(),
            5,
            "the spline's three points, the circle's centre and the lone point"
        );
        assert!(copy.points.contains_key(lone) && !copy.points.contains_key(end));
        assert!(copy.constraints.is_empty(), "{:?}", copy.constraints);
        assert!(copy.texts.is_empty());

        // Cut deletes what was copied: the line keeps its end.
        let mut cut = s.clone();
        SketchOp::Delete {
            curves,
            points,
            dimensions: vec![],
            constraints: vec![],
        }
        .apply(&mut cut)
        .unwrap();
        assert!(cut.curves.contains_key(line) && cut.points.contains_key(end));
        assert_eq!(cut.texts.len(), 1);

        let mut dst = Sketch::new();
        paste(&mut dst, &copy, Vec2::ZERO, &[]);
        assert_eq!(dst.curves.len(), 2);
        assert_eq!(dst.points.len(), 5);
        assert!(dst.point_at(v(5.0, 3.0), 1e-9).is_some());
    }

    /// Two circles Equal to a first one of Ø20, whose diameter is dimensioned.
    fn equal_holes() -> (Sketch, [CurveId; 3]) {
        let mut s = Sketch::new();
        let holes = [0.0, 30.0, 60.0].map(|x| {
            let center = s.add_point(Vec2::new(x, 0.0));
            s.curves.insert(Curve {
                kind: CurveKind::Circle {
                    center,
                    radius: 10.0,
                },
                construction: false,
            })
        });
        for h in &holes[1..] {
            s.constraints.insert(ConstraintOf::Equal(
                CurveRef::Curve(holes[0]),
                CurveRef::Curve(*h),
            ));
        }
        s.dimensions.insert(Dimension::new(
            DimensionKind::Diameter { curve: holes[0] },
            20.0,
            5.0,
        ));
        (s, holes)
    }

    fn radius(s: &Sketch, c: CurveId) -> f64 {
        match s.curves[c].kind {
            CurveKind::Circle { radius, .. } => radius,
            _ => panic!("a circle"),
        }
    }

    /// The curves of `s` that aren't in `before`, after pasting the copy of `curves` made in
    /// `before`.
    fn copy_paste(
        before: &Sketch,
        s: &mut Sketch,
        curves: &[CurveId],
        equal_to: Vec<(CurveId, CurveId)>,
    ) -> Vec<CurveId> {
        SketchOp::Paste {
            sketch: Box::new(extract(before, curves, &[])),
            offset: Vec2::new(0.0, 50.0),
            equal_to,
        }
        .apply(s)
        .unwrap();
        s.curves
            .keys()
            .filter(|c| !before.curves.contains_key(*c))
            .collect()
    }

    /// #804: pasted back into the same sketch, a copied hole stays Equal to the hole it was
    /// equal to, and follows its dimension. The original keeps its size, even where the copy
    /// was made before it changed.
    #[test]
    fn a_paste_into_the_same_sketch_stays_equal_to_the_original() {
        let (s, [first, second, third]) = equal_holes();
        let ties = left_behind_equals(&s, &[second]);
        assert_eq!(ties, vec![(second, first)]);
        let mut t = s.clone();
        let pasted = copy_paste(&s, &mut t, &[second], ties.clone());
        assert_eq!(pasted.len(), 1);
        assert_eq!(t.constraints.len(), s.constraints.len() + 1);
        assert_eq!(
            crate::solve::analyze(&t).dof,
            crate::solve::analyze(&s).dof + 2,
            "only where the copy is stays free"
        );
        let (id, _) = t.dimensions.iter().next().unwrap();
        SketchOp::SetDimensionValue { id, value: 34.0 }
            .apply(&mut t)
            .unwrap();
        for c in [first, second, third, pasted[0]] {
            assert!((radius(&t, c) - 17.0).abs() < 1e-9);
        }
        assert!(crate::solve::conflicts(&t).is_empty());
        // Pasted once more from the copy of when the holes were Ø20: it takes today's size.
        let before: Vec<CurveId> = t.curves.keys().collect();
        copy_paste(&s, &mut t, &[second], ties);
        let again = t.curves.keys().find(|c| !before.contains(c)).unwrap();
        assert!((radius(&t, again) - 17.0).abs() < 1e-9);
        // Without a dimension to hold it, too: the copy changes, not the original.
        let mut free = s.clone();
        free.dimensions.clear();
        let ties = left_behind_equals(&free, &[second]);
        let copy = extract(&free, &[second], &[]);
        for h in [first, second, third] {
            let CurveKind::Circle { radius, .. } = &mut free.curves[h].kind else {
                unreachable!()
            };
            *radius = 4.0;
        }
        SketchOp::Paste {
            sketch: Box::new(copy),
            offset: Vec2::new(0.0, 50.0),
            equal_to: ties,
        }
        .apply(&mut free)
        .unwrap();
        for c in free.curves.keys() {
            assert!((radius(&free, c) - 4.0).abs() < 1e-9);
        }
    }

    /// #804: in another sketch there is nothing to stay equal to, even where the curve ids mean
    /// something there: the copy has its size and nothing else.
    #[test]
    fn a_paste_into_another_sketch_leaves_the_equal_behind() {
        let (s, [_, second, _]) = equal_holes();
        let mut other = Sketch::new();
        let copy = extract(&s, &[second], &[]);
        SketchOp::Paste {
            sketch: Box::new(copy),
            offset: Vec2::ZERO,
            equal_to: vec![],
        }
        .apply(&mut other)
        .unwrap();
        assert_eq!((other.curves.len(), other.constraints.len()), (1, 0));
        assert_eq!(radius(&other, other.curves.keys().next().unwrap()), 10.0);
        // A tie whose curve isn't there, or is another kind of curve, is left out too.
        let (a, b) = (
            other.add_point(Vec2::ZERO),
            other.add_point(Vec2::new(9.0, 0.0)),
        );
        let line = other.curves.insert(Curve {
            kind: CurveKind::Line { a, b },
            construction: false,
        });
        let before: Vec<CurveId> = other.curves.keys().collect();
        let gone = {
            let mut t = other.clone();
            let k = t.curves.insert(Curve {
                kind: CurveKind::Line { a, b },
                construction: false,
            });
            t.curves.remove(k);
            k
        };
        let copy = extract(&s, &[second], &[]);
        paste(
            &mut other,
            &copy,
            Vec2::ZERO,
            &[(second, line), (second, gone)],
        );
        assert_eq!(other.curves.len(), before.len() + 1);
        assert!(other.constraints.is_empty());
    }

    /// #804: copying the dimensioned hole itself. Its copy is equal to the original (through
    /// the second hole), so the copied diameter says nothing new and comes in driven; ties that
    /// repeat one another come in once. A slot's hidden Equal between its arcs isn't a tie.
    #[test]
    fn equals_kept_by_a_paste_over_define_nothing() {
        let (s, [first, second, third]) = equal_holes();
        let ties = left_behind_equals(&s, &[first]);
        assert_eq!(ties, vec![(first, second), (first, third)]);
        let mut t = s.clone();
        let pasted = copy_paste(&s, &mut t, &[first], ties);
        assert_eq!(t.constraints.len(), s.constraints.len() + 1, "one tie does");
        let a = crate::solve::analyze(&t);
        assert!(!a.has_conflicts() && a.redundant.is_empty());
        let copied = t
            .dimensions
            .values()
            .find(|d| d.kind == DimensionKind::Diameter { curve: pasted[0] })
            .unwrap();
        assert!(copied.driven);
        // Cut, the original is gone: the paste drives the others again.
        let mut cut = s.clone();
        SketchOp::Delete {
            curves: vec![first],
            points: vec![],
            dimensions: vec![],
            constraints: vec![],
        }
        .apply(&mut cut)
        .unwrap();
        assert!(cut.dimensions.is_empty());
        let ties = left_behind_equals(&s, &[first]);
        SketchOp::Paste {
            sketch: Box::new(extract(&s, &[first], &[])),
            offset: Vec2::ZERO,
            equal_to: ties,
        }
        .apply(&mut cut)
        .unwrap();
        let (id, d) = cut.dimensions.iter().next().unwrap();
        assert!(!d.driven);
        SketchOp::SetDimensionValue { id, value: 12.0 }
            .apply(&mut cut)
            .unwrap();
        for c in cut.curves.keys() {
            assert!((radius(&cut, c) - 6.0).abs() < 1e-9);
        }
    }

    /// #804: the second fillet of one use of the tool is Equal to the first without a glyph.
    /// Copied alone it stays so, and its Equal shows: the first one's radius drives all three.
    #[test]
    fn a_pasted_fillet_stays_equal_to_the_first() {
        let mut s = Sketch::new();
        SketchOp::AddPolyline {
            points: [(0.0, 0.0), (40.0, 0.0), (40.0, 30.0), (0.0, 30.0)]
                .map(|(x, y)| Vec2::new(x, y))
                .to_vec(),
            closed: true,
            construction: false,
            label: "Add lines",
        }
        .apply(&mut s)
        .unwrap();
        let corner = |s: &Sketch, x, y| s.point_at(Vec2::new(x, y), 1e-9).unwrap();
        let at = corner(&s, 0.0, 0.0);
        let first = crate::entity::fillet(&mut s, at, 5.0, None).unwrap();
        let at = corner(&s, 40.0, 30.0);
        let second = crate::entity::fillet(&mut s, at, 5.0, Some(first)).unwrap();
        let ties = left_behind_equals(&s, &[second]);
        assert_eq!(ties, vec![(second, first)]);
        let mut t = s.clone();
        let pasted = copy_paste(&s, &mut t, &[second], ties);
        let shown = t.constraints.iter().any(|(k, c)| {
            !t.quiet.constraints.contains(&k)
                && c.same_as(&ConstraintOf::Equal(
                    CurveRef::Curve(first),
                    CurveRef::Curve(pasted[0]),
                ))
        });
        assert!(shown);
        let (id, _) = t.dimensions.iter().next().unwrap();
        SketchOp::SetDimensionValue { id, value: 8.0 }
            .apply(&mut t)
            .unwrap();
        for c in [first, second, pasted[0]] {
            assert!((t.arc_geom(c).unwrap().radius - 8.0).abs() < 1e-9);
        }
        assert!(crate::solve::conflicts(&t).is_empty());
    }

    /// #804: what lies wholly among the copied curves comes along: an Equal between two
    /// copied circles, a whole polygon's side count (box-selected, or its curves clicked: its
    /// touch points come along; it then rebuilds the pasted polygon),
    /// and a slot's constraints, still without glyphs. Hidden reference geometry doesn't.
    #[test]
    fn extract_keeps_what_lies_among_the_copy() {
        let v = Vec2::new;
        let mut s = Sketch::new();
        for x in [0.0, 20.0] {
            SketchOp::AddCircle {
                center: v(x, 0.0),
                radius: 3.0,
                construction: false,
            }
            .apply(&mut s)
            .unwrap();
        }
        let circles: Vec<CurveId> = s.curves.keys().collect();
        s.constraints.insert(ConstraintOf::Equal(
            CurveRef::Curve(circles[0]),
            CurveRef::Curve(circles[1]),
        ));
        SketchOp::AddPolygon {
            center: v(0.0, 40.0),
            radius: 10.0,
            angle: 0.0,
            sides: 6,
            inscribed: true,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let polygon: Vec<CurveId> = s.curves.keys().filter(|c| !circles.contains(c)).collect();
        let (a, b) = (s.add_point(v(40.0, 0.0)), s.add_point(v(60.0, 0.0)));
        let source = s.curves.insert(Curve {
            kind: CurveKind::Line { a, b },
            construction: true,
        });
        let before: Vec<CurveId> = s.curves.keys().collect();
        SketchOp::Slot {
            source,
            width: 6.0,
            equal_to: None,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let slot: Vec<CurveId> = s
            .curves
            .keys()
            .filter(|c| !before.contains(c))
            .chain([source])
            .collect();
        assert!(
            !s.quiet.constraints.is_empty(),
            "the slot's own constraints are quiet"
        );
        let (a, b) = (s.add_point(v(0.0, -40.0)), s.add_point(v(10.0, -40.0)));
        let hidden = s.curves.insert(Curve {
            kind: CurveKind::Line { a, b },
            construction: false,
        });
        s.references.curves.insert(hidden);

        // As a box select round everything: the curves and the points (a polygon's touch
        // points are points of no curve).
        let all: Vec<CurveId> = s.curves.keys().collect();
        let all_points: Vec<PointId> = s.points.keys().collect();
        let (curves, _) = copyable(&s, &all, &all_points);
        assert!(!curves.contains(&hidden), "not the hidden reference");
        let copy = extract(&s, &all, &all_points);
        assert!(
            copy.constraints
                .values()
                .any(|c| matches!(c, ConstraintOf::Equal(..)))
        );
        assert!(
            copy.dimensions
                .values()
                .any(|d| matches!(d.kind, DimensionKind::Sides { .. })),
            "the whole polygon keeps its side count"
        );
        // Its sides and circle clicked, no points: its touch points come along.
        let clicked = extract(&s, &polygon, &[]);
        assert!(
            clicked
                .dimensions
                .values()
                .any(|d| matches!(d.kind, DimensionKind::Sides { .. })),
            "a clicked polygon keeps its side count"
        );
        let mut half = polygon.clone();
        half.truncate(3);
        let part = extract(&s, &half, &[]);
        assert!(
            part.dimensions
                .values()
                .all(|d| !matches!(d.kind, DimensionKind::Sides { .. })),
            "half a polygon doesn't"
        );

        let mut dst = Sketch::new();
        SketchOp::Paste {
            sketch: Box::new(extract(&s, &[polygon, slot].concat(), &all_points)),
            offset: v(100.0, 0.0),
            equal_to: vec![],
        }
        .apply(&mut dst)
        .unwrap();
        assert!(
            !dst.quiet.constraints.is_empty(),
            "the pasted slot's stay quiet"
        );
        assert!(crate::solve::conflicts(&dst).is_empty());
        let sides = dst
            .dimensions
            .iter()
            .find(|(_, d)| matches!(d.kind, DimensionKind::Sides { .. }))
            .map(|(k, _)| k)
            .unwrap();
        let count = |s: &Sketch| {
            s.curves
                .values()
                .filter(|c| matches!(c.kind, CurveKind::Line { .. }))
                .count()
        };
        let lines = count(&dst);
        SketchOp::SetDimensionValue {
            id: sides,
            value: 8.0,
        }
        .apply(&mut dst)
        .unwrap();
        assert_eq!(count(&dst), lines + 2, "the pasted polygon has 8 sides");
    }
}
