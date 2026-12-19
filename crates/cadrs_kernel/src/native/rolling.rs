//! The surface a ball rolling along two faces sweeps between its contacts with them, in closed
//! form: a constant-radius fillet whose ball's centre runs along an exact curve between faces
//! whose normals at the contacts are known from the centre alone (a plane's, a cylinder's).
//!
//! The ball's centre keeps the radius from both faces, so it moves square to both contacts'
//! directions: each section is the great-circle arc between them, in the plane square to the
//! centre's curve. The surface is that arc's point,
//!
//! `S(u, v) = c(u) + r (cos(vθ) e₁ + sin(vθ) e₂)`,
//!
//! `c` the centre's curve, `e₁` the unit direction to the first contact, `e₂` the unit vector
//! square to it in the section toward the second, `θ(u)` the angle between the two: v = 0 on
//! the first face and 1 on the second, the arc's angle shared out evenly between.
//!
//! One radius all along: the surface's normals then run through the centre's curve, which is
//! what its projection, its tube's distance and its offset (another radius) rest on. A radius
//! that varies needs a surface of its own.

use super::curve::Curve;
use super::math::*;
use super::nurbs::NurbsSurface;
use super::surface::Surface;
use super::tol;

/// Sections sampled round the spine to check a surface and to start a nearest-point search.
const ROUND: usize = 64;

/// The unit direction from a rolling ball's centre to its contact with a face, which the centre
/// alone gives. A face of another kind is a variant more, with its direction (`at`, `dir`) and
/// its contacts' curve (`contacts`): a cone's or a torus's contacts are no conic, which a
/// variant for one has to bring a curve for.
#[derive(Debug, Clone, PartialEq)]
pub enum Toward {
    /// A plane: its unit normal, the same everywhere.
    Fixed(V3),
    /// A cylinder about the line through `o` along the unit `z`: square to that line, away
    /// from it or (`away` false) to it.
    Axis {
        /// A point of the axis.
        o: P3,
        /// The axis's unit direction.
        z: V3,
        /// Whether the contact lies farther from the axis than the centre.
        away: bool,
    },
}

/// An ellipse's or a circle's centre, unit axes and half-axes.
fn conic(c: &Curve) -> Option<(P3, V3, V3, f64, f64)> {
    match c {
        Curve::Ellipse { c, x, y, a, b } => Some((*c, *x, *y, *a, *b)),
        Curve::Circle { c, x, y, r } => Some((*c, *x, *y, *r, *r)),
        _ => None,
    }
}

/// A value along the centre's curve with its first and second derivatives.
#[derive(Clone, Copy)]
struct J<T>(T, T, T);

type Js = J<f64>;
type Jv = J<V3>;

impl Js {
    /// `f(self)`, from f and its first two derivatives at the value.
    fn map(self, f: f64, f1: f64, f2: f64) -> Js {
        J(f, f1 * self.1, f2 * self.1 * self.1 + f1 * self.2)
    }

    fn recip(self) -> Js {
        let i = 1.0 / self.0;
        self.map(i, -i * i, 2.0 * i * i * i)
    }

    fn sqrt(self) -> Js {
        let s = self.0.sqrt();
        self.map(s, 0.5 / s, -0.25 / (s * self.0))
    }

    fn sin_cos(self) -> (Js, Js) {
        let (s, c) = self.0.sin_cos();
        (self.map(s, c, -s), self.map(c, -s, -c))
    }
}

impl Jv {
    fn dot(self, o: Jv) -> Js {
        J(
            self.0.dot(&o.0),
            self.0.dot(&o.1) + self.1.dot(&o.0),
            self.0.dot(&o.2) + 2.0 * self.1.dot(&o.1) + self.2.dot(&o.0),
        )
    }

    fn scale(self, s: Js) -> Jv {
        J(
            self.0 * s.0,
            self.0 * s.1 + self.1 * s.0,
            self.0 * s.2 + self.1 * (2.0 * s.1) + self.2 * s.0,
        )
    }

    fn add(self, o: Jv) -> Jv {
        J(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }

    fn cross(self, o: Jv) -> Jv {
        J(
            self.0.cross(&o.0),
            self.0.cross(&o.1) + self.1.cross(&o.0),
            self.0.cross(&o.2) + self.1.cross(&o.1) * 2.0 + self.2.cross(&o.0),
        )
    }

    fn unit(self) -> Jv {
        self.scale(self.dot(self).sqrt().recip())
    }
}

impl Toward {
    /// Where a ball of radius `r` touches the face as its centre runs round `spine`, on the
    /// spine's parameter.
    fn contacts(&self, spine: &Curve, r: f64) -> Curve {
        match self {
            Toward::Fixed(n) => spine.transformed(&Affine::translation(n * r)),
            // The spine's parts square to the axis scaled about it: an ellipse again.
            Toward::Axis { o, z, away } => {
                let Some((centre, x, y, a, b)) = conic(spine) else {
                    unreachable!("checked by RollingBall::new")
                };
                let square = |w: V3| w - z * w.dot(z);
                let from = square(spine.point(0.0) - o).norm();
                let scale = if *away { r } else { -r } / from;
                let moved = |w: V3| w + square(w) * scale;
                let (p, q) = (moved(x * a), moved(y * b));
                let (c, x, y) = (o + moved(centre - o), p.normalize(), q.normalize());
                if (p.norm() - q.norm()).abs() <= tol::REL_FINE * p.norm() {
                    Curve::Circle {
                        c,
                        x,
                        y,
                        r: p.norm(),
                    }
                } else {
                    Curve::Ellipse {
                        c,
                        x,
                        y,
                        a: p.norm(),
                        b: q.norm(),
                    }
                }
            }
        }
    }

    /// The direction and its first two derivatives at a centre moving as `c` does.
    fn at(&self, c: &(P3, V3, V3)) -> Jv {
        match self {
            Toward::Fixed(n) => J(*n, V3::zeros(), V3::zeros()),
            Toward::Axis { o, z, away } => {
                let sign = if *away { 1.0 } else { -1.0 };
                let square = |w: V3| (w - z * w.dot(z)) * sign;
                J(square(c.0 - o), square(c.1), square(c.2)).unit()
            }
        }
    }

    /// The direction at the centre `c`.
    fn dir(&self, c: &P3) -> V3 {
        match self {
            Toward::Fixed(n) => *n,
            Toward::Axis { o, z, away } => {
                let w = c - o;
                let w = (w - z * w.dot(z)).normalize();
                if *away { w } else { -w }
            }
        }
    }

    /// With its directions of unit length; None for one of no length or not finite.
    fn unit(&self) -> Option<Toward> {
        let unit = |v: &V3| {
            v.try_normalize(tol::TINY)
                .filter(|u| u.iter().all(|x| x.is_finite()))
        };
        Some(match self {
            Toward::Fixed(n) => Toward::Fixed(unit(n)?),
            Toward::Axis { o, z, away } => Toward::Axis {
                o: Some(*o).filter(|o| o.iter().all(|x| x.is_finite()))?,
                z: unit(z)?,
                away: *away,
            },
        })
    }

    fn transformed(&self, m: &Affine) -> Toward {
        let dir = |v: &V3| m.vector(v) / m.scale();
        match self {
            Toward::Fixed(n) => Toward::Fixed(dir(n)),
            Toward::Axis { o, z, away } => Toward::Axis {
                o: m.point(o),
                z: dir(z),
                away: *away,
            },
        }
    }
}

/// A rolling ball's surface (see the module docs). Made by [`RollingBall::new`], which checks
/// it, and from one made by a copy or a similarity: one in hand has an arc at every section
/// and doesn't fold.
#[derive(Debug)]
pub struct RollingBall {
    spine: Curve,
    to: [Toward; 2],
    r: f64,
    /// The spine's points at [`ROUND`] even parameters.
    round: Box<[P3; ROUND]>,
    /// 1 where the natural normal (Su × Sv) points away from the spine, −1 where to it.
    out: f64,
    /// Typical lengths per unit of u and v ([`Self::metric`]), once asked for.
    metric: std::sync::OnceLock<(f64, f64)>,
    /// The two rails and how far an arc bulges past its chord at most ([`Self::bbox`]).
    hull: std::sync::OnceLock<([Curve; 2], f64)>,
    /// The B-splines made of it so far ([`Self::spline`]), by their rectangle; a copy or a
    /// moved one starts with none.
    splines: std::sync::Mutex<Vec<(Rect, Option<NurbsSurface>)>>,
}

/// A rectangle of parameters: u's range, then v's.
type Rect = ((f64, f64), (f64, f64));

/// B-splines of a surface kept ([`RollingBall::spline`]): a body's few faces on it.
const SPLINES_KEPT: usize = 8;

impl Clone for RollingBall {
    fn clone(&self) -> Self {
        let mut s = RollingBall::made(self.spine.clone(), self.to.clone(), self.r);
        s.out = self.out;
        s
    }
}

impl PartialEq for RollingBall {
    fn eq(&self, o: &Self) -> bool {
        self.spine == o.spine && self.to == o.to && self.r == o.r
    }
}

/// A section's frame along the spine: the centre, the two unit vectors its arc is drawn with,
/// and the arc's angle, each with its first two derivatives.
struct Section {
    c: Jv,
    e1: Jv,
    e2: Jv,
    theta: Js,
}

impl RollingBall {
    /// The surface of a ball of radius `r` whose centre runs round `spine` (an ellipse or a
    /// circle), its contacts toward `to`.
    ///
    /// # Errors
    /// Why it is no surface: another kind of spine, a radius or direction that isn't finite,
    /// contacts not square to the spine or nearly in line somewhere round it, or a ball wider
    /// than the spine bends (the surface folds).
    pub(super) fn new(spine: Curve, to: [Toward; 2], r: f64) -> Result<RollingBall, &'static str> {
        RollingBall::checked(spine, to, r, 1.0)
    }

    /// [`Self::new`] for one read back from a file, with half its margins: one made at a margin
    /// and moved since is the same surface still.
    pub(super) fn read(spine: Curve, to: [Toward; 2], r: f64) -> Result<RollingBall, &'static str> {
        RollingBall::checked(spine, to, r, 0.5)
    }

    /// [`Self::new`] with its margins times `slack`.
    fn checked(
        spine: Curve,
        to: [Toward; 2],
        r: f64,
        slack: f64,
    ) -> Result<RollingBall, &'static str> {
        let conic = match &spine {
            Curve::Ellipse { c, x, y, a, b } => {
                [c.coords, *x, *y].iter().flatten().all(|v| v.is_finite())
                    && a.is_finite()
                    && b.is_finite()
                    && *a > 0.0
                    && *b > 0.0
            }
            Curve::Circle { c, x, y, r } => {
                [c.coords, *x, *y].iter().flatten().all(|v| v.is_finite())
                    && r.is_finite()
                    && *r > 0.0
            }
            _ => return Err("a rolling ball's centre runs round an ellipse or a circle"),
        };
        if !(conic && r.is_finite() && r > 0.0) {
            return Err("a rolling ball's surface isn't finite");
        }
        // (The kink's clearance and the contacts' curves take them for principal axes.)
        let Some((_, x, y, ..)) = self::conic(&spine) else {
            unreachable!("matched above")
        };
        let exact = tol::REL / slack;
        if (x.norm() - 1.0).abs() > exact
            || (y.norm() - 1.0).abs() > exact
            || x.dot(&y).abs() > exact
        {
            return Err("a rolling ball's centre runs round a curve with no square unit axes");
        }
        let [Some(a), Some(b)] = [to[0].unit(), to[1].unit()] else {
            return Err("a rolling ball's contact has no direction");
        };
        let mut s = RollingBall::made(spine, [a, b], r);
        let mut side = 0.0;
        // (The closed form of an axis's contacts rests on it.)
        let from = |t: &Toward, p: &P3| match t {
            Toward::Axis { o, z, .. } => ((p - o) - z * (p - o).dot(z)).norm(),
            Toward::Fixed(_) => 0.0,
        };
        for i in 0..ROUND {
            for t in &s.to {
                let (d, first) = (from(t, &s.round[i]), from(t, &s.round[0]));
                if (d - first).abs() > exact * s.size() {
                    return Err("a rolling ball's centre strays from a cylinder's axis");
                }
            }
            let u = TAU * i as f64 / ROUND as f64;
            let x = s.section(u);
            let t = x.c.1.normalize();
            if !(tol::TANGENT * slack..PI - tol::TANGENT * slack).contains(&x.theta.0) {
                return Err("a rolling ball's contacts are in line");
            }
            let square = tol::REL_POINT / slack;
            if !(x.e1.0.dot(&t).abs() < square && x.e2.0.dot(&t).abs() < square) {
                return Err("a rolling ball's contacts aren't square to its centre's curve");
            }
            // It folds where the ball is wider than the spine bends toward a point of its arc:
            // most at the arc's end or where it passes the spine's curvature.
            let speed = x.c.1.norm_squared();
            let bend = (x.c.2 - x.c.1 * (x.c.2.dot(&x.c.1) / speed)) / speed;
            let toward = |phi: f64| bend.dot(&(x.e1.0 * phi.cos() + x.e2.0 * phi.sin()));
            let most = bend.dot(&x.e2.0).atan2(bend.dot(&x.e1.0));
            let worst = [0.0, x.theta.0, most.clamp(0.0, x.theta.0)]
                .into_iter()
                .map(toward)
                .fold(f64::NEG_INFINITY, f64::max);
            if !(1.0 - r * worst > tol::TANGENT * slack) {
                return Err("a rolling ball's surface folds");
            }
            // No other section's ball reaches it: the tube's distance is the surface's.
            for v in [0.0, 0.5, 1.0] {
                let far = s.nearest(&s.point(u, v), None).1;
                if (far - r).abs() > tol::REL_POINT / slack * s.size() {
                    return Err("a rolling ball's surface runs through itself");
                }
            }
            // The normal keeps to one side.
            let [p, su, sv, ..] = s.d2(u, 0.5);
            let d = su.cross(&sv).dot(&(p - x.c.0));
            if side == 0.0 {
                side = d.signum();
            }
            if !(d * side > 0.0) {
                return Err("a rolling ball's surface folds");
            }
        }
        s.out = side;
        Ok(s)
    }

    /// [`Self::new`] without its checks.
    fn made(spine: Curve, to: [Toward; 2], r: f64) -> RollingBall {
        let round = Box::new(std::array::from_fn(|i| {
            spine.point(TAU * i as f64 / ROUND as f64)
        }));
        RollingBall {
            spine,
            to,
            r,
            round,
            out: 1.0,
            metric: std::sync::OnceLock::new(),
            hull: std::sync::OnceLock::new(),
            splines: std::sync::Mutex::default(),
        }
    }

    /// The curve the ball's centre runs round; u is its parameter.
    pub fn spine(&self) -> &Curve {
        &self.spine
    }

    /// The direction to each face's contact.
    pub fn to(&self) -> &[Toward; 2] {
        &self.to
    }

    /// The ball's radius.
    pub fn r(&self) -> f64 {
        self.r
    }

    /// The same ball's surface with another radius (the surface offset); None where it would
    /// be no surface ([`Self::new`]).
    pub fn with_radius(&self, r: f64) -> Option<RollingBall> {
        RollingBall::new(self.spine.clone(), self.to.clone(), r).ok()
    }

    /// The edge v = `k` (0 or 1) in closed form, on u: the contacts with face `k`.
    pub fn rail(&self, k: usize) -> Curve {
        self.to[k].contacts(&self.spine, self.r)
    }

    /// The same ball's surface a distance `d` along its normal (its offset); None where that
    /// is no surface.
    pub fn offset(&self, d: f64) -> Option<RollingBall> {
        self.with_radius(self.r + d * self.out)
    }

    /// Typical lengths per unit of u and of v: the spine's mean speed, the mean arc's length.
    pub fn metric(&self) -> (f64, f64) {
        *self.metric.get_or_init(|| {
            let mean = |f: &dyn Fn(f64) -> f64| {
                (0..16).map(|i| f(TAU * i as f64 / 16.0)).sum::<f64>() / 16.0
            };
            (
                mean(&|u| self.spine.tangent(u).norm()).max(tol::TINY),
                self.r * mean(&|u| self.angle(u)),
            )
        })
    }

    /// A box that holds the surface over `u`: its rails' boxes, grown by the widest arc's
    /// rise over its chord (the arcs are widest at the spine's axes' ends, which are sampled),
    /// where that is within the spine's box grown by the radius.
    pub fn bbox(&self, u: (f64, f64)) -> Bbox {
        let (rails, bulge) = self.hull.get_or_init(|| {
            let widest = (0..ROUND)
                .map(|i| self.angle(TAU * i as f64 / ROUND as f64))
                .fold(0.0, f64::max);
            (
                [self.rail(0), self.rail(1)],
                self.r * (1.0 - (widest / 2.0).cos()),
            )
        });
        let mut bb = super::boolean::curve_bbox(&rails[0], u.0, u.1);
        bb.union(&super::boolean::curve_bbox(&rails[1], u.0, u.1));
        let bb = bb.grow(bulge * (1.0 + tol::REL_POINT) + tol::ROUNDOFF_FINE * self.size());
        // (And within the radius of the centre's curve, the nearer on some sides.)
        let near = super::boolean::curve_bbox(&self.spine, u.0, u.1).grow(self.r);
        Bbox {
            min: bb.min.sup(&near.min),
            max: bb.max.inf(&near.max),
        }
    }

    /// The parameters' ranges: once round the spine, and from the first contact to the second.
    pub fn param_box(&self) -> ((f64, f64), (f64, f64)) {
        ((0.0, TAU), (0.0, 1.0))
    }

    /// How far `p` is from where the tube's distance has a kink: the spine, and the points
    /// with two nearest on it (in the long axis's plane square to the spine's, between its
    /// ends' centres of curvature), given its [`Self::tube_distance`].
    pub fn kink_clearance(&self, p: &P3, signed: f64) -> f64 {
        let Some((c, x, y, a, b)) = conic(&self.spine) else {
            return 0.0;
        };
        let w = p - c;
        let (along, across, long, short) = if a >= b {
            (w.dot(&x), w.dot(&y), a, b)
        } else {
            (w.dot(&y), w.dot(&x), b, a)
        };
        let reach = (long * long - short * short) / long;
        let medial = (along.abs() - reach).max(0.0).hypot(across);
        medial.min(signed * self.out + self.r)
    }

    /// The section's centre, arc directions and angle at `u`.
    fn frame(&self, u: f64) -> (P3, V3, V3, f64) {
        let c = self.spine.point(u);
        let (m1, m2) = (self.to[0].dir(&c), self.to[1].dir(&c));
        let (cos, sin) = (m1.dot(&m2), m1.cross(&m2).norm());
        (c, m1, (m2 - m1 * cos) / sin, sin.atan2(cos))
    }

    fn section(&self, u: f64) -> Section {
        let (p, d1, d2) = self.spine.d2(u);
        let (m1, m2) = (self.to[0].at(&(p, d1, d2)), self.to[1].at(&(p, d1, d2)));
        let cos = m1.dot(m2);
        let cross = m1.cross(m2);
        let sin = cross.dot(cross).sqrt();
        // θ = atan2(sin, cos): θ′ = cos sin′ − sin cos′, and that once more.
        let t1 = cos.0 * sin.1 - sin.0 * cos.1;
        let theta = J(sin.0.atan2(cos.0), t1, cos.0 * sin.2 - sin.0 * cos.2);
        let e2 = m2
            .add(m1.scale(J(-cos.0, -cos.1, -cos.2)))
            .scale(sin.recip());
        Section {
            c: J(p.coords, d1, d2),
            e1: m1,
            e2,
            theta,
        }
    }

    /// The arc's angle at `u`: between the directions to the two contacts.
    pub fn angle(&self, u: f64) -> f64 {
        self.frame(u).3
    }

    /// The point and the derivatives S, Su, Sv, Suu, Suv, Svv.
    pub fn d2(&self, u: f64, v: f64) -> [V3; 6] {
        let s = self.section(u);
        let phi = J(s.theta.0 * v, s.theta.1 * v, s.theta.2 * v);
        let (sin, cos) = phi.sin_cos();
        let out = s.e1.scale(cos).add(s.e2.scale(sin));
        // (∂/∂v of the arc's direction, by θ.)
        let round =
            s.e1.scale(J(-sin.0, -sin.1, -sin.2))
                .add(s.e2.scale(cos))
                .scale(s.theta);
        [
            s.c.0 + out.0 * self.r,
            s.c.1 + out.1 * self.r,
            round.0 * self.r,
            s.c.2 + out.2 * self.r,
            round.1 * self.r,
            out.0 * (-self.r * s.theta.0 * s.theta.0),
        ]
    }

    /// The natural (Su × Sv) unit normal: along the ball's radius, as a section is the
    /// ball's own circle of contact.
    pub fn normal(&self, u: f64, v: f64) -> V3 {
        let (_, e1, e2, theta) = self.frame(u);
        let (sin, cos) = (theta * v).sin_cos();
        (e1 * cos + e2 * sin) * self.out
    }

    /// Whether `m` keeps a ball a ball: a rigid motion, a mirror or an even scale.
    pub fn keeps(m: &Affine) -> bool {
        let sv = m.m.singular_values();
        sv.max() - sv.min() <= tol::REL_POINT * sv.max()
    }

    /// The surface's point.
    pub fn point(&self, u: f64, v: f64) -> P3 {
        let (c, e1, e2, theta) = self.frame(u);
        let (sin, cos) = (theta * v).sin_cos();
        c + (e1 * cos + e2 * sin) * self.r
    }

    /// The spine's parameter and distance where it comes nearest `p`: the nearest of the
    /// dips of its samples' distances, each polished (an ellipse has two at most); of dips
    /// alike to a rounding, the one nearer `hint`.
    fn nearest(&self, p: &P3, hint: Option<f64>) -> (f64, f64) {
        let step = TAU / ROUND as f64;
        let d: [f64; ROUND] = std::array::from_fn(|i| (self.round[i] - p).norm_squared());
        // A point every sample is as far from (on a circle's axis): any section is nearest.
        let (least, most) = d.iter().fold((f64::INFINITY, 0.0f64), |(lo, hi), &x| {
            (lo.min(x), hi.max(x))
        });
        if most - least <= tol::REL_FINE * (1.0 + most) {
            return (hint.unwrap_or(0.0), least.sqrt());
        }
        // The dip at the hint, where the nearest sample lies in it: the others needn't be
        // polished.
        if let Some(h) = hint {
            let u = self.spine.closest_polished(p, h - step, h + step, h);
            let lowest = (0..ROUND)
                .min_by(|&i, &j| d[i].total_cmp(&d[j]))
                .unwrap_or(0);
            let from = wrap(u - step * lowest as f64, -PI, TAU).abs();
            if (u - h).abs() < step && from <= step {
                return (u, (self.spine.point(u) - p).norm());
            }
        }
        let mut best: Option<(f64, f64)> = None;
        for i in 0..ROUND {
            if d[i] > d[(i + ROUND - 1) % ROUND] || d[i] > d[(i + 1) % ROUND] {
                continue;
            }
            let t = step * i as f64;
            let u = self.spine.closest_polished(p, t - step, t + step, t);
            let e = (self.spine.point(u) - p).norm();
            let nearer = |a: f64, b: f64| {
                hint.is_some_and(|h| wrap(a - h, -PI, TAU).abs() < wrap(b - h, -PI, TAU).abs())
            };
            let better = best.is_none_or(|(bu, be)| {
                let same = tol::REL * (1.0 + be);
                e < be - same || ((e - be).abs() <= same && nearer(u, bu))
            });
            if better {
                best = Some((u, e));
            }
        }
        best.unwrap_or((0.0, d[0].sqrt()))
    }

    /// The (u, v) of the surface's point nearest `p`: the surface's normals run through the
    /// spine square to it, so u is where the spine comes nearest (within half a turn of the
    /// hint's), and v the angle of `p` round the section there, past 0 or 1 where `p` is
    /// round the ball beyond a contact.
    pub fn project(&self, p: &P3, hint: Option<(f64, f64)>) -> (f64, f64) {
        let (u, _) = self.nearest(p, hint.map(|h| h.0));
        let u = match hint {
            Some((hu, _)) => wrap(u, hu - PI, TAU),
            None => wrap(u, 0.0, TAU),
        };
        let (c, e1, e2, theta) = self.frame(u);
        // (From the arc's middle: as far round the ball past one contact as past the other.)
        let (sin, cos) = (0.5 * theta).sin_cos();
        let (mid, across, d) = (e1 * cos + e2 * sin, e2 * cos - e1 * sin, p - c);
        (u, 0.5 + d.dot(&across).atan2(d.dot(&mid)) / theta)
    }

    /// The signed distance from `p` to the whole tube the ball sweeps, which the surface is a
    /// strip of (positive on its natural normal's side): no point of the surface is nearer.
    pub fn tube_distance(&self, p: &P3) -> f64 {
        (self.nearest(p, None).1 - self.r) * self.out
    }

    /// The surface moved by `m` (a rigid motion, a mirror or an even scale).
    pub fn transformed(&self, m: &Affine) -> RollingBall {
        debug_assert!(
            RollingBall::keeps(m),
            "a rolling ball's surface under an uneven map is no rolling ball's"
        );
        let mut s = RollingBall::made(
            self.spine.transformed(m),
            [self.to[0].transformed(m), self.to[1].transformed(m)],
            self.r * m.scale(),
        );
        // (A mirror turns Su × Sv over.)
        s.out = self.out * m.det().signum();
        s
    }

    /// The surface over a parameter rectangle as a B-spline on the same parameters: within a
    /// billionth of its size, or as near as a fit comes.
    pub fn spline(&self, u: (f64, f64), v: (f64, f64)) -> NurbsSurface {
        self.kept((u, v), || {
            let size = self.size();
            (0..4).find_map(|k| {
                let near = tol::REL * size * 10f64.powi(k);
                let made = self.fitted(u, v, near)?;
                if k > 0 && crate::native::env_flag!("CADRS_FILLET_DEBUG") {
                    eprintln!("a rolling ball's surface over {u:?} by {v:?}: fitted to {near:e}");
                }
                Some(made)
            })
        })
        .unwrap_or_else(|| {
            if crate::native::env_flag!("CADRS_FILLET_DEBUG") {
                eprintln!("a rolling ball's surface over {u:?} by {v:?}: no fit; interpolated");
            }
            self.interpolated(u, v)
        })
    }

    /// The strip over `u` as a B-spline whose sections are the balls' arcs exactly (rational,
    /// so on another v than the surface's: for a file, which keeps no curves in (u, v)),
    /// within a billionth of its size; None for an arc too near a half turn.
    pub fn arcs(&self, u: (f64, f64)) -> Option<NurbsSurface> {
        /// (No rectangle's v: the key of this form among the B-splines kept.)
        const ARCS: (f64, f64) = (f64::NEG_INFINITY, f64::INFINITY);
        self.kept((u, ARCS), || self.arcs_at(u))
    }

    fn arcs_at(&self, u: (f64, f64)) -> Option<NurbsSurface> {
        use super::fillet_geom::{Ball, Contact, nurbs_strip};
        let ball = |t: f64| {
            let (c, e1, e2, theta) = self.frame(t);
            let at = |phi: f64| {
                let n = e1 * phi.cos() + e2 * phi.sin();
                Contact {
                    uv: P2::origin(),
                    p: c + n * self.r,
                    n,
                }
            };
            Ball {
                c,
                q: [at(0.0), at(theta)],
                flat: false,
            }
        };
        let closed = (u.1 - u.0 - TAU).abs() <= tol::ANGULAR;
        let near = tol::REL * self.size();
        let rails = [self.rail(0), self.rail(1)];
        let mut n = (((u.1 - u.0) / TAU * ROUND as f64).ceil() as usize).max(4);
        while n <= ROUND * ROUND {
            let ts: Vec<f64> = (0..=n)
                .map(|i| u.0 + (u.1 - u.0) * i as f64 / n as f64)
                .collect();
            let balls: Vec<Ball> = ts.iter().map(|&t| ball(t)).collect();
            let Surface::Nurbs(strip) = nurbs_strip(&balls, &ts, closed, &[])?.surf else {
                return None;
            };
            // Midway between its sections: its middle line on the tube, its edges on the
            // contacts' curves (a tube touching a face tells nothing of a slip along it).
            let on = ts.windows(2).all(|w| {
                let t = 0.5 * (w[0] + w[1]);
                let mid = strip.point(t, 0.5);
                (self.nearest(&mid, Some(t)).1 - self.r).abs() <= near
                    && (0..2).all(|k| {
                        let p = strip.point(t, k as f64);
                        let on = rails[k].closest(&p, t - PI, t + PI);
                        (rails[k].point(on) - p).norm() <= near
                    })
            });
            if on {
                return Some(strip.as_ref().clone());
            }
            n *= 2;
        }
        None
    }

    /// The B-spline kept under `key` (None: there is none), or `make`'s, kept now.
    fn kept(&self, key: Rect, make: impl FnOnce() -> Option<NurbsSurface>) -> Option<NurbsSurface> {
        let all = || (self.splines.lock()).unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((_, made)) = all().iter().find(|x| x.0 == key) {
            return made.clone();
        }
        let made = make();
        let mut all = all();
        if all.len() == SPLINES_KEPT {
            all.remove(0);
        }
        all.push((key, made.clone()));
        made
    }

    /// The spine's width and the ball's.
    fn size(&self) -> f64 {
        self.r + (self.round[0] - self.round[ROUND / 2]).norm()
    }

    /// The B-spline through the surface's points at even sites, whatever it misses between.
    fn interpolated(&self, u: (f64, f64), v: (f64, f64)) -> NurbsSurface {
        let sites = |(a, b): (f64, f64), n: usize| -> Vec<f64> {
            (0..=n).map(|i| a + (b - a) * i as f64 / n as f64).collect()
        };
        super::sweep_tube::tensor(
            &|a, b| self.point(a, b),
            &sites(u, 2 * ROUND),
            &sites(v, ROUND / 4),
        )
    }

    /// The surface over a parameter rectangle as a B-spline on the same parameters, within
    /// `tol`.
    pub fn fitted(&self, u: (f64, f64), v: (f64, f64), tol: f64) -> Option<NurbsSurface> {
        // Sites a ball's width apart along the spine, a quarter radian round the section.
        let along = |f: &dyn Fn(f64) -> f64| {
            (0..=8)
                .map(|i| f(u.0 + (u.1 - u.0) * i as f64 / 8.0))
                .fold(0.0, f64::max)
        };
        let fastest = along(&|t| self.spine.tangent(t).norm());
        let nu = ((u.1 - u.0).abs() * fastest / (2.0 * self.r)).ceil();
        let nv = ((v.1 - v.0).abs() * along(&|t| self.angle(t)) / 0.25).ceil();
        super::sweep_pipe::fit_patch(
            &|a, b| self.point(a, b),
            (u, v),
            ((nu as usize).clamp(4, 64), (nv as usize).clamp(2, 16)),
            tol,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: V3 = V3::new(-0.2, 0.0, 1.0);

    /// A ball of radius `r` between the plane square to `N` and a cylinder about z, its centre
    /// `rc` from the axis: outside the cylinder (`away` false, its contact toward the axis) or
    /// inside it.
    fn between(rc: f64, r: f64, away: bool) -> Result<RollingBall, &'static str> {
        leaning(N.normalize(), rc, r, away)
    }

    /// The normal along the radius is the derivatives' cross product's, inside a cylinder
    /// and outside one.
    #[test]
    fn the_normal_is_the_derivatives_cross_product() {
        for away in [false, true] {
            let s = between(if away { 4.0 } else { 8.0 }, 1.5, away).unwrap();
            for (u, v) in [(0.3, 0.0), (1.7, 0.4), (3.9, 1.0), (5.5, 0.7)] {
                let d = s.d2(u, v);
                let n = d[1].cross(&d[2]).normalize();
                assert!(
                    (s.normal(u, v) - n).norm() < tol::REL_POINT,
                    "{away} at {u}, {v}"
                );
            }
        }
    }

    /// The box holds every point of the stretch asked for, within the spine's grown by the
    /// radius.
    #[test]
    fn the_box_holds_the_surface_and_no_more_than_its_arcs() {
        for away in [false, true] {
            let s = between(if away { 4.0 } else { 8.0 }, 1.5, away).unwrap();
            for (u0, u1) in [(0.0, TAU), (0.4, 1.1), (2.0, 5.5)] {
                let bb = s.bbox((u0, u1));
                for i in 0..=60 {
                    for j in 0..=8 {
                        let p = s.point(u0 + (u1 - u0) * i as f64 / 60.0, j as f64 / 8.0);
                        assert!(bb.contains(&p), "{away} {u0}..{u1}: {p:?} outside");
                    }
                }
                let loose = crate::native::boolean::curve_bbox(s.spine(), u0, u1).grow(s.r());
                assert!(bb.diagonal() < loose.diagonal());
            }
        }
    }

    /// A line round the spine is the surface's own wherever on its turns it is asked for: a
    /// face may lie before the turn from 0, or across its end.
    #[test]
    fn a_line_round_the_spine_is_the_surfaces_on_any_turn() {
        use crate::native::{
            heal_split::{Dir, iso_curve},
            surface::Surface,
        };
        for away in [false, true] {
            let ball = between(if away { 4.0 } else { 8.0 }, 1.5, away).unwrap();
            let s = Surface::RollingBall(std::sync::Arc::new(ball.clone()));
            for (a, z) in [
                (0.0, TAU),
                (-1.5, -0.5),
                (-0.5, 0.5),
                (TAU - 0.5, TAU + 1.0),
            ] {
                for v in [0.0, 0.4, 1.0] {
                    let c = iso_curve(&s, Dir::V, v, (a, z)).unwrap();
                    for i in 0..=40 {
                        let u = a + (z - a) * i as f64 / 40.0;
                        let off = (c.point(u) - s.eval(u, v)).norm();
                        assert!(
                            off <= tol::REL_POINT * ball.size(),
                            "{away}, v {v}, over {a}..{z}: {off:e} off at {u}"
                        );
                    }
                }
            }
        }
    }

    /// Under an uneven map the surface is its B-spline, mapped: no ball's any more.
    #[test]
    fn an_uneven_map_takes_the_surfaces_b_spline() {
        use crate::native::surface::Surface;
        let s = between(8.0, 1.5, false).unwrap();
        let mut m = Affine::identity();
        m.m[(0, 0)] = 2.0;
        let whole = Surface::RollingBall(std::sync::Arc::new(s.clone()));
        let mapped = whole.transformed(&m);
        assert!(matches!(mapped, Surface::Nurbs(_)));
        let p = s.point(1.2, 0.4);
        let q = P3::new(2.0 * p.x, p.y, p.z);
        let (u, v) = mapped.project(&q, None);
        assert!((mapped.eval(u, v) - q).norm() < tol::REL_POINT * s.size());
        m.m[(0, 0)] = 1.0;
        assert!(matches!(whole.transformed(&m), Surface::RollingBall(_)));
    }

    /// [`between`] with the plane square to the unit `n`.
    fn leaning(n: V3, rc: f64, r: f64, away: bool) -> Result<RollingBall, &'static str> {
        let y = n.cross(&V3::z()).normalize();
        RollingBall::new(
            Curve::Ellipse {
                c: P3::new(0.0, 0.0, 14.0),
                x: y.cross(&n),
                y,
                a: rc / n.z.abs(),
                b: rc,
            },
            [
                Toward::Fixed(n),
                Toward::Axis {
                    o: P3::origin(),
                    z: V3::z(),
                    away,
                },
            ],
            r,
        )
    }

    /// A level circle of radius 6 about the z axis.
    fn level_circle() -> Curve {
        Curve::Circle {
            c: P3::new(0.0, 0.0, 14.0),
            x: V3::x(),
            y: V3::y(),
            r: 6.0,
        }
    }

    /// The round of a radius-5 cylinder's slanted top grown by a half, and of a hole's mouth.
    fn cases() -> [RollingBall; 2] {
        [
            between(5.0, 0.5, true).unwrap(),
            between(6.0, 1.0, false).unwrap(),
        ]
    }

    #[test]
    fn its_edges_lie_on_the_faces_and_its_sections_are_arcs() {
        for (s, radius) in cases().iter().zip([5.5, 5.0]) {
            let n = N.normalize();
            for i in 0..40 {
                let u = TAU * i as f64 / 40.0;
                let c = s.spine.point(u);
                let (a, z) = (s.point(u, 0.0), s.point(u, 1.0));
                assert!(((a - P3::new(0.0, 0.0, 14.0)).dot(&n) - s.r).abs() < tol::REL_FINE);
                assert!((z.x.hypot(z.y) - radius).abs() < tol::REL_FINE);
                for k in 0..2 {
                    let on = s.rail(k).point(u) - s.point(u, k as f64);
                    assert!(on.norm() < tol::REL_FINE, "rail {k} at {u}");
                }
                for j in 0..=8 {
                    let p = s.point(u, j as f64 / 8.0);
                    assert!(((p - c).norm() - s.r).abs() < tol::REL_FINE);
                    assert!((p - c).dot(&s.spine.tangent(u)).abs() < tol::REL_FINE);
                }
            }
        }
    }

    #[test]
    fn its_derivatives_are_its_differences() {
        let h = 0.1 * tol::TANGENT;
        for s in cases() {
            for (u, v) in [(0.3, 0.2), (1.7, 0.5), (3.9, 0.9), (5.5, 0.0), (2.2, 1.0)] {
                let d = s.d2(u, v);
                let at = |a: f64, b: f64| s.point(u + a * h, v + b * h).coords;
                let first = |a: f64, b: f64| (at(a, b) - at(-a, -b)) / (2.0 * h);
                let second =
                    |a: f64, b: f64| (at(a, b) - at(0.0, 0.0) * 2.0 + at(-a, -b)) / (h * h);
                let cross =
                    (at(1.0, 1.0) - at(1.0, -1.0) - at(-1.0, 1.0) + at(-1.0, -1.0)) / (4.0 * h * h);
                assert!((d[0] - at(0.0, 0.0)).norm() < tol::REL_FINE);
                for (name, got, want, near) in [
                    ("Su", d[1], first(1.0, 0.0), tol::REL_POINT),
                    ("Sv", d[2], first(0.0, 1.0), tol::REL_POINT),
                    ("Suu", d[3], second(1.0, 0.0), 10.0 * tol::REL_POINT),
                    ("Suv", d[4], cross, 10.0 * tol::REL_POINT),
                    ("Svv", d[5], second(0.0, 1.0), 10.0 * tol::REL_POINT),
                ] {
                    assert!((got - want).norm() < near, "{name} at {u} {v}");
                }
            }
        }
    }

    #[test]
    fn a_point_off_it_projects_to_its_foot() {
        for s in cases() {
            for (u, v, off) in [(0.4, 0.3, 0.1), (2.0, 0.7, -0.05), (4.4, 0.05, 0.2)] {
                let d = s.d2(u, v);
                let n = d[1].cross(&d[2]).normalize();
                let p = P3::from(d[0] + n * off);
                for hint in [Some((u, v)), None] {
                    let (pu, pv) = s.project(&p, hint);
                    assert!(
                        (pu - u).abs() < tol::REL && (pv - v).abs() < tol::REL,
                        "{pu} {pv}"
                    );
                }
                // The tube's distance is the offset, on the natural normal's side.
                assert!((s.tube_distance(&p) - off).abs() < tol::REL, "{u} {v}");
            }
        }
    }

    #[test]
    fn its_tubes_distance_is_the_nearest_sections() {
        let s = &cases()[0];
        for (i, p) in [
            P3::new(7.0, 1.0, 15.0),
            P3::new(0.1, -0.2, 14.0),
            P3::new(-3.0, 4.5, 13.2),
            P3::new(0.0, 0.0, 30.0),
            P3::new(4.9, 0.3, 14.9),
        ]
        .iter()
        .enumerate()
        {
            let brute = (0..20000)
                .map(|k| (s.spine.point(TAU * k as f64 / 20000.0) - p).norm())
                .fold(f64::INFINITY, f64::min)
                - s.r;
            let got = s.tube_distance(p);
            assert!(
                (got.abs() - brute.abs()).abs() < 10.0 * tol::REL_POINT,
                "{i}: {got} vs {brute}"
            );
        }
    }

    #[test]
    fn moved_mirrored_and_scaled_it_is_its_points_moved() {
        let turn = nalgebra::Rotation3::from_axis_angle(
            &nalgebra::Unit::new_normalize(V3::new(1.0, 2.0, 0.5)),
            0.7,
        )
        .into_inner();
        let mirror = nalgebra::Matrix3::from_diagonal(&V3::new(1.0, -1.0, 1.0));
        for m in [turn, turn * mirror, turn * 2.5, turn * mirror * 0.4] {
            let m = Affine {
                m,
                t: V3::new(3.0, -2.0, 1.0),
            };
            for s in cases() {
                let t = s.transformed(&m);
                for (u, v) in [(0.3, 0.2), (2.9, 0.5), (5.1, 1.0)] {
                    let want = m.point(&s.point(u, v));
                    assert!((t.point(u, v) - want).norm() < tol::REL_FINE * 100.0);
                    // Off it along its own normal: the tube's distance says which side.
                    let d = t.d2(u, v);
                    let p = P3::from(d[0] + d[1].cross(&d[2]).normalize() * 0.1 * t.r);
                    assert!((t.tube_distance(&p) - 0.1 * t.r).abs() < tol::REL);
                }
            }
        }
    }

    #[test]
    fn another_radius_is_its_offset() {
        for s in cases() {
            let grown = s.with_radius(s.r + 0.25).unwrap();
            for (u, v) in [(0.3, 0.0), (2.9, 0.5), (5.1, 1.0)] {
                let from = s.spine.point(u);
                let out = (s.point(u, v) - from).normalize();
                assert!((grown.point(u, v) - (s.point(u, v) + out * 0.25)).norm() < tol::REL_FINE);
            }
        }
    }

    #[test]
    fn its_spline_lies_within_a_billionth_of_its_size() {
        for s in cases() {
            let (u, v) = ((0.7, 0.7 + TAU), (0.0, 1.0));
            let fit = s.spline(u, v);
            let size = s.r + (s.round[0] - s.round[ROUND / 2]).norm();
            for i in 0..=90 {
                for j in 0..=7 {
                    let (a, b) = (u.0 + TAU * i as f64 / 90.0, j as f64 / 7.0);
                    assert!((fit.point(a, b) - s.point(a, b)).norm() <= tol::REL * size);
                }
            }
        }
    }

    #[test]
    fn it_projects_across_its_seam_and_whatever_the_hint() {
        for s in cases() {
            for (u, hint) in [
                (0.01, TAU - 0.02),
                (TAU - 0.01, 0.02),
                (0.01, 0.0),
                (1.0, 1.0 + PI),
                (4.0, 0.3),
            ] {
                let p = s.point(u, 0.4);
                let (pu, pv) = s.project(&p, Some((hint, 0.5)));
                assert!((pu - hint).abs() <= PI, "{pu} from {hint}");
                assert!((s.point(pu, pv) - p).norm() < tol::REL, "{u} from {hint}");
            }
            // Past either contact, round the ball: v beyond the strip's.
            let (c, e1, e2, theta) = s.frame(2.0);
            for past in [-0.2, theta + 0.2] {
                let p = c + (e1 * past.cos() + e2 * past.sin()) * s.r;
                let (pu, pv) = s.project(&p, None);
                assert!((pu - 2.0).abs() < tol::REL && (pv - past / theta).abs() < tol::REL);
            }
        }
    }

    #[test]
    fn its_distance_kinks_at_its_spine_and_between_its_ends_centres_of_curvature() {
        let s = &cases()[0];
        let (c, x, y, a, b) = conic(&s.spine).unwrap();
        let reach = (a * a - b * b) / a;
        assert!(
            s.kink_clearance(&s.spine.point(1.0), s.tube_distance(&s.spine.point(1.0))) < tol::REL
        );
        let within = c + x * (0.5 * reach) + x.cross(&y) * 2.0;
        assert!(s.kink_clearance(&within, s.tube_distance(&within)) < tol::REL);
        let beside = c + x * (0.5 * reach) + y * 0.3 + x.cross(&y) * 2.0;
        assert!((s.kink_clearance(&beside, s.tube_distance(&beside)) - 0.3).abs() < tol::REL);
        let beyond = c + x * (reach + 0.4);
        assert!((s.kink_clearance(&beyond, s.tube_distance(&beyond)) - 0.4).abs() < tol::REL);
        // On the surface: the ball's radius from the spine.
        assert!(
            (s.kink_clearance(&s.point(1.0, 0.5), s.tube_distance(&s.point(1.0, 0.5))) - s.r).abs()
                < tol::REL
        );
    }

    #[test]
    fn square_to_the_axis_it_is_a_torus_with_circles_for_edges() {
        let s = RollingBall::new(level_circle(), cases()[1].to.clone(), 1.0);
        // (The second case's plane leans: its contacts aren't square to this circle.)
        assert!(s.is_err());
        let mut to = cases()[1].to.clone();
        to[0] = Toward::Fixed(V3::z());
        let s = RollingBall::new(level_circle(), to, 1.0).unwrap();
        for k in 0..2 {
            assert!(matches!(s.rail(k), Curve::Circle { .. }), "rail {k}");
        }
        let Curve::Circle { c, r, .. } = s.rail(1) else {
            unreachable!()
        };
        assert!(
            (c - P3::new(0.0, 0.0, 14.0)).norm() < tol::REL_FINE && (r - 5.0).abs() < tol::REL_FINE
        );
        for (u, v) in [(0.3, 0.2), (4.0, 0.9)] {
            let p = s.point(u, v);
            let tube = (p.x.hypot(p.y) - 6.0).hypot(p.z - 14.0);
            assert!((tube - 1.0).abs() < tol::REL_FINE);
        }
    }

    #[test]
    fn its_splines_lie_on_it_over_part_of_a_turn_and_unfitted() {
        for s in cases() {
            let (u, v) = ((5.9, 6.9), (0.0, 1.0));
            let part = s.fitted(u, v, tol::REL * s.size()).unwrap();
            let rough = s.interpolated(u, v);
            for i in 0..=40 {
                for j in 0..=7 {
                    let (a, b) = (u.0 + i as f64 / 40.0, j as f64 / 7.0);
                    let p = s.point(a, b);
                    assert!((part.point(a, b) - p).norm() <= tol::REL * s.size());
                    assert!((rough.point(a, b) - p).norm() <= tol::REL * s.size());
                }
            }
        }
    }

    #[test]
    fn every_slant_and_width_that_is_a_surface_fits_to_a_billionth() {
        let mut made = 0;
        for tilt in [0.05f64, 0.4, 0.8, 1.2, 1.5] {
            for (rc, r, away) in [
                (5.0, 0.2, true),
                (5.0, 4.9, false),
                (9.0, 3.0, true),
                (0.6, 0.5, false),
            ] {
                let n = V3::new(tilt.sin(), 0.0, tilt.cos());
                let Ok(s) = leaning(n, rc, r, away) else {
                    continue;
                };
                made += 1;
                let whole = ((0.0, TAU), (0.0, 1.0));
                assert!(
                    s.fitted(whole.0, whole.1, tol::REL * s.size()).is_some(),
                    "tilt {tilt} rc {rc} r {r}"
                );
            }
        }
        assert!(made >= 12, "{made}");
    }

    #[test]
    fn a_wide_arcs_projection_runs_on_past_both_contacts() {
        // A plane 1.2 from square to the axis: an arc of 2.77 radians at the ellipse's end.
        let s = leaning(V3::new(1.2f64.sin(), 0.0, 1.2f64.cos()), 5.0, 0.5, false).unwrap();
        let (u, theta) = (0..ROUND)
            .map(|i| TAU * i as f64 / ROUND as f64)
            .map(|u| (u, s.angle(u)))
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        assert!(theta > 2.7, "{theta}");
        let (c, e1, e2, _) = s.frame(u);
        for past in [-0.15, theta + 0.15] {
            let p = c + (e1 * past.cos() + e2 * past.sin()) * s.r;
            let (_, pv) = s.project(&p, Some((u, 0.5)));
            assert!((pv - past / theta).abs() < tol::REL, "{pv} past {past}");
        }
    }

    #[test]
    fn a_fold_between_the_arcs_samples_is_refused() {
        // The spine's curvature passes inside the arc: a ball that wide folds there alone.
        let n = V3::new(1.0f64.sin(), 0.0, 1.0f64.cos());
        let tight = 5.0 * n.z;
        assert!(leaning(n, 5.0, 0.97 * tight, false).is_ok());
        assert_eq!(
            leaning(n, 5.0, 1.01 * tight, false).err(),
            Some("a rolling ball's surface folds")
        );
    }

    #[test]
    fn its_arcs_form_lies_on_it_with_exact_sections() {
        for s in cases() {
            for u in [(0.0, TAU), (5.9, 6.9)] {
                let strip = s.arcs(u).unwrap();
                assert_eq!((strip.du, strip.dv), (3, 2));
                for i in 0..=200 {
                    let t = u.0 + (u.1 - u.0) * i as f64 / 200.0;
                    for j in 0..=6 {
                        let p = strip.point(t, j as f64 / 6.0);
                        let (pu, pv) = s.project(&p, Some((t, 0.5)));
                        assert!((s.point(pu, pv) - p).norm() <= tol::REL * s.size());
                        assert!((-100.0 * tol::REL..=1.0 + 100.0 * tol::REL).contains(&pv));
                    }
                }
            }
        }
        // An arc near a half turn has no single rational piece.
        let wide = leaning(V3::new(1.45f64.sin(), 0.0, 1.45f64.cos()), 5.0, 0.5, false).unwrap();
        assert!(wide.arcs((0.0, TAU)).is_none());
    }

    #[test]
    fn a_spline_asked_for_again_is_the_one_kept() {
        let s = &cases()[0];
        let rect = ((0.0, TAU), (0.0, 1.0));
        let first = s.spline(rect.0, rect.1);
        assert_eq!(s.splines.lock().unwrap().len(), 1);
        assert_eq!(s.spline(rect.0, rect.1).cps, first.cps);
        assert!(s.arcs(rect.0).is_some() && s.arcs(rect.0).is_some());
        assert_eq!(s.splines.lock().unwrap().len(), 2);
        s.splines.lock().unwrap().pop();
        assert_eq!(s.splines.lock().unwrap().len(), 1);
        for k in 0..2 * SPLINES_KEPT {
            s.spline((0.0, 1.0 + k as f64 * 0.1), rect.1);
        }
        assert_eq!(s.splines.lock().unwrap().len(), SPLINES_KEPT);
        assert!(s.clone().splines.lock().unwrap().is_empty());
    }

    #[test]
    fn on_a_circles_axis_every_section_is_nearest() {
        let mut to = cases()[1].to.clone();
        to[0] = Toward::Fixed(V3::z());
        let s = RollingBall::new(level_circle(), to, 1.0).unwrap();
        let p = P3::new(0.0, 0.0, 17.0);
        assert!((s.tube_distance(&p).abs() - (45f64.sqrt() - 1.0)).abs() < tol::REL);
        assert!(s.kink_clearance(&p, s.tube_distance(&p)) < tol::REL);
    }

    #[test]
    fn what_is_no_surface_is_refused() {
        // Axes that aren't unit and square.
        let good = &cases()[0];
        let (c, x, y, a, b) = conic(&good.spine).unwrap();
        for (x, y) in [(x * 2.0, y), (x, (y + x * 0.1).normalize())] {
            let skew = Curve::Ellipse { c, x, y, a, b };
            assert_eq!(
                RollingBall::new(skew, good.to.clone(), 0.5).err(),
                Some("a rolling ball's centre runs round a curve with no square unit axes")
            );
        }
        // One at a margin when made is read back.
        let at = |tilt: f64| V3::new(tilt.sin(), 0.0, tilt.cos());
        let edge = (0..2000)
            .map(|i| 1.5 + 0.07 * i as f64 / 2000.0)
            .take_while(|&t| leaning(at(t), 5.0, 0.5, true).is_ok())
            .last()
            .unwrap();
        let past = leaning(at(edge + 0.07 / 2000.0), 5.0, 0.5, true);
        assert!(past.is_err());
        let s = leaning(at(edge), 5.0, 0.5, true).unwrap();
        let turned = s.transformed(&Affine {
            m: nalgebra::Rotation3::from_axis_angle(&V3::y_axis(), 0.3).into_inner(),
            t: V3::zeros(),
        });
        assert!(RollingBall::read(turned.spine.clone(), turned.to.clone(), turned.r).is_ok());
        // A plane a thousandth of a radian from lying along the axis: the contacts in line
        // at the ellipse's ends.
        let along = V3::new(1.0, 0.0, 0.5 * tol::TANGENT).normalize();
        assert_eq!(
            leaning(along, 5.0, 0.5, true).err(),
            Some("a rolling ball's contacts are in line")
        );
        // A centre whose distance from the axis varies.
        let off = RollingBall::new(
            Curve::Circle {
                c: P3::new(tol::REL_POINT, 0.0, 14.0),
                x: V3::x(),
                y: V3::y(),
                r: 6.0,
            },
            cases()[0].to.clone(),
            1.0,
        );
        assert!(off.is_err());
        // A ball that reaches past the axis its contact lies toward: its surface folds there.
        assert_eq!(
            between(2.0, 2.05, false).err(),
            Some("a rolling ball's surface folds")
        );
        // …which with its contact away from the axis is a surface.
        assert!(between(2.0, 2.05, true).is_ok());
        let good = &cases()[0];
        let with = |spine: Curve, to: [Toward; 2], r: f64| RollingBall::new(spine, to, r).err();
        assert_eq!(
            with(
                Curve::Line {
                    o: P3::origin(),
                    d: V3::x()
                },
                good.to.clone(),
                0.5
            ),
            Some("a rolling ball's centre runs round an ellipse or a circle")
        );
        for r in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(
                with(good.spine.clone(), good.to.clone(), r),
                Some("a rolling ball's surface isn't finite")
            );
        }
        let fixed = |n: V3| [Toward::Fixed(n), good.to[1].clone()];
        assert_eq!(
            with(good.spine.clone(), fixed(V3::zeros()), 0.5),
            Some("a rolling ball's contact has no direction")
        );
        assert_eq!(
            with(good.spine.clone(), fixed(V3::new(f64::NAN, 0.0, 1.0)), 0.5),
            Some("a rolling ball's contact has no direction")
        );
        // A plane the centre's ellipse doesn't lie along.
        assert_eq!(
            with(good.spine.clone(), fixed(V3::z()), 0.5),
            Some("a rolling ball's contacts aren't square to its centre's curve")
        );
        // Both contacts one way.
        let twice = [good.to[0].clone(), good.to[0].clone()];
        assert_eq!(
            with(good.spine.clone(), twice, 0.5),
            Some("a rolling ball's contacts are in line")
        );
        // A direction of any length is its unit.
        let long = RollingBall::new(good.spine.clone(), fixed(N * 7.0), 0.5).unwrap();
        assert!((long.point(1.0, 0.3) - good.point(1.0, 0.3)).norm() < tol::REL_FINE);
    }
}
