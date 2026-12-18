//! A body's loose edges put on their faces before it is swept.
//!
//! A file's edge may lie off the faces it parts by as much as its tolerance says. An edge's
//! sweep follows the edge's curve and a face's contact the face's surface, so the two sheets
//! start that far apart, and the whole body's sweep can be told no finer than its loosest
//! edge. Where the two surfaces cross, the edge is the crossing.

use super::super::curve::Curve;
use super::super::surface::Surface;
use super::super::topo::pcurve_gap;
use super::*;
use std::sync::Arc;

/// An edge, which end of it and the parameter it is to end at.
type Trim = (usize, usize, f64);

/// The parameter of `curve`'s point nearest `p`, from `t` near it, past its ends too.
fn nearest(curve: &Curve, p: &P3, mut t: f64) -> f64 {
    for _ in 0..24 {
        let (q, d) = curve.d1(t);
        let step = (p - q).dot(&d) / d.norm_squared().max(tol::TINY);
        t += step;
        if step.abs() <= tol::REL_FINE * (1.0 + t.abs()) {
            break;
        }
    }
    t
}

/// The foot of `p` on `surf` from the parameters `q` near it, and the point there.
fn foot(surf: &Surface, p: &P3, mut q: P2) -> Option<(P2, P3)> {
    for _ in 0..24 {
        let (x, u, v) = surf.d1(q.x, q.y);
        let off = p - x;
        let m = nalgebra::Matrix2::new(u.dot(&u), u.dot(&v), u.dot(&v), v.dot(&v));
        let step = m
            .lu()
            .solve(&nalgebra::Vector2::new(off.dot(&u), off.dot(&v)))?;
        q += V2::new(step[0], step[1]);
        if (u * step[0] + v * step[1]).norm() <= tol::REL_FINE * (1.0 + p.coords.norm()) {
            return Some((q, surf.eval(q.x, q.y)));
        }
    }
    None
}

/// The edge's curve in `surf`, its points' feet there from `pc`'s; none where the curve
/// itself is off the surface.
fn refooted(
    ed: &super::super::topo::Edge,
    pc: &Curve,
    surf: &Surface,
    within: f64,
) -> Option<Curve> {
    use super::super::nurbs::NurbsCurve;
    let at = |t: f64| {
        let (p, q) = (ed.curve.point(t), pc.point(t));
        let (q, x) = foot(surf, &p, P2::new(q.x, q.y))?;
        ((x - p).norm() <= 0.5 * within).then(|| P3::new(q.x, q.y, 0.0))
    };
    let mut on: Vec<(f64, P3)> = (0..=16)
        .map(|k| ed.t[0] + (ed.t[1] - ed.t[0]) * k as f64 / 16.0)
        .map(|t| at(t).map(|q| (t, q)))
        .collect::<Option<_>>()?;
    for _ in 0..ROUNDS {
        let ts: Vec<f64> = on.iter().map(|x| x.0).collect();
        let uv: Vec<P3> = on.iter().map(|x| x.1).collect();
        let pc = NurbsCurve::interpolate(&uv, &ts, 3, None, None);
        let mut more = Vec::new();
        for w in ts.windows(2) {
            let t = 0.5 * (w[0] + w[1]);
            let q = pc.point(t);
            if (surf.eval(q.x, q.y) - ed.curve.point(t)).norm() > 0.6 * within {
                more.push((t, at(t)?));
            }
        }
        if more.is_empty() {
            return Some(Curve::Nurbs(Arc::new(pc)));
        }
        on.extend(more);
        on.sort_by(|a, z| a.0.total_cmp(&z.0));
    }
    None
}

/// How far an edge's curve passes from the farther of its vertices.
fn strays(b: &Body, ed: &super::super::topo::Edge) -> f64 {
    (0..2)
        .map(|k| {
            let p = b.verts[ed.v[k]].p;
            (ed.curve.point(nearest(&ed.curve, &p, ed.t[k])) - p).norm()
        })
        .fold(0.0, f64::max)
}

/// Rounds of points put between an edge's until its cubic keeps to the crossing.
const ROUNDS: usize = 8;

/// The point where `sf` and `sg` meet in the plane through `p` across `dir`, from their
/// parameters `qf` and `qg` near it: their parameters there and the point. None where the two
/// touch or the solve leaves `reach` about `p`.
fn crossing(
    (sf, sg): (&Surface, &Surface),
    (p, dir): (&P3, &V3),
    (mut qf, mut qg): (P2, P2),
    (close, reach): (f64, f64),
) -> Option<(P2, P2, P3)> {
    for _ in 0..24 {
        let ((pf, fu, fv), (pg, gu, gv)) = (sf.d1(qf.x, qf.y), sg.d1(qg.x, qg.y));
        let (apart, along) = (pf - pg, (pf - p).dot(dir));
        if !((pf - p).norm() <= reach) {
            return None;
        }
        if apart.norm() <= close && along.abs() <= close {
            return Some((qf, qg, nalgebra::center(&pf, &pg)));
        }
        let mut m = nalgebra::Matrix4::<f64>::zeros();
        for k in 0..3 {
            (m[(k, 0)], m[(k, 1)]) = (fu[k], fv[k]);
            (m[(k, 2)], m[(k, 3)]) = (-gu[k], -gv[k]);
        }
        (m[(3, 0)], m[(3, 1)]) = (fu.dot(dir), fv.dot(dir));
        let step = m.lu().solve(&nalgebra::Vector4::new(
            -apart.x, -apart.y, -apart.z, -along,
        ))?;
        qf += V2::new(step[0], step[1]);
        qg += V2::new(step[2], step[3]);
    }
    None
}

/// `b` with each edge farther than `within` off a face of it or a vertex put on its two faces' crossing,
/// over the same parameters: how many were, and how many such edges were left as they are
/// (their surfaces touch or do not meet, or an end is farther off than `within` and other
/// edges end there).
pub(super) fn on_their_faces(b: &mut Body, within: f64) -> (usize, usize) {
    let faces = b.edge_faces();
    let (mut put, mut left, mut footed) = (0, 0, 0);
    let debug = crate::native::env_flag!("CADRS_SWEEP_DEBUG");
    // How far an edge is off the faces it is on.
    let off = |b: &Body, o: usize| {
        let on = faces.get(o).into_iter().flatten();
        on.flat_map(|&f| {
            let all = b.faces[f].loops.iter().flatten();
            all.filter(|c| c.edge == o)
                .map(|c| pcurve_gap(&b.edges[o], &c.pc, &b.faces[f].surf))
                .collect::<Vec<_>>()
        })
        .fold(0.0, f64::max)
    };
    // (Measured, not as its tolerance says: edges cut from others say less than they are off.)
    let gaps: Vec<f64> = {
        use rayon::prelude::*;
        let b = &*b;
        (0..b.edges.len())
            .into_par_iter()
            .map(|e| {
                if b.edges[e].degenerate {
                    0.0
                } else {
                    off(b, e)
                }
            })
            .collect()
    };
    for e in 0..b.edges.len() {
        let ed = b.edges[e].clone();
        if ed.degenerate {
            continue;
        }
        let astray = strays(b, &ed);
        if ed.tol <= within && gaps[e] <= within && astray <= within {
            continue;
        }
        let uses: Vec<(usize, usize, usize)> = faces
            .get(e)
            .into_iter()
            .flatten()
            .flat_map(|&f| {
                let loops = b.faces[f].loops.iter().enumerate();
                loops.flat_map(move |(l, cs)| {
                    cs.iter()
                        .enumerate()
                        .filter(move |(_, c)| c.edge == e)
                        .map(move |(k, _)| (f, l, k))
                })
            })
            .collect();
        let gap = |b: &Body| {
            let of = |&(f, l, k): &(usize, usize, usize)| {
                pcurve_gap(&b.edges[e], &b.faces[f].loops[l][k].pc, &b.faces[f].surf)
            };
            uses.iter().map(of).fold(0.0, f64::max)
        };
        // Its curve in a face, where only that is off.
        for &(f, l, k) in &uses {
            let (s, c) = (&b.faces[f].surf, &b.faces[f].loops[l][k]);
            if pcurve_gap(&b.edges[e], &c.pc, s) > within
                && let Some(pc) = refooted(&b.edges[e], &c.pc, s, within)
                && pcurve_gap(&b.edges[e], &pc, s) <= within
            {
                b.faces[f].loops[l][k].pc = pc;
                footed += 1;
            }
        }
        let before = gap(b);
        let made =
            match (before > within || astray > within) && uses.len() == 2 && uses[0].0 != uses[1].0
            {
                true => put_one(b, e, &uses, (within, before), false)
                    .or_else(|why| put_one(b, e, &uses, (within, before), true).map_err(|_| why)),
                false => Err("no two faces, or near them as it is"),
            };
        let after = match made {
            Ok((curve, pcs, trims)) => {
                let was = (b.edges.clone(), b.faces.clone());
                b.edges[e].curve = curve;
                for (&(f, l, k), pc) in uses.iter().zip(pcs) {
                    b.faces[f].loops[l][k].pc = pc;
                }
                for &(o, z, t) in &trims {
                    b.edges[o].t[z] = t;
                }
                let after = trims.iter().map(|a| off(b, a.0)).fold(gap(b), f64::max);
                if after <= within {
                    b.edges[e].tol = after.max(tol::point());
                    for (v, t) in ed.v.into_iter().zip(ed.t) {
                        let p = b.edges[e].curve.point(t);
                        if (p - b.verts[v].p).norm() > within {
                            b.verts[v].p = p;
                        }
                    }
                    put += 1;
                } else {
                    (b.edges, b.faces) = was;
                    left += 1;
                }
                Ok(after)
            }
            Err(why) => {
                // (Near its faces all along: its tolerance says more than it is off.)
                if before <= within && astray <= within && uses.len() == 2 {
                    b.edges[e].tol = before.max(tol::point());
                } else {
                    left += 1;
                }
                Err(why)
            }
        };
        if debug {
            let of = |f: usize| {
                let s = format!("{:?}", b.faces[f].surf);
                s.split(['(', ' ']).next().unwrap_or("").to_string()
            };
            eprintln!(
                "  contact set: edge {e} of tolerance {:.2e}, {before:.2e} off its faces {:?}: now {after:?}; its ends {:?} of tolerance {:.2e} and {:.2e}",
                ed.tol,
                uses.iter().map(|u| (u.0, of(u.0))).collect::<Vec<_>>(),
                ed.v,
                b.verts[ed.v[0]].tol,
                b.verts[ed.v[1]].tol
            );
        }
    }
    // An edge that stops short of its vertex, or past it, ends at it where its curve runs
    // through it.
    for o in 0..b.edges.len() {
        for z in 0..2 {
            let x = &b.edges[o];
            let p = b.verts[x.v[z]].p;
            if x.degenerate || (x.curve.point(x.t[z]) - p).norm() <= within {
                continue;
            }
            let (t, was) = (nearest(&x.curve, &p, x.t[z]), x.t[z]);
            if (x.curve.point(t) - p).norm() <= within {
                let before = off(b, o);
                b.edges[o].t[z] = t;
                if off(b, o) > before.max(within) {
                    b.edges[o].t[z] = was;
                }
            }
        }
    }
    // Each vertex's tolerance what the curves there miss it by.
    let mut miss = vec![tol::point(); b.verts.len()];
    for ed in b.edges.iter().filter(|e| !e.degenerate) {
        for (k, &v) in ed.v.iter().enumerate() {
            miss[v] = miss[v].max((ed.curve.point(ed.t[k]) - b.verts[v].p).norm());
        }
    }
    for f in &b.faces {
        for c in f.loops.iter().flatten() {
            let ed = &b.edges[c.edge];
            for (p, &v) in super::super::topo::pcurve_ends(ed, &c.pc, &f.surf)
                .iter()
                .zip(&ed.v)
            {
                miss[v] = miss[v].max((p - b.verts[v].p).norm());
            }
        }
    }
    for (i, (v, miss)) in b.verts.iter_mut().zip(miss).enumerate() {
        v.tol = miss;
        if debug && v.tol > within {
            let by: Vec<(usize, f64)> = (b.edges.iter().enumerate())
                .filter(|(_, e)| !e.degenerate)
                .flat_map(|(x, e)| [(x, e, 0), (x, e, 1)])
                .filter(|(_, e, k)| e.v[*k] == i)
                .map(|(x, e, k)| (x, (e.curve.point(e.t[k]) - v.p).norm()))
                .collect();
            for &(x, _) in &by {
                let e = &b.edges[x];
                let on: Vec<(usize, f64)> = faces
                    .get(x)
                    .map_or(&[][..], |f| f)
                    .iter()
                    .map(|&f| (f, super::super::ssi::sdist(&b.faces[f].surf, &v.p)))
                    .collect();
                eprintln!(
                    "    edge {x} {:?} over {:?}, its ends {:.6?} {:.6?}, vertices {:?}; the vertex {:.6?} off its faces {on:?}",
                    std::mem::discriminant(&e.curve),
                    e.t,
                    e.curve.point(e.t[0]),
                    e.curve.point(e.t[1]),
                    e.v,
                    v.p
                );
            }
            eprintln!(
                "  contact set: vertex {i} of tolerance {:.2e}, its edges (how far) {by:.7?}",
                v.tol
            );
        }
    }
    if debug && footed > 0 {
        eprintln!("  contact set: {footed} curves of edges in their faces made again");
    }
    (put, left)
}

/// The crossing of an edge's two faces over its parameters, and its curves in them. With
/// `beside`, where the two touch along the edge and cross nowhere surely: the edge moved by
/// what its ends miss their vertices by, which to the side is on both still (only the move's
/// square leaves them).
#[allow(clippy::type_complexity)]
fn put_one(
    b: &Body,
    e: usize,
    uses: &[(usize, usize, usize)],
    (within, off): (f64, f64),
    beside: bool,
) -> Result<(Curve, Vec<Curve>, Vec<Trim>), &'static str> {
    use super::super::nurbs::NurbsCurve;
    let ed = &b.edges[e];
    let (c0, c1) = (
        &b.faces[uses[0].0].loops[uses[0].1][uses[0].2],
        &b.faces[uses[1].0].loops[uses[1].1][uses[1].2],
    );
    let surfs = (&b.faces[uses[0].0].surf, &b.faces[uses[1].0].surf);
    let close = 0.01 * within;
    let reach = 8.0 * ed.tol.max(strays(b, ed)).max(off);
    // (What each end misses its vertex by.)
    let miss: Vec<V3> = (0..2)
        .map(|k| b.verts[ed.v[k]].p - ed.curve.point(ed.t[k]))
        .collect();
    let at = |t: f64| {
        if beside {
            let s = (t - ed.t[0]) / (ed.t[1] - ed.t[0]);
            let p = ed.curve.point(t) + miss[0] * (1.0 - s) + miss[1] * s;
            let (a, z) = (c0.pc.point(t), c1.pc.point(t));
            let (qf, pf) = foot(surfs.0, &p, P2::new(a.x, a.y))?;
            let (qg, pg) = foot(surfs.1, &p, P2::new(z.x, z.y))?;
            // (Both at one point of both: off the curve as far as the curve is off them.)
            let near = (pf - pg).norm() <= 0.5 * within && (pf - p).norm() <= reach;
            return near.then(|| (qf, qg, nalgebra::center(&pf, &pg)));
        }
        let (p, d) = ed.curve.d1(t);
        let dir = d.try_normalize(tol::TINY)?;
        let (a, z) = (c0.pc.point(t), c1.pc.point(t));
        crossing(
            surfs,
            (&p, &dir),
            (P2::new(a.x, a.y), P2::new(z.x, z.y)),
            (close, reach),
        )
    };
    type On = (f64, (P2, P2, P3));
    let mut on: Vec<On> = (0..=16)
        .map(|k| ed.t[0] + (ed.t[1] - ed.t[0]) * k as f64 / 16.0)
        .map(|t| at(t).map(|x| (t, x)))
        .collect::<Option<_>>()
        .ok_or("its surfaces touch, or do not meet there")?;
    // Each end where the one other edge at its vertex (a seam the edge closes at) meets the
    // crossing, that edge trimmed to it; with no other edge, where the crossing is.
    let mut trims: Vec<Trim> = Vec::new();
    for k in if beside { 0..0 } else { 0..2 } {
        let v = ed.v[k];
        let i = if k == 0 { 0 } else { on.len() - 1 };
        let (p, (_, d)) = (b.verts[v].p, ed.curve.d1(ed.t[k]));
        let dir = d
            .try_normalize(tol::TINY)
            .ok_or("an end has no direction")?;
        // (At its vertex, where that is on the crossing.)
        let x = on[i].1;
        if let Some(x) = crossing(surfs, (&p, &dir), (x.0, x.1), (close, reach))
            && (x.2 - p).norm() <= within
        {
            on[i].1 = x;
            continue;
        }
        let others: Vec<(usize, usize)> = (b.edges.iter().enumerate())
            .filter(|(o, x)| *o != e && !x.degenerate)
            .flat_map(|(o, _)| [(o, 0), (o, 1)])
            .filter(|&(o, z)| b.edges[o].v[z] == v)
            .collect();
        let &[(o, z)] = &others[..] else {
            if others.is_empty() && ed.v[0] != ed.v[1] {
                continue;
            }
            return Err("an end is off its surfaces' crossing, with several edges there");
        };
        let other = &b.edges[o];
        let mut met = None;
        for _ in 0..24 {
            let x = on[i].1;
            let t = nearest(&other.curve, &x.2, other.t[z]);
            let p = other.curve.point(t);
            if (p - x.2).norm() <= 0.1 * within {
                met = Some(t);
                break;
            }
            on[i].1 = crossing(surfs, (&p, &dir), (x.0, x.1), (close, reach))
                .ok_or("its surfaces touch, or do not meet there")?;
        }
        trims.push((
            o,
            z,
            met.ok_or("the edge at its end does not meet the crossing")?,
        ));
    }
    for round in 0.. {
        let ts: Vec<f64> = on.iter().map(|x| x.0).collect();
        let ps: Vec<P3> = on.iter().map(|x| x.1.2).collect();
        let curve = NurbsCurve::interpolate(&ps, &ts, 3, None, None);
        let mut more: Vec<On> = Vec::new();
        for w in ts.windows(2) {
            let t = 0.5 * (w[0] + w[1]);
            let x = at(t).ok_or("its surfaces touch, or do not meet there")?;
            if (curve.point(t) - x.2).norm() > 0.1 * within {
                more.push((t, x));
            }
        }
        if more.is_empty() {
            let curve = Curve::Nurbs(Arc::new(curve));
            let pcs = [(surfs.0, 0), (surfs.1, 1)]
                .map(|(s, side)| {
                    let uv = on
                        .iter()
                        .map(|(_, x)| if side == 0 { x.0 } else { x.1 })
                        .map(|q| P3::new(q.x, q.y, 0.0))
                        .collect();
                    let pc = contact::curve_on(s, &curve, &ts, uv, 0.1 * within, true);
                    Curve::Nurbs(Arc::new(pc))
                })
                .into();
            return Ok((curve, pcs, trims));
        }
        if round == ROUNDS {
            return Err("no cubic keeps to its surfaces' crossing");
        }
        on.extend(more);
        on.sort_by(|a, z| a.0.total_cmp(&z.0));
    }
    unreachable!()
}
