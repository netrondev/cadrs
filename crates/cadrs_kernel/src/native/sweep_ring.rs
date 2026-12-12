//! Faces across the closed rings of open edges a trim leaves.
//!
//! Where two sheets cross nearer the edge of one than the sheets' fit, the crossing is not
//! found: the pieces about it are told right and stop at the edges about it, which then have
//! one face each. Those edges are the boundary of the kept pieces, so they run in closed
//! rings, and one face with a ring's edges the other way round closes it
//! (`lean/Sweep/Ring.lean`, `closed_across`).
//!
//! Such a face is taken only where it is shown to be the sweep's boundary within the vertices'
//! tolerance: the ring's edges lie on its surface to that, and all over it a point that far
//! out of it is in the body at no instant and a point that far into it is in the body at one,
//! so that the boundary passes between the two (`swept_frontier_near`). A ring about a piece
//! truly missing shows no such thing and stays open.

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

/// Whether an outline crosses itself.
fn crosses_itself(outline: &[P2]) -> bool {
    let n = outline.len();
    let side = |a: &P2, b: &P2, c: &P2| (b - a).perp(&(c - a));
    (0..n).any(|i| {
        (i + 2..n).filter(|j| (j + 1) % n != i).any(|j| {
            let (a, b, c, d) = (
                &outline[i],
                &outline[(i + 1) % n],
                &outline[j],
                &outline[(j + 1) % n],
            );
            side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
        })
    })
}

impl Env<'_> {
    /// A face for each ring of open edges that one is shown to close within `near` of the
    /// sweep's boundary; each with a face of `b` beside it.
    pub(super) fn across_rings(&self, b: &Body, near: f64) -> Vec<(Face, usize)> {
        use rayon::prelude::*;
        let debug = crate::native::env_flag!("CADRS_SWEEP_DEBUG");
        let rings = rings(b);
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

    /// The face across one ring, or why there is none.
    fn across(&self, b: &Body, ring: &[Side], near: f64) -> Result<(Face, usize), String> {
        let sides = drawn(b, ring);
        let points: Vec<P3> = sides
            .iter()
            .flat_map(|s| s[..PARTS].iter().map(|q| q.1))
            .collect();
        let mut why = Vec::new();
        for (name, surf) in [
            ("a plane", plane(&points)),
            ("drawn out", drawn_out(&sides)),
        ] {
            let made = surf
                .ok_or_else(|| "none".to_string())
                .and_then(|surf| self.ring_face(b, ring, &sides, surf, near));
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

    /// The ring's face on `surf`, where it is shown to be one.
    fn ring_face(
        &self,
        b: &Body,
        ring: &[Side],
        sides: &[Vec<(f64, P3)>],
        surf: Surface,
        near: f64,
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
        if crosses_itself(&outline) {
            return Err(format!("the ring crosses itself ({off:.2e} off it)"));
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
        for q in &seen {
            let out = surf.normal(q.x, q.y) * if sense { near } else { -near };
            let p = surf.eval(q.x, q.y);
            let (over, under) = (self.sunk(&(p + out), &[]), self.sunk(&(p - out), &[]));
            if over > 0.0 || under <= 0.0 {
                return Err(format!(
                    "at [{:.4}, {:.4}, {:.4}] the sweep's boundary is not beside it: {near:.2e} out of it held {over:.2e} deep, as far into it {under:.2e} ({off:.2e} off it)",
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
