//! Splitting a face by cut edges: a planar arrangement in the face's (u, v), traced into loops
//! with the material on the left, holes nested into the smallest loop around them.

use super::curve::Curve;
use super::math::*;
use super::surface::Surface;
use super::tol;

/// A directed piece of an edge in a face: the edge (index in the caller's pool), its direction,
/// its p-curve (parametrized by the edge's t) and the edge's parameter range.
#[derive(Debug, Clone)]
pub struct Arc {
    pub edge: usize,
    pub fwd: bool,
    pub pc: Curve,
    pub t: [f64; 2],
    /// Start and end vertices in the direction of travel.
    pub v: [usize; 2],
    pub cut: bool,
    /// A degenerate edge (a pole): one vertex, a p-curve along the pole line.
    pub deg: bool,
}

impl Arc {
    fn ts(&self) -> f64 {
        if self.fwd { self.t[0] } else { self.t[1] }
    }
    fn te(&self) -> f64 {
        if self.fwd { self.t[1] } else { self.t[0] }
    }
    pub fn uv_at(&self, s: f64) -> P2 {
        let t = self.ts() + (self.te() - self.ts()) * s;
        let p = self.pc.point(t);
        P2::new(p.x, p.y)
    }
    pub fn twin(&self) -> Arc {
        Arc {
            fwd: !self.fwd,
            v: [self.v[1], self.v[0]],
            ..self.clone()
        }
    }
}

/// The arc moved by (du, dv) in the face's (u, v) (a whole number of periods).
fn shifted(a: &Arc, du: f64, dv: f64) -> Arc {
    if du == 0.0 && dv == 0.0 {
        return a.clone();
    }
    Arc {
        pc: a.pc.transformed(&Affine::translation(V3::new(du, dv, 0.0))),
        ..a.clone()
    }
}

/// The box of arcs' p-curves in (u, v), from a few points of each.
fn uv_box(arcs: &[Arc]) -> (P2, P2) {
    let (mut lo, mut hi) = (
        P2::new(f64::INFINITY, f64::INFINITY),
        P2::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for a in arcs {
        for i in 0..=8 {
            let q = a.uv_at(i as f64 / 8.0);
            lo = P2::new(lo.x.min(q.x), lo.y.min(q.y));
            hi = P2::new(hi.x.max(q.x), hi.y.max(q.y));
        }
    }
    (lo, hi)
}

/// The face's loops and cuts in one chart of a periodic surface: a loop's p-curves may lie a
/// period away from the outer loop's (each loop is continuous on its own, the face valid), and
/// a cut's wherever its projection put it; the arrangement needs them where they meet. Inner
/// loops lying outside the outer loop's range in a periodic direction are moved into it; a cut
/// goes where its ends meet the boundary's vertices at the same (u, v), else into the range.
fn one_chart(surf: &Surface, boundary: &[Vec<Arc>], cuts: &[Arc]) -> (Vec<Vec<Arc>>, Vec<Arc>) {
    let periods = [
        surf.u_periodic().then_some(TAU),
        surf.v_periodic().then_some(TAU),
    ];
    if periods == [None, None] || boundary.is_empty() {
        return (boundary.to_vec(), cuts.to_vec());
    }
    let (lo, hi) = uv_box(&boundary[0]);
    let mid = |l: P2, h: P2| P2::new((l.x + h.x) * 0.5, (l.y + h.y) * 0.5);
    // The whole periods taking a point at `c` into the outer loop's range (none when it is in).
    let into_range = |c: P2| -> (f64, f64) {
        let m = mid(lo, hi);
        let step = |x: f64, a: f64, b: f64, mm: f64, per: Option<f64>| match per {
            Some(p) if x < a - tol::ROUNDOFF || x > b + tol::ROUNDOFF => ((mm - x) / p).round() * p,
            _ => 0.0,
        };
        (
            step(c.x, lo.x, hi.x, m.x, periods[0]),
            step(c.y, lo.y, hi.y, m.y, periods[1]),
        )
    };
    let mut loops: Vec<Vec<Arc>> = vec![boundary[0].clone()];
    for l in &boundary[1..] {
        let (a, b) = uv_box(l);
        let (du, dv) = into_range(mid(a, b));
        loops.push(l.iter().map(|x| shifted(x, du, dv)).collect());
    }
    // Where the boundary's vertices are.
    let ends: Vec<(usize, P2)> = loops
        .iter()
        .flatten()
        .flat_map(|a| [(a.v[0], a.uv_at(0.0)), (a.v[1], a.uv_at(1.0))])
        .collect();
    let tol = tol::REL_POINT * (1.0 + (hi - lo).norm());
    let meets = |v: usize, q: P2| ends.iter().any(|(w, p)| *w == v && (p - q).norm() <= tol);
    // The outer loop as a polygon, where it closes in (u, v) (a band's runs on a turn).
    let outer: Vec<P2> = loops[0]
        .iter()
        .flat_map(|a| (0..16).map(move |i| a.uv_at(i as f64 / 16.0)))
        .collect();
    let closes = loops[0]
        .first()
        .zip(loops[0].last())
        .is_some_and(|(a, z)| (a.uv_at(0.0) - z.uv_at(1.0)).norm() <= tol);
    let within_outer = |q: P2| {
        closes
            && (0..outer.len())
                .filter(|&i| {
                    let (a, b) = (outer[i], outer[(i + 1) % outer.len()]);
                    (a.y > q.y) != (b.y > q.y)
                        && q.x < a.x + (q.y - a.y) / (b.y - a.y) * (b.x - a.x)
                })
                .count()
                % 2
                == 1
    };
    let mut placed: Vec<Option<Arc>> = cuts
        .iter()
        .map(|c| {
            let (s, e) = (c.uv_at(0.0), c.uv_at(1.0));
            let mut best: Option<(usize, f64, f64)> = None;
            let ku: &[f64] = if periods[0].is_some() {
                &[0.0, -1.0, 1.0, -2.0, 2.0]
            } else {
                &[0.0]
            };
            let kv: &[f64] = if periods[1].is_some() {
                &[0.0, -1.0, 1.0, -2.0, 2.0]
            } else {
                &[0.0]
            };
            // (And the whole turns taking either end onto a boundary vertex of its own: a
            // helical strip's face runs over several turns.)
            let mut shifts: Vec<V2> = Vec::new();
            for &i in ku {
                for &j in kv {
                    shifts.push(V2::new(i * TAU, j * TAU));
                }
            }
            for (k, q) in [(c.v[0], s), (c.v[1], e)] {
                for (w, p) in &ends {
                    if *w == k {
                        let r = |x: f64, on: bool| if on { (x / TAU).round() * TAU } else { 0.0 };
                        let d = V2::new(
                            r(p.x - q.x, periods[0].is_some()),
                            r(p.y - q.y, periods[1].is_some()),
                        );
                        if !shifts.contains(&d) {
                            shifts.push(d);
                        }
                    }
                }
            }
            // Between shifts that meet as many vertices, the one keeping the cut in the outer
            // loop's range: a cut with one end on a seam's vertex meets it on either side of the
            // seam, and only one side has the face (a cylinder band's ring cut at its seam: the
            // piece from the seam a period off ran outside it, apart from its other piece).
            let m = c.uv_at(0.5);
            let inside = |d: V2| {
                let q = m + d;
                let within = |x: f64, a: f64, b: f64, on: bool| {
                    !on || (x >= a - tol::ROUNDOFF && x <= b + tol::ROUNDOFF)
                };
                within(q.x, lo.x, hi.x, periods[0].is_some())
                    && within(q.y, lo.y, hi.y, periods[1].is_some())
            };
            // (Then the one keeping it inside the outer loop itself, whose range is wider than
            // a turn where the face reaches past its seam's line beside the seam's end.)
            let mut best_in = (false, false);
            for d in shifts {
                let n = usize::from(meets(c.v[0], s + d)) + usize::from(meets(c.v[1], e + d));
                let i = (inside(d), inside(d) && within_outer(m + d));
                if best.is_none_or(|(bn, _, _)| n > bn || (n == bn && i > best_in)) {
                    best = Some((n, d.x, d.y));
                    best_in = i;
                }
            }
            match best {
                Some((n, du, dv)) if n > 0 => Some(shifted(c, du, dv)),
                _ => None,
            }
        })
        .collect();
    // A cut that meets no boundary vertex of its own (the middle of a chain of cuts, joined at
    // vertices inside the face) goes with the cuts it is joined to, onto the same turn: a
    // helical strip's chain, one end of which meets the boundary five turns from where its
    // middle was put, has to stay in one piece.
    let mut at: std::collections::HashMap<usize, P2> = std::collections::HashMap::new();
    for a in placed.iter().flatten() {
        at.entry(a.v[0]).or_insert_with(|| a.uv_at(0.0));
        at.entry(a.v[1]).or_insert_with(|| a.uv_at(1.0));
    }
    loop {
        let mut moved = false;
        for (i, c) in cuts.iter().enumerate() {
            if placed[i].is_some() {
                continue;
            }
            // Onto the turn where one of its ends meets a placed cut's end at the same vertex
            // (a pole's or an apex's vertex has no one (u, v), and joins nothing).
            let r = |x: f64, on: bool| if on { (x / TAU).round() * TAU } else { 0.0 };
            let ends = [(c.v[0], c.uv_at(0.0)), (c.v[1], c.uv_at(1.0))];
            let Some(d) = ends.iter().find_map(|(k, q)| {
                let p = at.get(k)?;
                let d = V2::new(
                    r(p.x - q.x, periods[0].is_some()),
                    r(p.y - q.y, periods[1].is_some()),
                );
                ((q + d - p).norm() <= tol).then_some(d)
            }) else {
                continue;
            };
            let a = shifted(c, d.x, d.y);
            at.entry(a.v[0]).or_insert_with(|| a.uv_at(0.0));
            at.entry(a.v[1]).or_insert_with(|| a.uv_at(1.0));
            placed[i] = Some(a);
            moved = true;
        }
        if !moved {
            break;
        }
    }
    let out_cuts = cuts
        .iter()
        .zip(placed)
        .map(|(c, a)| {
            a.unwrap_or_else(|| {
                let (du, dv) = into_range(c.uv_at(0.5));
                shifted(c, du, dv)
            })
        })
        .collect();
    (loops, out_cuts)
}

/// Whether the closed loop of `arcs` runs round `p`, all seen through `o` (`poly`: points along
/// it): by how far its curves themselves turn about `p`, each piece halved until it is short
/// beside its distance from `p`. A polygon of the loop runs inside its arcs by their chords'
/// sag (4 µm on a circle of 2 mm, of 48 sides), more than may lie between two loops.
fn loop_holds<'a>(
    p: &P2,
    arcs: impl Iterator<Item = &'a Arc>,
    poly: &[P2],
    o: &impl Fn(P2) -> P2,
) -> bool {
    // Farther outside the points' box than any of their chords is long: outside.
    let (mut lo, mut hi, mut chord) = (poly[0], poly[0], 0.0f64);
    for (i, q) in poly.iter().enumerate() {
        (lo, hi) = (lo.inf(q), hi.sup(q));
        chord = chord.max((q - poly[(i + 1) % poly.len()]).norm());
    }
    if (0..2).any(|k| p[k] < lo[k] - chord || p[k] > hi[k] + chord) {
        return false;
    }
    /// Halvings of a piece, at most: past these `p` is on the curve.
    const HALVINGS: u32 = 40;
    let turn = |a: &P2, b: &P2| {
        let (u, v) = (a - p, b - p);
        cross2(&u, &v).atan2(u.dot(&v))
    };
    let mut turned = 0.0;
    for arc in arcs {
        let at = |s: f64| o(arc.uv_at(s));
        if matches!(arc.pc, Curve::Line { .. }) {
            turned += turn(&at(0.0), &at(1.0));
            continue;
        }
        let n = 48;
        let mut pieces: Vec<(f64, P2, f64, P2, u32)> = (0..n)
            .map(|i| [i, i + 1].map(|i| i as f64 / n as f64))
            .map(|[s0, s1]| (s0, at(s0), s1, at(s1), 0))
            .collect();
        while let Some((s0, a, s1, b, halved)) = pieces.pop() {
            if halved == HALVINGS || (b - a).norm() <= seg_dist2(p, &a, &b) {
                turned += turn(&a, &b);
                continue;
            }
            let s = 0.5 * (s0 + s1);
            let m = at(s);
            pieces.push((s0, a, s, m, halved + 1));
            pieces.push((s, m, s1, b, halved + 1));
        }
    }
    turned.abs() > PI
}

pub struct SplitResult {
    /// Each face: loops of arcs, outer first.
    pub faces: Vec<Vec<Vec<Arc>>>,
}

thread_local! {
    /// Set by a caller around one call of [`split_face`] to have its walk printed.
    pub(crate) static SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether the split's walk is printed: `CADRS_SPLIT_DEBUG` for every call, [`SHOWN`] for one.
fn shown() -> bool {
    super::env_flag!("CADRS_SPLIT_DEBUG") || SHOWN.with(|s| s.get())
}

/// Splits the region bounded by `boundary` (loops of arcs, as the face has them) by `cuts`
/// (each used both ways). `flip`: the face's sense is reversed (its loops run clockwise in uv).
pub fn split_face(surf: &Surface, flip: bool, boundary: &[Vec<Arc>], cuts: &[Arc]) -> SplitResult {
    let (boundary, cuts) = one_chart(surf, boundary, cuts);
    let (boundary, cuts) = (&boundary[..], &cuts[..]);
    let (mut mu, mv) = surf.metric();
    // A cone through its apex has no radius at its frame's origin, its metric's (a millimetre's
    // thousandth, whatever the cone's size) next to nothing: measured by the widest the face
    // runs round instead, so that the ends at its apex at different turns stay apart as the
    // face's size has them.
    if let Surface::Cone { r, a, .. } = surf
        && r.abs() < 1e-3
    {
        let widest = boundary
            .iter()
            .flatten()
            .flat_map(|arc| [0.0, 0.5, 1.0].map(|t| arc.uv_at(t).y))
            .map(|v| (r + v * a.sin()).abs())
            .fold(0.0, f64::max);
        mu = mu.max(widest);
    }
    let sgn = if flip { -1.0 } else { 1.0 };
    // Oriented, scaled uv (material on the left for every loop).
    let o = |p: P2| P2::new(p.x * mu, p.y * mv * sgn);
    let mut arcs: Vec<Arc> = Vec::new();
    // Degenerate boundary arcs are split where cuts arrive on them (a cut ending at a pole).
    let cut_ends: Vec<(usize, P2)> = cuts
        .iter()
        .flat_map(|c| [(c.v[0], c.uv_at(0.0)), (c.v[1], c.uv_at(1.0))])
        .collect();
    for a in boundary.iter().flatten() {
        if !a.deg {
            arcs.push(a.clone());
            continue;
        }
        let (u0, u1) = (a.uv_at(0.0), a.uv_at(1.0));
        let span = (u1 - u0).norm();
        let mut fr: Vec<f64> = cut_ends
            .iter()
            .filter(|(v, _)| *v == a.v[0])
            .filter_map(|(_, q)| {
                if span < tol::TINY {
                    return None;
                }
                let s = (q - u0).dot(&(u1 - u0)) / (span * span);
                let off = (u0 + (u1 - u0) * s - q).norm();
                (s > tol::REL && s < 1.0 - tol::REL && off < tol::REL_POINT * (1.0 + span))
                    .then_some(s)
            })
            .collect();
        fr.sort_by(f64::total_cmp);
        fr.dedup_by(|x, y| (*x - *y).abs() < tol::ROUNDOFF);
        if fr.is_empty() {
            arcs.push(a.clone());
            continue;
        }
        let (ts, te) = if a.fwd {
            (a.t[0], a.t[1])
        } else {
            (a.t[1], a.t[0])
        };
        let mut bounds = vec![ts];
        bounds.extend(fr.iter().map(|s| ts + (te - ts) * s));
        bounds.push(te);
        for w in bounds.windows(2) {
            let (lo, hi) = if a.fwd { (w[0], w[1]) } else { (w[1], w[0]) };
            arcs.push(Arc {
                t: [lo, hi],
                ..a.clone()
            });
        }
    }
    for c in cuts {
        arcs.push(Arc {
            cut: true,
            ..c.clone()
        });
        arcs.push(Arc {
            cut: true,
            ..c.twin()
        });
    }
    // Nodes: (vertex, uv).
    let size = {
        let mut bb = Bbox::empty();
        for a in &arcs {
            let p = o(a.uv_at(0.0));
            bb.add(&P3::new(p.x, p.y, 0.0));
        }
        bb.diagonal().max(tol::ROUNDOFF)
    };
    // Arc ends within a part in 10⁷ of the face are one node.
    let ntol = (size * tol::REL_CONFUSION).max(tol::CONFUSION * tol::small(size));
    let mut nodes: Vec<(usize, P2)> = Vec::new();
    // One vertex's arcs meet in one node within a part in 10³ of the face in (u, v), their
    // p-curves ending a vertex tolerance apart (a face handed on by an earlier operation), but
    // not across a period: a vertex on a seam is twice, a period apart, and a pole's or an
    // apex's ends arcs at many u, however close in the face's metric.
    let loose = (size * 1e-3).max(ntol * 100.0);
    let (pu, pv) = (surf.u_periodic(), surf.v_periodic());
    let near = |a: &P2, b: &P2| {
        (a - b).norm() < loose
            && (!pu || (a.x - b.x).abs() < 1e-3 * mu)
            && (!pv || (a.y - b.y).abs() < 1e-3 * mv)
    };
    // The node of vertex `v` nearest `p` within the tolerance (the nearest, not the first: an
    // edge shorter than it has a node at each end, both of one vertex), else a new one.
    let node_of = |v: usize, p: P2, nodes: &mut Vec<(usize, P2)>| -> usize {
        if let Some((i, _)) = nodes
            .iter()
            .enumerate()
            .filter(|(_, (nv, _))| *nv == v)
            .map(|(i, (_, np))| (i, (np - p).norm()))
            .filter(|(_, d)| *d < ntol * 100.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
        {
            return i;
        }
        nodes.push((v, p));
        nodes.len() - 1
    };
    let mut ends: Vec<[usize; 2]> = Vec::with_capacity(arcs.len());
    for a in &arcs {
        let (p0, p1) = (o(a.uv_at(0.0)), o(a.uv_at(1.0)));
        let s = node_of(a.v[0], p0, &mut nodes);
        let mut e = node_of(a.v[1], p1, &mut nodes);
        // An edge shorter than the tolerance, both its ends one vertex but not one point (a
        // tolerant vertex's gap in an imported face, a nanometre long): two nodes, as the arcs
        // on either side of it end at one or the other; one node would make it a loop of its
        // own, which the walk round the face's loops takes in place of the way on. (An arc
        // closing on itself, its ends one point, keeps one.)
        if e == s && a.v[0] == a.v[1] && p0 != p1 && {
            // Its ends as far apart as it is long: a short straight piece, not a loop.
            let mid = o(a.uv_at(0.5));
            let gap = (p1 - p0).norm();
            gap > 0.5 * ((mid - p0).norm() + (p1 - mid).norm())
                && gap > tol::ROUNDOFF_FINE * (1.0 + size)
        } {
            nodes.push((a.v[1], p1));
            e = nodes.len() - 1;
        }
        ends.push([s, e]);
    }
    // Then nodes of one vertex `near` each other are one, unless an arc runs between them (an
    // edge shorter than the tolerance, both its ends one vertex, still has two).
    let mut root: Vec<usize> = (0..nodes.len()).collect();
    use super::math::set_of as find;
    let joined: std::collections::HashSet<(usize, usize)> = ends
        .iter()
        .map(|e| (e[0].min(e[1]), e[0].max(e[1])))
        .collect();
    let mut by_vertex: std::collections::HashMap<usize, Vec<usize>> =
        std::collections::HashMap::new();
    for (i, n) in nodes.iter().enumerate() {
        by_vertex.entry(n.0).or_default().push(i);
    }
    let mut groups: Vec<&Vec<usize>> = by_vertex.values().filter(|g| g.len() > 1).collect();
    groups.sort();
    for g in groups {
        for (k, &i) in g.iter().enumerate() {
            for &j in &g[k + 1..] {
                if near(&nodes[i].1, &nodes[j].1) && !joined.contains(&(i.min(j), i.max(j))) {
                    let (ri, rj) = (find(&mut root, i), find(&mut root, j));
                    root[rj] = ri;
                }
            }
        }
    }
    for e in &mut ends {
        *e = [find(&mut root, e[0]), find(&mut root, e[1])];
    }
    // Prune dangling cut arcs (a cut end touching nothing else) repeatedly. (By springrep's
    // rules not: a curve along which the surfaces only touch, inside the face, stays in it as a
    // slit, the edge where the solid touches itself.)
    let slits = super::tol::rules() == super::tol::KernelRules::Springrep;
    let mut alive = vec![true; arcs.len()];
    loop {
        if slits {
            break;
        }
        let mut deg = vec![0usize; nodes.len()];
        for (k, e) in ends.iter().enumerate() {
            if alive[k] {
                deg[e[0]] += 1;
                deg[e[1]] += 1;
            }
        }
        let mut changed = false;
        for k in 0..arcs.len() {
            if !alive[k] || !arcs[k].cut {
                continue;
            }
            // A cut pair contributes 2 to each end's degree; a dangling end has only those.
            let (s, e) = (ends[k][0], ends[k][1]);
            if (deg[s] <= 2 && s != e) || (deg[e] <= 2 && s != e) {
                alive[k] = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    if shown() {
        for (k, a) in arcs.iter().enumerate() {
            eprintln!(
                "arc {k}: edge {} fwd {} cut {} alive {} nodes {:?} uv {:?} -> {:?}",
                a.edge,
                a.fwd,
                a.cut,
                alive[k],
                ends[k],
                a.uv_at(0.0),
                a.uv_at(1.0)
            );
        }
    }
    // Departure direction of each arc at its start, and arrival direction at its end: towards
    // its point a set distance along it, the same for every arc at the node (a small part of the
    // shortest there), so that arcs leaving tangent to each other are told apart by how they
    // curve, not by how long they are (a cut leaving along a long boundary arc it touches).
    let length = |a: &Arc| -> f64 {
        // (A straight p-curve's is its chord's.)
        if matches!(a.pc, Curve::Line { .. }) {
            return (o(a.uv_at(1.0)) - o(a.uv_at(0.0))).norm();
        }
        (1..=16)
            .map(|i| (o(a.uv_at(i as f64 / 16.0)) - o(a.uv_at((i - 1) as f64 / 16.0))).norm())
            .sum()
    };
    let mut scale = vec![f64::INFINITY; nodes.len()];
    let lengths: Vec<f64> = arcs.iter().map(length).collect();
    // A boundary arc with no length, both its ends one node (a swept cell's side shrunk to a
    // point), is no way on: with no direction it is the sharpest turn at its node, taken
    // again from itself, and the piece through that node was lost (a torus's sweep: 16 mm²
    // of it).
    for k in 0..arcs.len() {
        if !arcs[k].cut && ends[k][0] == ends[k][1] && lengths[k] <= ntol {
            alive[k] = false;
        }
    }
    for (k, &l) in lengths.iter().enumerate() {
        if alive[k] {
            for n in ends[k] {
                scale[n] = scale[n].min(l);
            }
        }
    }
    // The scale the ties are told apart at: the shortest arc at the node but for tiny ones (under
    // a thousandth of the longest), which are taken whole (their chords). A cusp where a curve
    // meets a line tangentially, its last piece 1.7e-5 long, was measured 1e-6 along both, where
    // they part by 1e-13; the tiny piece's chord parts from the line by 1e-5 rad.
    let mut longest = vec![0.0f64; nodes.len()];
    for (k, &l) in lengths.iter().enumerate() {
        if alive[k] {
            for n in ends[k] {
                longest[n] = longest[n].max(l);
            }
        }
    }
    let mut tie_scale = vec![f64::INFINITY; nodes.len()];
    for (k, &l) in lengths.iter().enumerate() {
        if alive[k] {
            for n in ends[k] {
                // Arcs under a thousandth of the node's longest don't set its tie scale.
                if l >= 1e-3 * longest[n] {
                    tie_scale[n] = tie_scale[n].min(l);
                }
            }
        }
    }
    // The fraction along `a` from its start (its end when `back`) where it lies `d` from there:
    // the first such point, by bisection.
    let at_dist = |a: &Arc, back: bool, d: f64| -> f64 {
        let at = |m: f64| a.uv_at(if back { 1.0 - m } else { m });
        let p0 = o(at(0.0));
        let n = 64;
        let mut lo = 0.0;
        let mut hi = 1.0;
        for i in 1..=n {
            let m = i as f64 / n as f64;
            if (o(at(m)) - p0).norm() >= d {
                hi = m;
                break;
            }
            lo = m;
        }
        for _ in 0..50 {
            let m = 0.5 * (lo + hi);
            if (o(at(m)) - p0).norm() < d {
                lo = m
            } else {
                hi = m
            }
        }
        let m = 0.5 * (lo + hi);
        if back { 1.0 - m } else { m }
    };
    let dir_at_by = |a: &Arc, s: f64, node_scale: f64, frac: f64| -> V2 {
        // A straight p-curve leaves along its chord at any distance: no bisection (a few
        // hundred points an arc, the most of a boolean's split of planar faces).
        if matches!(a.pc, Curve::Line { .. }) {
            let (p, q) = (o(a.uv_at(0.0)), o(a.uv_at(1.0)));
            let d = if s < 0.5 { q - p } else { p - q };
            let l = d.norm();
            return if l > 0.0 { d / l } else { d };
        }
        let p0 = o(a.uv_at(s));
        let d = node_scale * frac;
        let s1 = if d.is_finite() && d > ntol {
            at_dist(a, s > 0.5, d)
        } else {
            // (Too short to measure along: a fixed fraction of the arc.)
            let f = 1e-4;
            if s < 0.5 { f } else { 1.0 - f }
        };
        let p1 = o(a.uv_at(s1));
        let d = p1 - p0;
        let l = d.norm();
        if l > 0.0 { d / l } else { d }
    };
    let dir_at = |a: &Arc, s: f64, node: usize, frac: f64| dir_at_by(a, s, scale[node], frac);
    // How far along an arc its first direction is taken, as a part of its node's scale.
    const FIRST_STEP: f64 = 1e-3;
    let dep: Vec<V2> = arcs
        .iter()
        .enumerate()
        .map(|(k, a)| dir_at(a, 0.0, ends[k][0], FIRST_STEP))
        .collect();
    let arr: Vec<V2> = arcs
        .iter()
        .enumerate()
        .map(|(k, a)| -dir_at(a, 1.0, ends[k][1], FIRST_STEP))
        .collect();
    // Secondary directions (further along) for ties, the way in measured as far along as the
    // ways out: compared with the way in at its first step, a way out further along turns by
    // the curve's own bend over the difference (a circle's 0.08 rad), which swamps the angle
    // two arcs tangent at the node part by (5e-6 between two circles 1e-5 apart).
    let dep2: Vec<V2> = arcs
        .iter()
        .enumerate()
        .map(|(k, a)| dir_at_by(a, 0.0, tie_scale[ends[k][0]], 0.05))
        .collect();
    let arr2: Vec<V2> = arcs
        .iter()
        .enumerate()
        .map(|(k, a)| -dir_at_by(a, 1.0, tie_scale[ends[k][1]], 0.05))
        .collect();
    let mut out_at: Vec<Vec<usize>> = vec![Vec::new(); nodes.len()];
    for k in 0..arcs.len() {
        if alive[k] {
            out_at[ends[k][0]].push(k);
        }
    }
    // Directions closer than this (radians) are told apart further along (the arcs tangent,
    // their first steps within the p-curves' own error of each other).
    const TANGENT: f64 = 1e-4;
    // At a node whose shortest arc is under a millimetre the first step is so short that the
    // p-curves' own error turns it by more than that: a tie there is as wide as that error.
    const WIDEST_TIE: f64 = 0.1;
    let tie_at = |n: usize| -> f64 {
        let step = scale[n] * FIRST_STEP;
        if step.is_finite() && step > ntol {
            (tol::CONFUSION / step).clamp(TANGENT, WIDEST_TIE)
        } else {
            TANGENT
        }
    };
    let next = |k: usize| -> Option<usize> {
        let n = ends[k][1];
        let tie = tie_at(n);
        let din = arr[k];
        // A cut lies within the face: from the boundary the way on is a cut wherever one
        // leaves, though a cut that leaves a corner beside the boundary may read as outside
        // it (a sliver's tip, the two a hundredth of a radian apart).
        let cuts_only = !arcs[k].cut
            && out_at[n].iter().filter(|&&c| !arcs[c].cut).count() == 1
            && out_at[n].iter().any(|&c| arcs[c].cut);
        let mut best: Option<(f64, f64, usize)> = None;
        for &c in &out_at[n] {
            if cuts_only && !arcs[c].cut {
                continue;
            }
            let d = dep[c];
            // Turning angle from the incoming direction, in (−π, π]; the reverse is π.
            let mut ang = cross2(&din, &d).atan2(din.dot(&d));
            let (d2, din2) = (dep2[c], arr2[k]);
            let ang2 = cross2(&din2, &d2).atan2(din2.dot(&d2));
            // Leaving back along the way in (a cut tangent to the arc it meets): the side it
            // turns to is the one further along.
            if ang.abs() > PI - TANGENT {
                ang = PI.copysign(ang2);
            }
            let is_twin = arcs[c].edge == arcs[k].edge
                && arcs[c].fwd != arcs[k].fwd
                && ends[c][1] == ends[k][0];
            if is_twin {
                ang = -10.0; // only if nothing else
            }
            let key = (ang, ang2);
            if shown() && out_at[n].len() > 1 {
                let at = arcs[k].uv_at(1.0);
                eprintln!(
                    "split: at ({:.5}, {:.5}) from arc {k} (edge {}, in {:?}): arc {c} (edge {}) dep {:?} turns {ang:.4} ({ang2:.4})",
                    at.x, at.y, arcs[k].edge, din, arcs[c].edge, d
                );
            }
            if best
                .is_none_or(|(a, b, _)| key.0 > a + tie || ((key.0 - a).abs() <= tie && key.1 > b))
            {
                best = Some((key.0, key.1, c));
            }
        }
        best.map(|(_, _, c)| c)
    };
    let mut used = vec![false; arcs.len()];
    let mut loops: Vec<Vec<usize>> = Vec::new();
    for s in 0..arcs.len() {
        if used[s] || !alive[s] {
            continue;
        }
        let mut lp = vec![s];
        used[s] = true;
        let mut cur = s;
        let mut ok = true;
        loop {
            let Some(nx) = next(cur) else {
                if shown() {
                    eprintln!(
                        "split: a loop from arc {s} stops at arc {cur} (edge {}, end node {}): nothing to go on along",
                        arcs[cur].edge, ends[cur][1]
                    );
                }
                ok = false;
                break;
            };
            if nx == s {
                break;
            }
            if used[nx] {
                if shown() {
                    eprintln!(
                        "split: a loop from arc {s} runs into arc {nx} (edge {}), used already, after {:?}",
                        arcs[nx].edge, lp
                    );
                }
                ok = false;
                break;
            }
            used[nx] = true;
            lp.push(nx);
            cur = nx;
            if lp.len() > arcs.len() {
                ok = false;
                break;
            }
        }
        if ok {
            loops.push(lp);
        }
    }
    // Areas and polygons in oriented uv.
    let poly = |lp: &[usize]| -> Vec<P2> {
        let mut pts = Vec::new();
        for &k in lp {
            let n = match arcs[k].pc {
                Curve::Line { .. } => 1,
                _ => 48,
            };
            for i in 0..n {
                pts.push(o(arcs[k].uv_at(i as f64 / n as f64)));
            }
        }
        pts
    };
    // A loop's signed area in oriented uv: its polygon's, and for a thin loop (its area under a
    // tenth of its perimeter squared) its polygon of 1024 points an arc's. The polygon of 48 points
    // an arc is off by its chords' sag (1.3e-3 on a circle of 2.4), a hundredth in area round
    // the loop, which turns the sign of a crescent 4e-4 thick between two near-tangent circles
    // (it went as a hole, and was lost).
    let loop_area = |lp: &[usize], pts: &[P2]| -> f64 {
        let a = polygon_area(pts);
        let perimeter: f64 = (0..pts.len())
            .map(|i| (pts[(i + 1) % pts.len()] - pts[i]).norm())
            .sum();
        if a.abs() >= 0.1 * perimeter * perimeter {
            return a;
        }
        let mut fine = Vec::new();
        for &k in lp {
            let n = match arcs[k].pc {
                Curve::Line { .. } => 1,
                _ => 1024,
            };
            for i in 0..n {
                fine.push(o(arcs[k].uv_at(i as f64 / n as f64)));
            }
        }
        polygon_area(&fine)
    };
    let mut outers: Vec<(Vec<usize>, Vec<P2>, f64)> = Vec::new();
    let mut holes: Vec<Vec<usize>> = Vec::new();
    for lp in loops {
        // Drop loops made only of a cut and its twin (slivers); by springrep's rules such a
        // loop is a slit in the face it lies in, a hole of no area.
        let pts = poly(&lp);
        let a = loop_area(&lp, &pts);
        if a.abs() < size * size * tol::EXACT {
            if slits && lp.iter().all(|&k| arcs[k].cut) {
                holes.push(lp);
            }
            continue;
        }
        if a > 0.0 {
            outers.push((lp, pts, a));
        } else {
            holes.push(lp);
        }
    }
    let mut faces: Vec<Vec<Vec<Arc>>> = outers
        .iter()
        .map(|(lp, _, _)| vec![lp.iter().map(|&k| arcs[k].clone()).collect()])
        .collect();
    for lp in holes {
        // The smallest loop round it, by a point of the hole itself. The hole's first arc run
        // the other way bounds the piece on its other side: that piece is in the hole.
        let a0 = &arcs[lp[0]];
        let p = o(a0.uv_at(0.5));
        let mut best: Option<(f64, usize)> = None;
        for (i, (olp, op, a)) in outers.iter().enumerate() {
            if best.is_some_and(|(ba, _)| *a >= ba)
                || olp
                    .iter()
                    .any(|&k| arcs[k].edge == a0.edge && arcs[k].fwd != a0.fwd && arcs[k].t == a0.t)
            {
                continue;
            }
            if loop_holds(&p, olp.iter().map(|&k| &arcs[k]), op, &o) {
                best = Some((*a, i));
            }
        }
        if let Some((_, i)) = best {
            faces[i].push(lp.iter().map(|&k| arcs[k].clone()).collect());
        }
    }
    if shown() {
        for (i, f) in faces.iter().enumerate() {
            eprintln!(
                "split face {i}: {:?}",
                f.iter()
                    .map(|l| l.iter().map(|a| (a.edge, a.fwd, a.cut)).collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            );
        }
    }
    SplitResult { faces }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(o: (f64, f64), d: (f64, f64)) -> Curve {
        Curve::Line {
            o: P3::new(o.0, o.1, 0.0),
            d: V3::new(d.0, d.1, 0.0),
        }
    }

    /// A cylinder band whose loop runs in u ∈ [−2π, 0], cut by a small closed curve whose
    /// p-curve lies a period over (u ≈ 1): a band with a hole and a disk (regression: the cut
    /// stayed outside the loop's chart, the band lost its hole).
    #[test]
    fn cut_in_another_chart() {
        let surf = Surface::Cylinder {
            f: Frame::from_z(P3::origin(), V3::z()),
            r: 1.0,
        };
        let arc = |edge, fwd, pc, t: [f64; 2], v: [usize; 2]| Arc {
            edge,
            fwd,
            pc,
            t,
            v,
            cut: false,
            deg: false,
        };
        let boundary = vec![vec![
            arc(0, true, line((-TAU, 0.0), (1.0, 0.0)), [0.0, TAU], [0, 0]),
            arc(1, true, line((0.0, 0.0), (0.0, 1.0)), [0.0, 1.0], [0, 2]),
            arc(2, false, line((-TAU, 1.0), (1.0, 0.0)), [0.0, TAU], [2, 2]),
            arc(1, false, line((-TAU, 0.0), (0.0, 1.0)), [0.0, 1.0], [2, 0]),
        ]];
        let circle = Curve::Circle {
            c: P3::new(1.0, 0.5, 0.0),
            x: V3::x(),
            y: V3::y(),
            r: 0.2,
        };
        let cut = Arc {
            edge: 3,
            fwd: true,
            pc: circle,
            t: [0.0, TAU],
            v: [3, 3],
            cut: true,
            deg: false,
        };
        let r = split_face(&surf, false, &boundary, &[cut]);
        let mut loops: Vec<usize> = r.faces.iter().map(|f| f.len()).collect();
        loops.sort();
        assert_eq!(loops, vec![1, 2]);
    }

    /// A cylinder face that is a helical strip over two turns (a thread's root), cut straight
    /// across its second turn by a chain of three cuts joined at two vertices inside the face,
    /// the middle one meeting no boundary vertex, all three with p-curves in the first turn's
    /// chart: the chain goes onto the second turn as one and cuts the strip in two. (The
    /// middle cut stayed on the first turn, the chain broke and the strip stayed whole: a
    /// thread tapped beside another thread boolean left an open shell.)
    #[test]
    fn chain_of_cuts_across_a_later_turn_of_a_strip() {
        // With the cylinder's seam (its parameter origin) at several angles, and at a tenth and
        // ten times the size.
        for seam_deg in [0.0f64, 90.0, 137.0, 251.0] {
            for scale in [1.0, 0.1, 10.0] {
                chain_of_cuts_on_strip(seam_deg.to_radians(), scale);
            }
        }
    }

    fn chain_of_cuts_on_strip(seam: f64, scale: f64) {
        // (u, v) as the strip lies with its seam at `seam`, v scaled.
        let line =
            |o: (f64, f64), d: (f64, f64)| line((o.0 + seam, o.1 * scale), (d.0, d.1 * scale));
        let surf = Surface::Cylinder {
            f: Frame::from_z(P3::origin(), V3::z()),
            r: scale,
        };
        let arc = |edge, cut, pc, v: [usize; 2]| Arc {
            edge,
            fwd: true,
            pc,
            t: [0.0, 1.0],
            v,
            cut,
            deg: false,
        };
        let (rise, width) = (0.1, 0.5);
        let end = 2.0 * TAU;
        // Where the chain crosses the strip: the second turn.
        let u = TAU + 1.0;
        let (bottom, top) = (rise * u, rise * u + width);
        // Counter-clockwise: the bottom edge (split at the chain's foot), the strip's far end,
        // the top edge (split at the chain's head), the near end.
        let boundary = vec![vec![
            arc(0, false, line((0.0, 0.0), (u, bottom)), [0, 4]),
            arc(
                1,
                false,
                line((u, bottom), (end - u, rise * (end - u))),
                [4, 1],
            ),
            arc(2, false, line((end, rise * end), (0.0, width)), [1, 2]),
            arc(
                3,
                false,
                line(
                    (end, rise * end + width),
                    (u - end, top - rise * end - width),
                ),
                [2, 5],
            ),
            arc(4, false, line((u, top), (-u, -rise * u)), [5, 3]),
            arc(5, false, line((0.0, width), (0.0, -width)), [3, 0]),
        ]];
        // The chain's p-curves a turn short of where it crosses.
        let x = u - TAU;
        let cuts = [
            arc(6, true, line((x, bottom), (0.0, 0.15)), [4, 6]),
            arc(7, true, line((x, bottom + 0.15), (0.0, 0.2)), [6, 7]),
            arc(
                8,
                true,
                line((x, bottom + 0.35), (0.0, width - 0.35)),
                [7, 5],
            ),
        ];
        let r = split_face(&surf, false, &boundary, &cuts);
        assert_eq!(r.faces.len(), 2);
        // Each face's loop is closed in (u, v): the chain's cuts are on one turn.
        for l in r.faces.iter().flatten() {
            for (a, b) in l.iter().zip(l.iter().cycle().skip(1)) {
                let gap = (a.uv_at(1.0) - b.uv_at(0.0)).norm();
                assert!(
                    gap < tol::ROUNDOFF,
                    "arc {} to arc {}: {gap}",
                    a.edge,
                    b.edge
                );
            }
        }
    }

    /// One vertex's p-curves ending a hair apart in (u, v) (within the vertex's tolerance, as a
    /// face handed on by an earlier operation has them, 1e-4 off on a torus): one node, and the
    /// cut still splits the face (offset_12's tube union: the face left whole, and dropped).
    #[test]
    fn vertex_pcurves_a_hair_apart() {
        let surf = Surface::Plane {
            f: Frame::from_z(P3::origin(), V3::z()),
        };
        let arc = |edge, pc, v: [usize; 2]| Arc {
            edge,
            fwd: true,
            pc,
            t: [0.0, 1.0],
            v,
            cut: false,
            deg: false,
        };
        let boundary = vec![vec![
            arc(0, line((0.0, 0.0), (5.0, 0.0)), [0, 4]),
            arc(1, line((5.0, 0.0), (5.0, 0.0)), [4, 1]),
            arc(2, line((10.0, 0.002), (0.0, 9.998)), [1, 2]),
            arc(3, line((10.0, 10.0), (-5.0, 0.0)), [2, 5]),
            arc(4, line((5.0, 10.0), (-5.0, 0.0)), [5, 3]),
            arc(5, line((0.0, 10.0), (0.0, -10.0)), [3, 0]),
        ]];
        let cut = Arc {
            edge: 6,
            fwd: true,
            pc: line((5.0, 0.0), (0.0, 10.0)),
            t: [0.0, 1.0],
            v: [4, 5],
            cut: true,
            deg: false,
        };
        let r = split_face(&surf, false, &boundary, &[cut]);
        assert_eq!(
            r.faces.len(),
            2,
            "{:?}",
            r.faces.iter().map(|f| f.len()).collect::<Vec<_>>()
        );
    }

    /// A face's sides each with an edge a few nanometres long whose ends are one vertex (a
    /// tolerant vertex's gap in an imported part: a VEX angle's scallop), cut across the middle:
    /// two faces, each with its own short edge. (The short edge's ends were one node, a loop of
    /// its own the walk took in place of the way on; the face stayed whole and was dropped.)
    #[test]
    fn edge_shorter_than_the_tolerance_one_vertex() {
        let surf = Surface::Cylinder {
            f: Frame::from_z(P3::origin(), V3::z()),
            r: 0.4,
        };
        let arc = |edge, fwd, pc, t: [f64; 2], v: [usize; 2]| Arc {
            edge,
            fwd,
            pc,
            t,
            v,
            cut: false,
            deg: false,
        };
        let gap = 2e-9;
        // Clockwise in (u, v), as a concave face's is: bottom right to left, the left side up
        // (its short piece first), the top left to right, the right side down (its short piece
        // last).
        let boundary = vec![vec![
            arc(0, false, line((0.0, 0.0), (1.0, 0.0)), [0.0, 1.0], [10, 20]),
            arc(
                1,
                false,
                line((-1.0, 0.0), (1.0, 0.0)),
                [0.0, 1.0],
                [20, 11],
            ),
            arc(2, true, line((-1.0, 0.0), (0.0, 1.0)), [0.0, gap], [11, 11]),
            arc(3, true, line((-1.0, 0.0), (0.0, 1.0)), [gap, 1.0], [11, 12]),
            arc(4, true, line((-1.0, 1.0), (1.0, 0.0)), [0.0, 1.0], [12, 21]),
            arc(5, true, line((0.0, 1.0), (1.0, 0.0)), [0.0, 1.0], [21, 13]),
            arc(6, false, line((1.0, 0.0), (0.0, 1.0)), [gap, 1.0], [13, 10]),
            arc(7, false, line((1.0, 0.0), (0.0, 1.0)), [0.0, gap], [10, 10]),
        ]];
        let cut = Arc {
            edge: 8,
            fwd: true,
            pc: line((0.0, 0.0), (0.0, 1.0)),
            t: [0.0, 1.0],
            v: [20, 21],
            cut: true,
            deg: false,
        };
        let r = split_face(&surf, true, &boundary, &[cut]);
        assert_eq!(
            r.faces.len(),
            2,
            "{:?}",
            r.faces.iter().map(|f| f.len()).collect::<Vec<_>>()
        );
    }
}
