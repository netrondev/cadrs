//! Faces split along iso-parametric lines, and the shape upgrades built on it (OCCT's
//! `ShapeUpgrade` face dividers, behind DRAW's `DT_SplitAngle`, `DT_ClosedSplit`,
//! `DT_ShapeDivide` and `DT_ShapeConvert`):
//! - [`split_angle`]: faces of surfaces of revolution cut so none turns through more than an
//!   angle (`ShapeUpgrade_ShapeDivideAngle`);
//! - [`split_closed`]: faces closed on themselves (a seam) cut in two across each closed
//!   direction (`ShapeUpgrade_ShapeDivideClosed`);
//! - [`split_continuity`]: faces and edges cut where their B-spline is only C0
//!   (`ShapeUpgrade_ShapeDivideContinuity`);
//! - [`split_curvature`]: faces and edges cut where their B-spline's second derivative breaks
//!   (no counterpart in OCCT: the contact set of a sweep asks for it);
//! - [`split_knots`]: faces and edges cut at every knot of their B-spline (the patches of
//!   `ShapeUpgrade_ShapeConvertToBezier`).
//!
//! A face is cut at values of one parameter: where each loop's p-curves cross the iso-line the
//! edges are split (the neighbouring faces share the new vertices), the iso-line's stretches
//! inside the face become new edges (their 3D curve the surface's exact iso-curve, their
//! p-curve a line), and the face's loops and the cuts are traced into faces
//! ([`super::split::split_face`]). A face whose pieces don't add up to its area is left whole.

use super::classify::{InFace, face_polygons, in_face, periodic_candidates};
use super::curve::Curve;
use super::math::*;
use super::nurbs::{H, NurbsCurve, basis_ders, find_span};
use super::split::Arc as SArc;
use super::surface::Surface;
use super::tol;
use super::topo::{Body, Coedge, Edge, Face};
use crate::Result;

/// A parameter direction of a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    /// Lines u = const.
    U,
    /// Lines v = const.
    V,
}

/// The uv box of polygons.
fn uv_box(polys: &[Vec<P2>]) -> Option<((f64, f64), (f64, f64))> {
    let mut u = (f64::INFINITY, f64::NEG_INFINITY);
    let mut v = (f64::INFINITY, f64::NEG_INFINITY);
    for q in polys.iter().flatten() {
        u = (u.0.min(q.x), u.1.max(q.x));
        v = (v.0.min(q.y), v.1.max(q.y));
    }
    (u.0 <= u.1 && v.0 <= v.1).then_some((u, v))
}

/// Face `fi`'s box in (u, v), from its loops (the outer loop's chart).
pub fn face_uv_box(b: &Body, fi: usize) -> Option<((f64, f64), (f64, f64))> {
    uv_box(&face_polygons(b, &b.faces[fi]))
}

/// The point of homogeneous B-spline control points `cps` (degree `p`, `knots`) at `t`, still
/// homogeneous.
fn hom_point(p: usize, knots: &[f64], cps: &[H], t: f64) -> H {
    let span = find_span(cps.len() - 1, p, t, knots);
    let n = &basis_ders(span, t, p, 0, knots)[0];
    let mut h = H::zeros();
    for (i, w) in n.iter().enumerate() {
        h += cps[span - p + i] * *w;
    }
    h
}

/// The surface's iso-line at `c` in direction `dir` as a 3D curve parametrized by the other
/// parameter (the edge of an iso cut, its p-curve a line), good over the stretch `over` of
/// that: exact for every kind of surface but a rolling ball's, whose lines are fitted there. (A
/// ball's line round its spine fitted over the one turn from 0 was past its end on a face that
/// lies before it: the boat's, cut from −1.43 to −0.72, had an edge 0.04 mm off its vertex.)
pub fn iso_curve(s: &Surface, dir: Dir, c: f64, over: (f64, f64)) -> Option<Curve> {
    let rot = |f: &Frame, a: f64| {
        let (sa, ca) = a.sin_cos();
        f.x * ca + f.y * sa
    };
    Some(match (s, dir) {
        (Surface::Plane { f }, Dir::U) => Curve::Line {
            o: f.o + f.x * c,
            d: f.y,
        },
        (Surface::Plane { f }, Dir::V) => Curve::Line {
            o: f.o + f.y * c,
            d: f.x,
        },
        (Surface::Cylinder { f, r }, Dir::U) => Curve::Line {
            o: f.o + rot(f, c) * *r,
            d: f.z,
        },
        (Surface::Cylinder { f, r }, Dir::V) => Curve::Circle {
            c: f.o + f.z * c,
            x: f.x,
            y: f.y,
            r: *r,
        },
        (Surface::Cone { f, r, a }, Dir::U) => Curve::Line {
            o: f.o + rot(f, c) * *r,
            d: rot(f, c) * a.sin() + f.z * a.cos(),
        },
        (Surface::Cone { f, r, a }, Dir::V) => {
            let rr = r + c * a.sin();
            if rr.abs() < tol::DEGENERATE {
                return None;
            }
            // (A negative radius is the circle half a turn on.)
            Curve::Circle {
                c: f.o + f.z * (c * a.cos()),
                x: f.x * rr.signum(),
                y: f.y * rr.signum(),
                r: rr.abs(),
            }
        }
        (Surface::Sphere { f, r }, Dir::U) => Curve::Circle {
            c: f.o,
            x: rot(f, c),
            y: f.z,
            r: *r,
        },
        (Surface::Sphere { f, r }, Dir::V) => {
            let rr = r * c.cos();
            if rr.abs() < tol::REL_FINE * r {
                return None;
            }
            Curve::Circle {
                c: f.o + f.z * (r * c.sin()),
                x: f.x * rr.signum(),
                y: f.y * rr.signum(),
                r: rr.abs(),
            }
        }
        (Surface::Torus { f, rmaj, rmin }, Dir::U) => Curve::Circle {
            c: f.o + rot(f, c) * *rmaj,
            x: rot(f, c),
            y: f.z,
            r: *rmin,
        },
        (Surface::Torus { f, rmaj, rmin }, Dir::V) => {
            let rr = rmaj + rmin * c.cos();
            if rr.abs() < tol::DEGENERATE {
                return None;
            }
            Curve::Circle {
                c: f.o + f.z * (rmin * c.sin()),
                x: f.x * rr.signum(),
                y: f.y * rr.signum(),
                r: rr.abs(),
            }
        }
        (Surface::Revolution { f, m }, Dir::U) => {
            // The meridian turned by c about the axis: F·Rz(c)·Fᵀ (a rotation for either
            // handedness of F).
            let fm = nalgebra::Matrix3::from_columns(&[f.x, f.y, f.z]);
            let (sc, cc) = c.sin_cos();
            let rz = nalgebra::Matrix3::new(cc, -sc, 0.0, sc, cc, 0.0, 0.0, 0.0, 1.0);
            let m3 = fm * rz * fm.transpose();
            m.transformed(&Affine {
                m: m3,
                t: f.o.coords - m3 * f.o.coords,
            })
        }
        (Surface::Revolution { f, m }, Dir::V) => {
            let l = f.local(&m.point(c));
            let rho = (l.x * l.x + l.y * l.y).sqrt();
            if rho < tol::DEGENERATE {
                return None;
            }
            // The meridian's point at u = 0 lies at angle φ in the frame's xy plane.
            let phi = l.y.atan2(l.x);
            Curve::Circle {
                c: f.o + f.z * l.z,
                x: rot(f, phi),
                y: rot(f, phi + PI / 2.0),
                r: rho,
            }
        }
        (Surface::Extrusion { c: base, d }, Dir::U) => Curve::Line {
            o: base.point(c),
            d: *d,
        },
        (Surface::Extrusion { c: base, d }, Dir::V) => {
            base.transformed(&Affine::translation(d * c))
        }
        // Its edges on the faces in closed form; a section and any line between, fitted by
        // the other parameter.
        (Surface::Swept(_), _) => return iso_curve(&s.as_spline(None), dir, c, over),
        (Surface::RollingBall(_), Dir::V) if c == 0.0 || c == 1.0 => s.iso_v(c)?,
        (Surface::RollingBall(b), Dir::U) => Curve::Nurbs(std::sync::Arc::new(
            super::sweep_pipe::fit_curve(&|v| b.point(c, v), (0.0, 1.0), 16, tol::REL * b.r())?,
        )),
        (Surface::RollingBall(b), Dir::V) => {
            Curve::Nurbs(std::sync::Arc::new(super::sweep_pipe::fit_curve(
                &|u| b.point(u, c),
                over,
                16,
                tol::REL * (b.r() + (b.point(0.0, c) - b.point(PI, c)).norm()),
            )?))
        }
        (Surface::Nurbs(n), Dir::U) => {
            let cps: Vec<H> = (0..n.cps[0].len())
                .map(|j| {
                    hom_point(
                        n.du,
                        &n.ku,
                        &n.cps.iter().map(|r| r[j]).collect::<Vec<_>>(),
                        c,
                    )
                })
                .collect();
            Curve::Nurbs(std::sync::Arc::new(NurbsCurve {
                degree: n.dv,
                knots: n.kv.clone(),
                cps,
            }))
        }
        (Surface::Nurbs(n), Dir::V) => {
            let cps: Vec<H> = n.cps.iter().map(|r| hom_point(n.dv, &n.kv, r, c)).collect();
            Curve::Nurbs(std::sync::Arc::new(NurbsCurve {
                degree: n.du,
                knots: n.ku.clone(),
                cps,
            }))
        }
    })
}

/// A crossing of the iso-line by a loop: the edge, its parameter there, the coordinate along
/// the iso-line, and the vertex when it is an edge's end (or a pole).
struct Hit {
    edge: usize,
    t: f64,
    along: f64,
    vertex: Option<usize>,
}

/// The parameters in [t0, t1] where g crosses zero (sampled, then bisected), with whether each
/// is at an end.
fn roots(g: &dyn Fn(f64) -> f64, t0: f64, t1: f64, n: usize) -> Vec<f64> {
    let mut out = Vec::new();
    let ts: Vec<f64> = (0..=n)
        .map(|i| t0 + (t1 - t0) * i as f64 / n as f64)
        .collect();
    let gs: Vec<f64> = ts.iter().map(|&t| g(t)).collect();
    for i in 0..n {
        let (a, b) = (gs[i], gs[i + 1]);
        if a == 0.0 {
            out.push(ts[i]);
            continue;
        }
        if a * b < 0.0 {
            out.push(super::math::root_from(&g, (ts[i], a), (ts[i + 1], b)));
        }
    }
    if gs[n] == 0.0 {
        out.push(ts[n]);
    }
    out
}

/// Splits face `fi` of `b` along the iso-lines at `values` of direction `dir` (values outside
/// the face's range are skipped). Returns the faces it became (`fi` first); the body is left as
/// it was when the cut doesn't give a sound division.
pub fn split_face_iso(b: &mut Body, fi: usize, dir: Dir, values: &[f64]) -> Result<Vec<usize>> {
    let mut trial = b.clone();
    match split_in(&mut trial, fi, dir, values) {
        Some(faces) if faces.len() > 1 => {
            *b = trial;
            Ok(faces)
        }
        _ => Ok(vec![fi]),
    }
}

/// [`split_face_iso`] on `b` itself (`None`: the cut failed, `b` is half done).
fn split_in(b: &mut Body, fi: usize, dir: Dir, values: &[f64]) -> Option<Vec<usize>> {
    let surf = b.faces[fi].surf.clone();
    let polys = face_polygons(b, &b.faces[fi]);
    let ((u0, u1), (v0, v1)) = uv_box(&polys)?;
    let ((a0, a1), (s0, s1)) = match dir {
        Dir::U => ((u0, u1), (v0, v1)),
        Dir::V => ((v0, v1), (u0, u1)),
    };
    let (per_a, per_s) = match dir {
        Dir::U => (surf.u_periodic(), surf.v_periodic()),
        Dir::V => (surf.v_periodic(), surf.u_periodic()),
    };
    let coord = |p: P3| match dir {
        Dir::U => (p.x, p.y),
        Dir::V => (p.y, p.x),
    };
    // Cuts nearer an end, or each other, than a part in 10⁷ of the range are dropped.
    let eps = 1e-7 * (1.0 + (a1 - a0).abs());
    let mut values: Vec<f64> = values
        .iter()
        .copied()
        .filter(|&c| c > a0 + eps && c < a1 - eps)
        .collect();
    values.sort_by(f64::total_cmp);
    values.dedup_by(|x, y| (*x - *y).abs() <= eps);
    if values.is_empty() {
        return None;
    }
    let size = b.face_bbox(fi).diagonal().max(tol::ROUNDOFF);
    // 1. Where the loops cross each iso-line.
    let mut hits: Vec<Vec<Hit>> = values.iter().map(|_| Vec::new()).collect();
    for c in b.faces[fi].loops.iter().flatten() {
        let e = &b.edges[c.edge];
        let n = if matches!(c.pc, Curve::Line { .. }) {
            2
        } else {
            48
        };
        let (lo, hi) = (e.t[0].min(e.t[1]), e.t[0].max(e.t[1]));
        // The coedge's range of the cut coordinate (whole periods of a periodic one are tried).
        let samples: Vec<f64> = (0..=16)
            .map(|i| coord(c.pc.point(lo + (hi - lo) * i as f64 / 16.0)).0)
            .collect();
        let (mn, mx) = samples
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| {
                (a.min(x), b.max(x))
            });
        for (k, &val) in values.iter().enumerate() {
            let shifts: Vec<f64> = if per_a {
                (-3..=3)
                    .map(|j| val + TAU * j as f64)
                    .filter(|x| *x >= mn - 1.0 && *x <= mx + 1.0)
                    .collect()
            } else {
                vec![val]
            };
            for target in shifts {
                let g = |t: f64| coord(c.pc.point(t)).0 - target;
                for t in roots(&g, lo, hi, n) {
                    let along = coord(c.pc.point(t)).1;
                    // (A pole's crossing is its vertex.)
                    let vertex = if e.degenerate
                        || (t - e.t[0]).abs() <= tol::REL * (1.0 + (hi - lo))
                        || (e.point(t) - b.verts[e.v[0]].p).norm() <= tol::REL * size
                    {
                        Some(e.v[0])
                    } else if (t - e.t[1]).abs() <= tol::REL * (1.0 + (hi - lo))
                        || (e.point(t) - b.verts[e.v[1]].p).norm() <= tol::REL * size
                    {
                        Some(e.v[1])
                    } else {
                        None
                    };
                    hits[k].push(Hit {
                        edge: c.edge,
                        t,
                        along,
                        vertex,
                    });
                }
            }
        }
    }
    // 2. The stretches of each iso-line inside the face, by the hits at their ends.
    let along_of = |h: &Hit| {
        let mut s = h.along;
        if per_s {
            while s < s0 - tol::ROUNDOFF {
                s += TAU;
            }
            while s > s1 + tol::ROUNDOFF {
                s -= TAU;
            }
        }
        s
    };
    // Whether the iso-line from sa to sb lies along the face's boundary, within an edge's
    // own tolerance of it at each of three points. Such a stretch is no cut and splits no
    // edge: a curvature break's line wove along a boat's edge of tolerance 2.7e-4 mm, cut
    // that edge twice 1.7e-5 mm apart, and the body's mesh did not close there.
    let hugs = |b: &Body, val: f64, sa: f64, sb: f64| {
        [0.25, 0.5, 0.75].iter().all(|&part| {
            let s = sa + (sb - sa) * part;
            let p = match dir {
                Dir::U => surf.eval(val, s),
                Dir::V => surf.eval(s, val),
            };
            b.faces[fi].loops.iter().flatten().any(|c| {
                let e = &b.edges[c.edge];
                !e.degenerate && {
                    let t = e.curve.closest(&p, e.t[0].min(e.t[1]), e.t[0].max(e.t[1]));
                    (e.curve.point(t) - p).norm() <= e.tol
                }
            })
        })
    };
    let mut stretches: Vec<Vec<(usize, usize, f64, f64)>> = Vec::new();
    for (k, &val) in values.iter().enumerate() {
        let mut order: Vec<(f64, usize)> = hits[k]
            .iter()
            .enumerate()
            .map(|(i, h)| (along_of(h), i))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        // (Two edges' hits at the vertex they share are one: the one that has the vertex.)
        order.dedup_by(|x, y| {
            let same = (x.0 - y.0).abs() <= tol::REL * (1.0 + (s1 - s0));
            if same && hits[k][y.1].vertex.is_none() {
                y.1 = x.1;
            }
            same
        });
        let kept = order
            .windows(2)
            .filter_map(|w| {
                let ((sa, ia), (sb, ib)) = (w[0], w[1]);
                let mid = 0.5 * (sa + sb);
                let uv = match dir {
                    Dir::U => P2::new(val, mid),
                    Dir::V => P2::new(mid, val),
                };
                let within = periodic_candidates(&surf, uv.x, uv.y, &polys)
                    .into_iter()
                    // (Strictly inside: a line along the face's boundary is no cut.)
                    .any(|q| in_face(&polys, &surf, q, 1e-18) == InFace::Inside);
                (within && !hugs(b, val, sa, sb)).then_some((ia, ib, sa, sb))
            })
            .collect();
        stretches.push(kept);
    }
    // 3. Edges split where a stretch ends on them (the highest parameter first, so the
    // earlier pieces keep the edge's index).
    let mut splits: Vec<(usize, f64)> = stretches
        .iter()
        .enumerate()
        .flat_map(|(k, kept)| kept.iter().flat_map(move |s| [(k, s.0), (k, s.1)]))
        .map(|(k, i)| &hits[k][i])
        .filter(|h| h.vertex.is_none())
        .map(|h| (h.edge, h.t))
        .collect();
    splits.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)));
    splits.dedup_by(|x, y| x.0 == y.0 && (x.1 - y.1).abs() <= tol::REL_FINE * (1.0 + x.1.abs()));
    let mut made: Vec<((usize, f64), usize)> = Vec::new();
    for &(e, t) in &splits {
        let v = super::unify::split_edge(b, e, t);
        made.push(((e, t), v));
    }
    for h in hits.iter_mut().flatten() {
        if h.vertex.is_none() {
            h.vertex = made
                .iter()
                .find(|((e, t), _)| {
                    *e == h.edge && (*t - h.t).abs() <= tol::REL_FINE * (1.0 + t.abs())
                })
                .map(|x| x.1);
        }
    }
    // 4. The stretches: new edges.
    let mut cuts: Vec<SArc> = Vec::new();
    for (k, &val) in values.iter().enumerate() {
        let Some(over) = stretches[k]
            .iter()
            .map(|x| (x.2, x.3))
            .reduce(|a, z| (a.0.min(z.0), a.1.max(z.1)))
        else {
            continue;
        };
        let curve = iso_curve(&surf, dir, val, over)?;
        for &(ia, ib, sa, sb) in &stretches[k] {
            let (Some(va), Some(vb)) = (hits[k][ia].vertex, hits[k][ib].vertex) else {
                continue;
            };
            let pc = match dir {
                Dir::U => Curve::Line {
                    o: P3::new(val, 0.0, 0.0),
                    d: V3::y(),
                },
                Dir::V => Curve::Line {
                    o: P3::new(0.0, val, 0.0),
                    d: V3::x(),
                },
            };
            b.edges.push(Edge {
                curve: curve.clone(),
                t: [sa, sb],
                v: [va, vb],
                degenerate: false,
                tol: super::topo::TOL_MIN,
            });
            cuts.push(SArc {
                edge: b.edges.len() - 1,
                fwd: true,
                pc,
                t: [sa, sb],
                v: [va, vb],
                cut: true,
                deg: false,
            });
        }
    }
    if cuts.is_empty() {
        return None;
    }
    trace_pieces(b, fi, cuts)
}

/// A face's area in its surface's own parameters: ∮ u dv round its loops, by their p-curves.
/// The pieces a face is cut into add up to it whatever the surface (each cut is gone along
/// once each way), and it costs no point of the surface.
fn uv_area(b: &Body, fi: usize) -> f64 {
    // (Gauss–Legendre, five points: exact for u·v' of a quintic p-curve's span.)
    const X: [f64; 5] = [
        -0.906_179_845_938_664,
        -0.538_469_310_105_683_1,
        0.0,
        0.538_469_310_105_683_1,
        0.906_179_845_938_664,
    ];
    const W: [f64; 5] = [
        0.236_926_885_056_189_08,
        0.478_628_670_499_366_47,
        0.568_888_888_888_888_9,
        0.478_628_670_499_366_47,
        0.236_926_885_056_189_08,
    ];
    let mut area = 0.0;
    for c in b.faces[fi].loops.iter().flatten() {
        let e = &b.edges[c.edge];
        let (t0, t1) = super::topo::co_range(e, c.fwd);
        let (lo, hi) = (t0.min(t1), t0.max(t1));
        // (A line whole; anything else in short steps of each of its spans, so that an edge
        // cut in two adds up to itself far within the measure the pieces are held to.)
        let steps = |a: f64, z: f64| match c.pc {
            Curve::Line { .. } => 1,
            Curve::Nurbs(_) => 4,
            _ => (((z - a) / 0.05).ceil() as usize).max(1),
        };
        let mut along = 0.0;
        for w in c.pc.pieces(lo, hi).windows(2) {
            let n = steps(w[0], w[1]);
            for k in 0..n {
                let (a, z) = (
                    w[0] + (w[1] - w[0]) * k as f64 / n as f64,
                    w[0] + (w[1] - w[0]) * (k + 1) as f64 / n as f64,
                );
                let (m, r) = (0.5 * (a + z), 0.5 * (z - a));
                for (x, gw) in X.iter().zip(W) {
                    let (uv, duv, _) = c.pc.d2(m + r * x);
                    along += gw * r * uv.x * duv.y;
                }
            }
        }
        area += if t0 <= t1 { along } else { -along };
    }
    area
}

/// Face `fi` of `b` traced into pieces along `cuts` (new edges already in `b`, ending at
/// vertices of its loops): the pieces replace it (`fi` first, the rest added to its shell).
/// `None` when a piece's loop doesn't close or the pieces' areas (in the surface's parameters)
/// don't add up to the face's.
pub(crate) fn trace_pieces(b: &mut Body, fi: usize, cuts: Vec<SArc>) -> Option<Vec<usize>> {
    // (What the pieces must add up to: the face's area in its surface's parameters.)
    let area0 = uv_area(b, fi);
    // 4. The face traced into pieces.
    let f = b.faces[fi].clone();
    let boundary: Vec<Vec<SArc>> = f
        .loops
        .iter()
        .map(|l| {
            l.iter()
                .map(|c| {
                    let e = &b.edges[c.edge];
                    SArc {
                        edge: c.edge,
                        fwd: c.fwd,
                        pc: c.pc.clone(),
                        t: e.t,
                        v: [b.co_start(c), b.co_end(c)],
                        cut: false,
                        deg: e.degenerate,
                    }
                })
                .collect()
        })
        .collect();
    let res = super::split::split_face(&f.surf, !f.sense, &boundary, &cuts);
    if res.faces.len() < 2 {
        return None;
    }
    let mut out = Vec::new();
    let mut deg_pieces: Vec<((usize, i64, i64), usize)> = Vec::new();
    for loops in res.faces {
        let mut face = Face {
            surf: f.surf.clone(),
            sense: f.sense,
            loops: Vec::new(),
        };
        for l in loops {
            let mut coedges = Vec::new();
            for a in l {
                let mut edge = a.edge;
                let (lo, hi) = (a.t[0].min(a.t[1]), a.t[0].max(a.t[1]));
                let e = &b.edges[edge];
                if a.deg
                    && ((lo - e.t[0]).abs() > tol::ROUNDOFF_FINE
                        || (hi - e.t[1]).abs() > tol::ROUNDOFF_FINE)
                {
                    // A piece of a pole: an edge of its own.
                    let key = (edge, (lo * 1e9).round() as i64, (hi * 1e9).round() as i64);
                    edge = match deg_pieces.iter().find(|(k, _)| *k == key) {
                        Some(&(_, x)) => x,
                        None => {
                            b.edges.push(Edge {
                                t: [lo, hi],
                                ..e.clone()
                            });
                            deg_pieces.push((key, b.edges.len() - 1));
                            b.edges.len() - 1
                        }
                    };
                }
                coedges.push(Coedge {
                    edge,
                    fwd: a.fwd,
                    pc: a.pc,
                });
            }
            face.loops.push(coedges);
        }
        if out.is_empty() {
            b.faces[fi] = face;
            out.push(fi);
        } else {
            b.faces.push(face);
            out.push(b.faces.len() - 1);
        }
    }
    // Every piece's loops close, and the pieces make up the face.
    for &g in &out {
        for l in &b.faces[g].loops {
            for k in 0..l.len() {
                if b.co_end(&l[k]) != b.co_start(&l[(k + 1) % l.len()]) {
                    return None;
                }
            }
        }
    }
    let area: f64 = out.iter().map(|&g| uv_area(b, g)).sum();
    if !((area - area0).abs() <= tol::REL_POINT * area0.abs().max(tol::DEGENERATE)) {
        if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
            eprintln!(
                "split: face {fi}'s {} pieces add up to {area:.9} in its parameters, not its {area0:.9}",
                out.len()
            );
        }
        return None;
    }
    for s in &mut b.shells {
        if s.faces.contains(&fi) {
            s.faces.extend(out[1..].iter().copied());
        }
    }
    Some(out)
}

/// The angle a face of a surface of revolution turns through about its axis (`None` for other
/// surfaces): u is the angle on cylinders, cones, spheres, tori and surfaces of revolution.
fn turns(s: &Surface) -> bool {
    matches!(
        s,
        Surface::Cylinder { .. }
            | Surface::Cone { .. }
            | Surface::Sphere { .. }
            | Surface::Torus { .. }
            | Surface::Revolution { .. }
    )
}

/// Cuts the faces of surfaces of revolution so none spans more than `max_angle` (radians) about
/// its axis: a face over an angle a is cut into ⌈a / max_angle⌉ equal sectors. Returns, for
/// each face of the result, the face of `b` it is a piece of.
pub fn split_angle(b: &mut Body, max_angle: f64) -> Result<Vec<usize>> {
    // (At most about 6300 sectors to a turn.)
    let max_angle = max_angle.max(1e-3);
    each_face(b, |b, fi| {
        if !turns(&b.faces[fi].surf) {
            return Ok(vec![fi]);
        }
        let Some(((u0, u1), _)) = face_uv_box(b, fi) else {
            return Ok(vec![fi]);
        };
        let span = u1 - u0;
        if span <= max_angle * (1.0 + tol::REL) {
            return Ok(vec![fi]);
        }
        let n = (span / max_angle - tol::ROUNDOFF).ceil() as usize;
        let values: Vec<f64> = (1..n).map(|k| u0 + span * k as f64 / n as f64).collect();
        split_face_iso(b, fi, Dir::U, &values)
    })
}

/// Whether face `fi` closes on itself across direction `dir`: an edge it uses twice with
/// p-curves a period apart in that direction (a seam).
fn closed_across(b: &Body, fi: usize, dir: Dir) -> bool {
    let f = &b.faces[fi];
    let cs: Vec<&Coedge> = f.loops.iter().flatten().collect();
    cs.iter().enumerate().any(|(i, c)| {
        let e = &b.edges[c.edge];
        !e.degenerate
            && cs[i + 1..].iter().any(|d| {
                d.edge == c.edge && {
                    let t = e.mid_t();
                    let (p, q) = (c.pc.point(t), d.pc.point(t));
                    let (dp, other) = match dir {
                        Dir::U => ((p.x - q.x).abs(), (p.y - q.y).abs()),
                        Dir::V => ((p.y - q.y).abs(), (p.x - q.x).abs()),
                    };
                    dp > tol::point() && other <= tol::REL_POINT * (1.0 + dp)
                }
            })
    })
}

/// Cuts each face that closes on itself (a seam in u or v) into two across each closed
/// direction, at the middle of its range. Returns each result face's face of `b`.
pub fn split_closed(b: &mut Body) -> Result<Vec<usize>> {
    each_face(b, |b, fi| {
        let mut pieces = vec![fi];
        for dir in [Dir::U, Dir::V] {
            let mut next = Vec::new();
            for g in pieces {
                if !closed_across(b, g, dir) {
                    next.push(g);
                    continue;
                }
                let Some(((u0, u1), (v0, v1))) = face_uv_box(b, g) else {
                    next.push(g);
                    continue;
                };
                let mid = match dir {
                    Dir::U => 0.5 * (u0 + u1),
                    Dir::V => 0.5 * (v0 + v1),
                };
                next.extend(split_face_iso(b, g, dir, &[mid])?);
            }
            pieces = next;
        }
        Ok(pieces)
    })
}

/// The knots of a B-spline where it is only C0 (multiplicity at least its degree) and not
/// tangent-continuous either, inside (a, b).
fn c0_knots(
    degree: usize,
    knots: &[f64],
    a: f64,
    b: f64,
    tangent: &dyn Fn(f64, bool) -> V3,
) -> Vec<f64> {
    distinct_knots(knots, a, b)
        .into_iter()
        .filter(|&k| {
            let m = knots
                .iter()
                .filter(|x| (**x - k).abs() <= tol::REL_FINE * (1.0 + k.abs()))
                .count();
            m >= degree && {
                let (l, r) = (tangent(k, false), tangent(k, true));
                (l - r).norm() > tol::REL * (l.norm() + r.norm())
            }
        })
        .collect()
}

/// The distinct knot values strictly inside (a, b).
fn distinct_knots(knots: &[f64], a: f64, b: f64) -> Vec<f64> {
    let eps = tol::REL * (1.0 + (b - a).abs());
    let mut out: Vec<f64> = knots
        .iter()
        .copied()
        .filter(|&k| k > a + eps && k < b - eps)
        .collect();
    out.dedup_by(|x, y| (*x - *y).abs() <= tol::REL_FINE * (1.0 + x.abs()));
    out
}

/// The step off a knot, as a part of the range, at which a one-sided derivative is taken.
const SIDE_STEP: f64 = tol::DIFF_STEP_FINE;

/// A B-spline curve's derivative at `t` from the left (`right` false) or the right.
fn side_tangent(n: &NurbsCurve, t: f64, right: bool) -> V3 {
    let (lo, hi) = n.range();
    let h = SIDE_STEP * (hi - lo);
    let s = if right {
        (t + h).min(hi)
    } else {
        (t - h).max(lo)
    };
    n.ders(s, 1)[1]
}

/// Cuts edges and faces where their B-splines are only C0, so each edge's curve and each face's
/// surface is at least C1 over it, and restricts edge curves to their edges. Returns each
/// result face's face of `b`.
pub fn split_continuity(b: &mut Body) -> Result<Vec<usize>> {
    split_edges_at(b, &|n, a, z| {
        c0_knots(n.degree, &n.knots, a, z, &|t, r| side_tangent(n, t, r))
    });
    each_face(b, |b, fi| {
        let Surface::Nurbs(n) = b.faces[fi].surf.clone() else {
            return Ok(vec![fi]);
        };
        let Some(((u0, u1), (v0, v1))) = face_uv_box(b, fi) else {
            return Ok(vec![fi]);
        };
        let (vm, um) = (0.5 * (v0 + v1), 0.5 * (u0 + u1));
        let du = |u: f64, right: bool| {
            let h = SIDE_STEP * (u1 - u0).max(tol::DEGENERATE);
            let s = if right { u + h } else { u - h };
            n.ders1(s, vm).1
        };
        let dv = |v: f64, right: bool| {
            let h = SIDE_STEP * (v1 - v0).max(tol::DEGENERATE);
            let s = if right { v + h } else { v - h };
            n.ders1(um, s).2
        };
        let us = c0_knots(n.du, &n.ku, u0, u1, &du);
        let vs = c0_knots(n.dv, &n.kv, v0, v1, &dv);
        split_both(b, fi, &us, &vs)
    })
}

/// The knots of a B-spline inside (a, b) where its first or second derivative (`ders`, from
/// the left or the right) breaks: of multiplicity at least its degree less one.
fn c1_knots(
    degree: usize,
    knots: &[f64],
    a: f64,
    b: f64,
    ders: &dyn Fn(f64, bool) -> Vec<(V3, V3)>,
) -> Vec<f64> {
    distinct_knots(knots, a, b)
        .into_iter()
        .filter(|&k| {
            let m = knots
                .iter()
                .filter(|x| (**x - k).abs() <= tol::REL_FINE * (1.0 + k.abs()))
                .count();
            m + 1 >= degree
                && ders(k, false).iter().zip(&ders(k, true)).any(|(l, r)| {
                    let breaks =
                        |l: V3, r: V3| (l - r).norm() > tol::REL_POINT * (l.norm() + r.norm());
                    breaks(l.0, r.0) || breaks(l.1, r.1)
                })
        })
        .collect()
}

/// A B-spline curve's first and second derivatives at `t` from the left or the right.
fn side_ders(n: &NurbsCurve, t: f64, right: bool) -> Vec<(V3, V3)> {
    let (lo, hi) = n.range();
    let h = SIDE_STEP * (hi - lo);
    let s = if right {
        (t + h).min(hi)
    } else {
        (t - h).max(lo)
    };
    let d = n.ders2(s);
    vec![(d.1, d.2)]
}

/// The u and the v inside `within` across which a surface's second derivative breaks, as
/// three places along a face's box `at` show it: a B-spline surface's own knots, or those of
/// the curve an extrusion or a surface of revolution is made of.
fn curvature_breaks(
    surf: &Surface,
    within: ((f64, f64), (f64, f64)),
    at: ((f64, f64), (f64, f64)),
) -> (Vec<f64>, Vec<f64>) {
    let ((a0, a1), (b0, b1)) = within;
    let ((u0, u1), (v0, v1)) = at;
    match surf {
        Surface::Nurbs(n) => {
            // (A break may vanish at one place along a knot line.)
            let along = |lo: f64, hi: f64| [0.25, 0.5, 0.75].map(|w| lo + (hi - lo) * w);
            let du = |u: f64, right: bool| {
                let h = SIDE_STEP * (u1 - u0).max(tol::DEGENERATE);
                let s = if right { u + h } else { u - h };
                along(v0, v1)
                    .iter()
                    .map(|&v| {
                        let d = n.ders2(s, v);
                        (d[1], d[3])
                    })
                    .collect()
            };
            let dv = |v: f64, right: bool| {
                let h = SIDE_STEP * (v1 - v0).max(tol::DEGENERATE);
                let s = if right { v + h } else { v - h };
                along(u0, u1)
                    .iter()
                    .map(|&u| {
                        let d = n.ders2(u, s);
                        (d[2], d[5])
                    })
                    .collect()
            };
            (
                c1_knots(n.du, &n.ku, a0, a1, &du),
                c1_knots(n.dv, &n.kv, b0, b1, &dv),
            )
        }
        Surface::Extrusion {
            c: Curve::Nurbs(n), ..
        } => (
            c1_knots(n.degree, &n.knots, a0, a1, &|t, r| side_ders(n, t, r)),
            Vec::new(),
        ),
        Surface::Revolution {
            m: Curve::Nurbs(n), ..
        } => (
            Vec::new(),
            c1_knots(n.degree, &n.knots, b0, b1, &|t, r| side_ders(n, t, r)),
        ),
        _ => (Vec::new(), Vec::new()),
    }
}

/// Cuts edges and faces where the second derivative of their B-spline breaks (a surface's own,
/// or the curve's an extrusion or a surface of revolution is made of), and restricts each
/// face's surface to the stretch between breaks it lies in, so that over each face and past
/// it the normal's turning is continuous in the surface's parameters: what a sweep's contact
/// with a face is followed by. A break nearer than `least` to the last cut, or to the edge's
/// or the face's end, is not cut at: the knots of a blend that runs out to a point crowd
/// there, a dozen in a hundredth of a micron, and each cut would leave a face that narrow.
/// Returns each result face's face of `b`.
pub fn split_curvature(b: &mut Body, least: f64) -> Result<Vec<usize>> {
    split_edges_at(b, &|n, a, z| {
        let breaks = c1_knots(n.degree, &n.knots, a, z, &|t, r| side_ders(n, t, r));
        spaced(
            &breaks,
            a,
            z,
            &|s, t| (n.point(t) - n.point(s)).norm(),
            least,
        )
    });
    let from = each_face(b, |b, fi| {
        let Some(at) = face_uv_box(b, fi) else {
            return Ok(vec![fi]);
        };
        let surf = b.faces[fi].surf.clone();
        let (us, vs) = curvature_breaks(&surf, at, at);
        let ((u0, u1), (v0, v1)) = at;
        // (Two lines of one parameter are as far apart as at the farthest of three places.)
        let along = |lo: f64, hi: f64| [0.25, 0.5, 0.75].map(|w| lo + (hi - lo) * w);
        let widest = |d: [f64; 3]| d.into_iter().fold(0.0, f64::max);
        let us = spaced(
            &us,
            u0,
            u1,
            &|s, t| widest(along(v0, v1).map(|v| (surf.eval(t, v) - surf.eval(s, v)).norm())),
            least,
        );
        let vs = spaced(
            &vs,
            v0,
            v1,
            &|s, t| widest(along(u0, u1).map(|u| (surf.eval(u, t) - surf.eval(u, s)).norm())),
            least,
        );
        split_both(b, fi, &us, &vs)
    })?;
    for fi in 0..b.faces.len() {
        let Some(at) = face_uv_box(b, fi) else {
            continue;
        };
        let surf = b.faces[fi].surf.clone();
        let whole = match &surf {
            Surface::Nurbs(n) => n.range(),
            Surface::Extrusion {
                c: Curve::Nurbs(n), ..
            } => (n.range(), at.1),
            Surface::Revolution {
                m: Curve::Nurbs(n), ..
            } => (at.0, n.range()),
            _ => continue,
        };
        let (us, vs) = curvature_breaks(&surf, whole, at);
        // The stretch between breaks that holds the face's (a, z): none for a face a break
        // still crosses, or with no break beside it.
        let stretch = |breaks: &[f64], (lo, hi): (f64, f64), (a, z): (f64, f64)| {
            let eps = tol::REL_POINT * (hi - lo);
            let from = breaks
                .iter()
                .copied()
                .filter(|&k| k <= a + eps)
                .fold(lo, f64::max);
            let to = breaks
                .iter()
                .copied()
                .filter(|&k| k >= z - eps)
                .fold(hi, f64::min);
            let crossed = breaks.iter().any(|&k| k > a + eps && k < z - eps);
            (!crossed && (from > lo || to < hi)).then_some((from, to))
        };
        let (su, sv) = (stretch(&us, whole.0, at.0), stretch(&vs, whole.1, at.1));
        if su.is_none() && sv.is_none() {
            continue;
        }
        let (su, sv) = (su.unwrap_or(whole.0), sv.unwrap_or(whole.1));
        b.faces[fi].surf = match surf {
            Surface::Nurbs(n) => Surface::Nurbs(std::sync::Arc::new(n.restricted(su, sv))),
            Surface::Extrusion {
                c: Curve::Nurbs(n),
                d,
            } => Surface::Extrusion {
                c: Curve::Nurbs(std::sync::Arc::new(n.restricted(su.0, su.1))),
                d,
            },
            Surface::Revolution {
                f,
                m: Curve::Nurbs(n),
            } => Surface::Revolution {
                f,
                m: Curve::Nurbs(std::sync::Arc::new(n.restricted(sv.0, sv.1))),
            },
            other => other,
        };
    }
    Ok(from)
}

/// The `values` inside (a, z), in order, less each one nearer than `least` (by `apart`) to the
/// one kept before it, to `a` or to `z`.
fn spaced(values: &[f64], a: f64, z: f64, apart: &dyn Fn(f64, f64) -> f64, least: f64) -> Vec<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mut kept: Vec<f64> = Vec::new();
    for x in sorted {
        let last = kept.last().copied().unwrap_or(a);
        if apart(last, x) >= least && apart(x, z) >= least {
            kept.push(x);
        }
    }
    kept
}

/// Reparametrises the B-spline curves of edges, and the surfaces made of B-splines, that run
/// much faster or slower than a millimetre a unit of their parameters, with the p-curves on
/// them: what is kept in parameters (a boundary's band, a step) then means on them what it
/// does on a plane, whatever range the splines came with (a glyph's outline runs a metre a
/// unit, and a face of it 10 µm wide is 1e-5 across).
pub fn unit_speed(b: &mut Body) {
    use std::sync::Arc;
    // A curve by (s − s0) k in place of its parameter s: a line or a B-spline only.
    let respeed = |c: &Curve, s0: f64, k: f64| -> Option<Curve> {
        match c {
            Curve::Line { o, d } => Some(Curve::Line {
                o: o + d * s0,
                d: d / k,
            }),
            Curve::Nurbs(n) => Some(Curve::Nurbs(Arc::new(NurbsCurve {
                degree: n.degree,
                knots: n.knots.iter().map(|x| (x - s0) * k).collect(),
                cps: n.cps.clone(),
            }))),
            _ => None,
        }
    };
    let near_one = |k: f64| (0.5..=2.0).contains(&k);
    let mut uses: Vec<Vec<(usize, usize, usize)>> = vec![Vec::new(); b.edges.len()];
    for (fi, f) in b.faces.iter().enumerate() {
        for (li, l) in f.loops.iter().enumerate() {
            for (ci, c) in l.iter().enumerate() {
                uses[c.edge].push((fi, li, ci));
            }
        }
    }
    for ei in 0..b.edges.len() {
        let (s0, k) = {
            let e = &b.edges[ei];
            let Curve::Nurbs(n) = &e.curve else { continue };
            if e.degenerate || e.t[1] <= e.t[0] {
                continue;
            }
            let at = |i: usize| n.point(e.t[0] + (e.t[1] - e.t[0]) * i as f64 / 16.0);
            let length: f64 = (0..16).map(|i| (at(i + 1) - at(i)).norm()).sum();
            let k = length / (e.t[1] - e.t[0]);
            if !(k.is_finite() && k > 0.0) || near_one(k) {
                continue;
            }
            (e.t[0], k)
        };
        // (Its p-curves go by its parameter: all of them with it, or it is left.)
        let pcs: Option<Vec<Curve>> = uses[ei]
            .iter()
            .map(|&(f, l, c)| respeed(&b.faces[f].loops[l][c].pc, s0, k))
            .collect();
        let (Some(pcs), Some(curve)) = (pcs, respeed(&b.edges[ei].curve, s0, k)) else {
            continue;
        };
        for (&(f, l, c), pc) in uses[ei].iter().zip(pcs) {
            b.faces[f].loops[l][c].pc = pc;
        }
        let e = &mut b.edges[ei];
        e.curve = curve;
        e.t = [0.0, (e.t[1] - s0) * k];
    }
    for fi in 0..b.faces.len() {
        let Some(((u0, u1), (v0, v1))) = face_uv_box(b, fi) else {
            continue;
        };
        let surf = b.faces[fi].surf.clone();
        // The mean speeds along u and along v over the face's box.
        let speeds = || {
            let (mut su, mut sv) = (0.0, 0.0);
            for i in 0..3 {
                for j in 0..3 {
                    let d = surf.d1(
                        u0 + (u1 - u0) * (0.25 + 0.25 * i as f64),
                        v0 + (v1 - v0) * (0.25 + 0.25 * j as f64),
                    );
                    su += d.1.norm() / 9.0;
                    sv += d.2.norm() / 9.0;
                }
            }
            (su, sv)
        };
        let (ku, kv) = match &surf {
            Surface::Nurbs(_) => speeds(),
            Surface::Extrusion {
                c: Curve::Nurbs(_), ..
            } => (speeds().0, 1.0),
            Surface::Revolution {
                m: Curve::Nurbs(_), ..
            } => (1.0, speeds().1),
            _ => continue,
        };
        if !(ku.is_finite() && kv.is_finite() && ku > 0.0 && kv > 0.0) {
            continue;
        }
        // (A parameter near enough a millimetre a unit is left as it is, to the bit.)
        let (u0, ku) = if near_one(ku) { (0.0, 1.0) } else { (u0, ku) };
        let (v0, kv) = if near_one(kv) { (0.0, 1.0) } else { (v0, kv) };
        if ku == 1.0 && kv == 1.0 {
            continue;
        }
        let moved = |c: &Curve| -> Option<Curve> {
            match c {
                Curve::Line { o, d } => Some(Curve::Line {
                    o: P3::new((o.x - u0) * ku, (o.y - v0) * kv, o.z),
                    d: V3::new(d.x * ku, d.y * kv, d.z),
                }),
                Curve::Nurbs(n) => Some(Curve::Nurbs(Arc::new(NurbsCurve {
                    degree: n.degree,
                    knots: n.knots.clone(),
                    cps: n
                        .cps
                        .iter()
                        .map(|h| H::new((h.x - u0 * h.w) * ku, (h.y - v0 * h.w) * kv, h.z, h.w))
                        .collect(),
                }))),
                _ => None,
            }
        };
        let knots =
            |ks: &[f64], x0: f64, k: f64| ks.iter().map(|x| (x - x0) * k).collect::<Vec<f64>>();
        let new = match &surf {
            Surface::Nurbs(n) => Some(Surface::Nurbs(Arc::new(super::nurbs::NurbsSurface {
                screw: None,
                du: n.du,
                dv: n.dv,
                ku: knots(&n.ku, u0, ku),
                kv: knots(&n.kv, v0, kv),
                cps: n.cps.clone(),
            }))),
            Surface::Extrusion { c, d } => {
                respeed(c, u0, ku).map(|c| Surface::Extrusion { c, d: *d })
            }
            Surface::Revolution { f, m } => {
                respeed(m, v0, kv).map(|m| Surface::Revolution { f: *f, m })
            }
            _ => None,
        };
        let pcs: Option<Vec<Vec<Curve>>> = b.faces[fi]
            .loops
            .iter()
            .map(|l| l.iter().map(|c| moved(&c.pc)).collect())
            .collect();
        let (Some(new), Some(pcs)) = (new, pcs) else {
            continue;
        };
        b.faces[fi].surf = new;
        for (l, of) in b.faces[fi].loops.iter_mut().zip(pcs) {
            for (c, pc) in l.iter_mut().zip(of) {
                c.pc = pc;
            }
        }
    }
}

/// Cuts edges and faces at every knot of their B-splines (curves and surfaces of one span each:
/// Bézier pieces), restricting each curve and surface to its piece. Returns each result face's
/// face of `b`.
pub fn split_knots(b: &mut Body) -> Result<Vec<usize>> {
    split_edges_at(b, &|n, a, z| distinct_knots(&n.knots, a, z));
    let from = each_face(b, |b, fi| {
        let Surface::Nurbs(n) = b.faces[fi].surf.clone() else {
            return Ok(vec![fi]);
        };
        let Some(((u0, u1), (v0, v1))) = face_uv_box(b, fi) else {
            return Ok(vec![fi]);
        };
        split_both(
            b,
            fi,
            &distinct_knots(&n.ku, u0, u1),
            &distinct_knots(&n.kv, v0, v1),
        )
    })?;
    // Each face's surface restricted to the span it lies in.
    for fi in 0..b.faces.len() {
        let Surface::Nurbs(n) = &b.faces[fi].surf else {
            continue;
        };
        let Some(((u0, u1), (v0, v1))) = face_uv_box(b, fi) else {
            continue;
        };
        let span = |knots: &[f64], a: f64, z: f64| {
            let m = 0.5 * (a + z);
            let lo = knots
                .iter()
                .copied()
                .filter(|&k| k <= m)
                .fold(f64::NEG_INFINITY, f64::max);
            let hi = knots
                .iter()
                .copied()
                .filter(|&k| k > m)
                .fold(f64::INFINITY, f64::min);
            (lo, hi)
        };
        let (su, sv) = (span(&n.ku, u0, u1), span(&n.kv, v0, v1));
        if !(su.0.is_finite() && su.1.is_finite() && sv.0.is_finite() && sv.1.is_finite()) {
            continue;
        }
        if let Some(r) = restrict_surface(n, su, sv) {
            b.faces[fi].surf = Surface::Nurbs(std::sync::Arc::new(r));
        }
    }
    Ok(from)
}

/// A B-spline surface restricted to the parameter box u × v (the same parametrization).
pub fn restrict_surface(
    n: &super::nurbs::NurbsSurface,
    u: (f64, f64),
    v: (f64, f64),
) -> Option<super::nurbs::NurbsSurface> {
    let rows: Vec<NurbsCurve> = n
        .cps
        .iter()
        .map(|r| {
            NurbsCurve {
                degree: n.dv,
                knots: n.kv.clone(),
                cps: r.clone(),
            }
            .restricted(v.0, v.1)
        })
        .collect();
    let kv = rows.first()?.knots.clone();
    let nv = rows[0].cps.len();
    let cols: Vec<NurbsCurve> = (0..nv)
        .map(|j| {
            NurbsCurve {
                degree: n.du,
                knots: n.ku.clone(),
                cps: rows.iter().map(|r| r.cps[j]).collect(),
            }
            .restricted(u.0, u.1)
        })
        .collect();
    let ku = cols.first()?.knots.clone();
    let nu = cols[0].cps.len();
    let cps: Vec<Vec<H>> = (0..nu)
        .map(|i| cols.iter().map(|c| c.cps[i]).collect())
        .collect();
    super::nurbs::NurbsSurface::new(n.du, n.dv, ku, kv, cps).ok()
}

/// Splits face `fi` along u at `us`, then each piece along v at `vs`.
fn split_both(b: &mut Body, fi: usize, us: &[f64], vs: &[f64]) -> Result<Vec<usize>> {
    let pieces = if us.is_empty() {
        vec![fi]
    } else {
        split_face_iso(b, fi, Dir::U, us)?
    };
    if vs.is_empty() {
        return Ok(pieces);
    }
    let mut out = Vec::new();
    for g in pieces {
        out.extend(split_face_iso(b, g, Dir::V, vs)?);
    }
    Ok(out)
}

/// Splits each edge with a B-spline curve at the parameters `at` gives inside its range, then
/// restricts every B-spline edge curve to its edge.
fn split_edges_at(b: &mut Body, at: &dyn Fn(&NurbsCurve, f64, f64) -> Vec<f64>) {
    let n0 = b.edges.len();
    for ei in 0..n0 {
        let e = &b.edges[ei];
        let Curve::Nurbs(n) = &e.curve else { continue };
        if e.degenerate {
            continue;
        }
        let mut ts = at(n, e.t[0], e.t[1]);
        ts.sort_by(|x, y| y.total_cmp(x));
        for t in ts {
            super::unify::split_edge(b, ei, t);
        }
    }
    for e in &mut b.edges {
        if let Curve::Nurbs(n) = &e.curve
            && !e.degenerate
        {
            let (lo, hi) = n.range();
            if e.t[0] > lo + tol::REL_FINE * (hi - lo) || e.t[1] < hi - tol::REL_FINE * (hi - lo) {
                e.curve = Curve::Nurbs(std::sync::Arc::new(n.restricted(e.t[0], e.t[1])));
            }
        }
    }
}

/// Runs `split` on every face of `b` (the faces it adds are not visited again); returns, for
/// each face of the result, the face of `b` it came from.
fn each_face(
    b: &mut Body,
    mut split: impl FnMut(&mut Body, usize) -> Result<Vec<usize>>,
) -> Result<Vec<usize>> {
    let n = b.faces.len();
    let mut from: Vec<usize> = (0..n).collect();
    for fi in 0..n {
        let pieces = split(b, fi)?;
        from.resize(b.faces.len(), 0);
        for g in pieces {
            from[g] = fi;
        }
    }
    Ok(from)
}

/// Whether an edge's curve (over the edge) or a face's surface has a C0 break: what
/// [`split_continuity`] removes. Counts (curves, surfaces).
pub fn count_c0(b: &Body) -> (usize, usize) {
    let curves = b
        .edges
        .iter()
        .filter(|e| !e.degenerate)
        .filter(|e| match &e.curve {
            Curve::Nurbs(n) => !c0_knots(n.degree, &n.knots, e.t[0], e.t[1], &|t, r| {
                side_tangent(n, t, r)
            })
            .is_empty(),
            _ => false,
        })
        .count();
    let surfaces = b
        .faces
        .iter()
        .filter(|f| match &f.surf {
            Surface::Nurbs(n) => {
                let ((u0, u1), (v0, v1)) = n.range();
                let mid = (0.5 * (u0 + u1), 0.5 * (v0 + v1));
                !c0_knots(n.du, &n.ku, u0, u1, &|u, r| {
                    n.ders1(u + if r { tol::REL } else { -tol::REL } * (u1 - u0), mid.1)
                        .1
                })
                .is_empty()
                    || !c0_knots(n.dv, &n.kv, v0, v1, &|v, r| {
                        n.ders1(mid.0, v + if r { tol::REL } else { -tol::REL } * (v1 - v0))
                            .2
                    })
                    .is_empty()
            }
            _ => false,
        })
        .count();
    (curves, surfaces)
}

/// The B-spline surfaces of more than one span (OCCT's statshape `BSplineSurface`, which a
/// Bézier patch isn't).
pub fn count_bspline_surfaces(b: &Body) -> usize {
    b.faces
        .iter()
        .filter(|f| match &f.surf {
            Surface::Nurbs(n) => {
                let ((u0, u1), (v0, v1)) = n.range();
                !distinct_knots(&n.ku, u0, u1).is_empty()
                    || !distinct_knots(&n.kv, v0, v1).is_empty()
            }
            _ => false,
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::spaced;

    #[test]
    fn breaks_crowded_at_an_end_are_not_cut_at() {
        // A blend's knots as they run out to a point at 10, and two well inside.
        let breaks = [9.97, 4.0, 9.99, 9.98, 4.01];
        let apart = |s: f64, t: f64| (t - s).abs();
        assert_eq!(spaced(&breaks, 0.0, 10.0, &apart, 0.1), vec![4.0]);
        assert_eq!(
            spaced(&breaks, 0.0, 10.0, &apart, 0.005),
            vec![4.0, 4.01, 9.97, 9.98, 9.99]
        );
        assert!(spaced(&[0.01], 0.0, 10.0, &apart, 0.1).is_empty());
    }
}
