//! A sheet of a moving body's sweep as a surface of its own, evaluated from the body and the
//! motion with no fit between (arXiv 1305.7351, appendix E).

use super::curve::Curve;
use super::math::*;
use super::nurbs::{H, NurbsSurface};
use super::surface::{D2, Surface};
use super::sweep_tube::{Jet, Motion, jet_kept, mv};
use super::tol;
use crate::RigidStep;
use std::sync::Arc;

/// What makes a sheet ([`Swept::made`]).
pub(crate) enum Made<'a> {
    Edge(&'a Curve),
    Face(&'a Surface),
}

#[derive(Debug, Clone, PartialEq)]
enum Of {
    Edge(Curve),
    Face(Box<Chart>),
}

/// A sheet of a body's sweep under a rigid motion, v the motion's parameter: an edge's path
/// `R(t)·e(s) + d(t)`, u the edge's parameter; or a face's contact, the face's points that
/// move along it then, u the face's u or v ([`Chart`]).
#[derive(Debug, Clone, PartialEq)]
pub struct Swept {
    steps: Arc<[RigidStep]>,
    of: Of,
    /// The box of (u, v) it is asked over.
    over: ((f64, f64), (f64, f64)),
    /// How near its B-spline ([`Swept::spline`]) keeps to it.
    fit: f64,
    /// A B-spline near it over the same parameters, where one was fitted: a foot on the
    /// sheet is looked for from the foot on this.
    seed: Option<Surface>,
}

impl Swept {
    /// (For the sweep's replay: all of it but the motion's steps.)
    pub(super) fn write(&self, w: &mut super::bodyio::W) {
        let ((a, b), (c, d)) = self.over;
        w.fs(&[a, b, c, d, self.fit]);
        w.u8(self.seed.is_some() as u8);
        if let Some(s) = &self.seed {
            w.surface(s);
        }
        match &self.of {
            Of::Edge(c) => {
                w.u8(0);
                w.curve(c);
            }
            Of::Face(c) => {
                w.u8(1);
                w.surface(&c.surf);
                w.u8(c.sense as u8);
                w.u8(c.by_u as u8);
                w.fs(&[c.lo.x, c.lo.y, c.span.x, c.span.y, c.reach.0, c.reach.1]);
                w.u32(c.seeds.len());
                for s in &c.seeds {
                    w.u8(s.is_some() as u8);
                    w.f(s.unwrap_or(0.0));
                }
                w.u32(c.slopes.len());
                for s in &c.slopes {
                    w.fs(s);
                }
                w.u32(c.have.len());
                for (q, x) in &c.have {
                    w.fs(&[q.x, q.y, *x]);
                }
            }
        }
    }

    pub(super) fn read(
        r: &mut super::bodyio::Rd,
        steps: &Arc<[RigidStep]>,
    ) -> Result<Self, String> {
        let over = ((r.f()?, r.f()?), (r.f()?, r.f()?));
        let fit = r.f()?;
        let seed = if r.bool()? { Some(r.surface()?) } else { None };
        let of = if r.bool()? {
            let surf = r.surface()?;
            let (sense, by_u) = (r.bool()?, r.bool()?);
            let (lo, span) = (P2::new(r.f()?, r.f()?), V2::new(r.f()?, r.f()?));
            let reach = (r.f()?, r.f()?);
            let seeds = (0..r.u32()?)
                .map(|_| {
                    let is = r.bool()?;
                    let x = r.f()?;
                    Ok(is.then_some(x))
                })
                .collect::<Result<_, String>>()?;
            let slopes = (0..r.u32()?)
                .map(|_| Ok([r.f()?, r.f()?]))
                .collect::<Result<_, String>>()?;
            let have = (0..r.u32()?)
                .map(|_| Ok((P2::new(r.f()?, r.f()?), r.f()?)))
                .collect::<Result<_, String>>()?;
            Of::Face(Box::new(Chart {
                surf,
                sense,
                by_u,
                lo,
                span,
                seeds,
                slopes,
                have,
                reach,
            }))
        } else {
            Of::Edge(r.curve()?)
        };
        Ok(Self {
            steps: steps.clone(),
            of,
            over,
            fit,
            seed,
        })
    }

    /// The path of `edge` under `steps` over a box of (s, t), its B-spline within `fit`.
    pub(crate) fn edge(
        steps: &Arc<[RigidStep]>,
        edge: Curve,
        over: ((f64, f64), (f64, f64)),
        fit: f64,
    ) -> Swept {
        Swept {
            steps: steps.clone(),
            of: Of::Edge(edge),
            over,
            fit,
            seed: None,
        }
    }

    /// A face's contact under `steps` over its chart's box, its B-spline within `fit`; `seed`
    /// a B-spline near it over the chart's parameters.
    pub(crate) fn face(
        steps: &Arc<[RigidStep]>,
        chart: Chart,
        fit: f64,
        seed: Option<NurbsSurface>,
    ) -> Swept {
        let (lo, hi) = (chart.lo, chart.lo + chart.span);
        Swept {
            steps: steps.clone(),
            of: Of::Face(Box::new(chart)),
            over: ((lo.x, hi.x), (lo.y, hi.y)),
            fit,
            seed: seed.map(|s| Surface::Nurbs(Arc::new(s))),
        }
    }

    /// The parameters of the sheet's point nearest `p`, from the seed's nearest (sought from
    /// `hint`); None of a sheet with no seed.
    pub(crate) fn foot(&self, p: &P3, hint: Option<(f64, f64)>) -> Option<(f64, f64)> {
        /// Steps onto the sheet from the seed's foot, which is within the seed's fit of it.
        const STEPS: usize = 6;
        /// Halvings of a step that ends farther from the point than it began.
        const HALVINGS: usize = 3;
        let ((u0, u1), (t0, t1)) = self.over;
        // Within the sheet's box: the seed's foot of a point off its rim may be anywhere
        // (the boat's face 1413: at u 21235 and t 229, where the sheet is 1e20 away, and
        // the cell's boundary was laid through it).
        let within = |x: f64, lo: f64, hi: f64| match x.is_finite() {
            true => x.clamp(lo, hi),
            false => 0.5 * (lo + hi),
        };
        let (u, t) = self.seed.as_ref()?.project(p, hint);
        let (mut u, mut t) = (within(u, u0, u1), within(t, t0, t1));
        // Gauss–Newton, by the sheet's first derivatives alone: the second cost three firsts.
        let (mut at, mut su, mut st) = self.d1(u, t);
        let mut off = (at - p).norm_squared();
        for _ in 0..STEPS {
            let r = at - p;
            let (a, b, c) = (su.norm_squared(), su.dot(&st), st.norm_squared());
            let Some((du, dt)) = solve2(a, b, b, c, -r.dot(&su), -r.dot(&st)) else {
                break;
            };
            // (Do not return the far end of a step that ends farther off: by a fold, where
            // the sheet's two rates all but line up, the step runs to the box's rim, and a
            // cut curve fitted through such a foot left its face.)
            let mut scale = 1.0;
            let mut nearer = None;
            for _ in 0..HALVINGS {
                let (nu, nt) = (
                    (u + scale * du).clamp(u0, u1),
                    (t + scale * dt).clamp(t0, t1),
                );
                let next = self.d1(nu, nt);
                let here = (next.0 - p).norm_squared();
                if here < off {
                    nearer = Some((nu, nt, next, here));
                    break;
                }
                scale *= 0.5;
            }
            let Some((nu, nt, next, here)) = nearer else {
                break;
            };
            let still = (nu - u).abs() + (nt - t).abs() < tol::REL_FINE * (1.0 + u.abs() + t.abs());
            (u, t, (at, su, st), off) = (nu, nt, next, here);
            if still {
                break;
            }
        }
        Some((u, t))
    }

    /// The surface's point.
    pub fn point(&self, u: f64, t: f64) -> P3 {
        match &self.of {
            Of::Edge(edge) => {
                let j = jet_kept(&self.steps, t, false);
                P3::from(mv(&j.r[0], &edge.point(u).coords) + j.d[0])
            }
            Of::Face(chart) => {
                let j = jet_kept(&self.steps, t, false);
                let (other, found) = chart.other_at(&j, u, t);
                // (No contact found there: the B-spline's point, within its fit of one.)
                if let (false, Some(seed)) = (found, &self.seed) {
                    return seed.eval(u, t);
                }
                let (a, b) = chart.uv(u, other);
                let p = P3::from(mv(&j.r[0], &chart.surf.eval(a, b).coords) + j.d[0]);
                // (`CADRS_SWEEP_DEBUG`: a point that is no number or nowhere near, a dozen
                // times.)
                if !(p.coords.norm() <= tol::SIZE) && crate::native::env_flag!("CADRS_SWEEP_DEBUG")
                {
                    static TOLD: std::sync::atomic::AtomicUsize =
                        std::sync::atomic::AtomicUsize::new(0);
                    if TOLD.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 12 {
                        eprintln!(
                            "    a contact's point at ({u}, {t}) over {:?} is {p:?}: the other parameter {other} (found {found}, sought from {:?}, within {:?}), the face's ({a}, {b}), its point {:?}, the place's shift {:?}",
                            self.over,
                            chart.seed(u, t),
                            chart.reach,
                            chart.surf.eval(a, b),
                            j.d[0]
                        );
                    }
                }
                p
            }
        }
    }

    /// The point and its first derivatives: S, Su, St.
    pub fn d1(&self, u: f64, t: f64) -> (P3, V3, V3) {
        match &self.of {
            Of::Edge(edge) => {
                let j = jet_kept(&self.steps, t, false);
                let (e, e1) = edge.d1(u);
                (
                    P3::from(mv(&j.r[0], &e.coords) + j.d[0]),
                    mv(&j.r[0], &e1),
                    mv(&j.r[1], &e.coords) + j.d[1],
                )
            }
            Of::Face(chart) => {
                let j = jet_kept(&self.steps, t, true);
                let (other, found) = chart.other_at(&j, u, t);
                if let (false, Some(seed)) = (found, &self.seed) {
                    return seed.d1(u, t);
                }
                let (a, b) = chart.uv(u, other);
                let Some(l) = lead_at(&chart.surf, chart.sense, &j, a, b) else {
                    let p = chart.surf.eval(a, b);
                    return (
                        P3::from(mv(&j.r[0], &p.coords) + j.d[0]),
                        V3::zeros(),
                        mv(&j.r[1], &p.coords) + j.d[1],
                    );
                };
                // The other parameter's slopes, the lead staying zero.
                let (fw, fo, sw, so) = match chart.by_u {
                    true => (l.slopes[0], l.slopes[1], l.d[1], l.d[2]),
                    false => (l.slopes[1], l.slopes[0], l.d[2], l.d[1]),
                };
                let (ow, ot) = match fo.abs() > f64::MIN_POSITIVE {
                    true => (-fw / fo, -l.slopes[2] / fo),
                    false => (0.0, 0.0),
                };
                (
                    P3::from(mv(&j.r[0], &l.d[0]) + j.d[0]),
                    mv(&j.r[0], &(sw + so * ow)),
                    mv(&j.r[1], &l.d[0]) + j.d[1] + mv(&j.r[0], &(so * ot)),
                )
            }
        }
    }

    /// The point and its derivatives: S, Su, St, Suu, Sut, Stt.
    pub fn d2(&self, u: f64, t: f64) -> D2 {
        match &self.of {
            Of::Edge(edge) => {
                let j = jet_kept(&self.steps, t, true);
                let (e, e1, e2) = edge.d2(u);
                [
                    mv(&j.r[0], &e.coords) + j.d[0],
                    mv(&j.r[0], &e1),
                    mv(&j.r[1], &e.coords) + j.d[1],
                    mv(&j.r[0], &e2),
                    mv(&j.r[1], &e1),
                    mv(&j.r[2], &e.coords) + j.d[2],
                ]
            }
            // (The second by differences of the first: a contact's own would ask the
            // face's third.)
            Of::Face(chart) => {
                let (hu, ht) = (DIFFERENCE * chart.span.x, DIFFERENCE * chart.span.y);
                let (p, su, st) = self.d1(u, t);
                let (on, later) = (self.d1(u + hu, t), self.d1(u, t + ht));
                [
                    p.coords,
                    su,
                    st,
                    (on.1 - su) / hu,
                    0.5 * ((on.2 - st) / hu + (later.1 - su) / ht),
                    (later.2 - st) / ht,
                ]
            }
        }
    }

    /// The box of (u, v) it is asked over.
    pub fn param_box(&self) -> ((f64, f64), (f64, f64)) {
        self.over
    }

    /// The u it has points over: its box's, and of an edge on a spline no further than the
    /// spline goes (past its ends its polynomials run anywhere).
    pub(crate) fn u_range(&self) -> (f64, f64) {
        let (a, z) = self.over.0;
        match &self.of {
            Of::Edge(Curve::Nurbs(n)) => {
                let (lo, hi) = n.range();
                (a.max(lo), z.min(hi))
            }
            _ => (a, z),
        }
    }

    /// A box that holds the surface over `u` by `t`: its points on a grid, grown by twice how
    /// far it bulges between them by their second differences.
    pub fn bbox(&self, u: (f64, f64), t: (f64, f64)) -> Bbox {
        const N: usize = 8;
        let at = |i: usize, k: usize| {
            self.point(
                u.0 + (u.1 - u.0) * i as f64 / N as f64,
                t.0 + (t.1 - t.0) * k as f64 / N as f64,
            )
        };
        let grid: Vec<Vec<P3>> = (0..=N)
            .map(|i| (0..=N).map(|k| at(i, k)).collect())
            .collect();
        let mut bb = Bbox::empty();
        let mut bend = [0.0f64; 3];
        for i in 0..=N {
            for k in 0..=N {
                let p = grid[i][k];
                bb.add(&p);
                if 0 < i && i < N {
                    let along = grid[i + 1][k].coords + grid[i - 1][k].coords - p.coords * 2.0;
                    bend[0] = bend[0].max(along.norm());
                }
                if 0 < k && k < N {
                    let along = grid[i][k + 1].coords + grid[i][k - 1].coords - p.coords * 2.0;
                    bend[2] = bend[2].max(along.norm());
                }
                if i < N && k < N {
                    let twist = grid[i + 1][k + 1] - grid[i + 1][k] - (grid[i][k + 1] - p);
                    bend[1] = bend[1].max(twist.norm());
                }
            }
        }
        bb.grow(0.25 * (bend[0] + bend[2]) + 0.5 * bend[1])
    }

    /// The surface over `u` by `t` as a B-spline within the fit it was made with, or the
    /// nearest that fits.
    pub fn spline(&self, u: (f64, f64), t: (f64, f64)) -> NurbsSurface {
        (0..8)
            .find_map(|k| self.fitted(u, t, self.fit * 10f64.powi(k)))
            .unwrap_or_else(|| {
                let h = |u: f64, t: f64| {
                    let p = self.point(u, t);
                    H::new(p.x, p.y, p.z, 1.0)
                };
                NurbsSurface::new(
                    1,
                    1,
                    vec![u.0, u.0, u.1, u.1],
                    vec![t.0, t.0, t.1, t.1],
                    vec![
                        vec![h(u.0, t.0), h(u.0, t.1)],
                        vec![h(u.1, t.0), h(u.1, t.1)],
                    ],
                )
                .expect("two spans of one degree are well formed")
            })
    }

    /// The surface over `u` by `t` as a B-spline within `fit`, if one fits.
    pub(crate) fn fitted(&self, u: (f64, f64), t: (f64, f64), fit: f64) -> Option<NurbsSurface> {
        // (A face's contact over its u or v: the sites begin at its surface's knots.)
        let knots = match &self.of {
            Of::Edge(_) => Vec::new(),
            Of::Face(chart) => {
                let [ku, kv] = super::sweep_pipe::knots_of(&chart.surf);
                if chart.by_u { ku } else { kv }
            }
        };
        super::sweep_pipe::fit_patch_sited(
            &|u, t| Some(self.point(u, t)),
            &|_, _| super::sweep_pipe::Ask::Must,
            (u, t),
            (8, 8),
            (&knots, &[]),
            fit,
        )
    }

    /// The B-spline a face's contact was first given, within [`Swept::fit`] of it over the
    /// cell it was made for.
    pub(crate) fn first_spline(&self) -> Option<&Surface> {
        self.seed.as_ref()
    }

    /// How near its B-spline keeps to it.
    pub(crate) fn fit(&self) -> f64 {
        self.fit
    }

    /// The edge or the face it is of, in the body's frame.
    pub(crate) fn made(&self) -> Made<'_> {
        match &self.of {
            Of::Edge(edge) => Made::Edge(edge),
            Of::Face(chart) => Made::Face(&chart.surf),
        }
    }

    /// Every number of its motion, its box and its chart, for a fingerprint.
    pub(crate) fn numbers(&self) -> Vec<f64> {
        let mut out = vec![self.over.0.0, self.over.0.1, self.over.1.0, self.over.1.1];
        if let Of::Face(chart) = &self.of {
            out.extend([f64::from(chart.sense), f64::from(chart.by_u)]);
            out.extend(chart.seeds.iter().map(|s| s.unwrap_or(f64::NAN)));
        }
        for step in self.steps.iter() {
            match step {
                RigidStep::Turn { axis, from, to } => {
                    out.push(0.0);
                    out.extend(axis.origin.iter().chain(axis.dir.iter()));
                    out.extend([from, to]);
                }
                RigidStep::Slide { from, to } => {
                    out.push(1.0);
                    out.extend(from.iter().chain(to.iter()));
                }
                RigidStep::Glide { poles } => {
                    out.push(2.0);
                    out.extend(poles.iter().flat_map(|p| p.iter()));
                }
            }
        }
        out
    }
}

/// The step of a contact's second derivatives' differences, as a part of its box.
const DIFFERENCE: f64 = tol::DIFF_STEP;
/// A side of the grid of seeds a chart keeps.
const GRID: usize = 24;

/// A face's contact over (w, t), w the face's u or v (`by_u`): at each, the face's other
/// parameter where the face's point moves along the face (its lead is zero), sought from the
/// nearest found.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Chart {
    surf: Surface,
    sense: bool,
    by_u: bool,
    lo: P2,
    span: V2,
    /// The other parameter at the middle of each cell of a grid over the box, where the
    /// contact was reached from a maker's.
    seeds: Vec<Option<f64>>,
    /// The other parameter's slopes in w and in t at each such middle (zero where unknown).
    slopes: Vec<[f64; 2]>,
    /// The makers' (w, t) and other parameter, for a cell with none.
    have: Vec<(P2, f64)>,
    /// The other parameter's least and most among the makers, and as much again either way
    /// (no bound from one maker alone):
    /// a zero of the lead found past it is another contact's (a plane's face has one at
    /// 1e18, where a step by a slope near nothing lands).
    reach: (f64, f64),
}

impl Chart {
    /// The chart of a face's contact over the box `lo`..`hi` of (w, t), through `makers`:
    /// points of the contact as ((w, t), the other parameter).
    pub(crate) fn new(
        surf: &Surface,
        sense: bool,
        by_u: bool,
        (lo, hi): (P2, P2),
        makers: impl Iterator<Item = (P2, f64)>,
        motion: &Motion,
    ) -> Chart {
        let mut chart = Chart {
            surf: surf.clone(),
            sense,
            by_u,
            lo,
            span: hi - lo,
            seeds: vec![None; GRID * GRID],
            slopes: vec![[0.0; 2]; GRID * GRID],
            have: Vec::new(),
            reach: (f64::NEG_INFINITY, f64::INFINITY),
        };
        let (mut least, mut most) = (f64::INFINITY, f64::NEG_INFINITY);
        for (q, other) in makers {
            (least, most) = (least.min(other), most.max(other));
            let k = chart.cell(&q);
            if chart.seeds[k].is_none() {
                chart.seeds[k] = Some(other);
                chart.have.push((q, other));
            }
        }
        // (One maker alone tells nothing of how far the others' would lie apart.)
        if chart.have.len() > 1 {
            let more = (most - least).max(tol::REL_POINT * (1.0 + least.abs().max(most.abs())));
            chart.reach = (least - more, most + more);
        }
        // The grid's other cells from their neighbours inward, each at its middle: the
        // nearest maker's may be on the far side of a turn of the contact (a cylinder's has
        // another zero half a turn on, and from 1.17 rad off the solve lands on it).
        let mut reached: std::collections::VecDeque<(usize, usize)> = (0..GRID * GRID)
            .filter(|&k| chart.seeds[k].is_some())
            .map(|k| (k % GRID, k / GRID))
            .collect();
        while let Some((i, j)) = reached.pop_front() {
            let Some(from) = chart.seeds[j * GRID + i] else {
                continue;
            };
            let beside = [
                (i > 0).then(|| (i - 1, j)),
                (i + 1 < GRID).then(|| (i + 1, j)),
                (j > 0).then(|| (i, j - 1)),
                (j + 1 < GRID).then(|| (i, j + 1)),
            ];
            for (a, z) in beside.into_iter().flatten() {
                if chart.seeds[z * GRID + a].is_some() {
                    continue;
                }
                let w = lo.x + chart.span.x * (a as f64 + 0.5) / GRID as f64;
                let t = lo.y + chart.span.y * (z as f64 + 0.5) / GRID as f64;
                if let Some(other) = chart.solve(&motion.jet1(t), w, from) {
                    chart.seeds[z * GRID + a] = Some(other);
                    reached.push_back((a, z));
                }
            }
        }
        // Each cell's at its middle, with its slopes there (the lead staying zero): a point
        // of the cell is sought from the two together.
        let timed = matches!(motion, Motion::Steps(_));
        for k in 0..GRID * GRID {
            let Some(from) = chart.seeds[k] else {
                continue;
            };
            let (w, t) = chart.middle(k);
            let j = motion.jet(t);
            let Some(other) = chart.solve(&j, w, from) else {
                continue;
            };
            let (u, v) = chart.uv(w, other);
            let Some(l) = lead_at(&chart.surf, sense, &j, u, v) else {
                continue;
            };
            let (fw, fo) = match by_u {
                true => (l.slopes[0], l.slopes[1]),
                false => (l.slopes[1], l.slopes[0]),
            };
            let slopes = [-fw / fo, if timed { -l.slopes[2] / fo } else { 0.0 }];
            if slopes.iter().all(|x| x.is_finite()) {
                (chart.seeds[k], chart.slopes[k]) = (Some(other), slopes);
            }
        }
        chart
    }

    /// The middle of a cell of the grid, in (w, t).
    fn middle(&self, k: usize) -> (f64, f64) {
        (
            self.lo.x + self.span.x * ((k % GRID) as f64 + 0.5) / GRID as f64,
            self.lo.y + self.span.y * ((k / GRID) as f64 + 0.5) / GRID as f64,
        )
    }

    fn cell(&self, q: &P2) -> usize {
        let i = (((q.x - self.lo.x) / self.span.x * GRID as f64) as usize).min(GRID - 1);
        let j = (((q.y - self.lo.y) / self.span.y * GRID as f64) as usize).min(GRID - 1);
        j * GRID + i
    }

    /// The face's (u, v) at w and the other parameter.
    fn uv(&self, w: f64, other: f64) -> (f64, f64) {
        match self.by_u {
            true => (w, other),
            false => (other, w),
        }
    }

    /// The other parameter to seek from at (w, t): its cell's, carried from the cell's
    /// middle by its slopes, or the nearest maker's.
    fn seed(&self, w: f64, t: f64) -> Option<f64> {
        let q = P2::new(w, t);
        let k = self.cell(&q);
        if let Some(other) = self.seeds[k] {
            let (wm, tm) = self.middle(k);
            return Some(other + self.slopes[k][0] * (w - wm) + self.slopes[k][1] * (t - tm));
        }
        let near = |p: &P2| ((q.x - p.x) / self.span.x).hypot((q.y - p.y) / self.span.y);
        self.have
            .iter()
            .min_by(|a, z| near(&a.0).total_cmp(&near(&z.0)))
            .map(|s| s.1)
    }

    /// The other parameter where the lead is zero at w under the motion's jet, from `other`.
    fn solve(&self, j: &Jet, w: f64, mut other: f64) -> Option<f64> {
        /// Steps taken by one slope before it is found again: a slope costs the face's
        /// second derivatives, and from near the root the first found serves.
        const BY_ONE_SLOPE: usize = 3;
        let mut slope = 0.0;
        for k in 0..40 {
            let (u, v) = self.uv(w, other);
            let (f, speed) = if k % BY_ONE_SLOPE == 0 {
                let l = lead_at(&self.surf, self.sense, j, u, v)?;
                slope = l.slopes[usize::from(self.by_u)];
                (l.f, l.speed)
            } else {
                lead_only(&self.surf, self.sense, j, u, v)?
            };
            let step = -f / slope;
            if !step.is_finite() {
                return None;
            }
            // (The step from within the tolerance lands as near as the numbers go.)
            other += step;
            if f.abs() <= tol::REL * speed.max(tol::TINY) {
                return (self.reach.0..=self.reach.1)
                    .contains(&other)
                    .then_some(other);
            }
        }
        None
    }

    /// The other parameter of the contact at (w, t), and whether it was found there: where
    /// not, the one sought from.
    fn other_at(&self, j: &Jet, w: f64, t: f64) -> (f64, bool) {
        let from = self.seed(w, t).unwrap_or(0.0);
        match self.solve(j, w, from) {
            Some(other) => (other, true),
            None => (from, false),
        }
    }

    /// The contact's point at (w, t), in the world.
    pub(crate) fn point(&self, motion: &Motion, w: f64, t: f64) -> Option<P3> {
        let j = motion.jet1(t);
        let (u, v) = self.uv(w, self.solve(&j, w, self.seed(w, t).unwrap_or(0.0))?);
        Some(P3::from(mv(&j.r[0], &self.surf.eval(u, v).coords) + j.d[0]))
    }
}

/// A face's lead at a point ([`lead_at`]).
pub(super) struct Lead {
    /// n·(W p + c): how fast the face's point moves outward, in the body's frame.
    pub(super) f: f64,
    /// The lead's slopes in u, in v and (of a jet with its second derivative) in the
    /// motion's parameter.
    pub(super) slopes: [f64; 3],
    /// How fast the point moves.
    pub(super) speed: f64,
    /// The face's point and derivatives there.
    pub(super) d: D2,
}

/// A face's lead at its (u, v) under a motion's jet and how fast its point moves, without
/// the lead's slopes; None where the face has no normal.
fn lead_only(surf: &Surface, sense: bool, j: &Jet, u: f64, v: f64) -> Option<(f64, f64)> {
    let (p, su, sv) = surf.d1(u, v);
    let across = su.cross(&sv);
    let len = across.norm();
    if len <= f64::MIN_POSITIVE {
        return None;
    }
    let speed = j.rate(&p.coords);
    Some((
        across.dot(&speed) * if sense { 1.0 } else { -1.0 } / len,
        speed.norm(),
    ))
}

/// A face's lead at its (u, v) under a motion's jet; None where the face has no normal.
pub(super) fn lead_at(surf: &Surface, sense: bool, j: &Jet, u: f64, v: f64) -> Option<Lead> {
    let d = surf.d2(u, v);
    let across = d[1].cross(&d[2]);
    let len = across.norm();
    if len <= f64::MIN_POSITIVE {
        return None;
    }
    let side = if sense { 1.0 } else { -1.0 } / len;
    let n = across * side;
    // (The unit normal's slope: Su × Sv's, less its part along the normal.)
    let slope = |a: V3| {
        let a = a * side;
        a - n * n.dot(&a)
    };
    let nu = slope(d[3].cross(&d[2]) + d[1].cross(&d[4]));
    let nv = slope(d[4].cross(&d[2]) + d[1].cross(&d[5]));
    let (turn, shift) = (j.r[0].tr_mul(&j.r[1]), j.r[0].tr_mul(&j.d[1]));
    let turn_rate = j.r[1].tr_mul(&j.r[1]) + j.r[0].tr_mul(&j.r[2]);
    let shift_rate = j.r[1].tr_mul(&j.d[1]) + j.r[0].tr_mul(&j.d[2]);
    let speed = turn * d[0] + shift;
    Some(Lead {
        f: n.dot(&speed),
        slopes: [
            nu.dot(&speed) + n.dot(&(turn * d[1])),
            nv.dot(&speed) + n.dot(&(turn * d[2])),
            n.dot(&(turn_rate * d[0] + shift_rate)),
        ],
        speed: speed.norm(),
        d,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Axis;

    fn tumble() -> Vec<RigidStep> {
        let o = P3::new(0.0, 0.0, 15.0);
        vec![
            RigidStep::turn(Axis::new(o, V3::x()), 0.0, 5.0),
            RigidStep::turn(Axis::new(o, V3::new(0.2, 1.0, 0.0)), 0.3, 2.0),
            RigidStep::glide([
                V3::zeros(),
                V3::new(80.0, 0.0, 0.0),
                V3::new(120.0, 80.0, 60.0),
                V3::new(200.0, 80.0, 60.0),
            ]),
        ]
    }

    /// An edge's path has the derivatives its points' differences give.
    #[test]
    fn an_edges_path_and_its_derivatives() {
        let edge = Curve::Circle {
            c: P3::new(3.0, -2.0, 1.0),
            x: V3::x(),
            y: V3::new(0.0, 0.6, 0.8),
            r: 7.0,
        };
        let sheet = Swept::edge(
            &tumble().into(),
            edge,
            ((0.0, 2.0), (0.0, 1.0)),
            tol::REL_POINT,
        );
        let (s, t, h) = (0.7, 0.4, 100.0 * tol::DIFF_STEP);
        let d = sheet.d2(s, t);
        let p = |a: f64, b: f64| sheet.point(s + a * h, t + b * h).coords;
        assert!((d[0] - p(0.0, 0.0)).norm() < tol::REL_FINE);
        let near = |got: V3, want: V3, within: f64| {
            assert!(
                (got - want).norm() < within * (1.0 + want.norm()),
                "{got:?} {want:?}"
            )
        };
        near(
            d[1],
            (p(1.0, 0.0) - p(-1.0, 0.0)) / (2.0 * h),
            tol::REL_POINT,
        );
        near(
            d[2],
            (p(0.0, 1.0) - p(0.0, -1.0)) / (2.0 * h),
            tol::REL_POINT,
        );
        near(
            d[3],
            (p(1.0, 0.0) - p(0.0, 0.0) * 2.0 + p(-1.0, 0.0)) / (h * h),
            100.0 * tol::REL_POINT,
        );
        near(
            d[4],
            (p(1.0, 1.0) - p(1.0, -1.0) - p(-1.0, 1.0) + p(-1.0, -1.0)) / (4.0 * h * h),
            100.0 * tol::REL_POINT,
        );
        near(
            d[5],
            (p(0.0, 1.0) - p(0.0, 0.0) * 2.0 + p(0.0, -1.0)) / (h * h),
            100.0 * tol::REL_POINT,
        );
        let bb = sheet.bbox((0.0, 2.0), (0.0, 1.0));
        for i in 0..=40 {
            for k in 0..=40 {
                let q = sheet.point(2.0 * i as f64 / 40.0, k as f64 / 40.0);
                assert!((0..3).all(|a| bb.min[a] <= q[a] && q[a] <= bb.max[a]));
            }
        }
    }

    /// A face's lead has the slopes its differences give.
    #[test]
    fn a_leads_slopes() {
        let steps: Arc<[RigidStep]> = tumble().into();
        let surf = Surface::Torus {
            f: Frame::from_xz(P3::new(1.0, 2.0, 3.0), V3::x(), V3::new(0.1, 0.2, 1.0)),
            rmaj: 9.0,
            rmin: 2.5,
        };
        let (u, v, t, h) = (0.8, 2.1, 0.37, 10.0 * tol::DIFF_STEP);
        for sense in [true, false] {
            let lead = |u: f64, v: f64, t: f64| {
                let l = lead_at(&surf, sense, &jet_kept(&steps, t, true), u, v).unwrap();
                (l.f, l.slopes)
            };
            let (f, slopes) = lead(u, v, t);
            let p = surf.eval(u, v);
            let out = surf.normal(u, v) * if sense { 1.0 } else { -1.0 };
            let j = jet_kept(&steps, t, true);
            assert!((f - out.dot(&j.rate(&p.coords))).abs() < tol::REL);
            let by = [
                (lead(u + h, v, t).0 - lead(u - h, v, t).0) / (2.0 * h),
                (lead(u, v + h, t).0 - lead(u, v - h, t).0) / (2.0 * h),
                (lead(u, v, t + h).0 - lead(u, v, t - h).0) / (2.0 * h),
            ];
            for k in 0..3 {
                assert!(
                    (slopes[k] - by[k]).abs() < tol::REL_POINT * (1.0 + by[k].abs()),
                    "{slopes:?} {by:?}"
                );
            }
        }
    }

    /// A face's contact lies where the face's lead is zero, with the derivatives its points'
    /// differences give.
    #[test]
    fn a_faces_contact_and_its_derivatives() {
        let steps: Arc<[RigidStep]> = tumble().into();
        let surf = Surface::Torus {
            f: Frame::from_xz(P3::new(1.0, 2.0, 3.0), V3::x(), V3::new(0.1, 0.2, 1.0)),
            rmaj: 9.0,
            rmin: 2.5,
        };
        let lead = |u: f64, v: f64, t: f64| {
            lead_at(&surf, true, &jet_kept(&steps, t, true), u, v)
                .unwrap()
                .f
        };
        // A point of the contact: the lead changes sign round the tube.
        let (u, t) = (0.8, 0.37);
        let (mut a, mut z) = (0..63)
            .map(|k| (0.1 * k as f64, 0.1 * (k + 1) as f64))
            .find(|&(a, z)| lead(u, a, t) < 0.0 && lead(u, z, t) > 0.0)
            .unwrap();
        for _ in 0..60 {
            let mid = 0.5 * (a + z);
            if lead(u, mid, t) < 0.0 {
                a = mid
            } else {
                z = mid
            }
        }
        let motion = Motion::Steps(&steps);
        let (lo, hi) = (P2::new(u - 0.2, t - 0.01), P2::new(u + 0.2, t + 0.01));
        let chart = Chart::new(
            &surf,
            true,
            true,
            (lo, hi),
            [(P2::new(u, t), a)].into_iter(),
            &motion,
        );
        assert!(chart.seeds.iter().all(|s| s.is_some()));
        let sheet = Swept::face(&steps, chart.clone(), tol::REL_POINT, None);
        for (i, k) in [(0.0, 0.0), (0.15, -0.008), (-0.19, 0.009)] {
            let (w, t) = (u + i, t + k);
            let j = jet_kept(&steps, t, true);
            let (other, _) = chart.other_at(&j, w, t);
            assert!(lead(w, other, t).abs() < tol::REL, "{}", lead(w, other, t));
            let (hw, ht) = (10.0 * tol::DIFF_STEP, tol::DIFF_STEP);
            let p = |a: f64, b: f64| sheet.point(w + a * hw, t + b * ht).coords;
            let d = sheet.d2(w, t);
            let near = |got: V3, want: V3, within: f64| {
                assert!(
                    (got - want).norm() < within * (1.0 + want.norm()),
                    "{got:?} {want:?}"
                )
            };
            near(d[0], p(0.0, 0.0), tol::REL_FINE);
            near(
                d[1],
                (p(1.0, 0.0) - p(-1.0, 0.0)) / (2.0 * hw),
                tol::REL_POINT,
            );
            near(
                d[2],
                (p(0.0, 1.0) - p(0.0, -1.0)) / (2.0 * ht),
                tol::REL_POINT,
            );
            near(
                d[3],
                (p(1.0, 0.0) - p(0.0, 0.0) * 2.0 + p(-1.0, 0.0)) / (hw * hw),
                1000.0 * tol::REL_POINT,
            );
            near(
                d[5],
                (p(0.0, 1.0) - p(0.0, 0.0) * 2.0 + p(0.0, -1.0)) / (ht * ht),
                1000.0 * tol::REL_POINT,
            );
        }
    }
}
