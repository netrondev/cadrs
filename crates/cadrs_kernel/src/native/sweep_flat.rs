//! The region a flat profile sweeps as it moves in its plane ([`sweep_profile`]).
//!
//! Its boundary lies on curves known in closed form: a corner's path, a side's envelope (the
//! point of the side that moves along it), the outline where the motion starts and ends. Of
//! each only the stretches no instant near their own covers are candidates: a corner while
//! one of its sides leads and the other trails, an envelope while it is exposed. The
//! candidates are cut where they cross or end on one another, and the pieces that meet at a
//! point are sorted round it: a piece whose outer side faces another's inner side is within
//! the sweep, and two that face one another's outer sides are on its boundary together or
//! not, which one point's test settles for all the pieces so joined.

use super::tol;
use crate::{Curve2, KernelError, Loop, PlanarStep, Profile, Region, Result};
use nalgebra::{Point2, Rotation2, Vector2};
use std::f64::consts::{PI, TAU};

type Q = Point2<f64>;
type W = Vector2<f64>;

/// How near its boundary a point of the profile counts as on it, not in it.
const ON: f64 = tol::CONFUSION;
/// How far off a candidate a point is tested for the profile passing over it.
const OFF: f64 = 1e2 * tol::POINT;
/// How near two points of candidates are one.
const SAME: f64 = tol::CONFUSION;
/// How far from a candidate the cubic fitted to it may lie.
const FIT: f64 = tol::CONFUSION;
/// How far a candidate's chords may lie from it where crossings are first looked for.
const FLAT: f64 = 1e3 * tol::POINT;

fn quarter(v: W) -> W {
    W::new(-v.y, v.x)
}

fn dir(a: f64) -> W {
    W::new(a.cos(), a.sin())
}

fn cross(a: W, b: W) -> f64 {
    a.x * b.y - a.y * b.x
}

fn failed(why: impl Into<String>) -> KernelError {
    KernelError::InvalidResult {
        op: "flat sweep",
        why: why.into(),
    }
}

/// A side of an outline, the material on its left.
#[derive(Clone, Copy, Debug)]
enum Side {
    Line {
        a: Q,
        b: Q,
    },
    /// About `c` from the angle `from` to `to`: counterclockwise where `to` is the greater.
    Arc {
        c: Q,
        r: f64,
        from: f64,
        to: f64,
    },
}

/// Where the angle `a` is along an arc from `from` to `to`, 0 to 1; None off it.
fn within(a: f64, from: f64, to: f64) -> Option<f64> {
    let span = (to - from).abs();
    let d = ((a - from) * (to - from).signum()).rem_euclid(TAU);
    (d <= span).then_some(d / span)
}

impl Side {
    fn point(&self, s: f64) -> Q {
        match self {
            Side::Line { a, b } => a + (b - a) * s,
            Side::Arc { c, r, from, to } => c + dir(from + (to - from) * s) * *r,
        }
    }

    /// The unit direction it runs in at s.
    fn along(&self, s: f64) -> W {
        match self {
            Side::Line { a, b } => (b - a).normalize(),
            Side::Arc { from, to, .. } => {
                quarter(dir(from + (to - from) * s)) * (to - from).signum()
            }
        }
    }

    /// The unit normal out of the material at s.
    fn out(&self, s: f64) -> W {
        let t = self.along(s);
        W::new(t.y, -t.x)
    }

    fn reversed(&self) -> Side {
        match *self {
            Side::Line { a, b } => Side::Line { a: b, b: a },
            Side::Arc { c, r, from, to } => Side::Arc {
                c,
                r,
                from: to,
                to: from,
            },
        }
    }

    /// Twice the area between it and the origin, signed by the way it runs.
    fn area2(&self) -> f64 {
        match self {
            Side::Line { a, b } => cross(a.coords, b.coords),
            Side::Arc { c, r, from, to } => {
                cross(c.coords, self.point(1.0) - self.point(0.0)) + r * r * (to - from)
            }
        }
    }

    fn distance(&self, x: &Q) -> f64 {
        match self {
            Side::Line { a, b } => {
                let ab = b - a;
                let s = ((x - a).dot(&ab) / ab.norm_squared()).clamp(0.0, 1.0);
                (a + ab * s - x).norm()
            }
            Side::Arc { c, r, from, to } => {
                let d = x - c;
                if within(d.y.atan2(d.x), *from, *to).is_some() {
                    (d.norm() - r).abs()
                } else {
                    (self.point(0.0) - x)
                        .norm()
                        .min((self.point(1.0) - x).norm())
                }
            }
        }
    }

    /// How many times the ray from `x` along `d` crosses it (its end left out).
    fn crossed(&self, x: &Q, d: &W) -> usize {
        match self {
            Side::Line { a, b } => {
                let ab = b - a;
                let den = cross(*d, ab);
                if den == 0.0 {
                    return 0;
                }
                let lam = cross(a - x, ab) / den;
                let mu = cross(a - x, *d) / den;
                usize::from(lam > 0.0 && (0.0..1.0).contains(&mu))
            }
            Side::Arc { c, r, from, to } => {
                let e = x - c;
                let (b, k) = (d.dot(&e), e.norm_squared() - r * r);
                let disc = b * b - k;
                if disc <= 0.0 {
                    return 0;
                }
                [-b - disc.sqrt(), -b + disc.sqrt()]
                    .iter()
                    .filter(|&&lam| {
                        let p = e + d * lam;
                        lam > 0.0 && within(p.y.atan2(p.x), *from, *to).is_some_and(|s| s < 1.0)
                    })
                    .count()
            }
        }
    }
}

/// Loops of sides, each closed, the material on their left.
struct Outline(Vec<Vec<Side>>);

impl Outline {
    fn sides(&self) -> impl Iterator<Item = &Side> {
        self.0.iter().flatten()
    }

    fn distance(&self, x: &Q) -> f64 {
        self.sides()
            .map(|s| s.distance(x))
            .fold(f64::INFINITY, f64::min)
    }

    fn inside(&self, x: &Q) -> bool {
        // (A slope no side of a drawing is likely to run at.)
        let d = dir(0.7345);
        self.sides().map(|s| s.crossed(x, &d)).sum::<usize>() % 2 == 1
    }

    /// The farthest it reaches from the origin.
    fn reach(&self) -> f64 {
        self.sides()
            .map(|s| match s {
                Side::Line { a, b } => a.coords.norm().max(b.coords.norm()),
                Side::Arc { c, r, .. } => c.coords.norm() + r,
            })
            .fold(0.0, f64::max)
    }
}

enum Step {
    Turn { c: W, a0: f64, a1: f64 },
    Slide { v0: W, v1: W },
}

/// Turns and slides at once, each even through the motion: x ↦ R(angle)·x + shift.
struct Motion {
    steps: Vec<Step>,
    /// The angle's rate, the same throughout.
    spin: f64,
    /// The most the shift's first, second and third rates come to.
    bounds: [f64; 3],
    /// A lead no greater than this is none (a side sliding along itself trails).
    still: f64,
    /// The one point all the turns are about, where nothing slides.
    pivot: Option<Q>,
}

/// The motion at an instant: its turn, its shift and the shift's first two rates.
struct Jet {
    turn: Rotation2<f64>,
    d: W,
    d1: W,
    d2: W,
}

impl Motion {
    fn new(mut steps: Vec<Step>, reach: f64) -> Self {
        let slides = steps
            .iter()
            .any(|s| matches!(s, Step::Slide { v0, v1 } if v0.norm() + v1.norm() > 0.0));
        let centres: Vec<W> = steps
            .iter()
            .filter_map(|s| match s {
                Step::Turn { c, .. } => Some(*c),
                Step::Slide { .. } => None,
            })
            .collect();
        let one = centres
            .first()
            .filter(|c| !slides && centres.iter().all(|o| (o - *c).norm() <= SAME));
        let pivot = one.map(|c| Q::from(*c));
        if let Some(c) = one {
            // Turns about one point are one turn, and past a whole one it sweeps no more.
            let (a0, a1) = steps.iter().fold((0.0, 0.0), |(a0, a1), s| match s {
                Step::Turn { a0: f, a1: t, .. } => (a0 + f, a1 + t),
                Step::Slide { .. } => (a0, a1),
            });
            let a1 = a0 + (a1 - a0).clamp(-TAU, TAU);
            steps = vec![Step::Turn { c: *c, a0, a1 }];
        }
        let spin = steps
            .iter()
            .map(|s| match s {
                Step::Turn { a0, a1, .. } => a1 - a0,
                Step::Slide { .. } => 0.0,
            })
            .sum::<f64>();
        let mut b = [0.0f64; 4];
        for s in &steps {
            match s {
                Step::Turn { c, a0, a1 } => {
                    let (w, far) = ((a1 - a0).abs(), b[0] + c.norm());
                    b = [
                        b[0] + 2.0 * c.norm(),
                        w * far + b[1],
                        w * w * far + 2.0 * w * b[1] + b[2],
                        w * w * w * far + 3.0 * w * w * b[1] + 3.0 * w * b[2] + b[3],
                    ];
                }
                Step::Slide { v0, v1 } => {
                    b[0] += v0.norm().max(v1.norm());
                    b[1] += (v1 - v0).norm();
                }
            }
        }
        Motion {
            steps,
            spin,
            bounds: [b[1], b[2], b[3]],
            still: tol::REL * (spin.abs() * reach + b[1]),
            pivot,
        }
    }

    fn jet(&self, t: f64) -> Jet {
        let (mut angle, mut d, mut d1, mut d2) = (0.0, W::zeros(), W::zeros(), W::zeros());
        for s in &self.steps {
            match s {
                Step::Turn { c, a0, a1 } => {
                    let (w, a) = (a1 - a0, a0 + (a1 - a0) * t);
                    let r = Rotation2::new(a);
                    let (arm, r1) = (r * (d - c), r * d1);
                    d2 = r * d2 + quarter(r1) * (2.0 * w) - arm * (w * w);
                    d1 = r1 + quarter(arm) * w;
                    d = arm + c;
                    angle += a;
                }
                Step::Slide { v0, v1 } => {
                    d += v0 + (v1 - v0) * t;
                    d1 += v1 - v0;
                }
            }
        }
        Jet {
            turn: Rotation2::new(angle),
            d,
            d1,
            d2,
        }
    }

    fn place(&self, t: f64, x: &Q) -> Q {
        let j = self.jet(t);
        Q::from(j.turn * x.coords + j.d)
    }

    fn unplace(&self, t: f64, p: &Q) -> Q {
        let j = self.jet(t);
        Q::from(j.turn.inverse() * (p.coords - j.d))
    }

    /// The rate of the profile's point x at t, in the profile's frame.
    fn rate(&self, t: f64, x: &Q) -> W {
        let j = self.jet(t);
        quarter(x.coords) * self.spin + j.turn.inverse() * j.d1
    }

    /// How fast that rate changes, the same at every point of the profile.
    fn rate_rate(&self, t: f64) -> W {
        let j = self.jet(t);
        let back = j.turn.inverse();
        back * j.d2 - quarter(back * j.d1) * self.spin
    }

    /// How fast the profile's boundary at x, facing `out`, moves outwards.
    fn lead(&self, t: f64, x: &Q, out: &W) -> f64 {
        out.dot(&self.rate(t, x))
    }

    /// Whether a lead is one: the boundary there moving outwards.
    fn leads(&self, lead: f64) -> bool {
        lead > self.still
    }
}

/// Whether the profile is over `p` at some instant: the point's way through the profile's
/// frame, walked no farther at a time than its distance from the outline.
fn covered(o: &Outline, m: &Motion, p: &Q) -> Result<bool> {
    /// The most steps a walk takes: one along the outline all the way has no answer.
    const MOST: usize = 1 << 22;
    let mut t = 0.0;
    for _ in 0..MOST {
        let x = m.unplace(t, p);
        let d = o.distance(&x);
        if d > ON && o.inside(&x) {
            return Ok(true);
        }
        let speed = m.spin.abs() * (x.coords.norm() + d) + m.bounds[0];
        if t >= 1.0 || speed <= 0.0 {
            return Ok(false);
        }
        t = (t + (d / speed).max(tol::REL)).min(1.0);
    }
    Err(failed("a point beside the boundary that rides the outline"))
}

/// The zeros in 0..1 of `h`, which changes no faster than `lip`: a stretch whose middle value
/// the bound keeps from zero has none.
fn roots(h: &dyn Fn(f64) -> f64, lip: f64) -> Result<Vec<f64>> {
    /// A stretch this short has one zero, where its ends' signs differ, or none.
    const LEAST: f64 = tol::DIFF_STEP_FINE;
    fn go(
        h: &dyn Fn(f64) -> f64,
        lip: f64,
        (a, b): (f64, f64),
        out: &mut Vec<f64>,
        left: &mut usize,
    ) -> Result<()> {
        let mid = 0.5 * (a + b);
        if h(mid).abs() > lip * 0.5 * (b - a) {
            return Ok(());
        }
        *left = left
            .checked_sub(1)
            .ok_or_else(|| failed("a contact that holds over a stretch of the motion"))?;
        if b - a > LEAST {
            go(h, lip, (a, mid), out, left)?;
            return go(h, lip, (mid, b), out, left);
        }
        let (mut a, mut b, ha) = (a, b, h(a));
        if ha * h(b) > 0.0 {
            return Ok(());
        }
        for _ in 0..60 {
            let mid = 0.5 * (a + b);
            if h(mid) * ha > 0.0 {
                a = mid;
            } else {
                b = mid;
            }
        }
        out.push(0.5 * (a + b));
        Ok(())
    }
    let (mut out, mut left) = (Vec::new(), 200_000);
    go(h, lip, (0.0, 1.0), &mut out, &mut left)?;
    out.dedup_by(|b, a| *b - *a < tol::REL);
    Ok(out)
}

/// The stretches of 0..1 between `cuts`.
fn spans(mut cuts: Vec<f64>) -> Vec<(f64, f64)> {
    cuts.extend([0.0, 1.0]);
    cuts.sort_by(f64::total_cmp);
    cuts.windows(2)
        .filter(|w| w[1] - w[0] > tol::REL)
        .map(|w| (w[0], w[1]))
        .collect()
}

/// What a candidate is of, and so its point and outer normal at each parameter.
#[derive(Clone, Debug)]
enum Kind {
    /// A side where the motion starts or ends, over the side's own parameter.
    Cap { side: Side, at: f64 },
    /// A corner's path over t; `out` lies between its sides' normals.
    Path { v: Q, out: W },
    /// A straight side's envelope over t.
    LineEnv { a: Q, along: W, out: W },
    /// An arc's over t: its normal is `sign` times the way from its centre, and `branch`
    /// says which of its two points moving along it.
    ArcEnv {
        c: Q,
        r: f64,
        sign: f64,
        branch: f64,
    },
}

#[derive(Clone, Debug)]
struct Piece {
    kind: Kind,
    lo: f64,
    hi: f64,
}

/// How far along a straight side from `a` the point moving along it is at t.
fn line_contact(m: &Motion, a: &Q, out: &W, t: f64) -> f64 {
    let j = m.jet(t);
    out.dot(&quarter(a.coords)) + (j.turn * out).dot(&j.d1) / m.spin
}

/// The way from an arc's centre to its point moving along it at t.
fn arc_contact(m: &Motion, c: &Q, branch: f64, t: f64) -> W {
    let w = m.rate(t, c);
    quarter(w.try_normalize(0.0).unwrap_or(w)) * branch
}

impl Piece {
    /// Its point and outer normal at x.
    fn at(&self, m: &Motion, x: f64) -> (Q, W) {
        match &self.kind {
            Kind::Cap { side, at } => (m.place(*at, &side.point(x)), m.jet(*at).turn * side.out(x)),
            Kind::Path { v, out } => {
                let r = m.jet(x).turn;
                let w = quarter(r * m.rate(x, v));
                let n = w.try_normalize(0.0).unwrap_or(r * out);
                (m.place(x, v), if n.dot(&(r * out)) < 0.0 { -n } else { n })
            }
            Kind::LineEnv { a, along, out } => (
                m.place(x, &(a + along * line_contact(m, a, out, x))),
                m.jet(x).turn * out,
            ),
            Kind::ArcEnv { c, r, sign, branch } => {
                let u = arc_contact(m, c, *branch, x);
                (m.place(x, &(c + u * *r)), m.jet(x).turn * (u * *sign))
            }
        }
    }

    fn point(&self, m: &Motion, x: f64) -> Q {
        self.at(m, x).0
    }

    /// Its rate along its parameter at x.
    fn rate(&self, m: &Motion, x: f64) -> W {
        let h = tol::DIFF_STEP;
        (self.point(m, x + h) - self.point(m, x - h)) / (2.0 * h)
    }

    /// Its parameters and points from `lo` to `hi`, the chords between them within `flat`.
    fn flat(&self, m: &Motion, (lo, hi): (f64, f64), flat: f64) -> Vec<(f64, Q)> {
        fn go(
            (p, m, flat): (&Piece, &Motion, f64),
            a: (f64, Q),
            b: (f64, Q),
            depth: usize,
            out: &mut Vec<(f64, Q)>,
        ) {
            let off = |s: f64| {
                let q = p.point(m, a.0 + (b.0 - a.0) * s);
                (q - (a.1 + (b.1 - a.1) * s)).norm()
            };
            if depth > 0 && (off(0.5) > flat || off(0.25) > flat || off(0.75) > flat) {
                let mid = 0.5 * (a.0 + b.0);
                let c = (mid, p.point(m, mid));
                go((p, m, flat), a, c, depth - 1, out);
                go((p, m, flat), c, b, depth - 1, out);
            } else {
                out.push(b);
            }
        }
        const FIRST: usize = 8;
        let at = |i: usize| {
            let x = lo + (hi - lo) * i as f64 / FIRST as f64;
            (x, self.point(m, x))
        };
        let mut out = vec![at(0)];
        for i in 0..FIRST {
            go((self, m, flat), at(i), at(i + 1), 24, &mut out);
        }
        out
    }

    /// Its parameter between `lo` and `hi` nearest `p`, from `from`, and how far off it is.
    fn nearest(&self, m: &Motion, (lo, hi): (f64, f64), from: f64, p: &Q) -> (f64, f64) {
        let mut x = from;
        for _ in 0..24 {
            let (gap, rate) = (self.point(m, x) - p, self.rate(m, x));
            let step = gap.dot(&rate) / rate.norm_squared().max(tol::TINY);
            let next = (x - step).clamp(lo, hi);
            if (next - x).abs() <= tol::EXACT * (hi - lo) {
                break;
            }
            x = next;
        }
        (x, (self.point(m, x) - p).norm())
    }
}

/// Every candidate of the swept region's boundary that no instant near its own covers.
fn candidates(o: &Outline, m: &Motion) -> Result<Vec<Piece>> {
    let [b1, b2, b3] = m.bounds;
    let spin = m.spin.abs();
    // A lead at a point of the profile changes no faster than this, a side's exposure than that.
    let lead_lip = spin * b1 + b2;
    let exposure_lip = 2.0 * spin * spin * b1 + 3.0 * spin * b2 + b3;
    let lead_roots = |x: Q, out: W| {
        let h = |t: f64| m.lead(t, &x, &out);
        // (Zero throughout: a side sliding along itself, which trails.)
        if (0..=8).all(|i| h(i as f64 / 8.0).abs() <= m.still) {
            return Ok(Vec::new());
        }
        roots(&h, lead_lip)
    };
    let mut pieces = Vec::new();
    for sides in &o.0 {
        for (i, side) in sides.iter().enumerate() {
            let next = &sides[(i + 1) % sides.len()];
            // The outline at the motion's ends, where it is left behind or pushed ahead.
            for (at, ahead) in [(0.0, false), (1.0, true)] {
                let lead = |s: f64| m.lead(at, &side.point(s), &side.out(s));
                let cuts = match side {
                    Side::Line { .. } => {
                        let (h0, h1) = (lead(0.0), lead(1.0));
                        if m.leads(h0) != m.leads(h1) && h0 != h1 {
                            vec![(h0 / (h0 - h1)).clamp(0.0, 1.0)]
                        } else {
                            vec![]
                        }
                    }
                    Side::Arc { c, from, to, .. } => {
                        let w = m.rate(at, c);
                        if w.norm() <= m.still {
                            vec![]
                        } else {
                            let a = w.y.atan2(w.x);
                            [a + PI / 2.0, a - PI / 2.0]
                                .iter()
                                .filter_map(|&a| within(a, *from, *to))
                                .collect()
                        }
                    }
                };
                for (lo, hi) in spans(cuts) {
                    if m.leads(lead(0.5 * (lo + hi))) == ahead {
                        let kind = Kind::Cap { side: *side, at };
                        pieces.push(Piece { kind, lo, hi });
                    }
                }
            }
            // The side's envelope, while its point moving along it is on it and exposed.
            let mut cuts = lead_roots(side.point(0.0), side.out(0.0))?;
            cuts.extend(lead_roots(side.point(1.0), side.out(1.0))?);
            match side {
                Side::Line { a, b } if spin > 0.0 => {
                    let (along, out, len) = (side.along(0.0), side.out(0.0), (b - a).norm());
                    let exposure = |t: f64| {
                        let j = m.jet(t);
                        -2.0 * m.spin * (j.turn * along).dot(&j.d1)
                            - (j.turn * out).dot(&j.d2)
                            - m.spin * m.spin * along.dot(&quarter(a.coords))
                    };
                    cuts.extend(roots(&exposure, exposure_lip)?);
                    for (lo, hi) in spans(cuts) {
                        let mid = 0.5 * (lo + hi);
                        let s = line_contact(m, a, &out, mid);
                        if s > 0.0 && s < len && exposure(mid) > 0.0 {
                            let kind = Kind::LineEnv { a: *a, along, out };
                            pieces.push(Piece { kind, lo, hi });
                        }
                    }
                }
                Side::Line { .. } => {}
                Side::Arc { c, r, from, to } => {
                    // (Its centre at rest throughout: it slides along itself, with no envelope.)
                    let rests = (0..=8).all(|i| m.rate(i as f64 / 8.0, c).norm() <= m.still);
                    let sign = (to - from).signum();
                    for branch in if rests { vec![] } else { vec![1.0, -1.0] } {
                        let exposure = |t: f64| {
                            let u = arc_contact(m, c, branch, t);
                            let spin = m.rate(t, c).dot(&quarter(u));
                            sign * ((spin + m.spin * r) * spin / r - u.dot(&m.rate_rate(t)))
                        };
                        // (No bound in closed form: four times the steepest of 512 chords.)
                        const CHORDS: usize = 512;
                        let lip = 4.0
                            * (0..CHORDS)
                                .map(|i| {
                                    let at = |i: usize| exposure(i as f64 / CHORDS as f64);
                                    (at(i + 1) - at(i)).abs() * CHORDS as f64
                                })
                                .fold(0.0, f64::max);
                        let mut cuts = cuts.clone();
                        cuts.extend(roots(&exposure, lip)?);
                        for (lo, hi) in spans(cuts) {
                            let mid = 0.5 * (lo + hi);
                            let u = arc_contact(m, c, branch, mid);
                            let on = within(u.y.atan2(u.x), *from, *to).is_some();
                            if on && exposure(mid) > 0.0 {
                                let kind = Kind::ArcEnv {
                                    c: *c,
                                    r: *r,
                                    sign,
                                    branch,
                                };
                                pieces.push(Piece { kind, lo, hi });
                            }
                        }
                    }
                }
            }
            // The corner after it, where it sticks out, while one side leads and one trails.
            let (v, na, nb) = (side.point(1.0), side.out(1.0), next.out(0.0));
            if cross(side.along(1.0), next.along(0.0)) > tol::ANGULAR {
                let mut cuts = lead_roots(v, na)?;
                cuts.extend(lead_roots(v, nb)?);
                for (lo, hi) in spans(cuts) {
                    let mid = 0.5 * (lo + hi);
                    if m.leads(m.lead(mid, &v, &na)) != m.leads(m.lead(mid, &v, &nb)) {
                        let kind = Kind::Path { v, out: na + nb };
                        pieces.push(Piece { kind, lo, hi });
                    }
                }
            }
        }
    }
    Ok(pieces)
}

/// The candidates' cuts: each one's parameters where another crosses it or ends on it.
fn cuts_of(pieces: &[Piece], m: &Motion) -> Vec<Vec<f64>> {
    let flats: Vec<Vec<(f64, Q)>> = pieces
        .iter()
        .map(|p| p.flat(m, (p.lo, p.hi), FLAT))
        .collect();
    let boxes: Vec<(Q, Q)> = flats
        .iter()
        .map(|f| {
            f.iter()
                .fold((f[0].1, f[0].1), |(lo, hi), (_, q)| (lo.inf(q), hi.sup(q)))
        })
        .collect();
    let apart = |a: &(Q, Q), b: &(Q, Q), by: f64| {
        a.0.x > b.1.x + by || b.0.x > a.1.x + by || a.0.y > b.1.y + by || b.0.y > a.1.y + by
    };
    let within_piece = |p: &Piece, x: f64| x > p.lo + tol::REL && x < p.hi - tol::REL;
    let mut cuts: Vec<Vec<f64>> = vec![Vec::new(); pieces.len()];
    let add = |cuts: &mut Vec<Vec<f64>>, i: usize, x: f64| {
        let near = |c: &f64| (pieces[i].point(m, *c) - pieces[i].point(m, x)).norm() < SAME;
        if !cuts[i].iter().any(near) {
            cuts[i].push(x);
        }
    };
    for a in 0..pieces.len() {
        for b in a..pieces.len() {
            if apart(&boxes[a], &boxes[b], FLAT) {
                continue;
            }
            for (i, wa) in flats[a].windows(2).enumerate() {
                let (a0, a1) = (wa[0].1, wa[1].1);
                for (j, wb) in flats[b].windows(2).enumerate() {
                    if a == b && j <= i + 1 {
                        continue;
                    }
                    let (b0, b1) = (wb[0].1, wb[1].1);
                    if apart(
                        &(a0.inf(&a1), a0.sup(&a1)),
                        &(b0.inf(&b1), b0.sup(&b1)),
                        FLAT,
                    ) {
                        continue;
                    }
                    let (da, db) = (a1 - a0, b1 - b0);
                    let den = cross(da, db);
                    if den == 0.0 {
                        continue;
                    }
                    let (s, u) = (cross(b0 - a0, db) / den, cross(b0 - a0, da) / den);
                    if !(0.0..=1.0).contains(&s) || !(0.0..=1.0).contains(&u) {
                        continue;
                    }
                    // Onto the curves themselves from the chords' crossing.
                    let (mut xa, mut xb) = (
                        wa[0].0 + (wa[1].0 - wa[0].0) * s,
                        wb[0].0 + (wb[1].0 - wb[0].0) * u,
                    );
                    let mut found = false;
                    for _ in 0..40 {
                        let gap = pieces[a].point(m, xa) - pieces[b].point(m, xb);
                        if gap.norm() < tol::REL_FINE {
                            found = true;
                            break;
                        }
                        let (ta, tb) = (pieces[a].rate(m, xa), pieces[b].rate(m, xb));
                        let den = cross(ta, tb);
                        if den.abs() < tol::DEGENERATE * ta.norm() * tb.norm() {
                            break;
                        }
                        xa -= cross(gap, tb) / den;
                        xb -= cross(gap, ta) / den;
                    }
                    let own = a == b && (xa - xb).abs() < tol::DIFF_STEP_FINE;
                    // (Two candidates along one curve cross nowhere: where one ends on the
                    // other is found below.)
                    let (ta, tb) = (pieces[a].rate(m, xa), pieces[b].rate(m, xb));
                    let touch = cross(ta, tb).abs() < tol::ANGULAR_POINT * ta.norm() * tb.norm();
                    if found
                        && !touch
                        && !own
                        && within_piece(&pieces[a], xa)
                        && within_piece(&pieces[b], xb)
                    {
                        add(&mut cuts, a, xa);
                        add(&mut cuts, b, xb);
                    }
                }
            }
        }
    }
    // A candidate that ends on another (two corners on one circle about the turn's centre:
    // their paths run along one another from there) cuts it there.
    for (a, pa) in pieces.iter().enumerate() {
        for end in [pa.lo, pa.hi] {
            let p = pa.point(m, end);
            for (b, pb) in pieces.iter().enumerate() {
                if a == b || apart(&(p, p), &boxes[b], FLAT) {
                    continue;
                }
                let near = flats[b].windows(2).min_by(|u, v| {
                    let d = |w: &[(f64, Q)]| {
                        Side::Line {
                            a: w[0].1,
                            b: w[1].1,
                        }
                        .distance(&p)
                    };
                    d(u).total_cmp(&d(v))
                });
                let Some(w) = near else {
                    continue;
                };
                let (x, off) = pb.nearest(m, (pb.lo, pb.hi), 0.5 * (w[0].0 + w[1].0), &p);
                if off < SAME && within_piece(pb, x) {
                    add(&mut cuts, b, x);
                }
            }
        }
    }
    cuts
}

/// A candidate between two of its cuts or ends.
struct Sub {
    piece: usize,
    lo: f64,
    hi: f64,
}

fn find(up: &mut [usize], mut i: usize) -> usize {
    while up[i] != i {
        up[i] = up[up[i]];
        i = up[i];
    }
    i
}

/// The swept region's boundary: its loops, each a run of pieces of candidates with the way
/// each is gone along (true for the way its parameter rises), the region on the left.
type Loops = Vec<Vec<(Sub, bool)>>;

fn boundary(o: &Outline, m: &Motion, pieces: &[Piece]) -> Result<Loops> {
    let mut cuts = cuts_of(pieces, m);
    let mut subs: Vec<Sub> = Vec::new();
    for (i, p) in pieces.iter().enumerate() {
        cuts[i].sort_by(f64::total_cmp);
        let mut lo = p.lo;
        for &x in cuts[i].iter().chain([&p.hi]) {
            subs.push(Sub {
                piece: i,
                lo,
                hi: x,
            });
            lo = x;
        }
    }
    let point = |s: &Sub, x: f64| pieces[s.piece].point(m, x);
    // The pieces' ends (a piece's first, then its last), and the points they gather at.
    let ends: Vec<Q> = subs
        .iter()
        .flat_map(|s| [point(s, s.lo), point(s, s.hi)])
        .collect();
    let mut node: Vec<usize> = (0..ends.len()).collect();
    for i in 0..ends.len() {
        for j in 0..i {
            if (ends[i] - ends[j]).norm() < SAME {
                let (a, b) = (find(&mut node, i), find(&mut node, j));
                node[a] = b;
            }
        }
    }
    let node: Vec<usize> = (0..ends.len()).map(|i| find(&mut node, i)).collect();
    // How far a piece gets from its ends: no piece at all under what counts as one point.
    let reach: Vec<f64> = subs
        .iter()
        .enumerate()
        .map(|(i, s)| (point(s, 0.5 * (s.lo + s.hi)) - ends[2 * i]).norm())
        .collect();
    let mut gone: Vec<bool> = subs
        .iter()
        .enumerate()
        .map(|(i, _)| node[2 * i] == node[2 * i + 1] && reach[i] < SAME)
        .collect();
    let mut inner = vec![false; subs.len()];
    // Two pieces along one curve between the same points are one, where they face one way;
    // facing opposite ways each is on the other's inner side.
    for i in 0..subs.len() {
        for j in 0..i {
            let alike = (node[2 * i], node[2 * i + 1]) == (node[2 * j], node[2 * j + 1])
                || (node[2 * i], node[2 * i + 1]) == (node[2 * j + 1], node[2 * j]);
            if gone[i] || gone[j] || !alike {
                continue;
            }
            let (si, sj) = (&subs[i], &subs[j]);
            let (mid, out) = pieces[si.piece].at(m, 0.5 * (si.lo + si.hi));
            let span = (sj.lo, sj.hi);
            let (x, off) = pieces[sj.piece].nearest(m, span, 0.5 * (sj.lo + sj.hi), &mid);
            if off < SAME {
                if out.dot(&pieces[sj.piece].at(m, x).1) > 0.0 {
                    gone[i] = true;
                } else {
                    inner[i] = true;
                    inner[j] = true;
                }
            }
        }
    }
    // Round each point, the pieces that end there in the order of their ways out of it.
    let mut up: Vec<usize> = (0..subs.len()).collect();
    let mut partner: Vec<Option<usize>> = vec![None; ends.len()];
    let mut at_node: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
    for e in 0..ends.len() {
        if !gone[e / 2] {
            at_node.entry(node[e]).or_default().push(e);
        }
    }
    for here in at_node.values() {
        let centre = ends[here[0]];
        // (A circle about the point small beside every piece that ends there.)
        let rho = here
            .iter()
            .map(|&e| reach[e / 2])
            .fold(10.0 * FLAT, f64::min)
            * 0.25;
        // Each piece's way out (where it crosses the circle), and whether its outer side
        // is to the left of that way.
        let mut ways: Vec<(f64, bool, usize)> = here
            .iter()
            .map(|&e| {
                let s = &subs[e / 2];
                let (mut near, mut far) = if e % 2 == 0 {
                    (s.lo, 0.5 * (s.lo + s.hi))
                } else {
                    (s.hi, 0.5 * (s.lo + s.hi))
                };
                for _ in 0..50 {
                    let mid = 0.5 * (near + far);
                    if (point(s, mid) - centre).norm() < rho {
                        near = mid;
                    } else {
                        far = mid;
                    }
                }
                let (p, out) = pieces[s.piece].at(m, far);
                let way = p - centre;
                (way.y.atan2(way.x), cross(way, out) > 0.0, e)
            })
            .collect();
        ways.sort_by(|a, b| a.0.total_cmp(&b.0));
        let n = ways.len();
        for i in 0..n {
            let (_, left, e) = ways[i];
            // The piece across the wedge its outer side faces, and whether that one's does.
            let (_, other_left, f) = ways[if left { (i + 1) % n } else { (i + n - 1) % n }];
            if f != e && other_left != left {
                partner[e] = Some(f);
                let (a, b) = (find(&mut up, e / 2), find(&mut up, f / 2));
                up[a] = b;
            } else {
                inner[e / 2] = true;
            }
        }
    }
    // A set of pieces joined so with none on another's inner side: one point's test.
    let class: Vec<usize> = (0..subs.len()).map(|i| find(&mut up, i)).collect();
    let mut dropped = vec![false; subs.len()];
    for (i, &c) in class.iter().enumerate() {
        dropped[c] |= inner[i];
    }
    for i in 0..subs.len() {
        if class[i] == i && !dropped[i] && !gone[i] {
            let s = &subs[i];
            let (p, out) = pieces[s.piece].at(m, 0.5 * (s.lo + s.hi));
            dropped[i] = covered(o, m, &(p + out * OFF.min(0.25 * reach[i])))?;
        }
    }
    let kept: Vec<bool> = (0..subs.len())
        .map(|i| !gone[i] && !dropped[class[i]])
        .collect();
    // The kept pieces chained, each gone along with the region on its left.
    let forward: Vec<bool> = subs
        .iter()
        .map(|s| {
            let mid = 0.5 * (s.lo + s.hi);
            cross(pieces[s.piece].at(m, mid).1, pieces[s.piece].rate(m, mid)) > 0.0
        })
        .collect();
    let mut used = vec![false; subs.len()];
    let mut subs: Vec<Option<Sub>> = subs.into_iter().map(Some).collect();
    let mut loops = Vec::new();
    for first in 0..subs.len() {
        if !kept[first] || used[first] {
            continue;
        }
        let (mut at, mut run) = (first, Vec::new());
        loop {
            used[at] = true;
            let sub = subs[at]
                .take()
                .ok_or_else(|| failed("a piece in two loops"))?;
            run.push((sub, forward[at]));
            let last = 2 * at + usize::from(forward[at]);
            let next = partner[last].ok_or_else(|| failed("the region's boundary is open"))?;
            // (The next piece starts where this one ends: at its first end where it is gone
            // along forwards.)
            if !kept[next / 2] || (next % 2 == 0) != forward[next / 2] {
                return Err(failed("the region's boundary turns back on itself"));
            }
            at = next / 2;
            if at == first {
                break;
            }
            if used[at] {
                return Err(failed("the region's boundary crosses itself"));
            }
        }
        loops.push(run);
    }
    Ok(loops)
}

/// A piece of the boundary as a profile's curve from `from` to `to` of its parameter.
fn curve_of(p: &Piece, m: &Motion, (from, to): (f64, f64)) -> Result<Curve2> {
    let (a, b) = (p.point(m, from), p.point(m, to));
    let line = Curve2::Line { a, b, source: None };
    let about = |c: Q, sweep: f64| {
        let arm = a - c;
        Curve2::Arc {
            center: c,
            radius: arm.norm(),
            start_angle: arm.y.atan2(arm.x),
            sweep,
            source: None,
        }
    };
    match &p.kind {
        Kind::Cap {
            side: Side::Line { .. },
            ..
        } => Ok(line),
        Kind::Cap {
            side: Side::Arc {
                c, from: f, to: t, ..
            },
            at,
        } => Ok(about(m.place(*at, c), (t - f) * (to - from))),
        // Slides alone carry every point along a straight line, turns about one point along a
        // circle about it.
        _ if m.spin == 0.0 => Ok(line),
        _ if let Some(c) = m.pivot => Ok(about(c, m.spin * (to - from))),
        _ => {
            // A cubic through its points, as many as keep it within [`FIT`].
            const MOST: usize = 1 << 14;
            let flat = |q: Q| super::math::P3::new(q.x, q.y, 0.0);
            let mut n = 8;
            while n <= MOST {
                let at = |i: f64| flat(p.point(m, from + (to - from) * i / n as f64));
                let pts: Vec<super::math::P3> = (0..=n).map(|i| at(i as f64)).collect();
                let mut params = vec![0.0];
                for w in pts.windows(2) {
                    params.push(params[params.len() - 1] + (w[1] - w[0]).norm());
                }
                let c = super::nurbs::NurbsCurve::interpolate(&pts, &params, 3, None, None);
                // How far the candidate's point between two of them is from the cubic.
                let off = |i: usize| {
                    let (q, mut u) = (at(i as f64 + 0.5), 0.5 * (params[i] + params[i + 1]));
                    for _ in 0..3 {
                        let (on, rate) = c.ders1(u);
                        let step = (on - q).dot(&rate) / rate.norm_squared().max(tol::TINY);
                        u = (u - step).clamp(params[i], params[i + 1]);
                    }
                    (c.point(u) - q).norm()
                };
                if (0..n).all(|i| off(i) <= FIT) {
                    return Ok(Curve2::Spline {
                        degree: c.degree,
                        knots: c.knots.clone(),
                        poles: c.cps.iter().map(|h| Q::new(h.x / h.w, h.y / h.w)).collect(),
                        weights: vec![],
                        source: None,
                    });
                }
                n *= 2;
            }
            Err(failed("a curve of the boundary that no cubic follows"))
        }
    }
}

/// The profile's regions as one outline, in the plane's coordinates.
fn outline_of(profile: &Profile) -> Result<Outline> {
    let unsupported =
        || KernelError::Unsupported("sweeping a profile of curves other than lines and arcs");
    let mut loops = Vec::new();
    for region in &profile.regions {
        for (hole, lp) in
            std::iter::once((false, &region.outer)).chain(region.holes.iter().map(|h| (true, h)))
        {
            let mut sides = Vec::new();
            for c in &lp.curves {
                match *c {
                    Curve2::Line { a, b, .. } => {
                        if (b - a).norm() > SAME {
                            sides.push(Side::Line { a, b });
                        }
                    }
                    Curve2::Arc {
                        center,
                        radius,
                        start_angle,
                        sweep,
                        ..
                    } => {
                        if radius * sweep.abs() > SAME {
                            sides.push(Side::Arc {
                                c: center,
                                r: radius,
                                from: start_angle,
                                to: start_angle + sweep,
                            });
                        }
                    }
                    Curve2::Circle { center, radius, .. } => {
                        for from in [0.0, PI] {
                            sides.push(Side::Arc {
                                c: center,
                                r: radius.abs(),
                                from,
                                to: from + PI,
                            });
                        }
                    }
                    _ => return Err(unsupported()),
                }
            }
            let open = (0..sides.len()).any(|i| {
                let next = &sides[(i + 1) % sides.len()];
                (sides[i].point(1.0) - next.point(0.0)).norm() > tol::LOOP_GAP
            });
            if open {
                return Err(KernelError::Unsupported(
                    "sweeping a profile whose loops are open",
                ));
            }
            if sides.is_empty() {
                continue;
            }
            // The material on the left: an outer loop counterclockwise, a hole clockwise.
            let area: f64 = sides.iter().map(Side::area2).sum();
            if (area < 0.0) != hole {
                sides.reverse();
                for s in sides.iter_mut() {
                    *s = s.reversed();
                }
            }
            loops.push(sides);
        }
    }
    if loops.is_empty() {
        return Err(unsupported());
    }
    Ok(Outline(loops))
}

/// The region `profile`'s regions sweep as they move in their plane by `steps`: turns about
/// points of the plane (right-handed about its normal) and slides in it, applied one after
/// another at each instant as [`crate::SolidMotion::Planar`]'s are, each even through the
/// motion.
///
/// Returns a profile on the same plane: the outline's own lines and arcs where the motion
/// starts and ends, and between them the corners' paths and the sides' envelopes (lines under
/// slides alone, arcs under turns about one point, else cubics within 1e-7 mm of them).
///
/// Errors: [`KernelError::Unsupported`] for a profile with curves other than lines, arcs and
/// circles or with a loop that doesn't close; [`KernelError::InvalidResult`] where the
/// boundary found doesn't close.
pub fn sweep_profile(profile: &Profile, steps: &[PlanarStep]) -> Result<Profile> {
    let plane = profile.plane;
    let (ex, ey) = (plane.x_dir.into_inner(), plane.y_dir().into_inner());
    let o = outline_of(profile)?;
    let steps: Vec<Step> = steps
        .iter()
        .map(|s| match *s {
            PlanarStep::Turn { about, from, to } => {
                let d = about - plane.origin;
                Step::Turn {
                    c: W::new(d.dot(&ex), d.dot(&ey)),
                    a0: from,
                    a1: to,
                }
            }
            PlanarStep::Slide { from, to } => Step::Slide {
                v0: W::new(from.dot(&ex), from.dot(&ey)),
                v1: W::new(to.dot(&ex), to.dot(&ey)),
            },
        })
        .collect();
    let m = Motion::new(steps, o.reach());
    let pieces = candidates(&o, &m)?;
    let loops = boundary(&o, &m, &pieces)?;
    // Each loop's curves and its area; the loops round a region run counterclockwise.
    let mut outers: Vec<(Loop, f64, Vec<Q>)> = Vec::new();
    let mut holes: Vec<(Loop, Q)> = Vec::new();
    for run in &loops {
        let mut curves = Vec::new();
        let mut chords: Vec<Q> = Vec::new();
        for (s, forward) in run {
            let p = &pieces[s.piece];
            let span = if *forward { (s.lo, s.hi) } else { (s.hi, s.lo) };
            curves.push(curve_of(p, &m, span)?);
            let mut pts: Vec<Q> = p
                .flat(&m, (s.lo, s.hi), FLAT)
                .into_iter()
                .map(|(_, q)| q)
                .collect();
            if !*forward {
                pts.reverse();
            }
            chords.extend(&pts[..pts.len() - 1]);
        }
        let area: f64 = (0..chords.len())
            .map(|i| cross(chords[i].coords, chords[(i + 1) % chords.len()].coords))
            .sum::<f64>()
            * 0.5;
        if area > 0.0 {
            outers.push((Loop { curves }, area, chords));
        } else {
            holes.push((Loop { curves }, chords[0]));
        }
    }
    if outers.is_empty() {
        return Err(failed("the swept region has no outer boundary"));
    }
    // A hole goes to the smallest region round it.
    outers.sort_by(|a, b| a.1.total_cmp(&b.1));
    let holds = |chords: &[Q], q: &Q| {
        let ray = dir(0.7345);
        let n = chords.len();
        (0..n)
            .map(|i| {
                Side::Line {
                    a: chords[i],
                    b: chords[(i + 1) % n],
                }
                .crossed(q, &ray)
            })
            .sum::<usize>()
            % 2
            == 1
    };
    let mut regions: Vec<Region> = outers
        .iter()
        .map(|(lp, _, _)| Region {
            outer: lp.clone(),
            holes: vec![],
            source: None,
        })
        .collect();
    for (lp, q) in holes {
        let i = outers
            .iter()
            .position(|(_, _, chords)| holds(chords, &q))
            .ok_or_else(|| failed("a hole of the swept region outside it"))?;
        regions[i].holes.push(lp);
    }
    Ok(Profile::new(plane, regions))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn polygon(pts: &[(f64, f64)]) -> Vec<Side> {
        (0..pts.len())
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
                Side::Line {
                    a: Q::new(a.0, a.1),
                    b: Q::new(b.0, b.1),
                }
            })
            .collect()
    }

    /// The area the loops enclose, by their pieces' own points.
    fn area(m: &Motion, pieces: &[Piece], loops: &Loops) -> f64 {
        loops
            .iter()
            .flatten()
            .map(|(s, forward)| {
                let pts = pieces[s.piece].flat(m, (s.lo, s.hi), tol::REL);
                let sum: f64 = pts
                    .windows(2)
                    .map(|w| cross(w[0].1.coords, w[1].1.coords))
                    .sum();
                if *forward { 0.5 * sum } else { -0.5 * sum }
            })
            .sum()
    }

    fn swept(o: &Outline, steps: Vec<Step>) -> f64 {
        let m = Motion::new(steps, o.reach());
        let pieces = candidates(o, &m).unwrap();
        let loops = boundary(o, &m, &pieces).unwrap();
        area(&m, &pieces, &loops)
    }

    #[test]
    fn a_square_turned_about_its_centre() {
        let o = Outline(vec![polygon(&[
            (-1.0, -1.0),
            (1.0, -1.0),
            (1.0, 1.0),
            (-1.0, 1.0),
        ])]);
        let turn = |a: f64| {
            vec![Step::Turn {
                c: W::zeros(),
                a0: 0.0,
                a1: a,
            }]
        };
        // Four corners' arcs of 60° at √2, and between them the start's and the end's sides.
        let wanted = 4.0 * PI / 3.0 + 4.0 * (1.0 - 1.0 / 3f64.sqrt());
        assert!((swept(&o, turn(PI / 3.0)) - wanted).abs() < tol::POINT);
        // Its corners' paths run along one another past a quarter turn, and round a whole one.
        for a in [2.0, PI, TAU, -TAU, 9.0] {
            assert!(
                (swept(&o, turn(a)) - TAU).abs() < tol::POINT,
                "a turn of {a}"
            );
        }
    }

    #[test]
    fn a_rectangle_slid_along_its_own_side() {
        let o = Outline(vec![polygon(&[
            (0.0, 0.0),
            (4.0, 0.0),
            (4.0, 3.0),
            (0.0, 3.0),
        ])]);
        let slide = |x: f64, y: f64| {
            vec![Step::Slide {
                v0: W::zeros(),
                v1: W::new(x, y),
            }]
        };
        assert!((swept(&o, slide(10.0, 0.0)) - 42.0).abs() < tol::POINT);
        assert!((swept(&o, slide(0.0, -5.0)) - 32.0).abs() < tol::POINT);
        // Askew: the rectangle and the two parallelograms its leading sides sweep.
        assert!((swept(&o, slide(10.0, 5.0)) - (12.0 + 30.0 + 20.0)).abs() < tol::POINT);
    }

    #[test]
    fn a_disc_slid_while_it_turns() {
        let arc = |from: f64, to: f64| Side::Arc {
            c: Q::new(1.0, 0.0),
            r: 3.0,
            from,
            to,
        };
        let o = Outline(vec![vec![arc(0.0, PI), arc(PI, TAU)]]);
        let steps = vec![
            Step::Turn {
                c: W::new(1.0, 0.0),
                a0: 0.0,
                a1: 2.0,
            },
            Step::Slide {
                v0: W::zeros(),
                v1: W::new(30.0, 15.0),
            },
        ];
        let wanted = PI * 9.0 + 6.0 * (30f64 * 30.0 + 15.0 * 15.0).sqrt();
        assert!((swept(&o, steps) - wanted).abs() < tol::POINT);
    }
}
