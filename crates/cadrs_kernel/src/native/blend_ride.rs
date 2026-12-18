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

/// How many rides one fillet's post-pass ([`rims_crossed`]) makes at most: one per rim a
/// round's rail crosses.
const MOST_RIDES: usize = 64;

/// Stations of a ride's strip at first ([`ride_strip`]), and at most: doubled until the strip
/// keeps to the true sections between them.
const STATIONS: (usize, usize) = (16, 2048);

/// How far a ride's B-spline strip may stray from its true sections, of the tolerance.
const STRIP_FIT: f64 = 0.1;

/// Where a fillet's rail on a face crosses a rim of that face partway along the edge (a hole
/// through a wall that comes nearer the floor than the round's contact on the wall, or the root
/// of a rod standing out of it), and the face past the rim turns away from the ball: over that
/// stretch the ball touches the other face and the rim, its centre the radius from both, as
/// [`ride`] has it for a rim alongside the whole edge. The fillet `out` of `body` by radius `r`
/// as the run-on round made it (on past the rim, the face beyond the rim run on to meet it)
/// with each such stretch remade: the round cut across at the sections where its rail meets the
/// rim, the ride's strip between them from the other face to the rim, and the face past the rim
/// ending at the rim again. Only where the other face is a plane, the centre then in closed form
/// on the rim's parameter. `out` as it is where a step fails.
pub(crate) fn rims_crossed(
    k: &mut super::kernel::NativeKernel,
    body: crate::BodyId,
    out: crate::OpResult,
    r: f64,
) -> crate::OpResult {
    let ([id], Ok(b0)) = (&out.bodies[..], k.get(body)) else {
        return out;
    };
    let b0 = std::sync::Arc::clone(b0);
    let Ok(rb) = k.get(*id) else {
        return out;
    };
    let mut rb: Body = (**rb).clone();
    let mut history = out.history.clone();
    let mut rode = false;
    for _ in 0..MOST_RIDES {
        match ride_once(&b0, body, &mut rb, &mut history, r) {
            Some(true) => rode = true,
            Some(false) => break,
            None => return out,
        }
    }
    if !rode {
        return out;
    }
    super::xbuild::drop_unused(&mut rb);
    rb.chain_periodic_pcurves();
    rb.fit_tolerances(tol::LOOP_GAP);
    if !rb.check().is_empty() {
        return out;
    }
    let new = k.insert(rb);
    crate::Kernel::release(k, *id);
    crate::OpResult {
        bodies: vec![new],
        history,
    }
}

/// What a face of the fillet's body is to edge `e`'s round: one of the edge's faces (0 or 1,
/// as [`edge_sides`] gives them), another face of the input, or new (another round, a cap).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Across {
    Side(usize),
    Beyond(usize),
    Other,
}

/// One ride made in `rb` ([`rims_crossed`]): `Some(true)` for one made, `Some(false)` where
/// none is left, `None` where one was found and couldn't be made.
fn ride_once(
    b0: &Body,
    body: crate::BodyId,
    rb: &mut Body,
    h: &mut crate::History,
    r: f64,
) -> Option<bool> {
    use std::collections::HashMap;
    let input: HashMap<usize, usize> = h
        .modified
        .iter()
        .filter(|(_, i)| i.body == body)
        .map(|(f, i)| (f.0 as usize, i.face.0 as usize))
        .collect();
    let rounds: Vec<(usize, usize)> = h
        .generated
        .iter()
        .filter_map(|(f, o)| match o {
            crate::Origin::FromEdge { body: of, edge } if *of == body => {
                Some((f.0 as usize, edge.0 as usize))
            }
            _ => None,
        })
        .collect();
    let ef = rb.edge_faces();
    for &(fi, e) in &rounds {
        let Some(face) = rb.faces.get(fi) else {
            continue;
        };
        let (Ok(sides), [l]) = (edge_sides(b0, e), &face.loops[..]) else {
            continue;
        };
        let n = l.len();
        let kinds: Vec<Across> = l
            .iter()
            .map(|c| {
                let g = ef[c.edge].iter().copied().find(|&g| g != fi);
                match g.and_then(|g| input.get(&g)) {
                    Some(&i) if i == sides[0].0 => Across::Side(0),
                    Some(&i) if i == sides[1].0 => Across::Side(1),
                    Some(&i) => Across::Beyond(i),
                    None => Across::Other,
                }
            })
            .collect();
        for i in 0..n {
            let Across::Beyond(past) = kinds[i] else {
                continue;
            };
            if matches!(kinds[(i + n - 1) % n], Across::Beyond(_)) {
                continue;
            }
            let mut len = 1;
            while len < n && kinds[(i + len) % n] == Across::Beyond(past) {
                len += 1;
            }
            let (Across::Side(w), Across::Side(w2)) =
                (kinds[(i + n - 1) % n], kinds[(i + len) % n])
            else {
                continue;
            };
            if w != w2 || len >= n {
                continue;
            }
            let Some(plan) = plan_ride(b0, rb, r, fi, e, sides, w, past, (i, len), &kinds) else {
                continue;
            };
            let (fb, g) = apply_ride(rb, plan)?;
            let from = crate::Origin::FromEdge {
                body,
                edge: crate::EdgeId(e as u64),
            };
            h.generated.push((crate::FaceId(fb as u64), from));
            h.generated.push((crate::FaceId(g as u64), from));
            return Some(true);
        }
    }
    Some(false)
}

/// A ride found in the fillet's body, ready to be made ([`apply_ride`]).
struct RidePlan {
    /// The round's face, the run of its loop on the face past the rim (start, length), and the
    /// coedge of its loop on the other face that the ride's sections cut.
    face: usize,
    run: (usize, usize),
    floor: usize,
    /// The ride's strip, its rail on the other face, and its parameters at its ends.
    strip: Surface,
    rail: Curve,
    ts: [f64; 2],
    /// The rim's curve over the ride and its parameters at the ride's start and end.
    rim: Curve,
    rim_t: [f64; 2],
    /// The centres and the contacts on the other face at the ride's start and end.
    centre: [P3; 2],
    foot: [P3; 2],
}

/// The parameter on `c` of a point `p` of it: a conic's angle (the turn of it nearest the
/// middle of `range`), else the nearest on `range`; `None` for a point off the curve.
fn param_on(c: &Curve, p: &P3, range: [f64; 2]) -> Option<f64> {
    let tau = std::f64::consts::TAU;
    let near = |a: f64| {
        let mid = 0.5 * (range[0] + range[1]);
        a + ((mid - a) / tau).round() * tau
    };
    let t = match c {
        Curve::Circle { c: o, x, y, .. } => near((p - o).dot(y).atan2((p - o).dot(x))),
        Curve::Ellipse { c: o, x, y, a, b } => near(((p - o).dot(y) / b).atan2((p - o).dot(x) / a)),
        _ => c.closest(p, range[0].min(range[1]), range[0].max(range[1])),
    };
    ((c.point(t) - p).norm() <= tol::point()).then_some(t)
}

/// A ride where round face `fi` of edge `e` (whose faces are `sides`) runs onto the face of the
/// input `past` beyond a rim of side `w` over `run` of its loop ([`rims_crossed`]).
#[allow(clippy::too_many_arguments)]
fn plan_ride(
    b0: &Body,
    rb: &Body,
    r: f64,
    fi: usize,
    e: usize,
    sides: [(usize, bool); 2],
    w: usize,
    past: usize,
    (i, len): (usize, usize),
    kinds: &[Across],
) -> Option<RidePlan> {
    let l = &rb.faces[fi].loops[0];
    let n = l.len();
    let x = [
        rb.verts[rb.co_start(&l[i])].p,
        rb.verts[rb.co_end(&l[(i + len - 1) % n])].p,
    ];
    let (wall, floor) = (sides[w], sides[1 - w]);
    let Surface::Plane { f: pf } = &b0.faces[floor.0].surf else {
        return None;
    };
    let ed = &b0.edges[e];
    let te = ed.curve.closest(&x[0], ed.t[0], ed.t[1]);
    let (_, into_wall) = face_dirs(b0, wall.0, e, wall.1, te);
    let (_, into_floor) = face_dirs(b0, floor.0, e, floor.1, te);
    let np = pf.z.normalize();
    // The floor's and the wall's normals toward the ball: toward the other face.
    let up = if np.dot(&into_wall) > 0.0 { np } else { -np };
    let outward = |f: usize, p: &P3| {
        let face = &b0.faces[f];
        let (u, v) = face.surf.project(p, None);
        face.surf.normal(u, v) * if face.sense { 1.0 } else { -1.0 }
    };
    let nw = outward(wall.0, &x[0]);
    let to_ball = if nw.dot(&into_floor) > 0.0 { nw } else { -nw };
    let c0 = x[0] + to_ball * r;
    let height = |p: &P3| (p - pf.o).dot(&up);
    if (height(&c0) - r).abs() > tol::point() {
        return None;
    }
    // The rim: an edge between the wall and the face past it through both ends of the run.
    let rim = b0.faces[wall.0].loops.iter().flatten().find_map(|c| {
        let [s1, s2] = edge_sides(b0, c.edge).ok()?;
        if s1.0 != past && s2.0 != past {
            return None;
        }
        let xe = &b0.edges[c.edge];
        let t: Vec<f64> = x
            .iter()
            .map(|p| param_on(&xe.curve, p, xe.t))
            .collect::<Option<_>>()?;
        Some((c.edge, t[0], t[1]))
    })?;
    let (rim_e, s0, s1) = rim;
    let rc = b0.edges[rim_e].curve.clone();
    // The rim opens away from the ball: convex under a fill, concave under a round that cuts.
    let convex = sides_convex(b0, e, sides[0], sides[1], ed.mid_t());
    if edge_convex(b0, rim_e) != Some(!convex) {
        return None;
    }
    // Round a conic, the way round from one end to the other that passes nearer the floor.
    let s1 = if matches!(rc, Curve::Circle { .. } | Curve::Ellipse { .. }) {
        let tau = std::f64::consts::TAU;
        let up1 = s0 + (s1 - s0).rem_euclid(tau);
        let down1 = up1 - tau;
        let mid = |a: f64| height(&rc.point(0.5 * (s0 + a)));
        if mid(up1) <= mid(down1) { up1 } else { down1 }
    } else {
        s1
    };
    if (s1 - s0).abs() <= tol::REL * (1.0 + s0.abs()) {
        return None;
    }
    let ball_side = if convex { -1.0 } else { 1.0 };
    let floor_at = Floor::Plane { o: pf.o, m: up };
    // The ball's centre where it touches the rim at s, nearest the direction `prev` from it,
    // touching the rim alone: from the rim it leans between the two faces' normals on its side.
    let ball = |s: f64, prev: &V3| -> Option<(P3, V3)> {
        let (p, d1, _) = rc.d2(s);
        let u = floor_at.lean(&p, &d1, r, prev)?;
        let (mw, mb) = (
            outward(wall.0, &p) * ball_side,
            outward(past, &p) * ball_side,
        );
        between(&mw, &mb, &u).then_some((p + u * r, u))
    };
    let (start, u0) = ball(s0, &to_ball)?;
    if (start - c0).norm() > tol::point() || u0.dot(&to_ball) < 1.0 - tol::ANGULAR_POINT {
        return None;
    }
    // The strip on t = ±s, increasing from the ride's start.
    let sign = if s1 > s0 { 1.0 } else { -1.0 };
    let section = |s: f64, prev: &V3| -> Option<(fg::Ball, V3)> {
        let (c, u) = ball(s, prev)?;
        let q = |p: P3, n: V3| fg::Contact {
            uv: P2::origin(),
            p,
            n,
        };
        Some((
            fg::Ball {
                c,
                q: [q(floor_at.foot(&c, r), -up), q(rc.point(s), -u)],
                flat: false,
            },
            u,
        ))
    };
    let (strip, balls) = ride_strip(&section, s0, s1, &to_ball, sign)?;
    let last = balls.last()?;
    // The round's coedge on the other face that the two sections cut.
    let foot = [balls[0].q[0].p, last.q[0].p];
    let fl = (0..n).find(|&m| {
        kinds[m] == Across::Side(1 - w) && {
            let fe = &rb.edges[l[m].edge];
            foot.iter()
                .all(|p| param_on(&fe.curve, p, fe.t).is_some_and(|t| inside(fe.t, t)))
        }
    })?;
    Some(RidePlan {
        face: fi,
        run: (i, len),
        floor: fl,
        rail: strip.rails[0].clone(),
        strip: strip.surf,
        ts: [s0 * sign, s1 * sign],
        rim: rc,
        rim_t: [s0, s1],
        centre: [balls[0].c, last.c],
        foot,
    })
}

use super::fillet_geom as fg;

/// The face a riding ball touches besides the rim, as the ball's centre keeps from it: a plane
/// (its point `o` and unit normal `m` toward the ball) or a sphere (its centre `o` and radius
/// `r`, the ball outside it where `out`).
#[derive(Debug, Clone, Copy)]
pub(crate) enum Floor {
    Plane { o: P3, m: V3 },
    Sphere { o: P3, r: f64, out: bool },
}

impl Floor {
    /// The floor of face surface `s` for a ball whose centre is `c`: a plane's normal turned
    /// to it, a sphere's side of it; `None` for another surface.
    pub(crate) fn of(s: &Surface, c: &P3) -> Option<Floor> {
        match s {
            Surface::Plane { f } => {
                let n = f.z.normalize();
                let m = if (c - f.o).dot(&n) >= 0.0 { n } else { -n };
                Some(Floor::Plane { o: f.o, m })
            }
            Surface::Sphere { f, r } => Some(Floor::Sphere {
                o: f.o,
                r: *r,
                out: (c - f.o).norm() > *r,
            }),
            _ => None,
        }
    }

    /// The unit direction from `p` (on a curve running along `d` there) to the centre of a ball
    /// of radius `r` touching the curve at `p` and the floor, the one nearest `prev`: in the
    /// plane square to the curve, at the angle α where `A cos α + B sin α = h` (the centre's
    /// height above a plane, its distance from a sphere's centre, is linear in cos α and sin α).
    pub(crate) fn lean(&self, p: &P3, d: &V3, r: f64, prev: &V3) -> Option<V3> {
        let t = d.try_normalize(tol::TINY)?;
        let seed = if t.x.abs() < 0.9 { V3::x() } else { V3::y() };
        let n1 = (seed - t * seed.dot(&t)).normalize();
        let n2 = t.cross(&n1);
        let (a, b, h) = match *self {
            Floor::Plane { o, m } => (m.dot(&n1), m.dot(&n2), (r - (p - o).dot(&m)) / r),
            Floor::Sphere { o, r: big, out } => {
                let to = if out { big + r } else { big - r };
                let q = p - o;
                (
                    q.dot(&n1),
                    q.dot(&n2),
                    (to * to - q.norm_squared() - r * r) / (2.0 * r),
                )
            }
        };
        let len = a.hypot(b);
        if len < tol::ANGULAR_POINT || h.abs() > len {
            return None;
        }
        let (phi, off) = (b.atan2(a), (h / len).acos());
        [phi + off, phi - off]
            .into_iter()
            .map(|al| n1 * al.cos() + n2 * al.sin())
            .max_by(|x, y| x.dot(prev).total_cmp(&y.dot(prev)))
    }

    /// Where a ball of radius `r` about `c` touches the floor.
    pub(crate) fn foot(&self, c: &P3, r: f64) -> P3 {
        match *self {
            Floor::Plane { m, .. } => c - m * r,
            Floor::Sphere { o, r: big, .. } => o + (c - o) * (big / (c - o).norm()),
        }
    }
}

/// Whether `u` lies between `a` and `b` (all square to one line), within a hair.
fn between(a: &V3, b: &V3, u: &V3) -> bool {
    let k = a.cross(b);
    let slack = -tol::ANGULAR_POINT * k.norm().max(tol::TINY);
    a.cross(u).dot(&k) >= slack && u.cross(b).dot(&k) >= slack
}

/// A ball of radius `r` rolling round a straight edge `o + t d` (a post's upright corner edge
/// between two walls whose feet are rounded) while touching a floor, turning about the edge
/// from the direction `e1` toward `e2` (both unit, square to `d`): at the turn β its centre
/// lies `r` from the edge along `cos β e1 + sin β e2`, at the edge's parameter where it is `r`
/// from the floor too. Where both rounds meet the edge on one side of the lowest (or highest)
/// point the ball touches it at, `fold`, the ball touches the edge between there and the
/// nearer end twice, from either side.
pub(crate) struct Roll {
    floor: Floor,
    o: P3,
    d: V3,
    e: [V3; 2],
    r: f64,
    /// The edge's parameter at the start, to pick the root of the floor's quadratic by.
    t0: f64,
    /// The turn at the end, and at the fold.
    pub end: f64,
    pub fold: Option<f64>,
    /// The corner's surface, u the turn and v across from the floor (0) to the edge (1), and
    /// its rail on the floor.
    pub surf: Surface,
    pub rail: Curve,
}

impl Roll {
    fn dir(&self, b: f64) -> V3 {
        self.e[0] * b.cos() + self.e[1] * b.sin()
    }

    /// The edge's parameter where the ball turned by `b` touches it.
    pub(crate) fn t(&self, b: f64) -> Option<f64> {
        roll_t(&self.floor, &self.o, &self.d, &self.dir(b), self.r, self.t0)
    }

    /// The ball's centre and its contacts on the floor and on the edge, turned by `b`.
    pub(crate) fn at(&self, b: f64) -> Option<(P3, P3, P3)> {
        let p = self.o + self.d * self.t(b)?;
        let c = p + self.dir(b) * self.r;
        Some((c, self.floor.foot(&c, self.r), p))
    }
}

/// The parameter on the line `o + t d` where a ball of radius `r` whose centre lies `r` from it
/// along `u` (square to `d`) is `r` from the floor too; of a sphere's two, the one nearer `near`.
fn roll_t(floor: &Floor, o: &P3, d: &V3, u: &V3, r: f64, near: f64) -> Option<f64> {
    match *floor {
        Floor::Plane { o: fo, m } => {
            let dm = d.dot(&m);
            (dm.abs() > tol::ANGULAR_POINT * d.norm()).then(|| (r - (o + u * r - fo).dot(&m)) / dm)
        }
        Floor::Sphere { o: so, r: big, out } => {
            let to = if out { big + r } else { big - r };
            let q = o + u * r - so;
            let (a, b, c) = (d.dot(d), q.dot(d), q.norm_squared() - to * to);
            let disc = b * b - a * c;
            if disc < 0.0 {
                return None;
            }
            [(-b + disc.sqrt()) / a, (-b - disc.sqrt()) / a]
                .into_iter()
                .min_by(|x, y| (x - near).abs().total_cmp(&(y - near).abs()))
        }
    }
}

/// Samples of a roll's turn taken to find its fold.
const FOLD_SAMPLES: usize = 256;

/// The corner where two rounds of radius `r` meet at a straight edge `o + t d` that turns the
/// other way ([`Roll`]): the ball rolls round the edge from where the first round's section
/// starts on it (`t[0]`, its centre `c[0]`) to where the second's does (`t[1]`, `c[1]`),
/// touching the edge and `floor` (a plane or a sphere). `walls` gives the two faces' outward
/// normals at a point of the edge, `ball_side` 1 where the ball is outside the solid (rounds
/// that fill) and −1 inside. `None` where the ball doesn't touch the edge alone all the way or
/// the ends don't meet the rounds' sections.
#[allow(clippy::too_many_arguments)]
pub(crate) fn roll_round_line(
    floor: &Surface,
    o: P3,
    d: V3,
    t: [f64; 2],
    c: [P3; 2],
    r: f64,
    walls: &dyn Fn(&P3) -> Option<[V3; 2]>,
    ball_side: f64,
) -> Option<Roll> {
    let fl = Floor::of(floor, &c[0])?;
    let dn = d.try_normalize(tol::TINY)?;
    let square = |v: V3| (v - dn * v.dot(&dn)).try_normalize(tol::TINY);
    let u0 = square(c[0] - (o + d * t[0]))?;
    let u1 = square(c[1] - (o + d * t[1]))?;
    // Turning from the first direction to the second the short way.
    let e2 = square(u1 - u0 * u1.dot(&u0)).or_else(|| Some(dn.cross(&u0)))?;
    let end = u1.dot(&e2).atan2(u1.dot(&u0));
    if !(end > tol::ANGULAR_POINT) {
        return None;
    }
    let mut roll = Roll {
        floor: fl,
        o,
        d,
        e: [u0, e2],
        r,
        t0: t[0],
        end,
        fold: None,
        surf: Surface::Plane { f: Frame::world() },
        rail: Curve::Line {
            o: P3::origin(),
            d: V3::x(),
        },
    };
    // The ends meet the rounds' sections.
    let (start, _, _) = roll.at(0.0)?;
    let (last, _, _) = roll.at(end)?;
    if (start - c[0]).norm() > tol::point() || (last - c[1]).norm() > tol::point() {
        return None;
    }
    // The fold: where the contact's parameter turns back.
    let ts: Vec<f64> = (0..=FOLD_SAMPLES)
        .map(|k| roll.t(end * k as f64 / FOLD_SAMPLES as f64))
        .collect::<Option<_>>()?;
    let rising = |k: usize| ts[k + 1] > ts[k];
    let turns: Vec<usize> = (1..FOLD_SAMPLES)
        .filter(|&k| rising(k - 1) != rising(k))
        .collect();
    roll.fold = match turns[..] {
        [] => None,
        [k] => {
            // The extremum between samples k − 1 and k + 1, by golden sections.
            let up = rising(k - 1);
            let f = |b: f64| roll.t(b).map(|x| if up { x } else { -x });
            let (mut lo, mut hi) = (
                end * (k - 1) as f64 / FOLD_SAMPLES as f64,
                end * (k + 1) as f64 / FOLD_SAMPLES as f64,
            );
            let g = (5f64.sqrt() - 1.0) / 2.0;
            for _ in 0..80 {
                let (a, b) = (hi - g * (hi - lo), lo + g * (hi - lo));
                if f(a)? > f(b)? {
                    hi = b;
                } else {
                    lo = a;
                }
            }
            Some(0.5 * (lo + hi))
        }
        _ => return None,
    };
    let section = |b: f64, prev: &V3| -> Option<(fg::Ball, V3)> {
        let (cc, foot, p) = roll.at(b)?;
        let u = roll.dir(b);
        let [w0, w1] = walls(&p)?;
        if !between(&(w0 * ball_side), &(w1 * ball_side), &u) {
            return None;
        }
        let q = |p: P3, n: V3| fg::Contact {
            uv: P2::origin(),
            p,
            n,
        };
        let _ = prev;
        Some((
            fg::Ball {
                c: cc,
                q: [q(foot, (cc - foot) / r), q(p, -u)],
                flat: false,
            },
            u,
        ))
    };
    let (strip, _) = ride_strip(&section, 0.0, end, &u0, 1.0)?;
    roll.surf = strip.surf;
    roll.rail = strip.rails[0].clone();
    Some(roll)
}

/// A ride's section at a parameter of the rim, the ball's direction from the rim nearest the
/// one given: the ball and that direction.
type Section<'a> = dyn Fn(f64, &V3) -> Option<(fg::Ball, V3)> + 'a;

/// Whether `t` lies within the range `t` of an edge, strictly inside.
fn inside(range: [f64; 2], t: f64) -> bool {
    let pad = tol::REL * (1.0 + t.abs());
    t > range[0].min(range[1]) + pad && t < range[0].max(range[1]) - pad
}

/// The ride's B-spline strip through its sections from `s0` to `s1` on the rim, at stations
/// doubled until it keeps to the true sections between them, and its stations' balls.
fn ride_strip(
    section: &Section<'_>,
    s0: f64,
    s1: f64,
    start: &V3,
    sign: f64,
) -> Option<(fg::Strip, Vec<fg::Ball>)> {
    let mut count = STATIONS.0;
    while count <= STATIONS.1 {
        let at = |k: usize| s0 + (s1 - s0) * k as f64 / count as f64;
        let mut prev = *start;
        let mut balls = Vec::with_capacity(count + 1);
        let mut mids = Vec::with_capacity(count);
        for k in 0..=count {
            let (b, u) = section(at(k), &prev)?;
            if k > 0 {
                let s = 0.5 * (at(k - 1) + at(k));
                let (m, _) = section(s, &prev)?;
                mids.push((s * sign, m));
            }
            prev = u;
            balls.push(b);
        }
        let ts: Vec<f64> = (0..=count).map(|k| at(k) * sign).collect();
        let strip = fg::nurbs_strip(&balls, &ts, false, &[])?;
        let worst = fg::strip_error(&strip, &mids)
            .into_iter()
            .fold(0.0, f64::max);
        if worst <= STRIP_FIT * tol::CONFUSION {
            return Some((strip, balls));
        }
        count *= 2;
    }
    None
}

/// Makes the ride `p` in `rb` ([`rims_crossed`]): the round's face cut across at the ride's two
/// sections, the ride's strip between them, the other face's rail rerouted along the ride's, and
/// the face past the rim ending at the rim. The two new faces: the round's piece past the ride
/// and the ride's strip.
fn apply_ride(rb: &mut Body, p: RidePlan) -> Option<(usize, usize)> {
    use super::topo::{Coedge, Face};
    use super::xbuild::pcurve_checked;
    let fi = p.face;
    let l = rb.faces[fi].loops[0].clone();
    let n = l.len();
    let (i, len) = p.run;
    let run_edges: Vec<usize> = (0..len).map(|k| l[(i + k) % n].edge).collect();
    let x0v = rb.co_start(&l[i]);
    let x1v = rb.co_end(&l[(i + len - 1) % n]);
    let fc = l[p.floor].clone();
    let fe = rb.edges[fc.edge].clone();
    let tq = [
        param_on(&fe.curve, &p.foot[0], fe.t)?,
        param_on(&fe.curve, &p.foot[1], fe.t)?,
    ];
    // The loop runs from the run's end round to the floor's coedge, meeting the second
    // section's foot before the first's.
    if (tq[1] < tq[0]) != fc.fwd {
        return None;
    }
    let vq = [rb.add_vertex(p.foot[0]), rb.add_vertex(p.foot[1])];
    // The floor's edge split at the feet: its first piece kept, its last a new edge.
    let (lo, hi) = if tq[0] < tq[1] { (0, 1) } else { (1, 0) };
    let ei = fc.edge;
    let tail = rb.edges.len();
    rb.edges.push(super::topo::Edge {
        t: [tq[hi], fe.t[1]],
        v: [vq[hi], fe.v[1]],
        ..fe.clone()
    });
    rb.edges[ei].t = [fe.t[0], tq[lo]];
    rb.edges[ei].v = [fe.v[0], vq[lo]];
    // (The piece ending at foot k.)
    let piece = |k: usize| if k == lo { ei } else { tail };
    // The ride's rail on the floor, from the first foot to the second.
    let rail = rb.add_edge(p.rail.clone(), p.ts[0], p.ts[1], vq[0], vq[1]);
    // The sections, each from its foot to the rim.
    let arc = |c: &P3, from: &P3, to: &P3| -> Option<(Curve, f64)> {
        let a = from - c;
        let r = a.norm();
        let xa = a / r;
        let b = to - c;
        let yb = (b - xa * b.dot(&xa)).try_normalize(tol::TINY)?;
        let angle = b.dot(&yb).atan2(b.dot(&xa));
        Some((
            Curve::Circle {
                c: *c,
                x: xa,
                y: yb,
                r,
            },
            angle,
        ))
    };
    let xs = [rb.verts[x0v].p, rb.verts[x1v].p];
    let mut cuts = [0usize; 2];
    for k in 0..2 {
        let (c, angle) = arc(&p.centre[k], &p.foot[k], &xs[k])?;
        cuts[k] = rb.add_edge(c, 0.0, angle, vq[k], [x0v, x1v][k]);
    }
    let rim_fwd = p.rim_t[1] > p.rim_t[0];
    let (rl, rh) = (p.rim_t[0].min(p.rim_t[1]), p.rim_t[0].max(p.rim_t[1]));
    let rim = if rim_fwd {
        rb.add_edge(p.rim.clone(), rl, rh, x0v, x1v)
    } else {
        rb.add_edge(p.rim.clone(), rl, rh, x1v, x0v)
    };
    let round = rb.faces[fi].clone();
    let co = |rb: &Body, s: &Surface, e: usize, fwd: bool| {
        let ed = &rb.edges[e];
        Coedge {
            edge: e,
            fwd,
            pc: pcurve_checked(s, &ed.curve, ed.t[0], ed.t[1]),
        }
    };
    let keep = |e: usize, fwd: bool| Coedge {
        edge: e,
        fwd,
        pc: fc.pc.clone(),
    };
    // The round's piece on the run's end side: from the run's end to the floor's coedge, its
    // piece to the second foot, the second section up to the rim.
    let mut after: Vec<Coedge> = Vec::new();
    let mut m = (i + len) % n;
    while m != p.floor {
        after.push(l[m].clone());
        m = (m + 1) % n;
    }
    after.push(keep(piece(1), fc.fwd));
    after.push(co(rb, &round.surf, cuts[1], true));
    // On the run's start side: the floor's piece from the first foot on round to the run's
    // start, the first section down from the rim.
    let mut before: Vec<Coedge> = vec![keep(piece(0), fc.fwd)];
    let mut m = (p.floor + 1) % n;
    while m != i {
        before.push(l[m].clone());
        m = (m + 1) % n;
    }
    before.push(co(rb, &round.surf, cuts[0], false));
    // The ride: along the rim, down the second section, back along its rail, up the first.
    let mut ride = Face {
        surf: p.strip.clone(),
        sense: true,
        loops: vec![],
    };
    ride.loops = vec![vec![
        co(rb, &ride.surf, rim, rim_fwd),
        co(rb, &ride.surf, cuts[1], false),
        co(rb, &ride.surf, rail, false),
        co(rb, &ride.surf, cuts[0], true),
    ]];
    // Its normal the round's where they meet, along the first section.
    let mid = rb.edges[cuts[0]].point(0.5 * rb.edges[cuts[0]].t[1]);
    let normal = |f: &Face| {
        let (u, v) = f.surf.project(&mid, None);
        f.surf.normal(u, v) * if f.sense { 1.0 } else { -1.0 }
    };
    ride.sense = normal(&ride).dot(&normal(&round)) > 0.0;
    // The other face's coedge, rerouted along the ride's rail.
    let ef = rb.edge_faces();
    let other = ef[ei].iter().copied().find(|&g| g != fi)?;
    let ol = rb.faces[other]
        .loops
        .iter()
        .position(|lp| lp.iter().any(|c| c.edge == ei))?;
    let oloop = rb.faces[other].loops[ol].clone();
    let at = oloop.iter().position(|c| c.edge == ei)?;
    let oc = oloop[at].clone();
    let osurf = rb.faces[other].surf.clone();
    let opiece = |e: usize| Coedge {
        edge: e,
        fwd: oc.fwd,
        pc: oc.pc.clone(),
    };
    let mut rerouted = oloop[..at].to_vec();
    rerouted.push(opiece(piece(0)));
    rerouted.push(co(rb, &osurf, rail, true));
    rerouted.push(opiece(piece(1)));
    rerouted.extend_from_slice(&oloop[at + 1..]);
    // The face past the rim: its coedges on the run replaced by the rim.
    let past = ef[run_edges[0]].iter().copied().find(|&g| g != fi)?;
    let pl = rb.faces[past]
        .loops
        .iter()
        .position(|lp| lp.iter().any(|c| c.edge == run_edges[0]))?;
    let ploop = rb.faces[past].loops[pl].clone();
    let pn = ploop.len();
    let on_run: Vec<bool> = ploop.iter().map(|c| run_edges.contains(&c.edge)).collect();
    if on_run.iter().filter(|&&b| b).count() != len {
        return None;
    }
    let first = (0..pn).find(|&k| on_run[k] && !on_run[(k + pn - 1) % pn])?;
    let psurf = rb.faces[past].surf.clone();
    let mut kept: Vec<Coedge> = vec![co(rb, &psurf, rim, !rim_fwd)];
    kept.extend((1..=pn - len).map(|k| ploop[(first + len - 1 + k) % pn].clone()));
    // Swap the new loops in: the round's face keeps the start's side, a new face the end's.
    rb.faces[fi].loops = vec![before];
    let fb = rb.faces.len();
    rb.faces.push(Face {
        surf: round.surf.clone(),
        sense: round.sense,
        loops: vec![after],
    });
    let g = rb.faces.len();
    rb.faces.push(ride);
    rb.faces[other].loops[ol] = rerouted;
    rb.faces[past].loops[pl] = kept;
    let shell = rb.shells.iter_mut().find(|s| s.faces.contains(&fi))?;
    shell.faces.extend([fb, g]);
    Some((fb, g))
}
