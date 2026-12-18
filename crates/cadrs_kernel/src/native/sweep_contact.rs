//! The contact set of a sweep from the body itself, with no mesh: what each edge of the body
//! sweeps of the envelope, as regions of the edge's (s, t).
//!
//! A point of a sharp edge is on the envelope at t where its velocity is not strictly on one
//! side of both its faces (their leads g of opposite signs, or one zero): Adsul, Machchhar and
//! Sohoni, "Incorporating Sharp Features in the General Solid Sweep Framework" (arXiv
//! 1405.7457, section 4.1). So the edge's part of the contact set is bounded in (s, t) by the
//! curves where one face's lead is zero (there the face's own contact takes over), by the
//! edge's ends (its vertices' paths) and by the motion's start and end.

use super::super::sweep_pipe::Ask;
use super::*;

#[path = "sweep_cut.rs"]
pub(super) mod cut;

#[path = "sweep_tilt.rs"]
pub(super) mod tilt;

/// What a piece of a region's boundary in an edge's (s, t) lies on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Bound {
    /// The lead of this face of the edge is zero: its contact's sheet joins here.
    Lead(usize),
    /// The edge's start (the path of its first vertex).
    Low,
    /// The edge's end (the path of its second vertex).
    High,
    /// The motion's start.
    Start,
    /// The motion's end.
    End,
}

/// A piece of a region's boundary: what it lies on and its points in (s, t), in order.
#[derive(Clone, Debug)]
pub(crate) struct Arc {
    pub bound: Bound,
    pub pts: Vec<P2>,
}

/// A closed boundary of a part of an edge's (s, t) that is of the contact set: anticlockwise
/// about the part (`area` positive) or clockwise about a hole in one.
#[derive(Clone, Debug)]
pub(crate) struct EdgeLoop {
    pub edge: usize,
    /// Whether the edge's faces meet at an angle: else they are one surface across it, and
    /// the loop's `Lead` arcs are where their one contact crosses the edge (the rest of the
    /// loop bounds nothing).
    pub sharp: bool,
    pub arcs: Vec<Arc>,
    pub area: f64,
}

/// The nodes along s and t the leads' signs are first read at.
const GRID: (usize, usize) = (64, 256);

/// The first stride along a lead's zero toward a corner ([`Env::corner_ahead`]), as a part of
/// a cell of the grid.
const STRIDES: u32 = 64;

/// How many times the reach to either side of a guess is doubled, up to two cells of the
/// grid, to find a lead's zero there.
const WIDENINGS: i32 = 12;

/// `xs` with points put between its neighbours (`mid`, on the true curve) until the cubic
/// through their points in space (`at`) passes within `within` of every point between.
fn refined<X: Clone>(
    mut xs: Vec<X>,
    mid: &dyn Fn(&X, &X) -> X,
    at: &dyn Fn(&X) -> P3,
    within: f64,
) -> Vec<X> {
    use super::super::nurbs::NurbsCurve;
    for _ in 0..6 {
        if xs.len() < 2 {
            break;
        }
        let pts: Vec<P3> = xs.iter().map(at).collect();
        let mut params = vec![0.0];
        for w in pts.windows(2) {
            params.push(params[params.len() - 1] + (w[1] - w[0]).norm().max(tol::TINY));
        }
        let curve = NurbsCurve::interpolate(&pts, &params, 3.min(pts.len() - 1), None, None);
        let mut next: Vec<X> = Vec::with_capacity(2 * xs.len());
        let mut off = false;
        for k in 0..xs.len() - 1 {
            next.push(xs[k].clone());
            if pts[k + 1] == pts[k] {
                continue;
            }
            let m = mid(&xs[k], &xs[k + 1]);
            // (Across the chord: along it the cubic's parameter and the true one differ.)
            let d = at(&m) - curve.point(0.5 * (params[k] + params[k + 1]));
            let along = (pts[k + 1] - pts[k])
                .try_normalize(tol::TINY)
                .unwrap_or(V3::zeros());
            if (d - along * d.dot(&along)).norm() > within {
                off = true;
                next.push(m);
            }
        }
        next.push(xs[xs.len() - 1].clone());
        if !off {
            break;
        }
        xs = next;
    }
    xs
}

/// A curve's own in a surface it lies on: through `uv` at `at`, and through the feet of more
/// of the curve's points between them until the surface there is within `within` of the
/// curve (a cubic in the surface's parameters is no cubic in space). With `pinned` its ends
/// stay where they are given, on the ends of the curves they meet there.
pub(super) fn curve_on(
    surf: &super::super::surface::Surface,
    curve: &super::super::curve::Curve,
    at: &[f64],
    uv: Vec<P3>,
    within: f64,
    pinned: bool,
) -> super::super::nurbs::NurbsCurve {
    curve_held(surf, curve, at, uv, within, [pinned; 2])
}

/// [`curve_on`] with each end pinned or not.
fn curve_held(
    surf: &super::super::surface::Surface,
    curve: &super::super::curve::Curve,
    at: &[f64],
    uv: Vec<P3>,
    within: f64,
    pinned: [bool; 2],
) -> super::super::nurbs::NurbsCurve {
    use super::super::nurbs::NurbsCurve;
    let through =
        |uv: &[P3], at: &[f64]| NurbsCurve::interpolate(uv, at, 3.min(uv.len() - 1), None, None);
    // The surface's point nearest `p` and how far off it is: the nearest of `from`, the foot
    // sought from it and, where that is past `within`, the foot sought from nowhere. (From a
    // guess that has run off the foot found is another branch's: a boat's cell was bounded
    // by a curve 32 mm off its edge.)
    let apart = at
        .windows(2)
        .map(|w| (curve.point(w[1]) - curve.point(w[0])).norm())
        .fold(0.0, f64::max);
    let ((u0, u1), (v0, v1)) = surf.param_box();
    let moved = |p: &P3, from: &P3| {
        let (u, v) = ((p.x - from.x) / (u1 - u0), (p.y - from.y) / (v1 - v0));
        u.abs().max(v.abs())
    };
    let step = (uv.windows(2).map(|w| moved(&w[1], &w[0]))).fold(0.0, f64::max);
    let foot = |from: P3, p: &P3| -> (P3, f64) {
        let off = |q: &P3| (surf.eval(q.x, q.y) - p).norm();
        let mut best = (from, off(&from));
        for (hint, nearer) in [(Some((from.x, from.y)), 1.0), (None, 0.5)] {
            if best.1 <= within {
                break;
            }
            let (u, v) = surf.project(p, hint);
            let q = P3::new(u, v, 0.0);
            let far = off(&q);
            // (NaN: a guess that is no number is farther than any. From nowhere, clearly
            // nearer: on a closed surface the same foot a period away is as near. And where
            // that is not on the surface either, only from a guess farther off than the points
            // given are apart: a curve along a folded sheet's corner, a little off it, went
            // over to the sheet's other layer for its being 4e-4 nearer.)
            let off_too = hint.is_none() && far > within && best.1 <= apart;
            if (far < nearer * best.1 && !off_too) || best.1.is_nan() {
                // (At a sheet's tip one parameter says nothing, and the foot found may have any
                // of it: a curve 2e-8 past `within` there was begun on the tip's other side.
                // So of a foot farther off in the parameters than the points given are from
                // each other, one parameter kept, where that is as near as is asked.)
                best = [P3::new(from.x, q.y, 0.0), P3::new(q.x, from.y, 0.0)]
                    .into_iter()
                    .filter(|p| moved(&q, &from) > step && moved(p, &from) <= step)
                    .map(|p| (p, off(&p)))
                    .filter(|p| p.1 <= within)
                    .min_by(|a, z| a.1.total_cmp(&z.1))
                    .unwrap_or((q, far));
            }
        }
        best
    };
    // (Its own points too: an end moved onto the side of the sheet's box was 7e-3 mm off.)
    let last = uv.len() - 1;
    let uv: Vec<P3> = uv
        .into_iter()
        .zip(at)
        .enumerate()
        .map(
            |(k, (q, &t))| match k == 0 && pinned[0] || k == last && pinned[1] {
                true => q,
                false => foot(q, &curve.point(t)).0,
            },
        )
        .collect();
    let (mut at, mut uv) = (at.to_vec(), uv);
    // How far the surface is from the curve at each foot found: between two of them the
    // curve's own in it comes no nearer than that. (Do not stop at every foot past `within`
    // instead: one a hundredth past it left the span beside it 2000 times out.)
    let mut off = vec![0.0_f64; at.len()];
    let mut pc = through(&uv, &at);
    for _ in 0..8 {
        let mut more: Vec<(usize, f64, P3, f64)> = Vec::new();
        for k in 0..at.len() - 1 {
            let allowed = within.max(2.0 * off[k].max(off[k + 1]));
            let strays = [0.25, 0.5, 0.75].into_iter().any(|s| {
                let t = at[k] + (at[k + 1] - at[k]) * s;
                let q = pc.point(t);
                (surf.eval(q.x, q.y) - curve.point(t)).norm() > allowed
            });
            if strays {
                let t = 0.5 * (at[k] + at[k + 1]);
                let (q, p) = (pc.point(t), curve.point(t));
                let (q, far) = foot(P3::new(q.x, q.y, 0.0), &p);
                more.push((k + 1, t, q, far));
            }
        }
        if more.is_empty() {
            break;
        }
        for (k, t, q, far) in more.into_iter().rev() {
            at.insert(k, t);
            uv.insert(k, q);
            off.insert(k, far);
        }
        pc = through(&uv, &at);
    }
    pc
}

impl Env<'_> {
    /// The lead of the edge's k-th face at the edge's point of parameter s, at t.
    pub(super) fn edge_lead(&self, edge: usize, k: usize, s: f64, t: f64) -> f64 {
        let (p, n) = self.edge_foot(edge, k, s);
        n.dot(&self.speed(t, &p))
    }

    /// [`Env::edge_lead`] along the way from `a` to `z` of the edge's (s, t), by the part of
    /// the way gone: along a line of one s the edge's foot is found once, along one of one t
    /// the motion's rate (a grid's sides are such lines, and its roots are most of the leads
    /// a contact set asks for).
    fn lead_along(&self, edge: usize, k: usize, a: P2, z: P2) -> impl Fn(f64) -> f64 + '_ {
        let foot = (a.x == z.x).then(|| self.edge_foot(edge, k, a.x));
        let jet = (a.y == z.y).then(|| self.motion.jet1(a.y));
        move |w: f64| {
            let q = a + (z - a) * w;
            let (p, n) = foot.unwrap_or_else(|| self.edge_foot(edge, k, q.x));
            match &jet {
                Some(j) => n.dot(&j.rate(&p.coords)),
                None => n.dot(&self.speed(q.y, &p)),
            }
        }
    }

    /// The edge's point of parameter s on its k-th face and that face's outward normal there,
    /// in the body's frame: found from the edge's own curve in the face, not by a search of
    /// the surface (a body of a thousand faces asks for it a hundred million times).
    fn edge_foot(&self, edge: usize, k: usize, s: f64) -> (P3, V3) {
        let pe = self.b.edges[edge].curve.point(s);
        let face = self.edge_faces[edge][k];
        let surf = &self.b.faces[face].surf;
        let seed = self.uv_on(face, edge, s);
        let (u, v) = surf.project(&pe, Some((seed.x, seed.y)));
        (surf.eval(u, v), self.out(face, P2::new(u, v)))
    }

    /// Whether the edge's two faces meet at an angle all along it (at five points of it).
    /// Do not take a small angle for none: the faces' contacts then end at different curves
    /// along the edge, and at a vertex shared with a sharper edge a face's boundary no
    /// longer closes (the roof at [`tol::TANGENT`]: 683 mm² of holes).
    pub(super) fn sharp(&self, edge: usize) -> bool {
        self.bent_over(edge, tol::ANGULAR_POINT) && !self.shut(edge)
    }

    /// Whether the body is bent along the edge by so little that the sheets about it are
    /// nowhere farther apart than the slack. Bent in, the edge's own sweep is a fold's middle
    /// layer, back over both faces' contacts; bent out, a strip between them that either
    /// contact carried on past its edge lies over (a boat's was 7e-6 mm across and 150 long:
    /// no crossing with it could be told, and it was kept or dropped whole). The edge is
    /// taken as smooth, the two contacts with one curve between them
    /// (`lean/Sweep/Fold.lean`, `closed_merge`, `hausdorffDist_fold_le`,
    /// `hausdorffDist_strip_le`).
    pub(super) fn shut(&self, edge: usize) -> bool {
        // (Not in parallel: asked first within a parallel loop, this thread would take up
        // another of that loop's tasks while it waits, which asks this and waits on itself.)
        self.shut_made.get_or_init(|| {
            (0..self.b.edges.len())
                .map(|e| {
                    self.bent_over(e, tol::ANGULAR_POINT)
                        && !self.bent_over(e, tol::TANGENT)
                        && self.fold_depth(e) <= self.slack
                })
                .collect()
        })[edge]
    }

    /// How far apart the sheets about an edge lie, at most. At the edge's point at s a
    /// face's height over it goes from the instant that face touches it as half its lead's
    /// slope by the square of the time; the edge's sweep is between the two faces' instants,
    /// so no deeper under either than that time's (`lean/Sweep/Fold.lean`, `height_le`).
    fn fold_depth(&self, edge: usize) -> f64 {
        const ALONG: usize = 17;
        const TIMES: usize = 256;
        let e = &self.b.edges[edge];
        let mut most = 0.0f64;
        for i in 0..ALONG {
            let s = e.t[0] + (e.t[1] - e.t[0]) * i as f64 / (ALONG - 1) as f64;
            let feet = [0, 1].map(|k| self.edge_foot(edge, k, s));
            let lead = |k: usize, t: f64| feet[k].1.dot(&self.speed(t, &feet[k].0));
            let slope = |k: usize, t: f64| {
                let (a, z) = ((t - tol::DIFF_STEP).max(0.0), (t + tol::DIFF_STEP).min(1.0));
                (lead(k, z) - lead(k, a)) / (z - a)
            };
            let mut before = [lead(0, 0.0), lead(1, 0.0)];
            for j in 1..=TIMES {
                let (a, z) = ((j - 1) as f64 / TIMES as f64, j as f64 / TIMES as f64);
                let now = [lead(0, z), lead(1, z)];
                for k in 0..2 {
                    if (before[k] > 0.0) == (now[k] > 0.0) {
                        continue;
                    }
                    let t = crate::native::math::bracket_root(
                        |t| Some(lead(k, t)),
                        (a, before[k]),
                        (z, now[k]),
                    );
                    // The other face's, by its lead there over its slope; and the steeper.
                    let steep = slope(0, t).abs().min(slope(1, t).abs()).max(tol::TINY);
                    let apart = lead(1 - k, t).abs() / steep;
                    most = most.max(0.5 * slope(0, t).abs().max(slope(1, t).abs()) * apart * apart);
                }
                before = now;
            }
        }
        most
    }

    /// Whether the edge's two faces meet at more than `angle` all along it (at five points
    /// of it).
    pub(super) fn bent_over(&self, edge: usize, angle: f64) -> bool {
        let e = &self.b.edges[edge];
        let faces = &self.edge_faces[edge];
        if e.degenerate || faces.len() != 2 || faces[0] == faces[1] {
            return false;
        }
        (0..5).all(|i| {
            let pe = e
                .curve
                .point(e.t[0] + (e.t[1] - e.t[0]) * (i as f64 + 0.5) / 5.0);
            let n = |face: usize| {
                let (u, v) = self.b.faces[face].surf.project(&pe, None);
                self.out(face, P2::new(u, v))
            };
            n(faces[0]).cross(&n(faces[1])).norm() > angle
        })
    }

    /// Whether a point of a smooth edge is on the contact at t of the edge's other face than
    /// `face`.
    fn others_contact(&self, edge: usize, face: usize, at: &P3, t: f64) -> bool {
        !self.sharp(edge)
            && self.edge_faces[edge].iter().any(|&other| {
                let (u, v) = self.b.faces[other].surf.project(at, None);
                other != face
                    && self.lead(other, P2::new(u, v), t).abs()
                        <= tol::ANGULAR_POINT * self.speed(t, at).norm()
            })
    }

    /// Whether the body is hollow all along the edge (its faces meet about more than half a
    /// turn of it, at five points): where such an edge is in contact the body about it has
    /// its point within itself an instant before and an instant after, so its sweep is no
    /// part of the swept solid's boundary.
    pub(super) fn hollow(&self, edge: usize) -> bool {
        let e = &self.b.edges[edge];
        let faces = &self.edge_faces[edge];
        if e.degenerate || faces.len() != 2 || faces[0] == faces[1] {
            return false;
        }
        let polys = &self.polys[faces[0]];
        let inside = |q: P2| {
            let mut odd = false;
            for poly in polys {
                for k in 0..poly.len() {
                    let (a, z) = (poly[k], poly[(k + 1) % poly.len()]);
                    if (a.y > q.y) != (z.y > q.y)
                        && q.x < a.x + (q.y - a.y) / (z.y - a.y) * (z.x - a.x)
                    {
                        odd = !odd;
                    }
                }
            }
            odd
        };
        let Some(first) = polys.iter().flatten().next() else {
            return false;
        };
        let (lo, hi) = polys
            .iter()
            .flatten()
            .fold((*first, *first), |(lo, hi), p| (lo.inf(p), hi.sup(p)));
        let surf = &self.b.faces[faces[0]].surf;
        (0..5).all(|i| {
            let s = e.t[0] + (e.t[1] - e.t[0]) * (i as f64 + 0.5) / 5.0;
            let h = 0.01 * (e.t[1] - e.t[0]);
            let q = self.uv_on(faces[0], edge, s);
            let along = self.uv_on(faces[0], edge, s + h) - self.uv_on(faces[0], edge, s - h);
            let Some(across) = V2::new(-along.y, along.x).try_normalize(tol::TINY) else {
                return false;
            };
            // Into the first face from the edge, in space: the side of the edge's curve in
            // the face's (u, v) that is within the face, a little way off.
            let into = [0.001, 0.00001].into_iter().find_map(|part| {
                let step = across * (part * (hi - lo).norm());
                match (inside(q + step), inside(q - step)) {
                    (true, false) => Some(step),
                    (false, true) => Some(-step),
                    _ => None,
                }
            });
            let Some(into) = into else {
                return false;
            };
            let (_, su, sv) = surf.d1(q.x, q.y);
            let Some(into) = (su * into.x + sv * into.y).try_normalize(tol::TINY) else {
                return false;
            };
            self.edge_foot(edge, 1, s).1.dot(&into) > tol::ANGULAR_POINT
        })
    }

    /// The parts of a sharp edge's (s, t) that are of the contact set, each by its boundary
    /// (for an edge its faces are smooth across: the parts where they trail): found on a grid
    /// of the leads' signs, every point then moved onto its curve and every corner solved.
    pub(crate) fn edge_loops(&self, edge: usize) -> Vec<EdgeLoop> {
        let e = &self.b.edges[edge];
        let faces = &self.edge_faces[edge];
        if e.degenerate || faces.len() != 2 || faces[0] == faces[1] {
            return Vec::new();
        }
        let sharp = self.sharp(edge);
        // (A smooth edge's second lead is the first: one that is never zero stands in.)
        let second = |s: f64, t: f64| {
            if sharp {
                self.edge_lead(edge, 1, s, t)
            } else {
                1.0
            }
        };
        let (n, m) = GRID;
        let s_at = |i: usize| e.t[0] + (e.t[1] - e.t[0]) * i as f64 / n as f64;
        let t_at = |j: usize| j as f64 / m as f64;
        // The two leads at the grid's nodes: a node's point and normals are its column's, the
        // motion's velocity its row's.
        let feet: Vec<[(P3, V3); 2]> = (0..=n)
            .map(|i| {
                let first = self.edge_foot(edge, 0, s_at(i));
                [
                    first,
                    if sharp {
                        self.edge_foot(edge, 1, s_at(i))
                    } else {
                        first
                    },
                ]
            })
            .collect();
        let jets: Vec<_> = (0..=m).map(|j| self.motion.jet1(t_at(j))).collect();
        let leads: Vec<[f64; 2]> = (0..(n + 1) * (m + 1))
            .map(|g| {
                let (f, j) = (&feet[g % (n + 1)], &jets[g / (n + 1)]);
                let lead = |k: usize| f[k].1.dot(&j.rate(&f[k].0.coords));
                [lead(0), if sharp { lead(1) } else { 1.0 }]
            })
            .collect();
        // A node of the grid ringed by one row of nodes outside it: whether it is in contact.
        let lead = |i: usize, j: usize| leads[(j - 1) * (n + 1) + (i - 1)];
        let real = |i: usize, j: usize| (1..=n + 1).contains(&i) && (1..=m + 1).contains(&j);
        let within = |i: usize, j: usize| {
            real(i, j) && {
                let g = lead(i, j);
                g[0] * g[1] <= 0.0
            }
        };
        let at = |i: usize, j: usize| P2::new(s_at(i - 1), t_at(j - 1));
        // Where the contact ends between two neighbouring nodes, one in and one out.
        let crossing = |a: (usize, usize), z: (usize, usize)| -> (Bound, P2) {
            let (a, z) = if within(a.0, a.1) { (a, z) } else { (z, a) };
            if !real(z.0, z.1) {
                let bound = if z.0 == 0 {
                    Bound::Low
                } else if z.0 == n + 2 {
                    Bound::High
                } else if z.1 == 0 {
                    Bound::Start
                } else {
                    Bound::End
                };
                return (bound, at(a.0, a.1));
            }
            // (The lead that is of one sign at both ends has changed sign between them.)
            let (ga, gz) = (lead(a.0, a.1), lead(z.0, z.1));
            let k = if ga[0] * gz[0] > 0.0 { 1 } else { 0 };
            let (pa, pz) = (at(a.0, a.1), at(z.0, z.1));
            let w = root_from(self.lead_along(edge, k, pa, pz), (0.0, ga[k]), (1.0, gz[k]));
            (Bound::Lead(self.edge_faces[edge][k]), pa + (pz - pa) * w)
        };
        // Each square's pieces of the boundary, as pairs of crossings of its sides. A crossing
        // is its side (by the lower node and whether it runs along t) and which of the side's
        // it is: 0 its only one; 1 and 2, from the lower node, where both leads change sign
        // between two nodes that are alike (a strip of contact, or a gap in it, narrower
        // than the grid: an edge whose faces meet at a hundred-thousandth of a radian); 3 a
        // point of the rectangle's rim between those two.
        type Side = (usize, usize, bool, u8);
        // Where lead k changes sign between two nodes, as a part of the way from a to z.
        let root = |a: (usize, usize), z: (usize, usize), k: usize| -> f64 {
            let (pa, pz) = (at(a.0, a.1), at(z.0, z.1));
            root_from(
                self.lead_along(edge, k, pa, pz),
                (0.0, lead(a.0, a.1)[k]),
                (1.0, lead(z.0, z.1)[k]),
            )
        };
        let twice = |a: (usize, usize), z: (usize, usize)| {
            sharp && real(a.0, a.1) && real(z.0, z.1) && within(a.0, a.1) == within(z.0, z.1) && {
                let (ga, gz) = (lead(a.0, a.1), lead(z.0, z.1));
                ga[0] * gz[0] < 0.0 && ga[1] * gz[1] < 0.0
            }
        };
        let mut links: std::collections::HashMap<Side, Vec<Side>> = Default::default();
        for j in 0..m + 2 {
            for i in 0..n + 2 {
                let c = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
                let inside = c.map(|q| within(q.0, q.1));
                let sides: [(usize, usize, bool); 4] = [
                    (i, j, false),
                    (i + 1, j, true),
                    (i, j + 1, false),
                    (i, j, true),
                ];
                let ends = [(0, 1), (1, 2), (3, 2), (0, 3)];
                let mut join = |a: Side, z: Side| {
                    links.entry(a).or_default().push(z);
                    links.entry(z).or_default().push(a);
                };
                let only = |k: usize| (sides[k].0, sides[k].1, sides[k].2, 0u8);
                let narrow = [0, 1, 2, 3].map(|k| twice(c[ends[k].0], c[ends[k].1]));
                if !narrow.contains(&true) {
                    let cut: Vec<usize> = (0..4)
                        .filter(|&k| inside[ends[k].0] != inside[ends[k].1])
                        .collect();
                    match cut.len() {
                        2 => join(only(cut[0]), only(cut[1])),
                        4 => {
                            // (Two corners across from one another: joined through the
                            // middle where the middle is in contact, unless their leads'
                            // signs are the other way round: such parts meet only where
                            // both leads are zero.)
                            let (p, q) = if inside[0] {
                                (c[0], c[2])
                            } else {
                                (c[1], c[3])
                            };
                            let alike = (lead(p.0, p.1)[0] > 0.0) == (lead(q.0, q.1)[0] > 0.0);
                            let mid = alike && real(i, j) && real(i + 1, j + 1) && {
                                let p = nalgebra::center(&at(i, j), &at(i + 1, j + 1));
                                self.edge_lead(edge, 0, p.x, p.y) * second(p.x, p.y) <= 0.0
                            };
                            if inside[0] == mid {
                                join(only(0), only(1));
                                join(only(2), only(3));
                            } else {
                                join(only(3), only(0));
                                join(only(1), only(2));
                            }
                        }
                        _ => {}
                    }
                    continue;
                }
                // The crossings round the square anticlockwise from its first corner, each
                // with the lead that is zero there (none on the rectangle's rim).
                let mut round: Vec<(Side, Option<usize>)> = Vec::new();
                for k in 0..4 {
                    let (a, z) = (c[ends[k].0], c[ends[k].1]);
                    let key = |which: u8| (sides[k].0, sides[k].1, sides[k].2, which);
                    if narrow[k] {
                        let first = if root(a, z, 0) <= root(a, z, 1) { 0 } else { 1 };
                        let pair = [(key(1), Some(first)), (key(2), Some(1 - first))];
                        // (The bottom and right sides run from their lower nodes, the top
                        // and left to them.)
                        if k < 2 {
                            round.extend(pair);
                        } else {
                            round.extend(pair.into_iter().rev());
                        }
                    } else if inside[ends[k].0] != inside[ends[k].1] {
                        let of = (real(a.0, a.1) && real(z.0, z.1)).then(|| {
                            let (ga, gz) = (lead(a.0, a.1), lead(z.0, z.1));
                            if ga[0] * gz[0] > 0.0 { 1 } else { 0 }
                        });
                        round.push((key(0), of));
                    }
                }
                let len = round.len();
                // Whether the square's rim is in contact just after its x-th crossing.
                let after = |x: usize| inside[0] == (x % 2 == 1);
                let whole = c.iter().all(|q| real(q.0, q.1));
                if !whole {
                    // Outside the rectangle nothing is in contact: each stretch is closed
                    // by itself, a strip between two nodes of the rim along the rim.
                    for x in (0..len).filter(|&x| after(x)) {
                        let (a, z) = (round[x], round[(x + 1) % len]);
                        if a.1.is_some() && z.1.is_some() {
                            let rim = (a.0.0, a.0.1, a.0.2, 3u8);
                            join(a.0, rim);
                            join(rim, z.0);
                        } else {
                            join(a.0, z.0);
                        }
                    }
                    continue;
                }
                // Each lead's zero through the square, from one of its crossings to another.
                let mut chords: Vec<(usize, usize, usize)> = Vec::new();
                let mut sound = len % 2 == 0;
                for k in 0..2 {
                    let xs: Vec<usize> = (0..len).filter(|&x| round[x].1 == Some(k)).collect();
                    match xs.len() {
                        0 => {}
                        2 => chords.push((xs[0], xs[1], k)),
                        4 => {
                            // (One on each side: the corners of the lead's sign at the
                            // middle are joined through it, the other two cut off.)
                            let p = nalgebra::center(&at(i, j), &at(i + 1, j + 1));
                            let mid = self.edge_lead(edge, k, p.x, p.y) > 0.0;
                            if mid == (lead(i, j)[k] > 0.0) {
                                chords.push((xs[0], xs[1], k));
                                chords.push((xs[2], xs[3], k));
                            } else {
                                chords.push((xs[3], xs[0], k));
                                chords.push((xs[1], xs[2], k));
                            }
                        }
                        _ => sound = false,
                    }
                }
                // Where one lead's zero crosses the other's within the square both are zero:
                // a corner of the contact, which lies in two of the four parts about it.
                let mut crossed: Vec<(usize, usize)> = Vec::new();
                let mut times = vec![0usize; chords.len()];
                for a in 0..chords.len() {
                    for z in a + 1..chords.len() {
                        let ((a0, a1, ka), (z0, z1, kz)) = (chords[a], chords[z]);
                        let (lo, hi) = (a0.min(a1), a0.max(a1));
                        let between = |x: usize| lo < x && x < hi;
                        if ka != kz && between(z0) != between(z1) {
                            crossed.push((a, z));
                            times[a] += 1;
                            times[z] += 1;
                        }
                    }
                }
                if !sound || times.iter().any(|&t| t > 1) {
                    for x in (0..len).filter(|&x| after(x)) {
                        join(round[x].0, round[(x + 1) % len].0);
                    }
                    continue;
                }
                for (k, ch) in chords.iter().enumerate() {
                    if times[k] == 0 {
                        join(round[ch.0].0, round[ch.1].0);
                    }
                }
                for (a, z) in crossed {
                    let mut e = [chords[a].0, chords[a].1, chords[z].0, chords[z].1];
                    e.sort_unstable();
                    let on = e.map(|x| round[x].0);
                    if after(e[0]) {
                        join(on[0], on[1]);
                        join(on[2], on[3]);
                    } else {
                        join(on[1], on[2]);
                        join(on[3], on[0]);
                    }
                }
            }
        }
        let nodes = |s: Side| {
            if s.2 {
                ((s.0, s.1), (s.0, s.1 + 1))
            } else {
                ((s.0, s.1), (s.0 + 1, s.1))
            }
        };
        // A crossing's bound and place.
        let place = |s: Side| -> (Bound, P2) {
            let (a, z) = nodes(s);
            if s.3 == 0 {
                return crossing(a, z);
            }
            let (pa, pz) = (at(a.0, a.1), at(z.0, z.1));
            let w = [root(a, z, 0), root(a, z, 1)];
            let first = if w[0] <= w[1] { 0 } else { 1 };
            match s.3 {
                1 => (Bound::Lead(faces[first]), pa + (pz - pa) * w[first]),
                2 => (Bound::Lead(faces[1 - first]), pa + (pz - pa) * w[1 - first]),
                _ => {
                    // (A side along t is on the edge's first or last column, one along s on
                    // the motion's first or last row.)
                    let bound = match (s.2, s.0, s.1) {
                        (true, 1, _) => Bound::Low,
                        (true, _, _) => Bound::High,
                        (false, _, 1) => Bound::Start,
                        (false, _, _) => Bound::End,
                    };
                    (bound, pa + (pz - pa) * (0.5 * (w[0] + w[1])))
                }
            }
        };
        let mut starts: Vec<Side> = links.keys().copied().collect();
        starts.sort_unstable();
        let mut seen: std::collections::HashSet<Side> = Default::default();
        let mut rings: Vec<(Vec<Arc>, f64)> = Vec::new();
        for start in starts {
            if !seen.insert(start) {
                continue;
            }
            let mut ring = vec![start];
            let (mut before, mut here) = (start, start);
            while let Some(&next) = links[&here]
                .iter()
                .find(|&&s| s != before && !seen.contains(&s))
            {
                seen.insert(next);
                ring.push(next);
                (before, here) = (here, next);
            }
            let mut pts: Vec<(Bound, P2)> = ring.iter().map(|&s| place(s)).collect();
            let mut area = 0.5
                * (0..pts.len())
                    .map(|k| {
                        let (p, q) = (pts[k].1, pts[(k + 1) % pts.len()].1);
                        p.x * q.y - q.x * p.y
                    })
                    .sum::<f64>();
            // (Anticlockwise: a ring is followed either way round.)
            if area < 0.0 {
                pts.reverse();
                area = -area;
            }
            // Its arcs: the stretches on one bound, from a change of bound round to it.
            let first = (0..pts.len())
                .find(|&k| pts[k].0 != pts[(k + pts.len() - 1) % pts.len()].0)
                .unwrap_or(0);
            let mut arcs: Vec<Arc> = Vec::new();
            for k in 0..pts.len() {
                let (bound, p) = pts[(first + k) % pts.len()];
                match arcs.last_mut() {
                    Some(a) if a.bound == bound => a.pts.push(p),
                    _ => arcs.push(Arc {
                        bound,
                        pts: vec![p],
                    }),
                }
            }
            // Each corner solved, and given to both the arcs that meet there.
            let count = arcs.len();
            if count > 1 {
                for k in 0..count {
                    let z = (k + 1) % count;
                    let seed = nalgebra::center(arcs[k].pts.last().unwrap(), &arcs[z].pts[0]);
                    let (last, next) = (arcs[k].pts.len() - 1, arcs[z].pts.get(1).copied());
                    let ends = [
                        (
                            arcs[k].pts[last],
                            last.checked_sub(1).map(|i| arcs[k].pts[i]),
                        ),
                        (arcs[z].pts[0], next),
                    ];
                    let node = self.corner(edge, arcs[k].bound, arcs[z].bound, seed, ends);
                    arcs[k].pts.push(node);
                    arcs[z].pts.insert(0, node);
                }
            }
            rings.push((arcs, area));
        }
        // A ring no wider than a node is one point of the edge's (s, t): where it meets no
        // other ring the contact's curve passes through that very point and has no part
        // here. (One at another ring's corner joins that ring's curves to the rectangle's
        // rim: two leads that cross at the edge's end, where its faces come smooth.)
        let near = |p: &P2, q: &P2| {
            let d = p - q;
            (d.x / (e.t[1] - e.t[0])).abs().max(d.y.abs()) <= tol::DIFF_STEP
        };
        let wide: Vec<bool> = rings
            .iter()
            .map(|(arcs, _)| {
                let first = arcs[0].pts[0];
                arcs.iter().flat_map(|a| &a.pts).any(|p| !near(p, &first))
            })
            .collect();
        let joins: Vec<bool> = (0..rings.len())
            .map(|i| {
                wide[i] || {
                    let at = rings[i].0[0].pts[0];
                    (0..rings.len()).filter(|&j| wide[j]).any(|j| {
                        rings[j].0.iter().any(|a| {
                            [a.pts.first(), a.pts.last()]
                                .into_iter()
                                .flatten()
                                .any(|p| near(p, &at))
                        })
                    })
                }
            })
            .collect();
        let mut kept = joins.iter();
        rings.retain(|_| *kept.next().unwrap_or(&true));
        // The corners of two leads, each by its ring and the arc that ends there: two parts
        // of the contact meet where the zeros cross, so each is another ring's too. Two found
        // at different crossings are given one: along a stretch its faces are all but smooth
        // across, an edge's two zeros cross again and again within the leads' round-off.
        let lead = |b: Bound| matches!(b, Bound::Lead(_));
        let corners: Vec<(usize, usize)> = (0..rings.len())
            .flat_map(|r| {
                let arcs = &rings[r].0;
                let n = arcs.len();
                (0..n)
                    .filter(move |&k| n > 1 && lead(arcs[k].bound) && lead(arcs[(k + 1) % n].bound))
                    .map(move |k| (r, k))
            })
            .collect();
        let at = |rings: &[(Vec<Arc>, f64)], (r, k): (usize, usize)| {
            rings[r].0[k].pts.last().copied().unwrap_or_else(P2::origin)
        };
        let cell = [(e.t[1] - e.t[0]) / n as f64, 1.0 / m as f64];
        let mut met = vec![false; corners.len()];
        for i in 0..corners.len() {
            for j in i + 1..corners.len() {
                if !met[i]
                    && !met[j]
                    && (at(&rings, corners[i]) - at(&rings, corners[j])).norm() <= tol::DIFF_STEP
                {
                    (met[i], met[j]) = (true, true);
                }
            }
        }
        loop {
            // The nearest two of different rings left, the one ending the bound the other
            // starts, within a cell of the grid of one another.
            let apart = |i: usize, j: usize| {
                let d = at(&rings, corners[i]) - at(&rings, corners[j]);
                (d.x / cell[0]).abs().max((d.y / cell[1]).abs())
            };
            let pair = (0..corners.len())
                .flat_map(|i| (i + 1..corners.len()).map(move |j| (i, j)))
                .filter(|&(i, j)| {
                    let ((ri, ki), (rj, kj)) = (corners[i], corners[j]);
                    let (ai, aj) = (&rings[ri].0, &rings[rj].0);
                    !met[i]
                        && !met[j]
                        && ri != rj
                        && ai[ki].bound == aj[(kj + 1) % aj.len()].bound
                        && aj[kj].bound == ai[(ki + 1) % ai.len()].bound
                        && apart(i, j) <= 1.0
                })
                .min_by(|a, z| apart(a.0, a.1).total_cmp(&apart(z.0, z.1)));
            let Some((i, j)) = pair else {
                break;
            };
            (met[i], met[j]) = (true, true);
            // (The larger ring's corner is kept.)
            let (keep, moved) = if rings[corners[i].0].1 >= rings[corners[j].0].1 {
                (corners[i], corners[j])
            } else {
                (corners[j], corners[i])
            };
            let node = at(&rings, keep);
            let arcs = &mut rings[moved.0].0;
            let next = (moved.1 + 1) % arcs.len();
            if let Some(p) = arcs[moved.1].pts.last_mut() {
                *p = node;
            }
            if let Some(p) = arcs[next].pts.first_mut() {
                *p = node;
            }
        }
        let mut out = Vec::new();
        for (mut arcs, area) in rings {
            // Each lead's curve as closely as its cubic must follow it.
            for a in &mut arcs {
                let Bound::Lead(face) = a.bound else {
                    continue;
                };
                a.pts = self.lead_refined(edge, face, std::mem::take(&mut a.pts));
            }
            out.push(EdgeLoop {
                edge,
                sharp,
                arcs,
                area,
            });
        }
        out
    }

    /// A curve of an edge's (s, t) along which `face`'s lead is zero, with points put
    /// between its own until the cubic through them in space follows it: as closely as a
    /// curve of the contact set must. (A piece of such a curve is not followed by the cubic
    /// through its own few points because the whole curve was by the cubic through all.)
    pub(super) fn lead_refined(&self, edge: usize, face: usize, pts: Vec<P2>) -> Vec<P2> {
        let e = &self.b.edges[edge];
        let k = self.edge_faces[edge]
            .iter()
            .position(|&f| f == face)
            .unwrap_or(0);
        let span = V2::new(e.t[1] - e.t[0], 1.0);
        let g = |q: &P2| self.edge_lead(edge, k, q.x, q.y);
        let mid = |p: &P2, q: &P2| {
            let middle = nalgebra::center(p, q);
            let mut m = middle;
            for _ in 0..4 {
                let h = tol::DIFF_STEP;
                let d = V2::new(
                    (g(&P2::new(m.x + h * span.x, m.y)) - g(&P2::new(m.x - h * span.x, m.y)))
                        / (2.0 * h),
                    (g(&P2::new(m.x, m.y + h * span.y)) - g(&P2::new(m.x, m.y - h * span.y)))
                        / (2.0 * h),
                );
                let n = d.norm_squared();
                if n <= f64::MIN_POSITIVE {
                    break;
                }
                let step = -d * (g(&m) / n);
                m = P2::new(m.x + step.x * span.x, m.y + step.y * span.y);
            }
            // (Not one come down farther off than the two are apart: the steps have left
            // the curve there, as [`Env::contact_between`]'s; the plain middle then. One
            // of the boat's came down off its edge's end.)
            let apart = |a: &P2, z: &P2| ((a.x - z.x) / span.x).hypot((a.y - z.y) / span.y);
            if apart(&m, &middle) <= apart(p, q) {
                return m;
            }
            // Then the nearest point of the curve straight across from the middle, by the
            // lead's sign: where the curve turns back between the two it stands farther off
            // than they are apart. (The plain middle only where it has none within two of
            // the grid's cells: one kept at a tip was half a micron off its contact, and no
            // sheet had the cell's boundary.)
            // (Two that are one point, as near as the lead's slope is read by, have nothing
            // between them, and no way across.)
            if apart(p, q) <= tol::DIFF_STEP {
                return middle;
            }
            let chord = V2::new((q.x - p.x) / span.x, q.y - p.y);
            let Some(way) = V2::new(-chord.y, chord.x).try_normalize(0.0) else {
                return middle;
            };
            let place = |d: f64| P2::new(middle.x + d * way.x * span.x, middle.y + d * way.y);
            let held = |q: &P2| {
                (e.t[0].min(e.t[1])..=e.t[0].max(e.t[1])).contains(&q.x)
                    && (0.0..=1.0).contains(&q.y)
            };
            let here = g(&middle);
            let mut reach = [(0.0, here); 2];
            let least = apart(p, q) / 64.0;
            let most = 2.0 / GRID.0.min(GRID.1) as f64;
            for k in 0.. {
                let far = least * 2f64.powi(k);
                if far > most {
                    break;
                }
                for (side, near) in [1.0, -1.0].into_iter().zip(&mut reach) {
                    let d = side * far;
                    if !held(&place(d)) {
                        continue;
                    }
                    let there = g(&place(d));
                    if (there > 0.0) != (here > 0.0) {
                        let root = crate::native::math::bracket_root(
                            |d| Some(g(&place(d))),
                            *near,
                            (d, there),
                        );
                        return place(root);
                    }
                    *near = (d, there);
                }
            }
            middle
        };
        let at = |q: &P2| self.world(&e.curve.point(q.x), q.y);
        refined(pts, &mid, &at, 0.25 * tol::REL_CONFUSION * self.size)
    }

    /// Where two bounds of an edge's region meet, nearest `seed`: both leads zero, a lead
    /// zero at an end of the edge or of the motion, or a corner of the (s, t) rectangle.
    /// `ends` are the two bounds' curves there: each one's point nearest the corner and, where
    /// it has one, the point before that.
    fn corner(&self, edge: usize, a: Bound, z: Bound, seed: P2, ends: [(P2, Option<P2>); 2]) -> P2 {
        let e = &self.b.edges[edge];
        let which = |face: usize| {
            self.edge_faces[edge]
                .iter()
                .position(|&f| f == face)
                .unwrap_or(0)
        };
        // What a bound holds fixed: s, t, or a lead at zero.
        let fixed = |b: Bound| match b {
            Bound::Low => (Some(e.t[0]), None, None),
            Bound::High => (Some(e.t[1]), None, None),
            Bound::Start => (None, Some(0.0), None),
            Bound::End => (None, Some(1.0), None),
            Bound::Lead(face) => (None, None, Some(which(face))),
        };
        let (fa, fz) = (fixed(a), fixed(z));
        let mut q = seed;
        if let Some(s) = fa.0.or(fz.0) {
            q.x = s;
        }
        if let Some(t) = fa.1.or(fz.1) {
            q.y = t;
        }
        let leads: Vec<usize> = [fa.2, fz.2].into_iter().flatten().collect();
        let free: Vec<usize> = [
            (fa.0.or(fz.0).is_none()).then_some(0),
            (fa.1.or(fz.1).is_none()).then_some(1),
        ]
        .into_iter()
        .flatten()
        .collect();
        if leads.is_empty()
            || leads.len() != free.len()
            || (leads.len() == 2 && leads[0] == leads[1])
        {
            return q;
        }
        let span = [e.t[1] - e.t[0], 1.0];
        let g = |q: &P2, k: usize| self.edge_lead(edge, k, q.x, q.y);
        // Two leads' zeros: the one followed on from its last point to the other, or the
        // other back from its first. Do not start with Newton's steps from between the two:
        // they rest at whichever crossing is nearest (the zeros of faces all but smooth
        // across the edge cross every few hundredths of it) and leap a lead that is steep
        // only near its zero (a tight bend of a face).
        let ahead = (leads.len() == 2)
            .then(|| {
                [0, 1].into_iter().find_map(|i| {
                    let (at, behind) = ends[i];
                    self.corner_ahead(edge, leads[i], leads[1 - i], at, behind, i == 0, seed)
                })
            })
            .flatten();
        // (`CADRS_SWEEP_EDGE=<n>`: that edge's corners of two leads.)
        if leads.len() == 2
            && std::env::var("CADRS_SWEEP_EDGE")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                == Some(edge)
        {
            eprintln!(
                "    edge {edge}: the corner of {a:?} and {z:?} from {seed:.7?}: ahead {ahead:.7?} from {ends:.7?}; the leads there {:?}",
                ahead.map(|at| [g(&at, leads[0]), g(&at, leads[1])])
            );
        }
        if let Some(at) = ahead {
            return at;
        }
        // Newton's steps from the seed.
        for _ in 0..30 {
            let r: Vec<f64> = leads.iter().map(|&k| g(&q, k)).collect();
            // (The leads' slopes along the free parameters, by a step each way.)
            let slope = |k: usize, axis: usize| {
                let h = tol::DIFF_STEP * span[axis];
                let (mut up, mut down) = (q, q);
                up[axis] += h;
                down[axis] -= h;
                (g(&up, k) - g(&down, k)) / (2.0 * h)
            };
            let step: Vec<f64> = if leads.len() == 1 {
                vec![-r[0] / slope(leads[0], free[0])]
            } else {
                let m = nalgebra::Matrix2::new(
                    slope(leads[0], 0),
                    slope(leads[0], 1),
                    slope(leads[1], 0),
                    slope(leads[1], 1),
                );
                match m.try_inverse() {
                    Some(inv) => {
                        let d = inv * nalgebra::Vector2::new(-r[0], -r[1]);
                        vec![d.x, d.y]
                    }
                    None => return q,
                }
            };
            if step.iter().any(|d| !d.is_finite()) {
                return q;
            }
            // (No farther than a cell of the grid from the seed: another root's is not this.)
            let mut next = q;
            for (&axis, d) in free.iter().zip(&step) {
                next[axis] += d;
            }
            let far = (0..2).any(|axis| {
                (next[axis] - seed[axis]).abs() > 2.0 * span[axis] / [GRID.0, GRID.1][axis] as f64
            });
            if far {
                return q;
            }
            q = next;
            if (0..free.len()).all(|i| step[i].abs() <= tol::REL_FINE * span[free[i]]) {
                break;
            }
        }
        q
    }

    /// Where the zero of the edge's lead `ka`, followed from its point `at`, first meets the
    /// zero of its lead `kz`: found by the two leads' signs alone. Followed away from
    /// `behind`; with no point behind, the way its region's boundary runs (the contact on its
    /// left) if `forward`, else against it. None where it meets none within two cells of the
    /// grid from `seed`.
    #[allow(clippy::too_many_arguments)]
    fn corner_ahead(
        &self,
        edge: usize,
        ka: usize,
        kz: usize,
        at: P2,
        behind: Option<P2>,
        forward: bool,
        seed: P2,
    ) -> Option<P2> {
        use crate::native::math::bracket_root;
        let e = &self.b.edges[edge];
        let (lo, hi) = ([e.t[0], 0.0], [e.t[1], 1.0]);
        let span = [e.t[1] - e.t[0], 1.0];
        let cell = [span[0] / GRID.0 as f64, span[1] / GRID.1 as f64];
        let g = |q: &P2, k: usize| self.edge_lead(edge, k, q.x, q.y);
        // The lead's change over each parameter's whole span, as it changes here.
        let change = [0, 1].map(|axis| {
            let h = tol::DIFF_STEP * span[axis];
            let (mut up, mut down) = (at, at);
            up[axis] = (at[axis] + h).min(hi[axis]);
            down[axis] = (at[axis] - h).max(lo[axis]);
            (g(&up, ka) - g(&down, ka)) / (up[axis] - down[axis]) * span[axis]
        });
        // The parameter the zero runs along here: the one its lead changes less along.
        let along = if change[1].abs() >= change[0].abs() {
            0
        } else {
            1
        };
        let across = 1 - along;
        // The zero's point at a value of that parameter, about a guess of the other: the
        // nearest change of the lead's sign to either side of the guess.
        let on = |x: f64, guess: f64| -> Option<P2> {
            let place = |y: f64| {
                let mut q = at;
                q[along] = x;
                q[across] = y.clamp(lo[across], hi[across]);
                q
            };
            let here = g(&place(guess), ka);
            if here == 0.0 {
                return Some(place(guess));
            }
            (0..=WIDENINGS).find_map(|w| {
                let reach = cell[across] * 2f64.powi(w - WIDENINGS + 1);
                [guess - reach, guess + reach].into_iter().find_map(|y| {
                    let there = g(&place(y), ka);
                    ((there > 0.0) != (here > 0.0)).then(|| {
                        place(bracket_root(
                            |y| Some(g(&place(y), ka)),
                            (guess, here),
                            (y, there),
                        ))
                    })
                })
            })
        };
        // The other lead along the zero, by that parameter.
        let other = |x: f64, guess: f64| on(x, guess).map(|q| (q, g(&q, kz)));
        let start = g(&at, kz);
        if start == 0.0 {
            return Some(at);
        }
        let first = cell[along] / STRIDES as f64;
        let way = match behind.map(|b| at[along] - b[along]) {
            Some(d) if d.abs() > tol::REL_FINE * span[along] => d.signum(),
            _ => {
                // (A boundary runs with its contact on the left, and the contact is where
                // the two leads differ in sign: this one's there is not the other's here.)
                let left = if along == 0 { change[1] } else { -change[0] };
                if left == 0.0 {
                    return None;
                }
                let runs = -(left * start).signum();
                if forward { runs } else { -runs }
            }
        };
        // Strides along the zero, each twice the last, to where the other lead has changed
        // sign.
        let (mut near, mut far) = ((at[along], at, start), None);
        // (The last stride ends at the edge's end, the motion's or two cells from the seed.)
        let end = if way > 0.0 {
            hi[along].min(seed[along] + 2.0 * cell[along])
        } else {
            lo[along].max(seed[along] - 2.0 * cell[along])
        };
        for k in 1..=STRIDES.ilog2() + 2 {
            let x = at[along] + way * first * (2f64.powi(k as i32) - 1.0);
            let last = (x - end) * way >= 0.0;
            let x = if last { end } else { x };
            if (x - near.0) * way <= 0.0 {
                break;
            }
            let (q, v) = other(x, near.1[across])?;
            if (v > 0.0) != (start > 0.0) {
                far = Some((x, q, v));
                break;
            }
            if last {
                break;
            }
            near = (x, q, v);
        }
        let far = far?;
        // (The guess across at a value between the two: the line between their points.)
        let guess = |x: f64| {
            let w = (x - near.0) / (far.0 - near.0);
            near.1[across] + (far.1[across] - near.1[across]) * w
        };
        let x = bracket_root(
            |x| other(x, guess(x)).map(|(_, v)| v),
            (near.0, near.2),
            (far.0, far.2),
        );
        on(x, guess(x))
    }

    /// Every sharp edge's parts of the contact set ([`Env::edge_loops`]).
    pub(crate) fn edges_loops(&self) -> Vec<EdgeLoop> {
        use rayon::prelude::*;
        let loops: Vec<EdgeLoop> = (0..self.b.edges.len())
            .into_par_iter()
            .flat_map_iter(|edge| self.edge_loops(edge))
            .collect();
        // (`CADRS_SWEEP_EDGE=<n>`: that edge's loops, each arc by its bound and ends.)
        if let Some(edge) = std::env::var("CADRS_SWEEP_EDGE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
        {
            let e = &self.b.edges[edge];
            eprintln!(
                "    edge {edge}: s {:.5}..{:.5}, faces {:?}, sharp {}, hollow {}",
                e.t[0],
                e.t[1],
                &self.edge_faces[edge],
                self.sharp(edge),
                self.hollow(edge)
            );
            // (`CADRS_SWEEP_EDGE_BOX=s0,s1,t0,t1`: the two leads' signs over that box, t
            // upward: A both out, D both in, b and c one of each.)
            let bx: Vec<f64> = std::env::var("CADRS_SWEEP_EDGE_BOX")
                .ok()
                .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
                .unwrap_or_default();
            if let [s0, s1, t0, t1] = bx[..] {
                for j in (0..=32).rev() {
                    let t = t0 + (t1 - t0) * j as f64 / 32.0;
                    let row: String = (0..=96)
                        .map(|i| {
                            let s = s0 + (s1 - s0) * i as f64 / 96.0;
                            let g = [0, 1].map(|k| self.edge_lead(edge, k, s, t) > 0.0);
                            match g {
                                [true, true] => 'A',
                                [true, false] => 'b',
                                [false, true] => 'c',
                                [false, false] => 'D',
                            }
                        })
                        .collect();
                    eprintln!("      {t:.5} {row}");
                }
            }
            for l in loops.iter().filter(|l| l.edge == edge) {
                eprintln!("    edge {edge}: a loop of area {:.3e}:", l.area);
                for a in &l.arcs {
                    eprintln!(
                        "      {:?}: {} points from {:.6?} to {:.6?}",
                        a.bound,
                        a.pts.len(),
                        a.pts[0],
                        a.pts[a.pts.len() - 1]
                    );
                }
            }
        }
        loops
    }
}

/// Where a face's contact curve on an edge ([`LeadArc`]) ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ArcEnd {
    /// At a vertex of the body, at an instant: the curve runs on along the face's next edge
    /// there.
    Vertex(usize, f64),
    /// At the motion's start (false) or end (true), at the edge's s: the curve runs on over
    /// the face, along its contact then.
    Time(bool, f64),
    /// Where the edge's other face's lead is zero too.
    Crossing(P2),
    /// Where a cut of a face's contact ([`cut::TimeCut`]) meets the curve, at that point of
    /// the edge's (s, t): the curve runs on as its next piece.
    Split(P2),
    /// Nowhere: the curve is closed.
    Closed,
}

/// A curve in an edge's (s, t) along which a face's lead is zero: where that face's contact
/// runs off the edge, a piece of the boundary of the face's part of the contact set.
#[derive(Clone, Debug)]
pub(crate) struct LeadArc {
    pub edge: usize,
    /// The face whose lead is zero, and for an edge smooth across its other face too.
    pub faces: Vec<usize>,
    pub pts: Vec<P2>,
    pub ends: [ArcEnd; 2],
    /// The edge's loop it is an arc of, and which.
    pub source: (usize, usize),
}

/// How far past its outline a contact's sheet is fitted, by the outline's span.
const OUTLINE_PAD: f64 = 0.01;

impl Env<'_> {
    /// Every face's contact curves on its edges, from the edges' loops.
    pub(crate) fn lead_arcs(&self, loops: &[EdgeLoop]) -> Vec<LeadArc> {
        let mut out = Vec::new();
        for (li, l) in loops.iter().enumerate() {
            let e = &self.b.edges[l.edge];
            let n = l.arcs.len();
            for (k, a) in l.arcs.iter().enumerate() {
                let Bound::Lead(face) = a.bound else {
                    continue;
                };
                let end = |other: Bound, p: &P2| match other {
                    Bound::Low => ArcEnd::Vertex(e.v[0], p.y),
                    Bound::High => ArcEnd::Vertex(e.v[1], p.y),
                    Bound::Start => ArcEnd::Time(false, p.x),
                    Bound::End => ArcEnd::Time(true, p.x),
                    Bound::Lead(_) => ArcEnd::Crossing(*p),
                };
                let ends = if n == 1 {
                    [ArcEnd::Closed; 2]
                } else {
                    [
                        end(l.arcs[(k + n - 1) % n].bound, &a.pts[0]),
                        end(l.arcs[(k + 1) % n].bound, a.pts.last().unwrap()),
                    ]
                };
                out.push(LeadArc {
                    edge: l.edge,
                    faces: if l.sharp {
                        vec![face]
                    } else {
                        self.edge_faces[l.edge].to_vec()
                    },
                    pts: a.pts.clone(),
                    ends,
                    source: (li, k),
                });
            }
        }
        out
    }

    /// The curves that run through a corner of the body at one pass of the contact, ended at
    /// one instant. Each edge finds its own from the normals of its faces there, and where
    /// three faces all but smooth across their edges meet, those part: by 1e-6 of the boat's
    /// tumble, 4.5e-4 mm of the corner's path, and the boundary of each contact there ran out
    /// to the one, back to the other, and over its own cut. The instant taken is the one of
    /// theirs that leaves the sheets the least, and only where none of them leaves the sheets
    /// it parts by more than their fit: those are all but one sheet there, and where on it
    /// they meet is theirs to say. What was an outline run to and fro is one point.
    fn one_instant(&self, loops: &mut [EdgeLoop], arcs: &mut [LeadArc]) {
        let fit = tol::REL_CONFUSION * self.size;
        let near = tol::REL_POINT * self.size;
        // (As far as the faces' cycles join two curves' ends by.)
        let window = 100.0 * tol::DIFF_STEP;
        let mut at: std::collections::BTreeMap<usize, Vec<(usize, usize, f64)>> =
            Default::default();
        for (i, a) in arcs.iter().enumerate() {
            for (k, end) in a.ends.iter().enumerate() {
                if let ArcEnd::Vertex(v, t) = *end
                    && t > tol::DIFF_STEP
                    && t < 1.0 - tol::DIFF_STEP
                {
                    at.entry(v).or_default().push((i, k, t));
                }
            }
        }
        // How far the body's corner at `t` is off the sheets of the faces the curve ended
        // there parts. It touches each at that face's own instant; between the two it goes
        // in or out by no more than its rate times the time between
        // (`lean/Sweep/Corner.lean`, `off_sheet_le`), however far it goes along the sheet.
        let off = |a: &LeadArc, k: usize, t: f64| -> f64 {
            let s = a.pts[if k == 0 { 0 } else { a.pts.len() - 1 }].x;
            let faces = &self.edge_faces[a.edge];
            (0..faces.len())
                .filter(|&i| a.faces.contains(&faces[i]))
                .map(|i| {
                    let ArcEnd::Vertex(_, own) = a.ends[k] else {
                        return f64::INFINITY;
                    };
                    let rate = |t: f64| self.edge_lead(a.edge, i, s, t).abs();
                    rate(t).max(rate(own)) * (t - own).abs()
                })
                .fold(0.0, f64::max)
        };
        // Whether the corner's path beside the curve in its edge's loop still runs the same
        // way with the curve ended at `t`.
        let room = |loops: &[EdgeLoop], a: &LeadArc, k: usize, t: f64| -> bool {
            let (li, m) = a.source;
            let around = &loops[li].arcs;
            let n = around.len();
            let pts = &around[if k == 0 { (m + n - 1) % n } else { (m + 1) % n }].pts;
            let ArcEnd::Vertex(_, own) = a.ends[k] else {
                return false;
            };
            let at = if k == 0 { 0 } else { pts.len() - 1 };
            pts.len() < 2 || (pts[at].y - t) * (pts[at].y - own) > 0.0
        };
        let (mut joined, mut apart) = (0, 0);
        for (v, ends) in at {
            let place = |t: f64| self.world(&self.b.verts[v].p, t);
            let mut left = ends;
            while let Some(first) = left.pop() {
                // Those of one pass: each with a face of another's, at about its instant.
                let mut pass = vec![first];
                while let Some(m) = left.iter().position(|x| {
                    pass.iter().any(|y| {
                        (x.2 - y.2).abs() <= window
                            && arcs[x.0].faces.iter().any(|f| arcs[y.0].faces.contains(f))
                    })
                }) {
                    pass.push(left.swap_remove(m));
                }
                let spread = pass
                    .iter()
                    .flat_map(|x| pass.iter().map(move |y| (x.2, y.2)))
                    .map(|(a, z)| (place(a) - place(z)).norm())
                    .fold(0.0, f64::max);
                // (As one already; or a face whose contact comes to the corner twice.)
                let twice =
                    |f: &usize| pass.iter().filter(|x| arcs[x.0].faces.contains(f)).count() > 2;
                if spread <= near || pass.iter().any(|x| arcs[x.0].faces.iter().any(twice)) {
                    continue;
                }
                // (Moved by more of a curve than a sheet is fitted past its outline, the
                // corner may lie where a sheet beside it has no contact: one of the boat's,
                // moved by half of a curve 0.03 mm long, had none to fit.)
                let long = |a: &LeadArc| -> f64 {
                    let c = &self.b.edges[a.edge].curve;
                    let ps: Vec<P3> = a
                        .pts
                        .iter()
                        .map(|q| self.world(&c.point(q.x), q.y))
                        .collect();
                    ps.windows(2).map(|w| (w[1] - w[0]).norm()).sum()
                };
                if pass.iter().any(|x| spread > OUTLINE_PAD * long(&arcs[x.0])) {
                    apart += 1;
                    continue;
                }
                let best = pass
                    .iter()
                    .filter(|x| pass.iter().all(|&(i, k, _)| room(loops, &arcs[i], k, x.2)))
                    .map(|x| {
                        let worst = pass
                            .iter()
                            .map(|&(i, k, _)| off(&arcs[i], k, x.2))
                            .fold(0.0, f64::max);
                        (worst, x.2)
                    })
                    .min_by(|a, z| a.0.total_cmp(&z.0));
                let Some((worst, t)) = best.filter(|b| b.0 <= fit) else {
                    apart += 1;
                    if crate::native::env_flag!("CADRS_SWEEP_LINKS") {
                        let each: Vec<String> = pass
                            .iter()
                            .map(|&(i, k, t)| {
                                let a = &arcs[i];
                                let off: Vec<String> = pass
                                    .iter()
                                    .map(|x| format!("{:.1e}", off(a, k, x.2)))
                                    .collect();
                                format!("{:?} {:?} {t:.9} {off:?}", a.edge, a.faces)
                            })
                            .collect();
                        eprintln!(
                            "    corner {v}: {} curves' ends {spread:.2e} apart left, {:.2e} off at best: {each:?}",
                            pass.len(),
                            best.map_or(f64::INFINITY, |b| b.0)
                        );
                    }
                    continue;
                };
                joined += 1;
                if crate::native::env_flag!("CADRS_SWEEP_LINKS") {
                    eprintln!(
                        "    corner {v}: {} curves' ends {spread:.2e} apart put at {t:.9}, {worst:.2e} off the sheets",
                        pass.len()
                    );
                }
                let w = place(t);
                for (i, k, was) in pass {
                    if was == t {
                        continue;
                    }
                    let a = &mut arcs[i];
                    let c = &self.b.edges[a.edge].curve;
                    let gap = (place(was) - w).norm();
                    if k == 0 {
                        a.pts.reverse();
                    }
                    // (What of it lies beyond the new end is left out.)
                    let end = a.pts.pop().unwrap();
                    while a.pts.len() > 1
                        && (self
                            .world(&c.point(a.pts[a.pts.len() - 1].x), a.pts[a.pts.len() - 1].y)
                            - w)
                            .norm()
                            <= 4.0 * gap
                    {
                        a.pts.pop();
                    }
                    a.pts.push(P2::new(end.x, t));
                    if k == 0 {
                        a.pts.reverse();
                    }
                    a.ends[k] = ArcEnd::Vertex(v, t);
                    // Its edge's loop has it so, and the corner's path there from it on.
                    let (li, m) = a.source;
                    let around = &mut loops[li].arcs;
                    around[m].pts = a.pts.clone();
                    let n = around.len();
                    let beside = &mut around[if k == 0 { (m + n - 1) % n } else { (m + 1) % n }];
                    let q = if k == 0 {
                        beside.pts.last_mut()
                    } else {
                        beside.pts.first_mut()
                    };
                    if let Some(q) = q {
                        q.y = t;
                    }
                }
            }
        }
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") && joined + apart > 0 {
            eprintln!(
                "  contact set: {joined} corners' curves ended at one instant, those of {apart} left at their own"
            );
        }
    }

    /// The contact set's cells from the body alone, listed (`CADRS_SWEEP_CONTACT=1`).
    pub(crate) fn report_contact(&self) {
        let t0 = web_time::Instant::now();
        let loops = self.edges_loops();
        let arcs = self.lead_arcs(&loops);
        let links = self.time_links(&arcs);
        eprintln!(
            "  {} contacts at the motion's ends, {} of them reaching no curve's end",
            links.len(),
            links.iter().filter(|l| l.to.is_none()).count()
        );
        let edges = self.b.edges.len();
        let sharp = (0..edges)
            .filter(|&e| loops.iter().any(|l| l.edge == e && l.sharp))
            .count();
        let skipped = (0..edges)
            .filter(|&e| {
                let f = &self.edge_faces[e];
                self.b.edges[e].degenerate || f.len() != 2 || f[0] == f[1]
            })
            .count();
        eprintln!(
            "contact set: {} regions on {sharp} sharp edges of {edges} ({skipped} seams or points passed over), {} curves of the faces' contacts, in {:.1} s",
            loops.iter().filter(|l| l.sharp).count(),
            arcs.len(),
            t0.elapsed().as_secs_f64()
        );
        for l in loops.iter().filter(|l| l.sharp) {
            let (mut lo, mut hi) = (l.arcs[0].pts[0], l.arcs[0].pts[0]);
            for p in l.arcs.iter().flat_map(|a| &a.pts) {
                (lo, hi) = (lo.inf(p), hi.sup(p));
            }
            eprintln!(
                "  edge {} area {:.4}, s {:.3}..{:.3}, t {:.4}..{:.4}: {:?}",
                l.edge,
                l.area,
                lo.x,
                hi.x,
                lo.y,
                hi.y,
                l.arcs
                    .iter()
                    .map(|a| (a.bound, a.pts.len()))
                    .collect::<Vec<_>>()
            );
        }
        // Each face's curves: their ends at a vertex pair up, one on each of the face's two
        // edges there, at one instant.
        for face in 0..self.b.faces.len() {
            let mine: Vec<&LeadArc> = arcs.iter().filter(|a| a.faces.contains(&face)).collect();
            let mut at_vertex: Vec<(usize, f64)> = Vec::new();
            let (mut timed, mut crossings, mut closed) = (0, 0, 0);
            for a in &mine {
                for end in a.ends {
                    match end {
                        ArcEnd::Vertex(v, t) => at_vertex.push((v, t)),
                        ArcEnd::Time(..) => timed += 1,
                        ArcEnd::Crossing(_) | ArcEnd::Split(_) => crossings += 1,
                        ArcEnd::Closed => closed += 1,
                    }
                }
            }
            let mut alone = Vec::new();
            let mut left = at_vertex.clone();
            while let Some((v, t)) = left.pop() {
                match left
                    .iter()
                    .position(|q| q.0 == v && (q.1 - t).abs() <= tol::DIFF_STEP)
                {
                    Some(k) => {
                        left.swap_remove(k);
                    }
                    None => alone.push((v, t)),
                }
            }
            let (cycles, loose) = self.face_cycles(face, &arcs, &links);
            eprintln!(
                "  face {face}: {} boundaries of {:?} curves, {loose} left open",
                cycles.len(),
                cycles.iter().map(|c| c.len()).collect::<Vec<_>>()
            );
            eprintln!(
                "  face {face}: {} curves; ends: {} at vertices ({} without a partner: {:?}), {timed} at the motion's ends, {crossings} at crossings, {} closed",
                mine.len(),
                at_vertex.len(),
                alone.len(),
                &alone[..alone.len().min(6)],
                closed / 2
            );
        }
    }
}

/// What [`Env::contact_made`] gives: the contact set as a body with each face's own
/// surface, or the body's faces that have a contact no surface fits.
pub(crate) enum Contact {
    Made(Body, Vec<Own>),
    Unfit(Vec<usize>),
}

/// How [`Env::contact_march`] sets out along a contact: into the face from a point of its
/// boundary, each way that is strictly within the face in so many steps, or along a way given
/// (in the measure of the face's box) from a point within it.
enum Way {
    Into,
    Both(usize),
    Along(V2),
}

/// A face's contact where the motion starts or ends, from one of its curves' ends over the
/// face to another's: where the face's part of the contact set meets the face itself, placed
/// there.
#[derive(Clone, Debug)]
pub(crate) struct TimeLink {
    pub face: usize,
    /// At the motion's end (else its start).
    pub end: bool,
    /// The two curves' ends it joins: each a curve of [`Env::lead_arcs`] and which end of it;
    /// None where the contact runs off the face at no curve's end.
    pub from: (usize, usize),
    pub to: Option<(usize, usize)>,
    /// Its points in the face's (u, v), from `from` to `to`.
    pub uvs: Vec<P2>,
}

impl Env<'_> {
    /// The edge's point of parameter s in the face's (u, v).
    fn uv_on(&self, face: usize, edge: usize, s: f64) -> P2 {
        // (By the face's own curve along the edge: a projection has no u at a pole.)
        if let Some(c) = self.b.faces[face]
            .loops
            .iter()
            .flatten()
            .find(|c| c.edge == edge)
        {
            let q = c.pc.point(s);
            return P2::new(q.x, q.y);
        }
        let (u, v) = self.b.faces[face]
            .surf
            .project(&self.b.edges[edge].curve.point(s), None);
        self.in_face(face, P2::new(u, v))
    }

    /// Where a face's own surface ends in u and in v: a spline's range, or its curve's of an
    /// extrusion or a surface of revolution. None of a way it has no end in.
    fn surface_ends(&self, face: usize) -> [Option<(f64, f64)>; 2] {
        use crate::native::Surface;
        match &self.b.faces[face].surf {
            Surface::Nurbs(n) => {
                let (u, v) = n.range();
                [Some(u), Some(v)]
            }
            Surface::Extrusion { c, .. } => [c.nurbs_range(), None],
            Surface::Revolution { m, .. } => [None, m.nurbs_range()],
            _ => [None, None],
        }
    }

    /// (`CADRS_SWEEP_DEBUG`: a face's kind of surface and the size of its box in (u, v), for
    /// a refusal's message.)
    fn face_over(&self, face: usize) -> String {
        if !crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            return String::new();
        }
        use crate::native::Surface;
        let surf = &self.b.faces[face].surf;
        let kind = match surf {
            Surface::Nurbs(_) => "B-spline".to_string(),
            Surface::Extrusion { .. } => "extrusion".to_string(),
            Surface::Revolution { .. } => "revolution".to_string(),
            Surface::RollingBall(_) => "rolling ball".to_string(),
            other => format!("{:?}", other.kind()).to_lowercase(),
        };
        let mut pts = self.polys[face].iter().flatten();
        let Some(first) = pts.next() else {
            return format!(" ({kind})");
        };
        let (lo, hi) = pts.fold((*first, *first), |(lo, hi), p| (lo.inf(p), hi.sup(p)));
        let mid = nalgebra::center(&lo, &hi);
        format!(
            " ({kind} over {:.1e} by {:.1e}, {:.1e} mm by {:.1e} mm)",
            hi.x - lo.x,
            hi.y - lo.y,
            (surf.eval(hi.x, mid.y) - surf.eval(lo.x, mid.y)).norm(),
            (surf.eval(mid.x, hi.y) - surf.eval(mid.x, lo.y)).norm()
        )
    }

    /// A point of a face's surface in the turn of its closed parameters that the face lies in.
    fn in_face(&self, face: usize, q: P2) -> P2 {
        use std::f64::consts::TAU;
        let s = &self.b.faces[face].surf;
        let Some((lo, hi)) = self.uv_boxes[face] else {
            return q;
        };
        let near = |x: f64, lo: f64, hi: f64| {
            [x - TAU, x, x + TAU]
                .into_iter()
                .min_by(|a, z| {
                    let off = |x: f64| (lo - x).max(x - hi).max(0.0);
                    off(*a).total_cmp(&off(*z))
                })
                .unwrap_or(x)
        };
        P2::new(
            if s.u_periodic() {
                near(q.x, lo.x, hi.x)
            } else {
                q.x
            },
            if s.v_periodic() {
                near(q.y, lo.y, hi.y)
            } else {
                q.y
            },
        )
    }

    /// The face's contact at t followed from a point of the face's boundary over the face
    /// until it leaves: its points in (u, v), the first `from`.
    fn contact_across(&self, face: usize, t: f64, from: P2) -> Vec<P2> {
        self.contact_march(face, t, from, Way::Into)
            .pop()
            .unwrap_or_else(|| vec![from])
    }

    /// [`Env::contact_across`] each way along the contact that comes strictly within the
    /// face in `enter` steps: none from a point where the contact only touches the face.
    fn contact_ways(&self, face: usize, t: f64, from: P2, enter: usize) -> Vec<Vec<P2>> {
        self.contact_march(face, t, from, Way::Both(enter))
    }

    /// [`Env::contact_across`] from a point within the face, setting out along `way` (in
    /// the measure of the face's box): None of a contact followed no step.
    fn contact_along(&self, face: usize, t: f64, from: P2, way: V2) -> Option<Vec<P2>> {
        self.contact_march(face, t, from, Way::Along(way))
            .pop()
            .filter(|uvs| uvs.len() > 1)
    }

    /// The face's contact at t followed from `from`, set out as `how` says.
    fn contact_march(&self, face: usize, t: f64, from: P2, how: Way) -> Vec<Vec<P2>> {
        let polys = &self.polys[face];
        let surf = &self.b.faces[face].surf;
        let (mut lo, mut hi) = (from, from);
        for p in polys.iter().flatten() {
            (lo, hi) = (lo.inf(p), hi.sup(p));
        }
        let span = (hi - lo).map(|x| x.max(tol::TINY));
        let g = |q: &P2| self.lead(face, *q, t);
        // The lead's slope in (u, v) scaled to the face's box.
        let slope = |q: &P2| {
            let h = tol::DIFF_STEP;
            V2::new(
                (g(&P2::new(q.x + h * span.x, q.y)) - g(&P2::new(q.x - h * span.x, q.y)))
                    / (2.0 * h),
                (g(&P2::new(q.x, q.y + h * span.y)) - g(&P2::new(q.x, q.y - h * span.y)))
                    / (2.0 * h),
            )
        };
        let moved = |q: &P2, d: V2| P2::new(q.x + d.x * span.x, q.y + d.y * span.y);
        let apart = |p: &P2, q: &P2| ((p.x - q.x) / span.x).hypot((p.y - q.y) / span.y);
        // (And whether it came onto the contact.)
        let onto = |mut q: P2| {
            let mut last = f64::INFINITY;
            for _ in 0..4 {
                let d = slope(&q);
                let n = d.norm_squared();
                if n <= f64::MIN_POSITIVE {
                    break;
                }
                let step = -d * (g(&q) / n);
                last = step.norm();
                q = moved(&q, step);
            }
            (q, last <= tol::DIFF_STEP)
        };
        /// The longest step, in the measure of the face's box; how many times one is halved
        /// where the contact turns; and how far off its line a step may come down, as a
        /// share of it.
        const STEP: f64 = 0.01;
        const HALVED: usize = 12;
        const OFF: f64 = 0.25;
        let along = |q: &P2| {
            let d = slope(q);
            V2::new(-d.y, d.x).try_normalize(f64::MIN_POSITIVE)
        };
        let inside = |q: &P2| self.face_holds(face, q.x, q.y, true);
        // (The contact from `from` one way: None where it is not strictly within the face
        // in `enter` steps, having kept to the face's boundary until then.)
        let march = |from: P2, mut way: V2, enter: Option<usize>| -> Option<Vec<P2>> {
            let mut within = enter.is_none();
            let mut out = vec![from];
            let mut q = from;
            let mut len = STEP;
            for step in 0..4000 {
                // A step that comes down by its own line. Do not take the longest one
                // whatever it finds: where the contact turned within a step (a thin face's
                // box is no measure of its turns) that came down on another of its curves,
                // and the cut made of the two ran through the cell.
                let mut taken = None;
                for _ in 0..=HALVED {
                    let ahead = moved(&q, way * len);
                    let (next, on) = onto(ahead);
                    // (And along the curve come down on: an arc that leaves its line by a
                    // quarter of a step has turned by twice that angle, and one turned by
                    // more is another of the contact's curves, crossed.)
                    let turned = (1.0 - OFF * OFF) / (1.0 + OFF * OFF);
                    if on
                        && apart(&next, &ahead) <= OFF * len
                        && along(&next).is_none_or(|d| d.dot(&way).abs() >= turned)
                    {
                        taken = Some(next);
                        break;
                    }
                    len *= 0.5;
                }
                // (None at any length: the contact has a corner here, or ends.)
                let Some(next) = taken else {
                    break;
                };
                len = (2.0 * len).min(STEP);
                if within {
                    if !inside(&next) {
                        break;
                    }
                } else if inside(&next) {
                    within = true;
                } else if !self.face_holds(face, next.x, next.y, false)
                    || enter.is_some_and(|n| step + 1 >= n)
                {
                    return None;
                }
                let Some(mut ahead) = along(&next) else {
                    break;
                };
                if ahead.dot(&way) < 0.0 {
                    ahead = -ahead;
                }
                (q, way) = (next, ahead);
                out.push(q);
            }
            within.then_some(out)
        };
        if let Way::Along(way) = how {
            return march(from, way, None).into_iter().collect();
        }
        // From a pole of the face (one point, whatever its u): the lead is zero all along
        // the pole's edge, and the contact leaves it at the u where the lead stays zero a
        // step off the pole. Along the
        // edge to there, and on from there. (A ball upright in a motion level at its start
        // had both poles on its contact then, and no way on from either.)
        let (_, su, _) = surf.d1(from.x, from.y);
        let (_, mid_u, _) = surf.d1(from.x, 0.5 * (lo.y + hi.y));
        if matches!(how, Way::Into) && su.norm() <= tol::REL_CONFUSION * mid_u.norm().max(tol::TINY)
        {
            // (The lead a step off the pole into the face, not its slope across the pole:
            // the face's normal turns over past a pole, the lead is the same on both
            // sides, and the difference across is nothing but rounding.)
            let inward = if from.y - lo.y < hi.y - from.y {
                1.0
            } else {
                -1.0
            };
            let off = |u: f64| g(&P2::new(u, from.y + inward * tol::DIFF_STEP * span.y));
            const TRIED: usize = 64;
            let at = |k: usize| lo.x + (hi.x - lo.x) * k as f64 / TRIED as f64;
            let mut leaves: Vec<f64> = Vec::new();
            for k in 0..TRIED {
                let (mut a, mut z) = (at(k), at(k + 1));
                let (fa, fz) = (off(a), off(z));
                if fa == 0.0 {
                    leaves.push(a);
                    continue;
                }
                if fa * fz >= 0.0 {
                    continue;
                }
                for _ in 0..60 {
                    let m = 0.5 * (a + z);
                    if off(m) * fa > 0.0 {
                        a = m;
                    } else {
                        z = m;
                    }
                }
                leaves.push(0.5 * (a + z));
            }
            // (The nearest such u, strictly within the face's own.)
            let nearest = leaves
                .into_iter()
                .filter(|u| *u > lo.x && *u < hi.x)
                .min_by(|a, z| (a - from.x).abs().total_cmp(&(z - from.x).abs()));
            let Some(u) = nearest else {
                return Vec::new();
            };
            let start = P2::new(u, from.y);
            // (Off the pole's edge into the face's own v. Beside another of the face's
            // edges it is in that edge's band at first, the nearer the pole the nearer
            // the edge: so many steps to come strictly within, as a cut has.)
            const ENTER: usize = 8;
            let way = V2::new(0.0, inward);
            return march(start, way, Some(ENTER))
                .into_iter()
                .map(|on| {
                    let mut out = vec![from];
                    out.extend(on);
                    out
                })
                .collect();
        }
        let Some(first) = along(&from) else {
            return Vec::new();
        };
        if let Way::Both(enter) = how {
            return [first, -first]
                .into_iter()
                .filter_map(|way| march(from, way, Some(enter)))
                .collect();
        }
        // (Into the face: the way whose half step is inside it.)
        let mut way = first;
        if !inside(&moved(&from, way * (0.5 * STEP))) {
            way = -way;
            if !inside(&moved(&from, way * (0.5 * STEP))) {
                return Vec::new();
            }
        }
        let Some(out) = march(from, way, None) else {
            return Vec::new();
        };
        if out.len() > 4000 && crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            eprintln!(
                "  contact at t {t} across face {face}: never left; box {lo:.3?}..{hi:.3?}, closed in u {} v {}, at every 250th step {:?}",
                surf.u_periodic(),
                surf.v_periodic(),
                out.iter()
                    .step_by(250)
                    .map(|q| format!("({:.3} {:.3} lead {:.1e})", q.x, q.y, g(q)))
                    .collect::<Vec<_>>()
            );
        }
        vec![out]
    }

    /// The point of the face's contact at t between two of it: their middle moved onto the
    /// contact, or left where that takes it further than they are apart (no contact
    /// between them to come onto).
    pub(super) fn contact_between(&self, face: usize, t: f64, p: &P2, q: &P2) -> P2 {
        let middle = nalgebra::center(p, q);
        let on = self.onto_contact(face, t, middle);
        if (on - middle).norm_squared() <= (q - p).norm_squared() {
            on
        } else {
            middle
        }
    }

    /// A point of the face's (u, v) moved onto its contact at t, across the contact.
    fn onto_contact(&self, face: usize, t: f64, mut q: P2) -> P2 {
        let (mut lo, mut hi) = (q, q);
        for p in self.polys[face].iter().flatten() {
            (lo, hi) = (lo.inf(p), hi.sup(p));
        }
        let span = (hi - lo).map(|x| x.max(tol::TINY));
        let g = |q: &P2| self.lead(face, *q, t);
        for _ in 0..4 {
            let h = tol::DIFF_STEP;
            let d = V2::new(
                (g(&P2::new(q.x + h * span.x, q.y)) - g(&P2::new(q.x - h * span.x, q.y)))
                    / (2.0 * h),
                (g(&P2::new(q.x, q.y + h * span.y)) - g(&P2::new(q.x, q.y - h * span.y)))
                    / (2.0 * h),
            );
            let n = d.norm_squared();
            if n <= f64::MIN_POSITIVE {
                break;
            }
            let step = -d * (g(&q) / n);
            q = P2::new(q.x + step.x * span.x, q.y + step.y * span.y);
        }
        q
    }

    /// Whether a face's contact at the motion's start or end has no length: its two ends
    /// meet at one point, and it joins them without being a curve.
    pub(crate) fn link_is_point(&self, l: &TimeLink) -> bool {
        let surf = &self.b.faces[l.face].surf;
        let Some(first) = l.uvs.first().map(|q| surf.eval(q.x, q.y)) else {
            return true;
        };
        let near = tol::REL_POINT * self.size;
        l.uvs
            .iter()
            .all(|q| (surf.eval(q.x, q.y) - first).norm() <= near)
    }

    /// The faces' contacts at the motion's start and end between the ends of their curves
    /// there.
    pub(crate) fn time_links(&self, arcs: &[LeadArc]) -> Vec<TimeLink> {
        // Every curve's end at the motion's start or end: (curve, which end, at the end, the
        // edge's s there, the vertex it is at). At a vertex where the motion starts or ends
        // with the contact through that very corner.
        let mut ends: Vec<(usize, usize, bool, f64, Option<usize>)> = Vec::new();
        for (i, a) in arcs.iter().enumerate() {
            for (k, end) in a.ends.iter().enumerate() {
                match *end {
                    ArcEnd::Time(at_end, s) => ends.push((i, k, at_end, s, None)),
                    ArcEnd::Vertex(v, t) if t.abs().min((t - 1.0).abs()) <= tol::DIFF_STEP => {
                        let s = if k == 0 {
                            a.pts[0].x
                        } else {
                            a.pts[a.pts.len() - 1].x
                        };
                        ends.push((i, k, t > 0.5, s, Some(v)));
                    }
                    _ => {}
                }
            }
        }
        let mut out: Vec<TimeLink> = Vec::new();
        for &(i, k, end, s, corner) in &ends {
            for &face in &arcs[i].faces {
                if out
                    .iter()
                    .any(|l| l.face == face && (l.from == (i, k) || l.to == Some((i, k))))
                {
                    continue;
                }
                // (At a corner the face's next edge may take the contact on: no link then.)
                if let Some(v) = corner
                    && ends.iter().any(|e| {
                        (e.0, e.1) != (i, k)
                            && e.4 == Some(v)
                            && e.2 == end
                            && arcs[e.0].faces.contains(&face)
                    })
                {
                    continue;
                }
                let t = if end { 1.0 } else { 0.0 };
                let began = web_time::Instant::now();
                let mut uvs = self.contact_across(face, t, self.uv_on(face, arcs[i].edge, s));
                let (stepped, across) = (uvs.len(), began.elapsed().as_secs_f64());
                let surf = &self.b.faces[face].surf;
                let last = *uvs.last().unwrap();
                let reach = if uvs.len() > 1 {
                    3.0 * (surf.eval(last.x, last.y)
                        - surf.eval(uvs[uvs.len() - 2].x, uvs[uvs.len() - 2].y))
                    .norm()
                } else {
                    // (A contact shorter than a step, by a corner: a step's length, a
                    // hundredth of the face's box.)
                    let polys = self.polys[face].iter().flatten();
                    let (lo, hi) = polys.fold((last, last), |(lo, hi), p| (lo.inf(p), hi.sup(p)));
                    0.01 * (surf.eval(hi.x, hi.y) - surf.eval(lo.x, lo.y))
                        .norm()
                        .max((surf.eval(hi.x, lo.y) - surf.eval(lo.x, hi.y)).norm())
                };
                // The other end it reaches: the nearest of the face's others then.
                let to = ends
                    .iter()
                    .filter(|e| {
                        e.2 == end && (e.0, e.1) != (i, k) && arcs[e.0].faces.contains(&face)
                    })
                    .map(|e| {
                        let uv = self.uv_on(face, arcs[e.0].edge, e.3);
                        (
                            (surf.eval(uv.x, uv.y) - surf.eval(last.x, last.y)).norm(),
                            (e.0, e.1),
                            uv,
                        )
                    })
                    .filter(|c| c.0 <= reach)
                    .min_by(|p, q| p.0.total_cmp(&q.0));
                if let Some((_, _, uv)) = to {
                    uvs.push(uv);
                }
                let uvs = refined(
                    uvs,
                    &|p, q| self.contact_between(face, t, p, q),
                    &|q| self.world(&surf.eval(q.x, q.y), t),
                    0.25 * tol::REL_CONFUSION * self.size,
                );
                if crate::native::env_flag!("CADRS_SWEEP_DEBUG")
                    && began.elapsed().as_secs_f64() > 0.2
                {
                    eprintln!(
                        "  contact at t {t} across face {face} ({:?}): {stepped} steps in {across:.2} s, {} points after {:.2} s, joined {}",
                        surf.kind(),
                        uvs.len(),
                        began.elapsed().as_secs_f64(),
                        to.is_some()
                    );
                }
                // (`CADRS_SWEEP_LINKS`: each of them, and the ends it could have reached.)
                if crate::native::env_flag!("CADRS_SWEEP_LINKS") {
                    eprintln!(
                        "    link of face {face} at t {t} from curve {i} end {k} (edge {}, s {s:.5}, corner {corner:?}): {} points from {:.5?} to {:.5?}, reaches {:?} (within {reach:.3e}); the others {:?}",
                        arcs[i].edge,
                        uvs.len(),
                        uvs[0],
                        uvs[uvs.len() - 1],
                        to.map(|c| c.1),
                        ends.iter()
                            .filter(|e| e.2 == end
                                && (e.0, e.1) != (i, k)
                                && arcs[e.0].faces.contains(&face))
                            .map(|e| (e.0, e.1, arcs[e.0].edge, e.3, e.4))
                            .collect::<Vec<_>>()
                    );
                }
                out.push(TimeLink {
                    face,
                    end,
                    from: (i, k),
                    to: to.map(|c| c.1),
                    uvs,
                });
            }
        }
        out
    }

    /// Each face's curves joined end to end into closed boundaries of its parts of the
    /// contact set: every boundary a run of (curve, whether it is run backwards), and the
    /// curves' ends nothing joins.
    pub(crate) fn face_cycles(
        &self,
        face: usize,
        arcs: &[LeadArc],
        links: &[TimeLink],
    ) -> (Vec<Vec<(usize, bool)>>, usize) {
        let mine: Vec<usize> = (0..arcs.len())
            .filter(|&i| arcs[i].faces.contains(&face))
            .collect();
        // The end a contact at the motion's start or end joins an end to.
        let linked = |i: usize, k: usize| {
            links.iter().filter(|l| l.face == face).find_map(|l| {
                if l.from == (i, k) {
                    l.to
                } else if l.to == Some((i, k)) {
                    Some(l.from)
                } else {
                    None
                }
            })
        };
        // The instant the face itself is in contact at the vertex an end is at. The curve along
        // an edge its faces meet all but smoothly at is one of them's, and comes to the vertex
        // when that one touches there, not this: two ends are one corner of the contact where
        // they are of one root of this face's lead at the vertex, however far apart they are
        // (`lean/Sweep/Contact.lean`, `root_unique`, `root_near`).
        let own = |i: usize, k: usize, t: f64| -> Option<f64> {
            let a = &arcs[i];
            let s = a.pts[if k == 0 { 0 } else { a.pts.len() - 1 }].x;
            self.instant_from(face, self.uv_on(face, a.edge, s), t)
        };
        // The end another end is joined to.
        let partner = |i: usize, k: usize| -> Option<(usize, usize)> {
            match arcs[i].ends[k] {
                ArcEnd::Closed => Some((i, k)),
                // (The nearest: two edges' curves find a vertex's instant 1.3e-6 apart.)
                ArcEnd::Vertex(v, t) => mine
                    .iter()
                    .flat_map(|&j| [(j, 0), (j, 1)])
                    .filter(|&(j, e)| (j, e) != (i, k))
                    .filter_map(|(j, e)| match arcs[j].ends[e] {
                        ArcEnd::Vertex(w, at) if w == v => Some(((j, e), at)),
                        _ => None,
                    })
                    .min_by(|a, z| (a.1 - t).abs().total_cmp(&(z.1 - t).abs()))
                    .filter(|&((j, e), at)| {
                        let one = |a: f64, z: f64| (a - z).abs() <= 100.0 * tol::DIFF_STEP;
                        one(at, t)
                            || own(i, k, t)
                                .zip(own(j, e, at))
                                .is_some_and(|(a, z)| one(a, z))
                    })
                    .map(|x| x.0)
                    .or_else(|| linked(i, k)),
                ArcEnd::Crossing(p) => mine
                    .iter()
                    .flat_map(|&j| [(j, 0), (j, 1)])
                    .filter(|&(j, e)| (j, e) != (i, k) && arcs[j].edge == arcs[i].edge)
                    .find(|&(j, e)| {
                        matches!(arcs[j].ends[e], ArcEnd::Crossing(q) if (q - p).norm() <= tol::DIFF_STEP)
                    }),
                ArcEnd::Split(p) => mine
                    .iter()
                    .flat_map(|&j| [(j, 0), (j, 1)])
                    .filter(|&(j, e)| (j, e) != (i, k) && arcs[j].source == arcs[i].source)
                    .find(|&(j, e)| arcs[j].ends[e] == ArcEnd::Split(p)),
                ArcEnd::Time(..) => linked(i, k),
            }
        };
        let mut used: std::collections::HashSet<usize> = Default::default();
        let mut cycles = Vec::new();
        let mut loose = 0;
        for &start in &mine {
            if used.contains(&start) {
                continue;
            }
            let mut cycle = Vec::new();
            let (mut i, mut back) = (start, false);
            let closed = loop {
                used.insert(i);
                cycle.push((i, back));
                if arcs[i].ends[0] == ArcEnd::Closed {
                    break true;
                }
                // (Leaving by its far end: the end it is not entered at.)
                let Some((j, e)) = partner(i, if back { 0 } else { 1 }) else {
                    break false;
                };
                if j == start && !cycle.is_empty() && e == 0 {
                    break true;
                }
                if used.contains(&j) {
                    break false;
                }
                (i, back) = (j, e == 1);
            };
            if closed {
                cycles.push(cycle);
            } else {
                loose += 1;
            }
        }
        if std::env::var("CADRS_SWEEP_CELL")
            .ok()
            .and_then(|v| v.parse().ok())
            == Some(face)
        {
            for &i in &mine {
                let a = &arcs[i];
                eprintln!(
                    "    face {face}: curve {i} on edge {} (faces {:?}), {} points from {:.5?} to {:.5?}; ends {:?}, joined to {:?} and {:?}",
                    a.edge,
                    a.faces,
                    a.pts.len(),
                    a.pts[0],
                    a.pts[a.pts.len() - 1],
                    a.ends,
                    partner(i, 0),
                    partner(i, 1)
                );
            }
            for l in links.iter().filter(|l| l.face == face) {
                eprintln!(
                    "    face {face}: link at the motion's {} from {:?} to {:?}, {} points from {:.4?} to {:.4?}",
                    if l.end { "end" } else { "start" },
                    l.from,
                    l.to,
                    l.uvs.len(),
                    l.uvs[0],
                    l.uvs[l.uvs.len() - 1]
                );
            }
            let f = &self.b.faces[face];
            for c in f.loops.iter().flatten() {
                let e = &self.b.edges[c.edge];
                eprintln!(
                    "    face {face}: edge {} over {:.4?} fwd {}, from {:.4?} to {:.4?}; sharp {}, leads at its ends at t 0 {:.3e} {:.3e}, at t 1 {:.3e} {:.3e}",
                    c.edge,
                    e.t,
                    c.fwd,
                    self.uv_on(face, c.edge, e.t[0]),
                    self.uv_on(face, c.edge, e.t[1]),
                    self.sharp(c.edge),
                    self.lead(face, self.uv_on(face, c.edge, e.t[0]), 0.0),
                    self.lead(face, self.uv_on(face, c.edge, e.t[1]), 0.0),
                    self.lead(face, self.uv_on(face, c.edge, e.t[0]), 1.0),
                    self.lead(face, self.uv_on(face, c.edge, e.t[1]), 1.0)
                );
                // Where each of its faces' leads changes sign along it at the start, and how
                // far the faces' normals are apart.
                let faces = &self.edge_faces[c.edge];
                if !e.degenerate && faces.len() == 2 && faces[0] != faces[1] {
                    let at = |i: usize| e.t[0] + (e.t[1] - e.t[0]) * i as f64 / 1024.0;
                    let roots = |k: usize| -> Vec<String> {
                        (0..1024)
                            .filter(|&i| {
                                self.edge_lead(c.edge, k, at(i), 0.0)
                                    * self.edge_lead(c.edge, k, at(i + 1), 0.0)
                                    <= 0.0
                            })
                            .map(|i| format!("{:.4}", at(i)))
                            .collect()
                    };
                    let turn = (0..=8)
                        .map(|i| {
                            let s = at(i * 128);
                            self.edge_foot(c.edge, 0, s)
                                .1
                                .cross(&self.edge_foot(c.edge, 1, s).1)
                                .norm()
                        })
                        .collect::<Vec<_>>();
                    eprintln!(
                        "      its faces {faces:?}: leads change sign at the start at {:?} and {:?}; the normals' sine along it {:?}",
                        roots(0),
                        roots(1),
                        turn.iter().map(|x| format!("{x:.2e}")).collect::<Vec<_>>()
                    );
                }
            }
        }
        (cycles, loose)
    }
}

/// The instant a point of a cell of the contact set is in contact, from its parameters.
#[derive(Clone)]
pub(crate) enum Own {
    /// The cell's second parameter: this edge's sweep.
    Edge(usize),
    /// The cell's second parameter: this face's.
    Face(usize),
    /// The same for all of it: where the motion starts or ends, of this face.
    At(f64, usize),
    /// Where the face's lead is zero at the point: [`Env::instant_over`]'s.
    Solved {
        face: usize,
        seeds: Vec<(P2, f64)>,
        span: V2,
    },
    /// This face's, the cell's second parameter the instant through [`warped`].
    Chord {
        face: usize,
        span: [f64; 2],
        warp: [bool; 2],
    },
    /// Where the face's lead is zero over the cell's parameters: [`Env::tilt_instant`]'s.
    Tilt(Box<tilt::Tilt>),
}

/// The instant at a chart's second parameter y (0 to 1 over `span`): flat at a warped end,
/// a tip where the contact leaves the face along its edge and the instant goes as the
/// square of the distance from it; past an end that is not, on at the end's slope.
pub(crate) fn warped(span: [f64; 2], warp: [bool; 2], y: f64) -> f64 {
    let w = match warp {
        [false, false] => y,
        [true, false] if y > 1.0 => 1.0 + 2.0 * (y - 1.0),
        [true, false] => y.max(0.0).powi(2),
        [false, true] if y < 0.0 => 2.0 * y,
        [false, true] => 1.0 - (1.0 - y).max(0.0).powi(2),
        [true, true] => {
            let y = y.clamp(0.0, 1.0);
            y * y * (3.0 - 2.0 * y)
        }
    };
    span[0] + (span[1] - span[0]) * w
}

/// [`warped`]'s y at an instant.
fn unwarped(span: [f64; 2], warp: [bool; 2], t: f64) -> f64 {
    let x = (t - span[0]) / (span[1] - span[0]);
    match warp {
        [false, false] => x,
        _ if x <= 0.0 => {
            if warp[0] {
                0.0
            } else {
                0.5 * x
            }
        }
        _ if x >= 1.0 => {
            if warp[1] {
                1.0
            } else {
                1.0 + 0.5 * (x - 1.0)
            }
        }
        [true, false] => x.sqrt(),
        [false, true] => 1.0 - (1.0 - x).sqrt(),
        [true, true] => {
            let (mut a, mut z) = (0.0, 1.0);
            for _ in 0..60 {
                let mid = 0.5 * (a + z);
                if mid * mid * (3.0 - 2.0 * mid) < x {
                    a = mid;
                } else {
                    z = mid;
                }
            }
            0.5 * (a + z)
        }
    }
}

/// A curve of the contact set that its cells share.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Shared {
    /// A face's contact running off an edge: a curve of [`Env::lead_arcs`].
    Lead(usize),
    /// A vertex's path between two of its instants (the i-th and the next).
    Path(usize, usize),
    /// An edge at the motion's start or end (true), between two of its points.
    Rim(usize, bool, usize),
    /// A face's contact at the motion's start or end: one of [`Env::time_links`].
    Link(usize),
    /// A face's contact at an instant its boundary turns back at: one of
    /// [`Env::time_cuts`], and which of its pieces.
    Cut(usize, usize),
    /// A pole of a face at the motion's start or end (true), in a ring of it, after a use.
    Pole(usize, bool, usize, usize),
    /// A contact's tip, the pole of its sheet over (how far along, t): its cell, its use.
    Tip(usize, usize),
}

/// A use's curve until its cell is fitted: a [`Shared::Tip`].
const TIP: usize = usize::MAX;

/// A use's ends in the way it is run.
fn ends_of(u: &Use) -> (P2, P2) {
    match u.fwd {
        true => (u.uv[0], u.uv[u.uv.len() - 1]),
        false => (u.uv[u.uv.len() - 1], u.uv[0]),
    }
}

/// A cell to fit a sheet to: an edge's loop with its boundary, or a face's contact with its
/// curves (each: the shared curve, the way round, its points in the face's (u, v) and t, and
/// for a curve on an edge that edge with the points' (s, t)).
enum Plan {
    Edge(usize, Vec<Use>),
    /// A face's contact: its boundary, and those of the holes in it.
    Face(usize, Vec<FaceRun>, Vec<Vec<FaceRun>>),
}

type FaceRun = (usize, bool, Vec<(P2, f64)>, Option<(usize, Vec<P2>)>);

/// A boundary's points in its sheet's parameters, in the order it is run.
fn ring_of(uses: &[Use]) -> Vec<P2> {
    uses.iter()
        .flat_map(|u| {
            let mut q = u.uv.clone();
            if !u.fwd {
                q.reverse();
            }
            q
        })
        .collect()
}

/// Twice the area a ring runs anticlockwise about.
fn area_of(ring: &[P2]) -> f64 {
    (0..ring.len())
        .map(|k| {
            let (p, q) = (ring[k], ring[(k + 1) % ring.len()]);
            p.x * q.y - q.x * p.y
        })
        .sum()
}

/// A hole's boundary run the other way to the outline it is in. A boundary is followed from
/// whichever of its curves comes first, the way that one is run, and a cut that joins the two
/// leaves the hole on the outline's other side only where they run opposite ways
/// (`lean/Sweep/Tip.lean`, `sewn_leaves_out`). Told where the contact is seen to lie flat: over
/// (u, v), (u, t) or (v, t), the first in which the outline does not lap over itself and the
/// hole is within it. As it was where none is.
pub(super) fn against(outline: &[FaceRun], mut hole: Vec<FaceRun>) -> Vec<FaceRun> {
    let ring = |run: &[FaceRun]| -> Vec<(P2, f64)> {
        run.iter()
            .flat_map(|r| {
                let n = r.2.len();
                (0..n).map(move |k| r.2[if r.1 { k } else { n - 1 - k }])
            })
            .collect()
    };
    let (about, held) = (ring(outline), ring(&hole));
    let charts: [fn(&(P2, f64)) -> P2; 3] =
        [|q| q.0, |q| P2::new(q.0.x, q.1), |q| P2::new(q.0.y, q.1)];
    let alike = charts.iter().find_map(|chart| {
        let (o, h): (Vec<P2>, Vec<P2>) = (
            about.iter().map(chart).collect(),
            held.iter().map(chart).collect(),
        );
        let first = *o.first()?;
        let (lo, hi) = (o.iter()).fold((first, first), |(lo, hi), p| (lo.inf(p), hi.sup(p)));
        ((hi - lo).amin() > 0.0
            && Outline::of(&o, lo, hi).is_some()
            && h.iter().all(|q| inside(&o, *q)))
        .then(|| (area_of(&o) > 0.0) == (area_of(&h) > 0.0))
    });
    if alike == Some(true) {
        hole.reverse();
        for r in &mut hole {
            r.1 = !r.1;
        }
    }
    hole
}

/// Whether a ring goes about a point an odd number of times.
fn inside(ring: &[P2], q: P2) -> bool {
    let mut odd = false;
    for k in 0..ring.len() {
        let (a, z) = (ring[k], ring[(k + 1) % ring.len()]);
        if (a.y > q.y) != (z.y > q.y) && q.x < a.x + (q.y - a.y) / (z.y - a.y) * (z.x - a.x) {
            odd = !odd;
        }
    }
    odd
}

/// What a face's contact is fitted over: the face's u (true) or v with t, the face's own
/// (u, v), the place along the chord between the contact's ends with t, or a plane of the
/// face's (u, v, t) ([`tilt::Tilt`]) along its u, v or t (0, 1, 2) or any.
#[derive(Clone, Copy, Debug)]
enum Over {
    U(bool),
    Face,
    Chord,
    Tilt(Option<usize>),
}

/// A face's contact between two runs of its boundary's contact curves ([`Env::chord_by`]):
/// the instants it spans, a spline through points of it in the body's own place (at instants
/// across the span, each instant's in equal lengths along the contact), and each of the cell's
/// curves in the sheet's (how far along, t).
struct Chord {
    span: [f64; 2],
    /// Whether the contact at the span's first and last instant is one point.
    poles: [bool; 2],
    /// Whether the second parameter is the instant [`warped`] at the span's ends.
    warp: [bool; 2],
    seed: super::super::nurbs::NurbsSurface,
    uvs: Vec<Vec<P2>>,
}

/// A cell's outline in its sheet's parameters as a raster over the sheet's box: where a fit
/// must have the sheet (within the outline), may (within a margin about it), takes it
/// unheld (a wider ring) and is not asked.
pub(super) struct Outline {
    lo: P2,
    span: V2,
    cells: Vec<Ask>,
}

impl Outline {
    /// How many cells a side the raster has, and how many of them the margin is wide.
    const SIDE: usize = 256;
    const MARGIN: isize = 6;
    /// How many cells past the margin the sheet's points are still taken. Do not end them
    /// at the margin: past its points a fit's sites are filled by carrying them on a few
    /// sites and then flat, a bend the sites' spacing wide whose miss beside it shrinks only
    /// as that spacing does, so no fit held to the margin's rim came within tolerance.
    const RING: isize = 24;

    /// None of an outline that laps over itself: the sheet is no graph over its parameters
    /// there.
    pub(super) fn of(ring: &[P2], lo: P2, hi: P2) -> Option<Self> {
        let n = Self::SIDE;
        let span = hi - lo;
        let to = |q: &P2| {
            P2::new(
                (q.x - lo.x) / span.x * n as f64,
                (q.y - lo.y) / span.y * n as f64,
            )
        };
        let ring: Vec<P2> = ring.iter().map(to).collect();
        let mut cells = vec![Ask::No; n * n];
        // Within: each row's cells by how many times the outline winds about their middles.
        let mut way = 0;
        for j in 0..n {
            let y = j as f64 + 0.5;
            let mut xs: Vec<(f64, i32)> = Vec::new();
            for k in 0..ring.len() {
                let (a, z) = (ring[k], ring[(k + 1) % ring.len()]);
                if (a.y > y) != (z.y > y) {
                    let x = a.x + (y - a.y) / (z.y - a.y) * (z.x - a.x);
                    xs.push((x, if z.y > a.y { 1 } else { -1 }));
                }
            }
            xs.sort_by(|a, z| a.0.total_cmp(&z.0));
            let (mut turns, mut next) = (0, 0);
            for i in 0..n {
                let x = i as f64 + 0.5;
                while next < xs.len() && xs[next].0 < x {
                    turns += xs[next].1;
                    next += 1;
                }
                if turns != 0 {
                    if turns.abs() > 1 || way * turns < 0 {
                        return None;
                    }
                    way = turns;
                    cells[j * n + i] = Ask::Must;
                }
            }
        }
        // The ring, then the margin: the cells about the outline's own, those within so
        // many cells of one both along a row and along a column. The outline's own cells
        // are marked on a raster wider by the ring all round, then spread along the rows
        // and along the columns: the same cells as a square stamped about each
        // (`lean/Sweep/Prune.lean`, `square_iff_rows_cols`).
        let wide = Self::MARGIN + Self::RING;
        let side = n as isize + 2 * wide;
        let mut own = vec![false; (side * side) as usize];
        for k in 0..ring.len() {
            let (a, z) = (ring[k], ring[(k + 1) % ring.len()]);
            let steps = (2.0 * (z - a).amax()).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let q = a + (z - a) * (s as f64 / steps as f64);
                let (ci, cj) = (q.x.floor() as isize + wide, q.y.floor() as isize + wide);
                // (A cell farther out than the ring comes near none of the raster's.)
                if (0..side).contains(&ci) && (0..side).contains(&cj) {
                    own[(cj * side + ci) as usize] = true;
                }
            }
        }
        // Whether each place of a line of `side` has a marked one within m of it.
        let spread = |line: &dyn Fn(isize) -> bool, m: isize, out: &mut [bool]| {
            let mut last = isize::MIN / 2;
            for i in 0..side {
                if line(i) {
                    last = i;
                }
                out[i as usize] = i - last <= m;
            }
            let mut next = isize::MAX / 2;
            for i in (0..side).rev() {
                if line(i) {
                    next = i;
                }
                out[i as usize] |= next - i <= m;
            }
        };
        let mut along = vec![false; (side * side) as usize];
        let mut column = vec![false; side as usize];
        for (m, asked) in [(wide, Ask::Soft), (Self::MARGIN, Ask::May)] {
            for j in 0..side {
                let row = (j * side) as usize;
                let (from, to) = (
                    &own[row..row + side as usize],
                    &mut along[row..row + side as usize],
                );
                spread(&|i| from[i as usize], m, to);
            }
            for i in 0..n as isize {
                let at = i + wide;
                spread(&|j| along[(j * side + at) as usize], m, &mut column);
                for j in 0..n as isize {
                    if column[(j + wide) as usize] {
                        let c = &mut cells[j as usize * n + i as usize];
                        if asked == Ask::May || *c == Ask::No {
                            *c = asked;
                        }
                    }
                }
            }
        }
        Some(Self { lo, span, cells })
    }

    /// Without a hole's inside: the sheet may be there, and is not asked for.
    fn less(&mut self, hole: &Outline) {
        for (c, h) in self.cells.iter_mut().zip(&hole.cells) {
            if matches!(h, Ask::Must | Ask::May) && matches!(c, Ask::Must) {
                *c = Ask::May;
            }
        }
    }

    pub(super) fn ask(&self, u: f64, v: f64) -> Ask {
        let n = Self::SIDE;
        let cell = |x: f64| ((x * n as f64).floor().max(0.0) as usize).min(n - 1);
        self.cells[cell((v - self.lo.y) / self.span.y) * n + cell((u - self.lo.x) / self.span.x)]
    }
}

/// What a fit asks of each point of its box.
type Asked<'a> = dyn Fn(f64, f64) -> Ask + Sync + 'a;

/// How many cells a side the grid of [`Env::instants_within`] has.
const INSTANTS: usize = 32;

/// The step of the trim's grid over a cell, by the body's size: what the cover is told
/// apart by.
pub(crate) const COVER_STEP: f64 = 0.004;

/// The most nodes a side at which a contact is asked whether the sweep covers it.
const FINEST: usize = 64;

/// How far past its cell's own instants a contact over its face is followed into the cell's
/// margin, by the span of them. Do not hold it to the span itself: past a cut at one instant
/// the margin then has no point at all, and a fit ending at the cut swings there (a torus's
/// sliver between a cut and the contact that turns about its circle never fitted).
const PAST: f64 = 1.0;

/// How many stretches along the contact and in t [`Chord`]'s grid has.
const CHORD_GRID: (usize, usize) = (16, 16);

/// A cell's sheet as fitted: its surface, its facing, its boundaries, when each of its points
/// is in contact, and its name; None of one left out, an error of one no surface fits.
pub(super) type Fitted = Result<
    Option<(
        super::super::surface::Surface,
        bool,
        Vec<Vec<Use>>,
        Own,
        String,
    )>,
    String,
>;

/// The faces' sheets an envelope has fitted, by what each was fitted to: the face, and its
/// contact's boundaries point by point. With each the numbers its curves had, and whether
/// no surface fitted it.
#[derive(Default)]
pub(super) struct Fits(
    std::sync::Mutex<std::collections::HashMap<Vec<u64>, (Vec<usize>, Fitted, bool)>>,
);

impl Fits {
    fn key(face: usize, run: &[FaceRun], holes: &[Vec<FaceRun>]) -> Vec<u64> {
        let mut key = vec![face as u64, holes.len() as u64];
        let mut ring = |ring: &[FaceRun]| {
            key.push(ring.len() as u64);
            for r in ring {
                key.extend([u64::from(r.1), r.2.len() as u64]);
                for (q, t) in &r.2 {
                    key.extend([q.x.to_bits(), q.y.to_bits(), t.to_bits()]);
                }
                match &r.3 {
                    Some((edge, pts)) => {
                        key.extend([1, *edge as u64, pts.len() as u64]);
                        key.extend(pts.iter().flat_map(|q| [q.x.to_bits(), q.y.to_bits()]));
                    }
                    None => key.push(0),
                }
            }
        };
        ring(run);
        holes.iter().for_each(|h| ring(h));
        key
    }

    /// The sheet fitted to `key` before, its curves numbered as `ids` now are; None where
    /// there is none, or the curves then do not go over to those now one for one.
    fn get(&self, key: &[u64], ids: &[usize]) -> Option<(Fitted, bool)> {
        let kept = self.0.lock().ok()?;
        let (were, made, lacking) = kept.get(key)?;
        if were.len() != ids.len() {
            return None;
        }
        let now: std::collections::HashMap<usize, usize> =
            were.iter().copied().zip(ids.iter().copied()).collect();
        if were.iter().zip(ids).any(|(w, i)| now[w] != *i) {
            return None;
        }
        let mut made = made.clone();
        if let Ok(Some(sheet)) = &mut made {
            for u in sheet.2.iter_mut().flatten().filter(|u| u.curve != TIP) {
                u.curve = *now.get(&u.curve)?;
            }
        }
        Some((made, *lacking))
    }

    fn set(&self, key: Vec<u64>, ids: Vec<usize>, made: &Fitted, lacking: bool) {
        if let Ok(mut kept) = self.0.lock() {
            kept.insert(key, (ids, made.clone(), lacking));
        }
    }
}

/// A cell's use of a shared curve: which, the way round, and the curve's points in the cell's
/// own parameters, in the curve's order.
#[derive(Clone)]
pub(super) struct Use {
    curve: usize,
    fwd: bool,
    uv: Vec<P2>,
}

/// The points a shared curve is sampled at between two of its events.
const SAMPLES_BETWEEN: usize = 9;

impl Env<'_> {
    /// A point of the body's frame in the world at t.
    fn world(&self, p: &P3, t: f64) -> P3 {
        let pl = self.motion.place(t);
        P3::from(pl.0 * p.coords + pl.1)
    }

    /// The instant a face's point (u, v) is in contact, found from the nearest of `seeds`
    /// (`span` weighs u against v).
    pub(super) fn instant_over(
        &self,
        face: usize,
        seeds: &[(P2, f64)],
        span: V2,
        uv: P2,
    ) -> Option<f64> {
        // (The squares, each seed's once: this is asked millions of times over hundreds.)
        let over = V2::new(1.0 / span.x, 1.0 / span.y);
        let mut least = (f64::INFINITY, 0.5);
        for (q, t) in seeds {
            let d = (q - uv).component_mul(&over).norm_squared();
            if d < least.0 {
                least = (d, *t);
            }
        }
        let t = least.1;
        self.instant_from(face, uv, t)
    }

    /// Whether a face's points (each with its instant) lie in the contact another of the
    /// face's boundaries, `ring`, goes about, seen over the face's u (or v) and t: within the
    /// ring there, and on the contact followed at the point's instant from where the ring
    /// has that instant.
    fn within_over(
        &self,
        face: usize,
        by_u: bool,
        ring: &[(P2, f64)],
        asked: &[(P2, f64)],
    ) -> bool {
        const STEPS: usize = 32;
        let split = |q: &P2| if by_u { (q.x, q.y) } else { (q.y, q.x) };
        let uv = |w: f64, o: f64| if by_u { P2::new(w, o) } else { P2::new(o, w) };
        let chart: Vec<P2> = ring.iter().map(|(q, t)| P2::new(split(q).0, *t)).collect();
        let (mut lo, mut hi) = (chart[0], chart[0]);
        for p in &chart {
            (lo, hi) = (lo.inf(p), hi.sup(p));
        }
        let others = || ring.iter().chain(asked).map(|(q, _)| split(q).1);
        let span =
            others().fold(f64::NEG_INFINITY, f64::max) - others().fold(f64::INFINITY, f64::min);
        // (An outline that laps over itself: the contact is no graph over these two.)
        if (hi - lo).amin() <= 0.0 || span <= 0.0 || Outline::of(&chart, lo, hi).is_none() {
            return false;
        }
        let surf = &self.b.faces[face].surf;
        let h = tol::DIFF_STEP * span;
        asked.iter().all(|(q, t)| {
            let (w, other) = split(q);
            if !inside(&chart, P2::new(w, *t)) {
                return false;
            }
            // The ring's point of this instant nearest in the chart: an end of the contact
            // the point would lie on.
            let from = (0..ring.len())
                .filter_map(|k| {
                    let (a, z) = (ring[k], ring[(k + 1) % ring.len()]);
                    ((a.1 > *t) != (z.1 > *t)).then(|| {
                        let s = (t - a.1) / (z.1 - a.1);
                        let (a, z) = (split(&a.0), split(&z.0));
                        (a.0 + (z.0 - a.0) * s, a.1 + (z.1 - a.1) * s)
                    })
                })
                .min_by(|a, z| (a.0 - w).abs().total_cmp(&(z.0 - w).abs()));
            let Some((start, mut o)) = from else {
                return false;
            };
            for k in 1..=STEPS {
                let at = start + (w - start) * k as f64 / STEPS as f64;
                let mut found = false;
                for _ in 0..20 {
                    let g = self.lead(face, uv(at, o), *t);
                    let p = surf.eval(uv(at, o).x, uv(at, o).y);
                    if g.abs() <= tol::REL * self.speed(*t, &p).norm().max(tol::TINY) {
                        found = true;
                        break;
                    }
                    let dg = (self.lead(face, uv(at, o + h), *t)
                        - self.lead(face, uv(at, o - h), *t))
                        / (2.0 * h);
                    let step = -g / dg;
                    if !step.is_finite() {
                        break;
                    }
                    o += step;
                }
                if !found {
                    return false;
                }
            }
            (o - other).abs() <= tol::DIFF_STEP * span
        })
    }

    /// Which of a face's boundaries each one is a hole in: one that lies within another's
    /// contact, with an odd number of such about it. Within: in the face's parameters, at
    /// the instants that one's contact reaches there; or, of a contact that passes a place
    /// of the face twice, over one of the face's parameters and t ([`Env::within_over`]).
    fn holes_among(&self, face: usize, runs: &[Vec<FaceRun>]) -> Vec<Option<usize>> {
        let rings: Vec<Vec<(P2, f64)>> = runs
            .iter()
            .map(|run| {
                run.iter()
                    .flat_map(|r| {
                        let mut q = r.2.clone();
                        if !r.1 {
                            q.reverse();
                        }
                        q
                    })
                    .collect()
            })
            .collect();
        let flat: Vec<Vec<P2>> = rings
            .iter()
            .map(|r| r.iter().map(|q| q.0).collect())
            .collect();
        let within = |h: usize, o: usize| {
            let (mut lo, mut hi) = (flat[o][0], flat[o][0]);
            for p in &flat[o] {
                (lo, hi) = (lo.inf(p), hi.sup(p));
            }
            let every = (rings[h].len() / 8).max(1);
            let asked: Vec<(P2, f64)> = rings[h].iter().step_by(every).copied().collect();
            h != o
                && (asked.iter().all(|&(q, t)| {
                    inside(&flat[o], q)
                        && self
                            .instant_over(face, &rings[o], hi - lo, q)
                            .is_some_and(|at| (at - t).abs() <= tol::DIFF_STEP)
                }) || [true, false]
                    .iter()
                    .any(|&by_u| self.within_over(face, by_u, &rings[o], &asked)))
        };
        let about: Vec<Vec<usize>> = (0..runs.len())
            .map(|h| (0..runs.len()).filter(|&o| within(h, o)).collect())
            .collect();
        about
            .iter()
            .map(|os| {
                let nearest = os
                    .iter()
                    .copied()
                    .min_by(|&a, &z| area_of(&flat[a]).abs().total_cmp(&area_of(&flat[z]).abs()));
                nearest.filter(|_| os.len() % 2 == 1)
            })
            .collect()
    }

    /// Whether a hole in a face's contact is shut within the trim's vertex tolerance: at
    /// the points of a grid within it, the contact carried on across the hole has the sweep
    /// that near under it and none of it that far over it (a hole narrower than the body
    /// moves while the face turns back: the edges about it sweep its floor that near).
    fn hole_shut(&self, face: usize, hole: &[FaceRun]) -> bool {
        const GRID: usize = 6;
        let ring: Vec<(P2, f64)> = hole.iter().flat_map(|r| r.2.iter().copied()).collect();
        let flat: Vec<P2> = hole
            .iter()
            .flat_map(|r| {
                let mut q: Vec<P2> = r.2.iter().map(|q| q.0).collect();
                if !r.1 {
                    q.reverse();
                }
                q
            })
            .collect();
        let (mut lo, mut hi) = (flat[0], flat[0]);
        for p in &flat {
            (lo, hi) = (lo.inf(p), hi.sup(p));
        }
        // (No nearer than twice the slack: the cover is not told of a point nearer.)
        let hair = (16.0 * tol::REL_CONFUSION * self.size).max(2.0 * self.slack);
        let surf = &self.b.faces[face].surf;
        let mut asked = 0;
        let shut = (0..GRID * GRID)
            .map(|g| {
                let part = |i: usize| (i as f64 + 0.5) / GRID as f64;
                P2::new(
                    lo.x + (hi.x - lo.x) * part(g % GRID),
                    lo.y + (hi.y - lo.y) * part(g / GRID),
                )
            })
            .filter(|q| inside(&flat, *q))
            .all(|q| {
                asked += 1;
                let Some(t) = self.instant_over(face, &ring, hi - lo, q) else {
                    return false;
                };
                let p = self.world(&surf.eval(q.x, q.y), t);
                let out = self.motion.place(t).0 * self.out(face, q);
                self.buried(&(p - out * hair)) && !self.buried(&(p + out * hair))
            });
        shut && asked > 0
    }

    /// The instant a face's point is in contact, sought from `t`.
    fn instant_from(&self, face: usize, uv: P2, mut t: f64) -> Option<f64> {
        let surf = &self.b.faces[face].surf;
        let p = surf.eval(uv.x, uv.y);
        for _ in 0..40 {
            let g = self.lead(face, uv, t);
            if g.abs() <= tol::REL * self.speed(t, &p).norm().max(tol::TINY) {
                return Some(t);
            }
            let h = tol::DIFF_STEP;
            let dg = (self.lead(face, uv, t + h) - self.lead(face, uv, t - h)) / (2.0 * h);
            let step = -g / dg;
            if !step.is_finite() {
                return None;
            }
            t += step;
        }
        None
    }

    /// The instants of a face's contact at the middles of a grid's cells over a box of the
    /// face's (u, v), where `ask` asks for them: each found from the one beside it, outward
    /// from `seeds`, the nearest of which may be an instant too far off to find a point's
    /// from.
    fn instants_within(
        &self,
        face: usize,
        seeds: &[(P2, f64)],
        lo: P2,
        hi: P2,
        ask: &dyn Fn(f64, f64) -> Ask,
    ) -> (Vec<Option<f64>>, Vec<(P2, f64)>) {
        const GRID: usize = INSTANTS;
        let span = hi - lo;
        let mut at: Vec<Option<f64>> = vec![None; GRID * GRID];
        let (mut t0, mut t1) = (f64::INFINITY, f64::NEG_INFINITY);
        for (q, t) in seeds {
            let i = (((q.x - lo.x) / span.x * GRID as f64) as usize).min(GRID - 1);
            let j = (((q.y - lo.y) / span.y * GRID as f64) as usize).min(GRID - 1);
            at[j * GRID + i].get_or_insert(*t);
            (t0, t1) = (t0.min(*t), t1.max(*t));
        }
        let slack = PAST * (t1 - t0);
        let mut reached: std::collections::VecDeque<(usize, usize)> = (0..GRID * GRID)
            .filter(|&k| at[k].is_some())
            .map(|k| (k % GRID, k / GRID))
            .collect();
        let mut out = Vec::new();
        while let Some((i, j)) = reached.pop_front() {
            let Some(from) = at[j * GRID + i] else {
                continue;
            };
            let beside = [
                (i > 0).then(|| (i - 1, j)),
                (i + 1 < GRID).then(|| (i + 1, j)),
                (j > 0).then(|| (i, j - 1)),
                (j + 1 < GRID).then(|| (i, j + 1)),
            ];
            for (a, z) in beside.into_iter().flatten() {
                if at[z * GRID + a].is_some() {
                    continue;
                }
                let q = P2::new(
                    lo.x + span.x * (a as f64 + 0.5) / GRID as f64,
                    lo.y + span.y * (z as f64 + 0.5) / GRID as f64,
                );
                if ask(q.x, q.y) == Ask::No {
                    continue;
                }
                if let Some(t) = self
                    .instant_from(face, q, from)
                    .filter(|t| (t0 - slack..=t1 + slack).contains(t))
                {
                    at[z * GRID + a] = Some(t);
                    out.push((q, t));
                    reached.push_back((a, z));
                }
            }
        }
        (at, out)
    }

    /// A face's contact over a box of the face's own (u, v), each point at the instant its
    /// lead is zero, found from the nearest of `seeds`.
    fn sheet_by_time(
        &self,
        face: usize,
        seeds: &[(P2, f64)],
        lo: P2,
        hi: P2,
        fit: f64,
        ask: Option<(&Asked, &[Option<f64>])>,
    ) -> Option<super::super::nurbs::NurbsSurface> {
        if !(lo.x < hi.x && lo.y < hi.y) {
            return None;
        }
        let surf = &self.b.faces[face].surf;
        let span = hi - lo;
        // (Over the cell alone, an instant the cell's own span holds, sought from the one
        // [`Env::instants_within`] found nearby.)
        let (t0, t1) = seeds
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, z), s| {
                (a.min(s.1), z.max(s.1))
            });
        let slack = PAST * (t1 - t0);
        let found = |u: f64, v: f64| {
            let uv = P2::new(u, v);
            let near = ask.and_then(|(_, at)| {
                let cell = |x: f64| ((x * INSTANTS as f64) as usize).min(INSTANTS - 1);
                at[cell((v - lo.y) / span.y) * INSTANTS + cell((u - lo.x) / span.x)]
            });
            let held = |t: &f64| ask.is_none() || (t0 - slack..=t1 + slack).contains(t);
            near.and_then(|t| self.instant_from(face, uv, t))
                .filter(held)
                .or_else(|| self.instant_over(face, seeds, span, uv).filter(held))
                .map(|t| self.world(&surf.eval(u, v), t))
        };
        let [ku, kv] = super::super::sweep_pipe::knots_of(surf);
        super::super::sweep_pipe::fit_patch_sited(
            &found,
            ask.map_or(&|_, _| Ask::Must, |a| a.0),
            ((lo.x, hi.x), (lo.y, hi.y)),
            (8, 8),
            (&ku, &kv),
            fit,
        )
    }

    /// A face's contact between two runs of its boundary's contact curves, for a sheet over
    /// (how far along the contact at t, t): `None` unless the cell's boundary is two such
    /// runs, each going on in t, joined at their ends. With `by_sides`, t is warped too at
    /// an end of the span a side comes to by the root of the time: where the contact
    /// touches its face's edge and its end runs along that edge to the touching point (the
    /// roof's corner, a torus), a spline over t itself has no slope there.
    fn chord_by(&self, face: usize, run: &[FaceRun], by_sides: bool) -> Option<Chord> {
        let surf = &self.b.faces[face].surf;
        // (`CADRS_SWEEP_CHORD`: why a cell has none.)
        let none = |why: String| -> Option<Chord> {
            if std::env::var_os("CADRS_SWEEP_CHORD").is_some() {
                eprintln!("    face {face}: no chord, {why}");
            }
            None
        };
        // The boundary's points on edges, the way round: (run, (u, v), t).
        let mut ring: Vec<(usize, P2, f64)> = Vec::new();
        // Where the ring skips a contact at one instant (the motion's start or end, or a
        // cut): the index after it, and its run.
        let mut skipped: Vec<(usize, usize)> = Vec::new();
        // (From a run on an edge: the skipped runs between two such are then together.)
        let first = run.iter().position(|r| r.3.is_some()).unwrap_or(0);
        for ri in (0..run.len()).map(|k| (first + k) % run.len()) {
            let r = &run[ri];
            if r.3.is_none() {
                skipped.push((ring.len(), ri));
                continue;
            }
            let mut pts: Vec<(usize, P2, f64)> = r.2.iter().map(|q| (ri, q.0, q.1)).collect();
            if !r.1 {
                pts.reverse();
            }
            ring.extend(pts);
        }
        if ring.len() < 4 {
            return none("under four points on edges".into());
        }
        let slack = tol::DIFF_STEP;
        let len = ring.len();
        // A skipped contact of two runs or more (a cut through a point where the contact
        // crosses itself) in the face's (u, v), the way round: followed from one side it
        // goes straight on through the crossing, to another part's side.
        let kinked = |g: usize| -> Option<Vec<P2>> {
            let of: Vec<&FaceRun> = skipped
                .iter()
                .filter(|s| s.0 % len == g)
                .map(|s| &run[s.1])
                .collect();
            (of.len() > 1).then(|| {
                let mut line: Vec<P2> = Vec::new();
                for r in of {
                    let mut pts: Vec<P2> = r.2.iter().map(|q| q.0).collect();
                    if !r.1 {
                        pts.reverse();
                    }
                    line.extend(pts);
                }
                line.dedup();
                line
            })
        };
        let gaps: Vec<usize> = skipped.iter().map(|s| s.0 % len).collect();
        let lowest = ring.iter().map(|p| p.2).fold(f64::INFINITY, f64::min);
        let highest = ring.iter().map(|p| p.2).fold(f64::NEG_INFINITY, f64::max);
        // (A skipped link at the lowest instant is the cell's foot: the ring starts after it.)
        let foot = gaps.iter().copied().find(|&g| {
            (ring[g].2 - lowest).abs() <= slack
                && (ring[(g + len - 1) % len].2 - lowest).abs() <= slack
        });
        let low = match foot {
            Some(g) => g,
            None => (0..len).min_by(|&a, &z| ring[a].2.total_cmp(&ring[z].2))?,
        };
        ring.rotate_left(low);
        let gaps: Vec<usize> = gaps.iter().map(|&g| (g + len - low) % len).collect();
        let head = gaps.iter().copied().find(|&g| {
            g > 0
                && (ring[g].2 - highest).abs() <= slack
                && (ring[g - 1].2 - highest).abs() <= slack
        });
        // The contact at the span's first and last instant where it is such a cut, from
        // the first side to the second.
        let ends_cut = [
            foot.and_then(kinked).map(|mut line| {
                line.reverse();
                line
            }),
            head.and_then(|g| kinked((g + low) % len)),
        ];
        // (The first side runs on from the lowest instant to the highest, the second back.)
        let mut sides = match (head, foot) {
            (Some(g), _) => [ring[..g].to_vec(), ring[g..].to_vec()],
            (None, Some(_)) => {
                let high = (0..len)
                    .rev()
                    .max_by(|&a, &z| ring[a].2.total_cmp(&ring[z].2))?;
                [ring[..=high].to_vec(), ring[high..].to_vec()]
            }
            (None, None) => {
                let high = (0..len)
                    .rev()
                    .max_by(|&a, &z| ring[a].2.total_cmp(&ring[z].2))?;
                let mut back = ring[high..].to_vec();
                back.push(ring[0]);
                [ring[..=high].to_vec(), back]
            }
        };
        sides[1].reverse();
        // (Each side keeps to its own runs: the joint's point is the other's.)
        for k in 0..2 {
            let other: std::collections::HashSet<usize> =
                sides[1 - k].iter().skip(1).map(|p| p.0).collect();
            let side = &mut sides[k];
            while side.len() > 2 && other.contains(&side[0].0) && side[1].0 != side[0].0 {
                side.remove(0);
            }
            while side.len() > 2
                && other.contains(&side[side.len() - 1].0)
                && side[side.len() - 2].0 != side[side.len() - 1].0
            {
                side.pop();
            }
        }
        let slack = tol::DIFF_STEP;
        let rising = |side: &[(usize, P2, f64)]| side.windows(2).all(|w| w[1].2 >= w[0].2 - slack);
        if let Some(k) = sides.iter().position(|s| s.len() < 2 || !rising(s)) {
            let side = &sides[k];
            let back = side.windows(2).position(|w| w[1].2 < w[0].2 - slack);
            return none(format!(
                "side {k} of {} points from t {} to {} turns back at {:?}",
                side.len(),
                side[0].2,
                side[side.len() - 1].2,
                back.map(|i| (side[i].0, side[i].2, side[i + 1].0, side[i + 1].2))
            ));
        }
        let span = [
            sides[0][0].2.max(sides[1][0].2),
            sides[0][sides[0].len() - 1]
                .2
                .min(sides[1][sides[1].len() - 1].2),
        ];
        if span[1] - span[0] <= slack {
            return none(format!("no span, {span:?}"));
        }
        // A side's point at t, on the contact.
        let at = |side: &[(usize, P2, f64)], t: f64| {
            let i = side.partition_point(|p| p.2 < t).clamp(1, side.len() - 1);
            let (a, z) = (side[i - 1], side[i]);
            let w = if z.2 > a.2 {
                ((t - a.2) / (z.2 - a.2)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            // (By its sides: the side's own point at t, between its two points where the
            // lead is zero then. Moved across a contact that all but lies along the side,
            // the point between them by t lands far along it.)
            let g = |w: f64| self.lead(face, a.1 + (z.1 - a.1) * w, t);
            let (ga, gz) = (g(0.0), g(1.0));
            if by_sides && ga * gz < 0.0 {
                let w = crate::native::math::bracket_root(|w| Some(g(w)), (0.0, ga), (1.0, gz));
                return a.1 + (z.1 - a.1) * w;
            }
            self.onto_contact(face, t, a.1 + (z.1 - a.1) * w)
        };
        // The contact at t from one side to the other, with its lengths along.
        let row = |t: f64| -> Option<(Vec<P3>, Vec<f64>)> {
            let cut = (0..2).find_map(|k| {
                ends_cut[k]
                    .as_ref()
                    .filter(|_| (t - span[k]).abs() <= slack)
            });
            let line: Vec<P3> = match cut {
                Some(line) => line.iter().map(|q| surf.eval(q.x, q.y)).collect(),
                None => {
                    // The contact followed from one side's point to the other's, and how
                    // far from that it came.
                    let across = |from: P2, to: P2| -> Option<(Vec<P3>, f64)> {
                        let end = surf.eval(to.x, to.y);
                        let mut line: Vec<P3> = self
                            .contact_across(face, t, from)
                            .iter()
                            .map(|q| surf.eval(q.x, q.y))
                            .collect();
                        // (To its end on the other side: where it comes nearest, then that
                        // end.)
                        let nearest = (0..line.len()).min_by(|&a, &z| {
                            (line[a] - end).norm().total_cmp(&(line[z] - end).norm())
                        })?;
                        let miss = (line[nearest] - end).norm();
                        line.truncate(nearest + 1);
                        if line.len() > 1
                            && (line[line.len() - 2] - end).dot(&(line[line.len() - 1] - end)) < 0.0
                        {
                            line.pop();
                        }
                        line.push(end);
                        Some((line, miss))
                    };
                    let (from, to) = (at(&sides[0], t), at(&sides[1], t));
                    let (line, miss) = across(from, to)?;
                    // From a side the contact only touches, where it turns back along the
                    // face's edge, it is followed no step, and the row was the straight
                    // line between the sides: from the other side then.
                    let apart = (surf.eval(from.x, from.y) - surf.eval(to.x, to.y)).norm();
                    match miss > 0.1 * apart {
                        true => match across(to, from) {
                            Some((mut back, less)) if less < miss => {
                                back.reverse();
                                back
                            }
                            _ => line,
                        },
                        false => line,
                    }
                }
            };
            let mut len = vec![0.0];
            for w in line.windows(2) {
                len.push(len[len.len() - 1] + (w[1] - w[0]).norm());
            }
            Some((line, len))
        };
        let length = |t: f64| row(t).map_or(0.0, |r| r.1[r.1.len() - 1]);
        // (Joined with no contact between, the sides meet at one corner, found on each at an
        // instant of its own: the tip is at the one with less contact left. 1.7e-7 before it
        // a contact was still 8.7e-5 long, no tip, and its cell was open there.)
        let span = [0, 1].map(|k| {
            let end = |side: &[(usize, P2, f64)]| side[if k == 0 { 0 } else { side.len() - 1 }].2;
            let (a, z) = (end(&sides[0]), end(&sides[1]));
            let joined = [foot, head][k].is_none() && (a - z).abs() <= slack;
            match joined && a != z {
                true if length(a) < length(z) => a,
                true => z,
                false => span[k],
            }
        });
        // (At the span's first or last instant the sides may meet: a tip, the sheet's pole.)
        let poles = span.map(|t| length(t) <= tol::REL_POINT * self.size);
        // (A tip where the contact leaves the face along an edge has its length the root of
        // the time from it, where the sides meet at an angle the time itself: only the first
        // is warped.)
        let warp = [0, 1].map(|k| {
            let d = (span[1] - span[0]) / 64.0 * if k == 0 { 1.0 } else { -1.0 };
            let (near, far) = (length(span[k] + 0.25 * d), length(span[k] + d));
            // (How far a side's point is from its place at the span's end.)
            let rooted = |side: &[(usize, P2, f64)]| {
                let p = |t: f64| {
                    let q = at(side, t);
                    surf.eval(q.x, q.y)
                };
                let end = p(span[k]);
                let (near, far) = (
                    (p(span[k] + 0.25 * d) - end).norm(),
                    (p(span[k] + d) - end).norm(),
                );
                near > tol::REL_POINT * self.size && far < 3.0 * near
            };
            poles[k] && near > 0.0 && far < 3.0 * near
                || by_sides && !poles[k] && sides.iter().any(|s| rooted(s))
        });
        // The contact at instants across the span, each cut in equal lengths: a seed.
        let (n, m) = CHORD_GRID;
        let mut grid: Vec<P3> = Vec::with_capacity((n + 3) * (m + 3));
        for j in 0..=m {
            let t = warped(span, warp, j as f64 / m as f64);
            let Some((line, len)) = row(t) else {
                return none(format!("no contact across at t {t}"));
            };
            let whole = len[len.len() - 1];
            if whole <= tol::REL_POINT * self.size {
                if !(j == 0 && poles[0] || j == m && poles[1]) {
                    return none(format!("a contact of no length at t {t}"));
                }
                grid.extend(std::iter::repeat_n(line[0], n + 1));
                continue;
            }
            for i in 0..=n {
                let want = whole * i as f64 / n as f64;
                let k = len.partition_point(|l| *l < want).clamp(1, len.len() - 1);
                let w = (want - len[k - 1]) / (len[k] - len[k - 1]).max(tol::TINY);
                grid.push(line[k - 1] + (line[k] - line[k - 1]) * w);
            }
        }
        // The spline through them, on a row and a column past the rim (the last two carried
        // on) for the sheet's margin.
        let node = |i: isize, j: isize| -> P3 {
            let pick = |i: isize, j: isize| grid[j as usize * (n + 1) + i as usize];
            let fold = |k: isize, top: isize| -> (isize, isize, f64) {
                if k < 0 {
                    (0, 1, 1.0)
                } else if k > top {
                    (top, top - 1, 1.0)
                } else {
                    (k, k, 0.0)
                }
            };
            let (i0, i1, wi) = fold(i, n as isize);
            let (j0, j1, wj) = fold(j, m as isize);
            let row = |j: isize| pick(i0, j) + (pick(i0, j) - pick(i1, j)) * wi;
            row(j0) + (row(j0) - row(j1)) * wj
        };
        let sites =
            |n: usize| -> Vec<f64> { (-1..=n as isize + 1).map(|i| i as f64 / n as f64).collect() };
        let seed = super::super::sweep_tube::tensor(
            &|x: f64, y: f64| {
                node(
                    (x * n as f64).round() as isize,
                    (y * m as f64).round() as isize,
                )
            },
            &sites(n),
            &sites(m),
        );
        let mut chord = Chord {
            span,
            poles,
            warp,
            seed,
            uvs: Vec::new(),
        };
        // Each of the cell's curves where the sheet has its points.
        // (A point at a pole is placed after the rest, beside its neighbour on the run.)
        let at_pole = |t: f64| {
            (0..2)
                .find(|&k| poles[k] && (t - span[k]).abs() <= slack)
                .map(|k| span[k])
        };
        // (A run on one side is at that side's edge of the chart: 0 or 1 along.)
        let key = |ri: usize, q: &P2| (ri, q.x.to_bits(), q.y.to_bits());
        let side_of: std::collections::HashMap<(usize, u64, u64), usize> = (0..2)
            .flat_map(|k| sides[k].iter().map(move |p| (key(p.0, &p.1), k)))
            .collect();
        for (ri, r) in run.iter().enumerate() {
            let mut uv = Vec::with_capacity(r.2.len());
            for &(q, t) in &r.2 {
                if at_pole(t).is_some() {
                    uv.push(P2::new(f64::NAN, t));
                    continue;
                }
                let start = side_of.get(&key(ri, &q)).map(|&k| k as f64);
                let Some(at) = self.chord_place(face, &chord, &surf.eval(q.x, q.y), t, start)
                else {
                    return none(format!(
                        "no place for the boundary's point ({} {}) at t {t} of edge {:?} on side {:?}",
                        q.x,
                        q.y,
                        r.3.as_ref().map(|e| e.0),
                        side_of.get(&key(ri, &q))
                    ));
                };
                uv.push(at);
            }
            for k in 0..uv.len() {
                if uv[k].x.is_nan() {
                    let beside = (0..uv.len())
                        .filter(|&i| !uv[i].x.is_nan())
                        .min_by_key(|&i| i.abs_diff(k));
                    let Some(i) = beside else {
                        return none(format!(
                            "a run of edge {:?} all at a pole",
                            r.3.as_ref().map(|e| e.0)
                        ));
                    };
                    let t = at_pole(uv[k].y).unwrap_or(uv[k].y);
                    uv[k] = P2::new(uv[i].x, unwarped(span, warp, t));
                }
            }
            chord.uvs.push(uv);
        }
        if std::env::var_os("CADRS_SWEEP_CHORD").is_some() {
            eprintln!(
                "    face {face}: chord over t {span:?}, warp {warp:?}, poles {poles:?}; each run's points along (edge, first, least, most, last): {:?}",
                run.iter()
                    .zip(&chord.uvs)
                    .map(|(r, uv)| {
                        let xs = || uv.iter().map(|q| q.x);
                        format!(
                            "{:?} {:.4} {:.4} {:.4} {:.4}",
                            r.3.as_ref().map(|e| e.0),
                            uv[0].x,
                            xs().fold(f64::INFINITY, f64::min),
                            xs().fold(f64::NEG_INFINITY, f64::max),
                            uv[uv.len() - 1].x
                        )
                    })
                    .collect::<Vec<_>>()
            );
        }
        Some(chord)
    }

    /// The seed's point at (how far along, t): on the spline through the grid's points.
    fn chord_seed(chord: &Chord, on: f64, y: f64) -> P3 {
        chord.seed.point(on, y)
    }

    /// The face's point in contact at t that the seed's point there is brought to: down its
    /// lead's slope over the face.
    fn on_chord(&self, face: usize, chord: &Chord, on: f64, y: f64) -> Option<P2> {
        let t = warped(chord.span, chord.warp, y);
        let surf = &self.b.faces[face].surf;
        let onto = |p: &P3, hint: Option<(f64, f64)>| {
            // (Past the surface's range too: a side on its edge was reached by steps beyond it.)
            let (u, v) = surf.project_extended(p, hint);
            self.in_face(face, P2::new(u, v))
        };
        let mut q = onto(&Self::chord_seed(chord, on, y), None);
        let lead = |q: &P2| {
            let p = surf.eval(q.x, q.y);
            self.lead(face, *q, t) / self.speed(t, &p).norm().max(tol::TINY)
        };
        let h = tol::DIFF_STEP * self.size;
        for _ in 0..40 {
            let p = surf.eval(q.x, q.y);
            let n = self.out(face, q);
            let (_, su, sv) = surf.d1(q.x, q.y);
            let x = (su - n * su.dot(&n))
                .try_normalize(tol::TINY)
                .or_else(|| (sv - n * sv.dot(&n)).try_normalize(tol::TINY))?;
            let y = n.cross(&x);
            let g = lead(&q);
            let hint = Some((q.x, q.y));
            let slope = x * ((lead(&onto(&(p + x * h), hint)) - g) / h)
                + y * ((lead(&onto(&(p + y * h), hint)) - g) / h);
            let step = slope * (-g / slope.norm_squared());
            if !step.x.is_finite() {
                return None;
            }
            q = onto(&(p + step), hint);
            if step.norm() <= tol::REL * self.size {
                return Some(q);
            }
        }
        None
    }

    /// Where the sheet over the seed has the contact's point `x` (in the body's own place) at t.
    fn chord_place(
        &self,
        face: usize,
        chord: &Chord,
        x: &P3,
        t: f64,
        start: Option<f64>,
    ) -> Option<P2> {
        let y = unwarped(chord.span, chord.warp, t);
        let surf = &self.b.faces[face].surf;
        let (n, _) = CHORD_GRID;
        let at = |on: f64| {
            self.on_chord(face, chord, on, y)
                .map(|q| surf.eval(q.x, q.y))
        };
        let mut on = match start {
            Some(on) => on,
            None => (0..=n).map(|i| i as f64 / n as f64).min_by(|a, z| {
                let off = |on: f64| (Self::chord_seed(chord, on, y) - x).norm();
                off(*a).total_cmp(&off(*z))
            })?,
        };
        let h = tol::DIFF_STEP;
        for _ in 0..40 {
            let p = at(on)?;
            let along = (at(on + h)? - p) / h;
            // (Steps held to a quarter of the chart: by the pole, where the contact is short,
            // an undamped one left the chart.)
            let step = ((x - p).dot(&along) / along.norm_squared()).clamp(-0.25, 0.25);
            if !step.is_finite() {
                return None;
            }
            on = (on + step).clamp(-0.25, 1.25);
            // (By a pole a row of the contact is shorter than the tolerance: any place on it.)
            if (along * step).norm() <= tol::REL * self.size
                || (x - p).norm() <= tol::REL_CONFUSION * self.size
                    && along.norm() <= tol::REL_POINT * self.size
            {
                return Some(P2::new(on, y));
            }
        }
        None
    }

    /// A face's contact over (how far along it, t): [`Env::chord_by`]'s.
    fn sheet_by_chord(
        &self,
        face: usize,
        chord: &Chord,
        lo: P2,
        hi: P2,
        fit: f64,
    ) -> Option<super::super::nurbs::NurbsSurface> {
        if !(lo.x < hi.x && lo.y < hi.y) {
            return None;
        }
        let surf = &self.b.faces[face].surf;
        let failed = std::sync::atomic::AtomicBool::new(false);
        let point = |on: f64, y: f64| match self.on_chord(face, chord, on, y) {
            Some(q) => self.world(&surf.eval(q.x, q.y), warped(chord.span, chord.warp, y)),
            None => {
                failed.store(true, std::sync::atomic::Ordering::Relaxed);
                P3::origin()
            }
        };
        if std::env::var_os("CADRS_SWEEP_CHORD").is_some() {
            let span = hi - lo;
            let mut bad = Vec::new();
            for i in 0..=8 {
                for j in 0..=8 {
                    let (on, t) = (
                        lo.x + span.x * i as f64 / 8.0,
                        lo.y + span.y * j as f64 / 8.0,
                    );
                    if self.on_chord(face, chord, on, t).is_none() {
                        bad.push((i, j));
                    }
                }
            }
            eprintln!("    chord of face {face} over {lo:.3?}..{hi:.3?}: no point at {bad:?}");
        }
        let sheet = super::super::sweep_pipe::fit_patch_while(
            &point,
            ((lo.x, hi.x), (lo.y, hi.y)),
            (8, 8),
            fit,
            &|| !failed.load(std::sync::atomic::Ordering::Relaxed),
        );
        if failed.load(std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        sheet
    }

    /// The contact set as a body: a face for every cell (each sharp edge's parts, each
    /// face's, and the faces where the motion starts and ends that trail or lead), joined
    /// along the curves they share. It crosses itself wherever the sweep does: the envelope
    /// is the part of it no place of the body covers.
    pub(crate) fn contact_body(&self) -> Result<(Body, Vec<Own>), String> {
        let first = self.contact_first()?;
        self.contact_after(first)
    }

    /// The contact set with no contact cut smaller, or the faces that have a contact no
    /// surface fits then. Do not cut those of a body whose contacts all fit: the cuts'
    /// cells cost the trim two of the shapes it closed (`side` and `side_sharp` through the
    /// whole tumble).
    pub(crate) fn contact_first(&self) -> Result<Contact, String> {
        self.contact_made(None, &[], false)
    }

    /// The contact set after [`Env::contact_first`]: what that made, or the set taken again
    /// cut smaller ([`Env::contact_cut`]).
    pub(crate) fn contact_after(&self, first: Contact) -> Result<(Body, Vec<Own>), String> {
        match first {
            Contact::Made(body, owns) => Ok((body, owns)),
            Contact::Unfit(faces) => self.contact_cut(faces),
        }
    }

    /// The contact set with every face's contacts cut smaller, for a body with a contact no
    /// surface fits (on the faces `unfit`). Not only those faces': that left the boat
    /// 2631 mm² bare in 27 holes, where cutting them all leaves 764 in 11. Theirs are cut
    /// as well where a side comes to a vertex of the face: the side turns a corner there (a
    /// torus's end on the roof, from the edge at one u to the edge at one v), and the place
    /// along the chord has a crease across that instant which no spline over it fits. Once
    /// more with the faces whose contact fitted whole and cut smaller does not (the boat's
    /// face 148, a side of two edges).
    pub(crate) fn contact_cut(&self, unfit: Vec<usize>) -> Result<(Body, Vec<Own>), String> {
        let mut cornered = unfit;
        for last in [false, true] {
            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                eprintln!(
                    "  contact set: {} faces have a contact no surface fits, the contacts taken again cut smaller: {cornered:?}",
                    cornered.len()
                );
            }
            let sliced: Vec<usize> = (0..self.b.faces.len()).collect();
            match self.contact_made(Some(&sliced), &cornered, last)? {
                Contact::Made(body, owns) => return Ok((body, owns)),
                Contact::Unfit(more) => cornered.extend(more),
            }
        }
        Err("a contact has no surface".into())
    }

    /// [`Env::contact_body`] with the contacts of the faces `sliced` cut smaller
    /// ([`Env::time_cuts`]), those of `cornered` where a side comes to a vertex too; or,
    /// unless it is the `last` time, the faces not `cornered` that have a contact no surface
    /// fits, where there are any.
    #[allow(clippy::type_complexity)]
    pub(crate) fn contact_made(
        &self,
        sliced: Option<&[usize]>,
        cornered: &[usize],
        last: bool,
    ) -> Result<Contact, String> {
        use super::super::curve::Curve;
        use super::super::nurbs::NurbsCurve;
        use super::super::surface::Surface;
        use super::super::topo::{Coedge, Edge, Face};
        use std::sync::Arc as Rc;
        // (`CADRS_SWEEP_DEBUG`: each stage's time.)
        let clock = std::cell::Cell::new(web_time::Instant::now());
        let told = std::env::var("CADRS_SWEEP_DEBUG").is_ok();
        let stage = |name: &str| {
            if told {
                eprintln!(
                    "  contact set: {name} in {:.1} s",
                    clock.get().elapsed().as_secs_f64()
                );
            }
            clock.set(web_time::Instant::now());
        };
        // (The body's own, whichever faces are cut smaller: made the first time and kept
        // for the times after.)
        let (loops, arcs, links) = self
            .edges_made
            .get_or_init(|| {
                let mut loops = self.edges_loops();
                stage("the edges' regions");
                let mut arcs = self.lead_arcs(&loops);
                self.one_instant(&mut loops, &mut arcs);
                let links = self.time_links(&arcs);
                stage("the contacts at the motion's ends");
                (loops, arcs, links)
            })
            .clone();
        let (arcs, links, cuts) = self.time_cuts(arcs, links, sliced.unwrap_or(&[]), cornered);
        stage("the contacts where a boundary turns back");
        let fit = tol::REL_CONFUSION * self.size;
        let near = tol::REL_POINT * self.size;
        // Two ends at one of the body's vertices are one place though it holds them
        // further apart than `near`. Do not chain by `near` alone: cutting the boat's closed
        // faces left an edge's end 1.9e-4 mm from the edge it ends on, and the two faces
        // beside it had no boundary at the motion's end (a hole of 240 mm²).
        let loose = self
            .b
            .edges
            .iter()
            .flat_map(|e| (0..2).map(move |k| (e.curve.point(e.t[k]), e.v[k])))
            .map(|(p, v)| (p - self.b.verts[v].p).norm())
            .fold(0.0, f64::max);
        let join = near.max(2.0 * loose);
        // Each vertex's instants and each edge's points at the motion's ends where the
        // cells about it change.
        // (As one only where their places are: the motion can take a vertex 3e-4 mm in the
        // least step of t, and a path from the one instant missed the contact's end at the
        // other.)
        let merged = |mut xs: Vec<f64>, within: f64, place: &dyn Fn(f64) -> P3| {
            xs.sort_by(f64::total_cmp);
            xs.dedup_by(|a, z| (*a - *z).abs() <= within && (place(*a) - place(*z)).norm() <= near);
            xs
        };
        let mut instants: Vec<Vec<f64>> = vec![vec![0.0, 1.0]; self.b.verts.len()];
        let mut stops: std::collections::HashMap<(usize, bool), Vec<f64>> = Default::default();
        for (i, e) in self.b.edges.iter().enumerate() {
            for end in [false, true] {
                stops.insert((i, end), vec![e.t[0], e.t[1]]);
            }
        }
        for a in &arcs {
            for end in a.ends {
                match end {
                    ArcEnd::Vertex(v, t) => instants[v].push(t),
                    ArcEnd::Time(at_end, s) => stops.get_mut(&(a.edge, at_end)).unwrap().push(s),
                    _ => {}
                }
            }
        }
        // The vertex of a face at a point of it.
        let vertex_at = |face: usize, q: &P2| -> Option<usize> {
            let f = &self.b.faces[face];
            let p = f.surf.eval(q.x, q.y);
            f.loops
                .iter()
                .flatten()
                .flat_map(|c| self.b.edges[c.edge].v)
                .map(|v| (v, (self.b.verts[v].p - p).norm()))
                .filter(|x| x.1 <= join)
                .min_by(|a, z| a.1.total_cmp(&z.1))
                .map(|x| x.0)
        };
        // (A cut ends at one too, at the instant of either of two contacts that do.)
        for c in &cuts {
            for q in [
                c.legs.first().and_then(|l| l.first()),
                c.legs.last().and_then(|l| l.last()),
            ]
            .into_iter()
            .flatten()
            {
                if let Some(v) = vertex_at(c.face, q) {
                    instants[v].push(c.t);
                }
            }
        }
        let instants: Vec<Vec<f64>> = instants
            .into_iter()
            .enumerate()
            .map(|(v, ts)| merged(ts, tol::DIFF_STEP, &|t| self.world(&self.b.verts[v].p, t)))
            .collect();
        let stops: std::collections::HashMap<(usize, bool), Vec<f64>> = stops
            .into_iter()
            .map(|(k, ss)| {
                let e = &self.b.edges[k.0];
                let place = |s: f64| self.world(&e.curve.point(s), if k.1 { 1.0 } else { 0.0 });
                (k, merged(ss, tol::DIFF_STEP * (e.t[1] - e.t[0]), &place))
            })
            .collect();
        let between = |a: f64, z: f64| -> Vec<f64> {
            (0..SAMPLES_BETWEEN)
                .map(|k| a + (z - a) * k as f64 / (SAMPLES_BETWEEN - 1) as f64)
                .collect()
        };
        let nearest = |xs: &[f64], x: f64| {
            (0..xs.len())
                .min_by(|&a, &z| (xs[a] - x).abs().total_cmp(&(xs[z] - x).abs()))
                .unwrap_or(0)
        };
        // The shared curves, each made when first used: its points in the world.
        let mut ids: std::collections::HashMap<Shared, usize> = Default::default();
        let mut curves: Vec<Vec<P3>> = Vec::new();
        let mut curve = |key: Shared, pts: &dyn Fn() -> Vec<P3>| -> usize {
            *ids.entry(key).or_insert_with(|| {
                curves.push(pts());
                curves.len() - 1
            })
        };
        let time_of = |end: bool| if end { 1.0 } else { 0.0 };
        // A vertex's path from one instant to another, as uses by its pieces: `uv` gives a
        // piece's point at t in the cell's parameters.
        let path = |curve: &mut dyn FnMut(Shared, &dyn Fn() -> Vec<P3>) -> usize,
                    v: usize,
                    from: f64,
                    to: f64,
                    uv: &dyn Fn(f64) -> P2|
         -> Vec<Use> {
            let ts = &instants[v];
            let (a, z) = (nearest(ts, from), nearest(ts, to));
            let p = self.b.verts[v].p;
            let mut out: Vec<Use> = (a.min(z)..a.max(z))
                .map(|i| {
                    let at = refined(
                        between(ts[i], ts[i + 1]),
                        &|a, z| 0.5 * (a + z),
                        &|&t| self.world(&p, t),
                        0.25 * fit,
                    );
                    Use {
                        curve: curve(Shared::Path(v, i), &|| {
                            at.iter().map(|&t| self.world(&p, t)).collect()
                        }),
                        fwd: a < z,
                        uv: at.iter().map(|&t| uv(t)).collect(),
                    }
                })
                .collect();
            if a > z {
                out.reverse();
            }
            out
        };
        // Each cell: its surface, its facing, its boundaries, and whether they already run
        // as the facing asks (else anticlockwise in the surface's parameters).
        let mut cells: Vec<(Surface, bool, Vec<Vec<Use>>, bool)> = Vec::new();
        let mut owns: Vec<Own> = Vec::new();
        // The faces with a contact whose boundary is the next face's, not its own.
        let apart: std::sync::Mutex<std::collections::HashSet<usize>> = Default::default();
        let mut names: Vec<String> = Vec::new();
        let mut plans: Vec<Plan> = Vec::new();
        let mut refused: Vec<String> = Vec::new();
        // An edge at the motion's start or end from one of its points to another, by pieces.
        let rim = |curve: &mut dyn FnMut(Shared, &dyn Fn() -> Vec<P3>) -> usize,
                   edge: usize,
                   end: bool,
                   from: f64,
                   to: f64,
                   uv: &dyn Fn(f64) -> P2|
         -> Vec<Use> {
            let ss = &stops[&(edge, end)];
            let (a, z) = (nearest(ss, from), nearest(ss, to));
            let e = &self.b.edges[edge];
            let mut out: Vec<Use> = (a.min(z)..a.max(z))
                .map(|i| {
                    let at = refined(
                        between(ss[i], ss[i + 1]),
                        &|a, z| 0.5 * (a + z),
                        &|&s| self.world(&e.curve.point(s), time_of(end)),
                        0.25 * fit,
                    );
                    Use {
                        curve: curve(Shared::Rim(edge, end, i), &|| {
                            at.iter()
                                .map(|&s| self.world(&e.curve.point(s), time_of(end)))
                                .collect()
                        }),
                        fwd: a < z,
                        uv: at.iter().map(|&s| uv(s)).collect(),
                    }
                })
                .collect();
            if a > z {
                out.reverse();
            }
            out
        };
        // The edges' cells: over (s, t).
        for (li, l) in loops.iter().enumerate().filter(|l| l.1.sharp) {
            let e = &self.b.edges[l.edge];
            let mut uses: Vec<Use> = Vec::new();
            for (k, a) in l.arcs.iter().enumerate() {
                let (first, last) = (a.pts[0], *a.pts.last().unwrap());
                match a.bound {
                    Bound::Lead(_) => {
                        // (A curve a cut split is its pieces, in its order.)
                        for (i, x) in arcs.iter().enumerate().filter(|x| x.1.source == (li, k)) {
                            uses.push(Use {
                                curve: curve(Shared::Lead(i), &|| {
                                    x.pts
                                        .iter()
                                        .map(|q| self.world(&e.curve.point(q.x), q.y))
                                        .collect()
                                }),
                                fwd: true,
                                uv: x.pts.clone(),
                            });
                        }
                    }
                    Bound::Low => uses.extend(path(&mut curve, e.v[0], first.y, last.y, &|t| {
                        P2::new(e.t[0], t)
                    })),
                    Bound::High => uses.extend(path(&mut curve, e.v[1], first.y, last.y, &|t| {
                        P2::new(e.t[1], t)
                    })),
                    Bound::Start => {
                        uses.extend(rim(&mut curve, l.edge, false, first.x, last.x, &|s| {
                            P2::new(s, 0.0)
                        }))
                    }
                    Bound::End => {
                        uses.extend(rim(&mut curve, l.edge, true, first.x, last.x, &|s| {
                            P2::new(s, 1.0)
                        }))
                    }
                }
            }
            plans.push(Plan::Edge(li, uses));
        }
        stage("the edges' cells");
        // The faces' cells: over (u or v, t).
        let mut holed = (0, 0);
        let mut cuts_made = 0;
        // Each shared curve's ends (its last: true) that are at a vertex of a face it bounds,
        // and when.
        let mut corner_of: std::collections::HashMap<(usize, bool), (usize, f64)> =
            Default::default();
        // (Each face's boundaries are made on their own, all at once; the curves the cells
        // share are numbered after, face by face, in the order they were before.)
        type Bounds = (
            usize,
            Vec<Vec<(Shared, FaceRun)>>,
            Vec<Option<usize>>,
            Vec<bool>,
        );
        let bounds: Vec<Bounds> = {
            use rayon::prelude::*;
            (0..self.b.faces.len())
                .into_par_iter()
                .map(|face| {
                    let (cycles, loose) = self.face_cycles(face, &arcs, &links);
                    let keyed: Vec<Vec<(Shared, FaceRun)>> = cycles
                        .iter()
                        .map(|cycle| self.face_runs(face, cycle, &arcs, &links))
                        .collect();
                    let runs: Vec<Vec<FaceRun>> = keyed
                        .iter()
                        .map(|run| run.iter().map(|r| r.1.clone()).collect())
                        .collect();
                    let within = self.holes_among(face, &runs);
                    // (A hole the contact closes over within the tolerance is no boundary
                    // of it.)
                    let shut: Vec<bool> = (0..runs.len())
                        .map(|h| within[h].is_some() && self.hole_shut(face, &runs[h]))
                        .collect();
                    (loose, keyed, within, shut)
                })
                .collect()
        };
        stage("the faces' boundaries");
        for (face, (loose, keyed, within, shut)) in bounds.into_iter().enumerate() {
            if loose > 0 {
                refused.push(format!(
                    "face {face}{}'s contact has {loose} curves that don't close",
                    self.face_over(face)
                ));
            }
            let surf = &self.b.faces[face].surf;
            let runs: Vec<Vec<FaceRun>> = keyed
                .into_iter()
                .map(|run| {
                    run.into_iter()
                        .map(|(key, mut r)| {
                            r.0 = curve(key, &|| match &r.3 {
                                Some((edge, pts)) => pts
                                    .iter()
                                    .map(|q| self.world(&self.b.edges[*edge].curve.point(q.x), q.y))
                                    .collect(),
                                None => {
                                    r.2.iter()
                                        .map(|(q, t)| self.world(&surf.eval(q.x, q.y), *t))
                                        .collect()
                                }
                            });
                            r
                        })
                        .collect()
                })
                .collect();
            holed.0 += within.iter().flatten().count();
            holed.1 += shut.iter().filter(|s| **s).count();
            for (k, run) in runs.iter().enumerate().filter(|r| within[r.0].is_none()) {
                let holes: Vec<Vec<FaceRun>> = (0..runs.len())
                    .filter(|&h| within[h] == Some(k) && !shut[h])
                    .map(|h| against(run, runs[h].clone()))
                    .collect();
                // The contact cut where its boundary turns back: each cut makes two of a
                // boundary, or one of the boundary and a hole it reaches.
                let hole_curves: std::collections::HashSet<usize> =
                    holes.iter().flatten().map(|r| r.0).collect();
                let mut parts: Vec<Vec<FaceRun>> = vec![run.clone()];
                parts.extend(holes.iter().cloned());
                let mut cut = 0;
                for (ci, c) in cuts.iter().enumerate().filter(|c| c.1.face == face) {
                    let mut legs: Vec<(usize, Vec<(P2, f64)>)> = c
                        .legs
                        .iter()
                        .map(|l| (usize::MAX, l.iter().map(|&q| (q, c.t)).collect()))
                        .collect();
                    // (Its curves are made only where it cuts: a cut of another boundary
                    // of the face has no end here.)
                    if !cut::cut_cycles(&mut parts.clone(), &legs, &hole_curves) {
                        continue;
                    }
                    for (k, leg) in legs.iter_mut().enumerate() {
                        leg.0 = curve(Shared::Cut(ci, k), &|| {
                            c.legs[k]
                                .iter()
                                .map(|q| self.world(&surf.eval(q.x, q.y), c.t))
                                .collect()
                        });
                    }
                    cut::cut_cycles(&mut parts, &legs, &hole_curves);
                    cut += 1;
                }
                if cut == 0 {
                    plans.push(Plan::Face(face, run.clone(), holes));
                    continue;
                }
                cuts_made += cut;
                // A part within another is a hole the cuts did not reach.
                let within: Vec<Option<usize>> = (0..parts.len())
                    .map(|h| {
                        (0..parts.len()).filter(|&o| o != h).find(|&o| {
                            holes.contains(&parts[h])
                                && self.holes_among(face, &[parts[o].clone(), parts[h].clone()])[1]
                                    == Some(0)
                        })
                    })
                    .collect();
                for (o, part) in parts.iter().enumerate().filter(|p| within[p.0].is_none()) {
                    let holes = (0..parts.len())
                        .filter(|&h| within[h] == Some(o))
                        .map(|h| parts[h].clone())
                        .collect();
                    plans.push(Plan::Face(face, part.clone(), holes));
                }
            }
        }
        for plan in &plans {
            let Plan::Face(face, run, holes) = plan else {
                continue;
            };
            for r in run.iter().chain(holes.iter().flatten()) {
                for (last, at) in [(false, r.2.first()), (true, r.2.last())] {
                    if let Some(&(q, t)) = at
                        && let Some(v) = vertex_at(*face, &q)
                    {
                        corner_of.insert((r.0, last), (v, t));
                    }
                }
            }
        }
        stage("the faces' cycles");
        if told && !cuts.is_empty() {
            eprintln!(
                "  contact set: {cuts_made} of {} cuts made in the faces' boundaries",
                cuts.len()
            );
        }
        if told && holed.0 > 0 {
            eprintln!(
                "  contact set: {} boundaries are holes in a face's contact, {} of them shut within the tolerance",
                holed.0, holed.1
            );
        }
        // (`CADRS_SWEEP_BODY_FACE=<n>`: that face's lead over its (u, v) at nine instants
        // from `CADRS_SWEEP_FROM` to `CADRS_SWEEP_TO`: + and - by its sign, p and m where a
        // contact there would lie under the instants beside it.)
        if let Some(face) = std::env::var("CADRS_SWEEP_BODY_FACE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&f| f < self.b.faces.len())
        {
            let get = |k: &str, d: f64| {
                std::env::var(k)
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(d)
            };
            let (from, to) = (get("CADRS_SWEEP_FROM", 0.0), get("CADRS_SWEEP_TO", 1.0));
            let first = self.polys[face].iter().flatten().next().copied();
            let (lo, hi) = self.polys[face]
                .iter()
                .flatten()
                .fold((first, first), |(lo, hi), q| {
                    (lo.map(|l| l.inf(q)), hi.map(|h| h.sup(q)))
                });
            if let (Some(lo), Some(hi)) = (lo, hi) {
                eprintln!("    face {face} over {lo:?}..{hi:?}");
                for k in 0..=8 {
                    let t = from + (to - from) * k as f64 / 8.0;
                    eprintln!("      t {t:.5}");
                    for j in (0..=8).rev() {
                        let row: String = (0..=48)
                            .map(|i| {
                                let q = P2::new(
                                    lo.x + (hi.x - lo.x) * i as f64 / 48.0,
                                    lo.y + (hi.y - lo.y) * j as f64 / 8.0,
                                );
                                let open = self.exposure(face, q, t).unwrap_or(0.0) > 0.0;
                                match (self.lead(face, q, t) > 0.0, open) {
                                    (true, true) => '+',
                                    (true, false) => 'p',
                                    (false, true) => '-',
                                    (false, false) => 'm',
                                }
                            })
                            .collect();
                        eprintln!("        |{row}|");
                    }
                }
            }
        }
        if told {
            let edges = plans.iter().filter(|p| matches!(p, Plan::Edge(..))).count();
            eprintln!(
                "  contact set: {} sheets to fit ({edges} of edges, {} of faces), {} refused so far",
                plans.len(),
                plans.len() - edges,
                refused.len()
            );
        }
        // (`CADRS_SWEEP_DEBUG`: what each try at a sheet cost.)
        let tries: std::sync::Mutex<Vec<(String, bool, f64)>> = Default::default();
        let unfit: std::sync::Mutex<Vec<usize>> = Default::default();
        // (`CADRS_SWEEP_DEBUG`: the seconds the faces' sheets took, and the edges'.)
        let spent: std::sync::Mutex<[f64; 2]> = Default::default();
        // The motion's steps, one copy for all the sheets of them.
        let kept_steps: std::sync::OnceLock<Rc<[crate::RigidStep]>> = Default::default();
        let shared = |steps: &[crate::RigidStep]| kept_steps.get_or_init(|| steps.into()).clone();
        let mut left_out = 0;
        // Cells of no extent: no sheet, and not for being within the sweep.
        let empty = std::sync::atomic::AtomicUsize::new(0);
        // Each cell's sheet, all at once: the fitting is most of the work.
        // (None: a sheet left out, being within the sweep wherever it is.)
        let fitted: Vec<Result<Option<(Surface, bool, Vec<Vec<Use>>, Own, String)>, String>> = {
            use rayon::prelude::*;
            plans
                .into_par_iter()
                .map(|plan| {
                    let began = web_time::Instant::now();
                    let of_edge = matches!(plan, Plan::Edge(..));
                    let made = (|| match plan {
                    Plan::Edge(li, uses) => {
                        let l = &loops[li];
                        // Not one its faces all but meet smoothly along: their sheets
                        // cross within a micron of both their ends there, at an angle no
                        // crossing is traced by, and without the edge's sweep between
                        // them each ended at a curve of its own (the roof's fillets, a
                        // hundred thousandth of a radian off their faces).
                        if self.hollow(l.edge)
                            && self.bent_over(l.edge, tol::TANGENT)
                        {
                            return Ok(None);
                        }
                        let e = &self.b.edges[l.edge];
                        let (mut lo, mut hi) = (l.arcs[0].pts[0], l.arcs[0].pts[0]);
                        for p in l.arcs.iter().flat_map(|a| &a.pts) {
                            (lo, hi) = (lo.inf(p), hi.sup(p));
                        }
                        // (A cell of no extent, where the edge's region comes to a point of
                        // its (s, t), is no sheet.)
                        if hi.x <= lo.x || hi.y <= lo.y {
                            empty.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            return Ok(None);
                        }
                        let pad = (hi - lo) * OUTLINE_PAD;
                        let seed = Maker::Edge {
                            edge: l.edge,
                            s: lo.x,
                            t: lo.y,
                        };
                        let surf = match self.motion {
                            Motion::Steps(steps) => {
                                let (lo, hi) = (lo - pad, hi + pad);
                                Surface::Swept(Rc::new(super::super::sweep_sheet::Swept::edge(
                                    &shared(steps),
                                    e.curve.clone(),
                                    ((lo.x, hi.x), (lo.y, hi.y)),
                                    fit,
                                )))
                            }
                            _ => {
                                let Some(sheet) =
                                    self.sheet_over(&[seed], true, lo - pad, hi + pad, fit)
                                else {
                                    return Err(format!(
                                        "the sweep of edge {} over {lo:?}..{hi:?} won't fit",
                                        l.edge
                                    ));
                                };
                                Surface::Nurbs(Rc::new(sheet))
                            }
                        };
                        // (`CADRS_SWEEP_BODY_EDGE=<n>`: the signs of that edge's two leads
                        // over each of its cells: a and b where they differ, the contact.)
                        if std::env::var("CADRS_SWEEP_BODY_EDGE")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            == Some(l.edge)
                        {
                            eprintln!(
                                "    edge {} of faces {:?}, a cell over {lo:?}..{hi:?}",
                                l.edge, &self.edge_faces[l.edge]
                            );
                            for j in (0..=16).rev() {
                                let t = lo.y + (hi.y - lo.y) * j as f64 / 16.0;
                                let row: String = (0..=32)
                                    .map(|i| {
                                        let s = lo.x + (hi.x - lo.x) * i as f64 / 32.0;
                                        let lead = |k: usize| self.edge_lead(l.edge, k, s, t) > 0.0;
                                        match (lead(0), lead(1)) {
                                            (true, true) => '+',
                                            (false, false) => '-',
                                            (true, false) => 'a',
                                            (false, true) => 'b',
                                        }
                                    })
                                    .collect();
                                eprintln!("      t {t:.4} |{row}|");
                            }
                        }
                        // Facing as the body does there: between the edge's faces' normals.
                        let mid = l
                            .arcs
                            .iter()
                            .flat_map(|a| &a.pts)
                            .fold(V2::zeros(), |sum, p| sum + p.coords)
                            / l.arcs.iter().map(|a| a.pts.len()).sum::<usize>() as f64;
                        let pe = e.curve.point(mid.x);
                        let outward = self.motion.place(mid.y).0
                            * self.edge_faces[l.edge]
                                .iter()
                                .map(|&f| {
                                    let (u, v) = self.b.faces[f].surf.project(&pe, None);
                                    self.out(f, P2::new(u, v))
                                })
                                .sum::<V3>();
                        let (_, su, sv) = surf.d1(mid.x, mid.y);
                        Ok(Some((
                            surf,
                            su.cross(&sv).dot(&outward) > 0.0,
                            vec![uses],
                            Own::Edge(l.edge),
                            format!("edge {} over {lo:?}..{hi:?}", l.edge),
                        )))
                    }
                    Plan::Face(face, run, holes) => {
                        // (A contact fitted before, as when the contacts are taken
                        // again with one face's cut smaller: the same sheet, its curves
                        // by their numbers now.)
                        let key = Fits::key(face, &run, &holes);
                        let ids: Vec<usize> =
                            run.iter().chain(holes.iter().flatten()).map(|r| r.0).collect();
                        if let Some((made, lacking)) = self.fits.get(&key, &ids) {
                            if lacking && let Ok(mut unfit) = unfit.lock() {
                                unfit.push(face);
                            }
                            return made;
                        }
                        let lacks = std::cell::Cell::new(false);
                        let fit_face = || -> Fitted {
                        let makers: Vec<Maker> = run
                            .iter()
                            .chain(holes.iter().flatten())
                            .flat_map(|r| &r.2)
                            .map(|&(uv, t)| Maker::Face { face, uv, t })
                            .collect();
                        if std::env::var("CADRS_SWEEP_CELL")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            == Some(face)
                        {
                            for r in &run {
                                let n = r.2.len();
                                eprintln!(
                                    "    cell of face {face}: curve {} fwd {} of {n} points: {:?}",
                                    r.0,
                                    r.1,
                                    (0..=8)
                                        .map(|k| {
                                            let (q, t) = r.2[k * (n - 1) / 8];
                                            format!("({:.3} {:.3} {:.4})", q.x, q.y, t)
                                        })
                                        .collect::<Vec<_>>()
                                );
                            }
                        }
                        // (Over the face's u or v and t, or over the face: whichever the sheet fits.)
                        let first = self.by_u(&makers);
                        // (A contact with a hole is not fitted along a chord.)
                        let chord = match holes.is_empty() {
                            true => self.chord_by(face, &run, false),
                            false => None,
                        };
                        if std::env::var_os("CADRS_SWEEP_CHORD").is_some() {
                            eprintln!(
                                "    face {face}: {} runs ({:?}), a chord {}",
                                run.len(),
                                run.iter()
                                    .map(|r| (
                                        r.3.as_ref().map(|e| e.0),
                                        r.2[0].1,
                                        r.2[r.2.len() - 1].1
                                    ))
                                    .collect::<Vec<_>>(),
                                chord.is_some()
                            );
                        }
                        // (Each over all its box first; then, where the sheet has no
                        // contact over all of one, over the cell alone.)
                        for (over, alone) in [
                            (Over::U(first), false),
                            (Over::U(!first), false),
                            (Over::Face, false),
                            (Over::Chord, false),
                            (Over::U(first), true),
                            (Over::U(!first), true),
                            (Over::Face, true),
                            (Over::Tilt(Some(0)), true),
                            (Over::Tilt(Some(1)), true),
                            (Over::Tilt(Some(2)), true),
                            (Over::Tilt(None), true),
                            (Over::Chord, true),
                        ] {
                            if told {
                                let ts = || run.iter().flat_map(|r| r.2.iter().map(|q| q.1));
                                let of = format!(
                                    " of face {face}'s contact from t {:.5} to {:.5} over {over:?}{}",
                                    ts().fold(f64::INFINITY, f64::min),
                                    ts().fold(f64::NEG_INFINITY, f64::max),
                                    if alone { " alone" } else { "" }
                                );
                                crate::native::sweep_pipe::FITTING.with_borrow_mut(|f| *f = of);
                            }
                            // (The last try: the chord with t warped by its sides.)
                            let by_sides;
                            let chord = match (over, alone) {
                                (Over::Chord, true) if holes.is_empty() => {
                                    by_sides = self.chord_by(face, &run, true);
                                    &by_sides
                                }
                                _ => &chord,
                            };
                            let tilt = match over {
                                Over::Tilt(keep) => {
                                    let pts: Vec<(P2, f64)> = run
                                        .iter()
                                        .chain(holes.iter().flatten())
                                        .flat_map(|r| r.2.iter().copied())
                                        .collect();
                                    match self.tilt_of(face, &pts, keep) {
                                        Some(tilt) => Some(tilt),
                                        None => {
                                            if std::env::var_os("CADRS_SWEEP_CHORD").is_some() {
                                                eprintln!(
                                                    "    face {face}: no plane for {over:?} (from t {:.5})",
                                                    pts[0].1
                                                );
                                            }
                                            continue;
                                        }
                                    }
                                }
                                _ => None,
                            };
                            let on = |q: &(P2, f64)| match (over, &tilt) {
                                (Over::U(true), _) => P2::new(q.0.x, q.1),
                                (Over::U(false), _) => P2::new(q.0.y, q.1),
                                (Over::Tilt(_), Some(tilt)) => tilt.over(q.0, q.1).0,
                                _ => q.0,
                            };
                            let mut uses: Vec<Use> = match (over, &chord) {
                                (Over::Chord, None) => continue,
                                (Over::Chord, Some(c)) => {
                                    // (Across the sheet's pole, between two runs' tips: a
                                    // curve of one point.)
                                    let tip = |a: &Use, z: &Use| {
                                        let (from, to) = (ends_of(a).1, ends_of(z).0);
                                        let at_pole = c.poles.iter().zip([0.0, 1.0]).any(|(&pole, y)| {
                                            pole && from.y == y && to.y == y
                                        });
                                        (at_pole && (from.x - to.x).abs() > tol::REL_POINT).then(|| Use {
                                            curve: TIP,
                                            fwd: true,
                                            uv: vec![from, to],
                                        })
                                    };
                                    let mut uses: Vec<Use> = Vec::new();
                                    for (r, uv) in run.iter().zip(&c.uvs) {
                                        let u = Use {
                                            curve: r.0,
                                            fwd: r.1,
                                            uv: uv.clone(),
                                        };
                                        uses.extend(uses.last().and_then(|last| tip(last, &u)));
                                        uses.push(u);
                                    }
                                    if let Some(last) = uses.last().and_then(|z| tip(z, &uses[0])) {
                                        uses.push(last);
                                    }
                                    uses
                                }
                                _ => run
                                    .iter()
                                    .map(|r| Use {
                                        curve: r.0,
                                        fwd: r.1,
                                        uv: r.2.iter().map(on).collect(),
                                    })
                                    .collect(),
                            };
                            // (Anticlockwise in the sheet's parameters: the cycle was followed either way.)
                            let ring = ring_of(&uses);
                            if area_of(&ring) < 0.0 {
                                uses.reverse();
                                for u in &mut uses {
                                    u.fwd = !u.fwd;
                                }
                            }
                            let (mut lo, mut hi) = (ring[0], ring[0]);
                            for p in &ring {
                                (lo, hi) = (lo.inf(p), hi.sup(p));
                            }
                            let pad = (hi - lo) * OUTLINE_PAD;
                            // The sheet's box: the cell's and a little more, but not past
                            // an end of the face's own surface along the chart's first
                            // parameter (or both, over the face). Do not pad past it: a
                            // spline carried on beyond its last knot swings a strip's
                            // width within the pad, and every chart of a cell that ends
                            // at such an edge missed there.
                            let (blo, bhi) = {
                                let ends = self.surface_ends(face);
                                let (mut blo, mut bhi) = (lo - pad, hi + pad);
                                let mut keep = |k: usize, end: Option<(f64, f64)>| {
                                    if let Some((a, z)) = end {
                                        blo[k] = blo[k].max(a.min(lo[k]));
                                        bhi[k] = bhi[k].min(z.max(hi[k]));
                                    }
                                };
                                match (over, &tilt) {
                                    (Over::U(true), _) => keep(0, ends[0]),
                                    (Over::U(false), _) => keep(0, ends[1]),
                                    (Over::Face, _) => {
                                        keep(0, ends[0]);
                                        keep(1, ends[1]);
                                    }
                                    (Over::Tilt(Some(k @ (0 | 1))), Some(tilt)) => {
                                        keep(0, ends[k].map(|(a, z)| (tilt.along(a), tilt.along(z))))
                                    }
                                    // A chord ending at the cell's own instants and
                                    // sides. Past a cut where the contact turns about a
                                    // point of its face (a torus's circle all in contact
                                    // at once) there is no row to carry on, and past a
                                    // side the contact touches, the contact beyond the
                                    // face's edge comes back to it: every fit over the pad
                                    // missed there.
                                    (Over::Chord, _) if alone => {
                                        keep(0, Some((lo.x, hi.x)));
                                        keep(1, Some((lo.y, hi.y)));
                                    }
                                    _ => {}
                                }
                                (blo, bhi)
                            };
                            // The holes' boundaries: clockwise.
                            let mut hole_rings: Vec<(Vec<Use>, Vec<P2>)> = Vec::new();
                            for hole in &holes {
                                let mut uses: Vec<Use> = hole
                                    .iter()
                                    .map(|r| Use {
                                        curve: r.0,
                                        fwd: r.1,
                                        uv: r.2.iter().map(on).collect(),
                                    })
                                    .collect();
                                let mut ring = ring_of(&uses);
                                if area_of(&ring) > 0.0 {
                                    uses.reverse();
                                    for u in &mut uses {
                                        u.fwd = !u.fwd;
                                    }
                                    ring.reverse();
                                }
                                hole_rings.push((uses, ring));
                            }
                            let began = web_time::Instant::now();
                            // (A chord is fitted over all its box either way.)
                            let alone = alone && !matches!(over, Over::Chord);
                            let cell = match alone {
                                true => {
                                    let Some(mut cell) = Outline::of(&ring, blo, bhi)
                                    else {
                                        continue;
                                    };
                                    let holes: Option<Vec<Outline>> = hole_rings
                                        .iter()
                                        .map(|h| Outline::of(&h.1, blo, bhi))
                                        .collect();
                                    let Some(holes) = holes else {
                                        continue;
                                    };
                                    for hole in &holes {
                                        cell.less(hole);
                                    }
                                    Some(cell)
                                }
                                false => None,
                            };
                            let ask = |u: f64, v: f64| cell.as_ref().map_or(Ask::Must, |c| c.ask(u, v));
                            let ask: Option<&(dyn Fn(f64, f64) -> Ask + Sync)> =
                                alone.then_some(&ask);
                            let mut seeds: Vec<(P2, f64)> = run
                                .iter()
                                .chain(holes.iter().flatten())
                                .flat_map(|r| r.2.iter().copied())
                                .collect();
                            let mut instants = Vec::new();
                            if let (Over::Face, Some(ask)) = (over, ask) {
                                let within;
                                (instants, within) =
                                    self.instants_within(face, &seeds, blo, bhi, ask);
                                seeds.extend(within);
                            }
                            // (The boundary's points in the chart, to hold the sheet against.)
                            let rim: Vec<(P2, (P2, f64))> = match (over, &chord) {
                                (Over::Chord, Some(c)) => run
                                    .iter()
                                    .zip(&c.uvs)
                                    .flat_map(|(r, uv)| uv.iter().copied().zip(r.2.iter().copied()))
                                    .collect(),
                                _ => run
                                    .iter()
                                    .flat_map(|r| r.2.iter())
                                    .map(|q| (on(q), *q))
                                    .collect(),
                            };
                            // (The heights of a plane's contact: over the cell and its margin.)
                            let tilt = tilt.zip(ask).map(|(tilt, ask)| {
                                self.tilt_over(&tilt, &seeds, blo, bhi, ask)
                            });
                            let sheet = match over {
                                Over::Tilt(_) => tilt.as_ref().zip(ask).and_then(|(tilt, ask)| {
                                    self.sheet_by_tilt(tilt, blo, bhi, fit, ask)
                                }),
                                Over::U(by_u) => {
                                    self.sheet_asked(&makers, by_u, blo, bhi, fit, ask)
                                }
                                Over::Face => self.sheet_by_time(
                                    face,
                                    &seeds,
                                    blo,
                                    bhi,
                                    fit,
                                    ask.map(|a| (a, &instants[..])),
                                ),
                                Over::Chord => chord.as_ref().and_then(|c| {
                                    self.sheet_by_chord(face, c, blo, bhi, fit)
                                }),
                            };
                            if told {
                                tries.lock().unwrap().push((
                                    format!("{over:?}{}", if alone { " alone" } else { "" }),
                                    sheet.is_some(),
                                    began.elapsed().as_secs_f64(),
                                ));
                            }
                            let Some(sheet) = sheet else {
                                continue;
                            };
                            // (Over all its box by the face's u or v, the contact itself
                            // where the motion has its derivatives: the fit says it is there.)
                            let surf = match (over, self.motion) {
                                (Over::U(by_u), Motion::Steps(steps)) if !alone => {
                                    let chart =
                                        self.chart(face, &makers, by_u, blo, bhi);
                                    Surface::Swept(Rc::new(super::super::sweep_sheet::Swept::face(
                                        &shared(steps),
                                        chart,
                                        fit,
                                        Some(sheet),
                                    )))
                                }
                                _ => Surface::Nurbs(Rc::new(sheet)),
                            };
                            // A sheet has its cell's boundary. A cell with no area in the
                            // chart holds a fit nowhere: the roof's contact that stays on
                            // one curve of its face while the body turns fitted over the
                            // face, 1 mm off its own edges.
                            // (By the sheet's nearest point where its point at the
                            // boundary's own parameters is off: a boundary point a little
                            // along its face from the contact is as far along the sheet.)
                            let edges: Vec<Option<usize>> = run
                                .iter()
                                .flat_map(|r| r.2.iter().map(|_| r.3.as_ref().map(|e| e.0)))
                                .collect();
                            let parted = std::cell::Cell::new(false);
                            let stray = rim
                                .iter()
                                .enumerate()
                                .map(|(i, (uv, q))| {
                                    let own = &self.b.faces[face].surf;
                                    let to = |x: P3| {
                                        let off = (surf.eval(uv.x, uv.y) - x).norm();
                                        if off <= 16.0 * fit {
                                            return off;
                                        }
                                        let (u, v) = surf.project(&x, Some((uv.x, uv.y)));
                                        off.min((surf.eval(u, v) - x).norm())
                                    };
                                    let at = own.eval(q.0.x, q.0.y);
                                    let x = self.world(&at, q.1);
                                    let off = to(x);
                                    if off <= 16.0 * fit {
                                        return off;
                                    }
                                    // (Along a smooth edge one curve stands for both faces'
                                    // contacts. Where it is the other face's, a hair of an
                                    // angle from this one's, the sheet is held to its own,
                                    // and the edge's tolerance says how far that is.)
                                    let edge = edges.get(i).copied().flatten();
                                    if edges.len() != rim.len()
                                        || !edge.is_some_and(|e| self.others_contact(e, face, &at, q.1))
                                    {
                                        return off;
                                    }
                                    let on = self.onto_contact(face, q.1, q.0);
                                    let held = to(self.world(&own.eval(on.x, on.y), q.1));
                                    if held < off {
                                        parted.set(true);
                                    }
                                    held.min(off)
                                })
                                .fold(0.0, f64::max);
                            if stray > 16.0 * fit {
                                if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                                    eprintln!(
                                        "    face {face}'s sheet over {over:?}{} is {stray:.3e} off its cell's boundary",
                                        if alone { " alone" } else { "" }
                                    );
                                }
                                continue;
                            }
                            if parted.get() {
                                apart.lock().unwrap().insert(face);
                            }
                            // A contact the instants beside it cover, at every point of
                            // its boundary and at the nodes of a grid within it, is within
                            // the sweep: left out.
                            // (How far a point of the face is bare at t, by its speed:
                            // under zero the instants beside it cover it.)
                            let bare = |uv: P2, t: f64| {
                                let p = self.b.faces[face].surf.eval(uv.x, uv.y);
                                let rate = self.speed(t, &p).norm_squared() / self.size;
                                self.exposure(face, uv, t).map(|x| x / rate.max(tol::TINY))
                            };
                            let under =
                                |uv: P2, t: f64| bare(uv, t).is_some_and(|x| x < -tol::REL_POINT);
                            let within = |q: P2| {
                                inside(&ring, q) && !hole_rings.iter().any(|h| inside(&h.1, q))
                            };
                            // (The chart's point as the face's (u, v) and its instant.)
                            let node = |q: P2| -> Option<(P2, f64)> {
                                match over {
                                    Over::Face => self
                                        .instant_over(face, &seeds, hi - lo, q)
                                        .map(|t| (q, t)),
                                    Over::Tilt(_) => {
                                        tilt.as_ref().and_then(|tilt| self.tilt_point(tilt, q))
                                    }
                                    _ => {
                                        let place = self.motion.place(q.y);
                                        let p = Self::seat(&place, &surf.eval(q.x, q.y));
                                        let (u, v) = self.b.faces[face].surf.project(&p, None);
                                        Some((P2::new(u, v), q.y))
                                    }
                                }
                            };
                            let bare_at = |q: P2| node(q).and_then(|(uv, t)| bare(uv, t));
                            const GRID: usize = 12;
                            // (The nodes of an n by m grid over the box that lie within the
                            // cell, each with how bare: none if one of them is.)
                            let nodes = |n: usize, m: usize| -> Option<Vec<(P2, f64)>> {
                                (0..n * m)
                                    .map(|g| {
                                        P2::new(
                                            lo.x + (hi.x - lo.x) * ((g % n) as f64 + 0.5) / n as f64,
                                            lo.y + (hi.y - lo.y) * ((g / n) as f64 + 0.5) / m as f64,
                                        )
                                    })
                                    .filter(|q| within(*q))
                                    .map(|q| {
                                        bare_at(q)
                                            .filter(|x| *x < -tol::REL_POINT)
                                            .map(|x| (q, x))
                                    })
                                    .collect()
                            };
                            // As fine as the trim's own grid over a cell: what is bare
                            // between coarser nodes the trim would have kept. (Coarsely
                            // first: most contacts are bare at one of few nodes.)
                            let (gu, gv) = {
                                let (_, su, sv) =
                                    surf.d1(0.5 * (lo.x + hi.x), 0.5 * (lo.y + hi.y));
                                let fine = |d: V3, span: f64| {
                                    let n = d.norm() * span / (COVER_STEP * self.size);
                                    (n.ceil() as usize).clamp(GRID, FINEST)
                                };
                                (fine(su, hi.x - lo.x), fine(sv, hi.y - lo.y))
                            };
                            let inner: Option<Vec<(P2, f64)>> = match over {
                                Over::Chord => None,
                                _ => nodes(GRID, GRID)
                                    .filter(|coarse| coarse.len() >= 4)
                                    .and_then(|coarse| match (gu, gv) {
                                        (GRID, GRID) => Some(coarse),
                                        _ => nodes(gu, gv),
                                    }),
                            };
                            // Between the nodes too: from the eight least covered, uphill
                            // by ever smaller steps. (The boat's hull under its chimney: a
                            // contact 25 mm by 6 mm, under at every node, was bare over
                            // 2.8 mm² between them, and left out it was a hole.)
                            let uphill = |from: P2, mut x: f64| -> bool {
                                const WAYS: [(f64, f64); 8] = [
                                    (-1.0, 0.0),
                                    (1.0, 0.0),
                                    (0.0, -1.0),
                                    (0.0, 1.0),
                                    (-1.0, -1.0),
                                    (1.0, 1.0),
                                    (-1.0, 1.0),
                                    (1.0, -1.0),
                                ];
                                let mut q = from;
                                let mut step = V2::new(
                                    (hi.x - lo.x) * 0.5 / gu as f64,
                                    (hi.y - lo.y) * 0.5 / gv as f64,
                                );
                                let mut moves = 0;
                                for _ in 0..6 {
                                    while moves < 64 {
                                        let best = WAYS
                                            .iter()
                                            .map(|w| P2::new(q.x + step.x * w.0, q.y + step.y * w.1))
                                            .filter(|p| within(*p))
                                            .filter_map(|p| bare_at(p).map(|y| (p, y)))
                                            .max_by(|a, z| a.1.total_cmp(&z.1));
                                        match best {
                                            Some((p, y)) if y > x => {
                                                (q, x) = (p, y);
                                                moves += 1;
                                                if x >= -tol::REL_POINT {
                                                    return true;
                                                }
                                            }
                                            _ => break,
                                        }
                                    }
                                    step *= 0.5;
                                }
                                false
                            };
                            // Covered by more than the sheets' fit and the mesh can be off, at some
                            // node, and turning by more than two sheets that touch: the cells about a
                            // contact left out close over it along a crossing of theirs, which meets at
                            // no more than the contact turns by, and where the fold there is shallower
                            // or flatter than that no crossing is found. Such a contact stays, and the
                            // cells about it stay joined through it. (A contact left out only saves
                            // work: `lean/Sweep/Trim.lean`, `bare_all_or_none`, drops one kept.)
                            let turns = |nodes: &[(P2, f64)]| {
                                let mut normals = nodes
                                    .iter()
                                    .filter_map(|(q, _)| surf.normal(q.x, q.y).try_normalize(tol::TINY));
                                normals.next().is_some_and(|first| {
                                    normals.any(|n| n.cross(&first).norm() > super::cross::touching())
                                })
                            };
                            let deep = self.slack + 2.0 * tol::REL_CONFUSION * self.size;
                            let resolved = |nodes: &[(P2, f64)]| {
                                nodes.iter().rev().any(|&(q, _)| {
                                    let w = match over {
                                        Over::U(_) => Some(surf.eval(q.x, q.y)),
                                        _ => node(q).map(|(uv, t)| {
                                            self.world(&self.b.faces[face].surf.eval(uv.x, uv.y), t)
                                        }),
                                    };
                                    w.is_some_and(|w| self.held_deeper(&w, deep, None, true).0.is_some())
                                })
                            };
                            let covered = inner.is_some_and(|mut nodes| {
                                nodes.sort_by(|a, z| z.1.total_cmp(&a.1));
                                if nodes.iter().take(8).any(|&(q, x)| uphill(q, x)) {
                                    return false;
                                }
                                let resolved = turns(&nodes) && resolved(&nodes);
                                if !resolved && crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                                    eprintln!(
                                        "    face {face}'s contact over {over:?} {lo:?}..{hi:?} kept: within the sweep by less than {deep:.2e}"
                                    );
                                }
                                resolved
                            });
                            if covered && seeds.iter().all(|&(uv, t)| under(uv, t)) {
                                if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                                    eprintln!(
                                        "    face {face}'s contact over {over:?} {lo:?}..{hi:?} left out: within the sweep at every node"
                                    );
                                }
                                return Ok(None);
                            }
                            let at = uses
                                .iter()
                                .find(|u| u.curve == run[0].0)
                                .map_or(P2::origin(), |u| u.uv[u.uv.len() / 2]);
                            let (_, su, sv) = surf.d1(at.x, at.y);
                            let m = makers[run[0].2.len() / 2];
                            return Ok(Some((
                                surf,
                                su.cross(&sv).dot(&self.normal(&m)) > 0.0,
                                std::iter::once(uses)
                                    .chain(hole_rings.into_iter().map(|h| h.0))
                                    .collect(),
                                match over {
                                    Over::U(_) => Own::Face(face),
                                    Over::Tilt(_) => match tilt {
                                        Some(tilt) => Own::Tilt(Box::new(tilt)),
                                        None => Own::Face(face),
                                    },
                                    Over::Chord => match &chord {
                                        Some(c) => Own::Chord {
                                            face,
                                            span: c.span,
                                            warp: c.warp,
                                        },
                                        None => Own::Face(face),
                                    },
                                    Over::Face => Own::Solved {
                                        face,
                                        seeds,
                                        span: hi - lo,
                                    },
                                },
                                format!("face {face} over {over:?} {lo:?}..{hi:?}"),
                            )));
                        }
                        // A contact no surface fits, smaller than the trim tells the cover
                        // apart by and under the instants beside it all round its boundary,
                        // is within the sweep: left out. (The boat's face 1958 between two
                        // contacts left out: a part 1.5e-5 of the face's u wide.)
                        let rim = || run.iter().flat_map(|r| r.2.iter());
                        let own = &self.b.faces[face].surf;
                        let place = |q: &(P2, f64)| self.world(&own.eval(q.0.x, q.0.y), q.1);
                        let (low, high) = rim().map(place).fold(
                            (V3::repeat(f64::INFINITY), V3::repeat(f64::NEG_INFINITY)),
                            |(low, high), p| (low.inf(&p.coords), high.sup(&p.coords)),
                        );
                        let small = (high - low).norm() < COVER_STEP * self.size;
                        let under = |q: &(P2, f64)| {
                            let p = own.eval(q.0.x, q.0.y);
                            let rate = self.speed(q.1, &p).norm_squared() / self.size;
                            self.exposure(face, q.0, q.1)
                                .is_some_and(|x| x / rate.max(tol::TINY) < -tol::REL_POINT)
                        };
                        if small && rim().all(under) {
                            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                                eprintln!(
                                    "    face {face}'s contact no surface fits, {:.3e} across, left out: within the sweep all round",
                                    (high - low).norm()
                                );
                            }
                            return Ok(None);
                        }
                        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                            eprintln!(
                                "    face {face}'s contact won't fit (a chord {}): its boundary's runs (edge, from t, to t, the least and most t, points, the least and most u) {:?}",
                                chord.is_some(),
                                run.iter()
                                    .map(|r| {
                                        let ts = r.2.iter().map(|q| q.1);
                                        let us = r.2.iter().map(|q| q.0.x);
                                        (
                                            r.3.as_ref().map(|e| e.0),
                                            r.2[0].1,
                                            r.2[r.2.len() - 1].1,
                                            ts.clone().fold(f64::INFINITY, f64::min),
                                            ts.fold(f64::NEG_INFINITY, f64::max),
                                            r.2.len(),
                                            us.clone().fold(f64::INFINITY, f64::min),
                                            us.fold(f64::NEG_INFINITY, f64::max),
                                        )
                                    })
                                    .collect::<Vec<_>>()
                            );
                        }
                        lacks.set(true);
                        Err(format!("a contact of face {face} won't fit"))
                        };
                        let made = fit_face();
                        if lacks.get() && let Ok(mut unfit) = unfit.lock() {
                            unfit.push(face);
                        }
                        self.fits.set(key, ids, &made, lacks.get());
                        made
                    }
                    })();
                    if told && let Ok(mut spent) = spent.lock() {
                        spent[usize::from(of_edge)] += began.elapsed().as_secs_f64();
                    }
                    made
                })
                .collect()
        };
        if told && let Ok(spent) = spent.lock() {
            eprintln!(
                "  contact set: the faces' sheets took {:.1} s of one core, the edges' {:.1} s",
                spent[0], spent[1]
            );
        }
        let mut bridged = 0;
        for f in fitted {
            match f {
                Ok(Some((surf, sense, mut rings, own, name))) => {
                    for (k, u) in rings.iter_mut().flatten().enumerate() {
                        if u.curve == TIP {
                            let p = surf.eval(u.uv[0].x, u.uv[0].y);
                            u.curve = curve(Shared::Tip(cells.len(), k), &|| vec![p, p]);
                        }
                    }
                    // Two contacts that end at one vertex at two instants (the one along an edge
                    // its faces meet smoothly at is both faces', by the one's normal): the
                    // vertex's path between them, as the sweeps of the edges there run it.
                    let corner =
                        |u: &Use, last: bool| corner_of.get(&(u.curve, u.fwd == last)).copied();
                    for ring in &mut rings {
                        let mut k = 0;
                        while k < ring.len() {
                            let z = (k + 1) % ring.len();
                            k += 1;
                            let (Some((v, from)), Some((w, to))) =
                                (corner(&ring[k - 1], true), corner(&ring[z], false))
                            else {
                                continue;
                            };
                            if v != w || from == to {
                                continue;
                            }
                            let (a, b) = (ends_of(&ring[k - 1]).1, ends_of(&ring[z]).0);
                            let between = path(&mut curve, v, from, to, &|t| {
                                a + (b - a) * ((t - from) / (to - from))
                            });
                            bridged += between.len();
                            let n = between.len();
                            ring.splice(k..k, between);
                            k += n;
                        }
                    }
                    cells.push((surf, sense, rings, false));
                    owns.push(own);
                    names.push(name);
                }
                Ok(None) => left_out += 1,
                Err(e) => refused.push(e),
            }
        }
        if told && bridged > 0 {
            eprintln!(
                "  contact set: {bridged} paths of a vertex put between two contacts that end at it at two instants"
            );
        }
        stage("the sheets fitted");
        let mut unfit = unfit.into_inner().unwrap_or_default();
        unfit.sort_unstable();
        unfit.dedup();
        unfit.retain(|f| !cornered.contains(f));
        if !last && !unfit.is_empty() {
            return Ok(Contact::Unfit(unfit));
        }
        if told {
            let sharp: Vec<usize> = (0..self.b.edges.len()).filter(|&e| self.sharp(e)).collect();
            if std::env::var_os("CADRS_SWEEP_NAMES").is_some() {
                // (And the sine of the angle its faces meet at, at its middle.)
                let angle = |e: usize| {
                    let edge = &self.b.edges[e];
                    let pe = edge.curve.point(0.5 * (edge.t[0] + edge.t[1]));
                    let n = |face: usize| {
                        let (u, v) = self.b.faces[face].surf.project(&pe, None);
                        self.out(face, P2::new(u, v))
                    };
                    n(self.edge_faces[e][0])
                        .cross(&n(self.edge_faces[e][1]))
                        .norm()
                };
                eprintln!(
                    "  contact set: the edges hollow by less than {:.0e} (each with how deep the sweep folds about it, and whether that is within the slack {:.2e}) {:?}",
                    tol::TANGENT,
                    self.slack,
                    (0..self.b.edges.len())
                        .filter(|&e| {
                            self.bent_over(e, tol::ANGULAR_POINT)
                                && !self.bent_over(e, tol::TANGENT)
                                && self.hollow(e)
                        })
                        .map(|e| (e, format!("{:.2e}", self.fold_depth(e)), self.shut(e)))
                        .collect::<Vec<_>>()
                );
                eprintln!(
                    "  contact set: the hollow edges (with their faces and angle) {:?}",
                    sharp
                        .iter()
                        .filter(|&&e| self.hollow(e))
                        .map(|&e| (e, &self.edge_faces[e], format!("{:.2e}", angle(e))))
                        .collect::<Vec<_>>()
                );
                eprintln!(
                    "  contact set: the sharp edges under a hundredth of a radian (with their faces and angle) {:?}",
                    sharp
                        .iter()
                        .filter(|&&e| !self.hollow(e) && angle(e) < 0.01)
                        .map(|&e| (e, &self.edge_faces[e], format!("{:.2e}", angle(e))))
                        .collect::<Vec<_>>()
                );
            }
            eprintln!(
                "  contact set: {left_out} sheets left out, within the sweep (hollow edges' sweeps and covered contacts; {} of the body's {} sharp edges are hollow)",
                sharp.iter().filter(|&&e| self.hollow(e)).count(),
                sharp.len()
            );
        }
        if told {
            let tries = tries.into_inner().unwrap();
            let mut by: std::collections::BTreeMap<(String, bool), (usize, f64, f64)> =
                Default::default();
            for (over, ok, s) in &tries {
                let e = by.entry((over.clone(), *ok)).or_default();
                *e = (e.0 + 1, e.1 + s, e.2.max(*s));
            }
            for ((over, ok), (n, sum, most)) in by {
                eprintln!(
                    "  contact set: {n} tries over {over} (fitted {ok}) took {sum:.1} s of one core, the longest {most:.2} s"
                );
            }
        }
        // The faces where the motion starts and ends: the parts that trail and that lead.
        for face in 0..self.b.faces.len() {
            for end in [false, true] {
                let t = time_of(end);
                let f = &self.b.faces[face];
                let kept = |g: f64| if end { g > 0.0 } else { g < 0.0 };
                // The kept pieces of its edges, the way its loops run, each with its ends.
                let mut pieces: Vec<(Use, P3, P3)> = Vec::new();
                for c in f.loops.iter().flatten() {
                    let e = &self.b.edges[c.edge];
                    if e.degenerate {
                        continue;
                    }
                    let ss = &stops[&(c.edge, end)];
                    let mut of: Vec<(Use, P3, P3)> = Vec::new();
                    if std::env::var("CADRS_SWEEP_CELL")
                        .ok()
                        .and_then(|v| v.parse::<usize>().ok())
                        == Some(face)
                    {
                        eprintln!(
                            "    face {face} at the motion's end {end}: edge {} (fwd {}, of faces {:?}) stops {ss:.5?}, the lead between {:?}; from {:.7?} to {:.7?}",
                            c.edge,
                            c.fwd,
                            &self.edge_faces[c.edge],
                            (0..ss.len() - 1)
                                .map(|i| format!(
                                    "{:.3e}",
                                    self.lead(
                                        face,
                                        self.uv_on(face, c.edge, 0.5 * (ss[i] + ss[i + 1])),
                                        t
                                    )
                                ))
                                .collect::<Vec<_>>(),
                            self.world(&e.curve.point(e.t[0]), t),
                            self.world(&e.curve.point(e.t[1]), t)
                        );
                    }
                    for i in 0..ss.len() - 1 {
                        let mid = self.uv_on(face, c.edge, 0.5 * (ss[i] + ss[i + 1]));
                        if !kept(self.lead(face, mid, t)) {
                            continue;
                        }
                        let (a, z) = if c.fwd {
                            (ss[i], ss[i + 1])
                        } else {
                            (ss[i + 1], ss[i])
                        };
                        for u in rim(&mut curve, c.edge, end, a, z, &|s| {
                            self.uv_on(face, c.edge, s)
                        }) {
                            of.push((
                                u,
                                self.world(&e.curve.point(a), t),
                                self.world(&e.curve.point(z), t),
                            ));
                        }
                    }
                    if !c.fwd {
                        of.reverse();
                    }
                    pieces.extend(of);
                }
                if pieces.is_empty() {
                    continue;
                }
                // Its contact then, either way along.
                let across: Vec<(usize, P3, P3)> = links
                    .iter()
                    .enumerate()
                    .filter(|(_, l)| l.face == face && l.end == end && l.to.is_some())
                    .filter(|(_, l)| !self.link_is_point(l))
                    .map(|(li, l)| {
                        let at = |q: &P2| self.world(&f.surf.eval(q.x, q.y), t);
                        (li, at(&l.uvs[0]), at(l.uvs.last().unwrap()))
                    })
                    .collect();
                let mut left: Vec<bool> = vec![true; pieces.len()];
                let mut crossed: Vec<bool> = vec![false; across.len()];
                let mut rings: Vec<Vec<Use>> = Vec::new();
                let mut open = false;
                let mut pieces: Vec<Option<(Use, P3, P3)>> = pieces.into_iter().map(Some).collect();
                while let Some(first) = left.iter().position(|&l| l) {
                    left[first] = false;
                    let (u, start, mut at) = pieces[first].take().unwrap();
                    let mut ring = vec![u];
                    for _ in 0..4 * left.len() + 8 {
                        if (at - start).norm() <= join {
                            break;
                        }
                        let next = (0..left.len())
                            .filter(|&k| left[k])
                            .filter_map(|k| Some((k, (pieces[k].as_ref()?.1 - at).norm())))
                            .filter(|n| n.1 <= join)
                            .min_by(|a, z| a.1.total_cmp(&z.1))
                            .map(|n| n.0);
                        if let Some(k) = next {
                            left[k] = false;
                            let (u, _, z) = pieces[k].take().unwrap();
                            ring.push(u);
                            at = z;
                            continue;
                        }
                        let over = (0..across.len()).find(|&k| {
                            !crossed[k]
                                && ((across[k].1 - at).norm() <= near
                                    || (across[k].2 - at).norm() <= near)
                        });
                        let Some(k) = over else {
                            open = true;
                            break;
                        };
                        crossed[k] = true;
                        let (li, a, z) = across[k];
                        let fwd = (a - at).norm() <= near;
                        let l = &links[li];
                        ring.push(Use {
                            curve: curve(Shared::Link(li), &|| {
                                l.uvs
                                    .iter()
                                    .map(|q| self.world(&f.surf.eval(q.x, q.y), t))
                                    .collect()
                            }),
                            fwd,
                            uv: l.uvs.clone(),
                        });
                        at = if fwd { z } else { a };
                    }
                    rings.push(ring);
                }
                // Where a ring passes a pole of the face (one point, its parameters apart): the
                // pole's edge, so that the ring closes in the parameters too.
                for (ri, ring) in rings.iter_mut().enumerate() {
                    let mut k = 0;
                    while k < ring.len() && !open {
                        let ends = |u: &Use| {
                            let (a, z) = (u.uv[0], u.uv[u.uv.len() - 1]);
                            if u.fwd { (a, z) } else { (z, a) }
                        };
                        let (from, to) = (ends(&ring[k]).1, ends(&ring[(k + 1) % ring.len()]).0);
                        let (pa, pz) = (f.surf.eval(from.x, from.y), f.surf.eval(to.x, to.y));
                        if (pa - pz).norm() <= near && (from - to).norm() > tol::ANGULAR_POINT {
                            let p = self.world(&pa, t);
                            ring.insert(
                                k + 1,
                                Use {
                                    curve: curve(Shared::Pole(face, end, ri, k), &|| vec![p, p]),
                                    fwd: true,
                                    uv: vec![from, to],
                                },
                            );
                            k += 1;
                        }
                        k += 1;
                    }
                }
                if open {
                    refused.push(format!(
                        "face {face}{} at the motion's {} has a boundary that doesn't close",
                        self.face_over(face),
                        if end { "end" } else { "start" }
                    ));
                    continue;
                }
                let pl = self.motion.place(t);
                // One cell to each ring no other goes about, with the rings just within it
                // as its holes: two parts of the face apart are two cells, each kept or
                // dropped by its own count (a capsule's cap led in two places, and one
                // witness dropped both).
                let outlines: Vec<Vec<P2>> = rings.iter().map(|r| ring_of(r)).collect();
                let about: Vec<Vec<usize>> = (0..rings.len())
                    .map(|i| {
                        (0..rings.len())
                            .filter(|&j| j != i && inside(&outlines[j], outlines[i][0]))
                            .collect()
                    })
                    .collect();
                let mut parts: Vec<(usize, Vec<Vec<Use>>)> = Vec::new();
                let mut holes: Vec<(usize, Vec<Use>)> = Vec::new();
                for (i, ring) in rings.into_iter().enumerate() {
                    match about[i].len() % 2 {
                        0 => parts.push((i, vec![ring])),
                        // (Its outer ring: the one about it that the most others go about.)
                        _ => {
                            let outer = about[i]
                                .iter()
                                .copied()
                                .max_by_key(|&j| about[j].len())
                                .unwrap_or(i);
                            holes.push((outer, ring));
                        }
                    }
                }
                for (outer, ring) in holes {
                    match parts.iter_mut().find(|p| p.0 == outer) {
                        Some(part) => part.1.push(ring),
                        None => parts.push((outer, vec![ring])),
                    }
                }
                for (_, rings) in parts {
                    cells.push((
                        f.surf.transformed(&Affine { m: pl.0, t: pl.1 }),
                        f.sense,
                        rings,
                        true,
                    ));
                    owns.push(Own::At(t, face));
                    names.push(format!("face {face} at {t}"));
                }
            }
        }
        let unburied = [
            refused.len(),
            empty.load(std::sync::atomic::Ordering::Relaxed),
            holed.1,
        ];
        self.unburied
            .store(unburied.iter().sum(), std::sync::atomic::Ordering::Relaxed);
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            eprintln!(
                "  contact set: cells missing but not for being within the sweep {unburied:?} (refused, of no extent, holes shut)"
            );
        }
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            eprintln!(
                "  contact set: {} cells, {} shared curves; refused: {refused:?}",
                cells.len(),
                curves.len()
            );
        }
        if crate::native::env_flag!("CADRS_SWEEP_NAMES") {
            for (i, n) in names.iter().enumerate() {
                eprintln!("    cell {i}: {n}");
            }
        }
        // (`CADRS_SWEEP_USES=<n>,…`: those cells' curves, each with its points in the cell's
        // parameters and in space.)
        for (n, c) in std::env::var("CADRS_SWEEP_USES")
            .iter()
            .flat_map(|v| v.split(','))
            .filter_map(|v| v.parse::<usize>().ok())
            .filter_map(|i| Some((i, cells.get(i)?)))
        {
            for (ri, ring) in c.2.iter().enumerate() {
                for u in ring {
                    let key = ids.iter().find(|k| *k.1 == u.curve).map(|k| *k.0);
                    eprintln!(
                        "    cell {n} ring {ri}: {key:?} (curve {}, fwd {}): {:.6?}; in space {:.5?}; on the sheet {:.5?}",
                        u.curve,
                        u.fwd,
                        u.uv,
                        curves[u.curve],
                        u.uv.iter().map(|q| c.0.eval(q.x, q.y)).collect::<Vec<_>>()
                    );
                }
            }
        }
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            let mut count = vec![0usize; curves.len()];
            for u in cells.iter().flat_map(|c| c.2.iter().flatten()) {
                count[u.curve] += 1;
            }
            let mut by: std::collections::BTreeMap<(String, usize), usize> = Default::default();
            for (key, &i) in &ids {
                let kind = format!("{key:?}");
                let kind = kind.split('(').next().unwrap_or("").to_string();
                *by.entry((kind, count[i])).or_default() += 1;
            }
            eprintln!("  shared curves by kind and how many cells use each: {by:?}");
            for (key, &i) in ids.iter().filter(|k| count[*k.1] != 2).take(12) {
                eprintln!("    {key:?} is used {} times", count[i]);
            }
        }
        // (`CADRS_SWEEP_MAPS=<n>`: how much of each cell the sweep covers, and n of them drawn;
        // eight milliseconds a point.)
        if std::env::var_os("CADRS_SWEEP_MAPS").is_some() {
            use rayon::prelude::*;
            let t0 = web_time::Instant::now();
            let found: Vec<(usize, usize)> = cells
                .par_iter()
                .map(|c| {
                    let polys: Vec<Vec<P2>> =
                        c.2.iter()
                            .map(|ring| {
                                ring.iter()
                                    .flat_map(|u| {
                                        let mut q = u.uv.clone();
                                        if !u.fwd {
                                            q.reverse();
                                        }
                                        q
                                    })
                                    .collect()
                            })
                            .collect();
                    let inside = super::super::boolean::interior_points_of_polys(&polys);
                    let under = inside
                        .iter()
                        .filter(|q| self.buried(&c.0.eval(q.x, q.y)))
                        .count();
                    (under, inside.len())
                })
                .collect();
            let all = found.iter().filter(|f| f.1 > 0 && f.0 == f.1).count();
            let none = found.iter().filter(|f| f.1 > 0 && f.0 == 0).count();
            let empty = found.iter().filter(|f| f.1 == 0).count();
            eprintln!(
                "  cells buried at every point tried {all}, at none {none}, at some {}, with no point {empty}; {} points in {:.1} s",
                found.len() - all - none - empty,
                found.iter().map(|f| f.1).sum::<usize>(),
                t0.elapsed().as_secs_f64()
            );
            let within = |polys: &[Vec<P2>], q: &P2| {
                let mut odd = false;
                for poly in polys {
                    for k in 0..poly.len() {
                        let (a, z) = (poly[k], poly[(k + 1) % poly.len()]);
                        if (a.y > q.y) != (z.y > q.y)
                            && q.x < a.x + (q.y - a.y) / (z.y - a.y) * (z.x - a.x)
                        {
                            odd = !odd;
                        }
                    }
                }
                odd
            };
            let maps: usize = std::env::var("CADRS_SWEEP_MAPS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(0);
            for (i, c) in cells
                .iter()
                .enumerate()
                .filter(|(i, _)| found[*i].0 > 0 && found[*i].0 < found[*i].1)
                .take(maps)
            {
                let polys: Vec<Vec<P2>> =
                    c.2.iter()
                        .map(|ring| {
                            ring.iter()
                                .flat_map(|u| {
                                    let mut q = u.uv.clone();
                                    if !u.fwd {
                                        q.reverse();
                                    }
                                    q
                                })
                                .collect()
                        })
                        .collect();
                let (mut lo, mut hi) = (polys[0][0], polys[0][0]);
                for q in polys.iter().flatten() {
                    (lo, hi) = (lo.inf(q), hi.sup(q));
                }
                eprintln!("  cell {i} over {lo:?}..{hi:?}, {:?}", found[i]);
                for j in (0..24).rev() {
                    let row: String = (0..72)
                        .map(|k| {
                            let q = P2::new(
                                lo.x + (hi.x - lo.x) * (k as f64 + 0.5) / 72.0,
                                lo.y + (hi.y - lo.y) * (j as f64 + 0.5) / 24.0,
                            );
                            if !within(&polys, &q) {
                                ' '
                            } else if self.buried(&c.0.eval(q.x, q.y)) {
                                '#'
                            } else {
                                '.'
                            }
                        })
                        .collect();
                    eprintln!("    |{row}|");
                }
            }
        }
        stage("the faces at the motion's ends");
        // The body: a vertex where curves end, an edge a curve, a face a cell.
        let mut out = Body::default();
        // The places the curves end at, and each curve's two.
        let mut places: Vec<P3> = Vec::new();
        let mut place = |p: P3| -> usize {
            match places.iter().position(|q| (q - p).norm() <= near) {
                Some(i) => i,
                None => {
                    places.push(p);
                    places.len() - 1
                }
            }
        };
        let ends: Vec<[usize; 2]> = curves
            .iter()
            .map(|pts| [place(pts[0]), place(pts[pts.len() - 1])])
            .collect();
        // (Two that follow one another in a cell's boundary are one, within `join`.)
        let mut one: Vec<usize> = (0..places.len()).collect();
        let first = |one: &[usize], mut i: usize| {
            for _ in 0..one.len() {
                if one[i] == i {
                    break;
                }
                i = one[i];
            }
            i
        };
        for (_, _, rings, _) in &cells {
            for ring in rings {
                for (k, a) in ring.iter().enumerate() {
                    let z = &ring[(k + 1) % ring.len()];
                    let from = first(&one, ends[a.curve][usize::from(a.fwd)]);
                    let to = first(&one, ends[z.curve][usize::from(!z.fwd)]);
                    if from != to && (places[from] - places[to]).norm() <= join {
                        one[from.max(to)] = from.min(to);
                    }
                }
            }
        }
        let mut vertex_of: Vec<Option<usize>> = vec![None; places.len()];
        let mut params: Vec<Vec<f64>> = Vec::with_capacity(curves.len());
        // Per curve, which of its points it is fitted through: not one within half a
        // spacing of an end, where a point a little off the end's own turns the fit into
        // a hook there.
        let mut kept: Vec<Vec<usize>> = Vec::with_capacity(curves.len());
        for pts in &curves {
            let mut at = vec![0.0];
            for w in pts.windows(2) {
                at.push(at[at.len() - 1] + (w[1] - w[0]).norm().max(tol::TINY));
            }
            let (last, length) = (pts.len() - 1, at[at.len() - 1]);
            let gap = 0.5 * length / last.max(1) as f64;
            let keep: Vec<usize> = (0..=last)
                .filter(|&i| i == 0 || i == last || (at[i] >= gap && length - at[i] >= gap))
                .collect();
            // (Too few left: all of them but an end's own point twice, which bends the
            // curve through two points and one of them again.)
            let keep = if keep.len() >= 4.min(pts.len()) {
                keep
            } else {
                (0..=last)
                    .filter(|&i| i == 0 || i == last || (at[i] > near && length - at[i] > near))
                    .collect()
            };
            // (Nor one as near the last kept as the points between were found to: it says
            // nothing more, and beside a longer step the cubic through such a crowd flies
            // off, 0.04 mm on a piece of 1.5e-4.)
            let apart = 0.25 * fit;
            let mut spaced: Vec<usize> = Vec::with_capacity(keep.len());
            for &i in &keep {
                let clear = |j: usize| (pts[i] - pts[j]).norm() > apart;
                let open = spaced.last().is_none_or(|&j| clear(j)) && clear(last);
                if i == 0 || i == last || open {
                    spaced.push(i);
                }
            }
            let keep = if length > 4.0 * apart { spaced } else { keep };
            let all = pts;
            let pts: Vec<P3> = keep.iter().map(|&i| all[i]).collect();
            let pts = &pts;
            let mut at = vec![0.0];
            for w in pts.windows(2) {
                at.push(at[at.len() - 1] + (w[1] - w[0]).norm().max(tol::TINY));
            }
            kept.push(keep);
            let v = ends[params.len()].map(|end| {
                let at = first(&one, end);
                *vertex_of[at].get_or_insert_with(|| out.add_vertex(places[at]))
            });
            // (A pole's: one point, its parameter from 0 to 1.)
            let degenerate = pts.iter().all(|p| (p - pts[0]).norm() <= near);
            if degenerate {
                at = (0..pts.len())
                    .map(|i| i as f64 / (pts.len() - 1) as f64)
                    .collect();
            }
            let c = NurbsCurve::interpolate(pts, &at, 3.min(pts.len() - 1), None, None);
            out.edges.push(Edge {
                curve: Curve::Nurbs(Rc::new(c)),
                t: [0.0, at[at.len() - 1]],
                v,
                degenerate,
                tol: fit,
            });
            params.push(at);
        }
        for (i, p) in places.iter().enumerate() {
            let at = first(&one, i);
            if let Some(v) = vertex_of[at] {
                out.verts[v].tol = out.verts[v].tol.max((p - places[at]).norm());
            }
        }
        for (surf, sense, rings, as_faced) in cells {
            let mut loops = Vec::new();
            for mut ring in rings {
                // (Clockwise in its parameters for a face that looks the other way.)
                if !sense && !as_faced {
                    ring.reverse();
                    for u in &mut ring {
                        u.fwd = !u.fwd;
                    }
                }
                // (An end at the sheet's tip stays there, on the tip's own edge. The runs meet
                // there within `join` only: sought from a curve's end 4.4e-5 off the tip the
                // foot was beside it, 0.15 of the sheet along, and the cell was not closed.)
                let tips: Vec<P2> = ring
                    .iter()
                    .filter(|u| out.edges[u.curve].degenerate)
                    .flat_map(|u| [u.uv[0], u.uv[u.uv.len() - 1]])
                    .collect();
                loops.push(
                    ring.into_iter()
                        .map(|u| {
                            let at = &params[u.curve];
                            let uv: Vec<P3> = kept[u.curve]
                                .iter()
                                .map(|&i| P3::new(u.uv[i].x, u.uv[i].y, 0.0))
                                .collect();
                            let e = &out.edges[u.curve];
                            Coedge {
                                edge: u.curve,
                                fwd: u.fwd,
                                pc: Curve::Nurbs(Rc::new(if e.degenerate {
                                    NurbsCurve::interpolate(
                                        &uv,
                                        at,
                                        3.min(uv.len() - 1),
                                        None,
                                        None,
                                    )
                                } else {
                                    {
                                        let held = [uv[0], uv[uv.len() - 1]]
                                            .map(|q| tips.iter().any(|p| p.x == q.x && p.y == q.y));
                                        curve_held(&surf, &e.curve, at, uv, fit, held)
                                    }
                                })),
                            }
                        })
                        .collect(),
                );
            }
            out.faces.push(Face { surf, sense, loops });
        }
        // (`CADRS_SWEEP_DEBUG`: the cells' edges a thousand fits or more off their sheets.)
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            use rayon::prelude::*;
            let off: Vec<(usize, usize, f64, f64)> = out
                .faces
                .par_iter()
                .enumerate()
                .flat_map_iter(|(i, f)| {
                    let out = &out;
                    f.loops.iter().flatten().filter_map(move |c| {
                        let e = &out.edges[c.edge];
                        let (far, at) = (0..=256)
                            .map(|k| {
                                let w = k as f64 / 256.0;
                                let t = e.t[0] + (e.t[1] - e.t[0]) * w;
                                let q = c.pc.point(t);
                                ((f.surf.eval(q.x, q.y) - e.curve.point(t)).norm(), w)
                            })
                            .max_by(|a, z| a.0.total_cmp(&z.0))?;
                        (!e.degenerate && !(far <= 1e3 * fit)).then_some((i, c.edge, far, at))
                    })
                })
                .collect();
            eprintln!(
                "  contact set: {} edges of cells a thousand fits ({:.1e}) or more off their sheets",
                off.len(),
                1e3 * fit
            );
            let mut off = off;
            off.sort_by(|a, z| z.2.total_cmp(&a.2));
            for (i, e, far, at) in off.iter().take(24) {
                eprintln!(
                    "    cell {i} edge {e}: {far:.2e} at {at:.3} of it, {:?}",
                    match &owns[*i] {
                        Own::Edge(e) => format!("the sweep of edge {e}"),
                        Own::At(t, f) => format!("face {f} at {t}"),
                        Own::Face(face) | Own::Solved { face, .. } | Own::Chord { face, .. } => {
                            format!("face {face}'s contact")
                        }
                        Own::Tilt(tilt) => format!("face {}'s contact over a plane", tilt.face),
                    }
                );
            }
        }
        // An edge between two contacts a little apart has that for its tolerance.
        let apart = apart.into_inner().unwrap();
        for (f, own) in out.faces.iter().zip(&owns) {
            let face = match own {
                Own::Face(face) | Own::Solved { face, .. } | Own::Chord { face, .. } => face,
                Own::Tilt(tilt) => &tilt.face,
                Own::Edge(_) | Own::At(..) => continue,
            };
            if !apart.contains(face) {
                continue;
            }
            for c in f.loops.iter().flatten() {
                let e = &mut out.edges[c.edge];
                if e.degenerate {
                    continue;
                }
                let gap = params[c.edge]
                    .iter()
                    .map(|&t| {
                        let uv = c.pc.point(t);
                        (f.surf.eval(uv.x, uv.y) - e.point(t)).norm()
                    })
                    .fold(super::super::topo::pcurve_gap(e, &c.pc, &f.surf), f64::max);
                if gap > e.tol && told {
                    eprintln!(
                        "  contact set: an edge of face {face}'s contact is {gap:.2e} off it, its tolerance now"
                    );
                }
                e.tol = e.tol.max(gap);
            }
        }
        Ok(Contact::Made(out, owns))
    }
}

/// The faces `keep` of a body, as a body of their own with no shells.
pub(super) fn faces_of(b: &Body, keep: &[usize]) -> Body {
    let mut out = Body::default();
    let mut verts: std::collections::HashMap<usize, usize> = Default::default();
    let mut edges: std::collections::HashMap<usize, usize> = Default::default();
    for &fi in keep {
        let mut f = b.faces[fi].clone();
        for c in f.loops.iter_mut().flatten() {
            let next = out.edges.len();
            let at = *edges.entry(c.edge).or_insert(next);
            if at == next {
                let mut e = b.edges[c.edge].clone();
                for v in &mut e.v {
                    let n = out.verts.len();
                    let to = *verts.entry(*v).or_insert(n);
                    if to == n {
                        out.verts.push(b.verts[*v].clone());
                    }
                    *v = to;
                }
                out.edges.push(e);
            }
            c.edge = at;
        }
        out.faces.push(f);
    }
    out
}

impl Env<'_> {
    /// Points inside a face of a body, in the world.
    fn inside_face(b: &Body, fi: usize) -> Vec<P3> {
        let f = &b.faces[fi];
        let polys = super::super::classify::face_polygons_coarse(b, f, 100.0);
        super::super::boolean::interior_points_of_polys(&polys)
            .iter()
            .map(|q| f.surf.eval(q.x, q.y))
            .collect()
    }

    /// The contact set's body less what the sweep covers: each face cut where the others
    /// cross it, the pieces the body passes over dropped, the rest sewn.
    pub(crate) fn trimmed(&self, shell: &Body) -> Result<Body, String> {
        use rayon::prelude::*;
        let debug = crate::native::env_flag!("CADRS_SWEEP_DEBUG");
        let t0 = web_time::Instant::now();
        // Each face: how many of its points the sweep covers, of how many, and its box.
        let seen: Vec<(usize, usize, Bbox)> = (0..shell.faces.len())
            .into_par_iter()
            .map(|fi| {
                let pts = Self::inside_face(shell, fi);
                let mut bb = Bbox::empty();
                for c in shell.faces[fi].loops.iter().flatten() {
                    let e = &shell.edges[c.edge];
                    for k in 0..=16 {
                        bb.add(&e.curve.point(e.t[0] + (e.t[1] - e.t[0]) * k as f64 / 16.0));
                    }
                }
                for p in &pts {
                    bb.add(p);
                }
                let under = pts.iter().filter(|p| self.buried(p)).count();
                (under, pts.len(), bb.grow(0.02 * self.size))
            })
            .collect();
        let live: Vec<usize> = (0..shell.faces.len())
            .filter(|&fi| seen[fi].1 == 0 || seen[fi].0 < seen[fi].1)
            .collect();
        let only: Option<usize> = std::env::var("CADRS_SWEEP_ONLY")
            .ok()
            .and_then(|v| v.parse().ok());
        let cut: Vec<Result<Body, String>> = live
            .par_iter()
            .map(|&fi| {
                if only.is_some_and(|n| {
                    live.iter()
                        .filter(|&&g| seen[g].0 > 0)
                        .position(|&g| g == fi)
                        .is_none_or(|k| k >= n)
                }) {
                    return Ok(faces_of(shell, &[fi]));
                }
                let t1 = web_time::Instant::now();
                let others: Vec<usize> = live
                    .iter()
                    .copied()
                    .filter(|&g| g != fi && seen[g].2.overlaps(&seen[fi].2))
                    .collect();
                let own = faces_of(shell, &[fi]);
                if others.is_empty() {
                    return Ok(own);
                }
                let made = super::super::boolean::imprint(&own, &faces_of(shell, &others), None)
                    .map(|o| o.body)
                    .map_err(|e| format!("face {fi}: {e}"));
                if debug {
                    eprintln!(
                        "    face {fi} against {} others: {:?} pieces in {:.1} s",
                        others.len(),
                        made.as_ref().map(|b| b.faces.len()),
                        t1.elapsed().as_secs_f64()
                    );
                }
                made
            })
            .collect();
        let mut out = Body::default();
        let (mut pieces, mut kept, mut refused) = (0, 0, Vec::new());
        for (k, c) in cut.into_iter().enumerate() {
            let body = match c {
                Ok(body) => body,
                Err(e) => {
                    refused.push(e);
                    faces_of(shell, &[live[k]])
                }
            };
            pieces += body.faces.len();
            let keep: Vec<usize> = (0..body.faces.len())
                .filter(|&fi| {
                    let pts = Self::inside_face(&body, fi);
                    let under = pts.iter().filter(|p| self.buried(p)).count();
                    2 * under < pts.len().max(1)
                })
                .collect();
            kept += keep.len();
            out.append(&faces_of(&body, &keep));
        }
        if debug {
            eprintln!(
                "  trimming: {} of {} faces not covered whole, cut into {pieces} pieces, {kept} kept, in {:.1} s; refused: {refused:?}",
                live.len(),
                shell.faces.len(),
                t0.elapsed().as_secs_f64()
            );
        }
        if std::env::var("CADRS_SWEEP_CONTACT").as_deref() == Ok("pieces") {
            return Ok(out);
        }
        super::super::surfacing::sewn_solid(out, 8.0 * tol::REL_CONFUSION * self.size)
            .map_err(|e| format!("the sweep's faces don't close: {e}"))
    }
}
