//! Faces across the closed rings of open edges a trim leaves.
//!
//! Where two sheets cross nearer the edge of one than the sheets' fit, the crossing is not
//! found: the pieces about it are told right and stop at the edges about it, which then have
//! one face each. Those edges are the boundary of the kept pieces, so they run in closed
//! rings, and one face with a ring's edges the other way round closes it
//! (`lean/Sweep/Ring.lean`, `closed_across`).
//!
//! Such a face is taken only where it is the sweep's boundary within the vertices' tolerance:
//! the ring's edges lie on its surface to that, and a point that far out of it is in the body
//! at no instant and one as far into it is in the body at one, so that the boundary passes
//! between the two (`swept_frontier_near`). That is asked at points all over it, between every
//! two of its outline's; from one to the next it is not proved. A ring about a piece truly
//! missing fails it and stays open.
//!
//! A ring whose two sides lie on one another all along has nothing between them: they are one
//! run of edges, made twice ([`zip_rings`]).

use super::super::curve::Curve;
use super::super::nurbs::{NurbsCurve, NurbsSurface, hom};
use super::super::surface::Surface;
use super::super::topo::{Body, Coedge, Face};
use super::*;
use std::collections::HashMap;
use std::sync::Arc;

/// How many pieces each edge of a ring is looked at in.
const PARTS: usize = 16;

/// An edge of a ring: the edge and whether the ring runs along it, the other way from the
/// face it has.
type Side = (usize, bool);

/// The rings of edges whose faces run along them more one way than the other, each the other
/// way round: none that passes a vertex twice.
fn rings(b: &Body) -> Vec<Vec<Side>> {
    let mut ways = vec![0i32; b.edges.len()];
    for c in b.faces.iter().flat_map(|f| f.loops.iter().flatten()) {
        ways[c.edge] += if c.fwd { 1 } else { -1 };
    }
    let mut from: HashMap<usize, Vec<Side>> = HashMap::new();
    for (e, &way) in ways.iter().enumerate().rev() {
        if way.abs() == 1 && !b.edges[e].degenerate {
            let fwd = way < 0;
            from.entry(b.edges[e].v[usize::from(!fwd)])
                .or_default()
                .push((e, fwd));
        }
    }
    let mut starts: Vec<usize> = from.keys().copied().collect();
    starts.sort_unstable();
    let mut out = Vec::new();
    for start in starts {
        // The way walked so far: each side with the vertex it starts at.
        let mut walk: Vec<(usize, Side)> = Vec::new();
        let mut at = start;
        while let Some(side) = from.get_mut(&at).and_then(Vec::pop) {
            walk.push((at, side));
            at = b.edges[side.0].v[usize::from(side.1)];
            if let Some(k) = walk.iter().position(|w| w.0 == at) {
                out.push(walk.drain(k..).map(|w| w.1).collect());
            }
        }
    }
    out
}

/// Each side of a ring's points, in the order it is run and at their parameters.
fn drawn(b: &Body, ring: &[Side]) -> Vec<Vec<(f64, P3)>> {
    ring.iter()
        .map(|&(e, fwd)| {
            let e = &b.edges[e];
            let (a, z) = if fwd {
                (e.t[0], e.t[1])
            } else {
                (e.t[1], e.t[0])
            };
            (0..=PARTS)
                .map(|k| a + (z - a) * k as f64 / PARTS as f64)
                .map(|t| (t, e.curve.point(t)))
                .collect()
        })
        .collect()
}

/// The plane of the ring's own area, its x axis the way the ring is longest.
fn plane(points: &[P3]) -> Option<Surface> {
    let from = points[0];
    let area = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(p, q)| (p - from).cross(&(q - from)))
        .sum::<V3>();
    let far = |p: &P3| {
        points
            .iter()
            .copied()
            .max_by(|a, z| (a - p).norm().total_cmp(&(z - p).norm()))
    };
    let a = far(&from)?;
    let long = far(&a)? - a;
    let z = area.try_normalize(0.0)?;
    let mid = points.iter().map(|p| p.coords).sum::<V3>() / points.len() as f64;
    Some(Surface::Plane {
        f: Frame::from_xz(P3::from(mid), long, z),
    })
}

/// The longest side of the ring drawn out the way the ring is off it: a face long beside its
/// width turns along it by what a plane does not follow.
fn drawn_out(sides: &[Vec<(f64, P3)>]) -> Option<Surface> {
    let long = |s: &[(f64, P3)]| -> f64 { s.windows(2).map(|w| (w[1].1 - w[0].1).norm()).sum() };
    let spine = sides
        .iter()
        .max_by(|a, z| long(a).total_cmp(&long(z)))?
        .iter()
        .map(|s| s.1)
        .collect::<Vec<_>>();
    let mut at = vec![0.0];
    for w in spine.windows(2) {
        at.push(at[at.len() - 1] + (w[1] - w[0]).norm());
    }
    let whole = at[at.len() - 1];
    let curve = NurbsCurve::interpolate(&spine, &at, 3.min(spine.len() - 1), None, None);
    // The ring's point farthest off the side, square to it there.
    let along = Curve::Nurbs(Arc::new(curve));
    let off = sides
        .iter()
        .flatten()
        .map(|(_, p)| {
            let (on, way) = along.d1(along.closest(p, 0.0, whole));
            let way = way.try_normalize(tol::TINY).unwrap_or(V3::zeros());
            let off = p - on;
            off - way * off.dot(&way)
        })
        .max_by(|a, z| a.norm().total_cmp(&z.norm()))?;
    let (wide, way) = (off.norm(), off.try_normalize(0.0)?);
    // (On past its ends and to both sides by more than the ring is wide.)
    let past = 4.0 * wide;
    let ends = [along.d1(0.0), along.d1(whole)];
    let unit = |v: V3| v.try_normalize(tol::TINY).unwrap_or(V3::zeros());
    let mut points = vec![ends[0].0 - unit(ends[0].1) * past];
    points.extend(&spine);
    points.push(ends[1].0 + unit(ends[1].1) * past);
    let mut ts = vec![-past];
    ts.extend(&at);
    ts.push(whole + past);
    let c = NurbsCurve::interpolate(&points, &ts, 3, None, None);
    let cps = c
        .cps
        .iter()
        .map(|h| {
            let p = super::super::nurbs::dehom(h);
            vec![hom(&(p - way * past), 1.0), hom(&(p + way * past), 1.0)]
        })
        .collect();
    Some(Surface::Nurbs(Arc::new(NurbsSurface {
        du: c.degree,
        dv: 1,
        ku: c.knots,
        kv: vec![-past, -past, past, past],
        cps,
        screw: None,
    })))
}

/// Points all over a ring's face: across it at the middle of every stretch of u between two of
/// its outline's points.
fn all_over(outline: &[P2]) -> Vec<P2> {
    let mut us: Vec<f64> = outline.iter().map(|q| q.x).collect();
    us.sort_by(f64::total_cmp);
    let mut out = Vec::new();
    for w in us.windows(2).filter(|w| w[1] > w[0]) {
        let u = 0.5 * (w[0] + w[1]);
        let mut vs: Vec<f64> = outline
            .iter()
            .zip(outline.iter().cycle().skip(1))
            .filter(|(p, q)| (p.x > u) != (q.x > u))
            .map(|(p, q)| p.y + (q.y - p.y) * (u - p.x) / (q.x - p.x))
            .collect();
        vs.sort_by(f64::total_cmp);
        for v in vs.chunks_exact(2) {
            out.extend([0.1, 0.5, 0.9].map(|s| P2::new(u, v[0] + (v[1] - v[0]) * s)));
        }
    }
    out
}

/// Two pieces of an outline that cross one another, by their first points' places.
fn crosses_itself(outline: &[P2]) -> Option<(usize, usize)> {
    let n = outline.len();
    let side = |a: &P2, b: &P2, c: &P2| (b - a).perp(&(c - a));
    (0..n).find_map(|i| {
        let mut others = (i + 2..n).filter(|j| (j + 1) % n != i);
        let j = others.find(|&j| {
            let (a, b, c, d) = (
                &outline[i],
                &outline[(i + 1) % n],
                &outline[j],
                &outline[(j + 1) % n],
            );
            side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
        });
        j.map(|j| (i, j))
    })
}

/// Splits each ring of open edges that crosses itself where it does: the two edges that cross
/// get vertices they share at the ends of the stretch they lie within half of `near` of one
/// another about the crossing, and the one ring is one on either side of that stretch and one
/// that lies on itself between, for [`zip_rings`]. No edge moves, and an edge in parts between
/// the same faces bounds what it did whole (`lean/Sweep/Ring.lean`, `closed_split`). (Rings
/// that lie on themselves all along are left whole.)
pub(super) fn uncross_rings(b: &mut Body, near: f64) {
    use super::super::surfacing::split_edge_at;
    let mut split = 0;
    // (One crossing a ring each time round.)
    for _ in 0..PARTS {
        let mut found: Vec<(usize, usize, Vec<Meeting>)> = Vec::new();
        for ring in &rings(b) {
            if folded(b, ring, near).is_some() {
                continue;
            }
            let Some((e, o, ends)) = crossing(b, ring, near) else {
                continue;
            };
            let taken = |x: usize| found.iter().any(|f| f.0 == x || f.1 == x);
            if !taken(e) && !taken(o) {
                found.push((e, o, ends));
            }
        }
        if found.is_empty() {
            break;
        }
        for (e, o, ends) in found {
            let tol = b.edges[e].tol.max(b.edges[o].tol);
            // (The parts an edge is in so far, each by its number.)
            let mut parts = [vec![e], vec![o]];
            for m in ends {
                let v = m.at.unwrap_or_else(|| {
                    let mid = nalgebra::center(
                        &b.edges[e].curve.point(m.t[0]),
                        &b.edges[o].curve.point(m.t[1]),
                    );
                    b.add_vertex(mid)
                });
                for k in 0..2 {
                    let of =
                        |b: &Body, x: usize| b.edges[x].t[0] < m.t[k] && m.t[k] < b.edges[x].t[1];
                    let off = (b.edges[parts[k][0]].curve.point(m.t[k]) - b.verts[v].p).norm();
                    b.verts[v].tol = b.verts[v].tol.max(tol).max(off);
                    if let Some(x) = parts[k].iter().copied().find(|&x| of(b, x)) {
                        split_edge_at(b, x, m.t[k], v);
                        parts[k].push(b.edges.len() - 1);
                    }
                }
            }
            split += 1;
        }
    }
    if split > 0 && crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
        eprintln!("  rings: {split} split where they cross themselves");
    }
}

/// An end of the stretch two edges run together: their parameters there, and the vertex of
/// one of them it is at, if it is.
struct Meeting {
    t: [f64; 2],
    at: Option<usize>,
}

/// Where two edges of a ring cross, seen on a surface the ring lies within `near` of: the two
/// edges and the ends of the stretch about the crossing they lie together along, less an end
/// that is a vertex of both.
fn crossing(b: &Body, ring: &[Side], near: f64) -> Option<(usize, usize, Vec<Meeting>)> {
    let sides = drawn(b, ring);
    let points: Vec<P3> = sides
        .iter()
        .flat_map(|s| s[..PARTS].iter().map(|q| q.1))
        .collect();
    let seen = |surf: Surface| -> Option<(usize, usize)> {
        let mut hint = None;
        let mut outline = Vec::with_capacity(points.len());
        for p in &points {
            let (u, v) = surf.project(p, hint);
            hint = Some((u, v));
            let off = (surf.eval(u, v) - p).norm();
            if off.is_nan() || off > near {
                return None;
            }
            outline.push(P2::new(u, v));
        }
        crosses_itself(&outline)
    };
    let (i, j) = [plane(&points), drawn_out(&sides)]
        .into_iter()
        .flatten()
        .find_map(seen)?;
    let (e, o) = (ring[i / PARTS].0, ring[j / PARTS].0);
    if e == o {
        return None;
    }
    let (first, second) = (&b.edges[e], &b.edges[o]);
    let across = |t: f64| {
        let p = first.curve.point(t);
        let s = second.curve.closest(&p, second.t[0], second.t[1]);
        (s, (second.curve.point(s) - p).norm())
    };
    // (From the pieces that cross, each edge's point nearest the other's in turn.)
    let mut t = sides[i / PARTS][i % PARTS].0;
    for _ in 0..4 * PARTS {
        let p = second.curve.point(across(t).0);
        t = first.curve.closest(&p, first.t[0], first.t[1]);
    }
    let together = 0.5 * near;
    if across(t).1 > together {
        return None;
    }
    let mut ends = Vec::new();
    for k in 0..2 {
        // The first place from the crossing to the edge's end they are apart, or that end.
        let end = first.t[k];
        let at = |w: f64| t + (end - t) * w;
        let n = PARTS * PARTS;
        let apart = (1..=n).find(|&m| across(at(m as f64 / n as f64)).1 > together);
        let w = match apart {
            None => 1.0,
            Some(m) => {
                let (mut lo, mut hi) = ((m - 1) as f64 / n as f64, m as f64 / n as f64);
                for _ in 0..PARTS {
                    let mid = 0.5 * (lo + hi);
                    if across(at(mid)).1 > together {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                lo
            }
        };
        let (s, _) = across(at(w));
        let p = first.curve.point(at(w));
        // (A vertex of either within `near` of that place is the end.)
        let close = |v: usize| (b.verts[v].p - p).norm() <= near;
        let mine = close(first.v[k]).then_some(first.v[k]);
        let theirs = second.v.into_iter().find(|&v| close(v));
        match (mine, theirs) {
            (Some(a), Some(z)) if a == z => {}
            (Some(_), Some(_)) => return None,
            (Some(a), None) => ends.push(Meeting {
                t: [end, s],
                at: Some(a),
            }),
            (None, Some(z)) => {
                let m = usize::from(second.v[1] == z);
                ends.push(Meeting {
                    t: [at(w), second.t[m]],
                    at: Some(z),
                });
            }
            (None, None) => ends.push(Meeting {
                t: [at(w), s],
                at: None,
            }),
        }
    }
    (!ends.is_empty()).then_some((e, o, ends))
}

/// Joins the two sides of each ring of open edges that lies within `near` of itself all along,
/// from one of its vertices to another: each side's vertices split the other, and what is
/// then between the same two is one edge. What the two had open is open no more
/// (`lean/Sweep/Fold.lean`, `shared_gone`), and nothing moves by more than `near`.
pub(super) fn zip_rings(b: &mut Body, near: f64) {
    let found: Vec<(Vec<Side>, (usize, usize))> = rings(b)
        .into_iter()
        .filter_map(|ring| folded(b, &ring, near).map(|at| (ring, at)))
        .collect();
    zip(b, &found, near);
}

/// Joins the two sides of each of `found`, a ring and the two of its vertices its sides run
/// between: the second side's edges become the first's.
fn zip(b: &mut Body, found: &[(Vec<Side>, (usize, usize))], near: f64) {
    use super::super::surfacing::split_edge_at;
    let mut zipped = 0;
    for (ring, (i, j)) in found {
        let (i, j) = (*i, *j);
        let first: Vec<Side> = ring[i..j].to_vec();
        let second: Vec<Side> = [&ring[j..], &ring[..i]].concat();
        // Each side as edges from the ring's one end to the other, split where the other side
        // has a vertex.
        let inner = |b: &Body, side: &[Side]| -> Vec<usize> {
            side.iter()
                .skip(1)
                .map(|&(e, fwd)| b.edges[e].v[usize::from(!fwd)])
                .collect()
        };
        let mut sides = [
            first.iter().map(|s| s.0).collect::<Vec<_>>(),
            second.iter().map(|s| s.0).collect::<Vec<_>>(),
        ];
        let corners = [inner(b, &first), inner(b, &second)];
        let mut merged: Vec<(usize, usize)> = Vec::new();
        for k in 0..2 {
            for &v in &corners[k] {
                if merged.iter().any(|m| m.0 == v || m.1 == v) {
                    continue;
                }
                let p = b.verts[v].p;
                let beside = corners[1 - k]
                    .iter()
                    .copied()
                    .filter(|w| !merged.iter().any(|m| m.0 == *w || m.1 == *w))
                    .map(|w| (w, (b.verts[w].p - p).norm()))
                    .filter(|w| w.1 <= near)
                    .min_by(|a, z| a.1.total_cmp(&z.1));
                if let Some((w, _)) = beside {
                    merged.push((v, w));
                    continue;
                }
                let on = sides[1 - k]
                    .iter()
                    .map(|&e| {
                        let ed = &b.edges[e];
                        let t = ed.curve.closest(&p, ed.t[0], ed.t[1]);
                        (e, t, (ed.curve.point(t) - p).norm())
                    })
                    .min_by(|a, z| a.2.total_cmp(&z.2));
                let Some((e, t, far)) = on else { continue };
                if t <= b.edges[e].t[0] || t >= b.edges[e].t[1] {
                    continue;
                }
                split_edge_at(b, e, t, v);
                sides[1 - k].push(b.edges.len() - 1);
                b.verts[v].tol = b.verts[v].tol.max(far);
            }
        }
        for &(v, w) in &merged {
            let far = (b.verts[v].p - b.verts[w].p).norm();
            b.verts[v].tol = b.verts[v].tol.max(far + b.verts[w].tol);
            for e in &mut b.edges {
                for x in &mut e.v {
                    if *x == w {
                        *x = v;
                    }
                }
            }
        }
        for &e in &sides[1] {
            let v = b.edges[e].v;
            let twin = sides[0].iter().copied().find(|&o| {
                let w = b.edges[o].v;
                w == v || w == [v[1], v[0]]
            });
            if let Some(o) = twin {
                one_edge(b, e, o, near);
                zipped += 1;
            }
        }
    }
    if crate::native::env_flag!("CADRS_SWEEP_DEBUG") && !found.is_empty() {
        eprintln!("  rings: {zipped} edges joined with the one they lie on");
    }
}

/// Where a ring turns back on itself: its two vertices (as places in it) between which its
/// two sides lie within `near` of one another all along, the nearest such.
fn folded(b: &Body, ring: &[Side], near: f64) -> Option<(usize, usize)> {
    let n = ring.len();
    let on = |p: &P3, side: &[Side]| {
        side.iter()
            .map(|&(e, _)| {
                let e = &b.edges[e];
                (e.curve.point(e.curve.closest(p, e.t[0], e.t[1])) - p).norm()
            })
            .fold(f64::INFINITY, f64::min)
    };
    let drawn = drawn(b, ring);
    let off = |i: usize, j: usize| {
        let (first, second): (Vec<usize>, Vec<usize>) = (0..n).partition(|k| (i..j).contains(k));
        let at = |ks: &[usize]| ks.iter().map(|&k| ring[k]).collect::<Vec<_>>();
        let far = |ks: &[usize], to: &[Side]| {
            ks.iter()
                .flat_map(|&k| &drawn[k])
                .map(|(_, p)| on(p, to))
                .fold(0.0, f64::max)
        };
        far(&first, &at(&second)).max(far(&second, &at(&first)))
    };
    (0..n)
        .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
        .map(|(i, j)| (i, j, off(i, j)))
        .filter(|x| x.2 <= near)
        .min_by(|a, z| a.2.total_cmp(&z.2))
        .map(|x| (x.0, x.1))
}

/// Edge `o` in the place of `e` in every face, the two between the same vertices.
fn one_edge(b: &mut Body, e: usize, o: usize, near: f64) {
    let turned = b.edges[e].v != b.edges[o].v || {
        // (Both ends one vertex: by which way they run.)
        let (a, z) = (&b.edges[e], &b.edges[o]);
        let way = |x: &super::super::topo::Edge| {
            x.curve.point(x.t[0] + 0.25 * (x.t[1] - x.t[0]))
                - x.curve.point(x.t[0] + 0.75 * (x.t[1] - x.t[0]))
        };
        a.v[0] == a.v[1] && way(a).dot(&way(z)) < 0.0
    };
    let (was, is) = (b.edges[e].clone(), b.edges[o].clone());
    for f in &mut b.faces {
        for c in f.loops.iter_mut().flatten().filter(|c| c.edge == e) {
            let ts: Vec<f64> = (0..=PARTS)
                .map(|k| is.t[0] + (is.t[1] - is.t[0]) * k as f64 / PARTS as f64)
                .collect();
            let uv: Vec<P3> = ts
                .iter()
                .enumerate()
                .map(|(k, &t)| {
                    // (Its ends are the old ones', where the curves beside it end.)
                    let s = match k {
                        0 => was.t[usize::from(turned)],
                        PARTS => was.t[usize::from(!turned)],
                        _ => was.curve.closest(&is.curve.point(t), was.t[0], was.t[1]),
                    };
                    let q = c.pc.point(s);
                    P3::new(q.x, q.y, 0.0)
                })
                .collect();
            let pc = contact::curve_on(&f.surf, &is.curve, &ts, uv, 0.25 * near, true);
            *c = Coedge {
                edge: o,
                fwd: c.fwd != turned,
                pc: Curve::Nurbs(Arc::new(pc)),
            };
        }
    }
}

impl Env<'_> {
    /// A face for each ring of open edges that one is shown to close within `near` of the
    /// sweep's boundary; each with a face of `b` beside it.
    pub(super) fn across_rings(&self, b: &Body, near: f64) -> Vec<(Face, usize)> {
        use rayon::prelude::*;
        let debug = crate::native::env_flag!("CADRS_SWEEP_DEBUG");
        let rings = rings(b);
        if debug {
            // (Open edges that no ring runs through: a walk along them does not come back to
            // where it began, one of their faces running its edge the wrong way.)
            let mut uses = vec![0usize; b.edges.len()];
            for c in b.faces.iter().flat_map(|f| f.loops.iter().flatten()) {
                uses[c.edge] += 1;
            }
            let rung: std::collections::HashSet<usize> =
                rings.iter().flatten().map(|s| s.0).collect();
            let loose: Vec<usize> = (0..uses.len())
                .filter(|&e| !matches!(uses[e], 0 | 2) && !b.edges[e].degenerate)
                .filter(|e| !rung.contains(e))
                .collect();
            if !loose.is_empty() {
                eprintln!(
                    "  rings: {} open edges are in no ring, the first {:?}",
                    loose.len(),
                    &loose[..loose.len().min(12)]
                );
            }
        }
        let made: Vec<Result<(Face, usize), String>> = rings
            .par_iter()
            .map(|ring| self.across(b, ring, near))
            .collect();
        if debug {
            eprintln!(
                "  rings: {} of open edges, {} closed by a face within {near:.2e} of the sweep's boundary",
                rings.len(),
                made.iter().filter(|m| m.is_ok()).count()
            );
            for (ring, why) in rings.iter().zip(&made) {
                if let Err(why) = why {
                    let sides = drawn(b, ring);
                    let long: f64 = sides
                        .iter()
                        .flat_map(|s| s.windows(2))
                        .map(|w| (w[1].1 - w[0].1).norm())
                        .sum();
                    let p = sides[0][0].1;
                    eprintln!(
                        "    ring of {} edges, {long:.4} round, at [{:.4}, {:.4}, {:.4}]: {why}; edges {:?}",
                        ring.len(),
                        p.x,
                        p.y,
                        p.z,
                        ring.iter().map(|s| s.0).collect::<Vec<_>>()
                    );
                }
            }
        }
        made.into_iter().flatten().collect()
    }

    /// Closes the rings left about a stretch two sheets lie on one another: run the other way
    /// round, such a ring has the sweep's boundary within `near` of it all over as a hole's
    /// has, and that twice. One sheet ends there where the other does, along the edges of the
    /// one side, where those lie within `near` of the sheets of the other
    /// (`lean/Sweep/Fold.lean`, `shared_gone`).
    pub(super) fn zip_overlaps(&self, b: &mut Body, near: f64) {
        let debug = crate::native::env_flag!("CADRS_SWEEP_DEBUG");
        let mut found = Vec::new();
        for ring in rings(b) {
            let sides = drawn(b, &ring);
            let points: Vec<P3> = sides
                .iter()
                .flat_map(|s| s[..PARTS].iter().map(|q| q.1))
                .collect();
            let twice: Vec<Result<Face, String>> = [plane(&points), drawn_out(&sides)]
                .into_iter()
                .flatten()
                .map(|surf| self.ring_face(b, &ring, &sides, surf, near, true))
                .collect();
            if twice.iter().all(Result::is_err) {
                if debug {
                    let why: Vec<String> = twice.into_iter().filter_map(Result::err).collect();
                    eprintln!(
                        "    ring of {} edges is no overlap: {}",
                        ring.len(),
                        why.join("; ")
                    );
                }
                continue;
            }
            // How far the points of one side are off the sheets that end along the other.
            let n = ring.len();
            let off = |from: &[usize], to: &[usize]| {
                let sheets: Vec<&Face> = b
                    .faces
                    .iter()
                    .filter(|f| {
                        let mut cs = f.loops.iter().flatten();
                        cs.any(|c| to.iter().any(|&k| ring[k].0 == c.edge))
                    })
                    .collect();
                from.iter()
                    .flat_map(|&k| &sides[k])
                    .map(|(_, p)| {
                        sheets
                            .iter()
                            .map(|f| {
                                let (u, v) = f.surf.project(p, None);
                                (f.surf.eval(u, v) - p).norm()
                            })
                            .fold(0.0, f64::max)
                    })
                    .fold(0.0, f64::max)
            };
            let best = (0..n)
                .flat_map(|i| (i + 1..n).map(move |j| (i, j)))
                .map(|(i, j)| {
                    let (first, second): (Vec<usize>, Vec<usize>) =
                        (0..n).partition(|k| (i..j).contains(k));
                    ((i, j), off(&first, &second))
                })
                .min_by(|a, z| a.1.total_cmp(&z.1));
            if let Some((at, off)) = best {
                if debug {
                    eprintln!(
                        "    ring of {} edges is an overlap, one side {off:.2e} off the sheets of the other",
                        ring.len()
                    );
                }
                if off <= near {
                    found.push((ring, at));
                }
            }
        }
        zip(b, &found, near);
    }

    /// The face across one ring, or why there is none.
    fn across(&self, b: &Body, ring: &[Side], near: f64) -> Result<(Face, usize), String> {
        let sides = drawn(b, ring);
        let points: Vec<P3> = sides
            .iter()
            .flat_map(|s| s[..PARTS].iter().map(|q| q.1))
            .collect();
        let mut why = Vec::new();
        // (Where the sweep's boundary bulges from the ring's own plane by a little more than
        // `near`, the last instants before the motion's end having reached past a step of the
        // body: a plane half that off the ring lies within `near` of both, by the same test.)
        let flat = plane(&points);
        let moved = |by: f64| {
            let surf = flat.as_ref()?;
            let (u, v) = surf.project(&points[0], None);
            Some(surf.transformed(&Affine {
                m: nalgebra::Matrix3::identity(),
                t: surf.normal(u, v) * by,
            }))
        };
        let candidates = [
            ("a plane", flat.clone()),
            ("drawn out", drawn_out(&sides)),
            ("a plane half as far off", moved(0.5 * near)),
            ("a plane half as far off the other way", moved(-0.5 * near)),
        ];
        for (name, surf) in candidates {
            let made = surf
                .ok_or_else(|| "none".to_string())
                .and_then(|surf| self.ring_face(b, ring, &sides, surf, near, false));
            match made {
                Ok(face) => {
                    let beside = b
                        .faces
                        .iter()
                        .position(|f| f.loops.iter().flatten().any(|c| c.edge == ring[0].0))
                        .ok_or("no face beside it")?;
                    return Ok((face, beside));
                }
                Err(e) => why.push(format!("{name}: {e}")),
            }
        }
        Err(why.join("; "))
    }

    /// The ring's face on `surf`, where it is shown to be one; or, with `turned`, where its
    /// other side is shown to face out of the sweep.
    fn ring_face(
        &self,
        b: &Body,
        ring: &[Side],
        sides: &[Vec<(f64, P3)>],
        surf: Surface,
        near: f64,
        turned: bool,
    ) -> Result<Face, String> {
        let mut off = 0.0f64;
        let on: Vec<Vec<P2>> = sides
            .iter()
            .map(|s| {
                let mut hint = None;
                s.iter()
                    .map(|(_, p)| {
                        let (u, v) = surf.project(p, hint);
                        hint = Some((u, v));
                        off = off.max((surf.eval(u, v) - p).norm());
                        P2::new(u, v)
                    })
                    .collect()
            })
            .collect();
        if off.is_nan() || off > near {
            return Err(format!("the ring is {off:.2e} off it"));
        }
        let outline: Vec<P2> = on.iter().flat_map(|s| s[..PARTS].iter().copied()).collect();
        if let Some((i, j)) = crosses_itself(&outline) {
            let at = |k: usize| (k / PARTS, (k % PARTS) as f64 / PARTS as f64);
            return Err(format!(
                "the ring crosses itself ({off:.2e} off it), its sides at {:?} and {:?} along",
                at(i),
                at(j)
            ));
        }
        let area: f64 = outline
            .iter()
            .zip(outline.iter().cycle().skip(1))
            .map(|(p, q)| p.coords.perp(&q.coords))
            .sum();
        // (A face lies to the left of its outline, seen from outside.)
        let sense = area > 0.0;
        let seen = all_over(&outline);
        if seen.is_empty() {
            return Err("no point within the ring".into());
        }
        // The outward normals of the faces about it, at their edges' middles, and all of them
        // as one.
        let mut about: Vec<V3> = Vec::new();
        for f in &b.faces {
            for c in f.loops.iter().flatten() {
                if ring.iter().any(|s| s.0 == c.edge) {
                    let t = b.edges[c.edge].t;
                    let q = c.pc.point(0.5 * (t[0] + t[1]));
                    about.push(f.surf.normal(q.x, q.y) * if f.sense { 1.0 } else { -1.0 });
                }
            }
        }
        about.push(about.iter().sum());
        for q in &seen {
            let out = surf.normal(q.x, q.y) * if sense != turned { near } else { -near };
            let p = surf.eval(q.x, q.y);
            // (Straight in or out beside a corner of the ring runs along just under the face
            // next to it, 3e-6 mm deep on a step 8e-4 mm wide. Any two points as near, one
            // held and one bare, do as well (`swept_frontier_near` asks no more of them): in
            // or out from both faces.)
            let ways = || {
                about
                    .iter()
                    .filter_map(|n| n.try_normalize(tol::TINY))
                    .filter_map(|n| (n + out / near).try_normalize(tol::TINY))
                    .map(|n| n * near)
            };
            let mut over = self.least_out(&(p + out));
            if over <= 0.0 {
                over = ways()
                    .map(|n| self.least_out(&(p + n)))
                    .fold(over, f64::max);
            }
            let mut under = self.sunk(&(p - out), &[]);
            if over > 0.0 && under <= 0.0 {
                under = ways()
                    .map(|n| self.sunk(&(p - n), &[]))
                    .fold(under, f64::max);
            }
            if over <= 0.0 || under <= 0.0 {
                return Err(format!(
                    "at [{:.4}, {:.4}, {:.4}] the sweep's boundary is not beside it: {near:.2e} out of it {over:.2e} out of the body, as far into it held {under:.2e} deep ({off:.2e} off it)",
                    p.x, p.y, p.z
                ));
            }
        }
        let coedges = ring
            .iter()
            .zip(sides)
            .zip(&on)
            .map(|((&(edge, fwd), side), on)| {
                let mut at: Vec<(f64, P3)> = side
                    .iter()
                    .zip(on)
                    .map(|(s, q)| (s.0, P3::new(q.x, q.y, 0.0)))
                    .collect();
                if !fwd {
                    at.reverse();
                }
                let (ts, uv): (Vec<f64>, Vec<P3>) = at.into_iter().unzip();
                let curve = &b.edges[edge].curve;
                let pc = contact::curve_on(&surf, curve, &ts, uv, 0.25 * near, true);
                Coedge {
                    edge,
                    fwd,
                    pc: Curve::Nurbs(Arc::new(pc)),
                }
            })
            .collect();
        Ok(Face {
            surf,
            sense,
            loops: vec![coedges],
        })
    }
}
