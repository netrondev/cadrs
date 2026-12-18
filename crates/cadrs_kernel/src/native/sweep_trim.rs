//! The contact set of a sweep cut down to the sweep's boundary: its faces cross where the
//! sweep passes over itself, and the part of each that the body covers at another instant is
//! dropped.

use super::super::curve::Curve;
use super::super::nurbs::NurbsCurve;
use super::super::split::{Arc as Piece, split_face};
use super::super::surface::Surface;
use super::super::topo::{Coedge, Edge, Face};
use super::cross::{along, one, onto, same};
use super::*;
use std::collections::HashMap;
use std::sync::Arc as Rc;

/// The nodes across a face's box where the sweep's cover is asked.
const NODES: usize = 40;

/// The nodes between those the cover is first asked at.
const COARSE: usize = 4;

/// Every which node of a face's grid another face's surface is looked for at.
const FINE: usize = 2;

/// How many steps a crossing is carried on where its faces touch.
const TOUCHING: usize = 64;

pub(super) use super::cross::within;

/// Where a face is near: the cells of a grid of its own step within three of one that holds
/// a point of it. A face asks nothing of a point elsewhere: of a boat's five thousand cells
/// the boxes of dozens hold any one point, and three or four are near it.
struct Reach {
    lo: P3,
    step: f64,
    dims: [usize; 3],
    /// None: too many cells to keep, every point is taken for near.
    bits: Option<Vec<u64>>,
}

impl Reach {
    /// How many cells off a point of the face is still near: a passing between two of
    /// another face's nodes is within that face's step of both, and within 1.7 steps of
    /// this one's grid of one of its points.
    const CELLS: usize = 3;

    fn new(cloud: &[P3], step: f64) -> Self {
        let Some(first) = cloud.first() else {
            return Reach {
                lo: P3::origin(),
                step,
                dims: [0; 3],
                bits: Some(Vec::new()),
            };
        };
        let (mut lo, mut hi) = (*first, *first);
        for p in cloud {
            (lo, hi) = (lo.inf(p), hi.sup(p));
        }
        let lo = lo - V3::repeat((Self::CELLS as f64 + 0.5) * step);
        // (As numbers first: a face with a point that is no number has no count of cells.)
        let across = [0, 1, 2].map(|k| ((hi[k] - lo[k]) / step).floor() + (Self::CELLS + 2) as f64);
        if !(across[0] * across[1] * across[2] <= (1u32 << 22) as f64) {
            return Reach {
                lo,
                step,
                dims: [0; 3],
                bits: None,
            };
        }
        let dims = across.map(|a| a as usize);
        let count = dims[0] * dims[1] * dims[2];
        let mut cells = vec![false; count];
        for p in cloud {
            let at = [0, 1, 2].map(|k| (p[k] - lo[k]) / step);
            // (A point that is no number has no cell: the boat's whole sweep panicked here.)
            if !(0..3).all(|k| at[k] >= 0.0 && at[k] < dims[k] as f64) {
                return Reach {
                    lo,
                    step,
                    dims: [0; 3],
                    bits: None,
                };
            }
            let i = at.map(|x| x as usize);
            cells[(i[2] * dims[1] + i[1]) * dims[0] + i[0]] = true;
        }
        // Spread along each axis in turn.
        let strides = [1, dims[0], dims[0] * dims[1]];
        for axis in 0..3 {
            let mut next = vec![false; count];
            for at in (0..count).filter(|&at| cells[at]) {
                let i = at / strides[axis] % dims[axis];
                let (from, to) = (
                    i.saturating_sub(Self::CELLS),
                    (i + Self::CELLS).min(dims[axis] - 1),
                );
                for k in from..=to {
                    next[at + k * strides[axis] - i * strides[axis]] = true;
                }
            }
            cells = next;
        }
        let mut bits = vec![0u64; count.div_ceil(64)];
        for at in (0..count).filter(|&at| cells[at]) {
            bits[at / 64] |= 1 << (at % 64);
        }
        Reach {
            lo,
            step,
            dims,
            bits: Some(bits),
        }
    }

    fn holds(&self, p: &P3) -> bool {
        let Some(bits) = &self.bits else {
            return true;
        };
        let (mut at, mut stride) = (0, 1);
        for k in 0..3 {
            let x = (p[k] - self.lo[k]) / self.step;
            if !(x >= 0.0 && x < self.dims[k] as f64) {
                return false;
            }
            at += x as usize * stride;
            stride *= self.dims[k];
        }
        bits[at / 64] >> (at % 64) & 1 == 1
    }
}

/// q in the turn of the surface's closed parameters that the face's box lies in.
fn turned(s: &Surface, (lo, hi): &(P2, P2), q: P2) -> P2 {
    use std::f64::consts::TAU;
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

/// [`onto`] in the plane through `m` square to `across`: the crossing's point there.
fn onto_in(
    sf: &Surface,
    sg: &Surface,
    qf: &mut P2,
    qg: &mut P2,
    (m, across): (&P3, &V3),
    close: f64,
) -> Option<P3> {
    for _ in 0..24 {
        let (pf, fu, fv) = sf.d1(qf.x, qf.y);
        let (pg, gu, gv) = sg.d1(qg.x, qg.y);
        let (r, mid) = (pf - pg, nalgebra::center(&pf, &pg));
        let off = (mid - m).dot(across);
        if r.norm() <= close && off.abs() <= close {
            return Some(mid);
        }
        let row = |k: usize| nalgebra::RowVector4::new(fu[k], fv[k], -gu[k], -gv[k]);
        let half = |v: &V3| 0.5 * v.dot(across);
        let plane = nalgebra::RowVector4::new(half(&fu), half(&fv), half(&gu), half(&gv));
        let j = nalgebra::Matrix4::from_rows(&[row(0), row(1), row(2), plane]);
        let step = j.try_inverse()? * nalgebra::Vector4::new(r.x, r.y, r.z, off);
        *qf -= V2::new(step[0], step[1]);
        *qg -= V2::new(step[2], step[3]);
        if !(qf.x.is_finite() && qg.x.is_finite()) {
            return None;
        }
    }
    None
}

/// [`onto`] with the first face's point held on the line through `m` square to `along`, in
/// that face's own parameters: the crossing's point there, which a fold of the face does not
/// hide (in space the crossing turns back at a fold, and no plane square to it meets it
/// twice).
fn onto_at(
    sf: &Surface,
    sg: &Surface,
    qf: &mut P2,
    qg: &mut P2,
    (m, along): (&P2, &V2),
    close: f64,
) -> Option<P3> {
    for _ in 0..24 {
        let (pf, fu, fv) = sf.d1(qf.x, qf.y);
        let (pg, gu, gv) = sg.d1(qg.x, qg.y);
        let r = pf - pg;
        // (The line's row at the faces' own scale: the step is the same, the matrix no
        // nearer singular than they make it.)
        let scale = fu.norm().max(fv.norm());
        let off = (*qf - m).dot(along) * scale;
        if r.norm() <= close && off.abs() <= close {
            return Some(nalgebra::center(&pf, &pg));
        }
        let row = |k: usize| nalgebra::RowVector4::new(fu[k], fv[k], -gu[k], -gv[k]);
        let line = nalgebra::RowVector4::new(along.x * scale, along.y * scale, 0.0, 0.0);
        let j = nalgebra::Matrix4::from_rows(&[row(0), row(1), row(2), line]);
        let step = j.try_inverse()? * nalgebra::Vector4::new(r.x, r.y, r.z, off);
        *qf -= V2::new(step[0], step[1]);
        *qg -= V2::new(step[2], step[3]);
        if !(qf.x.is_finite() && qg.x.is_finite()) {
            return None;
        }
    }
    None
}

/// A crossing's points (in each face and in space) with more between them, until its cubic
/// and its curves in the two faces lie within `tol` of one another between every two.
fn refine(
    sf: &Surface,
    sg: &Surface,
    cells: [&[Vec<P2>]; 2],
    run: &mut Vec<(P2, P2, P3)>,
    tol: f64,
    close: f64,
) {
    let curve = |pts: Vec<P3>, at: &[f64]| {
        NurbsCurve::interpolate(&pts, at, 3.min(at.len() - 1), None, None)
    };
    // (No point past a cell's own extent: a crossing ended at a cell's corner that left
    // the cell 1e-3 mm before it is the chord to the corner, not a curve across the
    // cell's side.)
    let boxes = cells.map(|polys| {
        let all = || polys.iter().flatten();
        all()
            .next()
            .map(|first| all().fold((*first, *first), |(lo, hi), q| (lo.inf(q), hi.sup(q))))
    });
    let boxed = |k: usize, q: &P2| {
        boxes[k].is_none_or(|(lo, hi)| {
            let slack = (hi - lo) * tol::REL_FINE;
            q.x >= lo.x - slack.x
                && q.x <= hi.x + slack.x
                && q.y >= lo.y - slack.y
                && q.y <= hi.y + slack.y
        })
    };
    for _ in 0..8 {
        let mut at = vec![0.0];
        for w in run.windows(2) {
            at.push(at[at.len() - 1] + (w[1].2 - w[0].2).norm().max(tol::TINY));
        }
        let in_space = curve(run.iter().map(|r| r.2).collect(), &at);
        let in_f = curve(
            run.iter().map(|r| P3::new(r.0.x, r.0.y, 0.0)).collect(),
            &at,
        );
        let in_g = curve(
            run.iter().map(|r| P3::new(r.1.x, r.1.y, 0.0)).collect(),
            &at,
        );
        let mut more: Vec<(usize, (P2, P2, P3))> = Vec::new();
        for k in 0..run.len() - 1 {
            let (pa, pz) = (run[k].2, run[k + 1].2);
            let d = pz - pa;
            let strays = [0.25, 0.5, 0.75].into_iter().any(|s| {
                let t = at[k] + (at[k + 1] - at[k]) * s;
                let (p, qf, qg) = (in_space.point(t), in_f.point(t), in_g.point(t));
                (sf.eval(qf.x, qf.y) - p)
                    .norm()
                    .max((sg.eval(qg.x, qg.y) - p).norm())
                    > tol
            });
            if !strays {
                continue;
            }
            // A point between the span's ends in space and in each face: one on another
            // fold of a face is near in space only. (One all but on the span's chord
            // within four of the span in a face's parameters: in a sheared sheet a
            // crossing bent twice its span aside there.)
            let (mid_f, mid_g) = (
                nalgebra::center(&run[k].0, &run[k + 1].0),
                nalgebra::center(&run[k].1, &run[k + 1].1),
            );
            let (span_f, span_g) = (
                (run[k + 1].0 - run[k].0).norm(),
                (run[k + 1].1 - run[k].1).norm(),
            );
            let between = |(qf, qg, p): &(P2, P2, P3)| {
                let s = (p - pa).dot(&d) / d.norm_squared().max(tol::TINY);
                (0.1..=0.9).contains(&s) && {
                    let (aside, by) = ((p - pa - d * s).norm(), |x: f64| {
                        (qf - mid_f).norm() <= x * span_f && (qg - mid_g).norm() <= x * span_g
                    });
                    aside <= d.norm() && (by(1.0) || aside <= 0.05 * d.norm() && by(4.0))
                }
            };
            // (From the middle of the ends' parameters, or half the span's way from either
            // end, to a point within both cells: where a sheet all but folds, its
            // parameters between two points near in space are far from both ends'.)
            let stepped = |from: &(P2, P2, P3), way: f64| {
                let (len, dir) = (0.5 * d.norm(), d.try_normalize(tol::TINY)? * way);
                Some((
                    from.0 + step_of(sf, &from.0, &dir)? * len,
                    from.1 + step_of(sg, &from.1, &dir)? * len,
                    true,
                ))
            };
            let crossed = [
                Some((mid_f, mid_g, false)),
                stepped(&run[k], 1.0),
                stepped(&run[k + 1], -1.0),
            ]
            .into_iter()
            .flatten()
            .find_map(|(mut qf, mut qg, held)| {
                let along = d.try_normalize(tol::TINY)?;
                let m = nalgebra::center(&pa, &pz);
                let p = onto_in(sf, sg, &mut qf, &mut qg, (&m, &along), close)?;
                (!held || (within(cells[0], &qf) && within(cells[1], &qg)))
                    .then_some((qf, qg, p))
                    .filter(between)
            });
            // Where the faces all but touch that plane's point is lost: the cubic's foot
            // in one face, where the other is within `tol` of it.
            let found = crossed.or_else(|| {
                let (u, v) = sf.project(
                    &in_space.point(0.5 * (at[k] + at[k + 1])),
                    Some((mid_f.x, mid_f.y)),
                );
                let p = sf.eval(u, v);
                let (a, b) = sg.project(&p, Some((mid_g.x, mid_g.y)));
                Some((P2::new(u, v), P2::new(a, b), p))
                    .filter(|r| (sg.eval(a, b) - r.2).norm() <= tol)
                    .filter(between)
            });
            // Through a pleat of one sheet (two folds a fortieth of a millimetre apart in
            // space, six of its parameter apart) the crossing goes out to each fold and
            // back, a cusp at each, and the march stops short of both: the point at the
            // middle of the span in that sheet's own parameters, which run on through its
            // folds, no farther aside there than half the span.
            let found = found.or_else(|| {
                // (Of the two sheets the one whose parameters run farther than the span is
                // long, by its own rates: in the other's the crossing turns back with it
                // in space, and its middle there is on two strokes of it.)
                let far = |s: &Surface, a: &P2, z: &P2| {
                    let (_, su, sv) = s.d1(a.x, a.y);
                    su.norm() * (z.x - a.x).abs() + sv.norm() * (z.y - a.y).abs()
                };
                let (far_f, far_g) = (
                    far(sf, &run[k].0, &run[k + 1].0).max(far(sf, &run[k + 1].0, &run[k].0)),
                    far(sg, &run[k].1, &run[k + 1].1).max(far(sg, &run[k + 1].1, &run[k].1)),
                );
                let second = far_g > far_f;
                let (mut qf, mut qg) = (mid_f, mid_g);
                let reached = if second {
                    let along = (run[k + 1].1 - run[k].1).try_normalize(tol::TINY)?;
                    onto_at(sg, sf, &mut qg, &mut qf, (&mid_g, &along), close)
                        .map(|p| (p, (qg - mid_g).norm() <= 0.5 * span_g))
                } else {
                    let along = (run[k + 1].0 - run[k].0).try_normalize(tol::TINY)?;
                    onto_at(sf, sg, &mut qf, &mut qg, (&mid_f, &along), close)
                        .map(|p| (p, (qf - mid_f).norm() <= 0.5 * span_f))
                };
                let (p, aside) = reached?;
                (aside && within(cells[0], &qf) && within(cells[1], &qg)).then_some((qf, qg, p))
            });
            if found.is_none() && crate::native::env_flag!("CADRS_SWEEP_REFINE") {
                eprintln!(
                    "      refine: span {k} of {} ({:.3e} long) strays and no point of both faces is found between its ends",
                    run.len() - 1,
                    d.norm()
                );
            }
            let found = found.filter(|r| boxed(0, &r.0) && boxed(1, &r.1));
            more.extend(found.map(|r| (k + 1, r)));
        }
        if more.is_empty() {
            break;
        }
        for (k, r) in more.into_iter().rev() {
            run.insert(k, r);
        }
    }
}

/// A vector of a surface's tangent plane at q as a step of its parameters.
fn step_of(s: &Surface, q: &P2, along: &V3) -> Option<V2> {
    let (_, su, sv) = s.d1(q.x, q.y);
    let m = nalgebra::Matrix2::new(su.dot(&su), su.dot(&sv), su.dot(&sv), sv.dot(&sv));
    Some(m.try_inverse()? * V2::new(su.dot(along), sv.dot(along)))
}

/// The node at p on `at`, a new one unless one is there.
fn node_at(nodes: &mut Vec<(P3, At)>, vtol: f64, p: P3, at: At) -> usize {
    let same = nodes.iter().position(|n| match (n.1, at) {
        (At::Vertex(a), At::Vertex(z)) => a == z,
        (At::Edge(a, _), At::Edge(z, _)) => a == z && (n.0 - p).norm() <= vtol,
        (At::Free, At::Free) => (n.0 - p).norm() <= vtol,
        _ => false,
    });
    same.unwrap_or_else(|| {
        nodes.push((p, at));
        nodes.len() - 1
    })
}

/// Where a crossing ends or is cut.
#[derive(Clone, Copy, Debug, PartialEq)]
enum At {
    /// A vertex of the contact set.
    Vertex(usize),
    /// On an edge of the contact set, at its parameter.
    Edge(usize, f64),
    /// Within its faces.
    Free,
}

/// The crossing of two faces: its points, and theirs in each face's parameters.
struct Trace {
    f: [usize; 2],
    q: [Vec<P2>; 2],
    p: Vec<P3>,
    /// The nodes it ends at.
    ends: [usize; 2],
    /// The nodes along it: after which point, how far to the next, the node.
    cuts: Vec<(usize, f64, usize, [P2; 2])>,
    /// No crossing after all: kept so that it is not traced again.
    dead: bool,
}

impl Trace {
    /// Where the crossing passes `n`: its chord nearest it and how far along that, how far
    /// `n` is off the chord and off the crossing itself, and the crossing's point there in
    /// each face. The crossing itself, not a branch of it beside (0.12 mm off on the sharp
    /// plate's whole tumble): slid along from the chord's foot to where it is nearest.
    fn passing(
        &self,
        (sf, sg): (&Surface, &Surface),
        n: &P3,
        (close, vtol): (f64, f64),
    ) -> Option<(usize, f64, f64, f64, [P2; 2])> {
        let (k, at, off) = self
            .p
            .windows(2)
            .enumerate()
            .map(|(k, w)| {
                let d = w[1] - w[0];
                let at = ((n - w[0]).dot(&d) / d.norm_squared().max(tol::TINY)).clamp(0.0, 1.0);
                (k, at, (w[0] + d * at - n).norm())
            })
            .min_by(|a, z| a.2.total_cmp(&z.2))?;
        let lerp = |slot: usize| self.q[slot][k] + (self.q[slot][k + 1] - self.q[slot][k]) * at;
        let chord = (self.p[k + 1] - self.p[k]).try_normalize(tol::TINY);
        let (left, [q0, q1]) = slid((sf, sg), [lerp(0), lerp(1)], n, chord, (close, vtol));
        Some((k, at, off, left, [q0, q1]))
    }
}

/// Along two faces' crossing from their points `q` to where it passes nearest `n`: how far
/// `n` is from it there, and the crossing's point in each face.
fn slid(
    (sf, sg): (&Surface, &Surface),
    [mut q0, mut q1]: [P2; 2],
    n: &P3,
    chord: Option<V3>,
    (close, vtol): (f64, f64),
) -> (f64, [P2; 2]) {
    let mut left = f64::INFINITY;
    for _ in 0..8 {
        let Some(p) = onto(sf, sg, &mut q0, &mut q1, close) else {
            break;
        };
        left = (n - p).norm();
        if left <= vtol {
            break;
        }
        // (Where the two sheets touch the crossing has no way of its own: its chord's.)
        let Some(dir) = along(sf, sg, &q0, &q1).or(chord) else {
            break;
        };
        let (Some(d0), Some(d1)) = (step_of(sf, &q0, &dir), step_of(sg, &q1, &dir)) else {
            break;
        };
        let by = (n - p).dot(&dir);
        q0 += d0 * by;
        q1 += d1 * by;
    }
    (left, [q0, q1])
}

/// A sheet's two points on its crossing with itself, named as at the step before: the
/// solve may come down on them either way round, and a trace whose layers swap jumps
/// across the sheet. By how far each moves in the sheet's parameters, in the measure of
/// its box `span`: in space both layers are at one point, and the two namings move as far.
fn layered(span: V2, (qf, qg): (&P2, &P2), nf: &mut P2, ng: &mut P2) {
    let gap = |a: &P2, z: &P2| ((z.x - a.x) / span.x).hypot((z.y - a.y) / span.y);
    if gap(qf, ng) + gap(qg, nf) < gap(qf, nf) + gap(qg, ng) {
        std::mem::swap(nf, ng);
    }
}

/// Whether p, a point of cell g's crossing with the cell whose crossings `on` are, is on
/// one of those traced already.
fn traced(
    shell: &Body,
    traces: &[Trace],
    on: &[(usize, usize)],
    g: usize,
    p: &P3,
    (close, vtol): (f64, f64),
) -> bool {
    on.iter().any(|&(t, slot)| {
        let tr = &traces[t];
        let surfs = (&shell.faces[tr.f[0]].surf, &shell.faces[tr.f[1]].surf);
        tr.f[1 - slot] == g
            && tr.p.len() > 1
            && tr.passing(surfs, p, (close, vtol)).is_some_and(|at| {
                // (No farther off its chord than the chord is long: else another branch.)
                let chord = (tr.p[at.0 + 1] - tr.p[at.0]).norm();
                at.2 <= chord + vtol && at.3 <= vtol
            })
    })
}

/// Face `g`'s loops without face `k`, a layer folded back over it that runs the edges the
/// two share the same way: those edges gone, the others of `k` run the other way, each
/// with its curve on `g`'s surface. None where they are not on it, or close no loops.
fn without_fold(
    b: &Body,
    (g, k): (usize, usize),
    (slack, near): (f64, f64),
) -> Option<Vec<Vec<Coedge>>> {
    let (on, off) = (&b.faces[g], &b.faces[k]);
    let of_k: std::collections::HashSet<usize> =
        off.loops.iter().flatten().map(|c| c.edge).collect();
    // Where the two meet, on `g`: a point of `k` is looked for from there.
    let mut meet: Vec<(P3, P2)> = Vec::new();
    let mut rest: Vec<Coedge> = Vec::new();
    for c in on.loops.iter().flatten() {
        if !of_k.contains(&c.edge) {
            rest.push(c.clone());
            continue;
        }
        let t = b.edges[c.edge].t;
        for i in 0..=8 {
            let q = c.pc.point(t[0] + (t[1] - t[0]) * i as f64 / 8.0);
            meet.push((on.surf.eval(q.x, q.y), P2::new(q.x, q.y)));
        }
    }
    for c in off.loops.iter().flatten() {
        if on.loops.iter().flatten().any(|o| o.edge == c.edge) {
            continue;
        }
        let e = &b.edges[c.edge];
        let ts: Vec<f64> = (0..=16)
            .map(|i| e.t[0] + (e.t[1] - e.t[0]) * i as f64 / 16.0)
            .collect();
        let mut uv: Vec<P3> = Vec::new();
        for &t in &ts {
            let p = e.curve.point(t);
            let from = meet
                .iter()
                .min_by(|a, z| (a.0 - p).norm().total_cmp(&(z.0 - p).norm()))?
                .1;
            let from = uv.last().map_or((from.x, from.y), |q| (q.x, q.y));
            let (u, v) = on.surf.project(&p, Some(from));
            if (on.surf.eval(u, v) - p).norm() > slack + e.tol {
                return None;
            }
            uv.push(P3::new(u, v, 0.0));
        }
        rest.push(Coedge {
            edge: c.edge,
            fwd: !c.fwd,
            pc: Curve::Nurbs(Rc::new(contact::curve_on(
                &on.surf, &e.curve, &ts, uv, near, true,
            ))),
        });
    }
    // Those end to end: one way on from each vertex.
    let ends = |c: &Coedge| {
        let v = b.edges[c.edge].v;
        if c.fwd { (v[0], v[1]) } else { (v[1], v[0]) }
    };
    let mut loops = Vec::new();
    while let Some(first) = rest.pop() {
        let (start, mut at) = ends(&first);
        let mut l = vec![first];
        while at != start {
            let mut on_from = (0..rest.len()).filter(|&i| ends(&rest[i]).0 == at);
            let i = on_from.next()?;
            if on_from.next().is_some() {
                return None;
            }
            let c = rest.remove(i);
            at = ends(&c).1;
            l.push(c);
        }
        loops.push(l);
    }
    // (The loop round the outside first.)
    let round = |l: &Vec<Coedge>| {
        let ring: Vec<P2> = l
            .iter()
            .flat_map(|c| {
                let t = b.edges[c.edge].t;
                (0..8).map(move |i| {
                    let s = i as f64 / 8.0;
                    let s = if c.fwd { s } else { 1.0 - s };
                    let q = c.pc.point(t[0] + (t[1] - t[0]) * s);
                    P2::new(q.x, q.y)
                })
            })
            .collect();
        (0..ring.len())
            .map(|i| {
                let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
                p.x * q.y - q.x * p.y
            })
            .sum::<f64>()
            .abs()
    };
    loops.sort_by(|a, z| round(z).total_cmp(&round(a)));
    (!loops.is_empty()).then_some(loops)
}

/// Where two edges of face `g` next but one to each other cross in its parameters, the one
/// between them shared with the face that has one of the two as well: the corner past the
/// crossing is counted back by `g` and once too often by that face, on whose surface it lies
/// within `slack`. It is handed over: the two edges then end and start at the crossing, and
/// the part of the third past it is that face's. The shell's boundary is as it was
/// (`lean/Sweep/Fold.lean`, `closed_handed`). Whether one was.
fn hand_corner(b: &mut Body, g: usize, (slack, near): (f64, f64)) -> bool {
    const N: usize = 64;
    let at = |t: [f64; 2], i: usize| t[0] + (t[1] - t[0]) * i as f64 / N as f64;
    let users = |b: &Body, e: usize| -> Vec<usize> {
        let mut on = Vec::new();
        for (k, f) in b.faces.iter().enumerate() {
            let n = f.loops.iter().flatten().filter(|c| c.edge == e).count();
            on.extend(std::iter::repeat_n(k, n));
        }
        on
    };
    for li in 0..b.faces[g].loops.len() {
        let l = b.faces[g].loops[li].clone();
        let n = l.len();
        if n < 4 {
            continue;
        }
        for mi in 0..n {
            let mid = &l[mi];
            let on_mid = users(b, mid.edge);
            let [x] = on_mid
                .iter()
                .copied()
                .filter(|&k| k != g)
                .collect::<Vec<_>>()[..]
            else {
                continue;
            };
            if on_mid.len() != 2 {
                continue;
            }
            // `c` goes on past the corner, `s` is the one the face beyond has too.
            for (c, s) in [
                (&l[(mi + n - 1) % n], &l[(mi + 1) % n]),
                (&l[(mi + 1) % n], &l[(mi + n - 1) % n]),
            ] {
                let mut on_s = users(b, s.edge);
                on_s.sort_unstable();
                let mut both = [g, x];
                both.sort_unstable();
                if on_s != both || users(b, c.edge).contains(&x) {
                    continue;
                }
                let (tc, ts) = (b.edges[c.edge].t, b.edges[s.edge].t);
                let line = |c: &Coedge, t: [f64; 2]| -> Vec<P3> {
                    (0..=N).map(|i| c.pc.point(at(t, i))).collect()
                };
                let (lc, ls) = (line(c, tc), line(s, ts));
                // Their crossings: the only one.
                let mut met = Vec::new();
                for i in 0..N {
                    for j in 0..N {
                        let (d, e, o) = (lc[i + 1] - lc[i], ls[j + 1] - ls[j], ls[j] - lc[i]);
                        let det = d.x * e.y - d.y * e.x;
                        let (u, v) = ((o.x * e.y - o.y * e.x) / det, (o.x * d.y - o.y * d.x) / det);
                        if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                            let t = |t: [f64; 2], i: usize, u: f64| {
                                t[0] + (t[1] - t[0]) * (i as f64 + u) / N as f64
                            };
                            met.push((t(tc, i, u), t(ts, j, v)));
                        }
                    }
                }
                let [(mut a, mut z)] = met[..] else {
                    continue;
                };
                for _ in 0..20 {
                    let ((p, d), (q, e)) = (c.pc.d1(a), s.pc.d1(z));
                    let o = q - p;
                    let det = e.x * d.y - d.x * e.y;
                    let (da, dz) = ((e.x * o.y - e.y * o.x) / det, (d.x * o.y - d.y * o.x) / det);
                    if !(da.is_finite() && dz.is_finite()) {
                        break;
                    }
                    a = (a + da).clamp(tc[0], tc[1]);
                    z = (z + dz).clamp(ts[0], ts[1]);
                }
                let (pa, pz) = (
                    b.edges[c.edge].curve.point(a),
                    b.edges[s.edge].curve.point(z),
                );
                let off = (pa - pz).norm();
                let inner = |t: f64, r: [f64; 2]| r[0] < t && t < r[1];
                if !(off <= 2.0 * slack && inner(a, tc) && inner(z, ts)) {
                    continue;
                }
                // Which end of each is at the corner.
                let of_mid = b.edges[mid.edge].v;
                let (vc, vs) = (b.edges[c.edge].v, b.edges[s.edge].v);
                let (Some(ec), Some(es)) = (
                    (0..2).find(|&i| of_mid.contains(&vc[i])),
                    (0..2).find(|&i| of_mid.contains(&vs[i])),
                ) else {
                    continue;
                };
                if vc[0] == vc[1] || vs[0] == vs[1] {
                    continue;
                }
                // The part handed over, on the face beyond: it and what it bounds lie on it.
                let far = if ec == 1 { [a, tc[1]] } else { [tc[0], a] };
                let sx = b.faces[x].surf.clone();
                let onto = |p: &P3, from: &mut Option<(f64, f64)>| {
                    let q = sx.project(p, *from);
                    *from = Some(q);
                    ((sx.eval(q.0, q.1) - p).norm(), q)
                };
                let Some(start) = b.faces[x]
                    .loops
                    .iter()
                    .flatten()
                    .find(|k| k.edge == s.edge)
                    .map(|k| k.pc.point(z))
                else {
                    continue;
                };
                let curve = b.edges[c.edge].curve.clone();
                let mut from = Some((start.x, start.y));
                let mut params: Vec<f64> = (0..=16)
                    .map(|i| far[0] + (far[1] - far[0]) * i as f64 / 16.0)
                    .collect();
                // (From the crossing on.)
                if ec == 0 {
                    params.reverse();
                }
                let reach = slack + b.edges[c.edge].tol;
                let mut uv: Vec<P3> = Vec::new();
                let mut lies = true;
                for &t in &params {
                    let (d, q) = onto(&curve.point(t), &mut from);
                    lies &= d <= reach;
                    uv.push(P3::new(q.0, q.1, 0.0));
                }
                // (And across it, from that part to the shared edge.)
                let to = if es == 1 { ts[1] } else { ts[0] };
                for i in 1..16 {
                    let f = i as f64 / 16.0;
                    let end = if ec == 1 { tc[1] } else { tc[0] };
                    let (p, q) = (c.pc.point(a + (end - a) * f), s.pc.point(z + (to - z) * f));
                    for w in [0.25, 0.5, 0.75] {
                        let m = p + (q - p) * w;
                        let mut from = Some((start.x, start.y));
                        lies &= onto(&b.faces[g].surf.eval(m.x, m.y), &mut from).0 <= reach;
                    }
                }
                if !lies {
                    continue;
                }
                if ec == 0 {
                    params.reverse();
                    uv.reverse();
                }
                let pc = Curve::Nurbs(Rc::new(contact::curve_on(
                    &sx, &curve, &params, uv, near, true,
                )));
                // The crossing a vertex, the third edge parted there, the shared one begun.
                let p = b.verts.len();
                b.verts.push(super::super::topo::Vertex {
                    p: P3::from((pa.coords + pz.coords) * 0.5),
                    tol: (0.5 * off)
                        .max(b.edges[c.edge].tol)
                        .max(b.edges[s.edge].tol),
                });
                let part = b.edges.len();
                let mut rest = b.edges[c.edge].clone();
                rest.t = far;
                rest.v[1 - ec] = p;
                rest.tol = rest.tol.max(slack);
                b.edges.push(rest);
                let (ce, se, me) = (c.edge, s.edge, mid.edge);
                b.edges[ce].t[ec] = a;
                b.edges[ce].v[ec] = p;
                b.edges[se].t[es] = z;
                b.edges[se].v[es] = p;
                // The way the face beyond runs it: as `g` ran it.
                let fwd = c.fwd;
                for (k, f) in b.faces.iter_mut().enumerate() {
                    for l in &mut f.loops {
                        if k == g {
                            l.retain(|c| c.edge != me);
                            continue;
                        }
                        for i in (0..l.len()).rev() {
                            if k == x && l[i].edge == me {
                                l[i] = Coedge {
                                    edge: part,
                                    fwd,
                                    pc: pc.clone(),
                                };
                            } else if l[i].edge == ce {
                                // Its far part after it or before, by the way it runs.
                                let more = Coedge {
                                    edge: part,
                                    ..l[i].clone()
                                };
                                let after = l[i].fwd == (ec == 1);
                                l.insert(i + usize::from(after), more);
                            }
                        }
                    }
                }
                return true;
            }
        }
    }
    false
}

/// What a pass over a contact set's crossings leaves the next ([`Env::cut_by_crossings`]).
#[derive(Default)]
struct Seen {
    /// Each cell's starts found so far.
    starts: Option<Vec<Vec<super::cross::Start>>>,
    /// The cells at the edges left open so far, and the sine their crossings are looked for
    /// at in the next pass.
    among: std::collections::HashSet<usize>,
    flat: Option<f64>,
    /// How many edges the last pass left without two faces.
    open: usize,
    /// The file the first pass's starts are kept in ([`super::replay`]).
    kept: Option<String>,
}

impl Env<'_> {
    /// The contact set's body less what the sweep covers ([`Env::cut_once`]), and where that
    /// leaves edges of one face the same again with the crossings among the cells there
    /// looked for closer, each time at a quarter of the angle, till it closes or the angle is
    /// the least a crossing is told at. What is found the first time is kept, so a later pass
    /// looks at the few cells an open edge names: at such angles everywhere a search follows
    /// the sheets' own errors. Every pass's pieces are told by the same count, and the one
    /// with the fewest open edges is taken; the check of the whole is not this one's
    /// ([`Env::is_sweep`]).
    #[allow(clippy::type_complexity)]
    pub(crate) fn cut_by_crossings(
        &self,
        shell: &Body,
        own: &[contact::Own],
        both: bool,
    ) -> Result<(Body, Vec<usize>, super::keep::Counted), String> {
        let debug = crate::native::env_flag!("CADRS_SWEEP_DEBUG");
        let mut seen = Seen::default();
        seen.kept = std::env::var("CADRS_SWEEP_REPLAY")
            .map(|f| f + ".starts")
            .ok();
        let mut best = self.cut_once(shell, own, both, &mut seen);
        let mut open = seen.open;
        let mut flat = super::cross::touching();
        while open > 0 && flat > super::cross::flattest() {
            flat = (0.25 * flat).max(super::cross::flattest());
            seen.flat = Some(flat);
            if debug {
                eprintln!(
                    "  crossings: {open} edges without two faces; looked for again at {flat:.1e} among the {} cells there",
                    seen.among.len()
                );
            }
            let next = self.cut_once(shell, own, both, &mut seen);
            if seen.open < open {
                (best, open) = (next, seen.open);
            }
        }
        best
    }

    /// The contact set's body less what the sweep covers: the faces' crossings traced from
    /// where the cover changes across each face, each face split along them, the covered
    /// pieces dropped. With each kept face's cell, or none where that is not known.
    #[allow(clippy::type_complexity)]
    fn cut_once(
        &self,
        shell: &Body,
        own: &[contact::Own],
        both: bool,
        seen: &mut Seen,
    ) -> Result<(Body, Vec<usize>, super::keep::Counted), String> {
        use rayon::prelude::*;
        let debug = crate::native::env_flag!("CADRS_SWEEP_DEBUG");
        let t0 = web_time::Instant::now();
        let fit = tol::REL_CONFUSION * self.size;
        let close = 0.01 * fit;
        let vtol = 16.0 * fit;
        let h = contact::COVER_STEP * self.size;
        let nf = shell.faces.len();
        // How the body covers a face's point at an instant other than its own: not at all,
        // by the contact's own fold (1) or at instants apart from the point's (2).
        let cover_of = |fi: usize, q: &P2| -> u8 {
            let p = shell.faces[fi].surf.eval(q.x, q.y);
            let (at, face) = match &own[fi] {
                contact::Own::Edge(_) => (Some(q.y), None),
                contact::Own::Face(face) => (Some(q.y), Some(*face)),
                contact::Own::Chord { face, span, warp } => {
                    (Some(contact::warped(*span, *warp, q.y)), Some(*face))
                }
                contact::Own::At(t, _) => (Some(*t), None),
                contact::Own::Solved { face, seeds, span } => {
                    (self.instant_over(*face, seeds, *span, *q), Some(*face))
                }
                contact::Own::Tilt(tilt) => (self.tilt_instant(tilt, *q), Some(tilt.face)),
            };
            let Some(t) = at else {
                return 2 * self.buried(&p) as u8;
            };
            let t = t.clamp(0.0, 1.0);
            // The paper's theta (arXiv 1305.7351, Theorem 39), as a second difference: the
            // depth of the point under its own face just before and after its contact, less
            // the depth at it, is negative where the contact has folded into the sweep.
            if face.is_some() {
                // (Against the whole body: past its face's boundary the point is under the
                // next face, not the surface carried on.)
                let at = self.outside(t, &p);
                let fold: f64 = [t - 0.002, t + 0.002]
                    .into_iter()
                    .filter(|t| (0.0..=1.0).contains(t))
                    .map(|t| self.outside(t, &p) - at)
                    .sum();
                if fold < -0.02 * fit {
                    return 1;
                }
            }
            2 * self.buried_apart(&p, t) as u8
        };
        let covered = |fi: usize, q: &P2| cover_of(fi, q) != 0;
        // (`CADRS_SWEEP_CELL=<n>`: that cell's cover over its box, v down the lines: `-`
        // under its own fold, `#` under the body at other instants, `.` under neither.)
        if let Some(fi) = std::env::var("CADRS_SWEEP_CELL")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&fi| fi < nf && debug)
        {
            // (`CADRS_SWEEP_MAP=<u0>,<u1>,<v0>,<v1>`: that window of it.)
            let window: Vec<f64> = std::env::var("CADRS_SWEEP_MAP")
                .ok()
                .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
                .unwrap_or_default();
            let ((u0, u1), (v0, v1)) = match window[..] {
                [u0, u1, v0, v1] => ((u0, u1), (v0, v1)),
                _ => shell.faces[fi].surf.param_box(),
            };
            let polys =
                super::super::classify::face_polygons_coarse(shell, &shell.faces[fi], 100.0);
            for j in 0..=24 {
                let v = v0 + (v1 - v0) * j as f64 / 24.0;
                let line: String = (0..=64)
                    .map(|i| {
                        let q = P2::new(u0 + (u1 - u0) * i as f64 / 64.0, v);
                        if !within(&polys, &q) {
                            ' '
                        } else {
                            match cover_of(fi, &q) {
                                0 => '.',
                                1 => '-',
                                _ => '#',
                            }
                        }
                    })
                    .collect();
                eprintln!("    cover {v:8.4} |{line}|");
            }
            // (`CADRS_SWEEP_AT=<u>,<v>,…`: the cells that pass by those points of it.)
            let at: Vec<f64> = std::env::var("CADRS_SWEEP_AT")
                .ok()
                .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
                .unwrap_or_default();
            for pair in at.as_chunks::<2>().0 {
                let (u, v) = (pair[0], pair[1]);
                let p = shell.faces[fi].surf.eval(u, v);
                let (least, when, ..) = self.least(&p, None);
                eprintln!(
                    "    cell {fi} at ({u}, {v}) is {p:.4?}, cover {}; the body's least distance from it {least:.3e} at t {when:.6} (by its faces {:.3e}); the cells by it:",
                    cover_of(fi, &P2::new(u, v)),
                    self.outside(when, &p)
                );
                let own_at = match &own[fi] {
                    contact::Own::Edge(_) | contact::Own::Face(_) => Some(v),
                    contact::Own::Chord { span, warp, .. } => {
                        Some(contact::warped(*span, *warp, v))
                    }
                    contact::Own::At(t, _) => Some(*t),
                    contact::Own::Solved { face, seeds, span } => {
                        self.instant_over(*face, seeds, *span, P2::new(u, v))
                    }
                    contact::Own::Tilt(tilt) => self.tilt_instant(tilt, P2::new(u, v)),
                };
                if let contact::Own::Edge(e) = &own[fi] {
                    eprintln!(
                        "      edge {e}'s leads there {:.3e} and {:.3e}, of faces {:?}",
                        self.edge_lead(*e, 0, u, v),
                        self.edge_lead(*e, 1, u, v),
                        &self.edge_faces[*e]
                    );
                }
                if let Some(t) = own_at {
                    let dt = 1.0 / (self.places.len() - 1) as f64;
                    let about: Vec<String> =
                        [-8.0, -2.0, -1.0, -0.25, -0.1, 0.0, 0.1, 0.25, 1.0, 2.0, 8.0]
                            .iter()
                            .map(|k| {
                                format!("{:.2e}", self.outside((t + k * dt).clamp(0.0, 1.0), &p))
                            })
                            .collect();
                    eprintln!(
                        "      its instant {t:.6}, slack {:.2e}; out of the body by, at samples -8, -2, -1, -0.25, -0.1, 0, 0.1, 0.25, 1, 2 and 8 from it: {}",
                        self.slack,
                        about.join(" ")
                    );
                }
                for (g, f) in shell.faces.iter().enumerate().filter(|g| g.0 != fi) {
                    let (a, b) = f.surf.project(&p, None);
                    let far = (f.surf.eval(a, b) - p).norm();
                    let polys = super::super::classify::face_polygons_coarse(shell, f, 100.0);
                    if far <= 0.5 {
                        eprintln!(
                            "      cell {g} ({}) {far:.2e} away at ({a:.4}, {b:.4}), within it {}",
                            match &own[g] {
                                contact::Own::Edge(e) => format!("edge {e}"),
                                contact::Own::Face(f) => format!("face {f}"),
                                contact::Own::At(t, _) => format!("at {t}"),
                                contact::Own::Solved { face, .. } => format!("face {face}, solved"),
                                contact::Own::Chord { face, .. } => format!("face {face}, along"),
                                contact::Own::Tilt(tilt) => format!("face {}, tilted", tilt.face),
                            },
                            within(&polys, &P2::new(a, b))
                        );
                    }
                }
            }
        }
        // The way a cell faces at a point of it, out of the body that made it: a face's
        // contact turns over where it folds (the papers' theta = 0), its sheet's own normal
        // with it.
        let facing = |fi: usize, q: &P2| -> V3 {
            let f = &shell.faces[fi];
            let (face, t) = match &own[fi] {
                contact::Own::Face(face) => (*face, Some(q.y)),
                contact::Own::Chord { face, span, warp } => {
                    (*face, Some(contact::warped(*span, *warp, q.y)))
                }
                contact::Own::Solved { face, seeds, span } => {
                    (*face, self.instant_over(*face, seeds, *span, *q))
                }
                contact::Own::Tilt(tilt) => (tilt.face, self.tilt_instant(tilt, *q)),
                _ => (0, None),
            };
            let Some(t) = t else {
                let n = f.surf.normal(q.x, q.y);
                return if f.sense { n } else { -n };
            };
            let place = self.motion.place(t.clamp(0.0, 1.0));
            let p = Self::seat(&place, &f.surf.eval(q.x, q.y));
            let (u, v) = self.b.faces[face].surf.project(&p, None);
            place.0 * self.out(face, P2::new(u, v))
        };
        // When the body touches a cell's point.
        let instant = |fi: usize, q: &P2| -> Option<f64> {
            match &own[fi] {
                contact::Own::Edge(_) | contact::Own::Face(_) => Some(q.y),
                contact::Own::Chord { span, warp, .. } => Some(contact::warped(*span, *warp, q.y)),
                contact::Own::At(t, _) => Some(*t),
                contact::Own::Solved { face, seeds, span } => {
                    self.instant_over(*face, seeds, *span, *q)
                }
                contact::Own::Tilt(tilt) => self.tilt_instant(tilt, *q),
            }
        };
        // How open a cell's contact is at a point of it ([`Env::exposure`]): above zero where
        // the body comes to the point and leaves it, below where it has folded in. An edge's
        // sweep is open, and the body's own faces where the motion starts and stops.
        let theta = |fi: usize, q: &P2| -> Option<f64> {
            let face = match &own[fi] {
                contact::Own::Edge(_) | contact::Own::At(..) => return Some(1.0),
                contact::Own::Face(face)
                | contact::Own::Chord { face, .. }
                | contact::Own::Solved { face, .. } => *face,
                contact::Own::Tilt(tilt) => tilt.face,
            };
            let t = instant(fi, q)?.clamp(0.0, 1.0);
            let p = Self::seat(&self.motion.place(t), &shell.faces[fi].surf.eval(q.x, q.y));
            let (u, v) = self.b.faces[face].surf.project(&p, None);
            self.exposure(face, P2::new(u, v), t)
        };
        let open_at = |fi: usize, q: &P2| -> Option<bool> { theta(fi, q).map(|x| x > 0.0) };
        // How deep the body holds a point of two cells' crossing within itself, apart from
        // the instants at which it touches it there. Above zero the crossing is no crease:
        // the trim cuts along the creases alone (`lean/Sweep/Algorithm.lean`,
        // `trim_eq_frontier`).
        let owns_at = |fa: usize, g: usize, qf: &P2, qg: &P2| -> Vec<f64> {
            [instant(fa, qf), instant(g, qg)]
                .into_iter()
                .flatten()
                .map(|t| t.clamp(0.0, 1.0))
                .collect()
        };
        let sunk_at = |fa: usize, g: usize, qf: &P2, qg: &P2, p: &P3| -> f64 {
            self.sunk(p, &owns_at(fa, g, qf, qg))
        };
        let polys: Vec<Vec<Vec<P2>>> = shell
            .faces
            .iter()
            .map(|f| super::super::classify::face_polygons_coarse(shell, f, 100.0))
            .collect();
        let boxes: Vec<(P2, P2)> = polys
            .iter()
            .map(|ps| {
                let first = ps.iter().flatten().next().copied().unwrap_or(P2::origin());
                ps.iter()
                    .flatten()
                    .fold((first, first), |(lo, hi), q| (lo.inf(q), hi.sup(q)))
            })
            .collect();
        // The contacts folded in all over: one covered by too little to be left out, kept so
        // that the cells about it stay joined through it. Its crossings are cuts of those cells
        // as an open one's are, where the body does not hold them.
        let folded: Vec<bool> = (0..nf)
            .into_par_iter()
            .map(|fi| {
                const N: usize = 6;
                let (lo, hi) = boxes[fi];
                let mut seen = false;
                (0..N * N)
                    .map(|k| {
                        let at = |i: usize| (i as f64 + 0.5) / N as f64;
                        P2::new(
                            lo.x + (hi.x - lo.x) * at(k % N),
                            lo.y + (hi.y - lo.y) * at(k / N),
                        )
                    })
                    .filter(|q| within(&polys[fi], q))
                    .all(|q| {
                        seen = true;
                        theta(fi, &q).is_some_and(|x| x <= 0.0)
                    })
                    && seen
            })
            .collect();
        if debug {
            let of: Vec<usize> = (0..nf).filter(|&fi| folded[fi]).collect();
            eprintln!(
                "  crossings: {} contacts folded in all over and kept; the first {:?}",
                of.len(),
                &of[..of.len().min(12)]
            );
        }
        // How open a cell's layer is to its crossings.
        let layer = |fi: usize, q: &P2| if folded[fi] { Some(1.0) } else { theta(fi, q) };
        // (Where that is not told the contact is taken for open.)
        let is_open = |fi: usize, q: &P2| layer(fi, q).is_none_or(|x| x > 0.0);
        // A cell's parameters' extent, nowhere zero.
        let span_of = |c: usize| (boxes[c].1 - boxes[c].0).map(|x| x.max(tol::TINY));
        let node = |fi: usize, i: usize, j: usize| {
            let (lo, hi) = boxes[fi];
            P2::new(
                lo.x + (hi.x - lo.x) * i as f64 / NODES as f64,
                lo.y + (hi.y - lo.y) * j as f64 / NODES as f64,
            )
        };
        // The cover at each face's nodes, none outside the face; the face's box in space and
        // where it is near.
        let cover: Vec<(Vec<Option<bool>>, Bbox, Reach, bool)> = (0..nf)
            .into_par_iter()
            .map(|fi| {
                let s = &shell.faces[fi].surf;
                let mut bb = Bbox::empty();
                for q in polys[fi].iter().flatten() {
                    bb.add(&s.eval(q.x, q.y));
                }
                let mut cloud: Vec<P3> = Vec::new();
                let inside: Vec<bool> = (0..=NODES)
                    .flat_map(|j| (0..=NODES).map(move |i| (i, j)))
                    .map(|(i, j)| {
                        let q = node(fi, i, j);
                        let inside = within(&polys[fi], &q);
                        if inside {
                            let p = s.eval(q.x, q.y);
                            bb.add(&p);
                            cloud.push(p);
                        }
                        inside
                    })
                    .collect();
                // The longest step between neighbours of the grid its passings are looked
                // for on.
                let n = NODES / FINE;
                let grid: Vec<P3> = (0..=n)
                    .flat_map(|j| (0..=n).map(move |i| (i, j)))
                    .map(|(i, j)| {
                        let q = node(fi, i * FINE, j * FINE);
                        s.eval(q.x, q.y)
                    })
                    .collect();
                let mut step = tol::REL_CONFUSION * self.size;
                for j in 0..=n {
                    for i in 0..=n {
                        let at = grid[j * (n + 1) + i];
                        if i < n {
                            step = step.max((grid[j * (n + 1) + i + 1] - at).norm());
                        }
                        if j < n {
                            step = step.max((grid[(j + 1) * (n + 1) + i] - at).norm());
                        }
                    }
                }
                // (Its boundary too, no farther apart than half a step: a face narrower
                // than its grid has no node within it.)
                for poly in &polys[fi] {
                    for k in 0..poly.len() {
                        let (a, z) = (poly[k], poly[(k + 1) % poly.len()]);
                        let (pa, pz) = (s.eval(a.x, a.y), s.eval(z.x, z.y));
                        let parts =
                            (((pz - pa).norm() / (0.5 * step)).ceil() as usize).clamp(1, 64);
                        cloud.push(pa);
                        for m in 1..parts {
                            let q = a + (z - a) * (m as f64 / parts as f64);
                            cloud.push(s.eval(q.x, q.y));
                        }
                    }
                }
                let flags: Vec<Option<bool>> = vec![None; inside.len()];
                // A cell the body holds, at each of its points, deeper than its points are
                // apart is within the sweep whole: it bounds nothing, and neither does
                // what crosses it there.
                let depth = step + 4.0 * self.defl + self.slack;
                let mut last = None;
                let whole = !cloud.is_empty()
                    && cloud.iter().all(|p| {
                        last = self.deep_at(p, depth, last);
                        last.is_some()
                    });
                let lost = cloud
                    .iter()
                    .filter(|p| !p.iter().all(|x| x.is_finite()))
                    .count();
                if debug && lost > 0 {
                    eprintln!(
                        "    cell {fi}: {lost} of the {} points of its grid and outline are no number",
                        cloud.len()
                    );
                }
                (
                    flags,
                    bb.grow(0.01 * self.size),
                    Reach::new(&cloud, step),
                    whole,
                )
            })
            .collect();
        let live: Vec<bool> = cover.iter().map(|c| !c.3).collect();
        if debug {
            eprintln!(
                "  crossings: the cover at {} points of {nf} faces, {} not covered whole, by {:.1} s",
                cover
                    .iter()
                    .map(|c| c.0.iter().flatten().count())
                    .sum::<usize>(),
                live.iter().filter(|&&l| l).count(),
                t0.elapsed().as_secs_f64()
            );
        }
        if debug {
            // A face's contact folds where its sheet turns over against the face: at 12 by
            // 12 points of its box within it.
            let folds: Vec<(usize, usize, usize)> = (0..nf)
                .into_par_iter()
                .filter(|&fi| {
                    matches!(
                        own[fi],
                        contact::Own::Face(_)
                            | contact::Own::Solved { .. }
                            | contact::Own::Chord { .. }
                            | contact::Own::Tilt(_)
                    )
                })
                .map(|fi| {
                    let (f, (lo, hi)) = (&shell.faces[fi], boxes[fi]);
                    let (mut with, mut against) = (0, 0);
                    for i in 0..12 {
                        for j in 0..12 {
                            let w = V2::new((i as f64 + 0.5) / 12.0, (j as f64 + 0.5) / 12.0);
                            let q = lo + (hi - lo).component_mul(&w);
                            if !within(&polys[fi], &q) {
                                continue;
                            }
                            let n = f.surf.normal(q.x, q.y) * if f.sense { 1.0 } else { -1.0 };
                            if n.dot(&facing(fi, &q)) > 0.0 {
                                with += 1;
                            } else {
                                against += 1;
                            }
                        }
                    }
                    (fi, with, against)
                })
                .collect();
            let folded: Vec<_> = folds.iter().filter(|f| f.1 > 0 && f.2 > 0).collect();
            eprintln!(
                "  crossings: of {} faces' contacts {} fold ({} of them live), {} lie all turned over; the first {:?}",
                folds.len(),
                folded.len(),
                folded.iter().filter(|f| live[f.0]).count(),
                folds.iter().filter(|f| f.1 == 0 && f.2 > 0).count(),
                folded.iter().take(12).collect::<Vec<_>>()
            );
        }
        let shown: Option<usize> = std::env::var("CADRS_SWEEP_CELL")
            .ok()
            .and_then(|v| v.parse().ok());
        // How far a shown cell lies off the body's own faces at its own instants.
        if let Some(fi) = shown.filter(|&c| c < nf) {
            const N: usize = 12;
            let (lo, hi) = boxes[fi];
            let kind = format!("{:?}", shell.faces[fi].surf);
            let made = match &own[fi] {
                contact::Own::Edge(e) => format!("the sweep of edge {e}"),
                contact::Own::Face(f) => format!("face {f}'s contact"),
                contact::Own::At(t, f) => format!("face {f} at {t}"),
                contact::Own::Solved { face, seeds, .. } => {
                    format!("face {face}'s contact over itself, {} seeds", seeds.len())
                }
                contact::Own::Chord { face, span, .. } => {
                    format!("face {face}'s contact by chords over {span:?}")
                }
                contact::Own::Tilt(t) => format!("face {}'s contact over a plane", t.face),
            };
            eprintln!("    cell {fi} is {made}");
            for c in shell.faces[fi].loops.iter().flatten() {
                let e = &shell.edges[c.edge];
                let (a, m, z) = (e.t[0], 0.5 * (e.t[0] + e.t[1]), e.t[1]);
                // (How far the curve goes in the cell, and the most it and the sheet miss
                // the edge by.)
                let first = c.pc.point(a).xy();
                let (mut lo, mut hi, mut miss) = (first, first, (0.0, a));
                for k in 0..=2048 {
                    let t = a + (z - a) * k as f64 / 2048.0;
                    let q = c.pc.point(t).xy();
                    (lo, hi) = (lo.inf(&q), hi.sup(&q));
                    let off = (shell.faces[fi].surf.eval(q.x, q.y) - e.curve.point(t)).norm();
                    if off > miss.0 {
                        miss = (off, t);
                    }
                }
                let points = match &c.pc {
                    Curve::Nurbs(n) => n.cps.len(),
                    _ => 0,
                };
                eprintln!(
                    "      over {lo:.5?} to {hi:.5?}, {points} points; off the edge by {:.2e} at {:.5} of [{a:.5}, {z:.5}]",
                    miss.0, miss.1
                );
                let others: Vec<usize> = (0..nf)
                    .filter(|&g| g != fi)
                    .filter(|&g| {
                        shell.faces[g]
                            .loops
                            .iter()
                            .flatten()
                            .any(|o| o.edge == c.edge)
                    })
                    .collect();
                eprintln!(
                    "      edge {} fwd {}, {:.4?} by {:.4?} to {:.4?}; in the cell ({:.5?}) by ({:.5?}) to ({:.5?}); with {others:?}",
                    c.edge,
                    c.fwd,
                    e.curve.point(a),
                    e.curve.point(m),
                    e.curve.point(z),
                    c.pc.point(a).xy(),
                    c.pc.point(m).xy(),
                    c.pc.point(z).xy()
                );
                // (The body's own edge it is of, at its middle's instant.)
                if let Some(t) = instant(fi, &P2::from(c.pc.point(m).xy().coords)) {
                    let w = Self::seat(&self.motion.place(t.clamp(0.0, 1.0)), &e.curve.point(m));
                    let near = (0..self.b.edges.len())
                        .filter(|&k| !self.b.edges[k].degenerate)
                        .map(|k| {
                            let b = &self.b.edges[k];
                            let at = b.curve.closest(&w, b.t[0], b.t[1]);
                            ((b.curve.point(at) - w).norm(), k)
                        })
                        .min_by(|a, z| a.0.total_cmp(&z.0));
                    if let Some((off, k)) = near {
                        eprintln!(
                            "        at {t:.6} {off:.1e} from the body's edge {k}, of its faces {:?}: hollow {}, sharp {}, bent over {:e} {}",
                            &self.edge_faces[k],
                            self.hollow(k),
                            self.sharp(k),
                            tol::TANGENT,
                            self.bent_over(k, tol::TANGENT)
                        );
                    }
                }
            }
            eprintln!("    cell {fi}'s sheet: {}", &kind[..kind.len().min(400)]);
            for j in 0..=N {
                let row: Vec<String> = (0..=N)
                    .map(|i| {
                        let q = P2::new(
                            lo.x + (hi.x - lo.x) * i as f64 / N as f64,
                            lo.y + (hi.y - lo.y) * (1.0 - 0.5f64.powi(j as i32)),
                        );
                        match instant(fi, &q) {
                            Some(t) => {
                                let t = t.clamp(0.0, 1.0);
                                let p = shell.faces[fi].surf.eval(q.x, q.y);
                                let own = match &own[fi] {
                                    contact::Own::Face(f)
                                    | contact::Own::Chord { face: f, .. }
                                    | contact::Own::Solved { face: f, .. } => {
                                        let w = Self::seat(&self.motion.place(t), &p);
                                        let s = &self.b.faces[*f].surf;
                                        let (a, b) = s.project(&w, None);
                                        format!("/{:.1e}", (s.eval(a, b) - w).norm())
                                    }
                                    _ => String::new(),
                                };
                                format!("{:.1e}{own}", self.outside(t, &p))
                            }
                            None => "-".into(),
                        }
                    })
                    .collect();
                eprintln!(
                    "    cell {fi} at v {:.6}: off the body by {}",
                    lo.y + (hi.y - lo.y) * (1.0 - 0.5f64.powi(j as i32)),
                    row.join(" ")
                );
            }
        }
        if let Some(fi) = shown.filter(|&fi| fi < nf) {
            eprintln!("  face {fi} over {:?}", boxes[fi]);
            for j in (0..=NODES).rev() {
                let row: String = (0..=NODES)
                    .map(|i| match cover[fi].0[j * (NODES + 1) + i] {
                        None => ' ',
                        Some(true) => '#',
                        Some(false) => '.',
                    })
                    .collect();
                eprintln!("    |{row}|");
            }
        }
        if let Some(fi) = shown.filter(|&fi| fi < nf) {
            let mut told = 0;
            for j in (0..=NODES).step_by(7) {
                for i in 0..=NODES {
                    if cover[fi].0[j * (NODES + 1) + i] == Some(true) && told < 8 {
                        told += 1;
                        let q = node(fi, i, j);
                        let p = shell.faces[fi].surf.eval(q.x, q.y);
                        eprintln!(
                            "    node ({i}, {j}): covered {}, buried apart {}, buried {}; outside at t {:.5} by steps of 0.0005: {:?}",
                            covered(fi, &q),
                            self.buried_apart(&p, q.y.clamp(0.0, 1.0)),
                            self.buried(&p),
                            q.y,
                            (-6..=6)
                                .map(|k| format!(
                                    "{:.2e}",
                                    self.outside((q.y + k as f64 * 0.0005).clamp(0.0, 1.0), &p)
                                ))
                                .collect::<Vec<_>>()
                        );
                        let reach = 4.0 * self.defl;
                        let dips = self.dips_in(&p, reach, &self.scan(&p, reach, None));
                        eprintln!(
                            "    node ({i}, {j}) at {q:?}: slack {:.2e}, defl {:.2e}, dips (mesh, t, exact) {:?}",
                            self.slack,
                            self.defl,
                            dips.iter()
                                .map(|d| format!(
                                    "({:.2e} {:.5} {:.2e})",
                                    d.0,
                                    d.1,
                                    self.outside(d.1, &p)
                                ))
                                .collect::<Vec<_>>()
                        );
                    }
                }
            }
        }
        let face_edges: Vec<Vec<usize>> = shell
            .faces
            .iter()
            .map(|f| f.loops.iter().flatten().map(|c| c.edge).collect())
            .collect();
        // The nodes: where they are and on what.
        let mut nodes: Vec<(P3, At)> = Vec::new();
        // Where along an edge that two cells share and touch along a crossing of theirs comes
        // to it: where one folds back under the other (a face's contact and that face at the
        // motion's end, at the point its contact stops being touched and starts being entered)
        // or stops bending away from it. Of several within a step of p, the one it is headed
        // for: two faces that join smoothly but bend differently fold at two points of their
        // edge, and a crossing that stopped 0.15 mm short of its own was sent to the other,
        // 0.01 mm off and 0.3 rad aside, and found again from another start was a second one.
        let parting = |x: usize, y: usize, c: &Coedge, p: &P3, dir: &V3| -> Option<f64> {
            let e = &shell.edges[c.edge];
            let cy = shell.faces[y]
                .loops
                .iter()
                .flatten()
                .find(|o| o.edge == c.edge)?;
            let (sx, sy) = (&shell.faces[x].surf, &shell.faces[y].surf);
            // How the two sheets' own normals agree there, and how much more x bends across
            // the edge than y where both have a tangent plane.
            let apart = |s: f64| -> (f64, Option<f64>) {
                let (qx, qy) = (c.pc.point(s), cy.pc.point(s));
                let (dx, dy) = (sx.d2(qx.x, qx.y), sy.d2(qy.x, qy.y));
                let (nx, ny) = (dx[1].cross(&dx[2]), dy[1].cross(&dy[2]));
                let bend = || {
                    let (n, m) = (nx.try_normalize(tol::TINY)?, ny.try_normalize(tol::TINY)?);
                    let across = n.cross(&e.curve.d1(s).1).try_normalize(tol::TINY)?;
                    (n.cross(&m).norm() <= 0.05).then_some(())?;
                    Some(
                        Surface::normal_curvature(&dx, &n, &across)?
                            - Surface::normal_curvature(&dy, &n, &across)?,
                    )
                };
                (nx.dot(&ny), bend())
            };
            const N: usize = 64;
            let at = |k: usize| e.t[0] + (e.t[1] - e.t[0]) * k as f64 / N as f64;
            let ks: Vec<(f64, Option<f64>)> = (0..=N).map(|k| apart(at(k))).collect();
            (0..N)
                .filter_map(|k| {
                    let (a, z) = (ks[k], ks[k + 1]);
                    let fold = (a.0 > 0.0) != (z.0 > 0.0);
                    let sign = |v: (f64, Option<f64>)| {
                        if fold {
                            Some(v.0 > 0.0)
                        } else {
                            v.1.map(|b| b > 0.0)
                        }
                    };
                    let first = sign(a)?;
                    if sign(z)? == first {
                        return None;
                    }
                    let (mut lo, mut hi) = (at(k), at(k + 1));
                    for _ in 0..40 {
                        let mid = 0.5 * (lo + hi);
                        if sign(apart(mid))? == first {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    Some(0.5 * (lo + hi))
                })
                .map(|s| {
                    let to = e.curve.point(s) - p;
                    let far = to.norm();
                    // (Past a step the nearest; at p itself no direction tells.)
                    let aside = if far <= 4.0 * vtol {
                        0.0
                    } else if far <= h {
                        1.0 - to.dot(dir) / far
                    } else {
                        2.0
                    };
                    (aside, far, s)
                })
                .min_by(|a, z| a.0.total_cmp(&z.0).then(a.1.total_cmp(&z.1)))
                .map(|b| b.2)
        };
        // A cell's corner at a vertex, in its parameters.
        let corner_of = |y: usize, v: usize| -> Option<(f64, f64)> {
            shell.faces[y].loops.iter().flatten().find_map(|c| {
                let e = &shell.edges[c.edge];
                let k = e.v.iter().position(|&x| x == v)?;
                let on = c.pc.point(e.t[k]);
                Some((on.x, on.y))
            })
        };
        // Cell y's corner at a vertex, for a crossing at q of y whose own layer of the sheet
        // passes through the vertex: a sheet that slides along itself passes its corner
        // again on another layer, and a crossing on that one ends at no corner of y.
        let corner_on = |y: usize, v: usize, q: &P2| -> Option<(f64, f64)> {
            let corner = corner_of(y, v)?;
            let (sy, p) = (&shell.faces[y].surf, shell.verts[v].p);
            let (u, w) = sy.project(&p, Some((q.x, q.y)));
            // (And at the corner, not only at the same point: where the sheet folds between the
            // two it passes the vertex twice, and 0.05 mm of it lay between the crossing's
            // place and the corner it was ended at.)
            let between = |k: usize| {
                let s = k as f64 / 8.0;
                sy.eval(u + (corner.0 - u) * s, w + (corner.1 - w) * s)
            };
            (0..8)
                .all(|k| (between(k) - p).norm() <= vtol)
                .then_some(corner)
        };
        // A crossing's end where it leaves face x (y the other): on x's boundary.
        let leave = |x: usize,
                     y: usize,
                     p: &P3,
                     qx: P2,
                     qy: P2,
                     dir: &V3|
         -> Option<(P3, At, P2, P2)> {
            let sy = &shell.faces[y].surf;
            let mut near: Vec<_> = shell.faces[x]
                .loops
                .iter()
                .flatten()
                .filter(|c| !shell.edges[c.edge].degenerate)
                .map(|c| {
                    let e = &shell.edges[c.edge];
                    let s = e.curve.closest(p, e.t[0], e.t[1]);
                    ((e.curve.point(s) - p).norm(), c, s)
                })
                .collect();
            near.sort_by(|a, z| a.0.total_cmp(&z.0));
            let reach = near.first()?.0.max(h) * 4.0;
            // (In a narrow face the nearest edge may be one it runs beside: of the edges
            // near, the one the other surface meets nearest.)
            let found: Vec<_> = near
                .iter()
                .take_while(|n| n.0 <= reach)
                .filter_map(|&(d, c, mut s)| {
                    let e = &shell.edges[c.edge];
                    // (An edge the two faces share lies in the other surface: the
                    // crossing ends on it where it reaches it.)
                    if x != y && face_edges[y].contains(&c.edge) {
                        // (Beside the edge and not on it: the two touch along it, and the
                        // crossing runs in to where they part.)
                        // (Where they do not part the other cell's sheet may meet the edge
                        // by another layer of itself: the solve below.)
                        let at = if d <= 4.0 * vtol {
                            Some((d, s))
                        } else {
                            parting(x, y, c, p, dir).map(|s| ((e.curve.point(s) - p).norm(), s))
                        };
                        if let Some((d, s)) = at {
                            // (By the other cell's own curve along the edge: where its
                            // sheet is laid nearly flat on itself the nearest point of it
                            // to the edge's is another, and the cut ends off the edge's
                            // vertex.)
                            let on = shell.faces[y]
                                .loops
                                .iter()
                                .flatten()
                                .find(|o| o.edge == c.edge)?
                                .pc
                                .point(s);
                            let on = P2::new(on.x, on.y);
                            // (Only where the other cell is there by the layer the crossing
                            // has it by: x may cross another layer of y beside their edge,
                            // and the crossing goes on across it.)
                            if one(sy, &qy, &on, p, 2.0 * d + 4.0 * vtol) {
                                return Some((d, c, s, on));
                            }
                        }
                    }
                    let mut q = qy;
                    let mut met = false;
                    for _ in 0..24 {
                        let (pc, dc) = e.curve.d1(s);
                        let (py, yu, yv) = sy.d1(q.x, q.y);
                        let r = pc - py;
                        if r.norm() <= close {
                            met = true;
                            break;
                        }
                        let j = nalgebra::Matrix3::from_columns(&[dc, -yu, -yv]);
                        let step = j.try_inverse()? * r;
                        s -= step[0];
                        q -= V2::new(step[1], step[2]);
                    }
                    // (A sheet's own edge lies in it: against itself the edge meets
                    // another layer of it, not the one the edge bounds.)
                    if met && x == y {
                        let own = c.pc.point(s.clamp(e.t[0], e.t[1]));
                        if one(
                            sy,
                            &q,
                            &P2::new(own.x, own.y),
                            &e.curve.point(s),
                            4.0 * vtol,
                        ) {
                            return None;
                        }
                    }
                    let span = e.t[1] - e.t[0];
                    // (Not where the edge meets the other surface again, 27 mm along it.)
                    let (out, way) = e.curve.d1(s);
                    let far = (out - p).norm();
                    // (A crossing that comes to the edge at a small angle leaves by it far
                    // along: from as far off the edge as `p` is, that over the angle's sine.
                    // The point is where this crossing leaves if the crossing from `p` comes
                    // to it (`lean/Sweep/Stretch.lean`, `arc_subset_stretch`), however far:
                    // within a fixed reach alone, a glyph's crossing 74 mm long beside its
                    // edge was left 0.04 mm short of it, and parted nothing.)
                    let comes = || {
                        let sin = way
                            .try_normalize(tol::TINY)
                            .map_or(1.0, |w| w.cross(dir).norm());
                        x != y
                            && far * sin <= 4.0 * (d + vtol)
                            && slid(
                                (&shell.faces[x].surf, sy),
                                [qx, qy],
                                &out,
                                Some(*dir),
                                (close, vtol),
                            )
                            .0 <= vtol
                    };
                    if shown == Some(x) || shown == Some(y) {
                        let (py, ..) = sy.d1(q.x, q.y);
                        eprintln!(
                            "        edge {} of {x}: met {met} at {s:.6} of {:.6?}, {:.2e} off cell {y} at ({:.6} {:.6}) from ({:.6} {:.6}), box {:.5?}, {far:.2e} on",
                            c.edge,
                            e.t,
                            (out - py).norm(),
                            q.x,
                            q.y,
                            qy.x,
                            qy.y,
                            sy.param_box()
                        );
                    }
                    (met && s >= e.t[0] - 0.001 * span
                        && s <= e.t[1] + 0.001 * span
                        && (far <= reach || comes()))
                    .then_some((far, c, s, q))
                })
                .collect();
            // (An edge met past its own end is not met there: of two as near as the vertices
            // are told, the one met within its extent is the one left by. At a corner a cell's
            // two edges were met 3e-6 mm apart, the nearer 7e-3 mm past its end.)
            let nearest = |of: &dyn Fn(&&(f64, &Coedge, f64, P2)) -> bool| {
                (found.iter())
                    .filter(of)
                    .min_by(|a, z| a.0.total_cmp(&z.0))
                    .copied()
            };
            let met = nearest(&|_| true).map(|first| {
                nearest(&|m| {
                    let t = shell.edges[m.1.edge].t;
                    m.0 <= first.0 + vtol && m.2 >= t[0] && m.2 <= t[1]
                })
                .unwrap_or(first)
            });
            if shown == Some(x) || shown == Some(y) {
                eprintln!(
                    "      out of cell {x} by {y} at {p:.4?}: its edges near {:.6?}, met {:.6?}",
                    near.iter()
                        .take(4)
                        .map(|n| (n.0, n.1.edge, face_edges[y].contains(&n.1.edge)))
                        .collect::<Vec<_>>(),
                    met.as_ref().map(|m| (m.0, m.1.edge, m.2, m.3))
                );
            }
            let Some((_, c, s, q)) = met else {
                // (Where the two surfaces touch at a corner of both cells no edge meets
                // the other surface by the solve: the crossing ends at that corner.)
                return near
                    .iter()
                    .take_while(|n| n.0 <= 0.25 * h)
                    .flat_map(|&(_, c, _)| [(c, 0), (c, 1)])
                    .filter_map(|(c, k)| {
                        let e = &shell.edges[c.edge];
                        let at = shell.verts[e.v[k]].p;
                        let far = (at - p).norm();
                        (far <= 0.25 * h).then_some(())?;
                        let (u, v) = corner_on(y, e.v[k], &qy)?;
                        let on = c.pc.point(e.t[k]);
                        Some((far, at, e.v[k], P2::new(on.x, on.y), P2::new(u, v)))
                    })
                    .min_by(|a, z| a.0.total_cmp(&z.0))
                    .map(|(_, at, v, on, other)| (at, At::Vertex(v), on, other));
            };
            let e = &shell.edges[c.edge];
            let (at, edge_dir) = e.curve.d1(s);
            // (A crossing that leaves nearly along the edge leaves it anywhere within the
            // fit's error over the angle between them: at the vertex there, if one is.)
            let angle = dir
                .cross(&edge_dir.try_normalize(tol::TINY).unwrap_or(*dir))
                .norm();
            // (That error and no more: at 8e-4 of a turn a crossing was ended at a vertex it
            // passed 6e-5 mm off, 0.07 mm before the edge the next cell's takes it up at.)
            let mut reach = (2.0 * (fit + close) / angle.max(tol::TINY))
                .max(4.0 * vtol)
                .min(0.25 * h);
            // (Where the two surfaces touch the crossing has no place of its own: it ends
            // at the vertex they touch at.)
            let on = c.pc.point(s);
            if along(&shell.faces[x].surf, sy, &P2::new(on.x, on.y), &q).is_none() {
                reach = 0.25 * h;
            }
            // (An edge the two cells share has both its ends for corners of both: that says
            // nothing of where on it they come together, and the crossing ends where it does.)
            let shared = x != y && face_edges[y].contains(&c.edge);
            if shared {
                reach = 4.0 * vtol;
            }
            for k in 0..2 {
                let past = if k == 0 { s <= e.t[0] } else { s >= e.t[1] };
                // (A corner of the other cell too is a point of both surfaces: the
                // crossing that leaves beside it runs through it.)
                let both = !shared && corner_on(y, e.v[k], &q).is_some();
                let reach = if both { 0.25 * h } else { reach };
                // (From as far as a step where the crossing is headed for it.)
                let to = shell.verts[e.v[k]].p - at;
                // (As nearly as a step counts for straight: 7° off it a crossing was sent
                // 0.29 mm past the edge it went on over.)
                let headed = both && to.norm() <= h && to.cross(dir).norm() <= 0.02 * to.norm();
                // (Not to a corner off the other cell's sheet, nor, from a point within that
                // cell, to one outside it: the crossing goes on there, over an edge of that
                // cell's it would have missed.)
                let held = || {
                    let p = shell.verts[e.v[k]].p;
                    let (u, v) = sy.project(&p, Some((q.x, q.y)));
                    let outside = || {
                        !face_edges[y].iter().any(|&o| {
                            let o = &shell.edges[o];
                            !o.degenerate
                                && (o.curve.point(o.curve.closest(&p, o.t[0], o.t[1])) - p).norm()
                                    <= vtol
                        })
                    };
                    x == y
                        || (sy.eval(u, v) - p).norm() <= vtol
                            && (!within(&polys[y], &q)
                                || within(&polys[y], &P2::new(u, v))
                                || !outside())
                };
                if past || headed || (to.norm() <= reach && (to.norm() <= vtol || held())) {
                    let on = c.pc.point(e.t[k]);
                    let p = shell.verts[e.v[k]].p;
                    // (The other cell's own corner there, where it has one: beside a fold
                    // of its sheet the nearest point of it may be on the other layer.)
                    // (Once it ends there, whichever layer its own place was on: its cut is
                    // joined to the cell's boundary at that corner.)
                    let foot = sy.project(&p, Some((q.x, q.y)));
                    let (u, v) = corner_of(y, e.v[k])
                        .filter(|_| (sy.eval(foot.0, foot.1) - p).norm() <= vtol)
                        .unwrap_or(foot);
                    return Some((p, At::Vertex(e.v[k]), P2::new(on.x, on.y), P2::new(u, v)));
                }
            }
            // Where the other face's boundary passes there too, the two meet at a vertex
            // (two of a face's curves that touch at one run together a little way).
            let edges_y = || {
                shell.faces[y]
                    .loops
                    .iter()
                    .flatten()
                    .map(|c| &shell.edges[c.edge])
                    .filter(|e| !e.degenerate)
            };
            let on_both = edges_y().any(|e| {
                let s = e.curve.closest(&at, e.t[0], e.t[1]);
                (e.curve.point(s) - at).norm() <= 4.0 * vtol
            });
            if on_both {
                for k in 0..2 {
                    let p = shell.verts[e.v[k]].p;
                    if (p - at).norm() <= 64.0 * vtol && edges_y().any(|o| o.v.contains(&e.v[k])) {
                        let on = c.pc.point(e.t[k]);
                        let (u, v) = sy.project(&p, Some((q.x, q.y)));
                        return Some((p, At::Vertex(e.v[k]), P2::new(on.x, on.y), P2::new(u, v)));
                    }
                }
            }
            let on = c.pc.point(s);
            Some((at, At::Edge(c.edge, s), P2::new(on.x, on.y), q))
        };
        // Where the crossing of cells f and g that sets out from `p` (at `q` in each) the way
        // `dir` ends, where it is shorter than a step: the nearest other point within a step
        // at which an edge of either meets the other within it, the straight way there in f's
        // parameters within the slack of both sheets (`lean/Sweep/Fold.lean`, `bridge_near`:
        // as near the crossing as the body is told). True where the edge is f's.
        type Exit = (P3, At, P2, P2);
        let short_way = |f: usize,
                         g: usize,
                         p: &P3,
                         q: [P2; 2],
                         dir: &V3|
         -> Option<(bool, Exit)> {
            let mut best: Option<(f64, bool, Exit)> = None;
            for (x, y, qx, qy, on_f) in [(f, g, q[0], q[1], true), (g, f, q[1], q[0], false)] {
                let (sx, sy) = (&shell.faces[x].surf, &shell.faces[y].surf);
                for c in shell.faces[x].loops.iter().flatten() {
                    let e = &shell.edges[c.edge];
                    if e.degenerate || face_edges[y].contains(&c.edge) {
                        continue;
                    }
                    let (mut s, mut to) = (e.curve.closest(p, e.t[0], e.t[1]), qy);
                    if (e.curve.point(s) - p).norm() > h {
                        continue;
                    }
                    let mut met = false;
                    for _ in 0..24 {
                        let (pc, dc) = e.curve.d1(s);
                        let (py, yu, yv) = sy.d1(to.x, to.y);
                        let r = pc - py;
                        if r.norm() <= close {
                            met = true;
                            break;
                        }
                        let j = nalgebra::Matrix3::from_columns(&[dc, -yu, -yv]);
                        let Some(j) = j.try_inverse() else { break };
                        let step = j * r;
                        s -= step[0];
                        to -= V2::new(step[1], step[2]);
                    }
                    let at = e.curve.point(s);
                    let far = (at - p).norm();
                    if !met
                        || s < e.t[0]
                        || s > e.t[1]
                        || far <= vtol
                        || far > h
                        || (at - p).dot(dir) <= 0.0
                        || !within(&polys[y], &to)
                        || best.as_ref().is_some_and(|b| b.0 <= far)
                    {
                        continue;
                    }
                    let on = c.pc.point(s);
                    let on = P2::new(on.x, on.y);
                    let straight = (0..=8).all(|k| {
                        let w = k as f64 / 8.0;
                        let (a, z) = (qx + (on - qx) * w, qy + (to - qy) * w);
                        let a = sx.eval(a.x, a.y);
                        let (u, v) = sy.project(&a, Some((z.x, z.y)));
                        let inner = (1..8).contains(&k);
                        (sy.eval(u, v) - a).norm() <= self.slack
                            && (!inner
                                || within(&polys[x], &(qx + (on - qx) * w))
                                    && within(&polys[y], &P2::new(u, v)))
                    });
                    if shown == Some(f) || shown == Some(g) {
                        eprintln!(
                            "      cells {f} and {g}: from {p:.5?} no step on, and edge {} of {x} meets {y} {far:.2e} on at {at:.5?}; straight there {straight}",
                            c.edge
                        );
                    }
                    if straight {
                        best = Some((far, on_f, (at, At::Edge(c.edge, s), on, to)));
                    }
                }
            }
            best.map(|b| (b.1, b.2))
        };
        // (`CADRS_SWEEP_DEBUG`: the cells whose outline is open at a corner, one edge's end
        // another vertex than the next one's start.)
        if debug {
            let mut open: Vec<(f64, usize, usize, usize)> = Vec::new();
            for (fi, f) in shell.faces.iter().enumerate() {
                for l in &f.loops {
                    for (k, c) in l.iter().enumerate() {
                        let z = &l[(k + 1) % l.len()];
                        let a = shell.edges[c.edge].v[c.fwd as usize];
                        let b = shell.edges[z.edge].v[!z.fwd as usize];
                        if a != b {
                            let far = (shell.verts[a].p - shell.verts[b].p).norm();
                            open.push((far, fi, c.edge, z.edge));
                        }
                    }
                }
            }
            open.sort_by(|a, z| z.0.total_cmp(&a.0));
            eprintln!("  contact set: {} corners of cells open", open.len());
            for &(far, fi, e, z) in &open {
                let made = match &own[fi] {
                    contact::Own::Edge(e) => format!("the sweep of edge {e}"),
                    contact::Own::At(t, f) => format!("face {f} at {t}"),
                    contact::Own::Face(f)
                    | contact::Own::Solved { face: f, .. }
                    | contact::Own::Chord { face: f, .. } => format!("face {f}'s contact"),
                    contact::Own::Tilt(t) => format!("face {}'s contact over a plane", t.face),
                };
                let with = |e: usize| -> Vec<usize> {
                    (0..nf)
                        .filter(|&g| {
                            g != fi && shell.faces[g].loops.iter().flatten().any(|c| c.edge == e)
                        })
                        .collect()
                };
                let end = |e: usize, last: bool| {
                    let c = shell.faces[fi].loops.iter().flatten().find(|c| c.edge == e);
                    c.map(|c| {
                        let x = &shell.edges[e];
                        let t = x.t[(c.fwd == last) as usize];
                        (x.curve.point(t), c.pc.point(t).xy())
                    })
                };
                eprintln!(
                    "    cell {fi} ({made}): {far:.2e} from the end of edge {e} with {:?}, {:.5?}, to the start of edge {z} with {:?}, {:.5?}",
                    with(e),
                    end(e, true),
                    with(z),
                    end(z, false)
                );
            }
        }
        let edge_faces = shell.edge_faces();
        // Each vertex's cells, with the coedge and the end of it that is there.
        let mut vert_faces: HashMap<usize, Vec<(usize, &Coedge, usize)>> = HashMap::new();
        for (fi, f) in shell.faces.iter().enumerate() {
            for c in f.loops.iter().flatten() {
                for (k, &v) in shell.edges[c.edge].v.iter().enumerate() {
                    let at = vert_faces.entry(v).or_default();
                    if !at.iter().any(|a| a.0 == fi) {
                        at.push((fi, c, k));
                    }
                }
            }
        }
        let mut vert_edges: HashMap<usize, Vec<usize>> = HashMap::new();
        for (e, ed) in shell.edges.iter().enumerate().filter(|e| !e.1.degenerate) {
            for v in ed.v {
                vert_edges.entry(v).or_default().push(e);
            }
        }
        // Whether p, at q in a cell, is at its edge e: within the vertices' tolerance of it in
        // space, and on the layer of the cell's sheet that the edge is on. (A sheet that crosses
        // itself at its own edge has another layer there: the crossing with that one goes on
        // into the cell beyond the edge, and passed for the edge the two cells share.)
        let at_edge = |face: usize, e: usize, q: &P2, p: &P3| {
            let ed = &shell.edges[e];
            if ed.degenerate {
                return false;
            }
            let s = ed.curve.closest(p, ed.t[0], ed.t[1]);
            (ed.curve.point(s) - p).norm() <= 4.0 * vtol
                && (shell.faces[face].loops.iter().flatten())
                    .filter(|c| c.edge == e)
                    .any(|c| {
                        let on = c.pc.point(s);
                        let on = P2::new(on.x, on.y);
                        one(&shell.faces[face].surf, q, &on, p, 8.0 * vtol)
                    })
        };
        // The edges already taken for a cut of a cell they lie in.
        let mut laid: std::collections::HashSet<(usize, usize)> = Default::default();
        let mut traces: Vec<Trace> = Vec::new();
        // Crossings that came across an edge to where the cell beyond joins the other cell:
        // (where, the edge come across, the edge the two share, its parameter there, the
        // other cell).
        let mut reached: Vec<(P3, usize, usize, f64, usize)> = Vec::new();
        let mut on_face: Vec<Vec<(usize, usize)>> = vec![Vec::new(); nf];
        let (mut seeds, mut lost, mut open, mut sunken) = (0, 0, 0, 0);
        let mut hugging = 0;
        let mut jobs_why: std::collections::BTreeMap<&str, usize> = Default::default();
        // An edge from a corner a crossing ends at that lies in the other cell is a cut of it: a
        // contact folded back over its neighbour lies in it, and the cell beyond the fold
        // starts along that edge.
        type Taken = std::collections::HashSet<(usize, usize)>;
        let lay = |&(v, y, qy): &(usize, usize, P2),
                   laid: &mut Taken,
                   nodes: &mut Vec<(P3, At)>,
                   on_face: &mut Vec<Vec<(usize, usize)>>,
                   traces: &mut Vec<Trace>| {
            let sy = &shell.faces[y].surf;
            for &e in vert_edges.get(&v).into_iter().flatten() {
                let ed = &shell.edges[e];
                if face_edges[y].contains(&e) || !laid.insert((e, y)) {
                    continue;
                }
                let Some((n, c)) = edge_faces[e].iter().find_map(|&n| {
                    let c = shell.faces[n]
                        .loops
                        .iter()
                        .flatten()
                        .find(|c| c.edge == e)?;
                    (n != y).then_some((n, c))
                }) else {
                    continue;
                };
                let from_start = ed.v[0] == v;
                let mut hint = (qy.x, qy.y);
                let run: Vec<(P2, P2, P3)> = (0..=16)
                    .map(|k| {
                        let k = if from_start { k } else { 16 - k };
                        let t = ed.t[0] + (ed.t[1] - ed.t[0]) * k as f64 / 16.0;
                        let (p, on) = (ed.curve.point(t), c.pc.point(t));
                        hint = sy.project(&p, Some(hint));
                        (P2::new(on.x, on.y), P2::new(hint.0, hint.1), p)
                    })
                    .collect();
                let lies = run
                    .iter()
                    .all(|r| (sy.eval(r.1.x, r.1.y) - r.2).norm() <= 4.0 * vtol)
                    && run[1..3].iter().all(|r| within(&polys[y], &r.1));
                if !lies {
                    continue;
                }
                let ends = [
                    node_at(nodes, vtol, run[0].2, At::Vertex(v)),
                    node_at(
                        nodes,
                        vtol,
                        run[16].2,
                        At::Vertex(ed.v[from_start as usize]),
                    ),
                ];
                if shown == Some(n) || shown == Some(y) {
                    eprintln!(
                        "    edge {e} of cell {n} lies in cell {y} from vertex {v}: a cut of it"
                    );
                }
                on_face[n].push((traces.len(), 0));
                on_face[y].push((traces.len(), 1));
                traces.push(Trace {
                    f: [n, y],
                    q: [
                        run.iter().map(|r| r.0).collect(),
                        run.iter().map(|r| r.1).collect(),
                    ],
                    p: run.iter().map(|r| r.2).collect(),
                    ends,
                    cuts: Vec::new(),
                    dead: false,
                });
            }
        };
        // The corners a crossing ends at that the body holds.
        let mut held_corners: Vec<(usize, usize, P2)> = Vec::new();
        let mut short = 0;
        let mut folds_seen = 0;
        let why = std::cell::RefCell::new(std::collections::BTreeMap::<&str, usize>::new());
        let mut lost_on = vec![0usize; nf];
        type Why = std::collections::BTreeMap<&'static str, usize>;
        // The crossings' starts, by halving the cells ([`super::cross`]).
        let floors = std::sync::Mutex::new(HashMap::<(usize, usize), usize>::new());
        let lines: Vec<std::sync::OnceLock<(Vec<P3>, f64)>> =
            shell.edges.iter().map(|_| Default::default()).collect();
        let again = seen.flat.filter(|_| seen.starts.is_some());
        let cells_of = super::cross::Cells {
            among: again.is_some().then_some(&seen.among),
            flat: again.unwrap_or(super::cross::touching()),
            shell,
            polys: &polys,
            boxes: &boxes,
            live: &live,
            theta: &layer,
            depth: &|p: &P3, need: f64, first: Option<usize>, walk: bool| {
                self.held_deeper(p, need, first, walk)
            },
            sunk: &|fa: usize, g: usize, qf: &P2, qg: &P2, p: &P3, first: Option<f64>| {
                self.sunk_from(p, &owns_at(fa, g, qf, qg), first)
            },
            face_edges: &face_edges,
            lines: &lines,
            floors: debug.then_some(&floors),
            fit,
            close,
            vtol,
        };
        let replayed = match &seen.kept {
            Some(file) if again.is_none() => super::replay::read_starts(file),
            _ => None,
        }
        .filter(|s| s.len() == nf);
        let (starts, tally) = match replayed {
            Some(starts) => (starts, Default::default()),
            None => {
                let found = cells_of.starts();
                if let Some(file) = seen.kept.as_ref().filter(|_| again.is_none()) {
                    super::replay::write_starts(file, &found.0)?;
                }
                found
            }
        };
        let starts = match seen.starts.take() {
            Some(mut had) => {
                for (had, more) in had.iter_mut().zip(starts) {
                    had.extend(more);
                }
                had
            }
            None => starts,
        };
        seen.starts = Some(starts.clone());
        let passes: Vec<(Vec<super::cross::Start>, Why, usize)> = starts
            .into_iter()
            .map(|starts| {
                let seen = starts.len();
                (starts, Why::new(), seen)
            })
            .collect();
        if debug {
            eprintln!(
                "  crossings: {} starts on creases by halving, by {:.1} s: {tally:?}",
                passes.iter().map(|p| p.2).sum::<usize>(),
                t0.elapsed().as_secs_f64()
            );
            let mut most: Vec<((usize, usize), usize)> = floors
                .lock()
                .map(|mut f| f.drain().collect())
                .unwrap_or_default();
            most.sort_by_key(|&(pair, n)| (std::cmp::Reverse(n), pair));
            most.truncate(12);
            eprintln!("  crossings: the pairs of cells not told at the fit most often: {most:?}");
        }
        for fi in 0..nf {
            seeds += passes[fi].2;
            lost += passes[fi].2 - passes[fi].0.len();
            lost_on[fi] += passes[fi].2 - passes[fi].0.len();
            for (w, n) in &passes[fi].1 {
                *why.borrow_mut().entry(*w).or_default() += n;
            }
            for &(_, g0, qf, qg, p) in &passes[fi].0 {
                // (A crossing with that face already traced through here.)
                if traced(shell, &traces, &on_face[fi], g0, &p, (close, vtol)) {
                    continue;
                }
                let first = (g0, qf, qg, p);
                // The crossing there, then on across each edge it leaves a face by.
                let mut jobs = std::collections::VecDeque::from([(
                    fi, first.0, first.1, first.2, first.3, None, None, false,
                )]);
                // Until none is left (`lean/Sweep/Follow.lean`, `followed_of_none_waiting`), one
                // like another before it passed over: a trace is told by its start alone. (A
                // limit on their number left crossings of small cells, many about a corner,
                // half followed: `lost_of_waiting`.)
                let mut followed: std::collections::HashSet<(
                    (usize, usize),
                    [u64; 7],
                    Option<[u64; 3]>,
                    Option<usize>,
                    bool,
                )> = Default::default();
                while let Some((fa, g, qf0, qg0, p0, came, entry, crossing)) = jobs.pop_front() {
                    let at = [qf0.x, qf0.y, qg0.x, qg0.y, p0.x, p0.y, p0.z].map(f64::to_bits);
                    let by = came.map(|d: V3| [d.x, d.y, d.z].map(f64::to_bits));
                    if !followed.insert(((fa, g), at, by, entry, crossing)) {
                        *jobs_why.entry("followed already").or_default() += 1;
                        continue;
                    }
                    // Corners a crossing ended at within the other cell: (vertex, that cell,
                    // the corner in its parameters).
                    let mut corners: Vec<(usize, usize, P2)> = Vec::new();
                    let sf = &shell.faces[fa].surf;
                    let flat = again
                        .filter(|_| seen.among.contains(&fa) && seen.among.contains(&g))
                        .unwrap_or(super::cross::touching());
                    let along = |sf: &Surface, sg: &Surface, qf: &P2, qg: &P2| {
                        super::cross::along_over(flat, sf, sg, qf, qg)
                    };
                    // (Two faces meet along an edge they share: no crossing. Nor is one
                    // beside an edge they touch along, nearer it than the sheets' fit can
                    // tell: two that part as the square of the way from the edge cross,
                    // by the fit's error, where their angle times that way is twice it.)
                    let beside = match fa == g {
                        // (One sheet's one point: no crossing of it with itself.)
                        true => one(sf, &qf0, &qg0, &p0, 4.0 * vtol),
                        false => face_edges[fa]
                            .iter()
                            .filter(|e| face_edges[g].contains(e))
                            .any(|&e| at_edge(fa, e, &qf0, &p0) && at_edge(g, e, &qg0, &p0)),
                    };
                    if shown == Some(fa) || shown == Some(g) {
                        eprintln!(
                            "    job: cells {fa} and {g} at {p0:.4?}, on a shared edge {beside}"
                        );
                        for &e in face_edges[fa].iter().filter(|e| face_edges[g].contains(e)) {
                            let ed = &shell.edges[e];
                            let s = ed.curve.closest(&p0, ed.t[0], ed.t[1]);
                            eprintln!(
                                "      shared edge {e} over {:?}: nearest at {s:.4}, {:.2e} away; its ends {:.2e} and {:.2e} away",
                                ed.t,
                                (ed.curve.point(s) - p0).norm(),
                                (shell.verts[ed.v[0]].p - p0).norm(),
                                (shell.verts[ed.v[1]].p - p0).norm()
                            );
                        }
                    }
                    if beside {
                        // Come across an edge to where this cell and the other join, the
                        // crossing ends on their edge too: ending on the one it came
                        // across alone, a hair within the other cell, its cut there hung
                        // loose and was pruned whole (a contact crossing itself beside
                        // the point it does so from: a roof's cell stayed whole, bare and
                        // covered, and was dropped).
                        if let Some(by) = entry {
                            for &e in face_edges[fa]
                                .iter()
                                .filter(|&&e| e != by && face_edges[g].contains(&e))
                            {
                                let ed = &shell.edges[e];
                                let s = ed.curve.closest(&p0, ed.t[0], ed.t[1]);
                                let ends = ed.v.map(|v| (shell.verts[v].p - p0).norm());
                                if !ed.degenerate
                                    && (ed.curve.point(s) - p0).norm() <= 4.0 * vtol
                                    && ends.iter().all(|d| *d > 4.0 * vtol)
                                {
                                    reached.push((p0, by, e, s, g));
                                }
                            }
                        }
                        *jobs_why.entry("on a shared edge").or_default() += 1;
                        continue;
                    }
                    // (A seed brought onto the crossing outside a cell traces nothing, and its
                    // one point there would pass for the crossing traced in from a neighbour.)
                    if came.is_none() && !(within(&polys[fa], &qf0) && within(&polys[g], &qg0)) {
                        *jobs_why.entry("off a cell at the start").or_default() += 1;
                        continue;
                    }
                    // (The two touch here at one point alone, and were found to before.)
                    if on_face[fa].iter().any(|&(t, slot)| {
                        let tr = &traces[t];
                        tr.dead
                            && tr.f[1 - slot] == g
                            && tr.p.iter().all(|p| (p - p0).norm() <= close)
                    }) {
                        *jobs_why.entry("one point, found already").or_default() += 1;
                        continue;
                    }
                    // (The crossing may be traced already, from a seed off it.)
                    if traced(shell, &traces, &on_face[fa], g, &p0, (close, vtol)) {
                        *jobs_why.entry("traced already").or_default() += 1;
                        if shown == Some(fa) || shown == Some(g) {
                            eprintln!("      traced already");
                        }
                        continue;
                    }
                    let sg = &shell.faces[g].surf;
                    // The vertices two cells of one edge's sweep touch at, in each cell's
                    // parameters: their crossing ends at one (the edge slides along
                    // itself there, and its sweep either side comes together).
                    let corner_in = |at: &[(usize, &Coedge, usize)], x: usize| {
                        at.iter().find(|a| a.0 == x).map(|a| {
                            let q = a.1.pc.point(shell.edges[a.1.edge].t[a.2]);
                            P2::new(q.x, q.y)
                        })
                    };
                    let one_edge = matches!(
                        (&own[fa], &own[g]),
                        (contact::Own::Edge(a), contact::Own::Edge(z)) if a == z
                    );
                    // (And the corners at which any two cells' sheets touch: two edges'
                    // sweeps both hold the path of the vertex the edges share and touch
                    // where one of them ends on it, and their crossing ends there; a step
                    // of 1 mm past that corner came down on the path 2.7 mm along, and
                    // the crossing was sent back to its start as the nearest edge the
                    // other sheet meets.)
                    let mut touch: Vec<(usize, P2, P2)> = vert_faces
                        .iter()
                        .filter(|_| fa != g)
                        .filter_map(|(&v, at)| Some((v, corner_in(at, fa)?, corner_in(at, g)?)))
                        .filter(|t| one_edge || along(sf, sg, &t.1, &t.2).is_none())
                        .collect();
                    touch.sort_by_key(|t| t.0);
                    // Each way along it to where it leaves a face.
                    let mut ways: Vec<(Vec<(P2, P2, P3)>, usize)> = Vec::new();
                    let mut closed = false;
                    for way in [1.0, -1.0] {
                        if closed {
                            break;
                        }
                        let mut run: Vec<(P2, P2, P3)> = Vec::new();
                        let (mut qf, mut qg, mut p) = (qf0, qg0, p0);
                        // (Where the faces touch at the start, a crossing that came
                        // here across an edge goes on the way it came.)
                        // Across a crease the crossing turns, by a right angle at a square
                        // one, and the way on is the one into this cell: by the way it came
                        // the side was chance, and beside the edge it came in by the 2e-3 mm
                        // it ran out of the cell passed for a crossing (the plate's sliver).
                        let onward = |t: &V3, d: &V3| {
                            let into = |sign: f64| {
                                step_of(sf, &qf0, t).is_some_and(|df| {
                                    within(&polys[fa], &(qf0 + df * (sign * 0.1 * h)))
                                })
                            };
                            match (into(1.0), into(-1.0)) {
                                (true, false) if t.dot(d).abs() < 0.5 => 1.0,
                                (false, true) if t.dot(d).abs() < 0.5 => -1.0,
                                _ if t.dot(d) < 0.0 => -1.0,
                                _ => 1.0,
                            }
                        };
                        let mut dir = match (along(sf, sg, &qf, &qg), came) {
                            (Some(t), Some(d)) => t * (onward(&t, &d) * way),
                            (Some(t), None) => t * way,
                            (None, Some(d)) if way > 0.0 && !crossing => d,
                            _ => continue,
                        };
                        // (Which way along the two normals' cross product it goes. That is
                        // nowhere zero on it but where the two sheets touch, so it keeps to
                        // one side of the way (`lean/Sweep/Follow.lean`, `way_kept`), however
                        // sharply the crossing turns: by the nearer to the last step's it
                        // was sent back from a turn of 108° within 0.02 mm. A sheet with
                        // itself has its two layers in either order, and goes by that.)
                        let mut side = along(sf, sg, &qf, &qg)
                            .filter(|_| fa != g)
                            .map(|t| t.dot(&dir).signum());
                        let mut end = None;
                        let mut touching = 0;
                        let mut left = false;
                        let mut pinch: Option<(usize, P2, P2)> = None;
                        // (A step as long as the crossing's turning allows, to an eighth of
                        // the smaller cell: at one length a glyph's crossings of a
                        // hundred times its size ended at their four thousandth point.)
                        let longest = (0.125 * cover[fa].1.diagonal().min(cover[g].1.diagonal()))
                            .clamp(h, 64.0 * h);
                        let mut stride = h;
                        for n in 0..4000 {
                            // (Of two edges' sweeps only a corner straight ahead, as nearly
                            // as a step counts for straight: the band's crossing left a
                            // rim 6° off its line to the corner 0.34 mm along that rim.)
                            // (Nor one the crossing passes outside the cells: followed on
                            // towards it, it is past an edge of one of them before. Two
                            // sheets no two ways apart there cross along one curve, and
                            // that cell was cut by it twice, to the corner and to the edge.)
                            let past = |to: &V3| {
                                (1..4).any(|k| {
                                    let len = to.norm() * 0.25 * k as f64;
                                    let on = step_of(sf, &qf, &dir).zip(step_of(sg, &qg, &dir));
                                    on.and_then(|(df, dg)| {
                                        let (mut nq, mut ng) = (qf + df * len, qg + dg * len);
                                        let np = onto(sf, sg, &mut nq, &mut ng, close)?;
                                        ((np - (p + dir * len)).norm() <= 0.25 * len)
                                            .then_some((nq, ng, np))
                                    })
                                    .is_some_and(
                                        |(nq, ng, np)| {
                                            [(fa, nq), (g, ng)].into_iter().any(|(x, q)| {
                                                !within(&polys[x], &q)
                                                    && face_edges[x].iter().all(|&e| {
                                                        let e = &shell.edges[e];
                                                        let s =
                                                            e.curve.closest(&np, e.t[0], e.t[1]);
                                                        e.degenerate
                                                            || (e.curve.point(s) - np).norm()
                                                                > 4.0 * vtol
                                                    })
                                            })
                                        },
                                    )
                                })
                            };
                            pinch = touch.iter().copied().find(|t| {
                                let to = shell.verts[t.0].p - p;
                                to.norm() <= 1.5 * h
                                    && to.dot(&dir) > 0.0
                                    && (one_edge || to.cross(&dir).norm() <= 0.02 * to.norm())
                                    && !past(&to)
                            });
                            if pinch.is_some() {
                                break;
                            }
                            let mut tried = None;
                            let mut len = if one_edge && !touch.is_empty() {
                                h
                            } else {
                                // (Towards a corner ahead by a step short of it, then by
                                // halves: a crossing through it aims at it ever nearer.)
                                touch
                                    .iter()
                                    .map(|t| shell.verts[t.0].p - p)
                                    .filter(|to| {
                                        to.norm() > 0.1 * h
                                            && to.dot(&dir) > 0.0
                                            && to.cross(&dir).norm() <= 0.25 * to.norm()
                                    })
                                    .fold(stride, |len, to| {
                                        len.min((to.norm() - h).max(0.5 * to.norm()))
                                    })
                            };
                            // (A sheet's crossing with itself by steps as short as its two
                            // layers are near: a longer one is brought onto one point of
                            // the sheet, twice.)
                            // (And any crossing by steps as short as it turns in: to a few of the
                            // vertices' tolerance, nearer than which two points are one.)
                            let least = if fa == g { 0.125 * vtol } else { 4.0 * vtol };
                            for _ in 0..24 {
                                if len < least {
                                    break;
                                }
                                let (Some(df), Some(dg)) =
                                    (step_of(sf, &qf, &dir), step_of(sg, &qg, &dir))
                                else {
                                    break;
                                };
                                let (mut nf_, mut ng) = (qf + df * len, qg + dg * len);
                                // (A longer step is brought no farther onto the crossing
                                // than a quarter of itself: past that it may be another
                                // stretch of it.)
                                let aimed = (len > h).then(|| {
                                    nalgebra::center(&sf.eval(nf_.x, nf_.y), &sg.eval(ng.x, ng.y))
                                });
                                // (Nor onto the stretch a sharp bend of a sheet turns it
                                // back by: stepping on from there it came back to this
                                // one, and so on to and fro.)
                                let found = onto(sf, sg, &mut nf_, &mut ng, close);
                                if fa == g && found.is_some() {
                                    layered(span_of(fa), (&qf, &qg), &mut nf_, &mut ng);
                                }
                                if let Some(np) = found
                                    && (np - p).norm() <= 2.0 * len
                                    && (np - p).dot(&dir) > 0.0
                                    && aimed.is_none_or(|a| (np - a).norm() <= 0.25 * len)
                                    && along(sf, sg, &nf_, &ng).is_none_or(|t| match side {
                                        Some(side) => side * t.dot(&dir) >= 0.5,
                                        None => t.dot(&dir).abs() >= 0.5,
                                    })
                                    // (Nor onto one point of a sheet, twice.)
                                    && !(fa == g && same(sf, &nf_, &ng, close))
                                    // (Nor onto a layer that has folded in: its crossing
                                    // is another, and bounds nothing.)
                                    && is_open(fa, &nf_)
                                    && is_open(g, &ng)
                                {
                                    tried = Some((nf_, ng, np));
                                    break;
                                }
                                len *= 0.5;
                            }
                            // (Beside the edge it came in by, the face's polygon
                            // can't tell which side a point is on; back the way it
                            // came it is out of the face.)
                            let outside = |nq: &P2, ng: &P2| {
                                // (Only by the cell's own parameters: its sheet carried
                                // on four boxes past them ran back along that edge.)
                                let (lo, hi) = boxes[fa];
                                let margin = (hi - lo) * 0.05;
                                let by = (lo - margin, hi + margin);
                                let beside = (0..2).all(|k| nq[k] >= by.0[k] && nq[k] <= by.1[k]);
                                let entering = || {
                                    way > 0.0
                                        && beside
                                        && entry.is_some_and(|e: usize| {
                                            let e = &shell.edges[e];
                                            let x = sf.eval(nq.x, nq.y);
                                            let s = e.curve.closest(&x, e.t[0], e.t[1]);
                                            (e.curve.point(s) - x).norm() <= 0.02 * h
                                        })
                                };
                                [
                                    !within(&polys[fa], nq) && !entering(),
                                    !within(&polys[g], ng),
                                ]
                            };
                            // (No point of both a step on, within a step of a face's
                            // edge: the crossing has come to that edge, along which the
                            // two touch or the face's sheet has no way across.)
                            let mut fell = None;
                            if tried.is_none() && fa != g {
                                let near = |x: usize| {
                                    face_edges[x].iter().any(|&e| {
                                        let e = &shell.edges[e];
                                        !e.degenerate
                                            && (e.curve.point(e.curve.closest(&p, e.t[0], e.t[1]))
                                                - p)
                                                .norm()
                                                <= h
                                    })
                                };
                                fell = Some([near(fa), near(g)]).filter(|o| o[0] || o[1]);
                            }
                            let Some((mut nq, mut ng, mut np)) =
                                tried.or(fell.map(|_| (qf, qg, p)))
                            else {
                                break;
                            };
                            // A sheet's crossing with itself ends where its two layers
                            // come together.
                            if fa == g
                                && along(sf, sg, &nq, &ng).is_none()
                                && one(sf, &nq, &ng, &np, 4.0 * vtol)
                            {
                                run.push((nq, ng, np));
                                (qf, qg, p) = (nq, ng, np);
                                break;
                            }
                            if fell.is_some() {
                                len = 0.0;
                            }
                            let mut out = fell.unwrap_or_else(|| outside(&nq, &ng));
                            if out[0] || out[1] {
                                // The step halved down to where it leaves: an edge that
                                // lies in the other surface gives the solve no point
                                // of its own.
                                let (mut lo, mut hi) = (0.0, len);
                                let mut last = (len > 0.0).then_some((qf, qg, p));
                                for _ in 0..40 {
                                    if hi - lo <= 0.25 * vtol {
                                        break;
                                    }
                                    let mid = 0.5 * (lo + hi);
                                    let (Some(df), Some(dg)) =
                                        (step_of(sf, &qf, &dir), step_of(sg, &qg, &dir))
                                    else {
                                        break;
                                    };
                                    let (mut mf, mut mg) = (qf + df * mid, qg + dg * mid);
                                    // (No point of both there: farther than the crossing
                                    // is followed by one step.)
                                    let Some(mp) = onto(sf, sg, &mut mf, &mut mg, close) else {
                                        hi = mid;
                                        continue;
                                    };
                                    if fa == g {
                                        layered(span_of(fa), (&qf, &qg), &mut mf, &mut mg);
                                    }
                                    let o = outside(&mf, &mg);
                                    if o[0] || o[1] {
                                        (hi, nq, ng, np, out) = (mid, mf, mg, mp, o);
                                    } else {
                                        (lo, last) = (mid, Some((mf, mg, mp)));
                                    }
                                }
                                // (The point it leaves from is the last within both where
                                // the first outside is no neighbour of it: the solve came
                                // down on another stretch.)
                                if let Some((mf, mg, mp)) = last
                                    && (np - mp).norm() > 4.0 * vtol
                                {
                                    (nq, ng, np) = (mf, mg, mp);
                                }
                                if shown == Some(fa) || shown == Some(g) {
                                    eprintln!(
                                        "      step {n}: out {out:?} (no step on: {fell:?}) at {:.3e} from the start, in the cells at ({:.5} {:.5}) and ({:.5} {:.5}), step {len:.3e}, dir {dir:.3?}, came {came:.3?}, along {:.3?}",
                                        (np - p0).norm(),
                                        nq.x,
                                        nq.y,
                                        ng.x,
                                        ng.y,
                                        along(sf, sg, &qf, &qg)
                                    );
                                }
                                // (Past both at one step: the face it leaves first,
                                // the one whose boundary it meets nearer, and before
                                // that the one it leaves at a corner of both: an edge
                                // from that corner met the other surface 0.12 mm along.)
                                let first = if out[0] && out[1] {
                                    let by = |x: usize, y: usize, qx: P2, qy: P2| {
                                        leave(x, y, &np, qx, qy, &dir).map_or(
                                            (false, f64::INFINITY),
                                            |e| {
                                                let corner = matches!(e.1, At::Vertex(v) if corner_of(y, v).is_some());
                                                (corner, (e.0 - p).norm())
                                            },
                                        )
                                    };
                                    let (a, z) = (by(fa, g, nq, ng), by(g, fa, ng, nq));
                                    if a.0 != z.0 { a.0 } else { a.1 <= z.1 }
                                } else {
                                    out[0]
                                };
                                let (x, y, qx, qy) = if first {
                                    (fa, g, nq, ng)
                                } else {
                                    (g, fa, ng, nq)
                                };
                                // (With no point of both a step on, only an edge within that
                                // step is one it has come to: else it has come to a fold, and
                                // ends there. One was sent back to the edge it came in by.)
                                let come =
                                    |e: &(P3, At, P2, P2)| fell.is_none() || (e.0 - np).norm() <= h;
                                // (Straight back where it set out from: the crossing is shorter
                                // than a step, and ends where either's boundary next meets
                                // the other.)
                                let mut gone = leave(x, y, &np, qx, qy, &dir).filter(come);
                                let (mut first, mut x, mut y) = (first, x, y);
                                let stuck = run.is_empty() && fa != g;
                                if stuck
                                    && gone.as_ref().is_some_and(|e| (e.0 - p0).norm() <= vtol)
                                    && let Some((on_f, e)) = short_way(fa, g, &p0, [qf0, qg0], &dir)
                                {
                                    first = on_f;
                                    (x, y) = if on_f { (fa, g) } else { (g, fa) };
                                    gone = Some(e);
                                }
                                end = gone.map(|(mut p, mut at, mut qx, mut qy)| {
                                            // A crossing passes an edge at one point. Where
                                            // the cell beyond's crossing with the other cell
                                            // already ends on this edge, no farther off than
                                            // the two cells' fits leave open (a fit over the
                                            // sine of the angle the sheets cross at), this
                                            // one ends at that node.
                                            if let At::Edge(e, s) = at
                                                && let Some(&beyond) =
                                                    edge_faces[e].iter().find(|&&f| f != x)
                                                && let Some(c) = shell.faces[x]
                                                    .loops
                                                    .iter()
                                                    .flatten()
                                                    .find(|c| c.edge == e)
                                            {
                                                let normal = |f: usize, q: &P2| {
                                                    let (_, u, v) = shell.faces[f].surf.d1(q.x, q.y);
                                                    u.cross(&v).try_normalize(tol::TINY)
                                                };
                                                let sin = normal(x, &qx)
                                                    .zip(normal(y, &qy))
                                                    .map_or(0.0, |(n, m)| n.cross(&m).norm());
                                                let slack = (vtol
                                                    + 2.0 * (fit + close) / sin.max(tol::TINY))
                                                .min(0.25 * h);
                                                // (An edge the two share is come to from as far off as it
                                                // is told from: the place along it is as much less sure as
                                                // the crossing runs along it, and the crossing that ends
                                                // there is the two cells' own, found from another start.)
                                                let shared = beyond == y && x != y;
                                                let slack = if shared {
                                                    let to = shell.edges[e].curve.d1(s).1;
                                                    let sin = to
                                                        .try_normalize(tol::TINY)
                                                        .map_or(1.0, |t| t.cross(&dir).norm());
                                                    slack
                                                        .max(4.0 * vtol / sin.max(tol::TINY))
                                                        .min(0.25 * h)
                                                } else {
                                                    slack
                                                };
                                                let met = on_face[if shared { x } else { beyond }]
                                                    .iter()
                                                    .filter(|&&(t, slot)| {
                                                        traces[t].f[1 - slot] == y
                                                            && traces[t].p.len() > 1
                                                    })
                                                    .flat_map(|&(t, slot)| {
                                                        let tr = &traces[t];
                                                        [(0, 0), (1, tr.p.len() - 1)].map(|(k, i)| {
                                                            (tr.ends[k], tr.q[1 - slot][i])
                                                        })
                                                    })
                                                    .filter_map(|(n, q)| {
                                                        let (on, to) = nodes[n];
                                                        let At::Edge(z, s) = to else {
                                                            return None;
                                                        };
                                                        let far = (on - p).norm();
                                                        (z == e && far <= slack)
                                                            .then_some((far, (q - qy).norm(), on, s, q))
                                                    })
                                                    .min_by(|a, z| {
                                                        a.0.total_cmp(&z.0).then(a.1.total_cmp(&z.1))
                                                    });
                                                if let Some((_, _, on, s, q)) = met {
                                                    let mine = c.pc.point(s);
                                                    (p, at, qx, qy) =
                                                        (on, At::Edge(e, s), P2::new(mine.x, mine.y), q);
                                                }
                                            }
                                            // On across the edge only where the crossing is
                                            // a crease there: one the body holds within
                                            // itself bounds nothing, and where it comes out
                                            // again it is found on its own.
                                            let crease = sunk_at(x, y, &qx, &qy, &p) <= 0.0;
                                            if !crease {
                                                sunken += 1;
                                            }
                                            // (On across the edge: the face beyond it there.)
                                            if shown == Some(x) || shown == Some(y) {
                                                eprintln!(
                                                    "      leaves cell {x} at {at:?}, its faces and whether live {:?}",
                                                    match at {
                                                        At::Edge(e, _) => edge_faces[e]
                                                            .iter()
                                                            .map(|&f| (f, live[f]))
                                                            .collect(),
                                                        _ => Vec::new(),
                                                    }
                                                );
                                            }
                                            if let At::Edge(e, s) = at
                                                && crease
                                                && let Some(&beyond) = edge_faces[e]
                                                    .iter()
                                                    // (Whether or not its nodes found it
                                                    // covered whole: a corner under the
                                                    // grid may not be.)
                                                    .find(|&&f| f != x)
                                                && let Some(c) = shell.faces[beyond]
                                                    .loops
                                                    .iter()
                                                    .flatten()
                                                    .find(|c| c.edge == e)
                                            {
                                                let on = c.pc.point(s);
                                                jobs.push_back((
                                                    beyond,
                                                    y,
                                                    P2::new(on.x, on.y),
                                                    qy,
                                                    p,
                                                    Some(dir),
                                                    Some(e),
                                                    false,
                                                ));
                                            }
                                            // (On past a corner: any of the cells round it
                                            // that the other cell crosses there.)
                                            if let At::Vertex(v) = at
                                                && !crease
                                            {
                                                held_corners.push((v, y, qy));
                                            }
                                            if let At::Vertex(v) = at
                                                && crease
                                            {
                                                corners.push((v, y, qy));
                                                for &(beyond, c, k) in vert_faces
                                                    .get(&v)
                                                    .into_iter()
                                                    .flatten()
                                                    .filter(|a| a.0 != x && a.0 != y)
                                                {
                                                    let on = c.pc.point(shell.edges[c.edge].t[k]);
                                                    jobs.push_back((
                                                        beyond,
                                                        y,
                                                        P2::new(on.x, on.y),
                                                        qy,
                                                        p,
                                                        Some(dir),
                                                        None,
                                                        true,
                                                    ));
                                                }
                                            }
                                            let (ef, eg) = if first { (qx, qy) } else { (qy, qx) };
                                            (ef, eg, p, at)
                                        });
                                left = end.is_none();
                                break;
                            }
                            // (Back at its start: within a step's three quarters of this
                            // step's chord, and ahead of the step. Behind it the crossing
                            // is leaving its start, not coming back to it: one that set out
                            // from its cell's edge by steps of a thirtieth, still within one
                            // whole step of it at the fourth, was closed there on itself,
                            // and that loop's lean dropped the cell's bare piece, a roof's.)
                            let back = {
                                let chord = np - p;
                                let s = (p0 - p).dot(&chord) / chord.norm_squared().max(tol::TINY);
                                s > 0.0 && (p + chord * s.min(1.0) - p0).norm() <= 0.75 * len.min(h)
                            };
                            if n > 2 && back && way > 0.0 {
                                closed = true;
                                break;
                            }
                            // (Where the faces touch the crossing has no direction of
                            // its own: the one it came by carries it a few steps.)
                            if let Some(t) = along(sf, sg, &nq, &ng) {
                                let next = match side {
                                    Some(side) => t * side,
                                    None if t.dot(&dir) < 0.0 => -t,
                                    None => t,
                                };
                                if fa != g {
                                    side = Some(next.dot(&t).signum());
                                }
                                let turn = next.cross(&dir).norm();
                                stride = if turn <= 0.02 {
                                    (1.5 * len).min(longest)
                                } else if turn > 0.08 {
                                    (0.5 * len).max(h)
                                } else {
                                    len
                                };
                                dir = next;
                                touching = 0;
                            } else {
                                stride = h;
                                dir = (np - p).normalize();
                                side = None;
                                touching += 1;
                                if touching > TOUCHING {
                                    break;
                                }
                            }
                            if (shown == Some(fa) || shown == Some(g)) && n < 12 {
                                eprintln!(
                                    "      step {n}: at {np:.4?}, in the cells at ({:.5} {:.5}) and ({:.5} {:.5}), along {:.3?}",
                                    nq.x,
                                    nq.y,
                                    ng.x,
                                    ng.y,
                                    along(sf, sg, &nq, &ng)
                                );
                            }
                            run.push((nq, ng, np));
                            (qf, qg, p) = (nq, ng, np);
                        }
                        // (Any two cells that touch at a vertex of both: where no step
                        // finds a point of both their crossing has come to it.)
                        if pinch.is_none() && end.is_none() && !closed && fa != g {
                            pinch = vert_faces
                                .iter()
                                .filter_map(|(&v, at)| {
                                    let to = shell.verts[v].p;
                                    let d = (to - p).norm();
                                    (d <= longest).then_some(())?;
                                    let (cf, cg) = (corner_in(at, fa)?, corner_in(at, g)?);
                                    // (Farther than a step or two, where the way there lies
                                    // in both sheets: the two touch all along it.)
                                    let between = |s: &Surface, a: &P2, z: &P2| {
                                        (1..8).all(|k| {
                                            let w = k as f64 / 8.0;
                                            let q = a + (z - a) * w;
                                            let x = p + (to - p) * w;
                                            let (u, v) = s.project(&x, Some((q.x, q.y)));
                                            (s.eval(u, v) - x).norm() <= 4.0 * vtol
                                        })
                                    };
                                    (d <= 2.0 * h
                                        || (between(sf, &qf, &cf) && between(sg, &qg, &cg)))
                                    .then_some((d, v, cf, cg))
                                })
                                .min_by(|a, z| a.0.total_cmp(&z.0).then(a.1.cmp(&z.1)))
                                .map(|t| (t.1, t.2, t.3));
                        }
                        if let Some((v, ef, eg)) = pinch {
                            // (On into the cells round it that either crosses there.)
                            for &(beyond, c, k) in
                                vert_faces[&v].iter().filter(|a| a.0 != fa && a.0 != g)
                            {
                                let q = c.pc.point(shell.edges[c.edge].t[k]);
                                for (y, qy) in [(fa, ef), (g, eg)] {
                                    jobs.push_back((
                                        beyond,
                                        y,
                                        P2::new(q.x, q.y),
                                        qy,
                                        shell.verts[v].p,
                                        Some(dir),
                                        None,
                                        true,
                                    ));
                                }
                            }
                            end = Some((ef, eg, shell.verts[v].p, At::Vertex(v)));
                        }
                        // (Out of a cell it was never in, with no way out found, it has
                        // not stopped within both: from a start 0.4 mm outside a cell one
                        // was stepped on 3 mm beside it as if it had come to a fold.)
                        if left
                            && end.is_none()
                            && !(within(&polys[fa], &qf) && within(&polys[g], &qg))
                        {
                            continue;
                        }
                        let at = match end {
                            Some((ef, eg, ep, at)) => {
                                // (Points nearer the end than a step's tenth would
                                // make the curve through them fold.)
                                while run.last().is_some_and(|l| (l.2 - ep).norm() < 0.1 * h) {
                                    run.pop();
                                }
                                run.push((ef, eg, ep));
                                node_at(&mut nodes, vtol, ep, at)
                            }
                            None if closed => node_at(&mut nodes, vtol, p0, At::Free),
                            None => {
                                // A crossing that stops within both cells has come to a
                                // fold of one's sheet, past which it bounds nothing, or,
                                // of a sheet with itself, to where its two layers come
                                // together: halved steps bring its end within the vertex
                                // tolerance of that.
                                let before = (qf, qg, p);
                                let mut len = 0.03 * h;
                                for _ in 0..200 {
                                    if len < 0.125 * vtol {
                                        break;
                                    }
                                    let on = step_of(sf, &qf, &dir)
                                        .zip(step_of(sg, &qg, &dir))
                                        .and_then(|(df, dg)| {
                                            let (mut nq, mut ng) = (qf + df * len, qg + dg * len);
                                            let np = onto(sf, sg, &mut nq, &mut ng, close)?;
                                            if fa == g {
                                                layered(span_of(fa), (&qf, &qg), &mut nq, &mut ng);
                                            }
                                            ((np - p).norm() <= 2.0 * len
                                                && (np - p).dot(&dir) > 0.0
                                                && is_open(fa, &nq)
                                                && is_open(g, &ng)
                                                && within(&polys[fa], &nq)
                                                && within(&polys[g], &ng)
                                                && !(fa == g && same(sf, &nq, &ng, close)))
                                            .then_some((nq, ng, np))
                                        });
                                    match on {
                                        Some(on) => (qf, qg, p) = on,
                                        None => len *= 0.5,
                                    }
                                }
                                // A sheet's crossing with itself that has stopped short of
                                // its tip (the two layers lie along each other there, and
                                // no step holds): the tip from the points it came by. The
                                // square of how far apart its two points are in the sheet
                                // falls as the distance left, and the point between them
                                // goes straight on; where the first comes to nothing is
                                // the tip, taken if the sheet is there.
                                let mut tip: Option<(P2, P3)> = None;
                                if fa == g && !one(sf, &qf, &qg, &p, 4.0 * vtol) {
                                    let (_, su, sv) = sf.d1(qf.x, qf.y);
                                    let gap = |a: &P2, z: &P2| {
                                        ((a.x - z.x) * su.norm()).powi(2)
                                            + ((a.y - z.y) * sv.norm()).powi(2)
                                    };
                                    // (Its last points, each a vertex tolerance on.)
                                    let mut by: Vec<(f64, f64, P2)> =
                                        vec![(0.0, gap(&qf, &qg), nalgebra::center(&qf, &qg))];
                                    let start = (qf0, qg0, p0);
                                    for l in [&before]
                                        .into_iter()
                                        .chain(run.iter().rev())
                                        .chain([&start])
                                    {
                                        if by.len() > 4 {
                                            break;
                                        }
                                        let at = (l.2 - p).dot(&dir);
                                        if by.iter().all(|b| (b.0 - at).abs() > vtol) {
                                            by.push((
                                                at,
                                                gap(&l.0, &l.1),
                                                nalgebra::center(&l.0, &l.1),
                                            ));
                                        }
                                    }
                                    by.sort_by(|a, z| z.0.total_cmp(&a.0));
                                    if by.len() >= 2 {
                                        // (The lines through them by least squares.)
                                        let n = by.len() as f64;
                                        let mean = |f: &dyn Fn(&(f64, f64, P2)) -> f64| {
                                            by.iter().map(f).sum::<f64>() / n
                                        };
                                        let at = mean(&|b| b.0);
                                        let spread: f64 =
                                            by.iter().map(|b| (b.0 - at).powi(2)).sum();
                                        let line = |f: &dyn Fn(&(f64, f64, P2)) -> f64| {
                                            let m = mean(f);
                                            let slope = by
                                                .iter()
                                                .map(|b| (b.0 - at) * (f(b) - m))
                                                .sum::<f64>()
                                                / spread;
                                            (m - slope * at, slope)
                                        };
                                        let (g0, slope) = line(&|b| b.1);
                                        let on = -g0 / slope;
                                        let reach = by[0].0 - by[by.len() - 1].0;
                                        if debug {
                                            eprintln!(
                                                "      cell {fa}'s crossing with itself: its tip {on:.3e} on by {:.4?} (slope {slope:.3e}, reach {reach:.3e})",
                                                by.iter().map(|b| (b.0, b.1)).collect::<Vec<_>>()
                                            );
                                        }
                                        // (Within a step of the trace: one farther on it
                                        // would have stepped to.)
                                        if slope < 0.0 && on > 0.0 && on <= h {
                                            let (u, v) = (line(&|b| b.2.x), line(&|b| b.2.y));
                                            let mid = P2::new(u.0 + u.1 * on, v.0 + v.1 * on);
                                            let at = sf.eval(mid.x, mid.y);
                                            if debug {
                                                eprintln!(
                                                    "      its tip at ({:.5} {:.5}), the sheet there {:.3e} from where it is looked for, within {}",
                                                    mid.x,
                                                    mid.y,
                                                    (at - (p + dir * on)).norm(),
                                                    within(&polys[fa], &mid)
                                                );
                                            }
                                            if (at - (p + dir * on)).norm()
                                                <= (4.0 * vtol).max(0.25 * on)
                                                && within(&polys[fa], &mid)
                                            {
                                                tip = Some((mid, at));
                                            }
                                        }
                                    }
                                }
                                while run.last().is_some_and(|l| (l.2 - p).norm() < 0.1 * h) {
                                    run.pop();
                                }
                                // (Both sides of a sheet's crossing with itself end at the
                                // point between its two.)
                                let joined =
                                    fa == g && (tip.is_some() || one(sf, &qf, &qg, &p, 4.0 * vtol));
                                if let Some((mid, at)) = tip {
                                    (qf, qg, p) = (mid, mid, at);
                                } else if joined {
                                    let mid = nalgebra::center(&qf, &qg);
                                    (qf, qg, p) = (mid, mid, sf.eval(mid.x, mid.y));
                                }
                                run.push((qf, qg, p));
                                open += 1;
                                if debug {
                                    // (How near parallel each sheet's two directions are
                                    // there: zero at a fold.)
                                    let spread = |s: &Surface, q: &P2| {
                                        let (_, su, sv) = s.d1(q.x, q.y);
                                        su.cross(&sv).norm()
                                            / (su.norm() * sv.norm()).max(tol::TINY)
                                    };
                                    eprintln!(
                                        "    cells {fa} and {g}: a crossing ends within both (its two layers come together {joined}; open there {} and {}) at {p:.4?} after {} points, at ({:.5} {:.5}) of {:?} and ({:.5} {:.5}) of {:?}; their directions' spread {:.2e} and {:.2e}, the crossing's direction {:?}",
                                        is_open(fa, &qf),
                                        is_open(g, &qg),
                                        run.len(),
                                        qf.x,
                                        qf.y,
                                        sf.param_box(),
                                        qg.x,
                                        qg.y,
                                        sg.param_box(),
                                        spread(sf, &qf),
                                        spread(sg, &qg),
                                        along(sf, sg, &qf, &qg).map(|t| t.dot(&dir))
                                    );
                                    for x in [fa, g] {
                                        let nearest = face_edges[x]
                                            .iter()
                                            .filter(|&&e| !shell.edges[e].degenerate)
                                            .map(|&e| {
                                                let ed = &shell.edges[e];
                                                let s = ed.curve.closest(&p, ed.t[0], ed.t[1]);
                                                ((ed.curve.point(s) - p).norm(), e)
                                            })
                                            .min_by(|a, z| a.0.total_cmp(&z.0));
                                        eprintln!(
                                            "      cell {x}'s nearest edge {:?}, of cells {:?}",
                                            nearest,
                                            nearest.map(|n| &edge_faces[n.1])
                                        );
                                    }
                                }
                                node_at(&mut nodes, vtol, p, At::Free)
                            }
                        };
                        if shown == Some(fa) || shown == Some(g) {
                            eprintln!(
                                "      way {way}: {} points to {:.4?}, node {at} {:?}, start within {:?}",
                                run.len(),
                                run.last().map(|r| r.2),
                                nodes[at].1,
                                [within(&polys[fa], &qf0), within(&polys[g], &qg0)]
                            );
                        }
                        ways.push((run, at));
                    }
                    for at in corners {
                        lay(&at, &mut laid, &mut nodes, &mut on_face, &mut traces);
                    }
                    if ways.is_empty() {
                        *jobs_why.entry("touching at the start").or_default() += 1;
                        continue;
                    }
                    let mut all: Vec<(P2, P2, P3)> = Vec::new();
                    let ends = if closed {
                        all.push((qf0, qg0, p0));
                        all.extend(ways[0].0.iter().copied());
                        all.push((qf0, qg0, p0));
                        [ways[0].1, ways[0].1]
                    } else if ways.len() == 2 {
                        all.extend(ways[1].0.iter().rev().copied());
                        all.push((qf0, qg0, p0));
                        all.extend(ways[0].0.iter().copied());
                        // A way that comes at once to an edge behind its start, where the
                        // other way goes: the start lies past that edge, within the cell's
                        // polygon of chords only, and the crossing begins at the edge. (Kept,
                        // the start had it run out of the cell and back.)
                        for back in [false, true] {
                            let (one, other) = (&ways[back as usize].0, &ways[!back as usize].0);
                            let ([e], Some(to)) = (one.as_slice(), other.first()) else {
                                continue;
                            };
                            if (e.2 - p0).dot(&(to.2 - p0)) <= 0.0 || (e.2 - p0).norm() <= vtol {
                                continue;
                            }
                            // (The points from the start on that lie before the edge.)
                            let before = other[..other.len() - 1]
                                .windows(1)
                                .zip(&other[1..])
                                .take_while(|(a, z)| (e.2 - a[0].2).dot(&(z.2 - a[0].2)) > 0.0)
                                .count();
                            // (Both ways' ends on one side: the nearer is the one behind.)
                            let single = other.len() == 1;
                            if single && (e.2 - p0).norm() > (to.2 - p0).norm() {
                                continue;
                            }
                            all = std::iter::once(*e)
                                .chain(other[before..].iter().copied())
                                .collect();
                            if !back {
                                all.reverse();
                            }
                            break;
                        }
                        [ways[1].1, ways[0].1]
                    } else {
                        all.push((qf0, qg0, p0));
                        all.extend(ways[0].0.iter().copied());
                        let first = node_at(&mut nodes, vtol, p0, At::Free);
                        [first, ways[0].1]
                    };
                    if all.len() < 2 {
                        continue;
                    }
                    // A point put between two where the crossing, or its curve in either
                    // face, bends between them (a sheet that nearly slides in itself turns
                    // in its parameters where it runs straight in space).
                    let mut k = 0;
                    let mut added = 0;
                    while k + 1 < all.len() && added < 4096 {
                        let (a, z) = (all[k], all[k + 1]);
                        let chord = (z.2 - a.2).norm();
                        let (mut mf, mut mg) =
                            (nalgebra::center(&a.0, &z.0), nalgebra::center(&a.1, &z.1));
                        let flat = [
                            nalgebra::center(&a.2, &z.2),
                            sf.eval(mf.x, mf.y),
                            sg.eval(mg.x, mg.y),
                        ];
                        let mid = (chord >= 0.2 * h)
                            .then(|| onto(sf, sg, &mut mf, &mut mg, close))
                            .flatten()
                            .filter(|m| {
                                (m - a.2).norm().max((m - z.2).norm()) <= 0.75 * chord
                                    && (m - a.2).dot(&(z.2 - a.2)) > 0.0
                                    && (z.2 - m).dot(&(z.2 - a.2)) > 0.0
                            });
                        match mid {
                            Some(m)
                                if flat.iter().any(|f| {
                                    let off = (f - m).norm();
                                    off > 0.05 * chord || off > 64.0 * vtol
                                }) =>
                            {
                                all.insert(k + 1, (mf, mg, m));
                                added += 1;
                            }
                            _ => k += 1,
                        }
                    }
                    // (Along the boundaries of both its faces it is where their
                    // edges run together, no crossing.)
                    // (Counting no point at an end: a crossing of 0.004 mm from one
                    // cell's edge to the other's had its start for its one point between.)
                    let hugs = |face: usize, q: &dyn Fn(&(P2, P2, P3)) -> P2| {
                        let ends = [all[0].2, all[all.len() - 1].2];
                        let inner: Vec<_> = all[1..all.len() - 1]
                            .iter()
                            .filter(|a| ends.iter().all(|e| (e - a.2).norm() > 4.0 * vtol))
                            .collect();
                        // (All of it, its ends too: one that came in from 0.02 mm within a
                        // cell and then ran along the edge the two share was none by most
                        // of its points, and the cell was not parted there.)
                        !inner.is_empty()
                            && all.iter().all(|a| {
                                let mut edges = face_edges[face].iter();
                                edges.any(|&e| at_edge(face, e, &q(a), &a.2))
                            })
                    };
                    // (Kept either way, so that it is not traced again.) Not of a sheet with
                    // itself: in space one layer's track by its own edge says nothing of the
                    // other's, and where the sheet is all but folded a track far from the
                    // cell's edge in its parameters lies within the tolerance of it.
                    let mut dead = fa != g && hugs(fa, &|a| a.0) && hugs(g, &|a| a.1);
                    if dead {
                        hugging += 1;
                    }
                    // (Out from a vertex and back to it: a corner's sliver.)
                    if !closed && ends[0] == ends[1] {
                        short += 1;
                        dead = true;
                    }
                    // A sheet's crossing with itself bounds, between its two tracks in the
                    // sheet's parameters, the layer it folds over by. Where that layer lies
                    // within the vertex tolerance of the crossing all along, the two tracks
                    // are one fold seen twice, and there is no crossing at this tolerance.
                    if fa == g && !dead {
                        let lens = all
                            .iter()
                            .map(|a| {
                                let m = nalgebra::center(&a.0, &a.1);
                                (sf.eval(m.x, m.y) - a.2).norm()
                            })
                            .fold(0.0, f64::max);
                        if lens <= vtol {
                            folds_seen += 1;
                            dead = true;
                        }
                        if shown == Some(fa) {
                            eprintln!(
                                "      a crossing of cell {fa} with itself: its layer between lies {lens:.2e} off it at most"
                            );
                        }
                    }
                    // From a start just past its end a crossing is traced again whole: one
                    // between the nodes of a crossing of these two cells, each of its
                    // points no farther off that one's chords than the chord is long, is
                    // that crossing. (Not by the solve onto both sheets: where they all
                    // but touch it tells a point's place along them to no tolerance.) A
                    // sheet's crossing with itself ends where its two layers come
                    // together, a point each trace finds for itself.
                    let tip = |n: usize| fa == g && matches!(nodes[n].1, At::Free);
                    // (One that stopped short of its tip, its two sides apart there, gives way
                    // to one that came to it.)
                    let short_of_tip = |q: [&[P2]; 2], ends: [usize; 2]| {
                        [(0, 0), (1, q[0].len() - 1)]
                            .iter()
                            .any(|&(x, k)| tip(ends[x]) && q[0][k] != q[1][k])
                    };
                    let again = (!closed)
                        .then(|| {
                            on_face[fa].iter().find(|&&(t, slot)| {
                                let tr = &traces[t];
                                let alike = |a: usize, z: usize| a == z || (tip(a) && tip(z));
                                let ends_alike = [(0, 1), (1, 0)].iter().any(|&(x, y)| {
                                    alike(tr.ends[0], ends[x])
                                        && alike(tr.ends[1], ends[y])
                                        && (tr.ends[0] == ends[x] || tr.ends[1] == ends[y])
                                });
                                tr.f[1 - slot] == g
                                    && tr.p.len() > 1
                                    && ends_alike
                                    && all.iter().all(|a| {
                                        tr.p.windows(2).any(|w| {
                                            let d = w[1] - w[0];
                                            let at = ((a.2 - w[0]).dot(&d)
                                                / d.norm_squared().max(tol::TINY))
                                            .clamp(0.0, 1.0);
                                            (w[0] + d * at - a.2).norm() <= d.norm() + vtol
                                        })
                                    })
                            })
                        })
                        .flatten()
                        .map(|on| on.0);
                    if shown == Some(fa) || shown == Some(g) {
                        eprintln!(
                            "      trace {} of cells {fa} and {g}: {} points, ends {ends:?}, dead {dead}, again {again:?}",
                            traces.len(),
                            all.len()
                        );
                    }
                    if let Some(t) = again {
                        *jobs_why.entry("traced already").or_default() += 1;
                        let q = [0, 1]
                            .map(|k| -> Vec<P2> { all.iter().map(|a| [a.0, a.1][k]).collect() });
                        let was = &mut traces[t];
                        if fa == g
                            && !dead
                            && short_of_tip([&was.q[0], &was.q[1]], was.ends)
                            && !short_of_tip([&q[0], &q[1]], ends)
                        {
                            (was.q, was.ends) = (q, ends);
                            was.p = all.iter().map(|a| a.2).collect();
                        }
                        continue;
                    }
                    on_face[fa].push((traces.len(), 0));
                    on_face[g].push((traces.len(), 1));
                    traces.push(Trace {
                        f: [fa, g],
                        q: [
                            all.iter().map(|a| a.0).collect(),
                            all.iter().map(|a| a.1).collect(),
                        ],
                        p: all.iter().map(|a| a.2).collect(),
                        ends,
                        cuts: Vec::new(),
                        dead,
                    });
                }
                if debug && followed.len() > 400 {
                    eprintln!(
                        "    the crossings from cell {fi} and {}: {} starts followed",
                        first.0,
                        followed.len()
                    );
                }
            }
        }
        // From a corner the body holds too: each stretch of a cut is asked whether the body holds
        // it, and one held by a thousandth has its edge bare beyond. After all the crossings,
        // and of no cell whose own with the other ends there: that runs beside its edge.
        held_corners.sort_by_key(|c| (c.0, c.1));
        held_corners.dedup_by_key(|c| (c.0, c.1));
        for at in &held_corners {
            let p = shell.verts[at.0].p;
            for &e in vert_edges.get(&at.0).into_iter().flatten() {
                let crossed = edge_faces[e].iter().any(|&n| {
                    on_face[n].iter().any(|&(t, slot)| {
                        let tr: &Trace = &traces[t];
                        tr.f[1 - slot] == at.1
                            && !tr.dead
                            && tr.ends.iter().any(|&z| (nodes[z].0 - p).norm() <= vtol)
                    })
                });
                if crossed {
                    laid.insert((e, at.1));
                }
            }
            lay(at, &mut laid, &mut nodes, &mut on_face, &mut traces);
        }
        if debug {
            eprintln!(
                "  crossings: starts passed over {jobs_why:?}; candidates turned down {:?}; seeds lost by face {:?}",
                why.borrow(),
                lost_on
                    .iter()
                    .enumerate()
                    .filter(|l| *l.1 > 0)
                    .collect::<Vec<_>>()
            );
            eprintln!(
                "  crossings: {} traced from {seeds} starts ({lost} with no crossing found, {open} ends within a face, {sunken} not carried on into the next cell: held within the body there, {hugging} along both faces' edges, {short} back to their vertex, {folds_seen} folds seen twice), by {:.1} s",
                traces.len(),
                t0.elapsed().as_secs_f64()
            );
        }
        if debug {
            let mut by: std::collections::BTreeMap<(usize, usize), Vec<usize>> = Default::default();
            for (k, t) in traces.iter().enumerate() {
                by.entry((t.f[0].min(t.f[1]), t.f[0].max(t.f[1])))
                    .or_default()
                    .push(k);
            }
            for (pair, ts) in by.iter().filter(|b| b.1.len() > 1).take(12) {
                eprintln!(
                    "    faces {pair:?} have {} crossings: {:?}",
                    ts.len(),
                    ts.iter()
                        .map(|&k| {
                            let t = &traces[k];
                            format!(
                                "{} points from {:?} {:.3?} to {:?} {:.3?}",
                                t.p.len(),
                                nodes[t.ends[0]].1,
                                t.p[0],
                                nodes[t.ends[1]].1,
                                t.p[t.p.len() - 1]
                            )
                        })
                        .collect::<Vec<_>>()
                );
            }
        }
        // Between two free ends of one pair's crossings the sheets may lie nearer one another
        // than the slack all the way: no crossing is to be followed there, and any line on
        // both is as near it as the body is told (`lean/Sweep/Fold.lean`, `bridge_near`). The
        // ends are joined by one, and the cells cut along it as along a crossing.
        let mut loose_ends: std::collections::BTreeMap<(usize, usize), Vec<(usize, usize)>> =
            Default::default();
        for (k, t) in traces.iter().enumerate().filter(|(_, t)| !t.dead) {
            for (i, &n) in t.ends.iter().enumerate() {
                if matches!(nodes[n].1, At::Free) && t.ends[1 - i] != n && t.f[0] != t.f[1] {
                    loose_ends
                        .entry((t.f[0].min(t.f[1]), t.f[0].max(t.f[1])))
                        .or_default()
                        .push((k, i));
                }
            }
        }
        // (And two ends of a crossing over a cell's tip no step fits in: each trace into it
        // from a neighbour turned back to the node it came by, and the cells of the crossing
        // either side were left with a loose end.)
        let joined_at: std::collections::HashSet<((usize, usize), usize)> = traces
            .iter()
            .filter(|t| !t.dead)
            .flat_map(|t| {
                t.ends
                    .map(|n| ((t.f[0].min(t.f[1]), t.f[0].max(t.f[1])), n))
            })
            .collect();
        for (k, t) in traces.iter().enumerate() {
            let pair = (t.f[0].min(t.f[1]), t.f[0].max(t.f[1]));
            let n = t.ends[0];
            if t.dead
                && n == t.ends[1]
                && pair.0 != pair.1
                && matches!(nodes[n].1, At::Edge(..))
                && !joined_at.contains(&(pair, n))
            {
                let known = loose_ends.entry(pair).or_default();
                if known.iter().all(|e| traces[e.0].ends[e.1] != n) {
                    known.push((k, 0));
                }
            }
        }
        let mut bridges: Vec<Trace> = Vec::new();
        for ((fa, g), mut ends) in loose_ends {
            // (One node two of them end at is joined already.)
            let node_of = |e: &(usize, usize)| traces[e.0].ends[e.1];
            let nodes_of: Vec<usize> = ends.iter().map(node_of).collect();
            ends.retain(|e| nodes_of.iter().filter(|&&n| n == node_of(e)).count() == 1);
            let mut pairs: Vec<(f64, (usize, usize), (usize, usize))> = Vec::new();
            for (i, a) in ends.iter().enumerate() {
                for z in &ends[i + 1..] {
                    if a.0 != z.0 {
                        pairs.push(((nodes[node_of(a)].0 - nodes[node_of(z)].0).norm(), *a, *z));
                    }
                }
            }
            pairs.sort_by(|a, z| a.0.total_cmp(&z.0));
            let mut used: Vec<(usize, usize)> = Vec::new();
            for (far, a, z) in pairs {
                if used.contains(&a) || used.contains(&z) {
                    continue;
                }
                let at = |e: (usize, usize), f: usize| {
                    let t = &traces[e.0];
                    let q = &t.q[(t.f[0] != f) as usize];
                    if e.1 == 0 { q[0] } else { q[q.len() - 1] }
                };
                let (sf, sg) = (&shell.faces[fa].surf, &shell.faces[g].surf);
                let n = ((far / h).ceil() as usize).max(4);
                // (A point of a cell's own edge is as much in it as on it: its polygon is
                // of chords.)
                let inside = |f: usize, q: &P2, p: &P3| {
                    within(&polys[f], q)
                        || face_edges[f].iter().any(|&e| {
                            let e = &shell.edges[e];
                            !e.degenerate
                                && (e.curve.point(e.curve.closest(p, e.t[0], e.t[1])) - p).norm()
                                    <= vtol
                        })
                };
                let along: Option<Vec<(P2, P2, P3)>> = (0..=n)
                    .map(|i| {
                        let w = i as f64 / n as f64;
                        let qf = at(a, fa) + (at(z, fa) - at(a, fa)) * w;
                        let from = at(a, g) + (at(z, g) - at(a, g)) * w;
                        let p = sf.eval(qf.x, qf.y);
                        let (u, v) = sg.project(&p, Some((from.x, from.y)));
                        let qg = P2::new(u, v);
                        let off = (sg.eval(u, v) - p).norm();
                        (off <= self.slack
                            && (i == 0 || i == n || (inside(fa, &qf, &p) && inside(g, &qg, &p))))
                        .then(|| (qf, qg, nalgebra::center(&p, &sg.eval(u, v))))
                    })
                    .collect();
                let Some(along) = along else { continue };
                used.extend([a, z]);
                // (From a trace no longer than a vertex the node it came from.)
                let ends = [a, z].map(|e| {
                    let (n, other) = (node_of(&e), traces[e.0].ends[1 - e.1]);
                    let short = (nodes[n].0 - nodes[other].0).norm() <= vtol;
                    if short { other } else { n }
                });
                if debug {
                    eprintln!(
                        "    cells {fa} and {g} lie within the slack of one another from {:.4?} to {:.4?}, {far:.3} long: joined there",
                        nodes[ends[0]].0, nodes[ends[1]].0
                    );
                }
                bridges.push(Trace {
                    f: [fa, g],
                    q: [
                        along.iter().map(|a| a.0).collect(),
                        along.iter().map(|a| a.1).collect(),
                    ],
                    p: along.iter().map(|a| a.2).collect(),
                    ends,
                    cuts: Vec::new(),
                    dead: false,
                });
            }
        }
        let bridged = bridges.len();
        for t in bridges {
            for (slot, &f) in t.f.iter().enumerate() {
                on_face[f].push((traces.len(), slot));
            }
            traces.push(t);
        }
        if debug {
            eprintln!(
                "  crossings: {bridged} pairs of free ends joined where their sheets are one"
            );
        }
        // Where two crossings of a face cross: a point of three faces.
        let mut triples = 0;
        let mut threes: Vec<(usize, [usize; 3])> = Vec::new();
        for fi in 0..nf {
            for a in 0..on_face[fi].len() {
                for z in a + 1..on_face[fi].len() {
                    let ((ta, sa), (tz, sz)) = (on_face[fi][a], on_face[fi][z]);
                    if traces[ta].dead || traces[tz].dead {
                        continue;
                    }
                    let mut found: Vec<(usize, f64, usize, f64)> = Vec::new();
                    for (i, w) in traces[ta].q[sa].windows(2).enumerate() {
                        for (j, x) in traces[tz].q[sz].windows(2).enumerate() {
                            let (d, e) = (w[1] - w[0], x[1] - x[0]);
                            let det = d.x * e.y - d.y * e.x;
                            if det.abs() <= f64::MIN_POSITIVE {
                                continue;
                            }
                            let r = x[0] - w[0];
                            let s = (r.x * e.y - r.y * e.x) / det;
                            let t = (r.x * d.y - r.y * d.x) / det;
                            if (0.0..=1.0).contains(&s) && (0.0..=1.0).contains(&t) {
                                found.push((i, s, j, t));
                            }
                        }
                    }
                    for (i, s, j, t) in found {
                        let (g, hh) = (traces[ta].f[1 - sa], traces[tz].f[1 - sz]);
                        if g == hh {
                            continue;
                        }
                        // (Two crossings leaving a node they share cross by their chords
                        // beside it: the node is their point of three faces.)
                        let about = traces[ta].p[i] + (traces[ta].p[i + 1] - traces[ta].p[i]) * s;
                        let shared = traces[ta]
                            .ends
                            .iter()
                            .filter(|n| traces[tz].ends.contains(n))
                            .any(|&n| (nodes[n].0 - about).norm() <= 3.0 * h);
                        if shared {
                            continue;
                        }
                        let lerp = |v: &[P2], k: usize, s: f64| v[k] + (v[k + 1] - v[k]) * s;
                        let mut qf = lerp(&traces[ta].q[sa], i, s);
                        let mut qg = lerp(&traces[ta].q[1 - sa], i, s);
                        let mut qh = lerp(&traces[tz].q[1 - sz], j, t);
                        let (sf, sg, sh) = (
                            &shell.faces[fi].surf,
                            &shell.faces[g].surf,
                            &shell.faces[hh].surf,
                        );
                        let mut at = None;
                        for _ in 0..24 {
                            let (pf, fu, fv) = sf.d1(qf.x, qf.y);
                            let (pg, gu, gv) = sg.d1(qg.x, qg.y);
                            let (ph, hu, hv) = sh.d1(qh.x, qh.y);
                            let (r1, r2) = (pf - pg, pf - ph);
                            if r1.norm().max(r2.norm()) <= close {
                                at = Some(pf);
                                break;
                            }
                            let mut m = nalgebra::Matrix6::<f64>::zeros();
                            for k in 0..3 {
                                m[(k, 0)] = fu[k];
                                m[(k, 1)] = fv[k];
                                m[(k, 2)] = -gu[k];
                                m[(k, 3)] = -gv[k];
                                m[(k + 3, 0)] = fu[k];
                                m[(k + 3, 1)] = fv[k];
                                m[(k + 3, 4)] = -hu[k];
                                m[(k + 3, 5)] = -hv[k];
                            }
                            let r = nalgebra::Vector6::new(r1.x, r1.y, r1.z, r2.x, r2.y, r2.z);
                            let Some(step) = m.lu().solve(&r) else {
                                break;
                            };
                            qf -= V2::new(step[0], step[1]);
                            qg -= V2::new(step[2], step[3]);
                            qh -= V2::new(step[4], step[5]);
                        }
                        let Some(p) = at else {
                            continue;
                        };
                        // (Beside a sheet's pinch the solve ran 4 mm out of the cell, and
                        // both crossings were cut there.)
                        let chord =
                            |t: usize, k: usize| (traces[t].p[k + 1] - traces[t].p[k]).norm();
                        if (p - about).norm() > chord(ta, i) + chord(tz, j) {
                            continue;
                        }
                        // A point a quarter step from one crossing's end is that end: the
                        // other crossing arrives there. (The nearest such end first: the
                        // other crossing's own end 0.04 mm on along the edge took a point
                        // 2e-4 mm from this crossing's.)
                        let mut ending: Vec<(f64, usize)> = [ta, tz]
                            .into_iter()
                            .flat_map(|t| {
                                let tr = &traces[t];
                                [(tr.p[0], tr.ends[0]), (tr.p[tr.p.len() - 1], tr.ends[1])]
                            })
                            .map(|e| ((e.0 - p).norm(), e.1))
                            .filter(|e| e.0 <= 0.25 * h)
                            .collect();
                        ending.sort_by(|a, z| a.0.total_cmp(&z.0));
                        // (Only an end that is itself on all three faces: the crossing cut
                        // there runs through its point, as far as 0.05 mm from this one.)
                        let at_end = ending.iter().find_map(|&(_, id)| {
                            let n = nodes[id].0;
                            let foot = |s: &Surface, q: P2| {
                                let (u, v) = s.project(&n, Some((q.x, q.y)));
                                ((s.eval(u, v) - n).norm() <= vtol).then_some(P2::new(u, v))
                            };
                            Some((id, n, foot(sf, qf)?, foot(sg, qg)?, foot(sh, qh)?))
                        });
                        let id = match at_end {
                            Some((id, n, ..)) if (n - p).norm() <= vtol => id,
                            Some((id, _, f, g, h)) => {
                                (qf, qg, qh) = (f, g, h);
                                id
                            }
                            None => node_at(&mut nodes, vtol, p, At::Free),
                        };
                        if [fi, g, hh].iter().any(|&f| shown == Some(f)) {
                            eprintln!(
                                "      cells {:?} at a point: found {p:.5?} ({:.2e} from where their chords cross), taken to node {id} {:?} {:.5?}, {:.2e} off; crossings {ta} {:?} {:.6?} and {tz} {:?} {:.6?}, ends {:?} {:?}",
                                [fi, g, hh],
                                (p - about).norm(),
                                nodes[id].1,
                                nodes[id].0,
                                (nodes[id].0 - p).norm(),
                                traces[ta].f,
                                [traces[ta].q[sa][i], traces[ta].q[sa][i + 1]],
                                traces[tz].f,
                                [traces[tz].q[sz][j], traces[tz].q[sz][j + 1]],
                                traces[ta].ends,
                                traces[tz].ends
                            );
                        }
                        let p = nodes[id].0;
                        triples += 1;
                        let mut put = |t: usize, k: usize, s: f64, qs: [P2; 2]| {
                            let tr = &mut traces[t];
                            let ended = tr.ends.contains(&id)
                                && ((tr.p[0] - p).norm() <= 0.25 * h
                                    || (tr.p[tr.p.len() - 1] - p).norm() <= 0.25 * h);
                            if !ended && !tr.cuts.iter().any(|c| c.2 == id) {
                                tr.cuts.push((k, s, id, qs));
                            }
                        };
                        let qa = if sa == 0 { [qf, qg] } else { [qg, qf] };
                        let qz = if sz == 0 { [qf, qh] } else { [qh, qf] };
                        put(ta, i, s, qa);
                        put(tz, j, t, qz);
                        threes.push((id, [fi, g, hh]));
                    }
                }
            }
        }
        // A point of three faces is on all three of their crossings. Two layers of a pleat
        // all but touch where a third sheet crosses both, and on neither of them is the
        // point found (the solve has no pivot): the crossing found on neither is cut there
        // too, or its last 5e-4 mm past the point stays a spike in the piece beside it.
        for (id, cells) in threes {
            let n = nodes[id].0;
            for t in traces.iter_mut() {
                if t.dead
                    || t.p.len() < 2
                    || !t.f.iter().all(|f| cells.contains(f))
                    || t.ends.contains(&id)
                    || t.cuts.iter().any(|c| c.2 == id)
                {
                    continue;
                }
                let (sf, sg) = (&shell.faces[t.f[0]].surf, &shell.faces[t.f[1]].surf);
                let Some((k, at, off, left, [q0, q1])) = t.passing((sf, sg), &n, (close, vtol))
                else {
                    continue;
                };
                // (Within a vertex's reach of the crossing's end it is that end.)
                let ended = (t.p[0] - n).norm().min((t.p[t.p.len() - 1] - n).norm()) <= vtol;
                if off > 0.5 * h || left > vtol || ended {
                    continue;
                }
                let foot = |s: &Surface, q: P2| {
                    let (u, v) = s.project(&n, Some((q.x, q.y)));
                    ((s.eval(u, v) - n).norm() <= vtol).then_some(P2::new(u, v))
                };
                let (Some(q0), Some(q1)) = (foot(sf, q0), foot(sg, q1)) else {
                    continue;
                };
                if debug {
                    eprintln!(
                        "    crossing of cells {:?} cut at node {id}, the point of cells {cells:?}: {:.3e} and {:.3e} from its ends, {left:.3e} off it",
                        t.f,
                        (t.p[0] - n).norm(),
                        (t.p[t.p.len() - 1] - n).norm()
                    );
                }
                t.cuts.push((k, at, id, [q0, q1]));
            }
        }
        // A crossing that comes to a cell's edge goes on in the cell beyond. Where that
        // cell's crossing with the same face is traced through the point, it left the cell
        // there by less than its outline tells and came back at another such point (the
        // plate's porthole: two equal cylinders askew, their crossing's branches 0.16 mm
        // apart at the edge and joined beyond it on the cell's sheet carried on): it is cut
        // at both, and its stretch between them along the edge is no crossing (`backs`:
        // the trace, the node, the edge).
        let mut backs: Vec<(usize, usize, usize)> = Vec::new();
        for from in 0..traces.len() {
            if traces[from].dead || traces[from].p.len() < 2 {
                continue;
            }
            for slot in 0..2 {
                let tr = &traces[from];
                let id = tr.ends[slot];
                let At::Edge(e, _) = nodes[id].1 else {
                    continue;
                };
                let n = nodes[id].0;
                let last = tr.p.len() - 1;
                let tip = if slot == 0 { 0 } else { last };
                if (tr.p[tip] - n).norm() > 0.25 * h {
                    continue;
                }
                let pair = tr.f;
                for &x in edge_faces[e].iter().filter(|x| !pair.contains(x)) {
                    for on in 0..traces.len() {
                        let t = &traces[on];
                        let Some(sx) = t.f.iter().position(|&f| f == x) else {
                            continue;
                        };
                        if on == from
                            || t.dead
                            || !pair.contains(&t.f[1 - sx])
                            || t.ends.contains(&id)
                        {
                            continue;
                        }
                        // (Cut there already, as a point of three faces.)
                        if t.cuts.iter().any(|c| c.2 == id) {
                            backs.push((on, id, e));
                            continue;
                        }
                        // (Traced on from the node as well: this one is that one's repeat,
                        // an edge of one cell lying in the other on the stern's glyph.)
                        if traces.iter().any(|o| {
                            !o.dead && o.ends.contains(&id) && o.f.iter().all(|f| t.f.contains(f))
                        }) {
                            continue;
                        }
                        // The trace's chord nearest the node, and the node in both faces.
                        let (sf, sg) = (&shell.faces[t.f[0]].surf, &shell.faces[t.f[1]].surf);
                        let Some((k, at, off, left, [q0, q1])) =
                            t.passing((sf, sg), &n, (close, vtol))
                        else {
                            continue;
                        };
                        if off > 0.5 * h {
                            continue;
                        }
                        // (A node at the crossing's end is that end: within a vertex's reach,
                        // as the crossing is told to pass it as nearly. By a quarter step one
                        // 0.07 mm long was cut nowhere.)
                        let ended =
                            (t.p[0] - n).norm().min((t.p[t.p.len() - 1] - n).norm()) <= 4.0 * vtol;
                        if debug {
                            eprintln!(
                                "    crossing of cells {:?} passes node {id} on edge {e} where that of {pair:?} ends: {:.3e} and {:.3e} from its ends, {off:.3e} off its chord, {left:.3e} off it (h {h:.3e}, vtol {vtol:.3e})",
                                t.f,
                                (t.p[0] - n).norm(),
                                (t.p[t.p.len() - 1] - n).norm()
                            );
                        }
                        if left > vtol || ended {
                            continue;
                        }
                        // The node in each face, from the crossing's point beside it.
                        let foot = |s: &Surface, q: P2| {
                            let (u, v) = s.project(&n, Some((q.x, q.y)));
                            ((s.eval(u, v) - n).norm() <= vtol).then_some(P2::new(u, v))
                        };
                        let (Some(q0), Some(q1)) = (foot(sf, q0), foot(sg, q1)) else {
                            continue;
                        };
                        traces[on].cuts.push((k, at, id, [q0, q1]));
                        backs.push((on, id, e));
                    }
                }
            }
        }
        // The crossings' pieces between their nodes: an edge each.
        let mut out = Body::default();
        // Each kept face's cell.
        let mut cells: Vec<usize> = Vec::new();
        // Two edges of the contact set that cross (a body's edge at the motion's start and
        // at its end, of a body or motion with a symmetry): one node, on both.
        let mut also: Vec<(usize, usize, f64)> = Vec::new();
        let mut merged: Vec<usize> = (0..nodes.len()).collect();
        for b in 0..nodes.len() {
            let At::Edge(eb, sb) = nodes[b].1 else {
                continue;
            };
            let into = (0..b).find(|&a| {
                merged[a] == a
                    && matches!(nodes[a].1, At::Edge(ea, _) if ea != eb)
                    && (nodes[a].0 - nodes[b].0).norm() <= vtol
            });
            if let Some(a) = into {
                merged[b] = a;
                also.push((a, eb, sb));
            }
        }
        let mut joined: Vec<(usize, usize, P2)> = Vec::new();
        for &(p, by, e, s, g) in &reached {
            let node = (0..nodes.len()).find(|&a| {
                matches!(nodes[a].1, At::Edge(x, _) if x == by) && (nodes[a].0 - p).norm() <= vtol
            });
            if let Some(a) = node.map(|a| merged[a])
                && !matches!(nodes[a].1, At::Edge(x, _) if x == e)
                && !also.iter().any(|x| x.0 == a && x.1 == e)
            {
                also.push((a, e, s));
                if let Some(c) = shell.faces[g].loops.iter().flatten().find(|c| c.edge == e) {
                    let q = c.pc.point(s);
                    joined.push((a, g, P2::new(q.x, q.y)));
                }
            }
        }
        // A crossing that leaves both its cells at one point ends on an edge of each: on the
        // one's alone its cut hung loose in the other, a hair from that one's own edge. And
        // past it the first edge's rest may lie in the cell beyond the other's, to a vertex
        // of that: (the node, the edge, whether its rest runs on to the edge's end, the cell).
        let mut tails: Vec<(usize, usize, bool, usize)> = Vec::new();
        let mut on_both: Vec<(usize, usize, f64, usize)> = Vec::new();
        for (ti, tr) in traces.iter().enumerate().filter(|(_, t)| !t.dead) {
            if tr.f[0] == tr.f[1] || merged[tr.ends[0]] == merged[tr.ends[1]] {
                continue;
            }
            for n in tr.ends.map(|n| merged[n]) {
                let at = nodes[n].1;
                let p = nodes[n].0;
                for g in tr.f {
                    // (Whatever it is of the other cell's, an edge's point or a corner.)
                    let of_g = match at {
                        At::Edge(e, _) => face_edges[g].contains(&e),
                        At::Vertex(v) => {
                            face_edges[g].iter().any(|&e| shell.edges[e].v.contains(&v))
                        }
                        At::Free => false,
                    };
                    let comes = |t: &Trace| {
                        !t.dead
                            && t.f.contains(&g)
                            && (t.ends.iter().any(|&z| merged[z] == n)
                                || t.cuts.iter().any(|c| merged[c.2] == n))
                    };
                    if of_g
                        || also
                            .iter()
                            .any(|x| x.0 == n && face_edges[g].contains(&x.1))
                        || on_both.iter().any(|x| x.0 == n && x.3 == g)
                    {
                        continue;
                    }
                    let near = face_edges[g]
                        .iter()
                        .filter(|&&x| !shell.edges[x].degenerate)
                        .map(|&x| {
                            let ed = &shell.edges[x];
                            let s = ed.curve.closest(&p, ed.t[0], ed.t[1]);
                            (x, s, (ed.curve.point(s) - p).norm())
                        })
                        .min_by(|a, z| a.2.total_cmp(&z.2));
                    let Some((x, s, _)) = near.filter(|a| a.2 <= vtol) else {
                        continue;
                    };
                    // (Another crossing that goes on from there has it in the cell, unless
                    // that one only runs on along the edge: to a node of it, nowhere farther
                    // off it than a vertex reaches. Left so, the cell's outline went past the
                    // edge to the node and came back along it.)
                    let along = |t: &Trace| {
                        let ed = &shell.edges[x];
                        t.ends.iter().any(|&z| merged[z] == n)
                            && t.ends.iter().all(|&z| {
                                merged[z] == n
                                    || matches!(nodes[merged[z]].1, At::Edge(e, _) if e == x)
                            })
                            && t.p.iter().all(|p| {
                                let s = ed.curve.closest(p, ed.t[0], ed.t[1]);
                                (ed.curve.point(s) - p).norm() <= vtol
                            })
                    };
                    let same = |t: &Trace| t.f.iter().all(|f| tr.f.contains(f));
                    let others = || {
                        let all = traces.iter().enumerate();
                        all.filter(|&(tz, t)| tz != ti && comes(t)).map(|(_, t)| t)
                    };
                    let free = others().next().is_none()
                        || (!along(tr) && others().all(|t| same(t) || along(t)));
                    if !free {
                        continue;
                    }
                    let corner = |v: usize| (shell.verts[v].p - p).norm() <= vtol;
                    if shell.edges[x].v.into_iter().any(corner) {
                        continue;
                    }
                    on_both.push((n, x, s, g));
                    let At::Edge(e, _) = at else {
                        continue;
                    };
                    for &beyond in edge_faces[x].iter().filter(|&&d| d != g) {
                        if face_edges[beyond].contains(&e) {
                            continue;
                        }
                        for (k, &v) in shell.edges[e].v.iter().enumerate() {
                            if face_edges[beyond]
                                .iter()
                                .any(|&d| shell.edges[d].v.contains(&v))
                            {
                                tails.push((n, e, k == 1, beyond));
                            }
                        }
                    }
                }
            }
        }
        for &(n, x, s, g) in &on_both {
            if debug {
                eprintln!(
                    "    node {n} {:?} is on cell {g}'s own edge {x} too",
                    nodes[n].1
                );
            }
            also.push((n, x, s));
            if let Some(c) = shell.faces[g].loops.iter().flatten().find(|c| c.edge == x) {
                let q = c.pc.point(s);
                joined.push((n, g, P2::new(q.x, q.y)));
            }
        }
        for tr in &mut traces {
            for e in &mut tr.ends {
                *e = merged[*e];
            }
            for c in &mut tr.cuts {
                c.2 = merged[c.2];
            }
            // (Its end in the other cell is the joint's own point there: in the cell's
            // parameters the two are apart by more than a splitter's node, in a cell a tenth
            // of a millimetre across over two units of them.)
            for &(a, g, q) in &joined {
                let last = tr.p.len().saturating_sub(1);
                for (k, end) in [(0, tr.ends[0]), (last, tr.ends[1])] {
                    for side in 0..2 {
                        if end == a && tr.f[side] == g && k < tr.q[side].len() {
                            tr.q[side][k] = q;
                        }
                    }
                }
            }
        }
        let nodes = nodes;
        let mut verts = Verts::default();
        let mut along_edges = 0;
        // Per face: its cuts as (edge, its curve in the face, its nodes).
        // The contact set's edges cut at the nodes on them.
        let mut on_edge: Vec<Vec<(f64, usize)>> = vec![Vec::new(); shell.edges.len()];
        for (n, node) in nodes.iter().enumerate() {
            if let At::Edge(e, s) = node.1
                && merged[n] == n
            {
                on_edge[e].push((s, n));
            }
        }
        for &(n, e, s) in &also {
            on_edge[e].push((s, n));
        }
        for l in &mut on_edge {
            l.sort_by(|a, z| a.0.total_cmp(&z.0));
        }
        let mut parts: HashMap<(usize, usize), usize> = HashMap::new();
        // Per face: its cuts as (edge, its curve in the face, its nodes, the edge's range).
        let mut cuts_on: Vec<Vec<(usize, Curve, [usize; 2], [f64; 2])>> = vec![Vec::new(); nf];
        // An edge of the contact set that is a cut of a cell it lies in: its own cell, its
        // curve there and whether that cell runs it forward.
        let mut laid_on: HashMap<usize, (usize, Curve, bool)> = HashMap::new();
        // The edges' rests that lie in a cell beyond: within the vertices' tolerance of its
        // sheet all along, each is as near both as the cut of a crossing there
        // (`lean/Sweep/Fold.lean`, `bridge_near`).
        for &(n, e, on, beyond) in &tails {
            let ed = &shell.edges[e];
            let Some(at) = on_edge[e].iter().position(|a| a.1 == n) else {
                continue;
            };
            // (Its last piece, or its first: no other node between.)
            if at != if on { on_edge[e].len() - 1 } else { 0 } {
                continue;
            }
            let s = on_edge[e][at].0;
            let (k, t) = match on {
                true => (at + 1, [s, ed.t[1]]),
                false => (0, [ed.t[0], s]),
            };
            let surf = &shell.faces[beyond].surf;
            let ats: Vec<f64> = (0..=16)
                .map(|i| t[0] + (t[1] - t[0]) * i as f64 / 16.0)
                .collect();
            let mut hint = None;
            let uv: Option<Vec<P3>> = ats
                .iter()
                .map(|&t| {
                    let p = ed.curve.point(t);
                    let (u, v) = surf.project(&p, hint);
                    hint = Some((u, v));
                    ((surf.eval(u, v) - p).norm() <= vtol).then(|| P3::new(u, v, 0.0))
                })
                .collect();
            let Some(mut uv) = uv.filter(|_| t[1] > t[0]) else {
                continue;
            };
            // (Its ends where the cell's own edges have them: where the sheet's two rates all
            // but line up the feet lie elsewhere in (u, v), and the cut hung loose.)
            let own = |at: &dyn Fn(&Coedge) -> Option<f64>| {
                let mut on = shell.faces[beyond].loops.iter().flatten();
                on.find_map(|c| at(c).map(|s| c.pc.point(s)))
            };
            let of_node = own(&|c| {
                let x = also.iter().find(|x| x.0 == n && x.1 == c.edge)?;
                Some(x.2)
            });
            let of_corner = own(&|c| {
                let x = &shell.edges[c.edge];
                let k = x.v.iter().position(|&v| v == ed.v[on as usize])?;
                Some(x.t[k])
            });
            let (Some(a), Some(z)) = (of_node, of_corner) else {
                continue;
            };
            let last = uv.len() - 1;
            (uv[if on { 0 } else { last }], uv[if on { last } else { 0 }]) = (a, z);
            let node = verts.node(&mut out, shell, &nodes, n, vtol);
            let corner = verts.shell(&mut out, shell, ed.v[on as usize]);
            let v = if on { [node, corner] } else { [corner, node] };
            let edge = *parts.entry((e, k)).or_insert_with(|| {
                out.edges.push(Edge {
                    curve: ed.curve.clone(),
                    t,
                    v,
                    degenerate: false,
                    tol: ed.tol.max(vtol),
                });
                out.edges.len() - 1
            });
            if debug {
                eprintln!(
                    "    edge {e}'s rest from node {n}, {:.2e} long, lies in cell {beyond}: cut there",
                    (ed.curve.point(t[1]) - ed.curve.point(t[0])).norm()
                );
            }
            let pc = contact::curve_on(surf, &ed.curve, &ats, uv, 0.25 * vtol, true);
            cuts_on[beyond].push((edge, Curve::Nurbs(Rc::new(pc)), [n, n], t));
            along_edges += 1;
        }
        // The crossings' stretches the body holds within itself: no cuts.
        let mut drowned = 0;
        // The edges of stretches held by a third cell: they part their cells and tell nothing.
        let mut held_edges: std::collections::HashSet<usize> = Default::default();
        // The parts of the cells' edges that are a crossing's stretch.
        let mut laid_parts: std::collections::HashSet<usize> = Default::default();
        // The parts that are one edge with another edge's: whether they run the same way, and
        // the range of that other's.
        let mut one_with: HashMap<(usize, usize), (bool, [f64; 2])> = HashMap::new();
        // Each crossing's stretches between its nodes, with how deep the body holds each at its
        // middle: of one crossing nothing another's has to wait for.
        type Stretch = (Vec<(P2, P2, P3)>, [usize; 2], Option<f64>);
        let stretches = |tr: &mut Trace| -> Vec<Stretch> {
            // Each node's place along the crossing from where the node is, not from how it
            // was found: two nodes microns apart, one where two crossings' chords meet in
            // a face and one an edge's node by its foot, came the wrong way round, and the
            // crossing ending at them parted nothing.
            for c in &mut tr.cuts {
                let p = nodes[c.2].0;
                let last = tr.p.len().saturating_sub(2);
                let foot = (c.0.saturating_sub(1)..=(c.0 + 1).min(last))
                    .filter(|&k| k + 1 < tr.p.len())
                    .map(|k| {
                        let d = tr.p[k + 1] - tr.p[k];
                        let at = ((p - tr.p[k]).dot(&d) / d.norm_squared().max(tol::TINY))
                            .clamp(0.0, 1.0);
                        (k, at, (tr.p[k] + d * at - p).norm())
                    })
                    .min_by(|a, z| a.2.total_cmp(&z.2));
                if let Some((k, at, _)) = foot {
                    (c.0, c.1) = (k, at);
                }
            }
            tr.cuts
                .sort_by(|a, z| (a.0 as f64 + a.1).total_cmp(&(z.0 as f64 + z.1)));
            let mut runs: Vec<(Vec<(P2, P2, P3)>, [usize; 2])> = Vec::new();
            let mut now: Vec<(P2, P2, P3)> = Vec::new();
            let mut from = tr.ends[0];
            let mut next = 0;
            for k in 0..tr.p.len() {
                now.push((tr.q[0][k], tr.q[1][k], tr.p[k]));
                while next < tr.cuts.len() && tr.cuts[next].0 == k {
                    let c = tr.cuts[next];
                    let p = nodes[c.2].0;
                    while now.len() > 1 && (now[now.len() - 1].2 - p).norm() < 0.1 * h {
                        now.pop();
                    }
                    now.push((c.3[0], c.3[1], p));
                    runs.push((std::mem::take(&mut now), [from, c.2]));
                    now.push((c.3[0], c.3[1], p));
                    from = c.2;
                    next += 1;
                }
            }
            runs.push((now, [from, tr.ends[1]]));
            runs.into_par_iter()
                .filter_map(|(mut run, ends)| {
                    // (A point within a step's tenth of the one before folds the curve.)
                    let mut k = 1;
                    while k + 1 < run.len() {
                        if (run[k].2 - run[k - 1].2).norm() < 0.1 * h {
                            run.remove(k);
                        } else {
                            k += 1;
                        }
                    }
                    if run.len() < 2 || (run.len() == 2 && (run[0].2 - run[1].2).norm() <= vtol) {
                        return None;
                    }
                    // A stretch between two nodes is a crease all along or nowhere
                    // (`lean/Sweep/Trim.lean`, `bare_all_or_none`): one the body holds within
                    // itself at its middle is no cut.
                    let middle = match run.len() {
                        2 => {
                            let (mut mf, mut mg) = (
                                nalgebra::center(&run[0].0, &run[1].0),
                                nalgebra::center(&run[0].1, &run[1].1),
                            );
                            onto(
                                &shell.faces[tr.f[0]].surf,
                                &shell.faces[tr.f[1]].surf,
                                &mut mf,
                                &mut mg,
                                close,
                            )
                            .map(|m| (mf, mg, m))
                        }
                        n => Some(run[n / 2]),
                    };
                    let sunk = middle.map(|m| sunk_at(tr.f[0], tr.f[1], &m.0, &m.1, &m.2));
                    Some((run, ends, sunk))
                })
                .collect()
        };
        let all: Vec<(usize, Vec<Stretch>)> = traces
            .par_iter_mut()
            .enumerate()
            .filter(|(_, t)| !t.dead)
            .map(|(ti, tr)| (ti, stretches(tr)))
            .collect();
        // A crossing traced from two starts may have been left at two ends, one of them past
        // the other: whole the two are no repeat, but cut at their nodes they share stretches.
        // Two stretches of a crossing that share a point are one
        // (`lean/Sweep/Stretch.lean`, `same_stretch`), and one cut: laid twice, the pieces
        // either side of it were not parted.
        let mut found: HashMap<([usize; 2], [usize; 2]), Vec<Trace>> = HashMap::new();
        // The crossings' edges laid, by their two nodes: each with its nodes the way it runs and
        // its points and their places along it.
        type Crossing = (usize, [usize; 2], Vec<P3>, Vec<f64>);
        let mut laid: HashMap<[usize; 2], Vec<Crossing>> = HashMap::new();
        let mut shared = 0;
        let mut again = |tr: &Trace, run: &[(P2, P2, P3)], ends: [usize; 2]| -> bool {
            let turn = tr.f[0] > tr.f[1];
            let f = if turn { [tr.f[1], tr.f[0]] } else { tr.f };
            let of = |slot: usize| -> Vec<P2> {
                run.iter()
                    .map(|r| if (slot == 0) != turn { r.0 } else { r.1 })
                    .collect()
            };
            let this = Trace {
                f,
                q: [of(0), of(1)],
                p: run.iter().map(|r| r.2).collect(),
                ends,
                cuts: Vec::new(),
                dead: false,
            };
            // A point of the stretch well off its nodes: its middle.
            let mid = match this.p.len() {
                2 => nalgebra::center(&this.p[0], &this.p[1]),
                n => this.p[n / 2],
            };
            let surfs = (&shell.faces[f[0]].surf, &shell.faces[f[1]].surf);
            let known = found
                .entry((f, [ends[0].min(ends[1]), ends[0].max(ends[1])]))
                .or_default();
            if known.iter().any(|k| {
                k.passing(surfs, &mid, (close, vtol))
                    .is_some_and(|at| at.2.min(at.3) <= vtol)
            }) {
                return true;
            }
            known.push(this);
            false
        };
        // A stretch held by less than the vertices' tolerance still parts a cell where, left
        // out, the cuts at both its ends would stop in the open: each piece is kept or dropped
        // by its own count. (0.07 mm of a crossing 3 mm long, 1.5e-5 deep by a third cell beside
        // it: without it nothing of the crossing parted the sheet.)
        let bears: std::collections::HashSet<(usize, [usize; 2])> = {
            let mut meets: HashMap<(usize, usize), usize> = HashMap::new();
            for (ti, list) in &all {
                for (_, ends, sunk) in list {
                    if sunk.is_none_or(|d| d <= 0.0) {
                        for cell in traces[*ti].f {
                            for n in ends {
                                *meets.entry((cell, *n)).or_default() += 1;
                            }
                        }
                    }
                }
            }
            let on_rim = |cell: usize, n: usize| match nodes[n].1 {
                At::Edge(e, _) => face_edges[cell].contains(&e),
                At::Vertex(v) => (face_edges[cell].iter()).any(|&e| shell.edges[e].v.contains(&v)),
                At::Free => false,
            };
            let mut list = std::collections::HashSet::new();
            let mut faint: Vec<(usize, [usize; 2])> = Vec::new();
            for (ti, stretches) in &all {
                let f = traces[*ti].f;
                for (run, ends, sunk) in stretches {
                    let shallow = sunk.is_some_and(|d| d > 0.0 && d <= vtol)
                        && run
                            .iter()
                            .all(|r| sunk_at(f[0], f[1], &r.0, &r.1, &r.2) <= vtol);
                    let loose = |cell: usize| {
                        ends[0] != ends[1]
                            && ends
                                .iter()
                                .all(|&n| !on_rim(cell, n) && meets.get(&(cell, n)) == Some(&1))
                    };
                    if shallow && f.iter().any(|&cell| loose(cell)) {
                        list.insert((*ti, *ends));
                    } else if shallow {
                        faint.push((*ti, *ends));
                    }
                }
            }
            // And one that goes on with a crossing no cell holds: where a cell's crossing
            // with another comes to that one's edge and goes on over it as its crossing with
            // the cell beside, and no other crossing comes there, nothing changes whether the
            // body holds it (`lean/Sweep/Stretch.lean`, `bare_goes_on`). (One 0.2 mm long was
            // held 2.9e-5 deep, and the sheets' edges about it were left a ring.)
            let mut at_node: HashMap<usize, Vec<(usize, [usize; 2], bool)>> = HashMap::new();
            for (ti, stretches) in &all {
                for (_, ends, sunk) in stretches {
                    let bare = sunk.is_none_or(|d| d <= 0.0) || list.contains(&(*ti, *ends));
                    for n in ends {
                        at_node.entry(*n).or_default().push((*ti, *ends, bare));
                    }
                }
            }
            loop {
                let goes_on = |ti: usize, n: usize| -> bool {
                    let At::Edge(e, _) = nodes[n].1 else {
                        return false;
                    };
                    let mut others = at_node[&n].iter().filter(|x| {
                        x.0 != ti && {
                            let (mut a, mut z) = (traces[x.0].f, traces[ti].f);
                            a.sort_unstable();
                            z.sort_unstable();
                            a != z
                        }
                    });
                    let (Some(x), None) = (others.next(), others.next()) else {
                        return false;
                    };
                    let (f, g) = (traces[ti].f, traces[x.0].f);
                    (x.2 || list.contains(&(x.0, x.1)))
                        && (0..2).any(|i| {
                            (0..2).any(|j| {
                                f[i] == g[j]
                                    && face_edges[f[1 - i]].contains(&e)
                                    && face_edges[g[1 - j]].contains(&e)
                            })
                        })
                };
                let more: Vec<(usize, [usize; 2])> = faint
                    .iter()
                    .filter(|x| !list.contains(*x) && x.1.iter().any(|&n| goes_on(x.0, n)))
                    .copied()
                    .collect();
                if more.is_empty() {
                    break;
                }
                list.extend(more);
            }
            list
        };
        for (ti, stretches) in all {
            let tr = &traces[ti];
            for (mut run, ends, sunk) in stretches {
                if shown.is_some_and(|c| tr.f.contains(&c)) {
                    eprintln!(
                        "    trace {ti} of cells {:?}, stretch {ends:?} of {} points: held {sunk:?} deep at its middle",
                        tr.f,
                        run.len()
                    );
                    for (qf, qg, p) in &run {
                        let owns = owns_at(tr.f[0], tr.f[1], qf, qg);
                        let (d, k) = self.sunk_from(p, &owns, None);
                        let at: Vec<String> = owns
                            .iter()
                            .map(|&t| format!("{:.2e}", self.outside(t, p)))
                            .collect();
                        eprintln!(
                            "      {p:.5?} of instants {owns:.6?}, out of the body by {at:?} there, held {d:.2e} at {k:?}; slack {:.2e}, fit {close:.2e}",
                            self.slack
                        );
                        for (side, &t) in owns.iter().enumerate() {
                            if let contact::Own::Face(face) = own[tr.f[side.min(1)]] {
                                eprintln!("        at {t:.6}: {}", self.outside_by(t, p, face));
                                if let Some(t) = k {
                                    eprintln!("        at {t:.6}: {}", self.outside_by(t, p, face));
                                }
                            }
                        }
                    }
                }
                let held = sunk.is_some_and(|d| d > 0.0);
                if held && !bears.contains(&(ti, ends)) {
                    drowned += 1;
                    continue;
                }
                if again(tr, &run, ends) {
                    if debug {
                        eprintln!(
                            "    trace {ti} of cells {:?}: its stretch {ends:?} is another's, found twice",
                            tr.f
                        );
                    }
                    continue;
                }
                // (Between two of its rim nodes along their edge: outside the cell. And
                // between any two nodes of an edge its two cells share: past where a third
                // cell crosses that edge, the two cells' crossing ran on beside it for
                // 0.04 mm, 2e-5 mm off, and the sliver between was dropped with no other.)
                let rim = |node: usize| {
                    backs
                        .iter()
                        .find(|b| b.0 == ti && merged[b.1] == node)
                        .map(|b| b.2)
                };
                let on = |node: usize, e: usize| match nodes[node].1 {
                    At::Edge(x, _) => x == e,
                    At::Vertex(v) => shell.edges[e].v.contains(&v),
                    At::Free => false,
                };
                let along = match (rim(ends[0]), rim(ends[1])) {
                    (Some(e), Some(z)) if e == z => Some(e),
                    _ => face_edges[tr.f[0]].iter().copied().find(|&e| {
                        face_edges[tr.f[1]].contains(&e) && on(ends[0], e) && on(ends[1], e)
                    }),
                };
                if let Some(e) = along {
                    let ed = &shell.edges[e];
                    let beside = |p: &P3| {
                        (ed.curve.point(ed.curve.closest(p, ed.t[0], ed.t[1])) - p).norm()
                            <= 0.02 * h
                    };
                    if run.iter().all(|r| beside(&r.2))
                        && run
                            .windows(2)
                            .all(|w| beside(&nalgebra::center(&w[0].2, &w[1].2)))
                    {
                        continue;
                    }
                }
                // A crossing along an edge of one of its faces is that edge, a cut of the
                // other face only.
                // (From corner to corner of it: a node beside one is it only where no other
                // crossing goes on from there, which would be left loose.)
                let alone = |n: usize| {
                    let others = traces.iter().enumerate().filter(|&(tz, t)| {
                        tz != ti
                            && !t.dead
                            && (t.ends.iter().any(|&z| merged[z] == n)
                                || t.cuts.iter().any(|c| merged[c.2] == n))
                    });
                    others.count() == 0
                };
                let lies_on = (0..2).find_map(|slot| {
                    let near = |n: usize, v: usize| {
                        matches!(nodes[n].1, At::Vertex(x) if x == v)
                            || ((nodes[n].0 - shell.verts[v].p).norm() <= 4.0 * vtol && alone(n))
                    };
                    let mid = run[run.len() / 2].2;
                    face_edges[tr.f[slot]]
                        .iter()
                        .copied()
                        .find(|&e| {
                            let ed = &shell.edges[e];
                            !ed.degenerate
                                && {
                                    let ([a, z], [va, vz]) = (ends, ed.v);
                                    (near(a, va) && near(z, vz)) || (near(a, vz) && near(z, va))
                                }
                                && on_edge[e].is_empty()
                                && {
                                    let s = ed.curve.closest(&mid, ed.t[0], ed.t[1]);
                                    (ed.curve.point(s) - mid).norm() <= 4.0 * vtol
                                }
                        })
                        .map(|e| (slot, e))
                });
                if let Some((slot, e)) = lies_on {
                    let ed = &shell.edges[e];
                    let other = tr.f[1 - slot];
                    let so = &shell.faces[other].surf;
                    let ts: Vec<f64> = (0..=16)
                        .map(|k| ed.t[0] + (ed.t[1] - ed.t[0]) * k as f64 / 16.0)
                        .collect();
                    let mut hint: Option<(f64, f64)> = None;
                    let uv: Vec<P3> = ts
                        .iter()
                        .map(|&t| {
                            let p = ed.curve.point(t);
                            // (From the crossing's own point nearest: the sheet may fold.)
                            let near = run
                                .iter()
                                .min_by(|a, z| (a.2 - p).norm().total_cmp(&(z.2 - p).norm()))
                                .map(|r| if slot == 0 { r.1 } else { r.0 });
                            let from = hint.or(near.map(|q| (q.x, q.y)));
                            let (u, v) = so.project(&p, from);
                            hint = Some((u, v));
                            P3::new(u, v, 0.0)
                        })
                        .collect();
                    let v = [
                        verts.shell(&mut out, shell, ed.v[0]),
                        verts.shell(&mut out, shell, ed.v[1]),
                    ];
                    let edge = *parts.entry((e, 0)).or_insert_with(|| {
                        out.edges.push(Edge {
                            curve: ed.curve.clone(),
                            t: ed.t,
                            v,
                            degenerate: false,
                            tol: ed.tol.max(vtol),
                        });
                        out.edges.len() - 1
                    });
                    if held {
                        held_edges.insert(edge);
                    }
                    let on_nodes = if (nodes[ends[0]].0 - shell.verts[ed.v[0]].p).norm()
                        <= (nodes[ends[1]].0 - shell.verts[ed.v[0]].p).norm()
                    {
                        ends
                    } else {
                        [ends[1], ends[0]]
                    };
                    cuts_on[other].push((
                        edge,
                        Curve::Nurbs(Rc::new(contact::curve_on(
                            so,
                            &ed.curve,
                            &ts,
                            uv,
                            0.25 * vtol,
                            true,
                        ))),
                        on_nodes,
                        ed.t,
                    ));
                    if let Some(c) = shell.faces[tr.f[slot]]
                        .loops
                        .iter()
                        .flatten()
                        .find(|c| c.edge == e)
                    {
                        laid_on.insert(edge, (tr.f[slot], c.pc.clone(), c.fwd));
                    }
                    along_edges += 1;
                    continue;
                }
                // And one between two nodes next to each other on such an edge, that part of it.
                let part_on = |slot: usize| {
                    face_edges[tr.f[slot]].iter().copied().find_map(|e| {
                        let ed = &shell.edges[e];
                        if ed.degenerate || face_edges[tr.f[1 - slot]].contains(&e) {
                            return None;
                        }
                        let at = ends.map(|n| on_edge[e].iter().position(|x| x.1 == n));
                        let ([Some(a), Some(z)], true) = (at, ends[0] != ends[1]) else {
                            return None;
                        };
                        let beside = |p: &P3| {
                            let s = ed.curve.closest(p, ed.t[0], ed.t[1]);
                            (ed.curve.point(s) - p).norm() <= vtol
                        };
                        let t = [on_edge[e][a.min(z)].0, on_edge[e][a.max(z)].0];
                        (a.abs_diff(z) == 1
                            && t[0] < t[1]
                            && run.iter().all(|r| beside(&r.2))
                            && run
                                .windows(2)
                                .all(|w| beside(&nalgebra::center(&w[0].2, &w[1].2))))
                        .then_some((slot, e, a.max(z), t, a < z))
                    })
                };
                let on = [part_on(0), part_on(1)];
                if let Some((slot, e, k, t, fwd)) = on[0].or(on[1]) {
                    let ed = &shell.edges[e];
                    let other = tr.f[1 - slot];
                    let so = &shell.faces[other].surf;
                    let ts: Vec<f64> = (0..=16)
                        .map(|i| t[0] + (t[1] - t[0]) * i as f64 / 16.0)
                        .collect();
                    let there = |r: &(P2, P2, P3)| if slot == 0 { r.1 } else { r.0 };
                    let mut hint: Option<(f64, f64)> = None;
                    let mut uv: Vec<P3> = ts
                        .iter()
                        .map(|&t| {
                            let p = ed.curve.point(t);
                            let near = run
                                .iter()
                                .min_by(|a, z| (a.2 - p).norm().total_cmp(&(z.2 - p).norm()))
                                .map(there);
                            let from = hint.or(near.map(|q| (q.x, q.y)));
                            let (u, v) = so.project(&p, from);
                            hint = Some((u, v));
                            P3::new(u, v, 0.0)
                        })
                        .collect();
                    // (Its ends where the crossing's own are in that cell.)
                    let of = [there(&run[0]), there(&run[run.len() - 1])];
                    let on_nodes = if fwd { ends } else { [ends[1], ends[0]] };
                    let (a, z) = if fwd { (of[0], of[1]) } else { (of[1], of[0]) };
                    uv[0] = P3::new(a.x, a.y, 0.0);
                    uv[16] = P3::new(z.x, z.y, 0.0);
                    let v = on_nodes.map(|n| verts.node(&mut out, shell, &nodes, n, vtol));
                    let edge = *parts.entry((e, k)).or_insert_with(|| {
                        out.edges.push(Edge {
                            curve: ed.curve.clone(),
                            t,
                            v,
                            degenerate: false,
                            tol: ed.tol.max(vtol),
                        });
                        out.edges.len() - 1
                    });
                    if held {
                        held_edges.insert(edge);
                    }
                    laid_parts.insert(edge);
                    // And on an edge of either, the two parts and the stretch are one edge, the
                    // boundary of all the cells at either: no cut of these two. (A cut of the
                    // one along the other's edge left that cell's own a second edge there.)
                    if let (Some(_), Some((_, e2, k2, _, fwd2))) = (on[0], on[1])
                        && !parts.contains_key(&(e2, k2))
                    {
                        parts.insert((e2, k2), edge);
                        one_with.insert((e2, k2), (fwd == fwd2, t));
                        if debug {
                            eprintln!(
                                "    crossing of cells {:?} between nodes {ends:?} lies along edges {e} and {e2}: those parts one edge",
                                tr.f
                            );
                        }
                        along_edges += 1;
                        continue;
                    }
                    if debug {
                        eprintln!(
                            "    crossing of cells {:?} between nodes {ends:?} lies along edge {e}: that part of it",
                            tr.f
                        );
                    }
                    let pc = contact::curve_on(so, &ed.curve, &ts, uv, 0.25 * vtol, true);
                    cuts_on[other].push((edge, Curve::Nurbs(Rc::new(pc)), on_nodes, t));
                    let mut own = shell.faces[tr.f[slot]].loops.iter().flatten();
                    if let Some(c) = own.find(|c| c.edge == e) {
                        laid_on.insert(edge, (tr.f[slot], c.pc.clone(), c.fwd));
                    }
                    along_edges += 1;
                    continue;
                }
                // Ended at a corner of a cell it left 1e-3 mm before, through the side
                // beside the corner, the crossing's last points lay outside the cell: its
                // curve there crossed the cell's own edge, and the cell was cut by nothing.
                let inside = |r: &(P2, P2, P3)| {
                    within(&polys[tr.f[0]], &r.0) && within(&polys[tr.f[1]], &r.1)
                };
                while run.len() > 2 && !inside(&run[run.len() - 2]) {
                    run.remove(run.len() - 2);
                }
                while run.len() > 2 && !inside(&run[1]) {
                    run.remove(1);
                }
                refine(
                    &shell.faces[tr.f[0]].surf,
                    &shell.faces[tr.f[1]].surf,
                    [&polys[tr.f[0]], &polys[tr.f[1]]],
                    &mut run,
                    0.25 * vtol,
                    close,
                );
                let mut at = vec![0.0];
                for w in run.windows(2) {
                    at.push(at[at.len() - 1] + (w[1].2 - w[0].2).norm().max(tol::TINY));
                }
                if crate::native::env_flag!("CADRS_SWEEP_REFINE") {
                    eprintln!(
                        "      refine: the crossing of cells {:?}, {:.4} long, through {} points: at {:?}; in the first {:?}; in the second {:?}",
                        tr.f,
                        at[at.len() - 1],
                        run.len(),
                        at.iter().map(|t| format!("{t:.6}")).collect::<Vec<_>>(),
                        run.iter()
                            .map(|r| format!("{:.5} {:.5}", r.0.x, r.0.y))
                            .collect::<Vec<_>>(),
                        run.iter()
                            .map(|r| format!("{:.5} {:.5}", r.1.x, r.1.y))
                            .collect::<Vec<_>>()
                    );
                }
                let deg = 3.min(run.len() - 1);
                let pts: Vec<P3> = run.iter().map(|r| r.2).collect();
                let curve =
                    Curve::Nurbs(Rc::new(NurbsCurve::interpolate(&pts, &at, deg, None, None)));
                // Near a point of three cells their three crossings may all run from one node
                // to another within the vertices' tolerance of each other: one edge then, cut
                // into each cell once. Laid as two in a cell they bound nothing between them,
                // their order about the nodes is rounding, and the cell was not parted there.
                let key = [ends[0].min(ends[1]), ends[0].max(ends[1])];
                let beside = |q: &P3, c: &Curve, end: f64| {
                    (c.point(c.closest(q, 0.0, end)) - q).norm() <= vtol
                };
                let one = laid
                    .get(&key)
                    .filter(|_| ends[0] != ends[1])
                    .and_then(|known| {
                        known.iter().find(|(e, _, ps, ats)| {
                            let mids = |ps: &[P3]| -> Vec<P3> {
                                ps.windows(2)
                                    .map(|w| nalgebra::center(&w[0], &w[1]))
                                    .chain(ps.iter().copied())
                                    .collect()
                            };
                            mids(&pts)
                                .iter()
                                .all(|q| beside(q, &out.edges[*e].curve, ats[ats.len() - 1]))
                                && mids(ps).iter().all(|q| beside(q, &curve, at[at.len() - 1]))
                        })
                    });
                if let Some((edge, on_nodes, ps, ats)) = one {
                    shared += 1;
                    if !held {
                        held_edges.remove(edge);
                    }
                    if debug {
                        eprintln!(
                            "    trace {ti} of cells {:?}: its stretch {ends:?} is edge {edge}, of other cells",
                            tr.f
                        );
                    }
                    let edge_curve = out.edges[*edge].curve.clone();
                    for slot in 0..2 {
                        let cell = tr.f[slot];
                        if cuts_on[cell].iter().any(|c| c.0 == *edge) {
                            continue;
                        }
                        let surf = &shell.faces[cell].surf;
                        let uv: Vec<P3> = ps
                            .iter()
                            .map(|p| {
                                let near = run
                                    .iter()
                                    .min_by(|a, z| (a.2 - p).norm().total_cmp(&(z.2 - p).norm()))
                                    .map(|r| if slot == 0 { r.0 } else { r.1 });
                                let (u, v) = surf.project(p, near.map(|q| (q.x, q.y)));
                                P3::new(u, v, 0.0)
                            })
                            .collect();
                        cuts_on[cell].push((
                            *edge,
                            Curve::Nurbs(Rc::new(contact::curve_on(
                                surf,
                                &edge_curve,
                                ats,
                                uv,
                                0.25 * vtol,
                                true,
                            ))),
                            *on_nodes,
                            [0.0, ats[ats.len() - 1]],
                        ));
                    }
                    continue;
                }
                let v = ends.map(|n| verts.node(&mut out, shell, &nodes, n, vtol));
                if held {
                    held_edges.insert(out.edges.len());
                }
                laid.entry(key)
                    .or_default()
                    .push((out.edges.len(), ends, pts.clone(), at.clone()));
                out.edges.push(Edge {
                    curve: curve.clone(),
                    t: [0.0, at[at.len() - 1]],
                    v,
                    degenerate: false,
                    tol: vtol,
                });
                for slot in 0..2 {
                    let uv: Vec<P3> = run
                        .iter()
                        .map(|r| {
                            let q = if slot == 0 { r.0 } else { r.1 };
                            P3::new(q.x, q.y, 0.0)
                        })
                        .collect();
                    // (Where the faces all but touch no point of both is found between two
                    // of the crossing's: its cubic's own feet in each face are.)
                    cuts_on[tr.f[slot]].push((
                        out.edges.len() - 1,
                        Curve::Nurbs(Rc::new(contact::curve_on(
                            &shell.faces[tr.f[slot]].surf,
                            &curve,
                            &at,
                            uv,
                            0.25 * vtol,
                            true,
                        ))),
                        ends,
                        [0.0, at[at.len() - 1]],
                    ));
                }
            }
        }
        if debug && shared > 0 {
            eprintln!("  crossings: {shared} stretches are edges of other cells' crossings");
        }
        if debug {
            let strays = |curve: &Curve, pc: &Curve, surf: &Surface, t: [f64; 2]| {
                (0..=32)
                    .map(|k| {
                        let s = k as f64 / 32.0;
                        let at = t[0] + (t[1] - t[0]) * s;
                        let q = pc.point(at);
                        ((surf.eval(q.x, q.y) - curve.point(at)).norm(), s)
                    })
                    .max_by(|a, z| a.0.total_cmp(&z.0))
                    .unwrap_or((0.0, 0.0))
            };
            for (fi, cuts) in cuts_on.iter().enumerate() {
                for (edge, pc, _, range) in cuts {
                    let e = &out.edges[*edge];
                    let (gap, at) = strays(&e.curve, pc, &shell.faces[fi].surf, *range);
                    if gap > e.tol {
                        eprintln!(
                            "    cell {fi}: its curve along cut {edge} ({}, {:.3} long) strays {gap:.2e} at {at:.2} (tolerance {:.2e})",
                            if laid_on.contains_key(edge) {
                                "an edge laid in it"
                            } else {
                                "a crossing"
                            },
                            range[1] - range[0],
                            e.tol
                        );
                    }
                }
            }
            for (fi, f) in shell.faces.iter().enumerate() {
                for c in f.loops.iter().flatten() {
                    let e = &shell.edges[c.edge];
                    if e.degenerate {
                        continue;
                    }
                    let (gap, at) = strays(&e.curve, &c.pc, &f.surf, e.t);
                    if gap > e.tol {
                        eprintln!(
                            "    cell {fi}: its curve along its own edge {} strays {gap:.2e} at {at:.2} (tolerance {:.2e})",
                            c.edge, e.tol
                        );
                    }
                }
            }
        }
        let (mut pieces, mut kept, mut whole, mut parted) = (0, 0, 0, 0);
        let mut turned_over = 0;
        let mut made_from: Vec<usize> = Vec::new();
        // A point within each kept piece, in its sheet's parameters.
        let mut insides: Vec<Option<P2>> = Vec::new();
        // The cells' pieces, each to be kept or dropped: its cell, its loops and them in
        // (u, v), and whether it is a cell no crossing cuts.
        let mut made: Vec<(usize, Vec<Vec<Piece>>, Vec<Vec<P2>>, bool)> = Vec::new();
        let mut pruned: Vec<(usize, usize)> = Vec::new();
        // Each cell's boundary as arcs, their vertices, and its cuts that reach the boundary
        // or one another at both ends.
        type Laid = (
            usize,
            Vec<Vec<Piece>>,
            std::collections::HashSet<usize>,
            Vec<Piece>,
        );
        let mut laid: Vec<Laid> = Vec::new();
        // (The cuts of a cell less those an end of which nothing else comes to.)
        let anchor = |fi: usize,
                      anchored: &std::collections::HashSet<usize>,
                      cuts: &mut Vec<Piece>,
                      pruned: &mut Vec<(usize, usize)>| {
            for _ in 0..cuts.len() {
                let mut uses: HashMap<usize, usize> = HashMap::new();
                for v in cuts.iter().flat_map(|c| c.v) {
                    *uses.entry(v).or_default() += 1;
                }
                let before = cuts.len();
                cuts.retain(|c| {
                    let keep =
                        c.v[0] != c.v[1] && c.v.iter().all(|v| anchored.contains(v) || uses[v] > 1);
                    if !keep {
                        pruned.push((fi, c.edge));
                    }
                    keep
                });
                if cuts.len() == before {
                    break;
                }
            }
        };
        for fi in (0..nf).filter(|&fi| live[fi] || !cuts_on[fi].is_empty()) {
            let f = &shell.faces[fi];
            let mut boundary: Vec<Vec<Piece>> = Vec::new();
            for l in &f.loops {
                let mut arcs: Vec<Piece> = Vec::new();
                for c in l {
                    let e = &shell.edges[c.edge];
                    let mut stops: Vec<(f64, Option<usize>)> = vec![(e.t[0], None)];
                    stops.extend(on_edge[c.edge].iter().map(|&(s, n)| (s, Some(n))));
                    stops.push((e.t[1], None));
                    let mut of: Vec<Piece> = Vec::new();
                    for k in 0..stops.len() - 1 {
                        let mut end = |stop: (f64, Option<usize>), which: usize| match stop.1 {
                            Some(n) => verts.node(&mut out, shell, &nodes, n, vtol),
                            None => verts.shell(&mut out, shell, e.v[which]),
                        };
                        let v = [end(stops[k], 0), end(stops[k + 1], 1)];
                        let t = [stops[k].0, stops[k + 1].0];
                        let edge = *parts.entry((c.edge, k)).or_insert_with(|| {
                            out.edges.push(Edge {
                                curve: e.curve.clone(),
                                t,
                                v,
                                degenerate: e.degenerate,
                                tol: e.tol,
                            });
                            out.edges.len() - 1
                        });
                        // (Another cell's edge, the same part as this: its curve in this one.)
                        if let Some(&(same, range)) = one_with.get(&(c.edge, k)) {
                            let share = |i: usize| i as f64 / 16.0;
                            let ats: Vec<f64> = (0..=16)
                                .map(|i| range[0] + (range[1] - range[0]) * share(i))
                                .collect();
                            let uv: Vec<P3> = (0..=16)
                                .map(|i| {
                                    let w = if same { share(i) } else { 1.0 - share(i) };
                                    let own = c.pc.point(t[0] + (t[1] - t[0]) * w);
                                    if i == 0 || i == 16 {
                                        return own;
                                    }
                                    let p = out.edges[edge].curve.point(ats[i]);
                                    let (u, v) = f.surf.project(&p, Some((own.x, own.y)));
                                    P3::new(u, v, 0.0)
                                })
                                .collect();
                            let curve = &out.edges[edge].curve;
                            let pc = contact::curve_on(&f.surf, curve, &ats, uv, 0.25 * vtol, true);
                            of.push(Piece {
                                edge,
                                fwd: c.fwd == same,
                                pc: Curve::Nurbs(Rc::new(pc)),
                                t: range,
                                v: if c.fwd { v } else { [v[1], v[0]] },
                                cut: false,
                                deg: false,
                            });
                            continue;
                        }
                        of.push(Piece {
                            edge,
                            fwd: c.fwd,
                            pc: c.pc.clone(),
                            t,
                            v: if c.fwd { v } else { [v[1], v[0]] },
                            cut: false,
                            deg: e.degenerate,
                        });
                    }
                    if !c.fwd {
                        of.reverse();
                    }
                    arcs.extend(of);
                }
                boundary.push(arcs);
            }
            // The cuts that reach the boundary or one another at both ends.
            let anchored: std::collections::HashSet<usize> =
                boundary.iter().flatten().flat_map(|a| a.v).collect();
            let mut cuts: Vec<Piece> = cuts_on[fi]
                .iter()
                .map(|(edge, pc, _, range)| Piece {
                    edge: *edge,
                    fwd: true,
                    pc: pc.clone(),
                    t: *range,
                    v: out.edges[*edge].v,
                    cut: true,
                    deg: false,
                })
                .collect();
            if debug {
                let mut uses: HashMap<usize, usize> = HashMap::new();
                for v in cuts.iter().flat_map(|c| c.v) {
                    *uses.entry(v).or_default() += 1;
                }
                for (c, from) in cuts.iter().zip(&cuts_on[fi]) {
                    for k in 0..2 {
                        if !anchored.contains(&c.v[k]) && uses[&c.v[k]] == 1 {
                            let n = from.2[k];
                            let by = (face_edges[fi].iter())
                                .filter(|&&e| !shell.edges[e].degenerate)
                                .map(|&e| {
                                    let x = &shell.edges[e];
                                    let s = x.curve.closest(&nodes[n].0, x.t[0], x.t[1]);
                                    (e, (x.curve.point(s) - nodes[n].0).norm())
                                })
                                .min_by(|a, z| a.1.total_cmp(&z.1))
                                .unwrap_or((usize::MAX, f64::INFINITY));
                            eprintln!(
                                "    cell {fi}: a cut of {:.3} with cells {:?} ends loose at node {n} {:?}, {:.2e} from the cell's edge {:?}{}",
                                from.3[1] - from.3[0],
                                traces
                                    .iter()
                                    .filter(|t| {
                                        t.f.contains(&fi)
                                            && (t.ends.contains(&n)
                                                || t.cuts.iter().any(|c| merged[c.2] == n))
                                    })
                                    .map(|t| t.f[usize::from(t.f[0] == fi)])
                                    .collect::<Vec<_>>(),
                                nodes[n].1,
                                by.1,
                                by.0,
                                match nodes[n].1 {
                                    At::Edge(e, _) => format!(
                                        ", {:.2e} and {:.2e} from its ends (h {h:.2e}, vtol {vtol:.2e}), an edge of cells {:?}",
                                        (shell.verts[shell.edges[e].v[0]].p - nodes[n].0).norm(),
                                        (shell.verts[shell.edges[e].v[1]].p - nodes[n].0).norm(),
                                        edge_faces[e]
                                            .iter()
                                            .map(|&f| (f, live[f]))
                                            .collect::<Vec<_>>()
                                    ),
                                    _ => String::new(),
                                }
                            );
                        }
                    }
                }
            }
            anchor(fi, &anchored, &mut cuts, &mut pruned);
            laid.push((fi, boundary, anchored, cuts));
        }
        // A cut from end to end of one arc of its cell's boundary, an end of which nothing
        // comes to in its other cell, is no cut of this one: a crossing's first piece, from a
        // vertex along its cell's edge to where the crossing leaves that edge, parted
        // nothing, and beside it the cuts' ways out of their node were taken in the wrong
        // order (a torus's bare piece stayed in the cell around it). (Only such a one: out of
        // both cells go all loose cuts where no crease is missing, `lean/Sweep/Loose.lean`,
        // `creases_survive`; where one is, those it would have held go after one another, and
        // a glyph's whole crossings went so.)
        let loose: std::collections::HashSet<usize> = pruned.iter().map(|p| p.1).collect();
        let stubs: std::collections::HashSet<usize> = laid
            .iter()
            .flat_map(|(_, boundary, _, cuts)| {
                cuts.iter()
                    .filter(|c| {
                        loose.contains(&c.edge)
                            && boundary
                                .iter()
                                .flatten()
                                .any(|a| a.v == c.v || a.v == [c.v[1], c.v[0]])
                    })
                    .map(|c| c.edge)
            })
            .collect();
        for (fi, _, anchored, cuts) in &mut laid {
            if cuts.iter().any(|c| stubs.contains(&c.edge)) {
                cuts.retain(|c| {
                    let keep = !stubs.contains(&c.edge);
                    if !keep {
                        pruned.push((*fi, c.edge));
                    }
                    keep
                });
                anchor(*fi, anchored, cuts, &mut pruned);
            }
        }
        // A cut one of its cells has not, for a loose end there, is an edge of one cell's pieces
        // alone: no closed body has it, whatever is kept. Out of the other cell too, where
        // that leaves nothing loose (`lean/Sweep/Loose.lean`, `not_crease_of_loose`): a
        // crossing found as far as an edge past which the two sheets lie too near one another
        // for it to be followed.
        let lost: std::collections::HashSet<usize> = pruned.iter().map(|p| p.1).collect();
        for (fi, _, anchored, cuts) in &mut laid {
            let mut k = 0;
            while k < cuts.len() {
                let others = |v: usize| {
                    cuts.iter()
                        .enumerate()
                        .filter(|(j, c)| *j != k && c.v.contains(&v))
                        .count()
                };
                if lost.contains(&cuts[k].edge)
                    && cuts[k]
                        .v
                        .iter()
                        .all(|&v| anchored.contains(&v) || others(v) != 1)
                {
                    pruned.push((*fi, cuts[k].edge));
                    cuts.remove(k);
                } else {
                    k += 1;
                }
            }
        }
        for (fi, boundary, _, cuts) in laid {
            let f = &shell.faces[fi];
            if shown == Some(fi) {
                for c in &cuts_on[fi] {
                    let other: Vec<usize> = traces
                        .iter()
                        .filter(|t| t.f.contains(&fi) && t.ends.iter().any(|e| c.2.contains(e)))
                        .map(|t| if t.f[0] == fi { t.f[1] } else { t.f[0] })
                        .collect();
                    // How far it runs from the cell's own boundary, at its farthest.
                    let cut = &out.edges[c.0];
                    let off = (1..16)
                        .map(|k| {
                            cut.curve
                                .point(cut.t[0] + (cut.t[1] - cut.t[0]) * k as f64 / 16.0)
                        })
                        .map(|p| {
                            face_edges[fi]
                                .iter()
                                .map(|&e| {
                                    let e = &shell.edges[e];
                                    (e.curve.point(e.curve.closest(&p, e.t[0], e.t[1])) - p).norm()
                                })
                                .fold(f64::INFINITY, f64::min)
                        })
                        .fold(0.0, f64::max);
                    eprintln!(
                        "    cut {} ({:.3} long) from node {} {:?} to node {} {:?}, kept {}, with one of cells {other:?}, at most {off:.2e} from the cell's boundary",
                        c.0,
                        c.3[1] - c.3[0],
                        c.2[0],
                        nodes[c.2[0]].1,
                        c.2[1],
                        nodes[c.2[1]].1,
                        cuts.iter().any(|x| x.edge == c.0)
                    );
                }
            }
            if cuts.is_empty() {
                let mut parts = pinched(&f.surf, boundary, &out.verts, vtol);
                if parts.len() == 1 {
                    whole += 1;
                    made.push((fi, parts.remove(0), polys[fi].clone(), true));
                    continue;
                }
                parted += 1;
                for loops in parts {
                    let polys = outlines(&loops);
                    made.push((fi, loops, polys, false));
                }
                continue;
            }
            if shown == Some(fi) {
                for (li, l) in boundary.iter().enumerate() {
                    for a in l {
                        eprintln!(
                            "    loop {li}: edge {} fwd {} v {:?} uv {:.4?} -> {:.4?}",
                            a.edge,
                            a.fwd,
                            a.v,
                            a.uv_at(0.0),
                            a.uv_at(1.0)
                        );
                    }
                }
                for a in &cuts {
                    eprintln!(
                        "    cut: edge {} v {:?} uv {:.4?} -> {:.4?} -> {:.4?}",
                        a.edge,
                        a.v,
                        a.uv_at(0.0),
                        a.uv_at(0.5),
                        a.uv_at(1.0)
                    );
                }
                for a in boundary.iter().flatten().chain(&cuts) {
                    eprintln!(
                        "    arc {} (cut {}): {:?}",
                        a.edge,
                        a.cut,
                        [
                            0.0, 0.00001, 0.0001, 0.001, 0.01, 0.99, 0.999, 0.9999, 0.99999, 1.0
                        ]
                        .map(|t| {
                            let q = a.uv_at(t);
                            format!("({:.7}, {:.9})", q.x, q.y)
                        })
                    );
                }
                eprintln!("    sense {}", f.sense);
            }
            super::super::split::SHOWN.with(|s| s.set(shown == Some(fi)));
            let split = split_face(&f.surf, !f.sense, &boundary, &cuts).faces;
            super::super::split::SHOWN.with(|s| s.set(false));
            if debug {
                let used: std::collections::HashSet<usize> = split
                    .iter()
                    .flatten()
                    .flatten()
                    .filter(|a| a.cut)
                    .map(|a| a.edge)
                    .collect();
                if split.is_empty() || used.len() < cuts.len() {
                    eprintln!(
                        "    cell {fi}: {} cuts kept of {}, split into {} pieces that use {} of them",
                        cuts.len(),
                        cuts_on[fi].len(),
                        split.len(),
                        used.len()
                    );
                }
            }
            for piece in split {
                let parts = pinched(&f.surf, piece, &out.verts, vtol);
                parted += parts.len() - 1;
                for loops in parts {
                    let polys = outlines(&loops);
                    made.push((fi, loops, polys, false));
                }
            }
        }
        // (`CADRS_SWEEP_CELL=<n>`: that cell's pieces over its box, a letter each.)
        if let Some(fi) = shown.filter(|_| debug) {
            let window: Vec<f64> = std::env::var("CADRS_SWEEP_MAP")
                .ok()
                .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
                .unwrap_or_default();
            let ((u0, u1), (v0, v1)) = match window[..] {
                [u0, u1, v0, v1] => ((u0, u1), (v0, v1)),
                _ => shell.faces[fi].surf.param_box(),
            };
            let of: Vec<&Vec<Vec<P2>>> = made.iter().filter(|m| m.0 == fi).map(|m| &m.2).collect();
            for j in 0..=24 {
                let v = v0 + (v1 - v0) * j as f64 / 24.0;
                let line: String = (0..=64)
                    .map(|i| {
                        let q = P2::new(u0 + (u1 - u0) * i as f64 / 64.0, v);
                        of.iter()
                            .position(|polys| within(polys, &q))
                            .map_or(' ', |k| (b'a' + (k % 26) as u8) as char)
                    })
                    .collect();
                eprintln!("    piece {v:8.4} |{line}|");
            }
            // (And how deep the body holds it there: a dot where it is bare, else the depth's
            // first place after the point.)
            use rayon::prelude::*;
            let deep: Vec<String> = (0..=24)
                .into_par_iter()
                .map(|j| {
                    let v = v0 + (v1 - v0) * j as f64 / 24.0;
                    (0..=64)
                        .map(|i| {
                            let q = P2::new(u0 + (u1 - u0) * i as f64 / 64.0, v);
                            if !of.iter().any(|polys| within(polys, &q)) {
                                return ' ';
                            }
                            let p = shell.faces[fi].surf.eval(q.x, q.y);
                            let own = instant(fi, &q).map_or(0.5, |t| t.clamp(0.0, 1.0));
                            let sunk = self.sunk(&p, &[own]);
                            if sunk > 0.0 {
                                (b'0' + (-sunk.log10()).ceil().clamp(0.0, 9.0) as u8) as char
                            } else {
                                '.'
                            }
                        })
                        .collect()
                })
                .collect();
            for (j, line) in deep.iter().enumerate() {
                let v = v0 + (v1 - v0) * j as f64 / 24.0;
                eprintln!("    depth {v:8.5} |{line}|");
            }
            // (At the middle of every other row: when it is held deepest, and by which face
            // it is nearest to then.)
            for j in (1..24).step_by(2) {
                let v = v0 + (v1 - v0) * j as f64 / 24.0;
                let at = |i: usize| P2::new(u0 + (u1 - u0) * i as f64 / 64.0, v);
                let on: Vec<usize> = (0..=64)
                    .filter(|&i| of.iter().any(|polys| within(polys, &at(i))))
                    .collect();
                let Some(&i) = on.get(on.len() / 2) else {
                    continue;
                };
                let q = at(i);
                let p = shell.faces[fi].surf.eval(q.x, q.y);
                let own = instant(fi, &q).map_or(0.5, |t| t.clamp(0.0, 1.0));
                let (deep, when) = self.sunk_when(&p, &[own]);
                let by = when.map(|t| self.md.nearest(&Self::seat(&self.motion.place(t), &p)));
                eprintln!(
                    "    held ({:.5}, {v:.5}) at {:.4?}, its own t {own:.5}: {deep:.2e} deep at {when:.5?}, nearest {by:?}",
                    q.x,
                    p.coords.as_slice()
                );
            }
        }
        if debug {
            eprintln!(
                "  crossings: {} pieces cut, {parted} of them at a pinch, by {:.1} s",
                made.len(),
                t0.elapsed().as_secs_f64()
            );
        }
        // Rossignac's step 7: a piece is kept or dropped whole, by the count of the body's
        // spans on its low side.
        let both = both || debug;
        // A piece with no other piece along one of its edges, the edge's other cell being a
        // contact left out as within the sweep, is no boundary of the sweep: about an edge
        // the count goes up or down by one across each piece and comes back, so the pieces
        // on the boundary are even in number, and what was left out is none of them
        // (`lean/Sweep/Parity.lean`, `buried_of_alone`). No witness says
        // otherwise: a count of zero an offset away tells only that the piece is held no
        // deeper than the offset (`lean/Sweep/Prune.lean`, `not_heldDeeper_near`). An edge
        // another cell's crossing is laid along has that cell's pieces too, and is not such.
        // (A thread turned in its own mesh: a strip six microns wide between such an edge
        // and two crossings beside it, the body's depth along it under a millionth of a
        // millimetre either way.) Where a contact was refused an edge with one cell may be
        // beside that instead, and none is told by this.
        // (`CADRS_SWEEP_ALONE=0`: not told by this.)
        let by_alone = std::env::var("CADRS_SWEEP_ALONE").map_or(true, |v| v != "0");
        let alone: Vec<bool> = if by_alone
            && self.unburied.load(std::sync::atomic::Ordering::Relaxed) == 0
        {
            let mut along: HashMap<usize, usize> = HashMap::new();
            for a in made.iter().flat_map(|m| m.1.iter().flatten()) {
                if !a.deg {
                    *along.entry(a.edge).or_default() += 1;
                }
            }
            let of_shell: HashMap<usize, usize> = parts.iter().map(|(k, v)| (*v, k.0)).collect();
            let mut cells: HashMap<usize, usize> = HashMap::new();
            for c in shell.faces.iter().flat_map(|f| f.loops.iter().flatten()) {
                *cells.entry(c.edge).or_default() += 1;
            }
            if debug {
                for (k, m) in made.iter().enumerate() {
                    let edges: Vec<(usize, usize)> =
                        m.1.iter()
                            .flatten()
                            .filter(|a| !a.deg && !a.cut && along.get(&a.edge) == Some(&1))
                            .filter_map(|a| Some((a.edge, *of_shell.get(&a.edge)?)))
                            .filter(|e| cells.get(&e.1).is_some_and(|&n| n < 2))
                            .collect();
                    if !edges.is_empty() {
                        let at: Vec<String> = edges
                            .iter()
                            .map(|e| {
                                let ed = &out.edges[e.0];
                                let m = ed.curve.point(0.5 * (ed.t[0] + ed.t[1]));
                                format!(
                                    "edge {} (the shell's {}), its middle {:.4?}, held deeper than 0 there {:?}",
                                    e.0,
                                    e.1,
                                    m.coords.as_slice(),
                                    self.held_deeper(&m, 0.0, None, true)
                                )
                            })
                            .collect();
                        eprintln!("    alone: piece {k} of cell {} by {at:?}", m.0);
                    }
                }
            }
            made.iter()
                .map(|m| {
                    m.1.iter().flatten().any(|a| {
                        !a.deg
                            && !a.cut
                            && along.get(&a.edge) == Some(&1)
                            && of_shell
                                .get(&a.edge)
                                .is_some_and(|se| cells.get(se).is_some_and(|&n| n < 2))
                    })
                })
                .collect()
        } else {
            vec![false; made.len()]
        };
        if debug {
            let n = alone.iter().filter(|a| **a).count();
            eprintln!("  crossings: {n} pieces alone beside contacts left out, within the sweep");
        }
        let counted = self.counted(
            shell,
            &out.edges,
            &held_edges,
            &laid_parts,
            &made,
            &facing,
            &instant,
            &open_at,
            &alone,
            both,
        );
        let keep: Vec<bool> = counted.low.iter().map(|l| *l == Some(0)).collect();
        if debug {
            let [witness, beside, nothing] = counted.told();
            eprintln!(
                "  crossings: the count's walks {:?} (made, distances asked, with no count, distances those asked)",
                super::spans::WALKS
                    .iter()
                    .map(|w| w.load(std::sync::atomic::Ordering::Relaxed))
                    .collect::<Vec<_>>()
            );
            eprintln!(
                "  crossings: {} pieces counted by {:.1} s: {witness} by a witness, {beside} by a piece beside them, {nothing} by nothing; edges: {} torn at the boundary, {} within the sweep, {} loose, {} touching; the count across {} witnessed pieces, {} of them not one more; {} contacts unlike the closed form",
                made.len(),
                t0.elapsed().as_secs_f64(),
                counted.torn.len(),
                counted.inner,
                counted.loose,
                counted.touching,
                counted.rule[0],
                counted.rule[1],
                counted.unlike
            );
            for &(e, a, z) in counted.torn.iter().take(32) {
                let ends = {
                    let c = &out.edges[e];
                    c.t.map(|t| c.curve.point(t))
                };
                eprintln!(
                    "    torn edge {e} (from {:.4?} to {:.4?}): cell {} (low {:?} by {:?}) against cell {} (low {:?} by {:?})",
                    ends[0],
                    ends[1],
                    made[a].0,
                    counted.low[a],
                    counted.by[a],
                    made[z].0,
                    counted.low[z],
                    counted.by[z]
                );
            }
        }
        if debug {
            // Why each edge of the kept pieces that only one of them has is open.
            let mut users: HashMap<usize, Vec<usize>> = HashMap::new();
            for (k, m) in made.iter().enumerate() {
                for a in m.1.iter().flatten().filter(|a| !a.deg) {
                    users.entry(a.edge).or_default().push(k);
                }
            }
            let of_shell: HashMap<usize, usize> = parts.iter().map(|(k, v)| (*v, k.0)).collect();
            let mut shell_faces: HashMap<usize, Vec<usize>> = HashMap::new();
            for (fi, f) in shell.faces.iter().enumerate() {
                for c in f.loops.iter().flatten() {
                    shell_faces.entry(c.edge).or_default().push(fi);
                }
            }
            // (`CADRS_SWEEP_EDGES=<cell>,…`: those cells' edges, each with its ends and the
            // cells on it.)
            for fi in std::env::var("CADRS_SWEEP_EDGES")
                .ok()
                .iter()
                .flat_map(|v| v.split(','))
                .filter_map(|v| v.parse::<usize>().ok())
                .filter(|&fi| fi < nf)
            {
                for c in shell.faces[fi].loops.iter().flatten() {
                    let e = &shell.edges[c.edge];
                    let ends = e.t.map(|t| c.pc.point(t));
                    eprintln!(
                        "    cell {fi}: edge {} (vertices {:?}) from ({:.5}, {:.5}) to ({:.5}, {:.5}), fwd {}, cells {:?}",
                        c.edge,
                        e.v,
                        ends[0].x,
                        ends[0].y,
                        ends[1].x,
                        ends[1].y,
                        c.fwd,
                        shell_faces[&c.edge]
                    );
                }
            }
            let mut why: std::collections::BTreeMap<&str, usize> = Default::default();
            let mut cells: std::collections::BTreeMap<&str, Vec<usize>> = Default::default();
            for (e, ks) in &users {
                let kept: Vec<usize> = ks.iter().copied().filter(|&k| keep[k]).collect();
                if kept.len() != 1 {
                    if kept.len() > 2 {
                        *why.entry("more than two kept pieces").or_default() += 1;
                        if std::env::var_os("CADRS_SWEEP_OPEN").is_some() {
                            let ends = {
                                let c = &out.edges[*e];
                                c.t.map(|t| c.curve.point(t))
                            };
                            eprintln!(
                                "    edge {e} of {} kept pieces (from {:.4?} to {:.4?}): {:?}",
                                kept.len(),
                                ends[0],
                                ends[1],
                                ks.iter()
                                    .map(|&k| (made[k].0, counted.low[k], keep[k]))
                                    .collect::<Vec<_>>()
                            );
                        }
                    }
                    continue;
                }
                let cut = made[kept[0]]
                    .1
                    .iter()
                    .flatten()
                    .any(|a| a.edge == *e && a.cut);
                let reason = if ks.len() > 1 {
                    if cut {
                        "a crossing, the piece across it dropped"
                    } else {
                        "a cell's edge, the piece across it dropped"
                    }
                } else if cut {
                    "a crossing no other piece has"
                } else {
                    match of_shell.get(e).and_then(|se| shell_faces.get(se)) {
                        Some(fs) if fs.len() < 2 => "a cell's edge with no other cell (a refusal)",
                        Some(fs) if fs.iter().any(|&f| !live[f]) => {
                            "a cell's edge, the other cell not trimmed"
                        }
                        Some(_) => "a cell's edge, the other cell's piece without it",
                        None => "an edge of no cell",
                    }
                };
                *why.entry(reason).or_default() += 1;
                cells.entry(reason).or_default().push(made[kept[0]].0);
                if ks.len() > 1 && std::env::var_os("CADRS_SWEEP_OPEN").is_some() {
                    let say = |k: usize| {
                        format!(
                            "cell {} (low count {:?} by {:?}, kept {})",
                            made[k].0, counted.low[k], counted.by[k], keep[k]
                        )
                    };
                    let ends = {
                        let c = &out.edges[*e];
                        c.t.map(|t| c.curve.point(t))
                    };
                    eprintln!(
                        "    open edge {e} ({}, of the shell's {:?} with cells {:?}; cuts cells {:?}, laid on {:?}; from [{:.4}, {:.4}, {:.4}] to [{:.4}, {:.4}, {:.4}]): {}",
                        if cut { "a crossing" } else { "a cell's edge" },
                        of_shell.get(e),
                        of_shell.get(e).and_then(|se| shell_faces.get(se)),
                        (0..nf)
                            .filter(|&g| cuts_on[g].iter().any(|c| c.0 == *e))
                            .collect::<Vec<_>>(),
                        laid_on.get(e).map(|l| l.0),
                        ends[0].x,
                        ends[0].y,
                        ends[0].z,
                        ends[1].x,
                        ends[1].y,
                        ends[1].z,
                        ks.iter().map(|&k| say(k)).collect::<Vec<_>>().join("; ")
                    );
                }
            }
            eprintln!("  crossings: edges with one kept piece, by why: {why:?}");
            // How far each such edge is from the nearest other one, all along it: edges a
            // sew within a tolerance would join.
            let lone: Vec<usize> = users
                .iter()
                .filter(|(_, ks)| ks.iter().filter(|&&k| keep[k]).count() == 1)
                .map(|(e, _)| *e)
                .collect();
            let along: Vec<Vec<P3>> = lone
                .iter()
                .map(|&e| {
                    let e = &out.edges[e];
                    (0..=8)
                        .map(|k| e.curve.point(e.t[0] + (e.t[1] - e.t[0]) * k as f64 / 8.0))
                        .collect()
                })
                .collect();
            let apart: Vec<f64> = (0..lone.len())
                .into_par_iter()
                .map(|i| {
                    (0..lone.len())
                        .filter(|&j| j != i)
                        .map(|j| {
                            let ends = |a: &P3| {
                                along[j]
                                    .windows(2)
                                    .map(|w| {
                                        let d = w[1] - w[0];
                                        let s = ((a - w[0]).dot(&d)
                                            / d.norm_squared().max(tol::TINY))
                                        .clamp(0.0, 1.0);
                                        (a - (w[0] + d * s)).norm()
                                    })
                                    .fold(f64::INFINITY, f64::min)
                            };
                            along[i].iter().map(ends).fold(0.0, f64::max)
                        })
                        .fold(f64::INFINITY, f64::min)
                })
                .collect();
            let within = |far: f64| apart.iter().filter(|&&a| a <= far * vtol).count();
            eprintln!(
                "  crossings: of those {} edges, {} run within the vertex tolerance ({vtol:.2e}) of another, {} within 10 of it, {} within 100, {} within 1000",
                lone.len(),
                within(1.0),
                within(10.0),
                within(100.0),
                within(1000.0)
            );
            for (reason, mut at) in cells {
                at.sort_unstable();
                at.dedup();
                eprintln!(
                    "    {reason}: {} cells, the first {:?}",
                    at.len(),
                    &at[..at.len().min(12)]
                );
            }
        }
        // Each piece's cell and edges.
        let runs: Vec<(usize, Vec<usize>)> = made
            .iter()
            .map(|m| (m.0, m.1.iter().flatten().map(|a| a.edge).collect()))
            .collect();
        for (k, ((fi, loops, polys, _), keep)) in made.into_iter().zip(keep).enumerate() {
            let f = &shell.faces[fi];
            {
                pieces += 1;
                let inside = (keep || shown == Some(fi))
                    .then(|| super::super::boolean::interior_of_polys(&polys))
                    .flatten();
                if shown == Some(fi) {
                    for l in &loops {
                        eprintln!(
                            "    piece's loop: {:?}",
                            l.iter()
                                .map(|a| {
                                    let (p, q) = (a.uv_at(0.0), a.uv_at(1.0));
                                    let with: Vec<usize> = (0..nf)
                                        .filter(|&g| {
                                            g != fi && cuts_on[g].iter().any(|c| c.0 == a.edge)
                                        })
                                        .collect();
                                    format!(
                                        "{}{}{} ({:.5} {:.5})>({:.5} {:.5})",
                                        a.edge,
                                        if a.cut {
                                            format!("c{with:?}")
                                        } else {
                                            String::new()
                                        },
                                        if a.fwd { "+" } else { "-" },
                                        p.x,
                                        p.y,
                                        q.x,
                                        q.y
                                    )
                                })
                                .collect::<Vec<_>>()
                        );
                    }
                    eprintln!(
                        "    piece of {} arcs ({} cuts, edges {:?}), kept {keep}: its low count {:?} by {:?}",
                        loops.iter().map(|l| l.len()).sum::<usize>(),
                        loops.iter().flatten().filter(|a| a.cut).count(),
                        loops
                            .iter()
                            .flatten()
                            .filter(|a| a.cut)
                            .map(|a| a.edge)
                            .collect::<Vec<_>>(),
                        counted.low[k],
                        counted.by[k]
                    );
                    if let Some(q) = &inside {
                        let p = f.surf.eval(q.x, q.y);
                        eprintln!(
                            "      its first point is {:.6} {:.6} {:.6}; out of the body at instants about {:.5}: {:?}",
                            p.x,
                            p.y,
                            p.z,
                            q.y,
                            (-8..=8)
                                .map(|k| {
                                    let t = q.y + k as f64 / 2048.0;
                                    format!("{:.2e}", self.outside(t.clamp(0.0, 1.0), &p))
                                })
                                .collect::<Vec<_>>()
                        );
                    }
                }
                if keep {
                    // (Beyond a fold the sheet's own normal points into the sweep.)
                    let sense = inside.map_or(f.sense, |q| {
                        facing(fi, &q).dot(&f.surf.normal(q.x, q.y)) > 0.0
                    });
                    let turned = sense != f.sense;
                    turned_over += turned as usize;
                    cells.push(fi);
                    out.faces.push(Face {
                        surf: f.surf.clone(),
                        sense,
                        loops: loops
                            .iter()
                            .map(|l| {
                                let coedge = |a: &Piece| Coedge {
                                    edge: a.edge,
                                    fwd: a.fwd != turned,
                                    pc: a.pc.clone(),
                                };
                                if turned {
                                    l.iter().rev().map(coedge).collect()
                                } else {
                                    l.iter().map(coedge).collect()
                                }
                            })
                            .collect(),
                    });
                    made_from.push(fi);
                    insides.push(inside);
                    kept += 1;
                }
            }
        }
        // Where a sheet folds back and forth by less than the slack its three layers are one to
        // the count, and all are kept: the middle one runs all its edges as the pieces beside
        // it do. It is taken out of one of those it lies on, which then ends where the fold
        // came back: no layer is left twice, and the shell's boundary is as it was but within
        // the slack (`lean/Sweep/Fold.lean`, `closed_merge`, `hausdorffDist_fold_le`).
        let mut ways: HashMap<usize, Vec<(usize, bool)>> = HashMap::new();
        for (k, f) in out.faces.iter().enumerate() {
            for c in f.loops.iter().flatten() {
                ways.entry(c.edge).or_default().push((k, c.fwd));
            }
        }
        let folds: Vec<usize> = (0..out.faces.len())
            .filter(|&k| {
                out.faces[k].loops.iter().flatten().all(|c| {
                    let w = &ways[&c.edge];
                    w.len() == 2 && w.iter().any(|w| w.0 != k && w.1 == c.fwd)
                })
            })
            .collect();
        let (mut unfolded, mut outer): (Vec<usize>, Vec<usize>) = Default::default();
        for &k in &folds {
            let mut beside: Vec<usize> = out.faces[k]
                .loops
                .iter()
                .flatten()
                .flat_map(|c| ways[&c.edge].iter().map(|w| w.0))
                .filter(|g| *g != k && !folds.contains(g))
                .collect();
            beside.sort_unstable();
            beside.dedup();
            // Both of the layers about it lie on it, within the slack.
            let Some(p) = insides[k].map(|q| out.faces[k].surf.eval(q.x, q.y)) else {
                continue;
            };
            beside.retain(|&g| {
                let s = &out.faces[g].surf;
                let (u, v) = s.project(&p, None);
                (s.eval(u, v) - p).norm() <= self.slack
            });
            if beside.len() < 2 {
                continue;
            }
            let without = beside
                .iter()
                .find_map(|&g| Some((g, without_fold(&out, (g, k), (self.slack, 0.25 * vtol))?)));
            if let Some((g, loops)) = without {
                if debug {
                    eprintln!(
                        "    the fold of cell {} taken out of cell {} (kept face {g})",
                        made_from[k], made_from[g]
                    );
                    for (name, ls) in [("was", &out.faces[g].loops), ("is", &loops)] {
                        for c in ls.iter().flatten() {
                            let t = out.edges[c.edge].t;
                            let t = if c.fwd { t } else { [t[1], t[0]] };
                            let (p, q) = (c.pc.point(t[0]), c.pc.point(t[1]));
                            eprintln!(
                                "      {name}: edge {} of cells {:?} ({:.6} {:.6})>({:.6} {:.6})",
                                c.edge,
                                ways[&c.edge]
                                    .iter()
                                    .map(|w| made_from[w.0])
                                    .collect::<Vec<_>>(),
                                p.x,
                                p.y,
                                q.x,
                                q.y
                            );
                        }
                    }
                }
                out.faces[g].loops = loops;
                unfolded.push(k);
                outer.push(g);
            }
        }
        if debug {
            eprintln!(
                "  crossings: {} middle layers of folds within the slack, of cells {:?}; {} taken out of the layer beside them",
                folds.len(),
                folds.iter().map(|&k| made_from[k]).collect::<Vec<_>>(),
                unfolded.len()
            );
        }
        if debug {
            eprintln!("  crossings: the kept faces' cells, before those are out: {made_from:?}");
        }
        // And such a layer with an edge of its own that no other face has, where the contact
        // beyond was left out as within the sweep: it lies against every face it meets, so
        // no shell has it, and what is open about it runs one way round without it: a ring.
        // (The roof's edge swept 0.04 mm: the four edges about the contact left out beside it
        // were walked round by none of them, its own running back.)
        let against: Vec<usize> = (0..out.faces.len())
            .filter(|&k| {
                let of = |c: &Coedge| &ways[&c.edge];
                let beside = |c: &Coedge| of(c).iter().any(|w| w.0 != k && w.1 == c.fwd);
                let all = || out.faces[k].loops.iter().flatten();
                !unfolded.contains(&k)
                    && all().any(|c| of(c).len() == 1)
                    && all().any(|c| of(c).len() == 2)
                    && all().all(|c| of(c).len() == 1 || of(c).len() == 2 && beside(c))
            })
            .collect();
        if debug && !against.is_empty() {
            eprintln!(
                "  crossings: {} layers that lie against every face they meet left out, of cells {:?}",
                against.len(),
                against.iter().map(|&k| made_from[k]).collect::<Vec<_>>()
            );
        }
        unfolded.extend(against);
        unfolded.sort_unstable();
        for &k in unfolded.iter().rev() {
            out.faces.remove(k);
            made_from.remove(k);
            cells.remove(k);
            kept -= 1;
        }
        // (The outline of a layer a fold was taken out of may go past a corner of it.)
        outer.sort_unstable();
        outer.dedup();
        let mut handed = 0;
        for &g in &outer {
            let g = g - unfolded.iter().filter(|&&k| k < g).count();
            for _ in 0..out.faces[g].loops.iter().map(Vec::len).sum::<usize>() {
                if !hand_corner(&mut out, g, (self.slack, 0.25 * vtol)) {
                    break;
                }
                handed += 1;
            }
        }
        if debug {
            eprintln!("  crossings: {handed} corners past a crossing handed to the face beyond");
        }
        // (`CADRS_SWEEP_NEAR=<x>,<y>,<z>,<r>`: the kept faces with an edge that passes there,
        // each with its cell and the cells each edge was cut by.)
        if let Some(&[x, y, z, r]) = std::env::var("CADRS_SWEEP_NEAR")
            .ok()
            .map(|v| v.split(',').filter_map(|n| n.trim().parse().ok()).collect())
            .as_ref()
            .map(Vec::as_slice)
        {
            let place = P3::new(x, y, z);
            let off = |e: usize| {
                let e = &out.edges[e];
                let t = e.curve.closest(&place, e.t[0], e.t[1]);
                (e.curve.point(t) - place).norm()
            };
            for (k, f) in out.faces.iter().enumerate() {
                if !f.loops.iter().flatten().any(|c| off(c.edge) <= r) {
                    continue;
                }
                let fi = made_from[k];
                let of = match &own[fi] {
                    contact::Own::Edge(e) => format!("edge {e}'s sweep"),
                    contact::Own::Face(f) => format!("face {f}'s contact"),
                    contact::Own::Chord { face, .. } => format!("face {face}'s contact, along"),
                    contact::Own::Solved { face, .. } => format!("face {face}'s contact, solved"),
                    contact::Own::At(t, f) => format!("face {f} at {t}"),
                    contact::Own::Tilt(t) => format!("face {}'s contact, tilted", t.face),
                };
                eprintln!(
                    "  near: kept face {k} of cell {fi}, {of}, sense {}",
                    f.sense
                );
                for c in f.loops.iter().flatten() {
                    let e = &out.edges[c.edge];
                    let cut: Vec<usize> = (0..nf)
                        .filter(|&g| cuts_on[g].iter().any(|x| x.0 == c.edge))
                        .collect();
                    let t = if c.fwd { e.t } else { [e.t[1], e.t[0]] };
                    let q = t.map(|t| c.pc.point(t));
                    eprintln!(
                        "    edge {} ({}) {:.6?} to {:.6?}, at ({:.6}, {:.6}) to ({:.6}, {:.6}), tolerance {:.2e}, {:.1e} off the place",
                        c.edge,
                        if cut.is_empty() {
                            "a cell's".to_string()
                        } else {
                            format!("cells {cut:?} cross")
                        },
                        e.curve.point(t[0]),
                        e.curve.point(t[1]),
                        q[0].x,
                        q[0].y,
                        q[1].x,
                        q[1].y,
                        e.tol,
                        off(c.edge)
                    );
                }
            }
        }
        super::ring::uncross_rings(&mut out, vtol);
        super::ring::zip_rings(&mut out, vtol);
        for (face, beside) in self.across_rings(&out, vtol) {
            out.faces.push(face);
            made_from.push(made_from[beside]);
            cells.push(cells[beside]);
            kept += 1;
        }
        self.zip_overlaps(&mut out, vtol);
        if debug {
            let cut_edges: std::collections::HashSet<usize> =
                cuts_on.iter().flatten().map(|c| c.0).collect();
            let mut uses = vec![0usize; out.edges.len()];
            for c in out.faces.iter().flat_map(|f| f.loops.iter().flatten()) {
                uses[c.edge] += 1;
            }
            let mut by: std::collections::BTreeMap<(bool, usize), usize> = Default::default();
            for (e, &u) in uses.iter().enumerate() {
                *by.entry((cut_edges.contains(&e), u)).or_default() += 1;
            }
            eprintln!("  crossings: edges by (a crossing, its faces): {by:?}");
            // (A closed shell faces one way throughout where each edge runs once each way.)
            let mut ways: HashMap<usize, [usize; 2]> = HashMap::new();
            for c in out.faces.iter().flat_map(|f| f.loops.iter().flatten()) {
                ways.entry(c.edge).or_default()[c.fwd as usize] += 1;
            }
            eprintln!(
                "  crossings: {turned_over} pieces turned over beyond a fold, {} edges of two faces run the same way in both",
                ways.values()
                    .filter(|w| w[0] + w[1] == 2 && w[0] != 1)
                    .count()
            );
            for (e, _) in ways.iter().filter(|(_, w)| w[0] + w[1] == 2 && w[0] != 1) {
                let cells: Vec<(usize, bool)> = out
                    .faces
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| f.loops.iter().flatten().any(|c| c.edge == *e))
                    .map(|(k, f)| (made_from[k], f.sense))
                    .collect();
                eprintln!(
                    "    edge {e} (a crossing {}) runs the same way in cells {cells:?}",
                    cut_edges.contains(e)
                );
            }
            let mut lone: std::collections::BTreeMap<usize, (usize, usize)> = Default::default();
            for (k, f) in out.faces.iter().enumerate() {
                for c in f.loops.iter().flatten().filter(|c| uses[c.edge] == 1) {
                    let l = lone.entry(made_from[k]).or_default();
                    if cut_edges.contains(&c.edge) {
                        l.1 += 1;
                    } else {
                        l.0 += 1;
                    }
                }
            }
            eprintln!("  crossings: cells with edges of one face (its own, crossings): {lone:?}");
            for (fi, cuts) in cuts_on.iter().enumerate() {
                for c in cuts.iter().filter(|c| uses[c.0] == 1) {
                    let other: Vec<usize> = (0..nf)
                        .filter(|&g| g != fi && cuts_on[g].iter().any(|x| x.0 == c.0))
                        .collect();
                    if other.iter().all(|&g| g > fi) {
                        eprintln!(
                            "    crossing of cells {fi} and {other:?} from {:?} to {:?}, {:.3} long, has one face, of cell {:?}; pruned on {:?}",
                            nodes[c.2[0]],
                            nodes[c.2[1]],
                            c.3[1] - c.3[0],
                            out.faces
                                .iter()
                                .enumerate()
                                .filter(|(_, f)| f.loops.iter().flatten().any(|x| x.edge == c.0))
                                .map(|(k, _)| made_from[k])
                                .collect::<Vec<_>>(),
                            pruned
                                .iter()
                                .filter(|p| p.1 == c.0)
                                .map(|p| p.0)
                                .collect::<Vec<_>>()
                        );
                    }
                }
            }
            let from: HashMap<usize, usize> = parts.iter().map(|(k, v)| (*v, k.0)).collect();
            for (k, f) in out.faces.iter().enumerate() {
                for c in f.loops.iter().flatten().filter(|c| uses[c.edge] == 1) {
                    if let Some(&e) = from.get(&c.edge) {
                        let ends = out.edges[c.edge].v.map(|v| out.verts[v].p);
                        eprintln!(
                            "    cell {}'s own edge {e} has one face: of cells {:?}, from {:.4?} to {:.4?}",
                            made_from[k], &edge_faces[e], ends[0], ends[1]
                        );
                    }
                }
            }
            for (k, f) in out.faces.iter().enumerate() {
                let many = f
                    .loops
                    .iter()
                    .flatten()
                    .filter(|c| uses[c.edge] > 2)
                    .count();
                if many > 0 {
                    eprintln!(
                        "    kept face {k} from cell {}: {many} of its {} edges have over two faces",
                        made_from[k],
                        f.loops.iter().flatten().count()
                    );
                }
            }
        }
        // The edges left without two faces, and the cells with a piece at one.
        let mut uses = vec![0usize; out.edges.len()];
        for c in out.faces.iter().flat_map(|f| f.loops.iter().flatten()) {
            uses[c.edge] += 1;
        }
        let bare = |e: usize| !matches!(uses[e], 0 | 2) && !out.edges[e].degenerate;
        seen.open = (0..uses.len()).filter(|&e| bare(e)).count();
        for (cell, edges) in &runs {
            if edges.iter().any(|&e| bare(e)) {
                seen.among.insert(*cell);
            }
        }
        let all: Vec<usize> = (0..out.faces.len()).collect();
        let mut out = contact::faces_of(&out, &all);
        if debug {
            for (fi, f) in out.faces.iter().enumerate() {
                for c in f.loops.iter().flatten() {
                    let e = &out.edges[c.edge];
                    let far = (0..=4096)
                        .map(|k| c.pc.point(e.t[0] + (e.t[1] - e.t[0]) * k as f64 / 4096.0))
                        .map(|q| q.x.abs().max(q.y.abs()))
                        .fold(0.0, f64::max);
                    let (lo, hi) = f.surf.param_box();
                    if !(far
                        < 2.0 * (lo.0.abs().max(lo.1.abs()).max(hi.0.abs()).max(hi.1.abs()) + 1.0))
                    {
                        eprintln!(
                            "  crossings: face {fi} (of cell {}) has a curve along edge {} that runs to {far:.3e} in its parameters (the edge's range {:?}, its curve from {:?} to {:?})",
                            made_from[fi],
                            c.edge,
                            e.t,
                            c.pc.point(e.t[0]),
                            c.pc.point(e.t[1])
                        );
                    }
                }
            }
        }
        // (`CADRS_SWEEP_FACE=<n>`: that face of the result, its curves and its edges.)
        if let Some(fi) = std::env::var("CADRS_SWEEP_FACE")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .filter(|&fi| fi < out.faces.len())
        {
            let f = &out.faces[fi];
            eprintln!(
                "  face {fi} of cell {} ({:?}, sense {}, parameters {:?}):",
                made_from[fi],
                f.surf.kind(),
                f.sense,
                f.surf.param_box()
            );
            for (li, l) in f.loops.iter().enumerate() {
                for c in l {
                    let e = &out.edges[c.edge];
                    let at = |k: usize| e.t[0] + (e.t[1] - e.t[0]) * k as f64 / 8.0;
                    eprintln!(
                        "    loop {li} edge {} fwd {} over {:?}, tolerance {:.2e}: in the face {:?}; off the edge {:?}",
                        c.edge,
                        c.fwd,
                        e.t,
                        e.tol,
                        (0..=8)
                            .map(|k| {
                                let q = c.pc.point(at(k));
                                format!("{:.4} {:.4}", q.x, q.y)
                            })
                            .collect::<Vec<_>>(),
                        (0..=8)
                            .map(|k| {
                                let q = c.pc.point(at(k));
                                format!(
                                    "{:.1e}",
                                    (f.surf.eval(q.x, q.y) - e.curve.point(at(k))).norm()
                                )
                            })
                            .collect::<Vec<_>>()
                    );
                }
            }
        }
        // An edge's tolerance covers its faces' curves along it: a sheet and a curve each
        // within the fit's tolerance of the contact are up to twice that apart.
        let mut strays = vec![0.0f64; out.edges.len()];
        for f in &out.faces {
            for c in f.loops.iter().flatten() {
                let e = &out.edges[c.edge];
                if !e.degenerate {
                    strays[c.edge] =
                        strays[c.edge].max(super::super::topo::pcurve_gap(e, &c.pc, &f.surf));
                }
            }
        }
        for (e, stray) in out.edges.iter_mut().zip(strays) {
            if stray <= vtol {
                e.tol = e.tol.max(stray);
            }
        }
        // (And a vertex's its edges' ends: two found within `vtol` of one another are one
        // vertex, at the one's place.)
        let ends: Vec<(usize, f64)> = (out.edges.iter().filter(|e| !e.degenerate))
            .flat_map(|e| {
                [0, 1].map(|k| (e.v[k], (e.curve.point(e.t[k]) - out.verts[e.v[k]].p).norm()))
            })
            .filter(|end| end.1 <= vtol)
            .collect();
        for (v, off) in ends {
            out.verts[v].tol = out.verts[v].tol.max(off);
        }
        let mut used = vec![0usize; out.edges.len()];
        for c in out.faces.iter().flat_map(|f| f.loops.iter().flatten()) {
            used[c.edge] += 1;
        }
        if debug {
            eprintln!(
                "  crossings: {triples} points of three faces, {along_edges} crossings along an edge, {drowned} stretches held within the body; {pieces} pieces ({whole} faces uncut), {kept} kept on {} edges, {} of them without two faces, by {:.1} s",
                out.edges.len(),
                used.iter()
                    .zip(&out.edges)
                    .filter(|(u, e)| **u != 2 && !e.degenerate)
                    .count(),
                t0.elapsed().as_secs_f64()
            );
        }
        if std::env::var("CADRS_SWEEP_CONTACT").as_deref() == Ok("cutpieces") {
            return Ok((out, cells, counted));
        }
        // (`CADRS_SWEEP_BAND`: what was kept is held against the band though it does not
        // close.)
        if let Err(e) = super::super::boolean::assemble_shells(&mut out)
            && std::env::var_os("CADRS_SWEEP_BAND").is_none()
        {
            return Err(format!("the sweep's faces don't close: {e}"));
        }
        if super::super::mass::volume_for_sign(&out) < 0.0 {
            for f in &mut out.faces {
                Body::reverse_face(f);
            }
        }
        // (Shells assembled with a sliver dropped: which face is of which cell is not known.)
        if cells.len() != out.faces.len() {
            cells.clear();
        }
        Ok((out, cells, counted))
    }
}

/// Loops drawn in their sheet's parameters.
fn outlines(loops: &[Vec<Piece>]) -> Vec<Vec<P2>> {
    loops
        .iter()
        .map(|l| {
            l.iter()
                .flat_map(|a| (0..8).map(move |k| a.uv_at(k as f64 / 8.0)))
                .collect()
        })
        .collect()
}

/// A piece parted where its outline passes one vertex twice: a crossing there is shorter than
/// the vertices' tolerance and no edge of its own, but the piece on its one side is the
/// sweep's boundary and that on its other is not. (A strip 0.3 mm long at the end of an edge's
/// sweep, 1e-4 mm wide where the body covers it from, was kept with the bare rest.) Together
/// they have the boundary the one had (`lean/Sweep/Fold.lean`, `boundary_merge`). Not at a
/// seam, where the two are one point in space and not on the sheet.
fn pinched(
    surf: &Surface,
    mut loops: Vec<Vec<Piece>>,
    verts: &[super::super::topo::Vertex],
    near: f64,
) -> Vec<Vec<Vec<Piece>>> {
    let area = |l: &[Piece]| -> f64 {
        let q: Vec<P2> = l
            .iter()
            .flat_map(|a| (0..8).map(move |k| a.uv_at(k as f64 / 8.0)))
            .collect();
        (q.iter().zip(q.iter().cycle().skip(1)))
            .map(|(a, b)| (a - q[0]).perp(&(b - q[0])))
            .sum()
    };
    if loops.is_empty() || loops[0].iter().any(|a| a.deg) {
        return vec![loops];
    }
    let way = area(&loops[0]) > 0.0;
    let mut outer = vec![std::mem::take(&mut loops[0])];
    let mut k = 0;
    while k < outer.len() {
        let l = &outer[k];
        let n = l.len();
        let cut = (0..n).find_map(|i| {
            (i + 1..n)
                .find(|&j| {
                    l[i].v[0] == l[j].v[0] && {
                        let (a, z) = (l[i].uv_at(0.0), l[j].uv_at(0.0));
                        let m = nalgebra::center(&a, &z);
                        (surf.eval(m.x, m.y) - verts[l[i].v[0]].p).norm() <= near
                            && (area(&l[i..j]) > 0.0) == way
                            && (area(&[&l[j..], &l[..i]].concat()) > 0.0) == way
                    }
                })
                .map(|j| (i, j))
        });
        let Some((i, j)) = cut else {
            k += 1;
            continue;
        };
        let l = std::mem::take(&mut outer[k]);
        outer[k] = [&l[j..], &l[..i]].concat();
        outer.push(l[i..j].to_vec());
    }
    let mut out: Vec<Vec<Vec<Piece>>> = outer.into_iter().map(|l| vec![l]).collect();
    // (Each hole in the part it lies in.)
    for hole in loops.into_iter().skip(1) {
        let at = hole[0].uv_at(0.5);
        let part = out
            .iter()
            .position(|p| within(&outlines(&p[..1]), &at))
            .unwrap_or(0);
        out[part].push(hole);
    }
    out
}

/// The trimmed body's vertices: of the contact set's kept vertices and of the nodes.
#[derive(Default)]
struct Verts {
    of_node: HashMap<usize, usize>,
    of_shell: HashMap<usize, usize>,
}

impl Verts {
    fn shell(&mut self, out: &mut Body, shell: &Body, v: usize) -> usize {
        *self.of_shell.entry(v).or_insert_with(|| {
            out.verts.push(shell.verts[v].clone());
            out.verts.len() - 1
        })
    }

    fn node(
        &mut self,
        out: &mut Body,
        shell: &Body,
        nodes: &[(P3, At)],
        n: usize,
        tol: f64,
    ) -> usize {
        if let At::Vertex(v) = nodes[n].1 {
            return self.shell(out, shell, v);
        }
        *self.of_node.entry(n).or_insert_with(|| {
            let v = out.add_vertex(nodes[n].0);
            out.verts[v].tol = tol;
            v
        })
    }
}
