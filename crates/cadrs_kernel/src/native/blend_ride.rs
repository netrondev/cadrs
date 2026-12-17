//! A round whose ball rides a rim. Where one of an edge's faces ends nearer the edge than the
//! ball's contact on it would lie, at an edge of that face running alongside (a ledge narrower
//! than the round at a wall's foot), and the face past that rim turns away from the ball, no
//! surface stops the ball there: it leans over until it touches the rim itself. Its centre lies
//! the radius from the other face and the radius from the rim, and the round's section is the
//! arc from its contact on the other face to the rim.
//!
//! Here for rounds whose section is the same all along the edge, in the plane of the section: a
//! straight edge between planes, its rim a line parallel to it along the whole edge; and a circle
//! between faces turned about its axis, its rim a circle about the same axis. Each face's trace
//! in that plane is a line from the edge, and the rim a point on it; the centre, the radius from
//! the other face's line and from that point, is the root of a quadratic.

use super::blend::{Corner2, edge_convex, edge_sides, face_dirs, sides_convex};
use super::curve::Curve;
use super::math::*;
use super::surface::Surface;
use super::tol;
use super::topo::Body;

thread_local! {
    /// Whether the fillet being made rides rims ([`crate::FilletSpec::ride_rims`]).
    static RIDES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The fillet being made rides rims, or not, until this is dropped.
pub(crate) struct Riding(bool);

impl Riding {
    pub(crate) fn set(on: bool) -> Self {
        Self(RIDES.replace(on))
    }
}

impl Drop for Riding {
    fn drop(&mut self) {
        RIDES.set(self.0);
    }
}

/// A ball riding a rim in an edge's section ([`ride`]).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ride {
    /// The ball's centre, and its contacts on side 0 and side 1 (one of them the rim), in the
    /// section's coordinates.
    pub centre: P2,
    pub contacts: [P2; 2],
}

/// The section of edge `e` through `q`, its 2D axes `x` and `y` square to the edge's tangent
/// `t`: the faces `sides` in the corner's order, and `axis` the axis a turned edge turns about
/// (`None` for a straight one). Where the ball of radius `r` rides a rim of one face rather
/// than touching it, the ride.
#[allow(clippy::too_many_arguments)]
pub(crate) fn ride(
    b: &Body,
    e: usize,
    sides: [(usize, bool); 2],
    corner: &Corner2,
    (q, x, y, t): (P3, V3, V3, V3),
    axis: Option<(P3, V3)>,
    r: f64,
) -> Option<Ride> {
    if !RIDES.get() {
        return None;
    }
    let straight = |s: &Surface| {
        matches!(
            s,
            Surface::Plane { .. } | Surface::Cylinder { .. } | Surface::Cone { .. }
        )
    };
    if !sides.iter().all(|s| straight(&b.faces[s.0].surf)) {
        return None;
    }
    let u = [corner.u1, corner.u2];
    let theta = u[0].dot(&u[1]).clamp(-1.0, 1.0).acos();
    if !(theta > tol::ANGULAR_POINT && theta < std::f64::consts::PI - tol::ANGULAR_POINT) {
        return None;
    }
    let reach = r / (theta / 2.0).tan();
    let to2 = |p: &P3| P2::new((p - q).dot(&x), (p - q).dot(&y));
    let ed = &b.edges[e];
    let mut found: Vec<(usize, usize, f64, f64)> = Vec::new();
    for k in 0..2 {
        let fi = sides[k].0;
        let near = b.faces[fi]
            .loops
            .iter()
            .flatten()
            .filter(|c| c.edge != e && !b.edges[c.edge].degenerate)
            .filter_map(|c| {
                let (p, at) = rim_point(b, ed, c.edge, &q, &t, axis)?;
                let p2 = to2(&p);
                let g = p2.coords.dot(&u[k]);
                let off = (p2.coords - u[k] * g).norm();
                (g > tol::point() && off <= tol::point().max(b.edges[c.edge].tol))
                    .then_some((c.edge, g, at))
            })
            .min_by(|a, c| a.1.total_cmp(&c.1));
        if let Some((rim, g, at)) = near
            && g < reach - tol::point()
        {
            found.push((k, rim, g, at));
        }
    }
    // (Both faces narrower than the round: a ball riding two rims, not here.)
    let [(k, rim, g, at)] = found[..] else {
        return None;
    };
    // The rim opens away from the ball: convex under a fill, concave under a round that cuts.
    if edge_convex(b, rim) != Some(!corner.convex) {
        return None;
    }
    let j = 1 - k;
    let n = u[k] - u[j] * u[k].dot(&u[j]);
    let n = n.normalize();
    let rim2 = P2::from(u[k] * g);
    let d = n * r - rim2.coords;
    let half = d.dot(&u[j]);
    let disc = half * half - (d.norm_squared() - r * r);
    if disc < 0.0 {
        return None;
    }
    let s = -half + disc.sqrt();
    if s <= tol::point() {
        return None;
    }
    let centre = P2::from(n * r + u[j] * s);
    // The face past the rim leads away from the ball's side of it.
    let [s1, s2] = edge_sides(b, rim).ok()?;
    let beyond = if s1.0 == sides[k].0 { s2 } else { s1 };
    if !straight(&b.faces[beyond.0].surf) {
        return None;
    }
    let (_, w) = face_dirs(b, beyond.0, rim, beyond.1, at);
    let w2 = V2::new(w.dot(&x), w.dot(&y));
    if w2.dot(&(centre - rim2)) > tol::ANGULAR * r {
        return None;
    }
    let mut contacts = [rim2; 2];
    contacts[j] = P2::from(u[j] * s);
    Some(Ride { centre, contacts })
}

/// Where edge `x` (an edge of a face of edge `ed`) meets the section through `q`, and its
/// parameter there, when it runs alongside `ed` over the whole of it: a line parallel to a
/// straight edge, or a circle about the axis a turned edge turns about.
fn rim_point(
    b: &Body,
    ed: &super::topo::Edge,
    x: usize,
    q: &P3,
    t: &V3,
    axis: Option<(P3, V3)>,
) -> Option<(P3, f64)> {
    let xe = &b.edges[x];
    let within = |s: f64| {
        let pad = tol::REL * (1.0 + s.abs());
        s >= xe.t[0].min(xe.t[1]) - pad && s <= xe.t[0].max(xe.t[1]) + pad
    };
    match (axis, &xe.curve) {
        (None, Curve::Line { o, d }) => {
            if d.normalize().cross(t).norm() > tol::ANGULAR {
                return None;
            }
            let at = |p: &P3| (p - o).dot(t) / d.dot(t);
            let ends = [ed.point(ed.t[0]), ed.point(ed.t[1])];
            let s = at(q);
            (within(s) && ends.iter().all(|p| within(at(p)))).then(|| (o + d * s, s))
        }
        (
            Some((c, z)),
            Curve::Circle {
                c: cc,
                x: cx,
                y: cy,
                r,
            },
        ) => {
            let zz = cx.cross(cy).normalize();
            if zz.cross(&z).norm() > tol::ANGULAR || (cc - c).cross(&z).norm() > tol::point() {
                return None;
            }
            // Along the whole edge: a whole circle, or one over the edge's angles.
            let angle = |p: &P3| {
                let v = p - cc;
                v.dot(cy).atan2(v.dot(cx))
            };
            let inside = |p: &P3| {
                let a = angle(p);
                (0..3).any(|k| within(a + std::f64::consts::TAU * (k as f64 - 1.0)))
            };
            let whole = xe.closed();
            if !whole && (ed.closed() || ![ed.point(ed.t[0]), ed.point(ed.t[1])].iter().all(inside))
            {
                return None;
            }
            let radial = (q - c) - z * (q - c).dot(&z);
            if radial.norm() < tol::point() {
                return None;
            }
            let p = cc + radial.normalize() * *r;
            if !whole && !inside(&p) {
                return None;
            }
            let a = angle(&p);
            let a = (0..3)
                .map(|k| a + std::f64::consts::TAU * (k as f64 - 1.0))
                .find(|&a| within(a))
                .unwrap_or(a);
            Some((p, a))
        }
        _ => None,
    }
}

/// The section frame of an edge whose round's section is the same all along it (as the blend
/// tool takes it): the corner, its origin and axes, and the axis a turned edge turns about;
/// `None` for any other edge.
#[allow(clippy::type_complexity)]
pub(crate) fn section_frame(
    b: &Body,
    e: usize,
) -> Option<(
    [(usize, bool); 2],
    Corner2,
    (P3, V3, V3, V3),
    Option<(P3, V3)>,
)> {
    let ed = &b.edges[e];
    if ed.degenerate {
        return None;
    }
    let [s1, s2] = edge_sides(b, e).ok()?;
    let t0 = ed.t[0];
    let (_, w1) = face_dirs(b, s1.0, e, s1.1, t0);
    let (_, w2) = face_dirs(b, s2.0, e, s2.1, t0);
    let convex = sides_convex(b, e, s1, s2, ed.mid_t());
    let q = ed.point(t0);
    let t = ed.curve.tangent(t0).normalize();
    let (x, axis) = match &ed.curve {
        Curve::Line { .. } => (w1, None),
        Curve::Circle {
            c, x: cx, y: cy, ..
        } => {
            let z = cx.cross(cy).normalize();
            let radial = q - c;
            (radial.normalize(), Some((*c, z)))
        }
        _ => return None,
    };
    let y = t.cross(&x);
    let to2 = |v: &V3| V2::new(v.dot(&x), v.dot(&y));
    let corner = Corner2 {
        u1: to2(&w1).normalize(),
        u2: to2(&w2).normalize(),
        convex,
        back: None,
    };
    Some(([s1, s2], corner, (q, x, y, t), axis))
}

/// Whether the ball of a round of radius `r` on edge `e` rides a rim ([`ride`]) where the
/// blend tool builds the edge's round whole.
pub(crate) fn rides(b: &Body, e: usize, r: f64) -> bool {
    super::blend::exact_tool(b, e)
        && section_frame(b, e).is_some_and(|(sides, corner, frame, axis)| {
            ride(b, e, sides, &corner, frame, axis, r).is_some()
        })
}
