//! The contact set of a sweep cut down to the sweep's boundary: its faces cross where the
//! sweep passes over itself, and the part of each that the body covers at another instant is
//! dropped.

use super::super::curve::Curve;
use super::super::nurbs::NurbsCurve;
use super::super::split::{Arc as Piece, split_face};
use super::super::surface::Surface;
use super::super::topo::{Coedge, Edge, Face};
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

/// Whether q is inside the polygons (inside an odd number of them).
pub(super) fn within(polys: &[Vec<P2>], q: &P2) -> bool {
    let mut odd = false;
    for poly in polys {
        for k in 0..poly.len() {
            let (a, z) = (poly[k], poly[(k + 1) % poly.len()]);
            if (a.y > q.y) != (z.y > q.y) && q.x < a.x + (q.y - a.y) / (z.y - a.y) * (z.x - a.x) {
                odd = !odd;
            }
        }
    }
    odd
}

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

/// (qf, qg) moved the least onto the two surfaces' crossing; their common point.
fn onto(sf: &Surface, sg: &Surface, qf: &mut P2, qg: &mut P2, close: f64) -> Option<P3> {
    for _ in 0..24 {
        let (pf, fu, fv) = sf.d1(qf.x, qf.y);
        let (pg, gu, gv) = sg.d1(qg.x, qg.y);
        let r = pf - pg;
        if r.norm() <= close {
            return Some(nalgebra::center(&pf, &pg));
        }
        let j = nalgebra::Matrix3x4::from_columns(&[fu, fv, -gu, -gv]);
        let step = j.transpose() * (j * j.transpose()).try_inverse()? * r;
        *qf -= V2::new(step[0], step[1]);
        *qg -= V2::new(step[2], step[3]);
        if !(qf.x.is_finite() && qg.x.is_finite()) {
            return None;
        }
    }
    None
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
            if found.is_none() && crate::native::env_flag!("CADRS_SWEEP_REFINE") {
                eprintln!(
                    "      refine: span {k} of {} ({:.3e} long) strays and no point of both faces is found between its ends",
                    run.len() - 1,
                    d.norm()
                );
            }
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

/// The crossing's direction at a point of it, none where the surfaces touch.
fn along(sf: &Surface, sg: &Surface, qf: &P2, qg: &P2) -> Option<V3> {
    let n = |s: &Surface, q: &P2| {
        let (_, su, sv) = s.d1(q.x, q.y);
        su.cross(&sv).try_normalize(tol::TINY)
    };
    let t = n(sf, qf)?.cross(&n(sg, qg)?);
    (t.norm() > 0.002).then(|| t.normalize())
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

/// The cells above which the trim keeps to those with an uncovered node of their grid.
const BY_PAIRS: usize = 2000;

impl Env<'_> {
    /// The contact set's body less what the sweep covers: the faces' crossings traced from
    /// where the cover changes across each face, each face split along them, the covered
    /// pieces dropped.
    #[allow(clippy::type_complexity)]
    pub(crate) fn cut_by_crossings(
        &self,
        shell: &Body,
        own: &[contact::Own],
    ) -> Result<Body, String> {
        use rayon::prelude::*;
        let debug = crate::native::env_flag!("CADRS_SWEEP_DEBUG");
        let t0 = web_time::Instant::now();
        let fit = tol::REL_CONFUSION * self.size;
        let close = 0.01 * fit;
        let vtol = 16.0 * fit;
        let h = 0.004 * self.size;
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
                contact::Own::At(t) => (Some(*t), None),
                contact::Own::Solved { face, seeds, span } => {
                    (self.instant_over(*face, seeds, *span, *q), Some(*face))
                }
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
            // (`CADRS_SWEEP_AT=<u>,<v>`: the cells that pass by that point of it.)
            let at: Vec<f64> = std::env::var("CADRS_SWEEP_AT")
                .ok()
                .map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect())
                .unwrap_or_default();
            if let [u, v] = at[..] {
                let p = shell.faces[fi].surf.eval(u, v);
                eprintln!(
                    "    cell {fi} at ({u}, {v}) is {p:.4?}, cover {}; the cells by it:",
                    cover_of(fi, &P2::new(u, v))
                );
                let own_at = match &own[fi] {
                    contact::Own::Edge(_) | contact::Own::Face(_) => Some(v),
                    contact::Own::Chord { span, warp, .. } => {
                        Some(contact::warped(*span, *warp, v))
                    }
                    contact::Own::At(t) => Some(*t),
                    contact::Own::Solved { face, seeds, span } => {
                        self.instant_over(*face, seeds, *span, P2::new(u, v))
                    }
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
                                contact::Own::At(t) => format!("at {t}"),
                                contact::Own::Solved { face, .. } => format!("face {face}, solved"),
                                contact::Own::Chord { face, .. } => format!("face {face}, along"),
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
        let node = |fi: usize, i: usize, j: usize| {
            let (lo, hi) = boxes[fi];
            P2::new(
                lo.x + (hi.x - lo.x) * i as f64 / NODES as f64,
                lo.y + (hi.y - lo.y) * j as f64 / NODES as f64,
            )
        };
        // The cover at each face's nodes, none outside the face; the face's box in space and
        // where it is near.
        let keep_all = crate::native::env_flag!("CADRS_SWEEP_HOLLOW");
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
                let mut whole = !keep_all
                    && !cloud.is_empty()
                    && cloud.iter().all(|p| {
                        last = self.deep_at(p, depth, last);
                        last.is_some()
                    });
                // Of more cells than every pair can be asked of, only those with a node of
                // their grid that no instant covers are trimmed: a piece of the sweep's
                // boundary too small to hold a node is missed, and the solid's check
                // says so.
                if !whole && !keep_all && nf > BY_PAIRS {
                    let shallow = 4.0 * self.defl + self.slack;
                    whole = (0..=NODES / FINE)
                        .flat_map(|j| (0..=NODES / FINE).map(move |i| (i * FINE, j * FINE)))
                        .filter(|&(i, j)| inside[j * (NODES + 1) + i])
                        .all(|(i, j)| {
                            let q = node(fi, i, j);
                            last = self.deep_at(&s.eval(q.x, q.y), shallow, last);
                            last.is_some() || covered(fi, &q)
                        })
                        // (Nor any point of its rim the sweep's boundary passes: a kept
                        // piece beside it would have an edge with no other face.)
                        && cloud.iter().all(|p| {
                            last = self.deep_at(p, shallow, last);
                            last.is_some()
                        });
                }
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
        // to it, nearest p: where one folds back under the other (a face's contact and that
        // face at the motion's end, at the point its contact stops being touched and starts
        // being entered) or stops bending away from it.
        let parting = |x: usize, y: usize, c: &Coedge, p: &P3| -> Option<f64> {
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
                .min_by(|a, z| {
                    (e.curve.point(*a) - p)
                        .norm()
                        .total_cmp(&(e.curve.point(*z) - p).norm())
                })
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
            ((sy.eval(u, w) - p).norm() <= vtol).then_some(corner)
        };
        // A crossing's end where it leaves face x (y the other): on x's boundary.
        let leave = |x: usize, y: usize, p: &P3, qy: P2, dir: &V3| -> Option<(P3, At, P2, P2)> {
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
            let met = near
                .iter()
                .take_while(|n| n.0 <= reach)
                .filter_map(|&(d, c, mut s)| {
                    let e = &shell.edges[c.edge];
                    // (An edge the two faces share lies in the other surface: the
                    // crossing ends on it where it reaches it.)
                    if face_edges[y].contains(&c.edge) {
                        // (Beside the edge and not on it: the two touch along it, and the
                        // crossing runs in to where they part.)
                        let (d, s) = if d <= 4.0 * vtol {
                            (d, s)
                        } else {
                            let s = parting(x, y, c, p)?;
                            ((e.curve.point(s) - p).norm(), s)
                        };
                        // (By the other cell's own curve along the edge: where its sheet
                        // is laid nearly flat on itself the nearest point of it to the
                        // edge's is another, and the cut ends off the edge's vertex.)
                        let on = shell.faces[y]
                            .loops
                            .iter()
                            .flatten()
                            .find(|o| o.edge == c.edge)?
                            .pc
                            .point(s);
                        return Some((d, c, s, P2::new(on.x, on.y)));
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
                    let span = e.t[1] - e.t[0];
                    // (Not where the edge meets the other surface again, 27 mm along it.)
                    let far = (e.curve.point(s) - p).norm();
                    (met && s >= e.t[0] - 0.001 * span
                        && s <= e.t[1] + 0.001 * span
                        && far <= reach)
                        .then_some((far, c, s, q))
                })
                .min_by(|a, z| a.0.total_cmp(&z.0));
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
            let mut reach = (4.0 * vtol / angle.max(tol::TINY)).min(0.25 * h);
            // (Where the two surfaces touch the crossing has no place of its own: it ends
            // at the vertex they touch at.)
            let on = c.pc.point(s);
            if along(&shell.faces[x].surf, sy, &P2::new(on.x, on.y), &q).is_none() {
                reach = 0.25 * h;
            }
            for k in 0..2 {
                let past = if k == 0 { s <= e.t[0] } else { s >= e.t[1] };
                // (A corner of the other cell too is a point of both surfaces: the
                // crossing that leaves beside it runs through it.)
                let both = corner_on(y, e.v[k], &q).is_some();
                let reach = if both { 0.25 * h } else { reach };
                // (From as far as a step where the crossing is headed for it.)
                let to = shell.verts[e.v[k]].p - at;
                let headed = both && to.norm() <= h && to.dot(dir).abs() >= 0.98 * to.norm();
                if past || headed || to.norm() <= reach {
                    let on = c.pc.point(e.t[k]);
                    let p = shell.verts[e.v[k]].p;
                    // (The other cell's own corner there, where it has one: beside a fold
                    // of its sheet the nearest point of it may be on the other layer.)
                    let (u, v) = corner_on(y, e.v[k], &q)
                        .unwrap_or_else(|| sy.project(&p, Some((q.x, q.y))));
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
        // The edges already taken for a cut of a cell they lie in.
        let mut laid: std::collections::HashSet<(usize, usize)> = Default::default();
        let mut traces: Vec<Trace> = Vec::new();
        let mut on_face: Vec<Vec<(usize, usize)>> = vec![Vec::new(); nf];
        let (mut seeds, mut lost, mut open) = (0, 0, 0);
        let mut hugging = 0;
        let mut jobs_why: std::collections::BTreeMap<&str, usize> = Default::default();
        let mut short = 0;
        let why = std::cell::RefCell::new(std::collections::BTreeMap::<&str, usize>::new());
        let mut lost_on = vec![0usize; nf];
        // A crossing's start: where on this face's grid it was seen, the other face, the
        // point of the crossing in both faces' parameters and in space.
        type Start = (P2, usize, P2, P2, P3);
        type Why = std::collections::BTreeMap<&'static str, usize>;
        // Where each face's grid finds another face passing between two of its nodes
        // (Rossignac et al., CAD 39, 2007, step 6: every patch against all others), brought
        // onto the two faces' crossing.
        // (The faces whose box holds a point, from a tree of the boxes: a boat's eighteen
        // thousand cells asked one by one of every node are a hundred billion askings.)
        let boxed = super::super::bvh::Bvh::new(cover.iter().map(|c| c.1).collect());
        let mut passes: Vec<(Vec<Start>, Why, usize)> = (0..nf)
            .into_par_iter()
            .map(|fi| {
                if !live[fi] {
                    return (Vec::new(), Why::new(), 0);
                }
                let sf = &shell.faces[fi].surf;
                let n = NODES / FINE;
                let at = |i: usize, j: usize| j * (n + 1) + i;
                // Per node: the faces whose box holds it, how far off their surface it is
                // (signed) and where its foot is.
                let mut off: Vec<Vec<(usize, f64, P2)>> = Vec::with_capacity((n + 1) * (n + 1));
                for j in 0..=n {
                    for i in 0..=n {
                        let q = node(fi, i * FINE, j * FINE);
                        if !within(&polys[fi], &q) {
                            off.push(Vec::new());
                            continue;
                        }
                        let p = sf.eval(q.x, q.y);
                        // (A node's foot on a face is looked for from its neighbour's there:
                        // the whole surface searched for every node is most of a boat's hour.)
                        let beside = |g: usize| {
                            [(i > 0).then(|| at(i - 1, j)), (j > 0).then(|| at(i, j - 1))]
                                .into_iter()
                                .flatten()
                                .find_map(|k| {
                                    let o: &Vec<(usize, f64, P2)> = &off[k];
                                    o.binary_search_by_key(&g, |o| o.0).ok().map(|x| o[x].2)
                                })
                        };
                        let mut near = boxed.query(&Bbox { min: p, max: p });
                        near.sort_unstable();
                        let here = near
                            .into_iter()
                            .filter(|&g| {
                                g != fi
                                    && live[g]
                                    && cover[g].1.contains(&p)
                                    && cover[g].2.holds(&p)
                            })
                            .map(|g| {
                                let sg = &shell.faces[g].surf;
                                let (u, v) = sg.project(&p, beside(g).map(|h| (h.x, h.y)));
                                let foot = turned(sg, &boxes[g], P2::new(u, v));
                                (
                                    g,
                                    (p - sg.eval(foot.x, foot.y)).dot(&sg.normal(foot.x, foot.y)),
                                    foot,
                                )
                            })
                            .collect();
                        off.push(here);
                    }
                }
                // Where face g passes between two points of this one's boundary on either
                // side of it, halved onto the passing: a start from between two points a
                // node's spacing apart is brought to no crossing.
                let passing = |g: usize, a: (P2, f64, P2), z: (P2, f64, P2)| {
                    let sg = &shell.faces[g].surf;
                    let ((mut qa, mut da, mut ua), (mut qz, mut dz, mut uz)) = (a, z);
                    for _ in 0..6 {
                        let qm = nalgebra::center(&qa, &qz);
                        let pm = sf.eval(qm.x, qm.y);
                        let hint = nalgebra::center(&ua, &uz);
                        let (u, v) = sg.project(&pm, Some((hint.x, hint.y)));
                        let um = turned(sg, &boxes[g], P2::new(u, v));
                        let dm = (pm - sg.eval(um.x, um.y)).dot(&sg.normal(um.x, um.y));
                        if da * dm < 0.0 {
                            (qz, dz, uz) = (qm, dm, um);
                        } else {
                            (qa, da, ua) = (qm, dm, um);
                        }
                    }
                    let s = da.abs() / (da.abs() + dz.abs()).max(tol::TINY);
                    (qa + (qz - qa) * s, g, ua + (uz - ua) * s)
                };
                let mut why = Why::new();
                let mut found = Vec::new();
                for j in 0..=n {
                    for i in 0..=n {
                        for (i2, j2) in [(i + 1, j), (i, j + 1)] {
                            if i2 > n || j2 > n {
                                continue;
                            }
                            let (qa, qz) =
                                (node(fi, i * FINE, j * FINE), node(fi, i2 * FINE, j2 * FINE));
                            for &(g, da, ua) in &off[at(i, j)] {
                                let Some(&(_, dz, uz)) = off[at(i2, j2)].iter().find(|o| o.0 == g)
                                else {
                                    continue;
                                };
                                if da * dz >= 0.0 || da.abs() + dz.abs() <= vtol {
                                    continue;
                                }
                                let s = da.abs() / (da.abs() + dz.abs());
                                let on = ua + (uz - ua) * s;
                                // (The other face's surface carried on past the face is
                                // no face: of a boat's million such passings a thousand
                                // are crossings.)
                                if ![ua, uz, on].iter().any(|u| within(&polys[g], u)) {
                                    *why.entry("past the other face").or_default() += 1;
                                    continue;
                                }
                                found.push((qa + (qz - qa) * s, g, on));
                            }
                        }
                    }
                }
                // Along its boundary too: a crossing through a strip of the cell narrower
                // than its grid passes between no two nodes, and crosses the boundary on
                // its way.
                let grid = found.len();
                let offs = |p: &P3, hints: Option<&Vec<(usize, f64, P2)>>| {
                    let mut near = boxed.query(&Bbox { min: *p, max: *p });
                    near.sort_unstable();
                    near.into_iter()
                        .filter(|&g| {
                            g != fi && live[g] && cover[g].1.contains(p) && cover[g].2.holds(p)
                        })
                        .map(|g| {
                            let sg = &shell.faces[g].surf;
                            let hint = hints.and_then(|o| {
                                o.binary_search_by_key(&g, |o| o.0).ok().map(|x| o[x].2)
                            });
                            let (u, v) = sg.project(p, hint.map(|h| (h.x, h.y)));
                            let foot = turned(sg, &boxes[g], P2::new(u, v));
                            (
                                g,
                                (p - sg.eval(foot.x, foot.y)).dot(&sg.normal(foot.x, foot.y)),
                                foot,
                            )
                        })
                        .collect::<Vec<_>>()
                };
                // (As far apart as the grid's nodes.)
                let apart = cover[fi].1.diagonal() / n as f64;
                for poly in &polys[fi] {
                    let mut round: Vec<(P2, Vec<(usize, f64, P2)>)> = Vec::new();
                    let mut ways: Vec<V2> = Vec::new();
                    let (mut since, mut from) = (0.0, None::<P3>);
                    for k in 0..poly.len() {
                        let (a, z) = (poly[k], poly[(k + 1) % poly.len()]);
                        let far = (sf.eval(z.x, z.y) - sf.eval(a.x, a.y)).norm();
                        let parts = ((far / apart.max(tol::TINY)).ceil() as usize).clamp(1, 32);
                        for m in 0..parts {
                            let q = a + (z - a) * (m as f64 / parts as f64);
                            let p = sf.eval(q.x, q.y);
                            since += from.map_or(0.0, |f| (p - f).norm());
                            from = Some(p);
                            if !round.is_empty() && since < apart {
                                continue;
                            }
                            since = 0.0;
                            let here = offs(&p, round.last().map(|l| &l.1));
                            round.push((q, here));
                            ways.push(z - a);
                        }
                    }
                    for k in 0..round.len() {
                        let ((qa, was), (qz, here)) = (&round[k], &round[(k + 1) % round.len()]);
                        for &(g, da, ua) in was {
                            let Ok(x) = here.binary_search_by_key(&g, |o| o.0) else {
                                continue;
                            };
                            let (_, dz, uz) = here[x];
                            if da * dz >= 0.0 || da.abs() + dz.abs() <= vtol {
                                continue;
                            }
                            if [ua, uz, ua + (uz - ua) * (da.abs() / (da.abs() + dz.abs()))]
                                .iter()
                                .any(|u| within(&polys[g], u))
                            {
                                found.push(passing(g, (*qa, da, ua), (*qz, dz, uz)));
                            }
                        }
                    }
                    // Where another cell runs along the rim, nearer than the fit tells sides
                    // apart, a crossing that leaves the rim into the cell (between two of
                    // their crossings a strip narrower than the grid) changes sign on a ring
                    // just inside it.
                    let (lo, hi) = boxes[fi];
                    let span = hi - lo;
                    for inset in [0.25, 0.0625] {
                        let ring: Vec<Option<(P2, Vec<(usize, f64, P2)>)>> = round
                            .iter()
                            .zip(&ways)
                            .map(|((q, here), way)| {
                                let hugs: Vec<&(usize, f64, P2)> =
                                    here.iter().filter(|o| o.1.abs() <= 4.0 * vtol).collect();
                                if hugs.is_empty() {
                                    return None;
                                }
                                let w = V2::new(way.x / span.x, way.y / span.y)
                                    .try_normalize(tol::TINY)?;
                                let d = V2::new(-w.y * span.x, w.x * span.y) * (inset / n as f64);
                                let qi = [q + d, q - d]
                                    .into_iter()
                                    .find(|qi| within(&polys[fi], qi))?;
                                let p = sf.eval(qi.x, qi.y);
                                let at = hugs
                                    .iter()
                                    .map(|&&(g, _, hint)| {
                                        let sg = &shell.faces[g].surf;
                                        let (u, v) = sg.project(&p, Some((hint.x, hint.y)));
                                        let foot = turned(sg, &boxes[g], P2::new(u, v));
                                        let off = (p - sg.eval(foot.x, foot.y))
                                            .dot(&sg.normal(foot.x, foot.y));
                                        (g, off, foot)
                                    })
                                    .collect();
                                Some((qi, at))
                            })
                            .collect();
                        for k in 0..ring.len() {
                            let (Some((qa, was)), Some((qz, here))) =
                                (&ring[k], &ring[(k + 1) % ring.len()])
                            else {
                                continue;
                            };
                            for &(g, da, ua) in was {
                                let Some(&(_, dz, uz)) = here.iter().find(|o| o.0 == g) else {
                                    continue;
                                };
                                if da * dz >= 0.0 || da.abs() + dz.abs() <= vtol {
                                    continue;
                                }
                                if [ua, uz].iter().any(|u| within(&polys[g], u)) {
                                    found.push(passing(g, (*qa, da, ua), (*qz, dz, uz)));
                                }
                            }
                        }
                    }
                }
                let seen = found.len() + why.values().sum::<usize>();
                let starts: Vec<Start> = found
                    .into_iter()
                    .enumerate()
                    .filter_map(|(k, (q0, g, mut qg))| {
                        // (A start from the boundary may lie a hair past it.)
                        let rim = k >= grid;
                        let sg = &shell.faces[g].surf;
                        let mut qf = q0;
                        let p0 = sf.eval(q0.x, q0.y);
                        let mut note = |w: &'static str| *why.entry(w).or_default() += 1;
                        let Some(p) = onto(sf, sg, &mut qf, &mut qg, close) else {
                            note("not brought together");
                            return None;
                        };
                        if along(sf, sg, &qf, &qg).is_none() {
                            note("touching");
                            return None;
                        }
                        let shared = face_edges[fi]
                            .iter()
                            .filter(|e| face_edges[g].contains(e))
                            .any(|&e| {
                                let e = &shell.edges[e];
                                let s = e.curve.closest(&p, e.t[0], e.t[1]);
                                (e.curve.point(s) - p).norm() <= 4.0 * vtol
                            });
                        if shared {
                            note("on a shared edge");
                        } else if (p - p0).norm() > 0.02 * self.size {
                            note("far");
                        } else if !rim && !within(&polys[fi], &qf) {
                            note("off this face");
                        } else if !within(&polys[g], &qg) {
                            note("off the other");
                        }
                        ((p - p0).norm() <= 0.02 * self.size
                            && !shared
                            && (rim || within(&polys[fi], &qf))
                            && within(&polys[g], &qg))
                        .then_some((q0, g, qf, qg, p))
                    })
                    .collect();
                (starts, why, seen)
            })
            .collect();
        // An edge's sweep crosses itself from where the edge slides along itself: two cells
        // of one edge touch there, at a vertex of both, and their crossing starts beside it
        // however short of the grid it is.
        let mut pinches: Vec<usize> = vert_faces.keys().copied().collect();
        pinches.sort_unstable();
        let (mut pinched, mut cornered) = (0, 0);
        for v in pinches {
            let at = &vert_faces[&v];
            for (i, a) in at.iter().enumerate() {
                for z in &at[i + 1..] {
                    let (x, y) = (a.0, z.0);
                    let same = matches!(
                        (&own[x], &own[y]),
                        (contact::Own::Edge(ex), contact::Own::Edge(ey)) if ex == ey
                    );
                    if !live[x]
                        || !live[y]
                        || face_edges[x].iter().any(|e| face_edges[y].contains(e))
                    {
                        continue;
                    }
                    let corner = |a: &(usize, &Coedge, usize)| {
                        let q = a.1.pc.point(shell.edges[a.1.edge].t[a.2]);
                        P2::new(q.x, q.y)
                    };
                    let (sx, sy) = (&shell.faces[x].surf, &shell.faces[y].surf);
                    let (cx, cy) = (corner(a), corner(z));
                    if !same {
                        // Two cells with a corner in common and no edge: where their
                        // sheets cross there the crossing leaves the corner, however much
                        // shorter than the grid's step it is.
                        let p0 = sx.eval(cx.x, cx.y);
                        let turn = sx.normal(cx.x, cx.y).cross(&sy.normal(cy.x, cy.y));
                        let checked = |mut qx: P2, mut qy: P2, reach: f64| {
                            (within(&polys[x], &qx) && within(&polys[y], &qy)).then_some(())?;
                            let p = onto(sx, sy, &mut qx, &mut qy, close)?;
                            along(sx, sy, &qx, &qy)?;
                            let far = (p - p0).norm();
                            (far <= 4.0 * reach
                                && far >= 0.25 * reach
                                && within(&polys[x], &qx)
                                && within(&polys[y], &qy))
                            .then_some((qx, y, qx, qy, p))
                        };
                        let start = if turn.norm() > 0.02 {
                            let way = turn.normalize();
                            [1.0, 0.25, 0.0625, 0.015625]
                                .into_iter()
                                .map(|part| part * h)
                                .filter(|step| *step >= 8.0 * vtol)
                                .flat_map(|step| [step, -step])
                                .find_map(|step| {
                                    let at = p0 + way * step;
                                    let (ux, vx) = sx.project(&at, Some((cx.x, cx.y)));
                                    let (uy, vy) = sy.project(&at, Some((cy.x, cy.y)));
                                    checked(P2::new(ux, vx), P2::new(uy, vy), step.abs())
                                })
                        } else {
                            // (Sheets that touch at the corner part as the square of how
                            // far from it: the crossing is looked for round the corner,
                            // between points of one sheet on either side of the other.)
                            const ROUND: usize = 24;
                            let (_, su, sv) = sx.d1(cx.x, cx.y);
                            [1.0, 4.0, 16.0].into_iter().find_map(|times| {
                                let r = times * h;
                                let (du, dv) =
                                    (r / su.norm().max(tol::TINY), r / sv.norm().max(tol::TINY));
                                let off = |q: &P2, hint: P2| {
                                    let p = sx.eval(q.x, q.y);
                                    let (u, v) = sy.project(&p, Some((hint.x, hint.y)));
                                    let foot = turned(sy, &boxes[y], P2::new(u, v));
                                    (
                                        (p - sy.eval(foot.x, foot.y))
                                            .dot(&sy.normal(foot.x, foot.y)),
                                        foot,
                                    )
                                };
                                let round: Vec<Option<(P2, f64, P2)>> = (0..ROUND)
                                    .map(|k| {
                                        let a = std::f64::consts::TAU * k as f64 / ROUND as f64;
                                        let q = cx + V2::new(du * a.cos(), dv * a.sin());
                                        within(&polys[x], &q).then(|| {
                                            let (d, foot) = off(&q, cy);
                                            (q, d, foot)
                                        })
                                    })
                                    .collect();
                                (0..ROUND).find_map(|k| {
                                    let ((mut qa, mut da, mut ua), (mut qz, mut dz, mut uz)) =
                                        (round[k]?, round[(k + 1) % ROUND]?);
                                    if da * dz >= 0.0 || da.abs() + dz.abs() <= vtol {
                                        return None;
                                    }
                                    for _ in 0..6 {
                                        let qm = nalgebra::center(&qa, &qz);
                                        let (dm, um) = off(&qm, nalgebra::center(&ua, &uz));
                                        if da * dm < 0.0 {
                                            (qz, dz, uz) = (qm, dm, um);
                                        } else {
                                            (qa, da, ua) = (qm, dm, um);
                                        }
                                    }
                                    let s = da.abs() / (da.abs() + dz.abs()).max(tol::TINY);
                                    checked(qa + (qz - qa) * s, ua + (uz - ua) * s, r)
                                })
                            })
                        };
                        if debug
                            && std::env::var("CADRS_SWEEP_CELL")
                                .ok()
                                .and_then(|v| v.parse::<usize>().ok())
                                .is_some_and(|c| c == x || c == y)
                        {
                            eprintln!(
                                "    corner {v} of cells {x} and {y} at {p0:.4?}: their normals turn {:.2e}, a start {}",
                                turn.norm(),
                                start.is_some()
                            );
                        }
                        if let Some(start) = start {
                            passes[x].0.push(start);
                            passes[x].2 += 1;
                            cornered += 1;
                        }
                        continue;
                    }
                    // The way in the cell's parameters along which its point stands still.
                    let (p0, su, sv) = sx.d1(cx.x, cx.y);
                    let gram =
                        nalgebra::Matrix2::new(su.dot(&su), su.dot(&sv), su.dot(&sv), sv.dot(&sv));
                    let eig = gram.symmetric_eigen();
                    let least = if eig.eigenvalues[0] <= eig.eigenvalues[1] {
                        0
                    } else {
                        1
                    };
                    let still: V2 = eig.eigenvectors.column(least).into_owned();
                    // (That far along it that the point is a step away: it leaves as the
                    // square of how far.)
                    let mut reach = 0.05 * (boxes[x].1 - boxes[x].0).norm() / still.norm();
                    for _ in 0..4 {
                        let q = cx + still * reach;
                        let d = (sx.eval(q.x, q.y) - p0).norm().max(tol::TINY);
                        reach *= (h / d).sqrt();
                    }
                    let start = [1.0, -1.0].into_iter().find_map(|way| {
                        let (mut qx, mut qy) = (cx + still * reach * way, cy - still * reach * way);
                        (within(&polys[x], &qx) && within(&polys[y], &qy)).then_some(())?;
                        let p = onto(sx, sy, &mut qx, &mut qy, close)?;
                        along(sx, sy, &qx, &qy)?;
                        ((p - p0).norm() <= 4.0 * h
                            && within(&polys[x], &qx)
                            && within(&polys[y], &qy))
                        .then_some((qx, y, qx, qy, p))
                    });
                    if let Some(start) = start {
                        passes[x].0.push(start);
                        passes[x].2 += 1;
                        pinched += 1;
                    }
                }
            }
        }
        if debug {
            eprintln!(
                "  crossings: the faces' passings found by {:.1} s, {pinched} beside a vertex where an edge's sweep touches itself, {cornered} beside a corner two cells share",
                t0.elapsed().as_secs_f64()
            );
        }
        for fi in 0..nf {
            let (lo, hi) = boxes[fi];
            let span = hi - lo;
            let scaled = |q: &P2| P2::new((q.x - lo.x) / span.x, (q.y - lo.y) / span.y);
            seeds += passes[fi].2;
            lost += passes[fi].2 - passes[fi].0.len();
            lost_on[fi] += passes[fi].2 - passes[fi].0.len();
            for (w, n) in &passes[fi].1 {
                *why.borrow_mut().entry(*w).or_default() += n;
            }
            for &(q0, g0, qf, qg, p) in &passes[fi].0 {
                let mid = scaled(&q0);
                // (A crossing with that face already traced by here.)
                let near = on_face[fi].iter().any(|&(t, slot)| {
                    traces[t].f.contains(&g0)
                        && traces[t].q[slot].windows(2).any(|w| {
                            let (a, z) = (scaled(&w[0]), scaled(&w[1]));
                            let d = z - a;
                            let s = ((mid - a).dot(&d) / d.norm_squared().max(tol::TINY))
                                .clamp(0.0, 1.0);
                            (a + d * s - mid).norm() <= 2.0 * FINE as f64 / NODES as f64
                        })
                });
                if near {
                    continue;
                }
                let first = (g0, qf, qg, p);
                // The crossing there, then on across each edge it leaves a face by.
                // (Where a job starts beyond a fold.)
                let mut hops: Vec<P3> = Vec::new();
                let mut jobs = std::collections::VecDeque::from([(
                    fi, first.0, first.1, first.2, first.3, None, None, false,
                )]);
                for _ in 0..400 {
                    let Some((fa, g, qf0, qg0, p0, came, entry, crossing)) = jobs.pop_front()
                    else {
                        break;
                    };
                    // Corners a crossing ended at within the other cell: (vertex, that cell,
                    // the corner in its parameters).
                    let mut corners: Vec<(usize, usize, P2)> = Vec::new();
                    let sf = &shell.faces[fa].surf;
                    // (Two faces meet along an edge they share: no crossing. Nor is one
                    // beside an edge they touch along, nearer it than the sheets' fit can
                    // tell: two that part as the square of the way from the edge cross,
                    // by the fit's error, where their angle times that way is twice it.)
                    let sine = {
                        let n = |s: &Surface, q: &P2| {
                            let (_, su, sv) = s.d1(q.x, q.y);
                            su.cross(&sv).try_normalize(tol::TINY)
                        };
                        n(sf, &qf0)
                            .zip(n(&shell.faces[g].surf, &qg0))
                            .map_or(1.0, |(a, z)| a.cross(&z).norm())
                    };
                    let beside = face_edges[fa]
                        .iter()
                        .filter(|e| face_edges[g].contains(e))
                        .any(|&e| {
                            let e = &shell.edges[e];
                            let s = e.curve.closest(&p0, e.t[0], e.t[1]);
                            let far = (e.curve.point(s) - p0).norm();
                            far <= 4.0 * vtol || far * sine <= 0.5 * vtol
                        });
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
                    if beside || fa == g {
                        *jobs_why.entry("on a shared edge").or_default() += 1;
                        continue;
                    }
                    // (A seed brought onto the crossing outside a cell traces nothing, and its
                    // one point there would pass for the crossing traced in from a neighbour.)
                    if came.is_none() && !(within(&polys[fa], &qf0) && within(&polys[g], &qg0)) {
                        *jobs_why.entry("off a cell at the start").or_default() += 1;
                        continue;
                    }
                    // (The crossing may be traced already, from a seed off it.)
                    let again = on_face[fa].iter().any(|&(t, _)| {
                        traces[t].f.contains(&g)
                            && traces[t].p.windows(2).any(|w| {
                                let d = w[1] - w[0];
                                let s = ((p0 - w[0]).dot(&d) / d.norm_squared().max(tol::TINY))
                                    .clamp(0.0, 1.0);
                                (w[0] + d * s - p0).norm() <= 0.5 * h
                            })
                    });
                    // (Started beyond a fold its crossing turned back at, beside the stretch
                    // that came to the fold.)
                    let hopped = hops.contains(&p0);
                    if again && !hopped {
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
                            pinch = touch.iter().copied().find(|t| {
                                let to = shell.verts[t.0].p - p;
                                to.norm() <= 1.5 * h
                                    && to.dot(&dir) > 0.0
                                    && (one_edge || to.cross(&dir).norm() <= 0.02 * to.norm())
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
                            for _ in 0..12 {
                                if len < 0.03 * h {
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
                                if let Some(np) = onto(sf, sg, &mut nf_, &mut ng, close)
                                    && (np - p).norm() <= 2.0 * len
                                    && (np - p).dot(&dir) > 0.0
                                    && aimed.is_none_or(|a| (np - a).norm() <= 0.25 * len)
                                    && along(sf, sg, &nf_, &ng)
                                        .is_none_or(|t| t.dot(&dir).abs() >= 0.5)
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
                            if tried.is_none() {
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
                            if fell.is_some() {
                                len = 0.0;
                            }
                            let mut out = fell.unwrap_or_else(|| outside(&nq, &ng));
                            if out[0] || out[1] {
                                // The step halved down to where it leaves: an edge that
                                // lies in the other surface gives the solve no point
                                // of its own.
                                let (mut lo, mut hi) = (0.0, len);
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
                                    let Some(mp) = onto(sf, sg, &mut mf, &mut mg, close) else {
                                        break;
                                    };
                                    let o = outside(&mf, &mg);
                                    if o[0] || o[1] {
                                        (hi, nq, ng, np, out) = (mid, mf, mg, mp, o);
                                    } else {
                                        lo = mid;
                                    }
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
                                    let by = |x: usize, y: usize, qy: P2| {
                                        leave(x, y, &np, qy, &dir).map_or(
                                            (false, f64::INFINITY),
                                            |e| {
                                                let corner = matches!(e.1, At::Vertex(v) if corner_of(y, v).is_some());
                                                (corner, (e.0 - p).norm())
                                            },
                                        )
                                    };
                                    let (a, z) = (by(fa, g, ng), by(g, fa, nq));
                                    if a.0 != z.0 { a.0 } else { a.1 <= z.1 }
                                } else {
                                    out[0]
                                };
                                let (x, y, qy) = if first { (fa, g, ng) } else { (g, fa, nq) };
                                end = leave(x, y, &np, qy, &dir).map(|(p, at, qx, qy)| {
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
                                            if let At::Vertex(v) = at {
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
                            // step's chord.)
                            let back = {
                                let chord = np - p;
                                let s = ((p0 - p).dot(&chord)
                                    / chord.norm_squared().max(tol::TINY))
                                .clamp(0.0, 1.0);
                                (p + chord * s - p0).norm() <= 0.75 * len.min(h)
                            };
                            if n > 2 && back && way > 0.0 {
                                closed = true;
                                break;
                            }
                            // (Where the faces touch the crossing has no direction of
                            // its own: the one it came by carries it a few steps.)
                            if let Some(t) = along(sf, sg, &nq, &ng) {
                                let next = if t.dot(&dir) < 0.0 { -t } else { t };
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
                        if pinch.is_none() && end.is_none() && !closed {
                            pinch = vert_faces
                                .iter()
                                .filter_map(|(&v, at)| {
                                    let d = (shell.verts[v].p - p).norm();
                                    (d <= 2.0 * h).then_some(())?;
                                    Some((d, v, corner_in(at, fa)?, corner_in(at, g)?))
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
                                // A crossing that stops within both cells has come to
                                // where it turns back on itself, at a fold of one's
                                // sheet: halved steps bring its end within the vertex
                                // tolerance of the turn, where the stretch from the
                                // other side ends too.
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
                                            ((np - p).norm() <= 2.0 * len
                                                && (np - p).dot(&dir) > 0.0)
                                                .then_some((nq, ng, np))
                                        });
                                    match on {
                                        Some(on) => (qf, qg, p) = on,
                                        None => len *= 0.5,
                                    }
                                }
                                while run.last().is_some_and(|l| (l.2 - p).norm() < 0.1 * h) {
                                    run.pop();
                                }
                                run.push((qf, qg, p));
                                open += 1;
                                // The crossing goes on beyond the fold, in the folded
                                // sheet's parameters along the direction its points do
                                // not move by there: as far beyond as the point before.
                                let before = run.len().checked_sub(2).map(|k| run[k]);
                                let hop = before.filter(|_| !hopped).and_then(|b| {
                                    let beyond = |s: &Surface, q: &P2, was: &P2| {
                                        let (_, su, sv) = s.d1(q.x, q.y);
                                        (su.cross(&sv).norm() <= 0.02 * su.norm() * sv.norm())
                                            .then_some(())?;
                                        let k =
                                            V2::new(sv.norm(), -su.norm() * su.dot(&sv).signum());
                                        Some(q + k * ((q - was).dot(&k) / k.norm_squared()))
                                    };
                                    let (mut nq, mut ng) =
                                        match (beyond(sf, &qf, &b.0), beyond(sg, &qg, &b.1)) {
                                            (Some(nq), None) => (nq, b.1),
                                            (None, Some(ng)) => (b.0, ng),
                                            _ => return None,
                                        };
                                    let folded = (nq, ng);
                                    let np = onto(sf, sg, &mut nq, &mut ng, close)?;
                                    let far = (b.2 - p).norm();
                                    // (Still beyond the fold: nearer where it was sent
                                    // than the point before.)
                                    let stays = |n: &P2, sent: &P2, was: &P2| {
                                        (n - sent).norm() <= (n - was).norm()
                                    };
                                    let t = along(sf, sg, &nq, &ng)?;
                                    ((np - p).norm() <= 3.0 * far
                                        && (np - p).norm() >= 0.25 * far
                                        && stays(&nq, &folded.0, &b.0)
                                        && stays(&ng, &folded.1, &b.1)
                                        && within(&polys[fa], &nq)
                                        && within(&polys[g], &ng))
                                    .then(|| {
                                        (nq, ng, np, if t.dot(&(np - p)) < 0.0 { -t } else { t })
                                    })
                                });
                                if let Some((nq, ng, np, on)) = hop {
                                    hops.push(np);
                                    jobs.push_back((fa, g, nq, ng, np, Some(on), None, false));
                                }
                                if debug {
                                    // (How near parallel each sheet's two directions are
                                    // there: zero at a fold.)
                                    let spread = |s: &Surface, q: &P2| {
                                        let (_, su, sv) = s.d1(q.x, q.y);
                                        su.cross(&sv).norm()
                                            / (su.norm() * sv.norm()).max(tol::TINY)
                                    };
                                    eprintln!(
                                        "    cells {fa} and {g}: a crossing ends within both (on beyond a fold {}, started beyond one {hopped}) at {p:.4?} after {} points, at ({:.5} {:.5}) of {:?} and ({:.5} {:.5}) of {:?}; their directions' spread {:.2e} and {:.2e}, the crossing's direction {:?}",
                                        hop.is_some(),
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
                    // An edge from such a corner that lies in the other cell is a cut of it: a
                    // contact folded back over its neighbour lies in it, and the cell beyond
                    // the fold starts along that edge.
                    for (v, y, qy) in corners {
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
                                node_at(&mut nodes, vtol, run[0].2, At::Vertex(v)),
                                node_at(
                                    &mut nodes,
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
                    let hugs = |face: usize| {
                        let ends = [all[0].2, all[all.len() - 1].2];
                        let inner: Vec<_> = all[1..all.len() - 1]
                            .iter()
                            .filter(|a| ends.iter().all(|e| (e - a.2).norm() > 4.0 * vtol))
                            .collect();
                        let on = inner
                            .iter()
                            .filter(|a| {
                                face_edges[face].iter().any(|&e| {
                                    let e = &shell.edges[e];
                                    !e.degenerate && {
                                        let s = e.curve.closest(&a.2, e.t[0], e.t[1]);
                                        (e.curve.point(s) - a.2).norm() <= 4.0 * vtol
                                    }
                                })
                            })
                            .count();
                        2 * on > inner.len()
                    };
                    // (Kept either way, so that it is not traced again.)
                    let mut dead = hugs(fa) && hugs(g);
                    if dead {
                        hugging += 1;
                    }
                    // (Out from a vertex and back to it: a corner's sliver.)
                    if !closed && ends[0] == ends[1] {
                        short += 1;
                        dead = true;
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
            }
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
                "  crossings: {} traced from {seeds} seeds ({lost} with no crossing found, {open} ends within a face, {hugging} along both faces' edges, {short} back to their vertex), by {:.1} s",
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
        // Where two crossings of a face cross: a point of three faces.
        let mut triples = 0;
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
                        // other crossing arrives there.
                        let ending = |t: usize| {
                            let tr = &traces[t];
                            [(tr.p[0], tr.ends[0]), (tr.p[tr.p.len() - 1], tr.ends[1])]
                                .into_iter()
                                .find(|e| (e.0 - p).norm() <= 0.25 * h)
                                .map(|e| e.1)
                        };
                        // (Only an end that is itself on all three faces: the crossing cut
                        // there runs through its point, as far as 0.05 mm from this one.)
                        let at_end = ending(ta).or(ending(tz)).and_then(|id| {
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
                    }
                }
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
                        let Some((k, at, off)) =
                            t.p.windows(2)
                                .enumerate()
                                .map(|(k, w)| {
                                    let d = w[1] - w[0];
                                    let at = ((n - w[0]).dot(&d) / d.norm_squared().max(tol::TINY))
                                        .clamp(0.0, 1.0);
                                    (k, at, (w[0] + d * at - n).norm())
                                })
                                .min_by(|a, z| a.2.total_cmp(&z.2))
                        else {
                            continue;
                        };
                        if off > 0.5 * h {
                            continue;
                        }
                        // The crossing itself through the node, not a branch of it beside
                        // (0.12 mm off on the sharp plate's whole tumble): slid along from
                        // the chord's foot to where it is nearest.
                        let (sf, sg) = (&shell.faces[t.f[0]].surf, &shell.faces[t.f[1]].surf);
                        let lerp =
                            |slot: usize| t.q[slot][k] + (t.q[slot][k + 1] - t.q[slot][k]) * at;
                        let (mut q0, mut q1) = (lerp(0), lerp(1));
                        let mut left = f64::INFINITY;
                        for _ in 0..8 {
                            let Some(p) = onto(sf, sg, &mut q0, &mut q1, close) else {
                                break;
                            };
                            left = (n - p).norm();
                            if left <= vtol {
                                break;
                            }
                            let Some(dir) = along(sf, sg, &q0, &q1) else {
                                break;
                            };
                            let (Some(d0), Some(d1)) =
                                (step_of(sf, &q0, &dir), step_of(sg, &q1, &dir))
                            else {
                                break;
                            };
                            let by = (n - p).dot(&dir);
                            q0 += d0 * by;
                            q1 += d1 * by;
                        }
                        // (A node a quarter step from the crossing's end is that end.)
                        let ended =
                            (t.p[0] - n).norm().min((t.p[t.p.len() - 1] - n).norm()) <= 0.25 * h;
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
        for tr in &mut traces {
            for e in &mut tr.ends {
                *e = merged[*e];
            }
            for c in &mut tr.cuts {
                c.2 = merged[c.2];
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
        for (ti, tr) in traces.iter_mut().enumerate().filter(|(_, t)| !t.dead) {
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
            for (mut run, ends) in runs {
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
                    continue;
                }
                // (Between two of its rim nodes along their edge: outside the cell.)
                let rim = |node: usize| {
                    backs
                        .iter()
                        .find(|b| b.0 == ti && merged[b.1] == node)
                        .map(|b| b.2)
                };
                if let (Some(e), Some(z)) = (rim(ends[0]), rim(ends[1]))
                    && e == z
                {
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
                let lies_on = (0..2).find_map(|slot| {
                    let (pa, pz) = (nodes[ends[0]].0, nodes[ends[1]].0);
                    let mid = run[run.len() / 2].2;
                    face_edges[tr.f[slot]]
                        .iter()
                        .copied()
                        .find(|&e| {
                            let ed = &shell.edges[e];
                            !ed.degenerate
                                && {
                                    let (va, vz) = (shell.verts[ed.v[0]].p, shell.verts[ed.v[1]].p);
                                    let near = |p: P3, q: P3| (p - q).norm() <= 4.0 * vtol;
                                    (near(pa, va) && near(pz, vz)) || (near(pa, vz) && near(pz, va))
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
                let v = ends.map(|n| verts.node(&mut out, shell, &nodes, n, vtol));
                let curve =
                    Curve::Nurbs(Rc::new(NurbsCurve::interpolate(&pts, &at, deg, None, None)));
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
                        ))),
                        ends,
                        [0.0, at[at.len() - 1]],
                    ));
                }
            }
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
        let (mut pieces, mut kept, mut whole) = (0, 0, 0);
        let mut turned_over = 0;
        let mut made_from: Vec<usize> = Vec::new();
        // The cells' pieces, each to be kept or dropped: its cell, its loops and them in
        // (u, v), and whether it is a cell no crossing cuts.
        let mut made: Vec<(usize, Vec<Vec<Piece>>, Vec<Vec<P2>>, bool)> = Vec::new();
        let mut pruned: Vec<(usize, usize)> = Vec::new();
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
                            eprintln!(
                                "    cell {fi}: a cut of {:.3} ends loose at node {n} {:?}{}",
                                from.3[1] - from.3[0],
                                nodes[n].1,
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
                whole += 1;
                made.push((fi, boundary, polys[fi].clone(), true));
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
            let split = split_face(&f.surf, !f.sense, &boundary, &cuts).faces;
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
            for loops in split {
                let polys: Vec<Vec<P2>> = loops
                    .iter()
                    .map(|l| {
                        l.iter()
                            .flat_map(|a| (0..8).map(move |k| a.uv_at(k as f64 / 8.0)))
                            .collect()
                    })
                    .collect();
                made.push((fi, loops, polys, false));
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
        }
        if debug {
            eprintln!(
                "  crossings: {} pieces cut by {:.1} s",
                made.len(),
                t0.elapsed().as_secs_f64()
            );
        }
        // Rossignac's step 7: a piece is kept or dropped whole, by points within it; all at
        // once, a point's instants being most of the trim's work.
        // (With each piece's width: how far its points are from its boundary, at most.)
        let (votes, widths): (Vec<(usize, Vec<P2>)>, Vec<f64>) = {
            let asked: Vec<(usize, &Vec<Vec<P2>>)> = made.iter().map(|m| (m.0, &m.2)).collect();
            asked
                .into_par_iter()
                .map(|(fi, polys)| {
                    let inside = super::super::boolean::interior_points_of_polys(polys);
                    let s = &shell.faces[fi].surf;
                    let rim: Vec<Vec<P3>> = polys
                        .iter()
                        .map(|l| l.iter().map(|q| s.eval(q.x, q.y)).collect())
                        .collect();
                    let width = inside
                        .iter()
                        .map(|q| {
                            let p = s.eval(q.x, q.y);
                            rim.iter()
                                .flat_map(|l| {
                                    (0..l.len()).map(move |k| (l[k], l[(k + 1) % l.len()]))
                                })
                                .map(|(a, z)| {
                                    let d = z - a;
                                    let at = ((p - a).dot(&d) / d.norm_squared().max(tol::TINY))
                                        .clamp(0.0, 1.0);
                                    (a + d * at - p).norm()
                                })
                                .fold(f64::INFINITY, f64::min)
                        })
                        .fold(0.0, f64::max);
                    (
                        (inside.iter().filter(|q| covered(fi, q)).count(), inside),
                        width,
                    )
                })
                .unzip()
        };
        // Of a face's two pieces at a crossing the one behind the other face is within the
        // sweep, whatever its points say: a degree of the motion buries a sliver a tenth of
        // a micron deep, less than the cover tells apart.
        let behind: Vec<bool> = {
            let mut on: HashMap<usize, Vec<(usize, &Curve)>> = HashMap::new();
            for (g, cuts) in cuts_on.iter().enumerate() {
                for c in cuts {
                    on.entry(c.0).or_default().push((g, &c.1));
                }
            }
            for (edge, (n, pc, _)) in &laid_on {
                on.entry(*edge).or_default().push((*n, pc));
            }
            let out = |face: &Face, q: P2| {
                let n = face.surf.normal(q.x, q.y);
                if face.sense { n } else { -n }
            };
            made.iter()
                .map(|(fi, loops, _, _)| {
                    let f = &shell.faces[*fi];
                    loops.iter().flatten().filter(|a| a.cut).any(|a| {
                        // Along an edge whose own cell touches this one there, the piece
                        // on that cell's side lies under it (a contact folded back over
                        // the piece, the cell beyond the fold starting along the edge):
                        // one of two sheets no farther apart than the fold is deep.
                        if let Some((n, pc, fwd)) = laid_on.get(&a.edge) {
                            let theirs = &shell.faces[*n];
                            let side: f64 = (0..5)
                                .filter_map(|k| {
                                    let s = 0.1 + 0.2 * k as f64;
                                    let (qa, qz) = (a.uv_at(s - 0.01), a.uv_at(s + 0.01));
                                    let way = (f.surf.eval(qz.x, qz.y) - f.surf.eval(qa.x, qa.y))
                                        .try_normalize(tol::TINY)?;
                                    let (from, to) = if a.fwd {
                                        (a.t[0], a.t[1])
                                    } else {
                                        (a.t[1], a.t[0])
                                    };
                                    let t = from + (to - from) * s;
                                    let h = 0.01 * (a.t[1] - a.t[0]);
                                    let at = |t: f64| {
                                        let q = pc.point(t);
                                        (P2::new(q.x, q.y), theirs.surf.eval(q.x, q.y))
                                    };
                                    let qn = at(t).0;
                                    let along = (at(t + h).1 - at(t - h).1)
                                        .try_normalize(tol::TINY)?
                                        * if *fwd { 1.0 } else { -1.0 };
                                    let q = a.uv_at(s);
                                    (facing(*fi, &q).cross(&facing(*n, &qn)).norm() <= 0.05).then(
                                        || out(f, q).cross(&way).dot(&out(theirs, qn).cross(&along)),
                                    )
                                })
                                .sum();
                            if shown == Some(*fi) {
                                eprintln!(
                                    "    piece's cut {} along an edge of cell {n}: on its side by {side:.3e}",
                                    a.edge
                                );
                            }
                            if side > 0.0 {
                                return true;
                            }
                        }
                        let Some(&(g, pc)) = on
                            .get(&a.edge)
                            .filter(|l| l.len() == 2)
                            .and_then(|l| l.iter().find(|x| x.0 != *fi))
                        else {
                            return false;
                        };
                        // The piece lies to the left of its way along the crossing, seen
                        // from its sheet's own outside: summed along it, how far that is out
                        // of the body that made the other face.
                        let lean: f64 = (0..5)
                            .filter_map(|k| {
                                let s = 0.1 + 0.2 * k as f64;
                                let (qa, qz) = (a.uv_at(s - 0.01), a.uv_at(s + 0.01));
                                let way = (f.surf.eval(qz.x, qz.y) - f.surf.eval(qa.x, qa.y))
                                    .try_normalize(tol::TINY)?;
                                let (from, to) = if a.fwd {
                                    (a.t[0], a.t[1])
                                } else {
                                    (a.t[1], a.t[0])
                                };
                                let qg = pc.point(from + (to - from) * s);
                                Some(
                                    out(f, a.uv_at(s))
                                        .cross(&way)
                                        .dot(&facing(g, &P2::new(qg.x, qg.y))),
                                )
                            })
                            .sum();
                        if shown == Some(*fi) {
                            let kind = |c: usize| match &own[c] {
                                contact::Own::Edge(e) => format!("edge {e}'s sweep"),
                                contact::Own::Face(face) => format!("face {face}'s contact"),
                                contact::Own::Chord { face, .. } => {
                                    format!("face {face}'s contact by its chord")
                                }
                                contact::Own::At(t) => format!("the body at {t}"),
                                contact::Own::Solved { face, .. } => {
                                    format!("face {face}'s contact, solved")
                                }
                            };
                            let mid = a.uv_at(0.5);
                            let world = f.surf.eval(mid.x, mid.y);
                            eprintln!(
                                "    piece's crossing {} with cell {g} ({}; this cell {}), {:.3e} long, at {:.4?}: leans {lean:.3e} out of it",
                                a.edge,
                                kind(g),
                                kind(*fi),
                                a.t[1] - a.t[0],
                                world
                            );
                        }
                        lean < -5.0 * tol::ANGULAR_POINT
                    })
                })
                .collect()
        };
        // A piece its own points don't settle (a sliver between a crossing and the edge it
        // runs beside) goes with the pieces beside it: across the contact set's own edges,
        // which no crossing parts, and across a crossing with the other face's piece in
        // front of it.
        let keep: Vec<bool> = {
            let crossing: std::collections::HashSet<usize> =
                cuts_on.iter().flatten().map(|c| c.0).collect();
            let mut beside: HashMap<usize, Vec<usize>> = HashMap::new();
            for (k, m) in made.iter().enumerate() {
                for a in m.1.iter().flatten() {
                    if a.cut && !behind[k]
                        || !a.cut
                            && !a.deg
                            && (!crossing.contains(&a.edge) || laid_on.contains_key(&a.edge))
                    {
                        beside.entry(a.edge).or_default().push(k);
                    }
                }
            }
            // (A sliver's points lie within the cover's own error of the body that made the
            // crossing beside it: they settle nothing, however they agree.)
            let mut settled: Vec<Option<bool>> = votes
                .iter()
                .zip(&widths)
                .zip(&behind)
                .map(|(((under, inside), width), behind)| match inside.len() {
                    _ if *behind => Some(false),
                    _ if *width <= 32.0 * vtol => None,
                    0 => None,
                    n if 4 * under <= n => Some(true),
                    n if 4 * under >= 3 * n => Some(false),
                    _ => None,
                })
                .collect();
            for _ in 0..made.len() {
                let mut changed = false;
                for k in 0..made.len() {
                    if settled[k].is_some() {
                        continue;
                    }
                    let (mut kept, mut dropped) = (0, 0);
                    for a in made[k].1.iter().flatten() {
                        for &o in beside
                            .get(&a.edge)
                            .into_iter()
                            .flatten()
                            .filter(|&&o| o != k)
                        {
                            match settled[o] {
                                Some(true) => kept += 1,
                                Some(false) => dropped += 1,
                                None => {}
                            }
                        }
                    }
                    if (kept > 0) != (dropped > 0) {
                        settled[k] = Some(kept > 0);
                        changed = true;
                    }
                }
                if !changed {
                    break;
                }
            }
            settled
                .iter()
                .zip(&votes)
                .map(|(s, (under, inside))| s.unwrap_or(2 * under < inside.len().max(1)))
                .collect()
        };
        let keep: Vec<bool> = keep;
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
                            "cell {} ({} of {} covered, behind {}, {:.2e} wide, kept {})",
                            made[k].0,
                            votes[k].0,
                            votes[k].1.len(),
                            behind[k],
                            widths[k],
                            keep[k]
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
        for (((((fi, loops, _, uncut), (under, inside)), keep), width), behind) in made
            .into_iter()
            .zip(votes)
            .zip(keep)
            .zip(widths)
            .zip(behind)
        {
            let f = &shell.faces[fi];
            {
                pieces += 1;
                if debug && uncut && under > 0 && under < inside.len() {
                    eprintln!(
                        "    cell {fi}: uncut with {under} of {} points covered, {} cuts pruned",
                        inside.len(),
                        cuts_on[fi].len()
                    );
                }
                if shown == Some(fi) {
                    eprintln!(
                        "    piece of {} arcs ({} cuts, edges {:?}), kept {keep}, behind a crossing {behind}, {width:.2e} wide: covered at {under} of {} points {:?}",
                        loops.iter().map(|l| l.len()).sum::<usize>(),
                        loops.iter().flatten().filter(|a| a.cut).count(),
                        loops
                            .iter()
                            .flatten()
                            .filter(|a| a.cut)
                            .map(|a| a.edge)
                            .collect::<Vec<_>>(),
                        inside.len(),
                        inside
                            .iter()
                            .map(|q| (format!("{:.3} {:.3}", q.x, q.y), covered(fi, q)))
                            .collect::<Vec<_>>()
                    );
                    if let Some(q) = inside.first() {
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
                if debug && !keep && under < inside.len() {
                    eprintln!(
                        "    cell {fi}: a piece dropped with {under} of {} points covered, behind a crossing {behind}, {width:.2e} wide",
                        inside.len()
                    );
                }
                if keep {
                    // (Beyond a fold the sheet's own normal points into the sweep.)
                    let over = inside
                        .iter()
                        .filter(|q| {
                            let n = f.surf.normal(q.x, q.y);
                            facing(fi, q).dot(&n) < 0.0
                        })
                        .count();
                    let sense = 2 * over <= inside.len();
                    let turned = sense != f.sense && !inside.is_empty();
                    turned_over += turned as usize;
                    out.faces.push(Face {
                        surf: f.surf.clone(),
                        sense: if inside.is_empty() { f.sense } else { sense },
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
                    kept += 1;
                }
            }
        }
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
        let mut used = vec![0usize; out.edges.len()];
        for c in out.faces.iter().flat_map(|f| f.loops.iter().flatten()) {
            used[c.edge] += 1;
        }
        if debug {
            eprintln!(
                "  crossings: {triples} points of three faces, {along_edges} crossings along an edge; {pieces} pieces ({whole} faces uncut), {kept} kept on {} edges, {} of them without two faces, by {:.1} s",
                out.edges.len(),
                used.iter()
                    .zip(&out.edges)
                    .filter(|(u, e)| **u != 2 && !e.degenerate)
                    .count(),
                t0.elapsed().as_secs_f64()
            );
        }
        if std::env::var("CADRS_SWEEP_CONTACT").as_deref() == Ok("cutpieces") {
            return Ok(out);
        }
        super::super::boolean::assemble_shells(&mut out)
            .map_err(|e| format!("the sweep's faces don't close: {e}"))?;
        if super::super::mass::volume_for_sign(&out) < 0.0 {
            for f in &mut out.faces {
                Body::reverse_face(f);
            }
        }
        Ok(out)
    }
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
