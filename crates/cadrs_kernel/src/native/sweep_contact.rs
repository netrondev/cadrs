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
/// curve (a cubic in the surface's parameters is no cubic in space).
pub(super) fn curve_on(
    surf: &super::super::surface::Surface,
    curve: &super::super::curve::Curve,
    at: &[f64],
    uv: Vec<P3>,
    within: f64,
) -> super::super::nurbs::NurbsCurve {
    use super::super::nurbs::NurbsCurve;
    let through =
        |uv: &[P3], at: &[f64]| NurbsCurve::interpolate(uv, at, 3.min(uv.len() - 1), None, None);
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
                let (u, v) = surf.project(&p, Some((q.x, q.y)));
                more.push((k + 1, t, P3::new(u, v, 0.0), (surf.eval(u, v) - p).norm()));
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
    fn sharp(&self, edge: usize) -> bool {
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
            n(faces[0]).cross(&n(faces[1])).norm() > tol::ANGULAR_POINT
        })
    }

    /// Whether the body is hollow all along the edge (its faces meet about more than half a
    /// turn of it, at five points): where such an edge is in contact the body about it has
    /// its point within itself an instant before and an instant after, so its sweep is no
    /// part of the swept solid's boundary.
    fn hollow(&self, edge: usize) -> bool {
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
        let mut out = Vec::new();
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
                    let node = self.corner(edge, arcs[k].bound, arcs[z].bound, seed);
                    arcs[k].pts.push(node);
                    arcs[z].pts.insert(0, node);
                }
            }
            // Each lead's curve as closely as its cubic must follow it.
            for a in &mut arcs {
                let Bound::Lead(face) = a.bound else {
                    continue;
                };
                let k = faces.iter().position(|&f| f == face).unwrap_or(0);
                let span = V2::new(e.t[1] - e.t[0], 1.0);
                let g = |q: &P2| self.edge_lead(edge, k, q.x, q.y);
                let mid = |p: &P2, q: &P2| {
                    let mut m = nalgebra::center(p, q);
                    for _ in 0..4 {
                        let h = tol::DIFF_STEP;
                        let d = V2::new(
                            (g(&P2::new(m.x + h * span.x, m.y))
                                - g(&P2::new(m.x - h * span.x, m.y)))
                                / (2.0 * h),
                            (g(&P2::new(m.x, m.y + h * span.y))
                                - g(&P2::new(m.x, m.y - h * span.y)))
                                / (2.0 * h),
                        );
                        let n = d.norm_squared();
                        if n <= f64::MIN_POSITIVE {
                            break;
                        }
                        let step = -d * (g(&m) / n);
                        m = P2::new(m.x + step.x * span.x, m.y + step.y * span.y);
                    }
                    m
                };
                let at = |q: &P2| self.world(&e.curve.point(q.x), q.y);
                a.pts = refined(
                    std::mem::take(&mut a.pts),
                    &mid,
                    &at,
                    0.25 * tol::REL_CONFUSION * self.size,
                );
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

    /// Where two bounds of an edge's region meet, nearest `seed`: both leads zero, a lead
    /// zero at an end of the edge or of the motion, or a corner of the (s, t) rectangle.
    fn corner(&self, edge: usize, a: Bound, z: Bound, seed: P2) -> P2 {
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

    /// Every sharp edge's parts of the contact set ([`Env::edge_loops`]).
    pub(crate) fn edges_loops(&self) -> Vec<EdgeLoop> {
        use rayon::prelude::*;
        (0..self.b.edges.len())
            .into_par_iter()
            .flat_map_iter(|edge| self.edge_loops(edge))
            .collect()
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
                        ArcEnd::Crossing(_) => crossings += 1,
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
        let polys = &self.polys[face];
        let Some(first) = polys.iter().flatten().next() else {
            return q;
        };
        let (lo, hi) = polys
            .iter()
            .flatten()
            .fold((*first, *first), |(lo, hi), p| (lo.inf(p), hi.sup(p)));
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
        let polys = &self.polys[face];
        let surf = &self.b.faces[face].surf;
        let domain = super::super::uvdomain::FaceDomain::new(surf, polys);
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
        let onto = |mut q: P2| {
            for _ in 0..4 {
                let d = slope(&q);
                let n = d.norm_squared();
                if n <= f64::MIN_POSITIVE {
                    break;
                }
                q = moved(&q, -d * (g(&q) / n));
            }
            q
        };
        const STEP: f64 = 0.01;
        let along = |q: &P2| {
            let d = slope(q);
            V2::new(-d.y, d.x).try_normalize(f64::MIN_POSITIVE)
        };
        let Some(mut way) = along(&from) else {
            return vec![from];
        };
        // (Into the face: the way whose half step is inside it.)
        let inside = |q: &P2| domain.contains(q.x, q.y, true);
        if !inside(&moved(&from, way * (0.5 * STEP))) {
            way = -way;
            if !inside(&moved(&from, way * (0.5 * STEP))) {
                return vec![from];
            }
        }
        let mut out = vec![from];
        let mut q = from;
        for _ in 0..4000 {
            let next = onto(moved(&q, way * STEP));
            if !inside(&next) {
                break;
            }
            // (Brought back to where it was: the contact turns too sharply here to follow.)
            if ((next.x - q.x) / span.x).hypot((next.y - q.y) / span.y) < 0.25 * STEP {
                break;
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
        out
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
                    &|p, q| self.onto_contact(face, t, nalgebra::center(p, q)),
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
                        ArcEnd::Vertex(w, at) if w == v && (at - t).abs() <= 100.0 * tol::DIFF_STEP => {
                            Some(((j, e), (at - t).abs()))
                        }
                        _ => None,
                    })
                    .min_by(|a, z| a.1.total_cmp(&z.1))
                    .map(|x| x.0)
                    .or_else(|| linked(i, k)),
                ArcEnd::Crossing(p) => mine
                    .iter()
                    .flat_map(|&j| [(j, 0), (j, 1)])
                    .filter(|&(j, e)| (j, e) != (i, k) && arcs[j].edge == arcs[i].edge)
                    .find(|&(j, e)| {
                        matches!(arcs[j].ends[e], ArcEnd::Crossing(q) if (q - p).norm() <= tol::DIFF_STEP)
                    }),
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
        if loose > 0
            && std::env::var("CADRS_SWEEP_CELL")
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
pub(crate) enum Own {
    /// The cell's second parameter: this edge's sweep.
    Edge(usize),
    /// The cell's second parameter: this face's.
    Face(usize),
    /// The same for all of it: a face where the motion starts or ends.
    At(f64),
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
/// (u, v), or the place along the chord between the contact's ends with t.
#[derive(Clone, Copy, Debug)]
enum Over {
    U(bool),
    Face,
    Chord,
}

/// A face's contact between two runs of its boundary's contact curves ([`Env::chord_of`]):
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
/// must have the sheet (within the outline), may (within a margin about it) and is not asked.
struct Outline {
    lo: P2,
    span: V2,
    cells: Vec<Ask>,
}

impl Outline {
    /// How many cells a side the raster has, and how many of them the margin is wide.
    const SIDE: usize = 256;
    const MARGIN: isize = 6;

    /// None of an outline that laps over itself: the sheet is no graph over its parameters
    /// there.
    fn of(ring: &[P2], lo: P2, hi: P2) -> Option<Self> {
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
        // The margin: the cells about the outline's own.
        let m = Self::MARGIN;
        for k in 0..ring.len() {
            let (a, z) = (ring[k], ring[(k + 1) % ring.len()]);
            let steps = (2.0 * (z - a).amax()).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let q = a + (z - a) * (s as f64 / steps as f64);
                let (ci, cj) = (q.x.floor() as isize, q.y.floor() as isize);
                for j in (cj - m).max(0)..=(cj + m).min(n as isize - 1) {
                    for i in (ci - m).max(0)..=(ci + m).min(n as isize - 1) {
                        cells[j as usize * n + i as usize] = Ask::May;
                    }
                }
            }
        }
        Some(Self { lo, span, cells })
    }

    /// Without a hole's inside: the sheet may be there, and is not asked for.
    fn less(&mut self, hole: &Outline) {
        for (c, h) in self.cells.iter_mut().zip(&hole.cells) {
            if !matches!(h, Ask::No) && !matches!(c, Ask::No) {
                *c = Ask::May;
            }
        }
    }

    fn ask(&self, u: f64, v: f64) -> Ask {
        let n = Self::SIDE;
        let cell = |x: f64| ((x * n as f64).floor().max(0.0) as usize).min(n - 1);
        self.cells[cell((v - self.lo.y) / self.span.y) * n + cell((u - self.lo.x) / self.span.x)]
    }
}

/// What a fit asks of each point of its box.
type Asked<'a> = dyn Fn(f64, f64) -> Ask + Sync + 'a;

/// How many cells a side the grid of [`Env::instants_within`] has.
const INSTANTS: usize = 32;

/// How many stretches along the contact and in t [`Chord`]'s grid has.
const CHORD_GRID: (usize, usize) = (16, 16);

/// A cell's use of a shared curve: which, the way round, and the curve's points in the cell's
/// own parameters, in the curve's order.
struct Use {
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
        let near = |q: &P2| ((q.x - uv.x) / span.x).hypot((q.y - uv.y) / span.y);
        let t = seeds
            .iter()
            .min_by(|a, z| near(&a.0).total_cmp(&near(&z.0)))
            .map_or(0.5, |s| s.1);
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
        let slack = 0.01 * (t1 - t0);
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
        let slack = 0.01 * (t1 - t0);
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
        super::super::sweep_pipe::fit_patch_asked(
            &found,
            ask.map_or(&|_, _| Ask::Must, |a| a.0),
            ((lo.x, hi.x), (lo.y, hi.y)),
            (8, 8),
            fit,
        )
    }

    /// A face's contact between two runs of its boundary's contact curves, for a sheet over
    /// (how far along the contact at t, t): `None` unless the cell's boundary is two such
    /// runs, each going on in t, joined at their ends.
    fn chord_of(&self, face: usize, run: &[FaceRun]) -> Option<Chord> {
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
        // Where the ring skips a contact at the motion's start or end: the index after it.
        let mut gaps: Vec<usize> = Vec::new();
        for (ri, r) in run.iter().enumerate() {
            if r.3.is_none() {
                gaps.push(ring.len());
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
        let gaps: Vec<usize> = gaps.into_iter().map(|g| g % len).collect();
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
            self.onto_contact(face, t, a.1 + (z.1 - a.1) * w)
        };
        // The contact at t from one side to the other, with its lengths along.
        let row = |t: f64| -> Option<(Vec<P3>, Vec<f64>)> {
            let (from, to) = (at(&sides[0], t), at(&sides[1], t));
            let end = surf.eval(to.x, to.y);
            let mut line: Vec<P3> = self
                .contact_across(face, t, from)
                .iter()
                .map(|q| surf.eval(q.x, q.y))
                .collect();
            // (To its end on the other side: where it comes nearest, then that end.)
            let nearest = (0..line.len())
                .min_by(|&a, &z| (line[a] - end).norm().total_cmp(&(line[z] - end).norm()))?;
            line.truncate(nearest + 1);
            if line.len() > 1
                && (line[line.len() - 2] - end).dot(&(line[line.len() - 1] - end)) < 0.0
            {
                line.pop();
            }
            line.push(end);
            let mut len = vec![0.0];
            for w in line.windows(2) {
                len.push(len[len.len() - 1] + (w[1] - w[0]).norm());
            }
            Some((line, len))
        };
        let length = |t: f64| row(t).map_or(0.0, |r| r.1[r.1.len() - 1]);
        // (At the span's first or last instant the sides may meet: a tip, the sheet's pole.)
        let poles = span.map(|t| length(t) <= tol::REL_POINT * self.size);
        // (A tip where the contact leaves the face along an edge has its length the root of
        // the time from it, where the sides meet at an angle the time itself: only the first
        // is warped.)
        let warp = [0, 1].map(|k| {
            let d = (span[1] - span[0]) / 64.0 * if k == 0 { 1.0 } else { -1.0 };
            let (near, far) = (length(span[k] + 0.25 * d), length(span[k] + d));
            poles[k] && near > 0.0 && far < 3.0 * near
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

    /// A face's contact over (how far along it, t): [`Env::chord_of`]'s.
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
    #[allow(clippy::type_complexity)]
    pub(crate) fn contact_body(&self) -> Result<(Body, Vec<Own>), String> {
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
        let loops = self.edges_loops();
        stage("the edges' regions");
        let arcs = self.lead_arcs(&loops);
        let links = self.time_links(&arcs);
        stage("the contacts at the motion's ends");
        let fit = tol::REL_CONFUSION * self.size;
        let near = tol::REL_POINT * self.size;
        // Each vertex's instants and each edge's points at the motion's ends where the
        // cells about it change.
        let merged = |mut xs: Vec<f64>, within: f64| {
            xs.sort_by(f64::total_cmp);
            xs.dedup_by(|a, z| (*a - *z).abs() <= within);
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
        let instants: Vec<Vec<f64>> = instants
            .into_iter()
            .map(|ts| merged(ts, tol::DIFF_STEP))
            .collect();
        let stops: std::collections::HashMap<(usize, bool), Vec<f64>> = stops
            .into_iter()
            .map(|(k, ss)| {
                let e = &self.b.edges[k.0];
                (k, merged(ss, tol::DIFF_STEP * (e.t[1] - e.t[0])))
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
                        let Some(i) = arcs.iter().position(|x| x.source == (li, k)) else {
                            continue;
                        };
                        uses.push(Use {
                            curve: curve(Shared::Lead(i), &|| {
                                a.pts
                                    .iter()
                                    .map(|q| self.world(&e.curve.point(q.x), q.y))
                                    .collect()
                            }),
                            fwd: true,
                            uv: a.pts.clone(),
                        });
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
        for face in 0..self.b.faces.len() {
            let (cycles, loose) = self.face_cycles(face, &arcs, &links);
            if loose > 0 {
                refused.push(format!(
                    "face {face}{}'s contact has {loose} curves that don't close",
                    self.face_over(face)
                ));
            }
            let mut runs: Vec<Vec<FaceRun>> = Vec::new();
            for cycle in cycles {
                // Its curves with their points in the face's (u, v) and t.
                let mut run: Vec<FaceRun> = Vec::new();
                for &(i, back) in &cycle {
                    let a = &arcs[i];
                    run.push((
                        curve(Shared::Lead(i), &|| {
                            a.pts
                                .iter()
                                .map(|q| self.world(&self.b.edges[a.edge].curve.point(q.x), q.y))
                                .collect()
                        }),
                        !back,
                        a.pts
                            .iter()
                            .map(|q| (self.uv_on(face, a.edge, q.x), q.y))
                            .collect(),
                        Some((a.edge, a.pts.clone())),
                    ));
                    let far = (i, if back { 0 } else { 1 });
                    if let ArcEnd::Time(end, _) = a.ends[far.1]
                        && let Some((li, l)) = links
                            .iter()
                            .enumerate()
                            .find(|(_, l)| l.face == face && (l.from == far || l.to == Some(far)))
                    {
                        let surf = &self.b.faces[face].surf;
                        run.push((
                            curve(Shared::Link(li), &|| {
                                l.uvs
                                    .iter()
                                    .map(|q| self.world(&surf.eval(q.x, q.y), time_of(end)))
                                    .collect()
                            }),
                            l.from == far,
                            l.uvs.iter().map(|&q| (q, time_of(end))).collect(),
                            None,
                        ));
                    }
                }
                runs.push(run);
            }
            let within = self.holes_among(face, &runs);
            // (A hole the contact closes over within the tolerance is no boundary of it.)
            let shut: Vec<bool> = (0..runs.len())
                .map(|h| within[h].is_some() && self.hole_shut(face, &runs[h]))
                .collect();
            holed.0 += within.iter().flatten().count();
            holed.1 += shut.iter().filter(|s| **s).count();
            for (k, run) in runs.iter().enumerate().filter(|r| within[r.0].is_none()) {
                let holes = (0..runs.len())
                    .filter(|&h| within[h] == Some(k) && !shut[h])
                    .map(|h| runs[h].clone())
                    .collect();
                plans.push(Plan::Face(face, run.clone(), holes));
            }
        }
        stage("the faces' cycles");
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
        // (`CADRS_SWEEP_COUNT`: no further, to see what a body and motion ask for.)
        if std::env::var("CADRS_SWEEP_COUNT").is_ok() {
            return Err("counted only".into());
        }
        // (`CADRS_SWEEP_DEBUG`: what each try at a sheet cost.)
        let tries: std::sync::Mutex<Vec<(String, bool, f64)>> = Default::default();
        let keep_hollow = crate::native::env_flag!("CADRS_SWEEP_HOLLOW");
        // (`CADRS_SWEEP_FITTED=1`: an edge's sweep as a B-spline fitted before the trim, as a
        // motion without derivatives has it, to compare.)
        let fitted = crate::native::env_flag!("CADRS_SWEEP_FITTED");
        // The motion's steps, one copy for all the sheets of them.
        let kept_steps: std::sync::OnceLock<Rc<[crate::RigidStep]>> = Default::default();
        let shared = |steps: &[crate::RigidStep]| kept_steps.get_or_init(|| steps.into()).clone();
        let mut left_out = 0;
        // Each cell's sheet, all at once: the fitting is most of the work.
        // (None: a sheet left out, being within the sweep wherever it is.)
        let fitted: Vec<Result<Option<(Surface, bool, Vec<Vec<Use>>, Own, String)>, String>> = {
            use rayon::prelude::*;
            // (`CADRS_SWEEP_FIT=<n>`: only that face's sheets are fitted, to read its fits.)
            let lone: Option<usize> = std::env::var("CADRS_SWEEP_FIT")
                .ok()
                .and_then(|v| v.parse().ok());
            plans
                .into_par_iter()
                .filter(|plan| {
                    lone.is_none_or(|n| matches!(plan, Plan::Face(face, ..) if *face == n))
                })
                .map(|plan| match plan {
                    Plan::Edge(li, uses) => {
                        let l = &loops[li];
                        // (`CADRS_SWEEP_HOLLOW=1`: a hollow edge's sweep and a covered
                        // contact fitted and trimmed like any other, to compare.)
                        if !keep_hollow && self.hollow(l.edge) {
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
                            return Ok(None);
                        }
                        let pad = (hi - lo) * 0.01;
                        let seed = Maker::Edge {
                            edge: l.edge,
                            s: lo.x,
                            t: lo.y,
                        };
                        let surf = match self.motion {
                            Motion::Steps(steps) if !fitted => {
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
                            true => self.chord_of(face, &run),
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
                        ] {
                            let on = |q: &(P2, f64)| match over {
                                Over::U(true) => P2::new(q.0.x, q.1),
                                Over::U(false) => P2::new(q.0.y, q.1),
                                Over::Face | Over::Chord => q.0,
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
                            let pad = (hi - lo) * 0.01;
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
                            let cell = match alone {
                                true => {
                                    let Some(mut cell) = Outline::of(&ring, lo - pad, hi + pad)
                                    else {
                                        continue;
                                    };
                                    let holes: Option<Vec<Outline>> = hole_rings
                                        .iter()
                                        .map(|h| Outline::of(&h.1, lo - pad, hi + pad))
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
                                    self.instants_within(face, &seeds, lo - pad, hi + pad, ask);
                                seeds.extend(within);
                            }
                            let sheet = match over {
                                Over::U(by_u) => {
                                    self.sheet_asked(&makers, by_u, lo - pad, hi + pad, fit, ask)
                                }
                                Over::Face => self.sheet_by_time(
                                    face,
                                    &seeds,
                                    lo - pad,
                                    hi + pad,
                                    fit,
                                    ask.map(|a| (a, &instants[..])),
                                ),
                                Over::Chord => chord.as_ref().and_then(|c| {
                                    self.sheet_by_chord(face, c, lo - pad, hi + pad, fit)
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
                                (Over::U(by_u), Motion::Steps(steps)) if !alone && !fitted => {
                                    let chart =
                                        self.chart(face, &makers, by_u, lo - pad, hi + pad);
                                    Surface::Swept(Rc::new(super::super::sweep_sheet::Swept::face(
                                        &shared(steps),
                                        chart,
                                        fit,
                                        Some(sheet),
                                    )))
                                }
                                _ => Surface::Nurbs(Rc::new(sheet)),
                            };
                            // A contact the instants beside it cover, at every point of
                            // its boundary and at the nodes of a grid within it, is within
                            // the sweep: left out.
                            let under = |uv: P2, t: f64| {
                                let p = self.b.faces[face].surf.eval(uv.x, uv.y);
                                let rate = self.speed(t, &p).norm_squared() / self.size;
                                self.exposure(face, uv, t)
                                    .is_some_and(|x| x < -tol::REL_POINT * rate)
                            };
                            let within = |q: P2| {
                                inside(&ring, q) && !hole_rings.iter().any(|h| inside(&h.1, q))
                            };
                            const GRID: usize = 12;
                            let inner: Option<Vec<bool>> = match over {
                                Over::Chord => None,
                                _ if keep_hollow => None,
                                _ => (0..GRID * GRID)
                                    .map(|g| {
                                        let part = |i: usize| (i as f64 + 0.5) / GRID as f64;
                                        P2::new(
                                            lo.x + (hi.x - lo.x) * part(g % GRID),
                                            lo.y + (hi.y - lo.y) * part(g / GRID),
                                        )
                                    })
                                    .filter(|q| within(*q))
                                    .map(|q| match over {
                                        Over::Face => self
                                            .instant_over(face, &seeds, hi - lo, q)
                                            .map(|t| under(q, t)),
                                        _ => {
                                            let place = self.motion.place(q.y);
                                            let p = Self::seat(&place, &surf.eval(q.x, q.y));
                                            let (u, v) = self.b.faces[face].surf.project(&p, None);
                                            Some(under(P2::new(u, v), q.y))
                                        }
                                    })
                                    .collect(),
                            };
                            if inner.is_some_and(|i| i.len() >= 4 && i.iter().all(|u| *u))
                                && seeds.iter().all(|&(uv, t)| under(uv, t))
                            {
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
                        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                            eprintln!(
                                "    face {face}'s contact won't fit (a chord {}): its boundary's runs (edge, from t, to t, the least and most t, points) {:?}",
                                chord.is_some(),
                                run.iter()
                                    .map(|r| {
                                        let ts = r.2.iter().map(|q| q.1);
                                        (
                                            r.3.as_ref().map(|e| e.0),
                                            r.2[0].1,
                                            r.2[r.2.len() - 1].1,
                                            ts.clone().fold(f64::INFINITY, f64::min),
                                            ts.fold(f64::NEG_INFINITY, f64::max),
                                            r.2.len(),
                                        )
                                    })
                                    .collect::<Vec<_>>()
                            );
                        }
                        Err(format!("a contact of face {face} won't fit"))
                    }
                })
                .collect()
        };
        for f in fitted {
            match f {
                Ok(Some((surf, sense, mut rings, own, name))) => {
                    for (k, u) in rings.iter_mut().flatten().enumerate() {
                        if u.curve == TIP {
                            let p = surf.eval(u.uv[0].x, u.uv[0].y);
                            u.curve = curve(Shared::Tip(cells.len(), k), &|| vec![p, p]);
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
        stage("the sheets fitted");
        if told {
            let sharp: Vec<usize> = (0..self.b.edges.len()).filter(|&e| self.sharp(e)).collect();
            if std::env::var_os("CADRS_SWEEP_NAMES").is_some() {
                eprintln!(
                    "  contact set: the hollow edges (with their faces) {:?}",
                    sharp
                        .iter()
                        .filter(|&&e| self.hollow(e))
                        .map(|&e| (e, &self.edge_faces[e]))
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
                        if (at - start).norm() <= near {
                            break;
                        }
                        let next = (0..left.len()).find(|&k| {
                            left[k]
                                && pieces[k]
                                    .as_ref()
                                    .is_some_and(|p| (p.1 - at).norm() <= near)
                        });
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
                cells.push((
                    f.surf.transformed(&Affine { m: pl.0, t: pl.1 }),
                    f.sense,
                    rings,
                    true,
                ));
                owns.push(Own::At(t));
                names.push(format!("face {face} at {t}"));
            }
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
        let vertex = |out: &mut Body, p: P3| -> usize {
            match out.verts.iter().position(|v| (v.p - p).norm() <= near) {
                Some(i) => i,
                None => out.add_vertex(p),
            }
        };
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
            let keep = if keep.len() >= 4.min(pts.len()) {
                keep
            } else {
                (0..=last).collect()
            };
            let all = pts;
            let pts: Vec<P3> = keep.iter().map(|&i| all[i]).collect();
            let pts = &pts;
            let mut at = vec![0.0];
            for w in pts.windows(2) {
                at.push(at[at.len() - 1] + (w[1] - w[0]).norm().max(tol::TINY));
            }
            kept.push(keep);
            let v = [
                vertex(&mut out, pts[0]),
                vertex(&mut out, *pts.last().unwrap()),
            ];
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
                                    curve_on(&surf, &e.curve, at, uv, fit)
                                })),
                            }
                        })
                        .collect(),
                );
            }
            out.faces.push(Face { surf, sense, loops });
        }
        Ok((out, owns))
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
