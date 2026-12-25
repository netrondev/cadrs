//! The T3 entity tools' geometry (`intro-to-sketching.md` S3.2–S10), following Onshape's help
//! (`reference/onshape/entity_tools.md`):
//!
//! - **Midpoint line** ([`midpoint_line`]): the first click is the middle; the line grows both
//!   ways, its middle held at a snapped point by a Midpoint constraint.
//! - **Aligned rectangle** ([`aligned_corners`], [`aligned_constraints`]): the first side's two
//!   ends, then the width square to it; opposite sides parallel, one corner square.
//! - **3-point circle**: [`crate::geom::circle_through`].
//! - **Polygon** ([`add_polygon`], [`set_polygon_sides`]): 3–50 equal sides on a construction
//!   circle, with its side count as a [`DimensionKind::Sides`] value ("6x"). Onshape's names:
//!   an *inscribed* polygon has the circle inscribed in it (the circle touches each side's
//!   middle, a hollow point there); a *circumscribed* one has the circle round it (its corners
//!   on the circle) (`entity_tools/polygon-inscribed-circumscribed.png`).
//! - **Slot** ([`slot`]): a line or arc becomes the spine of a slot: end arcs centred on its
//!   ends, joined by tangent sides (lines along a line, concentric arcs along an arc), with a
//!   Ø width on an end arc. Slots made together share one width (Equal).
//! - **Ellipse**: [`crate::CurveKind::Ellipse`], optionally with its axes ([`ellipse_axes`],
//!   #791): its major and minor axes as construction lines through the center, held to it.
//! - **Fillet** ([`fillet`]): trims two lines meeting at a corner and joins them with a
//!   tangent arc. The corner stays as a *virtual sharp* (a hollow point on both lines), so
//!   dimensions and constraints to it hold. The first fillet gets the radius dimension, the
//!   others made in the same use are Equal to it (one "R" drives them all,
//!   `entity_tools/sketchfilletvertexexample.png`).
//! - **Curvature-continuous corner** ([`fillet_curvature`], issue #578): the fillet with no
//!   break in curvature where it meets the lines: a spline, sized by its distance along each.
//! - **Chamfer** ([`chamfer`]): trims two lines and joins them with a line, with two
//!   distances measured along the lines from the corner, which stays as a point with dash-dot
//!   construction extensions to the chamfer's ends (`entity_tools/chamfer-creation-01.png`).
//! - **Point**: [`crate::SketchOp::AddPoint`].

use std::f64::consts::{PI, TAU};

use crate::constraint::{Constraint, ConstraintOf, CurveRef, PointRef};
use crate::{Curve, CurveId, CurveKind, Dimension, DimensionKind, PointId, Sketch, Vec2};

/// The fewest and most sides a polygon has (S7.4).
pub const MIN_SIDES: u32 = 3;
pub const MAX_SIDES: u32 = 50;
/// The side count a new polygon starts with.
pub const DEFAULT_SIDES: u32 = 6;

// ---------------------------------------------------------------------------------------------
// Ellipse axes

/// Adds the axes of `ellipse` as construction lines (#791): the axis through the ellipse's
/// major point (the line shares it) to the point opposite, and the axis square to it between
/// the two minor ends. Returns the two lines, the one through the major point first (the major
/// axis, unless the minor radius has grown past the major one). Their other three ends are new
/// points, not merged with points already there.
///
/// Four ordinary constraints hold them (shown, and deletable like any): the center is the
/// midpoint of both, they are perpendicular, and one minor end lies on the ellipse. The other
/// ends follow by symmetry, so the axes add no freedom and no constraint is redundant (a
/// point-on-curve at the opposite ends would be). The axes then move with the ellipse when it
/// is dragged or dimensioned, can be dimensioned and constrained like any lines, and stay when
/// the ellipse is deleted, still square to each other (and centred on its center if something
/// else keeps that point).
pub fn ellipse_axes(s: &mut Sketch, ellipse: CurveId) -> Result<[CurveId; 2], String> {
    let Some(CurveKind::Ellipse {
        center,
        major,
        minor,
    }) = s.curves.get(ellipse).map(|c| c.kind)
    else {
        return Err("only a whole ellipse has axes".into());
    };
    let (c, m) = (s.pos(center), s.pos(major));
    let half_minor = (m - c).normalize().perp() * minor;
    let opposite = s.add_point(c * 2.0 - m);
    let (n1, n2) = (s.add_point(c + half_minor), s.add_point(c - half_minor));
    let line = |s: &mut Sketch, a, b| {
        s.curves.insert(Curve {
            kind: CurveKind::Line { a, b },
            construction: true,
        })
    };
    let major_axis = line(s, major, opposite);
    let minor_axis = line(s, n1, n2);
    let (pr, cr) = (PointRef::Point, CurveRef::Curve);
    for k in [
        ConstraintOf::Midpoint(pr(center), cr(major_axis)),
        ConstraintOf::Midpoint(pr(center), cr(minor_axis)),
        ConstraintOf::Perpendicular(cr(major_axis), cr(minor_axis)),
        ConstraintOf::PointOnCurve(pr(n1), cr(ellipse)),
    ] {
        s.add_constraint(k);
    }
    Ok([major_axis, minor_axis])
}

/// The axes `ellipse` has from [`ellipse_axes`] (major, minor), while all four of their
/// constraints hold them to it; empty otherwise. The major axis is a line through its major
/// point and the minor one a line with an end on it, each with its center as midpoint, and the
/// two perpendicular. Another ellipse's axes are not its own even where they share its center
/// or major point: they are square to that ellipse's minor axis, not this one's.
pub fn ellipse_axis_lines(s: &Sketch, ellipse: CurveId) -> Vec<CurveId> {
    let Some(CurveKind::Ellipse { center, major, .. }) = s.curves.get(ellipse).map(|c| c.kind)
    else {
        return Vec::new();
    };
    let has = |c: Constraint| s.constraints.values().any(|x| x.same_as(&c));
    let on_ellipse = |p| {
        has(ConstraintOf::PointOnCurve(
            PointRef::Point(p),
            CurveRef::Curve(ellipse),
        ))
    };
    let halved: Vec<(CurveId, PointId, PointId)> = s
        .constraints
        .values()
        .filter_map(|c| match *c {
            ConstraintOf::Midpoint(PointRef::Point(p), CurveRef::Curve(l)) if p == center => {
                let (a, b) = s.curve_ends(l)?;
                Some((l, a, b))
            }
            _ => None,
        })
        .collect();
    for &(m, a, b) in &halved {
        if a != major && b != major {
            continue;
        }
        for &(n, c, d) in &halved {
            if n != m
                && (on_ellipse(c) || on_ellipse(d))
                && has(ConstraintOf::Perpendicular(
                    CurveRef::Curve(m),
                    CurveRef::Curve(n),
                ))
            {
                return vec![m, n];
            }
        }
    }
    Vec::new()
}

// ---------------------------------------------------------------------------------------------
// Midpoint line and aligned rectangle

/// The ends of a midpoint line with its middle at `mid` and one end at `end`.
pub fn midpoint_line(mid: Vec2, end: Vec2) -> (Vec2, Vec2) {
    (mid * 2.0 - end, end)
}

/// The corners of an aligned rectangle: the first side from `p0` to `p1`, and the width set by
/// `p2` (its distance from that side's line, on its side). In order around the rectangle.
pub fn aligned_corners(p0: Vec2, p1: Vec2, p2: Vec2) -> [Vec2; 4] {
    let u = (p1 - p0).normalize();
    let n = u.perp();
    let w = (p2 - p0).dot(n);
    [p0, p1, p1 + n * w, p0 + n * w]
}

/// The constraints an aligned rectangle gets (by position, for
/// [`crate::SketchOp::AddConstraints`]): one corner square and opposite sides parallel, like a
/// corner rectangle's but without Horizontal, so it keeps its angle.
pub fn aligned_constraints(c: [Vec2; 4]) -> Vec<crate::ConstraintSpec> {
    use crate::constraint::CurveSpec;
    let side = |i: usize| CurveSpec::Between(c[i], c[(i + 1) % 4]);
    vec![
        ConstraintOf::Perpendicular(side(0), side(1)),
        ConstraintOf::Parallel(side(0), side(2)),
        ConstraintOf::Parallel(side(1), side(3)),
    ]
}

// ---------------------------------------------------------------------------------------------
// Polygon

/// The side count for a drag of `steps` (positive: more sides) from `base`, kept in range.
pub fn sides_for(base: u32, steps: i32) -> u32 {
    (base as i32 + steps).clamp(MIN_SIDES as i32, MAX_SIDES as i32) as u32
}

/// A polygon's corners: `n` of them round `center`. `angle` is the direction of the size
/// point: a corner for a circumscribed polygon (corners on the circle of radius `radius`), the
/// middle of a side for an inscribed one (the circle touches its sides).
pub fn polygon_corners(
    center: Vec2,
    radius: f64,
    angle: f64,
    n: u32,
    inscribed: bool,
) -> Vec<Vec2> {
    let n = n.max(MIN_SIDES);
    let step = TAU / n as f64;
    let (r, a0) = if inscribed {
        (radius / (PI / n as f64).cos(), angle + step / 2.0)
    } else {
        (radius, angle)
    };
    (0..n)
        .map(|k| center + Vec2::from_angle(a0 + step * k as f64) * r)
        .collect()
}

/// The parts of the polygon built on construction circle `circle`: its sides in order round
/// it, its corners, and (inscribed) the points where the circle touches the sides.
#[derive(Debug, Clone, PartialEq)]
pub struct PolygonParts {
    pub sides: Vec<CurveId>,
    pub corners: Vec<PointId>,
    pub touch: Vec<PointId>,
}

/// Finds the polygon on `circle`, if one is there.
pub fn polygon_parts(s: &Sketch, circle: CurveId, inscribed: bool) -> Option<PolygonParts> {
    let circle_ref = CurveRef::Curve(circle);
    let mut sides = Vec::new();
    let mut touch = Vec::new();
    if inscribed {
        // Hollow points on the circle, each the midpoint of a side.
        for c in s.constraints.values() {
            if let ConstraintOf::PointOnCurve(PointRef::Point(p), cr) = *c
                && cr == circle_ref
            {
                let side = s.constraints.values().find_map(|m| match *m {
                    ConstraintOf::Midpoint(PointRef::Point(q), CurveRef::Curve(l)) if q == p => {
                        Some(l)
                    }
                    _ => None,
                });
                if let Some(l) = side
                    && !sides.contains(&l)
                {
                    sides.push(l);
                    touch.push(p);
                }
            }
        }
    } else {
        let on: Vec<PointId> = s
            .constraints
            .values()
            .filter_map(|c| match *c {
                ConstraintOf::PointOnCurve(PointRef::Point(p), cr) if cr == circle_ref => Some(p),
                _ => None,
            })
            .collect();
        for (k, c) in &s.curves {
            if let CurveKind::Line { a, b } = c.kind
                && on.contains(&a)
                && on.contains(&b)
            {
                sides.push(k);
            }
        }
    }
    if sides.len() < MIN_SIDES as usize {
        return None;
    }
    // Order the sides round the center.
    let center = match s.curves.get(circle)?.kind {
        CurveKind::Circle { center, .. } => s.pos(center),
        _ => return None,
    };
    let mid = |l: CurveId| {
        let (a, b) = s.curve_ends(l).unwrap_or_default();
        s.pos(a).midpoint(s.pos(b))
    };
    let mut order: Vec<usize> = (0..sides.len()).collect();
    order.sort_by(|i, j| {
        crate::geom::norm_angle((mid(sides[*i]) - center).angle())
            .total_cmp(&crate::geom::norm_angle((mid(sides[*j]) - center).angle()))
    });
    let sides: Vec<CurveId> = order.iter().map(|i| sides[*i]).collect();
    let touch: Vec<PointId> = if inscribed {
        order.iter().map(|i| touch[*i]).collect()
    } else {
        Vec::new()
    };
    let mut corners = Vec::new();
    for l in &sides {
        if let Some((a, b)) = s.curve_ends(*l) {
            for p in [a, b] {
                if !corners.contains(&p) {
                    corners.push(p);
                }
            }
        }
    }
    Some(PolygonParts {
        sides,
        corners,
        touch,
    })
}

/// The points that are not drawn: a curvature-continuous corner's between its ends, and the
/// touch points of inscribed polygons but one: Onshape shows one hollow point,
/// on the side the "Nx" label's leader points at (`entity_tools/polygon-inscribed-circumscribed.png`).
pub fn hidden_touch_points(s: &Sketch) -> Vec<PointId> {
    let mut out = Vec::new();
    for d in s.dimensions.values() {
        let crate::DimensionKind::Sides {
            circle,
            inscribed: true,
        } = d.kind
        else {
            continue;
        };
        let Some(parts) = polygon_parts(s, circle, true) else {
            continue;
        };
        let Some(CurveKind::Circle { center, .. }) = s.curves.get(circle).map(|c| c.kind) else {
            continue;
        };
        let c = s.pos(center);
        let u = Vec2::from_angle(d.offset);
        // The side the leader points at (as `dimension::layout` picks it).
        let shown = parts.touch.iter().copied().max_by(|a, b| {
            (s.pos(*a) - c)
                .normalize()
                .dot(u)
                .total_cmp(&(s.pos(*b) - c).normalize().dot(u))
        });
        out.extend(parts.touch.iter().copied().filter(|p| Some(*p) != shown));
    }
    // A curvature-continuous corner's points between its ends (#578): the corner places them.
    for c in s.constraints.values() {
        if let ConstraintOf::Corner(CurveRef::Curve(k), _) = *c
            && let Some(d) = s.splines.get(k)
            && d.points.len() > 2
        {
            out.extend(&d.points[1..d.points.len() - 1]);
        }
    }
    out
}

/// Adds a polygon: its construction circle (center, radius), `n` sides and their constraints,
/// and its side-count value. Returns the circle.
pub fn add_polygon(
    s: &mut Sketch,
    center: Vec2,
    radius: f64,
    angle: f64,
    n: u32,
    inscribed: bool,
    construction: bool,
) -> Result<CurveId, String> {
    if !(radius.is_finite() && radius > 0.0) {
        return Err("a polygon needs a size".into());
    }
    let c = s.ensure_point(center);
    let circle = s.curves.insert(Curve {
        kind: CurveKind::Circle { center: c, radius },
        construction: true,
    });
    build_polygon(s, circle, angle, n, inscribed, construction)?;
    // The side count ("6x") sits outside, up and to the right, its arrow on the nearest side
    // (`polygon-inscribed-sides.png`). `offset` is the direction it sits in.
    s.dimensions.insert(Dimension::new(
        DimensionKind::Sides { circle, inscribed },
        n as f64,
        PI / 3.0,
    ));
    Ok(circle)
}

/// Builds the sides of a polygon on `circle` (which exists).
fn build_polygon(
    s: &mut Sketch,
    circle: CurveId,
    angle: f64,
    n: u32,
    inscribed: bool,
    construction: bool,
) -> Result<(), String> {
    let n = n.clamp(MIN_SIDES, MAX_SIDES);
    let (c, radius) = match s.curves.get(circle).map(|c| c.kind) {
        Some(CurveKind::Circle { center, radius }) => (center, radius),
        _ => return Err("the polygon's circle is gone".into()),
    };
    let center = s.pos(c);
    let pos = polygon_corners(center, radius, angle, n, inscribed);
    let corners: Vec<PointId> = pos.iter().map(|p| s.add_point(*p)).collect();
    s.quiet.points.extend(corners.iter().copied());
    let nn = corners.len();
    let mut sides = Vec::new();
    for k in 0..nn {
        sides.push(s.curves.insert(Curve {
            kind: CurveKind::Line {
                a: corners[k],
                b: corners[(k + 1) % nn],
            },
            construction,
        }));
    }
    let cref = CurveRef::Curve(circle);
    let pr = PointRef::Point;
    for k in 1..nn {
        s.add_quiet_constraint(ConstraintOf::Equal(
            CurveRef::Curve(sides[0]),
            CurveRef::Curve(sides[k]),
        ));
    }
    if inscribed {
        // The circle touches each side at its middle: a hollow point there.
        for (k, l) in sides.iter().enumerate() {
            let m = pos[k].midpoint(pos[(k + 1) % nn]);
            let t = s.add_point(m);
            s.quiet.points.insert(t);
            s.add_quiet_constraint(ConstraintOf::Midpoint(pr(t), CurveRef::Curve(*l)));
            s.add_quiet_constraint(ConstraintOf::PointOnCurve(pr(t), cref));
        }
        // Equal sides with their middles on a circle still leave an even polygon free to
        // shear (a square into a rhombus): two neighbouring corners equally far from the
        // center settle it.
        s.add_quiet_constraint(ConstraintOf::EqualDistance(
            pr(c),
            pr(corners[0]),
            pr(corners[1]),
        ));
    } else {
        for p in &corners {
            s.add_quiet_constraint(ConstraintOf::PointOnCurve(pr(*p), cref));
        }
    }
    Ok(())
}

/// Rebuilds the polygon on `circle` with `n` sides (S7.4: the side count edited later), keeping
/// its circle and the direction of its first corner (or touch point).
pub fn set_polygon_sides(s: &mut Sketch, circle: CurveId, n: u32) -> Result<(), String> {
    let inscribed = s
        .dimensions
        .values()
        .find_map(|d| match d.kind {
            DimensionKind::Sides {
                circle: c,
                inscribed,
            } if c == circle => Some(inscribed),
            _ => None,
        })
        .ok_or("no polygon on that circle")?;
    let parts = polygon_parts(s, circle, inscribed).ok_or("the polygon is gone")?;
    let center = match s.curves.get(circle).map(|c| c.kind) {
        Some(CurveKind::Circle { center, .. }) => s.pos(center),
        _ => return Err("the polygon's circle is gone".into()),
    };
    let first = if inscribed {
        s.pos(parts.touch[0])
    } else {
        let (a, _) = s.curve_ends(parts.sides[0]).ok_or("no side")?;
        s.pos(a)
    };
    let angle = (first - center).angle();
    let construction = s.curves[parts.sides[0]].construction;
    for l in &parts.sides {
        s.remove_curve(*l);
    }
    for p in parts.touch.iter().chain(&parts.corners) {
        if s.points.contains_key(*p) && !s.point_in_use(*p) {
            s.remove_point(*p);
        }
    }
    build_polygon(s, circle, angle, n, inscribed, construction)?;
    for d in s.dimensions.values_mut() {
        if let DimensionKind::Sides { circle: c, .. } = d.kind
            && c == circle
        {
            d.value = n as f64;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Slot

/// Makes a slot of `width` round `source` (a line or an arc). The width is a Ø dimension on its
/// first end arc, or, with `equal_to` (another slot's end arc, made in the same use of the
/// tool), an Equal constraint to it. Returns the first end arc.
pub fn slot(
    s: &mut Sketch,
    source: CurveId,
    width: f64,
    equal_to: Option<CurveId>,
    construction: bool,
) -> Result<CurveId, String> {
    if !(width.is_finite() && width > 0.0) {
        return Err("a slot needs a width".into());
    }
    let w = width / 2.0;
    let kind = s.curves.get(source).ok_or("the curve is gone")?.kind;
    let arc = |s: &mut Sketch, center: PointId, start: PointId, end: PointId| {
        s.curves.insert(Curve {
            kind: CurveKind::Arc { center, start, end },
            construction,
        })
    };
    let tangent = |s: &mut Sketch, a: CurveId, b: CurveId| {
        s.add_quiet_constraint(ConstraintOf::Tangent(
            CurveRef::Curve(a),
            CurveRef::Curve(b),
        ));
    };
    let (cap0, cap1) = match kind {
        CurveKind::Line { a, b } => {
            let (pa, pb) = (s.pos(a), s.pos(b));
            if pa.distance(pb) <= width * 1e-6 {
                return Err("the line has no length".into());
            }
            let u = (pb - pa).normalize();
            let n = u.perp();
            let (la1, lb1) = (s.add_point(pa + n * w), s.add_point(pb + n * w));
            let (la2, lb2) = (s.add_point(pa - n * w), s.add_point(pb - n * w));
            s.quiet.points.extend([la1, lb1, la2, lb2, a, b]);
            let side = |s: &mut Sketch, p: PointId, q: PointId| {
                s.curves.insert(Curve {
                    kind: CurveKind::Line { a: p, b: q },
                    construction,
                })
            };
            let side1 = side(s, la1, lb1);
            let side2 = side(s, la2, lb2);
            // Counter-clockwise round the back of each end.
            let cap0 = arc(s, a, la1, la2);
            let cap1 = arc(s, b, lb2, lb1);
            for cap in [cap0, cap1] {
                tangent(s, cap, side1);
                tangent(s, cap, side2);
            }
            s.add_quiet_constraint(ConstraintOf::Equal(
                CurveRef::Curve(cap0),
                CurveRef::Curve(cap1),
            ));
            (cap0, cap1)
        }
        CurveKind::Arc { center, start, end } => {
            let g = s.arc_geom(source).ok_or("no arc")?;
            if g.radius <= w * (1.0 + 1e-9) {
                return Err("the slot is wider than the arc".into());
            }
            let (ps, pe) = (s.pos(start), s.pos(end));
            let (rs, re) = ((ps - g.center).normalize(), (pe - g.center).normalize());
            let (o0, i0) = (s.add_point(ps + rs * w), s.add_point(ps - rs * w));
            let (o1, i1) = (s.add_point(pe + re * w), s.add_point(pe - re * w));
            s.quiet.points.extend([o0, i0, o1, i1, start, end, center]);
            let outer = arc(s, center, o0, o1);
            let inner = arc(s, center, i0, i1);
            let cap0 = arc(s, start, i0, o0);
            let cap1 = arc(s, end, o1, i1);
            for cap in [cap0, cap1] {
                tangent(s, cap, outer);
                tangent(s, cap, inner);
            }
            // The two end arcs are equal already (the inner arc's ends are both on its circle).
            (cap0, cap1)
        }
        _ => return Err("a slot needs a line or an arc".into()),
    };
    match equal_to.filter(|e| s.curves.contains_key(*e)) {
        Some(e) => {
            s.add_constraint(ConstraintOf::Equal(
                CurveRef::Curve(e),
                CurveRef::Curve(cap0),
            ));
        }
        None => {
            // "Ø…" over the higher end, its leader coming straight down onto it
            // (`entity_tools/slot-examples.png`).
            // The higher end: its circle's top is on the end arc or where the arc meets a side.
            let top = |c: CurveId| s.arc_geom(c).map_or(f64::MIN, |g| g.mid().y);
            let cap = if top(cap1) > top(cap0) { cap1 } else { cap0 };
            let angle = PI / 2.0;
            s.dimensions.insert(Dimension::new(
                DimensionKind::Diameter { curve: cap },
                width,
                angle,
            ));
        }
    }
    let _ = cap1;
    Ok(cap0)
}

/// Whether `curve` is a side or an end of a slot: an end is an arc round an end of another curve
/// (the line or arc the slot was made round), and a side is tangent to one.
pub fn slot_outline(s: &Sketch, curve: CurveId) -> bool {
    let cap = |k: CurveId| match s.curves.get(k).map(|c| c.kind) {
        Some(CurveKind::Arc { center, .. }) => s.curves_at(center).any(|c| {
            c != k
                && s.curve_ends(c)
                    .is_some_and(|(a, b)| a == center || b == center)
        }),
        _ => false,
    };
    cap(curve)
        || s.constraints.values().any(|c| match *c {
            ConstraintOf::Tangent(CurveRef::Curve(a), CurveRef::Curve(b)) => {
                (a == curve && cap(b)) || (b == curve && cap(a))
            }
            _ => false,
        })
}

// ---------------------------------------------------------------------------------------------
// Fillet and chamfer

/// The two lines meeting at `corner` (exactly two curves there, both lines), each with its
/// other end.
pub fn corner_lines(s: &Sketch, corner: PointId) -> Option<[(CurveId, PointId); 2]> {
    let at: Vec<CurveId> = s.curves_at(corner).collect();
    let [l1, l2] = at[..] else { return None };
    let other = |l: CurveId| match s.curves.get(l)?.kind {
        CurveKind::Line { a, b } if a == corner => Some(b),
        CurveKind::Line { a, b } if b == corner => Some(a),
        _ => None,
    };
    Some([(l1, other(l1)?), (l2, other(l2)?)])
}

/// The two curves meeting at `corner` that a fillet can round (Final re-audit, S9.1: lines and
/// arcs, exactly two curves there), each with its other end.
pub fn fillet_corner(s: &Sketch, corner: PointId) -> Option<[(CurveId, PointId); 2]> {
    let at: Vec<CurveId> = s.curves_at(corner).collect();
    let [l1, l2] = at[..] else { return None };
    let other = |l: CurveId| match s.curves.get(l)?.kind {
        CurveKind::Line { a, b }
        | CurveKind::Arc {
            start: a, end: b, ..
        } if a == corner => Some(b),
        CurveKind::Line { a, b }
        | CurveKind::Arc {
            start: a, end: b, ..
        } if b == corner => Some(a),
        _ => None,
    };
    Some([(l1, other(l1)?), (l2, other(l2)?)])
}

/// A curve at a fillet corner as the fillet sees it: its whole line or circle.
#[derive(Debug, Clone, Copy)]
enum Carrier {
    /// A point and the unit direction.
    Line(Vec2, Vec2),
    Circle(Vec2, f64),
}

impl Carrier {
    fn of(s: &Sketch, c: CurveId) -> Option<Self> {
        match s.curves.get(c)?.kind {
            CurveKind::Line { a, b } => {
                let (pa, pb) = (s.pos(a), s.pos(b));
                (pa.distance(pb) > 1e-12).then(|| Carrier::Line(pa, (pb - pa).normalize()))
            }
            CurveKind::Arc { .. } => s.arc_geom(c).map(|g| Carrier::Circle(g.center, g.radius)),
            _ => None,
        }
    }

    /// The carriers `r` away from it (both sides; a circle's inner one only if it's larger than
    /// nothing).
    fn offsets(self, r: f64) -> Vec<Carrier> {
        match self {
            Carrier::Line(p, u) => vec![
                Carrier::Line(p + u.perp() * r, u),
                Carrier::Line(p - u.perp() * r, u),
            ],
            Carrier::Circle(c, q) => {
                let mut v = vec![Carrier::Circle(c, q + r)];
                if q - r > 1e-9 {
                    v.push(Carrier::Circle(c, q - r));
                }
                v
            }
        }
    }

    /// Where a circle centred at `o` touches it.
    fn foot(self, o: Vec2) -> Vec2 {
        match self {
            Carrier::Line(p, u) => p + u * (o - p).dot(u),
            Carrier::Circle(c, q) => c + (o - c).normalize() * q,
        }
    }

    /// Where two carriers cross.
    fn crossings(self, o: Carrier) -> Vec<Vec2> {
        match (self, o) {
            (Carrier::Line(p, u), Carrier::Line(q, v)) => {
                let den = u.cross(v);
                if den.abs() < 1e-12 {
                    return vec![];
                }
                vec![p + u * ((q - p).cross(v) / den)]
            }
            (Carrier::Line(p, u), Carrier::Circle(c, r))
            | (Carrier::Circle(c, r), Carrier::Line(p, u)) => {
                let f = p + u * (c - p).dot(u);
                let h2 = r * r - f.distance(c).powi(2);
                if h2 < 0.0 {
                    return vec![];
                }
                let h = h2.sqrt();
                vec![f - u * h, f + u * h]
            }
            (Carrier::Circle(c0, r0), Carrier::Circle(c1, r1)) => {
                let d = c0.distance(c1);
                if d < 1e-12 || d > r0 + r1 || d < (r0 - r1).abs() {
                    return vec![];
                }
                let u = (c1 - c0) / d;
                let a = (r0 * r0 - r1 * r1 + d * d) / (2.0 * d);
                let h = (r0 * r0 - a * a).max(0.0).sqrt();
                let m = c0 + u * a;
                vec![m + u.perp() * h, m - u.perp() * h]
            }
        }
    }
}

/// True if `p`, on curve `c`'s carrier, lies on the curve strictly between its ends.
fn on_curve(s: &Sketch, c: CurveId, p: Vec2) -> bool {
    match s.curves.get(c).map(|c| c.kind) {
        Some(CurveKind::Line { a, b }) => {
            let (pa, pb) = (s.pos(a), s.pos(b));
            let t = (p - pa).dot(pb - pa) / pa.distance(pb).powi(2).max(1e-300);
            t > 1e-9 && t < 1.0 - 1e-9
        }
        Some(CurveKind::Arc { .. }) => s.arc_geom(c).is_some_and(|g| {
            let off = crate::geom::norm_angle((p - g.center).angle() - g.start_angle);
            off > 1e-9 && off < g.sweep - 1e-9
        }),
        _ => false,
    }
}

/// A fillet of `radius` where a line meets an arc or two arcs meet (S9.1): every circle of
/// that radius tangent to both carriers, kept if it touches both curves themselves and runs
/// smoothly from one into the other past the corner; the one touching nearest the corner.
fn fillet_geometry_curves(s: &Sketch, corner: PointId, radius: f64) -> Option<(Vec2, Vec2, Vec2)> {
    let [(c1, _), (c2, _)] = fillet_corner(s, corner)?;
    if !(radius.is_finite() && radius > 0.0) {
        return None;
    }
    let (k1, k2) = (Carrier::of(s, c1)?, Carrier::of(s, c2)?);
    let p = s.pos(corner);
    let (d1, d2) = (s.direction_from(c1, corner)?, s.direction_from(c2, corner)?);
    // A corner where the curves run on smoothly needs no fillet.
    if d1.cross(d2).abs() < 1e-6 && d1.dot(d2) < 0.0 {
        return None;
    }
    let mut best: Option<(f64, (Vec2, Vec2, Vec2))> = None;
    for o1 in k1.offsets(radius) {
        for o2 in k2.offsets(radius) {
            for o in o1.crossings(o2) {
                let (t1, t2) = (k1.foot(o), k2.foot(o));
                if !(on_curve(s, c1, t1) && on_curve(s, c2, t2)) {
                    continue;
                }
                // The short way round the fillet from t1 to t2 leaves t1 toward the corner and
                // arrives at t2 heading away from it.
                let ccw = (t1 - o).cross(t2 - o) > 0.0;
                let turn = |v: Vec2| if ccw { v.perp() } else { -v.perp() };
                let (at1, at2) = (turn(t1 - o), turn(t2 - o));
                if at1.dot(p - t1) <= 0.0 || at2.dot(t2 - p) <= 0.0 {
                    continue;
                }
                let score = t1.distance(p) + t2.distance(p);
                if best.is_none_or(|(b, _)| score < b) {
                    best = Some((score, (t1, t2, o)));
                }
            }
        }
    }
    best.map(|(_, g)| g)
}

/// Where a fillet of `radius` at `corner` touches its two lines, and its center: `None` if the
/// lines are in line or the fillet does not fit on them.
pub fn fillet_geometry(s: &Sketch, corner: PointId, radius: f64) -> Option<(Vec2, Vec2, Vec2)> {
    let Some([(_, a), (_, b)]) = corner_lines(s, corner) else {
        return fillet_geometry_curves(s, corner, radius);
    };
    let p = s.pos(corner);
    let (pa, pb) = (s.pos(a), s.pos(b));
    let (u1, u2) = ((pa - p).normalize(), (pb - p).normalize());
    let cos = u1.dot(u2).clamp(-1.0, 1.0);
    let theta = cos.acos();
    if !(1e-6..PI - 1e-6).contains(&theta) || radius.is_nan() || radius <= 0.0 {
        return None;
    }
    let t = radius / (theta / 2.0).tan();
    if t >= p.distance(pa) || t >= p.distance(pb) {
        return None;
    }
    let bis = (u1 + u2).normalize();
    let center = p + bis * (radius / (theta / 2.0).sin());
    Some((p + u1 * t, p + u2 * t, center))
}

/// The largest fillet that fits at `corner` (its lines' shorter length; where an arc meets it,
/// the largest radius [`fillet_geometry`] still finds, by bisection).
pub fn max_fillet(s: &Sketch, corner: PointId) -> Option<f64> {
    let Some([(_, a), (_, b)]) = corner_lines(s, corner) else {
        let [(_, a), (_, b)] = fillet_corner(s, corner)?;
        let p = s.pos(corner);
        let mut hi = p.distance(s.pos(a)).max(p.distance(s.pos(b))) * 4.0;
        let mut lo = 0.0;
        // Some radius must fit to begin with.
        let mut r = hi;
        while fillet_geometry(s, corner, r).is_none() {
            r /= 2.0;
            if r < 1e-9 {
                return None;
            }
        }
        lo = f64::max(lo, r);
        hi = hi.max(lo);
        if fillet_geometry(s, corner, hi).is_some() {
            return Some(hi);
        }
        for _ in 0..50 {
            let mid = (lo + hi) / 2.0;
            if fillet_geometry(s, corner, mid).is_some() {
                lo = mid
            } else {
                hi = mid
            }
        }
        return Some(lo);
    };
    let p = s.pos(corner);
    let (pa, pb) = (s.pos(a), s.pos(b));
    let (u1, u2) = ((pa - p).normalize(), (pb - p).normalize());
    let theta = u1.dot(u2).clamp(-1.0, 1.0).acos();
    Some(p.distance(pa).min(p.distance(pb)) * (theta / 2.0).tan())
}

/// The two lines the fillet arc `arc` joins, each as its end on the arc and its other end, with
/// the corner they would meet at.
fn fillet_lines(s: &Sketch, arc: CurveId) -> Option<(PointId, [(PointId, PointId); 2])> {
    let sharp = s.fillet_sharp(arc)?;
    let CurveKind::Arc { start, end, .. } = s.curves[arc].kind else {
        return None;
    };
    let line = |p: PointId| {
        s.curves_at(p)
            .filter(|k| *k != arc)
            .find_map(|k| match s.curves[k].kind {
                CurveKind::Line { a, b } => Some((p, if a == p { b } else { a })),
                _ => None,
            })
    };
    Some((sharp, [line(start)?, line(end)?]))
}

/// Whether the fillet `arc` still lies in its corner: each of its lines runs from the corner,
/// past where the arc leaves it, to its other end. An outline turned over by a radius it has no
/// room for fails this. (True of an arc that is no fillet of two lines.)
pub fn fillet_fits(s: &Sketch, arc: CurveId) -> bool {
    let Some((sharp, lines)) = fillet_lines(s, arc) else {
        return true;
    };
    let p = s.pos(sharp);
    lines.iter().all(|(on, far)| {
        let (t, l) = (s.pos(*on) - p, s.pos(*far) - p);
        t.dot(l) > 0.0 && t.length() < l.length()
    })
}

/// The radius the fillet `arc`, and those Equal to it, have no room for: a corner of angle θ
/// takes R / tan(θ / 2) of each of its lines, and two such corners share the line between them.
/// Counted with the corners where they are.
pub fn fillet_limit(s: &Sketch, arc: CurveId) -> Option<f64> {
    let mut group = vec![arc];
    let mut at = 0;
    while at < group.len() {
        for c in s.constraints.values() {
            let ConstraintOf::Equal(CurveRef::Curve(a), CurveRef::Curve(b)) = *c else {
                continue;
            };
            for (from, to) in [(a, b), (b, a)] {
                if from == group[at] && !group.contains(&to) {
                    group.push(to);
                }
            }
        }
        at += 1;
    }
    // Each corner: where it is, its lines, and how much of them a radius of 1 takes.
    #[allow(clippy::type_complexity)]
    let corners: Vec<(Vec2, [(PointId, PointId); 2], f64)> = group
        .iter()
        .filter_map(|c| {
            let (sharp, lines) = fillet_lines(s, *c)?;
            let p = s.pos(sharp);
            let [u, v] = lines.map(|(_, far)| (s.pos(far) - p).normalize());
            let theta = u.dot(v).clamp(-1.0, 1.0).acos();
            Some((p, lines, 1.0 / (theta / 2.0).tan()))
        })
        .collect();
    corners
        .iter()
        .flat_map(|(p, lines, k)| lines.iter().map(move |(_, far)| (p, far, k)))
        .map(|(p, far, k)| {
            let shared = corners
                .iter()
                .find(|(_, l, _)| l.iter().any(|(on, _)| on == far));
            match shared {
                Some((q, _, k2)) => p.distance(*q) / (k + k2),
                None => p.distance(s.pos(*far)) / k,
            }
        })
        .min_by(f64::total_cmp)
}

/// Replaces `corner` with `with` in `line` (or an arc).
fn move_end(s: &mut Sketch, line: CurveId, corner: PointId, with: PointId) {
    if let Some(c) = s.curves.get_mut(line)
        && let CurveKind::Line { a, b }
        | CurveKind::Arc {
            start: a, end: b, ..
        } = &mut c.kind
    {
        if *a == corner {
            *a = with;
        } else if *b == corner {
            *b = with;
        }
    }
}

#[cfg(test)]
mod fillet_held_tests;

/// True if `curve` is a projection whose source puts its ends back when the document
/// regenerates (a plane's line is not: its ends move along it).
fn ends_held_by_source(s: &Sketch, curve: CurveId) -> bool {
    s.constraints.values().any(|c| {
        matches!(*c, ConstraintOf::Use(CurveRef::Curve(k), link) if k == curve
            && !(matches!(link, crate::Link::Plane(_)) && s.carriers.contains_key(curve)))
    })
}

/// The points a Symmetric constraint between two lines or two arcs pairs, less the ones on
/// the mirror line that both share.
fn symmetric_pairs(
    s: &Sketch,
    a: CurveId,
    b: CurveId,
    axis: CurveRef,
) -> Option<Vec<(PointId, PointId)>> {
    let axis = crate::dimension::line_ends(s, axis)?;
    let ends = |x, y| crate::solve::symmetric_ends(s, x, y, axis);
    let mut pairs = match (s.curves.get(a)?.kind, s.curves.get(b)?.kind) {
        (CurveKind::Line { a: a1, b: b1 }, CurveKind::Line { a: a2, b: b2 }) => {
            ends((a1, b1), (a2, b2)).to_vec()
        }
        (
            CurveKind::Arc {
                center: c1,
                start: s1,
                end: e1,
            },
            CurveKind::Arc {
                center: c2,
                start: s2,
                end: e2,
            },
        ) => [vec![(c1, c2)], ends((s1, e1), (s2, e2)).to_vec()].concat(),
        _ => return None,
    };
    pairs.retain(|(p, q)| p != q);
    Some(pairs)
}

/// Moves Fix and Symmetric from `curve` to its points, before a fillet trims its end (issue
/// #686). On the curve they hold the trimmed end where the corner was, which conflicts with
/// the fillet. On the points they hold the corner, which stays as the virtual sharp.
fn hold_by_points(s: &mut Sketch, curve: CurveId) {
    let me = CurveRef::Curve(curve);
    let held: Vec<_> = s
        .constraints
        .iter()
        .filter(|(_, c)| match **c {
            ConstraintOf::FixCurve(k) => k == me,
            ConstraintOf::SymmetricCurves(a, b, _) => a == me || b == me,
            _ => false,
        })
        .map(|(id, c)| (id, *c))
        .collect();
    for (id, c) in held {
        let on_points: Vec<_> = match c {
            ConstraintOf::FixCurve(_) => s
                .curve_points(curve)
                .into_iter()
                .map(|p| ConstraintOf::FixPoint(PointRef::Point(p)))
                .collect(),
            ConstraintOf::SymmetricCurves(CurveRef::Curve(a), CurveRef::Curve(b), axis) => {
                let Some(pairs) = symmetric_pairs(s, a, b, axis) else {
                    continue;
                };
                pairs
                    .into_iter()
                    .map(|(p, q)| {
                        ConstraintOf::SymmetricPoints(PointRef::Point(p), PointRef::Point(q), axis)
                    })
                    .collect()
            }
            _ => continue,
        };
        s.constraints.remove(id);
        for c in on_points {
            s.add_constraint(c);
        }
    }
}

/// Fillets the corner where two lines, a line and an arc, or two arcs meet (S9.1). Returns
/// the fillet arc.
pub fn fillet(
    s: &mut Sketch,
    corner: PointId,
    radius: f64,
    equal_to: Option<CurveId>,
) -> Result<CurveId, String> {
    let [(l1, _), (l2, _)] = fillet_corner(s, corner).ok_or("not a corner of two lines or arcs")?;
    let (t1, t2, center) = fillet_geometry(s, corner, radius).ok_or("the fillet does not fit")?;
    if ends_held_by_source(s, l1) || ends_held_by_source(s, l2) {
        return Err("a used curve cannot be trimmed: its source holds its ends".into());
    }
    hold_by_points(s, l1);
    hold_by_points(s, l2);
    let construction = s.curves[l1].construction && s.curves[l2].construction;
    let (p1, p2, pc) = (s.add_point(t1), s.add_point(t2), s.add_point(center));
    s.quiet.points.extend([p1, p2]);
    move_end(s, l1, corner, p1);
    move_end(s, l2, corner, p2);
    crate::modify::drop_extent_dimensions(s, l1);
    crate::modify::drop_extent_dimensions(s, l2);
    // Counter-clockwise, the short way round (toward the corner).
    let g = crate::ArcGeom::ccw(center, t1, t2);
    let (start, end) = if g.sweep <= PI { (p1, p2) } else { (p2, p1) };
    let arc = s.curves.insert(Curve {
        kind: CurveKind::Arc {
            center: pc,
            start,
            end,
        },
        construction,
    });
    let pr = PointRef::Point;
    // The virtual sharp: the old corner, still on both lines.
    s.add_quiet_constraint(ConstraintOf::PointOnCurve(pr(corner), CurveRef::Curve(l1)));
    s.add_quiet_constraint(ConstraintOf::PointOnCurve(pr(corner), CurveRef::Curve(l2)));
    s.add_quiet_constraint(ConstraintOf::Tangent(
        CurveRef::Curve(arc),
        CurveRef::Curve(l1),
    ));
    s.add_quiet_constraint(ConstraintOf::Tangent(
        CurveRef::Curve(arc),
        CurveRef::Curve(l2),
    ));
    match equal_to.filter(|e| s.curves.contains_key(*e)) {
        Some(e) => {
            s.add_quiet_constraint(ConstraintOf::Equal(
                CurveRef::Curve(e),
                CurveRef::Curve(arc),
            ));
        }
        None => {
            // "R…" outside the corner, along the bisector (`sketchfilletvertexexample.png`).
            let out = (s.pos(corner) - center).normalize();
            s.dimensions.insert(Dimension::new(
                DimensionKind::Radius { curve: arc },
                radius,
                out.angle(),
            ));
        }
    }
    Ok(arc)
}

/// Where the two inner control points of a curvature-continuous corner's quintic sit along
/// each edge, as parts of the way from the corner's end to the sharp: fitted to the corner of
/// Apple's iPhone 16e drawing (issue #578), whose points the corner passes within 0.03 mm.
const CURVATURE_CORNER_SHAPE: (f64, f64) = (0.55, 0.663);

/// How many points a curvature-continuous corner's spline runs through: it is then within
/// two parts in ten thousand of the corner's size of the quintic it samples.
const CURVATURE_CORNER_POINTS: usize = 11;

/// A curvature-continuous (G2) corner (issue #578): the points of the natural spline
/// ([`crate::spline`], no end tangents) that leaves the straight edge at `from` heading for
/// `sharp`, and arrives at `to` on the edge leaving `sharp`. Its curvature is zero at both
/// ends, where it runs along the edges, and grows to its largest in the middle without
/// changing sign, so nothing shows where edge meets corner. `None` if the three are in line or
/// two of them are one point.
///
/// The points are samples of the quintic Bézier whose first three control points lie on the
/// first edge and last three on the second ([`CURVATURE_CORNER_SHAPE`]). A natural spline has
/// no curvature at its ends wherever its points are; the second point and the last but one
/// are moved off the quintic, square to their edges and by under a thousandth of the corner's
/// size, so that it also leaves along the edges.
pub fn curvature_corner(sharp: Vec2, from: Vec2, to: Vec2) -> Option<Vec<Vec2>> {
    let chord = from.distance(to);
    let (la, lb) = (sharp.distance(from), sharp.distance(to));
    if !(chord.is_finite() && chord > 1e-9 && la > 1e-9 && lb > 1e-9) {
        return None;
    }
    let (u0, u1) = ((sharp - from) / la, (to - sharp) / lb);
    if u0.cross(u1).abs() < 1e-6 {
        return None;
    }
    let (k1, k2) = CURVATURE_CORNER_SHAPE;
    let q = [
        from,
        from.lerp(sharp, k1),
        from.lerp(sharp, k2),
        to.lerp(sharp, k2),
        to.lerp(sharp, k1),
        to,
    ];
    let n = CURVATURE_CORNER_POINTS;
    let mut base: Vec<Vec2> = (0..n)
        .map(|i| {
            // De Casteljau.
            let t = i as f64 / (n - 1) as f64;
            let mut c = q;
            for k in (1..c.len()).rev() {
                for j in 0..k {
                    c[j] = c[j].lerp(c[j + 1], t);
                }
            }
            c[0]
        })
        .collect();
    base[0] = from;
    base[n - 1] = to;
    let (n0, n1) = (u0.perp(), u1.perp());
    let at = |x: [f64; 2]| {
        let mut p = base.clone();
        p[1] += n0 * x[0];
        p[n - 2] += n1 * x[1];
        p
    };
    // How far each end's direction is from its edge's.
    let miss = |p: &[Vec2]| {
        let d = crate::spline::derivatives(p, false, None, None);
        [u0.cross(d[0]) / chord, u1.cross(d[n - 1]) / chord]
    };
    // Newton's method on the two moves, its Jacobian by differences (two or three steps).
    let mut x = [0.0; 2];
    for _ in 0..8 {
        let f = miss(&at(x));
        if f[0].abs().max(f[1].abs()) < 1e-12 {
            break;
        }
        let e = chord * 1e-6;
        let (fa, fb) = (miss(&at([x[0] + e, x[1]])), miss(&at([x[0], x[1] + e])));
        let j = [
            [(fa[0] - f[0]) / e, (fb[0] - f[0]) / e],
            [(fa[1] - f[1]) / e, (fb[1] - f[1]) / e],
        ];
        let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
        if !(det.is_finite() && det.abs() > 1e-300) {
            return None;
        }
        x = [
            x[0] - (f[0] * j[1][1] - f[1] * j[0][1]) / det,
            x[1] - (j[0][0] * f[1] - j[1][0] * f[0]) / det,
        ];
    }
    let p = at(x);
    p.iter()
        .all(|v| v.x.is_finite() && v.y.is_finite())
        .then_some(p)
}

/// A corner [`fillet_curvature`] made: its spline and its distance dimensions (one when both
/// distances are the same).
#[derive(Debug, Clone, PartialEq)]
pub struct CornerParts {
    pub curve: CurveId,
    pub dims: Vec<crate::DimensionId>,
}

/// Rounds the corner where two lines meet with a curvature-continuous corner (issue #578, see
/// [`curvature_corner`]): it leaves the first line `d1` from the corner and the second `d2`
/// from it (in [`corner_lines`] order), or `d1` from it too without a `d2`. The old corner
/// stays as a virtual sharp, as a fillet's does. The spline's points are held where the
/// corner puts them ([`ConstraintOf::Corner`]), and its distances are dimensions from the
/// sharp: one, with the two held equal, or one for each.
pub fn fillet_curvature(
    s: &mut Sketch,
    corner: PointId,
    d1: f64,
    d2: Option<f64>,
) -> Result<CornerParts, String> {
    let [(l1, _), (l2, _)] = corner_lines(s, corner).ok_or("not a corner of two lines")?;
    let (e1, e2) = (d1, d2.unwrap_or(d1));
    let (t1, t2) = chamfer_geometry(s, corner, e1, e2).ok_or("the corner does not fit")?;
    let c = s.pos(corner);
    let pts = curvature_corner(c, t1, t2).ok_or("the corner does not fit")?;
    let construction = s.curves[l1].construction && s.curves[l2].construction;
    let points: Vec<PointId> = pts.iter().map(|p| s.add_point(*p)).collect();
    let (start, end) = (points[0], points[points.len() - 1]);
    s.quiet.points.extend([start, end]);
    move_end(s, l1, corner, start);
    move_end(s, l2, corner, end);
    let curve = s.curves.insert(Curve {
        kind: CurveKind::Spline { start, end },
        construction,
    });
    s.splines
        .insert(curve, crate::spline::SplineData::open(points));
    let pr = PointRef::Point;
    s.add_quiet_constraint(ConstraintOf::PointOnCurve(pr(corner), CurveRef::Curve(l1)));
    s.add_quiet_constraint(ConstraintOf::PointOnCurve(pr(corner), CurveRef::Curve(l2)));
    s.add_quiet_constraint(ConstraintOf::Corner(CurveRef::Curve(curve), pr(corner)));
    // The distances, outside the corner as a chamfer's are.
    let inside = (t1 + t2) * 0.5 - c;
    let dim = |s: &mut Sketch, p: PointId, t: Vec2, v: f64| {
        let n = -(t - c).normalize().perp();
        let side = if n.dot(inside) > 0.0 { -1.0 } else { 1.0 };
        let mut d = Dimension::new(DimensionKind::Aligned { a: corner, b: p }, v, 0.0);
        d.offset = side * ((e1 + e2) * 0.2 + 3.0);
        s.dimensions.insert(d)
    };
    let mut dims = vec![dim(s, start, t1, e1)];
    match d2 {
        Some(_) => dims.push(dim(s, end, t2, e2)),
        None => {
            s.add_quiet_constraint(ConstraintOf::EqualDistance(pr(corner), pr(start), pr(end)));
        }
    }
    Ok(CornerParts { curve, dims })
}

/// Where a chamfer at `corner` meets its two lines, `d1` along the first and `d2` along the
/// second (in [`corner_lines`] order); `None` if it does not fit.
pub fn chamfer_geometry(s: &Sketch, corner: PointId, d1: f64, d2: f64) -> Option<(Vec2, Vec2)> {
    let [(_, a), (_, b)] = corner_lines(s, corner)?;
    let p = s.pos(corner);
    let (pa, pb) = (s.pos(a), s.pos(b));
    if !(d1 > 0.0 && d2 > 0.0) || d1 >= p.distance(pa) || d2 >= p.distance(pb) {
        return None;
    }
    let (u1, u2) = ((pa - p).normalize(), (pb - p).normalize());
    if u1.cross(u2).abs() < 1e-9 {
        return None;
    }
    Some((p + u1 * d1, p + u2 * d2))
}

/// A chamfer [`chamfer`] made: its line, its two construction extensions (their lengths are
/// the two distances) and its distance dimensions (none when linked to another chamfer).
#[derive(Debug, Clone, PartialEq)]
pub struct ChamferParts {
    pub line: CurveId,
    pub ext: [CurveId; 2],
    pub dims: Vec<crate::DimensionId>,
}

/// The extensions of the earlier chamfer `equal_to` names, if both are still there: what a
/// chamfer is linked to.
pub fn chamfer_link(s: &Sketch, equal_to: Option<[CurveId; 2]>) -> Option<[CurveId; 2]> {
    equal_to.filter(|e| e.iter().all(|k| s.curves.contains_key(*k)))
}

/// Chamfers the corner where two lines meet (S9.2): `d1` along the first line, `d2` along the
/// second. With `equal_to` (the extensions of a chamfer made earlier in the same use), its two
/// distances are held equal to that chamfer's instead of getting dimensions of their own.
pub fn chamfer(
    s: &mut Sketch,
    corner: PointId,
    d1: f64,
    d2: f64,
    equal_to: Option<[CurveId; 2]>,
) -> Result<ChamferParts, String> {
    let [(l1, o1), (l2, o2)] = corner_lines(s, corner).ok_or("not a corner of two lines")?;
    // A linked chamfer takes each distance along the edge running the same way as the first
    // chamfer's (the horizontal distance along a horizontal edge, T3 judge).
    let (mut d1, mut d2, mut equal_to) = (d1, d2, equal_to);
    if let Some(e) = chamfer_link(s, equal_to) {
        let dir = |k: CurveId| {
            s.curve_ends(k)
                .map(|(a, b)| (s.pos(b) - s.pos(a)).normalize())
                .unwrap_or_default()
        };
        let c = s.pos(corner);
        let (u1, u2) = ((s.pos(o1) - c).normalize(), (s.pos(o2) - c).normalize());
        let (e0, e1) = (dir(e[0]), dir(e[1]));
        let straight = u1.dot(e0).abs() + u2.dot(e1).abs();
        let crossed = u1.dot(e1).abs() + u2.dot(e0).abs();
        if crossed > straight + 1e-9 {
            equal_to = Some([e[1], e[0]]);
            std::mem::swap(&mut d1, &mut d2);
        }
    }
    let (t1, t2) = chamfer_geometry(s, corner, d1, d2).ok_or("the chamfer does not fit")?;
    let construction = s.curves[l1].construction && s.curves[l2].construction;
    let (p1, p2) = (s.add_point(t1), s.add_point(t2));
    s.quiet.points.extend([p1, p2, corner]);
    move_end(s, l1, corner, p1);
    move_end(s, l2, corner, p2);
    let line = s.curves.insert(Curve {
        kind: CurveKind::Line { a: p1, b: p2 },
        construction,
    });
    // Dash-dot extensions from the chamfer's ends to the corner, in line with the edges.
    let mut ext = Vec::new();
    for (p, l) in [(p1, l1), (p2, l2)] {
        ext.push(s.curves.insert(Curve {
            kind: CurveKind::Line { a: corner, b: p },
            construction: true,
        }));
        s.add_quiet_constraint(ConstraintOf::PointOnCurve(
            PointRef::Point(corner),
            CurveRef::Curve(l),
        ));
    }
    let ext = [ext[0], ext[1]];
    if let Some(e) = chamfer_link(s, equal_to) {
        for i in 0..2 {
            s.add_quiet_constraint(ConstraintOf::Equal(
                CurveRef::Curve(e[i]),
                CurveRef::Curve(ext[i]),
            ));
        }
        return Ok(ChamferParts {
            line,
            ext,
            dims: Vec::new(),
        });
    }
    // The two distances, outside the corner (`chamfer-creation-01.png`).
    let c = s.pos(corner);
    let inside = (t1 + t2) * 0.5 - c;
    let dim = |s: &mut Sketch, p: PointId, t: Vec2, v: f64| {
        let u = (t - c).normalize();
        // `offset` is along −u.perp() from the corner (see `linear_frame`); away from the part.
        let n = -u.perp();
        let side = if n.dot(inside) > 0.0 { -1.0 } else { 1.0 };
        let mut d = Dimension::new(DimensionKind::Aligned { a: corner, b: p }, v, 0.0);
        d.offset = side * ((d1 + d2) * 0.4 + 3.0);
        s.dimensions.insert(d)
    };
    let k1 = dim(s, p1, t1, d1);
    let k2 = dim(s, p2, t2, d2);
    Ok(ChamferParts {
        line,
        ext,
        dims: vec![k1, k2],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::solve::{self, Status};
    use crate::{SketchOp, region};

    fn v(x: f64, y: f64) -> Vec2 {
        Vec2::new(x, y)
    }

    fn rect(s: &mut Sketch, w: f64, h: f64) {
        let c = [v(0.0, 0.0), v(w, 0.0), v(w, h), v(0.0, h)];
        SketchOp::Batch(vec![
            SketchOp::AddPolyline {
                points: c.to_vec(),
                closed: true,
                construction: false,
                label: "Add rectangle",
            },
            SketchOp::AddConstraints(crate::constraint::rectangle_constraints(c)),
        ])
        .apply(s)
        .unwrap();
    }

    fn side_lengths(s: &Sketch, parts: &PolygonParts) -> Vec<f64> {
        parts
            .sides
            .iter()
            .map(|l| s.line_length(*l).unwrap())
            .collect()
    }

    fn circle_of(s: &Sketch) -> CurveId {
        s.curves
            .iter()
            .find(|(_, c)| matches!(c.kind, CurveKind::Circle { .. }))
            .unwrap()
            .0
    }

    /// A w × h rectangle, its sides dimensioned, with the corners listed filleted alike.
    fn filleted_rect(w: f64, h: f64, r: f64, corners: &[Vec2]) -> (Sketch, crate::DimensionId) {
        let mut s = Sketch::new();
        rect(&mut s, w, h);
        let at = |s: &Sketch, q: Vec2| {
            s.points
                .iter()
                .find(|(_, p)| p.pos.distance(q) < 1e-6)
                .unwrap()
                .0
        };
        let c = [v(0.0, 0.0), v(w, 0.0), v(w, h)].map(|q| at(&s, q));
        for (a, b, len) in [(c[0], c[1], w), (c[1], c[2], h)] {
            s.dimensions
                .insert(Dimension::new(DimensionKind::Aligned { a, b }, len, 0.0));
        }
        let mut first = None;
        for q in corners {
            let p = at(&s, *q);
            let arc = fillet(&mut s, p, r, first).unwrap();
            first = first.or(Some(arc));
        }
        solve::solve(&mut s);
        let radius = s
            .dimensions
            .iter()
            .find(|(_, d)| matches!(d.kind, DimensionKind::Radius { .. }))
            .unwrap()
            .0;
        (s, radius)
    }

    /// The sides and ends of a slot are its outline; the line it is round is not, nor is a
    /// line drawn on from that one's end.
    #[test]
    fn a_slots_outline_is_told_from_its_middle() {
        let mut s = Sketch::new();
        for (a, b) in [(v(0.0, 0.0), v(30.0, 0.0)), (v(30.0, 0.0), v(50.0, 20.0))] {
            s.add_line(a, b);
        }
        let lines: Vec<CurveId> = s.curves.keys().collect();
        slot(&mut s, lines[0], 8.0, None, false).unwrap();
        let outline: Vec<CurveId> = s.curves.keys().filter(|k| !lines.contains(k)).collect();
        assert_eq!(outline.len(), 4);
        assert!(outline.iter().all(|c| slot_outline(&s, *c)));
        assert!(lines.iter().all(|c| !slot_outline(&s, *c)));
    }

    /// At a square corner a fillet takes its radius of each side: one corner of a 60 × 40
    /// rectangle has room below 40, two along the short side share its 40. A radius below that
    /// fits, one above turns the outline over.
    #[test]
    fn a_fillet_fits_up_to_the_side_it_shares() {
        let (w, h) = (60.0, 40.0);
        let ends = [v(w, 0.0), v(w, h)];
        for (corners, limit) in [(&ends[..1], h), (&ends[..], h / 2.0)] {
            let (s, dim) = filleted_rect(w, h, 5.0, corners);
            let arcs: Vec<CurveId> = s
                .curves
                .iter()
                .filter(|(_, c)| matches!(c.kind, CurveKind::Arc { .. }))
                .map(|(k, _)| k)
                .collect();
            assert_eq!(arcs.len(), corners.len());
            for a in &arcs {
                assert!((fillet_limit(&s, *a).unwrap() - limit).abs() < 1e-6);
            }
            for (r, fits) in [(0.9 * limit, true), (2.0 * limit, false)] {
                let mut t = s.clone();
                let _ = SketchOp::SetDimensionValue { id: dim, value: r }.apply(&mut t);
                assert_eq!(arcs.iter().all(|a| fillet_fits(&t, *a)), fits, "R{r}");
            }
        }
    }

    #[test]
    fn midpoint_lines_grow_both_ways() {
        let (a, b) = midpoint_line(v(1.0, 2.0), v(4.0, 6.0));
        assert_eq!(a, v(-2.0, -2.0));
        assert_eq!(b, v(4.0, 6.0));
        assert_eq!(a.midpoint(b), v(1.0, 2.0));
    }

    #[test]
    fn aligned_rectangle_keeps_its_angle() {
        let c = aligned_corners(v(0.0, 0.0), v(30.0, 40.0), v(-8.0, 20.0));
        // The width is square to the first side.
        assert!((c[1] - c[0]).dot(c[2] - c[1]).abs() < 1e-9);
        assert!(
            (c[0].distance(c[3]) - (v(-8.0, 20.0) - v(0.0, 0.0)).dot(v(-0.8, 0.6))).abs() < 1e-9
        );
        let mut s = Sketch::new();
        SketchOp::Batch(vec![
            SketchOp::AddPolyline {
                points: c.to_vec(),
                closed: true,
                construction: false,
                label: "Add rectangle",
            },
            SketchOp::AddConstraints(aligned_constraints(c)),
        ])
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.constraints.len(), 3);
        // Four points: 8 unknowns, 3 constraints: position (2), angle, width and height.
        assert_eq!(solve::analyze(&s).dof, 5);
        assert_eq!(region::regions(&s).len(), 1);
    }

    #[test]
    fn three_point_circle() {
        let (c, r) =
            crate::geom::circle_through(v(10.0, 0.0), v(0.0, 10.0), v(-10.0, 0.0)).unwrap();
        assert!(c.distance(v(0.0, 0.0)) < 1e-9 && (r - 10.0).abs() < 1e-9);
        assert!(crate::geom::circle_through(v(0.0, 0.0), v(1.0, 1.0), v(2.0, 2.0)).is_none());
    }

    #[test]
    fn polygons_are_regular_and_keep_four_freedoms() {
        for inscribed in [false, true] {
            for n in 3..=8 {
                let mut s = Sketch::new();
                SketchOp::AddPolygon {
                    center: v(5.0, 5.0),
                    radius: 20.0,
                    angle: 0.3,
                    sides: n,
                    inscribed,
                    construction: false,
                }
                .apply(&mut s)
                .unwrap();
                let circle = circle_of(&s);
                let parts = polygon_parts(&s, circle, inscribed).unwrap();
                assert_eq!(parts.sides.len(), n as usize);
                let lens = side_lengths(&s, &parts);
                assert!(lens.iter().all(|l| (l - lens[0]).abs() < 1e-6));
                // Center (2), size and rotation.
                let a = solve::analyze(&s);
                assert_eq!(a.dof, 4, "n={n} inscribed={inscribed}");
                assert!(a.conflicting.is_empty());
                let far = parts
                    .corners
                    .iter()
                    .map(|p| s.pos(*p).distance(v(5.0, 5.0)));
                let r = if inscribed {
                    20.0 / (PI / n as f64).cos()
                } else {
                    20.0
                };
                for d in far {
                    assert!((d - r).abs() < 1e-6, "n={n}");
                }
                // The side count is a value on the polygon.
                assert!(
                    s.dimensions
                        .values()
                        .any(|d| matches!(d.kind, DimensionKind::Sides { .. })
                            && d.value == n as f64)
                );
            }
        }
    }

    #[test]
    fn polygon_diameter_sizes_it() {
        // S7.3: the circle's diameter sets the size; the sides follow.
        let mut s = Sketch::new();
        SketchOp::AddPolygon {
            center: v(0.0, 0.0),
            radius: 10.0,
            angle: 0.0,
            sides: 6,
            inscribed: false,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let circle = circle_of(&s);
        SketchOp::SetDimension {
            dimension: Dimension::new(DimensionKind::Diameter { curve: circle }, 50.0, 0.0),
            moves: vec![],
            radii: vec![(circle, 25.0)],
        }
        .apply(&mut s)
        .unwrap();
        let parts = polygon_parts(&s, circle, false).unwrap();
        for l in side_lengths(&s, &parts) {
            // A hexagon's side is its circumradius.
            assert!((l - 25.0).abs() < 1e-6);
        }
    }

    #[test]
    fn side_count_edits_rebuild_the_polygon() {
        for inscribed in [false, true] {
            let mut s = Sketch::new();
            SketchOp::AddPolygon {
                center: v(0.0, 0.0),
                radius: 10.0,
                angle: 0.5,
                sides: 6,
                inscribed,
                construction: false,
            }
            .apply(&mut s)
            .unwrap();
            let id = s
                .dimensions
                .iter()
                .find(|(_, d)| matches!(d.kind, DimensionKind::Sides { .. }))
                .unwrap()
                .0;
            // (#205: a count typed as a formula of constants goes with the old count.)
            SketchOp::SetDimensionExpr {
                id,
                expr: Some("2*3".into()),
            }
            .apply(&mut s)
            .unwrap();
            SketchOp::SetDimensionValue { id, value: 8.0 }
                .apply(&mut s)
                .unwrap();
            assert_eq!(s.expression(id), None);
            let circle = circle_of(&s);
            let parts = polygon_parts(&s, circle, inscribed).unwrap();
            assert_eq!(parts.sides.len(), 8);
            assert_eq!(s.dimensions[id].value, 8.0);
            assert_eq!(solve::analyze(&s).dof, 4);
            // Only the circle and the octagon are left (plus touch points).
            let lines = s
                .curves
                .values()
                .filter(|c| matches!(c.kind, CurveKind::Line { .. }))
                .count();
            assert_eq!(lines, 8);
            let expect_points = 1 + 8 + if inscribed { 8 } else { 0 };
            assert_eq!(s.points.len(), expect_points);
            // Out of range is refused.
            assert!(
                SketchOp::SetDimensionValue { id, value: 2.0 }
                    .apply(&mut s.clone())
                    .is_err()
            );
            assert!(
                SketchOp::SetDimensionValue { id, value: 51.0 }
                    .apply(&mut s.clone())
                    .is_err()
            );
        }
    }

    #[test]
    fn line_slot_follows_its_source() {
        let mut s = Sketch::new();
        SketchOp::AddPolyline {
            points: vec![v(0.0, 0.0), v(40.0, 0.0)],
            closed: false,
            construction: true,
            label: "Add line",
        }
        .apply(&mut s)
        .unwrap();
        let src = s.curves.keys().next().unwrap();
        SketchOp::Slot {
            source: src,
            width: 10.0,
            equal_to: None,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        // Two end arcs and two sides, a Ø10 on an end arc.
        assert_eq!(s.curves.len(), 5);
        let d = s.dimensions.values().next().unwrap();
        assert!(matches!(d.kind, DimensionKind::Diameter { .. }) && d.value == 10.0);
        let r = region::regions(&s);
        assert_eq!(r.len(), 1);
        let area = 40.0 * 10.0 + PI * 25.0;
        assert!((r[0].area() - area).abs() < 1e-6);
        // With the source fixed, the slot is fully defined.
        s.add_constraint(ConstraintOf::FixCurve(CurveRef::Curve(src)));
        assert_eq!(solve::analyze(&s).dof, 0);
        // S6.3: moving the source's end moves the slot.
        let (a, b) = s.curve_ends(src).unwrap();
        s.constraints
            .retain(|_, c| !matches!(c, ConstraintOf::FixCurve(_)));
        assert!(solve::drag(
            &mut s,
            &solve::Drag::Points(vec![(a, v(0.0, 0.0)), (b, v(60.0, 0.0))]),
            &Default::default(),
        ));
        let r = region::regions(&s);
        assert!((r[0].area() - (60.0 * 10.0 + PI * 25.0)).abs() < 1e-6);
        // S6.2: the width edits.
        let wid = s.dimensions.keys().next().unwrap();
        SketchOp::SetDimensionValue {
            id: wid,
            value: 16.0,
        }
        .apply(&mut s)
        .unwrap();
        let r = region::regions(&s);
        assert!((r[0].area() - (60.0 * 16.0 + PI * 64.0)).abs() < 1e-6);
    }

    #[test]
    fn slots_made_together_share_a_width() {
        let mut s = Sketch::new();
        for y in [0.0, 30.0] {
            SketchOp::AddPolyline {
                points: vec![v(0.0, y), v(40.0, y)],
                closed: false,
                construction: true,
                label: "Add line",
            }
            .apply(&mut s)
            .unwrap();
        }
        let src: Vec<CurveId> = s.curves.keys().collect();
        let mut first = None;
        for c in &src {
            let cap = slot(&mut s, *c, 10.0, first, false).unwrap();
            first.get_or_insert(cap);
        }
        crate::solve::solve(&mut s);
        assert_eq!(s.dimensions.len(), 1);
        let wid = s.dimensions.keys().next().unwrap();
        SketchOp::SetDimensionValue {
            id: wid,
            value: 6.0,
        }
        .apply(&mut s)
        .unwrap();
        let areas: Vec<f64> = region::regions(&s).iter().map(|r| r.area()).collect();
        assert_eq!(areas.len(), 2);
        for a in areas {
            assert!((a - (40.0 * 6.0 + PI * 9.0)).abs() < 1e-6);
        }
    }

    #[test]
    fn arc_slot() {
        let mut s = Sketch::new();
        SketchOp::AddArc {
            center: v(0.0, 0.0),
            start: v(50.0, 0.0),
            end: v(0.0, 50.0),
            construction: true,
        }
        .apply(&mut s)
        .unwrap();
        let src = s.curves.keys().next().unwrap();
        SketchOp::Slot {
            source: src,
            width: 10.0,
            equal_to: None,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let r = region::regions(&s);
        assert_eq!(r.len(), 1);
        // A quarter ring (R45..R55) plus a full Ø10 circle made of the two end halves.
        let area = PI / 4.0 * (55.0f64.powi(2) - 45.0f64.powi(2)) + PI * 25.0;
        assert!((r[0].area() - area).abs() < 1e-6, "{}", r[0].area());
        s.add_constraint(ConstraintOf::FixCurve(CurveRef::Curve(src)));
        let a = solve::analyze(&s);
        assert_eq!(a.dof, 0);
        assert!(a.conflicting.is_empty() && a.conflicting_dimensions.is_empty());
    }

    #[test]
    fn fillet_trims_and_is_tangent() {
        let mut s = Sketch::new();
        rect(&mut s, 50.0, 30.0);
        let corner = s.point_at(v(50.0, 30.0), 1e-9).unwrap();
        let arc = fillet(&mut s, corner, 5.0, None).unwrap();
        crate::solve::solve(&mut s);
        let g = s.arc_geom(arc).unwrap();
        assert!((g.radius - 5.0).abs() < 1e-9);
        assert!(g.center.distance(v(45.0, 25.0)) < 1e-9);
        // A quarter turn, the short way.
        assert!((g.sweep - PI / 2.0).abs() < 1e-9);
        // The lines end where the arc starts.
        assert!(s.point_at(v(45.0, 30.0), 1e-9).is_some());
        assert!(s.point_at(v(50.0, 25.0), 1e-9).is_some());
        // The virtual sharp stays, hollow, on both lines.
        assert!(s.hollow_point(corner));
        let r = region::regions(&s);
        assert!((r[0].area() - (1500.0 - 25.0 + PI * 25.0 / 4.0)).abs() < 1e-6);
        // Tangent + coincident (shared) + radius dimension.
        assert_eq!(
            s.constraints
                .values()
                .filter(|c| matches!(c, ConstraintOf::Tangent(..)))
                .count(),
            2
        );
        assert!(
            s.dimensions
                .values()
                .any(|d| d.kind == DimensionKind::Radius { curve: arc })
        );
        // The radius drives it.
        let id = s.dimensions.keys().next().unwrap();
        SketchOp::SetDimensionValue { id, value: 8.0 }
            .apply(&mut s)
            .unwrap();
        let g = s.arc_geom(arc).unwrap();
        assert!((g.radius - 8.0).abs() < 1e-6);
        assert!(g.center.distance(v(42.0, 22.0)) < 1e-6, "{:?}", g.center);
        // A second fillet in the same use is equal to the first.
        let c2 = s.point_at(v(0.0, 0.0), 1e-9).unwrap();
        let arc2 = fillet(&mut s, c2, 8.0, Some(arc)).unwrap();
        crate::solve::solve(&mut s);
        assert_eq!(s.dimensions.len(), 1);
        SketchOp::SetDimensionValue { id, value: 4.0 }
            .apply(&mut s)
            .unwrap();
        assert!((s.arc_geom(arc2).unwrap().radius - 4.0).abs() < 1e-6);
        // Too big does not fit.
        let c3 = s.point_at(v(50.0, 0.0), 1e-9).unwrap();
        assert!(fillet(&mut s.clone(), c3, 40.0, None).is_err());
    }

    /// Issue #578: the corner of Apple's iPhone 16e drawing (Detail A), in from the side and down
    /// from the top.
    #[test]
    fn curvature_corner_fits_the_iphone_16e_corner() {
        use crate::spline::{bez_deriv, bez_second};
        let pts = curvature_corner(v(0.0, 0.0), v(15.89, 0.0), v(0.0, 16.14)).unwrap();
        let spans = crate::spline::spans(&pts, false, None, None);
        let curve = crate::spline::tessellate(&spans, 200);
        for p in [v(11.38, 0.07), v(6.97, 0.95), v(3.22, 3.40), v(0.06, 11.63)] {
            let d = curve.iter().map(|q| q.distance(p)).fold(f64::MAX, f64::min);
            assert!(d < 0.03, "{p:?} is {d} from the corner");
        }
        // The point the drawing gives one distance of: about 0.87 in, 7.20 down.
        let q = curve
            .iter()
            .min_by(|a, b| (a.y - 7.2).abs().total_cmp(&(b.y - 7.2).abs()))
            .unwrap();
        assert!((q.x - 0.87).abs() < 0.03, "{q:?}");
        // It leaves along the top edge and arrives along the side.
        let (first, last) = (spans[0], spans[spans.len() - 1]);
        assert!(bez_deriv(&first, 0.0).normalize().distance(v(-1.0, 0.0)) < 1e-9);
        assert!(bez_deriv(&last, 1.0).normalize().distance(v(0.0, 1.0)) < 1e-9);
        // No curvature at either end, one sign between, 10 mm at its tightest.
        let curvature = |b: &crate::spline::Bez, t: f64| {
            let d = bez_deriv(b, t);
            d.cross(bez_second(b, t)) / d.length().powi(3)
        };
        assert!(curvature(&first, 0.0).abs() < 1e-9);
        assert!(curvature(&last, 1.0).abs() < 1e-9);
        let mut tightest = 0.0f64;
        for b in &spans {
            for k in 0..=20 {
                let c = curvature(b, k as f64 / 20.0);
                assert!(c < 1e-9, "the corner turns back: {c}");
                tightest = tightest.max(-c);
            }
        }
        assert!((1.0 / tightest - 10.15).abs() < 0.2, "{}", 1.0 / tightest);
    }

    #[test]
    fn curvature_corner_needs_a_corner() {
        // In line, and no length.
        assert!(curvature_corner(v(5.0, 0.0), v(0.0, 0.0), v(10.0, 0.0)).is_none());
        assert!(curvature_corner(v(0.0, 0.0), v(0.0, 0.0), v(10.0, 0.0)).is_none());
        // Sharp and blunt corners, and unequal distances.
        for (from, to) in [
            (v(10.0, 0.0), v(3.0, 4.0)),
            (v(10.0, 0.0), v(-8.0, 2.0)),
            (v(0.0, -4.0), v(25.0, 0.0)),
        ] {
            let pts = curvature_corner(v(0.0, 0.0), from, to).unwrap();
            let spans = crate::spline::spans(&pts, false, None, None);
            let d0 = crate::spline::bez_deriv(&spans[0], 0.0).normalize();
            let d1 = crate::spline::bez_deriv(&spans[spans.len() - 1], 1.0).normalize();
            assert!(d0.distance((-from).normalize()) < 1e-9, "{from:?} {to:?}");
            assert!(d1.distance(to.normalize()) < 1e-9, "{from:?} {to:?}");
        }
    }

    #[test]
    fn curvature_fillet_trims_the_lines_and_keeps_the_sharp() {
        let mut s = Sketch::new();
        rect(&mut s, 50.0, 30.0);
        let corner = s.point_at(v(50.0, 30.0), 1e-9).unwrap();
        SketchOp::FilletCurvature {
            corner,
            d1: 10.0,
            d2: None,
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.splines.len(), 1);
        // One distance drives both sides.
        assert_eq!(s.dimensions.len(), 1);
        // The lines end where the corner starts.
        assert!(s.point_at(v(40.0, 30.0), 1e-6).is_some());
        assert!(s.point_at(v(50.0, 20.0), 1e-6).is_some());
        assert!(s.hollow_point(corner));
        // One region still: it lost less than a 10 mm fillet takes, more than nothing.
        let r = region::regions(&s);
        assert_eq!(r.len(), 1);
        let cut = 1500.0 - r[0].area();
        assert!(cut > 2.0 && cut < 100.0 * (1.0 - PI / 4.0), "{cut}");
        // Longer than its line does not fit.
        let c2 = s.point_at(v(0.0, 0.0), 1e-9).unwrap();
        assert!(fillet_curvature(&mut s.clone(), c2, 40.0, None).is_err());
    }

    /// The spline's inner points along its ends' edges, and the directions it ends in.
    fn corner_ends(s: &Sketch, curve: CurveId) -> (Vec2, Vec2, Vec2, Vec2) {
        let spans = s.splines[curve].spans(s);
        let (first, last) = (spans[0], spans[spans.len() - 1]);
        (
            first[0],
            crate::spline::bez_deriv(&first, 0.0).normalize(),
            last[3],
            crate::spline::bez_deriv(&last, 1.0).normalize(),
        )
    }

    #[test]
    fn curvature_fillet_keeps_a_fully_defined_rectangle_defined_and_follows_its_distances() {
        let mut s = Sketch::new();
        rect(&mut s, 50.0, 30.0);
        let o = s.point_at(v(0.0, 0.0), 1e-9).unwrap();
        let a = s.point_at(v(50.0, 0.0), 1e-9).unwrap();
        let b = s.point_at(v(50.0, 30.0), 1e-9).unwrap();
        s.add_constraint(ConstraintOf::Coincident(
            PointRef::Point(o),
            PointRef::Origin,
        ));
        s.dimensions.insert(Dimension::new(
            DimensionKind::Horizontal { a: o, b: a },
            50.0,
            -5.0,
        ));
        s.dimensions
            .insert(Dimension::new(DimensionKind::Vertical { a, b }, 30.0, 5.0));
        assert_eq!(solve::analyze(&s).dof, 0);
        let before: Vec<_> = s.dimensions.keys().collect();
        SketchOp::FilletCurvature {
            corner: b,
            d1: 8.0,
            d2: Some(12.0),
        }
        .apply(&mut s)
        .unwrap();
        let an = solve::analyze(&s);
        assert_eq!(an.dof, 0);
        assert!(an.conflicting.is_empty() && an.conflicting_dimensions.is_empty());
        assert!(an.curves.values().all(|st| *st == Status::Full));
        let (curve, _) = s.splines.iter().next().unwrap();
        // Its two distances are dimensions; each moves its own end, and the corner follows.
        let dims: Vec<_> = s
            .dimensions
            .keys()
            .filter(|k| !before.contains(k))
            .collect();
        assert_eq!(dims.len(), 2);
        for id in dims {
            let was = s.dimensions[id].value;
            SketchOp::SetDimensionValue {
                id,
                value: was + 5.0,
            }
            .apply(&mut s)
            .unwrap();
        }
        let (p0, d0, p1, d1) = corner_ends(&s, curve);
        let sharp = v(50.0, 30.0);
        let (from, to) = (p0, p1);
        let mut far = [from.distance(sharp), to.distance(sharp)];
        far.sort_by(f64::total_cmp);
        assert!(
            (far[0] - 13.0).abs() < 1e-6 && (far[1] - 17.0).abs() < 1e-6,
            "{far:?}"
        );
        for p in [from, to] {
            assert!(
                (p.x - 50.0).abs() < 1e-6 || (p.y - 30.0).abs() < 1e-6,
                "{p:?}"
            );
        }
        // Still along its lines at both ends, and the corner those ends make.
        assert!(d0.distance((sharp - from).normalize()) < 1e-9, "{d0:?}");
        assert!(d1.distance((to - sharp).normalize()) < 1e-9, "{d1:?}");
        let want = curvature_corner(sharp, from, to).unwrap();
        for (k, q) in s.splines[curve].points.iter().zip(want) {
            assert!(s.pos(*k).distance(q) < 1e-6);
        }
        assert_eq!(solve::analyze(&s).dof, 0);
    }

    #[test]
    fn fillet_where_a_line_meets_an_arc() {
        // Final re-audit, S9.1: a line from the left ending at (40, 0) and an arc of radius 20
        // about (60, 0) rising from there (counter-clockwise from (60, 20) to (40, 0)). An R5
        // fillet outside the arc's circle: its center 5 above the line and 25 from (60, 0), at
        // (60 − √600, 5); it touches the line at (60 − √600, 0) and the arc at
        // (60 − 0.8·√600, 4).
        let mut s = Sketch::new();
        let (a, p, e) = (
            s.add_point(v(0.0, 0.0)),
            s.add_point(v(40.0, 0.0)),
            s.add_point(v(60.0, 20.0)),
        );
        let c = s.add_point(v(60.0, 0.0));
        let line = s.curves.insert(Curve {
            kind: CurveKind::Line { a, b: p },
            construction: false,
        });
        let arc = s.curves.insert(Curve {
            kind: CurveKind::Arc {
                center: c,
                start: e,
                end: p,
            },
            construction: false,
        });
        assert!(corner_lines(&s, p).is_none());
        assert!(fillet_corner(&s, p).is_some());
        let k = 600f64.sqrt();
        let (t1, t2, o) = fillet_geometry(&s, p, 5.0).unwrap();
        assert!(o.distance(v(60.0 - k, 5.0)) < 1e-9, "{o:?}");
        assert!(
            t1.distance(v(60.0 - k, 0.0)) < 1e-9 && t2.distance(v(60.0 - 0.8 * k, 4.0)) < 1e-9,
            "{t1:?} {t2:?}"
        );
        // The arc's angle (#799) goes: the fillet moves its end.
        s.dimensions.insert(Dimension::new(
            DimensionKind::ArcAngle { curve: arc },
            90.0,
            25.0,
        ));
        let f = fillet(&mut s, p, 5.0, None).unwrap();
        assert!(
            !s.dimensions
                .values()
                .any(|d| matches!(d.kind, DimensionKind::ArcAngle { .. }))
        );
        crate::solve::solve(&mut s);
        assert!(crate::solve::conflicts(&s).is_empty());
        let g = s.arc_geom(f).unwrap();
        assert!((g.radius - 5.0).abs() < 1e-9 && g.center.distance(v(60.0 - k, 5.0)) < 1e-9);
        // The line and the arc end where the fillet starts; the arc keeps its circle.
        assert!(
            s.pos(s.curve_ends(line).unwrap().1)
                .distance(v(60.0 - k, 0.0))
                < 1e-9
        );
        let ga = s.arc_geom(arc).unwrap();
        assert!(
            (ga.radius - 20.0).abs() < 1e-9 && ga.end().distance(v(60.0 - 0.8 * k, 4.0)) < 1e-9
        );
        // The corner stays as a hollow virtual sharp on both.
        assert!(s.hollow_point(p));
        // The radius drives it, still tangent to both: 8 from the line, 20 + 8 from the arc's
        // centre (the free geometry may move to make room).
        let id = s.dimensions.keys().next().unwrap();
        SketchOp::SetDimensionValue { id, value: 8.0 }
            .apply(&mut s)
            .unwrap();
        let g = s.arc_geom(f).unwrap();
        assert!((g.radius - 8.0).abs() < 1e-6);
        let (la, lb) = s.curve_ends(line).unwrap();
        let (pa, pb) = (s.pos(la), s.pos(lb));
        assert!(((pb - pa).normalize().cross(g.center - pa).abs() - 8.0).abs() < 1e-6);
        let ga = s.arc_geom(arc).unwrap();
        assert!((g.center.distance(ga.center) - (ga.radius + 8.0)).abs() < 1e-6);
        // The largest that fits is found, and a bigger one is refused.
        let mut t = Sketch::new();
        let (a, p, e) = (
            t.add_point(v(0.0, 0.0)),
            t.add_point(v(40.0, 0.0)),
            t.add_point(v(60.0, 20.0)),
        );
        let c = t.add_point(v(60.0, 0.0));
        t.curves.insert(Curve {
            kind: CurveKind::Line { a, b: p },
            construction: false,
        });
        t.curves.insert(Curve {
            kind: CurveKind::Arc {
                center: c,
                start: e,
                end: p,
            },
            construction: false,
        });
        let max = max_fillet(&t, p).unwrap();
        assert!(
            max > 5.0 && fillet_geometry(&t, p, max * 1.01).is_none(),
            "{max}"
        );
    }

    /// #686: a fillet inside an arc's circle, where a line leaves the arc's end across it.
    #[test]
    fn fillet_inside_an_arc_where_a_line_leaves_it() {
        for (far, centre, other) in [
            (v(4.0, -13.0), v(30.0, -80.0), v(60.0, 0.0)),
            (v(4.0, -13.0), v(30.0, -80.0), v(-40.0, -40.0)),
            (v(-3.0, -20.0), v(10.0, -40.0), v(45.0, -20.0)),
        ] {
            for arc_starts_at_corner in [false, true] {
                let mut s = Sketch::new();
                let p = s.add_point(v(0.0, 0.0));
                let a = s.add_point(far);
                let c = s.add_point(centre);
                // The arc's other end, on its circle.
                let r = centre.length();
                let e = s.add_point(centre + (other - centre).normalize() * r);
                let line = s.curves.insert(Curve {
                    kind: CurveKind::Line { a, b: p },
                    construction: false,
                });
                let (start, end) = if arc_starts_at_corner { (p, e) } else { (e, p) };
                let arc = s.curves.insert(Curve {
                    kind: CurveKind::Arc {
                        center: c,
                        start,
                        end,
                    },
                    construction: false,
                });
                let before = s.arc_geom(arc).unwrap();
                let what = format!("{far:?} {centre:?} {other:?} {arc_starts_at_corner}");
                let f = fillet(&mut s, p, 1.0, None).unwrap_or_else(|e| panic!("{e}: {what}"));
                crate::solve::solve(&mut s);
                assert!(crate::solve::conflicts(&s).is_empty(), "{what}");
                let g = s.arc_geom(f).unwrap();
                assert!((g.radius - 1.0).abs() < 1e-6, "{} {what}", g.radius);
                assert!(g.sweep < PI, "{} {what}", g.sweep);
                let ga = s.arc_geom(arc).unwrap();
                assert!(
                    (ga.radius - before.radius).abs() < 1e-6
                        && ga.center.distance(before.center) < 1e-6,
                    "{what}"
                );
                let (la, lb) = s.curve_ends(line).unwrap();
                assert!(s.pos(la).distance(far) < 1e-6 || s.pos(lb).distance(far) < 1e-6);
            }
        }
    }

    #[test]
    fn fillet_keeps_a_fully_defined_rectangle_defined() {
        let mut s = Sketch::new();
        rect(&mut s, 50.0, 30.0);
        let o = s.point_at(v(0.0, 0.0), 1e-9).unwrap();
        s.add_constraint(ConstraintOf::Coincident(
            PointRef::Point(o),
            PointRef::Origin,
        ));
        let (a, b, c) = (
            s.point_at(v(50.0, 0.0), 1e-9).unwrap(),
            s.point_at(v(50.0, 30.0), 1e-9).unwrap(),
            s.point_at(v(0.0, 30.0), 1e-9).unwrap(),
        );
        let _ = c;
        s.dimensions.insert(Dimension::new(
            DimensionKind::Horizontal { a: o, b: a },
            50.0,
            -5.0,
        ));
        s.dimensions
            .insert(Dimension::new(DimensionKind::Vertical { a, b }, 30.0, 5.0));
        assert_eq!(solve::analyze(&s).dof, 0);
        SketchOp::Fillet {
            corner: b,
            radius: 5.0,
            equal_to: None,
        }
        .apply(&mut s)
        .unwrap();
        let an = solve::analyze(&s);
        assert_eq!(an.dof, 0);
        assert!(an.curves.values().all(|st| *st == Status::Full));
    }

    #[test]
    fn chamfer_trims_with_two_distances() {
        let mut s = Sketch::new();
        rect(&mut s, 50.0, 30.0);
        let corner = s.point_at(v(50.0, 30.0), 1e-9).unwrap();
        let parts = chamfer(&mut s, corner, 5.0, 5.0, None).unwrap();
        let (line, d1, d2) = (parts.line, parts.dims[0], parts.dims[1]);
        crate::solve::solve(&mut s);
        assert!((s.line_length(line).unwrap() - 50f64.sqrt()).abs() < 1e-9);
        let r = region::regions(&s);
        assert_eq!(r.len(), 1);
        assert!((r[0].area() - (1500.0 - 12.5)).abs() < 1e-6);
        // Typed distances (Enter, then the second).
        SketchOp::SetDimensionValue {
            id: d1,
            value: 10.0,
        }
        .apply(&mut s)
        .unwrap();
        SketchOp::SetDimensionValue { id: d2, value: 6.0 }
            .apply(&mut s)
            .unwrap();
        let r = region::regions(&s);
        assert!(
            (r[0].area() - (1500.0 - 30.0)).abs() < 1e-6,
            "{}",
            r[0].area()
        );
        // The corner is still where it was, with construction extensions to it.
        assert!(s.pos(corner).distance(v(50.0, 30.0)) < 1e-6);
        assert_eq!(s.curves.values().filter(|c| c.construction).count(), 2);
        assert!(solve::analyze(&s).conflicting.is_empty());
        // A second chamfer in the same use is linked to the first: no dimensions of its own,
        // and editing the first's distances changes both.
        let c2 = s.point_at(v(0.0, 0.0), 1e-9).unwrap();
        let second = chamfer(&mut s, c2, 10.0, 6.0, Some(parts.ext)).unwrap();
        crate::solve::solve(&mut s);
        assert!(second.dims.is_empty());
        SketchOp::SetDimensionValue { id: d1, value: 4.0 }
            .apply(&mut s)
            .unwrap();
        let len = |k: CurveId| s.line_length(k).unwrap();
        // Each distance goes along the edge running the same way as the first's (the
        // horizontal distance along a horizontal edge).
        let horizontal = |k: CurveId| {
            let (a, b) = s.curve_ends(k).unwrap();
            (s.pos(a).y - s.pos(b).y).abs() < 1e-6
        };
        for e in second.ext {
            let twin = parts
                .ext
                .into_iter()
                .find(|f| horizontal(*f) == horizontal(e))
                .unwrap();
            assert!((len(e) - len(twin)).abs() < 1e-6);
        }
        assert!((len(parts.ext[0]) - 4.0).abs() < 1e-6);
        assert!(solve::analyze(&s).conflicting.is_empty());
        // Its pieces show no glyphs.
        assert!(s.quiet.points.contains(&c2));
    }

    #[test]
    fn points_are_dimensionable_and_saved() {
        let mut s = Sketch::new();
        SketchOp::AddPoint { pos: v(12.0, 7.0) }
            .apply(&mut s)
            .unwrap();
        // A second point in the same place is refused.
        assert!(
            SketchOp::AddPoint { pos: v(12.0, 7.0) }
                .apply(&mut s.clone())
                .is_err()
        );
        let p = s.points.keys().next().unwrap();
        let d = crate::dimension::propose(
            &s,
            &[crate::SketchEntity::Point(p), crate::SketchEntity::Origin],
            v(6.0, 12.0),
        )
        .unwrap();
        SketchOp::SetDimension {
            dimension: Dimension { value: 20.0, ..d },
            moves: vec![],
            radii: vec![],
        }
        .apply(&mut s)
        .unwrap();
        assert!((s.pos(p).x - 20.0).abs() < 1e-9);
        assert_eq!(solve::analyze(&s).dof, 1);
    }

    #[test]
    fn ellipse_solves_and_has_an_area() {
        let mut s = Sketch::new();
        SketchOp::AddEllipse {
            center: v(10.0, 5.0),
            major: v(40.0, 5.0),
            minor: 12.0,
            construction: false,
            axes: false,
        }
        .apply(&mut s)
        .unwrap();
        let e = s.curves.keys().next().unwrap();
        let r = region::regions(&s);
        assert_eq!(r.len(), 1);
        assert!((r[0].area() - PI * 30.0 * 12.0).abs() < 1e-6);
        // Center (2), major point (2), minor radius.
        assert_eq!(solve::analyze(&s).dof, 5);
        // A point placed on it stays on it as the minor radius changes.
        SketchOp::AddPoint { pos: v(10.0, 17.0) }
            .apply(&mut s)
            .unwrap();
        let p = s.point_at(v(10.0, 17.0), 1e-9).unwrap();
        SketchOp::AddConstraint {
            constraints: vec![ConstraintOf::PointOnCurve(
                PointRef::Point(p),
                CurveRef::Curve(e),
            )],
            label: "Add coincident",
        }
        .apply(&mut s)
        .unwrap();
        // The dimensions are whole axes: 50 and 16 make semi-axes of 25 and 8.
        for (major, value) in [(true, 50.0), (false, 16.0)] {
            SketchOp::SetDimension {
                dimension: Dimension::new(
                    DimensionKind::EllipseRadius { curve: e, major },
                    value,
                    0.0,
                ),
                moves: vec![],
                radii: vec![],
            }
            .apply(&mut s)
            .unwrap();
        }
        let g = s.ellipse_geom(e).unwrap();
        assert!((g.major() - 25.0).abs() < 1e-6 && (g.minor - 8.0).abs() < 1e-6);
        assert!(g.implicit(s.pos(p)).abs() < 1e-6);
        let r = region::regions(&s);
        assert!((r[0].area() - PI * 25.0 * 8.0).abs() < 1e-6);
        // Crossing a line splits it into regions whose areas add up.
        SketchOp::AddPolyline {
            points: vec![v(g.center.x, -40.0), v(g.center.x, 40.0)],
            closed: false,
            construction: false,
            label: "Add line",
        }
        .apply(&mut s)
        .unwrap();
        let total: f64 = region::regions(&s).iter().map(|r| r.area()).sum();
        assert_eq!(region::regions(&s).len(), 2);
        assert!((total - PI * 25.0 * 8.0).abs() < 1e-3, "{total}");
    }

    /// The ends of a line, as positions.
    fn ends(s: &Sketch, l: CurveId) -> (Vec2, Vec2) {
        let (a, b) = s.curve_ends(l).unwrap();
        (s.pos(a), s.pos(b))
    }

    /// An ellipse at 30° drawn with its axes: three curves, the axes on the ellipse's axes.
    fn ellipse_with_axes() -> (Sketch, CurveId, [CurveId; 2]) {
        let mut s = Sketch::new();
        let (c, u) = (v(10.0, 5.0), Vec2::from_angle(PI / 6.0));
        SketchOp::AddEllipse {
            center: c,
            major: c + u * 30.0,
            minor: 12.0,
            construction: false,
            axes: true,
        }
        .apply(&mut s)
        .unwrap();
        let e = s
            .curves
            .iter()
            .find(|(_, k)| matches!(k.kind, CurveKind::Ellipse { .. }))
            .unwrap()
            .0;
        let lines: Vec<CurveId> = s.curves.keys().filter(|k| *k != e).collect();
        assert_eq!(lines.len(), 2);
        let major = |l: &CurveId| s.line_length(*l).unwrap() > 40.0;
        let axes = [
            *lines.iter().find(|l| major(l)).unwrap(),
            *lines.iter().find(|l| !major(l)).unwrap(),
        ];
        (s, e, axes)
    }

    /// Checks the axis lines lie on the ellipse's axes, end to end across it.
    fn assert_on_axes(s: &Sketch, e: CurveId, [major, minor]: [CurveId; 2]) {
        let g = s.ellipse_geom(e).unwrap();
        let ((a, b), (c, d)) = (ends(s, major), ends(s, minor));
        assert!(a.distance(g.center + g.a) < 1e-6 && b.distance(g.center - g.a) < 1e-6);
        let n = g.a.normalize().perp() * g.minor;
        let near = |p: Vec2, q: Vec2| p.distance(q) < 1e-6;
        assert!(
            near(c, g.center + n) && near(d, g.center - n)
                || near(c, g.center - n) && near(d, g.center + n),
            "{c:?} {d:?}"
        );
    }

    #[test]
    fn ellipse_axes_are_construction_lines_held_to_it() {
        let (s, e, axes) = ellipse_with_axes();
        assert_on_axes(&s, e, axes);
        assert!(axes.iter().all(|l| s.curves[*l].construction));
        // The axis shares the ellipse's major point, which is then drawn (no longer a hidden
        // handle).
        let Some(CurveKind::Ellipse { major, .. }) = s.curves.get(e).map(|c| c.kind) else {
            unreachable!()
        };
        assert!(s.curve_points(axes[0]).contains(&major));
        assert!(!s.hidden_point(major));
        // Four ordinary constraints (shown), which add no freedom and none redundant: as free
        // as a bare ellipse (center 2, major point 2, minor radius 1).
        assert_eq!(s.constraints.len(), 4);
        assert!(s.quiet.is_empty());
        assert_eq!(ellipse_axis_lines(&s, e), axes.to_vec());
        let a = solve::analyze(&s);
        assert_eq!(a.dof, 5);
        assert!(a.redundant.is_empty() && !a.has_conflicts());
        // Construction lines don't split it: the ellipse is still one region.
        assert_eq!(region::regions(&s).len(), 1);
    }

    #[test]
    fn ellipse_axes_follow_the_ellipse_and_drive_it() {
        let (mut s, e, axes) = ellipse_with_axes();
        // Dimensioning the ellipse moves its axes.
        for (major, value) in [(true, 50.0), (false, 16.0)] {
            SketchOp::SetDimension {
                dimension: Dimension::new(
                    DimensionKind::EllipseRadius { curve: e, major },
                    value,
                    0.0,
                ),
                moves: vec![],
                radii: vec![],
            }
            .apply(&mut s)
            .unwrap();
        }
        assert_on_axes(&s, e, axes);
        assert!((s.line_length(axes[0]).unwrap() - 50.0).abs() < 1e-6);
        assert!((s.line_length(axes[1]).unwrap() - 16.0).abs() < 1e-6);
        // Dragging the center carries the axes along.
        let Some(CurveKind::Ellipse { center, .. }) = s.curves.get(e).map(|c| c.kind) else {
            unreachable!()
        };
        let to = s.pos(center) + v(7.0, -3.0);
        assert!(solve::drag(
            &mut s,
            &solve::Drag::Points(vec![(center, to)]),
            &Default::default()
        ));
        assert!(s.pos(center).distance(to) < 1e-6);
        assert_on_axes(&s, e, axes);
        // Dragging the major point (the major axis's end) turns and stretches them all.
        let Some(CurveKind::Ellipse { major, .. }) = s.curves.get(e).map(|c| c.kind) else {
            unreachable!()
        };
        let to = s.pos(center) + v(0.0, 35.0);
        assert!(solve::drag(
            &mut s,
            &solve::Drag::Points(vec![(major, to)]),
            &Default::default()
        ));
        assert!(s.pos(major).distance(to) < 1e-6);
        assert_on_axes(&s, e, axes);

        // An axis line is an ordinary line: its length drives the ellipse.
        let (mut s, e, axes) = ellipse_with_axes();
        let (a, b) = s.curve_ends(axes[1]).unwrap();
        SketchOp::SetDimension {
            dimension: Dimension::new(DimensionKind::Aligned { a, b }, 10.0, 5.0),
            moves: vec![],
            radii: vec![],
        }
        .apply(&mut s)
        .unwrap();
        assert!((s.ellipse_geom(e).unwrap().minor - 5.0).abs() < 1e-6);
        assert_on_axes(&s, e, axes);
    }

    #[test]
    fn ellipse_axes_stay_when_the_ellipse_goes() {
        // Deleting the ellipse: its center goes with it (nothing else uses it), and so do the
        // constraints on it and its center. The axes stay, square to each other.
        let (mut s, e, axes) = ellipse_with_axes();
        let before = axes.map(|l| ends(&s, l));
        s.remove_curve(e);
        assert_eq!(s.curves.len(), 2);
        assert_eq!(axes.map(|l| ends(&s, l)), before);
        assert_eq!(s.constraints.len(), 1);
        assert!(matches!(
            s.constraints.values().next(),
            Some(ConstraintOf::Perpendicular(..))
        ));
        assert!(!solve::analyze(&s).has_conflicts());

        // Deleting its center point takes the ellipse, and leaves the same.
        let (mut s, e, axes) = ellipse_with_axes();
        let Some(CurveKind::Ellipse { center, .. }) = s.curves.get(e).map(|c| c.kind) else {
            unreachable!()
        };
        s.remove_point(center);
        assert_eq!(s.curves.len(), 2);
        assert!(axes.iter().all(|l| s.curves.contains_key(*l)));
        assert_eq!(s.constraints.len(), 1);

        // A center something else keeps (a line's end) stays, and the axes stay centred on it.
        let (mut s, e, axes) = ellipse_with_axes();
        let c = s.ellipse_geom(e).unwrap().center;
        SketchOp::AddPolyline {
            points: vec![c, c + v(0.0, -60.0)],
            closed: false,
            construction: false,
            label: "Add line",
        }
        .apply(&mut s)
        .unwrap();
        s.remove_curve(e);
        assert_eq!(s.curves.len(), 3);
        assert_eq!(s.constraints.len(), 3);
        assert!(!solve::analyze(&s).has_conflicts());
        let p = s.point_at(c, 1e-9).unwrap();
        for l in axes {
            let (a, b) = ends(&s, l);
            assert!(a.midpoint(b).distance(s.pos(p)) < 1e-9);
        }

        // Deleting one axis leaves the other held to the ellipse by what is left (shown); the
        // pair is gone, so it is no longer an axis to trim through.
        let (mut s, e, axes) = ellipse_with_axes();
        s.remove_curve(axes[0]);
        assert!(s.curves.contains_key(axes[1]));
        assert!(ellipse_axis_lines(&s, e).is_empty());
        assert_eq!(s.constraints.len(), 2);
        assert!(!solve::analyze(&s).has_conflicts());

        // Deleting the major point takes the ellipse and its major axis; the minor axis stays.
        let (mut s, e, axes) = ellipse_with_axes();
        let Some(CurveKind::Ellipse { major, .. }) = s.curves.get(e).map(|c| c.kind) else {
            unreachable!()
        };
        s.remove_point(major);
        assert_eq!(s.curves.keys().collect::<Vec<_>>(), vec![axes[1]]);
    }

    #[test]
    fn ellipse_axes_belong_to_their_own_ellipse() {
        // Two ellipses with axes round one center (the second snapped to the first's): each
        // has its own two axes, and the larger one's axes cross the smaller one.
        let (mut s, e1, axes1) = ellipse_with_axes();
        let c = s.ellipse_geom(e1).unwrap().center;
        SketchOp::AddEllipse {
            center: c,
            major: c + v(0.0, 50.0),
            minor: 20.0,
            construction: true,
            axes: true,
        }
        .apply(&mut s)
        .unwrap();
        let e2 = s
            .curves
            .iter()
            .find(|(k, c)| *k != e1 && matches!(c.kind, CurveKind::Ellipse { .. }))
            .unwrap()
            .0;
        assert_eq!(ellipse_axis_lines(&s, e1), axes1.to_vec());
        let axes2 = ellipse_axis_lines(&s, e2);
        assert_eq!(axes2.len(), 2);
        assert!(axes2.iter().all(|l| !axes1.contains(l)));
        // A construction ellipse's axes are construction lines too.
        assert!(axes2.iter().all(|l| s.curves[*l].construction));
        // The second shares the first's center: 2 more for its major point, 1 for its minor.
        let a = solve::analyze(&s);
        assert_eq!(a.dof, 5 + 3);
        assert!(a.redundant.is_empty() && !a.has_conflicts());
        // The other ellipse's axes cut the first: no trim.
        let at = s.ellipse_geom(e1).unwrap().point_at(1.0);
        assert_eq!(crate::modify::trim_plan(&s, e1, at), None);

        // A third ellipse snapped to the first's center and major end (both visible points now)
        // shares that point, and still gets, and keeps apart, its own axes.
        let m = s.pos(s.curve_ends(axes1[0]).unwrap().0);
        SketchOp::AddEllipse {
            center: c,
            major: m,
            minor: 4.0,
            construction: false,
            axes: true,
        }
        .apply(&mut s)
        .unwrap();
        let e3 = s
            .curves
            .iter()
            .find(|(k, c)| *k != e1 && *k != e2 && matches!(c.kind, CurveKind::Ellipse { .. }))
            .unwrap()
            .0;
        let axes3 = ellipse_axis_lines(&s, e3);
        assert_eq!(axes3.len(), 2);
        assert!(
            axes3
                .iter()
                .all(|l| !axes1.contains(l) && !axes2.contains(l))
        );
        assert_eq!(ellipse_axis_lines(&s, e1), axes1.to_vec());
    }

    #[test]
    fn trimming_an_ellipse_with_axes_deletes_it() {
        // Its own axes end on it, but don't cut it: the trim takes the whole ellipse.
        let (mut s, e, axes) = ellipse_with_axes();
        let at = s.ellipse_geom(e).unwrap().point_at(1.0);
        assert_eq!(
            crate::modify::trim_plan(&s, e, at),
            Some(crate::modify::TrimPlan::Delete)
        );
        crate::modify::trim(&mut s, e, at).unwrap();
        assert_eq!(s.curves.len(), 2);
        assert!(axes.iter().all(|l| s.curves.contains_key(*l)));
        // Another curve across it still stops the trim (ellipse trims are not supported).
        let (mut s, e, _) = ellipse_with_axes();
        let g = s.ellipse_geom(e).unwrap();
        s.add_line(g.center + v(0.0, -50.0), g.center + v(0.0, 50.0));
        assert_eq!(crate::modify::trim_plan(&s, e, at), None);
    }

    #[test]
    fn ellipse_axes_join_a_point_at_the_major_end() {
        // A line ending where the major axis ends: the axis and the ellipse share its end.
        let mut s = Sketch::new();
        s.add_line(v(30.0, 0.0), v(30.0, 20.0));
        SketchOp::AddEllipse {
            center: v(0.0, 0.0),
            major: v(30.0, 0.0),
            minor: 10.0,
            construction: false,
            axes: true,
        }
        .apply(&mut s)
        .unwrap();
        let end = s.point_at(v(30.0, 0.0), 1e-9).unwrap();
        assert_eq!(s.points.len(), 2 + 1 + 3);
        let users = s
            .curves
            .keys()
            .filter(|k| s.curve_points(*k).contains(&end));
        assert_eq!(users.count(), 3);
        // But not a plain ellipse's hidden major handle: that stays its own.
        let mut s = Sketch::new();
        for axes in [false, true] {
            SketchOp::AddEllipse {
                center: v(0.0, 0.0),
                major: v(30.0, 0.0),
                minor: 10.0 + axes as u8 as f64,
                construction: false,
                axes,
            }
            .apply(&mut s)
            .unwrap();
        }
        assert_eq!(s.points.len(), 2 + 1 + 3);
        // Without axes the major point stays a hidden handle of its own.
        let mut s = Sketch::new();
        s.add_line(v(30.0, 0.0), v(30.0, 20.0));
        SketchOp::AddEllipse {
            center: v(0.0, 0.0),
            major: v(30.0, 0.0),
            minor: 10.0,
            construction: false,
            axes: false,
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.points.len(), 2 + 2);
    }

    #[test]
    fn ellipse_axes_default_off_in_recorded_edits() {
        // An edit as an assistant gives it (MCP `edit_sketch`, JSON), without the option.
        let old = r#"{"type": "add_ellipse", "center": {"x": 0.0, "y": 0.0},
            "major": {"x": 20.0, "y": 0.0}, "minor": 5.0, "construction": false}"#;
        let op: SketchOp = serde_json::from_str(old).unwrap();
        assert!(matches!(op, SketchOp::AddEllipse { axes: false, .. }));
        // Written as before when off (so files saved now read in older versions too), and read
        // back the same.
        let json = serde_json::to_string(&op).unwrap();
        assert!(!json.contains("axes"));
        let text = ron::to_string(&op).unwrap();
        assert!(!text.contains("axes"));
        assert_eq!(ron::from_str::<SketchOp>(&text).unwrap(), op);
        let mut s = Sketch::new();
        op.apply(&mut s).unwrap();
        assert_eq!(s.curves.len(), 1);
    }

    /// Two lines, as [`SketchOp::AddPolyline`] draws them: `(a, b)` each.
    fn two_lines(s: &mut Sketch, l1: (Vec2, Vec2), l2: (Vec2, Vec2)) -> [CurveId; 2] {
        [l1, l2].map(|(a, b)| {
            SketchOp::AddPolyline {
                points: vec![a, b],
                closed: false,
                construction: false,
                label: "Add line",
            }
            .apply(s)
            .unwrap();
            let pa = s.point_at(a, 1e-9).unwrap();
            s.curves_at(pa).last().unwrap()
        })
    }

    #[test]
    fn fillet_by_sides_brings_two_lines_to_their_corner() {
        // An L with a gap at (50, 0): the lines are extended there and filleted.
        let mut s = Sketch::new();
        let lines = two_lines(
            &mut s,
            (v(0.0, 0.0), v(40.0, 0.0)),
            (v(50.0, 10.0), v(50.0, 40.0)),
        );
        SketchOp::FilletLines {
            lines,
            radius: 5.0,
            equal_to: None,
        }
        .apply(&mut s)
        .unwrap();
        let arc = s
            .curves
            .iter()
            .find(|(_, c)| matches!(c.kind, CurveKind::Arc { .. }))
            .unwrap()
            .0;
        let g = s.arc_geom(arc).unwrap();
        assert!((g.radius - 5.0).abs() < 1e-9);
        assert!(g.center.distance(v(45.0, 5.0)) < 1e-9, "{:?}", g.center);
        assert!((g.sweep - PI / 2.0).abs() < 1e-9);
        // The lines run to the arc's ends, and the old corner is the virtual sharp.
        assert_eq!(s.line_length(lines[0]), Some(45.0));
        assert_eq!(s.line_length(lines[1]), Some(35.0));
        let sharp = s.point_at(v(50.0, 0.0), 1e-9).unwrap();
        assert!(s.hollow_point(sharp));
        assert!(
            s.dimensions
                .values()
                .any(|d| d.kind == DimensionKind::Radius { curve: arc })
        );
        assert!(solve::conflicts(&s).is_empty());

        // Crossing lines: each is cut back at the crossing, losing its shorter piece.
        let mut s = Sketch::new();
        let lines = two_lines(
            &mut s,
            (v(0.0, 0.0), v(100.0, 0.0)),
            (v(70.0, -10.0), v(70.0, 50.0)),
        );
        SketchOp::FilletLines {
            lines,
            radius: 5.0,
            equal_to: None,
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.line_length(lines[0]), Some(65.0));
        assert_eq!(s.line_length(lines[1]), Some(45.0));
        assert!(s.point_at(v(100.0, 0.0), 1e-9).is_none());
        assert!(s.point_at(v(70.0, -10.0), 1e-9).is_none());

        // Parallel lines are refused.
        let mut s = Sketch::new();
        let lines = two_lines(
            &mut s,
            (v(0.0, 0.0), v(40.0, 0.0)),
            (v(0.0, 10.0), v(40.0, 10.0)),
        );
        let op = SketchOp::FilletLines {
            lines,
            radius: 2.0,
            equal_to: None,
        };
        assert_eq!(op.apply(&mut s), Err("the lines are parallel".into()));
    }

    #[test]
    fn chamfer_by_sides_takes_its_distances_in_the_lines_order() {
        // The gap L again, the vertical line first: 4 along it, 8 along the horizontal one.
        for order in [[1, 0], [0, 1]] {
            let mut s = Sketch::new();
            let l = two_lines(
                &mut s,
                (v(0.0, 0.0), v(40.0, 0.0)),
                (v(50.0, 10.0), v(50.0, 40.0)),
            );
            let lines = order.map(|i| l[i]);
            let (d1, d2) = (4.0, 8.0);
            SketchOp::ChamferLines {
                lines,
                d1,
                d2,
                equal_to: None,
            }
            .apply(&mut s)
            .unwrap();
            let sharp = s.point_at(v(50.0, 0.0), 1e-9).unwrap();
            // The first line is cut back `d1` from the corner, the second `d2`.
            let back = |k: CurveId| {
                let (a, b) = s.curve_ends(k).unwrap();
                s.pos(a)
                    .distance(s.pos(sharp))
                    .min(s.pos(b).distance(s.pos(sharp)))
            };
            assert!((back(lines[0]) - d1).abs() < 1e-9, "{order:?}");
            assert!((back(lines[1]) - d2).abs() < 1e-9, "{order:?}");
            let line = s
                .curves
                .iter()
                .find(|(k, c)| {
                    !c.construction
                        && !lines.contains(k)
                        && matches!(c.kind, CurveKind::Line { .. })
                })
                .unwrap()
                .0;
            assert!((s.line_length(line).unwrap() - 80f64.sqrt()).abs() < 1e-9);
            assert!(solve::conflicts(&s).is_empty());
        }
    }

    #[test]
    fn corner_by_sides_ops_come_in_as_json() {
        // The form an assistant sends through MCP `edit_sketch`.
        let mut s = Sketch::new();
        let lines = two_lines(
            &mut s,
            (v(0.0, 0.0), v(40.0, 0.0)),
            (v(50.0, 10.0), v(50.0, 40.0)),
        );
        let ids = serde_json::to_string(&lines).unwrap();
        let mut t = s.clone();
        let op: SketchOp = serde_json::from_str(&format!(
            r#"{{"type": "fillet_lines", "lines": {ids}, "radius": 5.0, "equal_to": null}}"#
        ))
        .unwrap();
        assert_eq!(
            op,
            SketchOp::FilletLines {
                lines,
                radius: 5.0,
                equal_to: None
            }
        );
        op.apply(&mut s).unwrap();
        let op: SketchOp = serde_json::from_str(&format!(
            r#"{{"type": "chamfer_lines", "lines": {ids}, "d1": 3.0, "d2": 3.0, "equal_to": null}}"#
        ))
        .unwrap();
        op.apply(&mut t).unwrap();
        assert_eq!(s.line_length(lines[0]), Some(45.0));
        assert_eq!(t.line_length(lines[0]), Some(47.0));
    }

    #[test]
    fn corners_by_sides_link_to_the_first_of_the_use() {
        // Two gap Ls: the second fillet is equal to the first, with no radius of its own.
        let mut s = Sketch::new();
        let a = two_lines(
            &mut s,
            (v(0.0, 0.0), v(40.0, 0.0)),
            (v(50.0, 10.0), v(50.0, 40.0)),
        );
        let b = two_lines(
            &mut s,
            (v(0.0, 100.0), v(40.0, 100.0)),
            (v(50.0, 110.0), v(50.0, 140.0)),
        );
        let corner = crate::modify::meet_lines(&mut s, a[0], a[1]).unwrap();
        let arc = fillet(&mut s, corner, 5.0, None).unwrap();
        SketchOp::FilletLines {
            lines: b,
            radius: 5.0,
            equal_to: Some(arc),
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.dimensions.len(), 1);
        assert!(s.constraints.values().any(|c| matches!(
            c,
            ConstraintOf::Equal(CurveRef::Curve(k), _) if *k == arc
        )));
        let rid = s.dimensions.keys().next().unwrap();
        SketchOp::SetDimensionValue {
            id: rid,
            value: 8.0,
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(
            s.curves
                .keys()
                .filter_map(|k| s.arc_geom(k))
                .filter(|g| (g.radius - 8.0).abs() < 1e-6)
                .count(),
            2
        );

        // A chamfer 4 along the horizontal, 8 along the vertical, then a second one by its
        // lines given vertical first: its distances still pair by direction (4 horizontal).
        let mut s = Sketch::new();
        let a = two_lines(
            &mut s,
            (v(0.0, 0.0), v(40.0, 0.0)),
            (v(50.0, 10.0), v(50.0, 40.0)),
        );
        let b = two_lines(
            &mut s,
            (v(0.0, 100.0), v(40.0, 100.0)),
            (v(50.0, 110.0), v(50.0, 140.0)),
        );
        let corner = crate::modify::meet_lines(&mut s, a[0], a[1]).unwrap();
        let first = corner_lines(&s, corner).unwrap()[0].0;
        let (d1, d2) = if first == a[0] {
            (4.0, 8.0)
        } else {
            (8.0, 4.0)
        };
        let parts = chamfer(&mut s, corner, d1, d2, None).unwrap();
        SketchOp::ChamferLines {
            lines: [b[1], b[0]],
            d1: s.line_length(parts.ext[0]).unwrap(),
            d2: s.line_length(parts.ext[1]).unwrap(),
            equal_to: Some(parts.ext),
        }
        .apply(&mut s)
        .unwrap();
        let sharp = s.point_at(v(50.0, 100.0), 1e-9).unwrap();
        let back = |k: CurveId| {
            let (p, q) = s.curve_ends(k).unwrap();
            s.pos(p)
                .distance(s.pos(sharp))
                .min(s.pos(q).distance(s.pos(sharp)))
        };
        assert!((back(b[0]) - 4.0).abs() < 1e-9);
        assert!((back(b[1]) - 8.0).abs() < 1e-9);
        // Linked: no dimensions of its own.
        assert_eq!(s.dimensions.len(), 2);
    }
}
