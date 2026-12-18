//! A body made ready to have its faces moved: its B-spline faces and edges continued past their
//! own ends where the move carries a corner out over them. A plane or a quadric goes on for
//! ever, so a moved one meets its moved neighbours wherever they went; a fitted blend stops with
//! its parameters, and the ledge it stands on, moved down, would leave it in the air.

use crate::native::curve::Curve;
use crate::native::math::*;
use crate::native::surface::Surface;
use crate::native::tol;
use crate::native::topo::Body;
use std::borrow::Cow;
use std::sync::Arc;

/// `b` with each B-spline surface and edge curve running on past the corners its faces' moves by
/// `dist` (along their outward normals) carry past its ends: [`tol::SLIDE_REACH`] times as far as
/// the corner goes to first order. What is inside the old ends is as it was, parameters too.
pub(super) fn reaching<'a>(b: &'a Body, dist: &[f64]) -> Cow<'a, Body> {
    let splined = |s: &Surface| matches!(s, Surface::Nurbs(_));
    if !b.faces.iter().any(|f| splined(&f.surf)) {
        return Cow::Borrowed(b);
    }
    let slides = slides(b, dist);
    let mut out = Cow::Borrowed(b);
    for (fi, f) in b.faces.iter().enumerate() {
        let Surface::Nurbs(n) = &f.surf else { continue };
        let closed = crate::native::pcurve::closed_periods(&f.surf);
        let (ru, rv) = n.range();
        let (mut u, mut v) = (Ends::new(ru), Ends::new(rv));
        for c in f.loops.iter().flatten() {
            let e = &b.edges[c.edge];
            if e.degenerate {
                continue;
            }
            for (t, x) in e.t.into_iter().zip(e.v) {
                let at = c.pc.point(t);
                let (_, su, sv) = n.ders1(at.x, at.y);
                let Some((du, dv)) = steps(&su, &sv, &slides[x]) else {
                    continue;
                };
                u.carry(at.x, du);
                v.carry(at.y, dv);
            }
        }
        let (u, v) = (
            if closed[0].is_some() { ru } else { u.reach },
            if closed[1].is_some() { rv } else { v.reach },
        );
        if (u, v) != (ru, rv)
            && let Some(longer) = n.extended(u, v)
        {
            out.to_mut().faces[fi].surf = Surface::Nurbs(Arc::new(longer));
        }
    }
    for (ei, e) in b.edges.iter().enumerate() {
        let Curve::Nurbs(n) = &e.curve else { continue };
        if e.degenerate || e.v[0] == e.v[1] {
            continue;
        }
        let mut ends = Ends::new(n.range());
        for (t, v) in e.t.into_iter().zip(e.v) {
            let (_, d) = n.ders1(t);
            if d.norm() > tol::DEGENERATE {
                ends.carry(t, slides[v].dot(&d) / d.norm_squared());
            }
        }
        if ends.reach != n.range()
            && let Some(longer) = n.extended(ends.reach.0, ends.reach.1)
        {
            out.to_mut().edges[ei].curve = Curve::Nurbs(Arc::new(longer));
        }
    }
    out
}

/// A parameter range and how far past its ends it must run.
struct Ends {
    range: (f64, f64),
    reach: (f64, f64),
}

impl Ends {
    fn new(range: (f64, f64)) -> Self {
        Self {
            range,
            reach: range,
        }
    }

    /// A point at `x` goes `by` along the parameter, maybe out past an end (no farther than the
    /// range is long: a corner that goes farther isn't this one any more).
    fn carry(&mut self, x: f64, by: f64) {
        let (a, b) = self.range;
        let (span, eps) = (b - a, tol::REL * (b - a));
        let to = x + (by * tol::SLIDE_REACH).clamp(-span, span);
        if to > b + eps {
            self.reach.1 = self.reach.1.max(to);
        } else if to < a - eps {
            self.reach.0 = self.reach.0.min(to);
        }
    }
}

/// How far each vertex goes, to first order, as the faces round it move by `dist`: the shortest
/// way that takes it the distance of each along that one's normal. (Faces tangent there count as
/// one, and what they leave open, along their common edge, is no way to go.)
fn slides(b: &Body, dist: &[f64]) -> Vec<V3> {
    let mut rows: Vec<Vec<(V3, f64)>> = vec![Vec::new(); b.verts.len()];
    for (f, &d) in b.faces.iter().zip(dist) {
        let side = if f.sense { 1.0 } else { -1.0 };
        for c in f.loops.iter().flatten() {
            let e = &b.edges[c.edge];
            if e.degenerate || d.is_nan() {
                continue;
            }
            for (t, v) in e.t.into_iter().zip(e.v) {
                let at = c.pc.point(t);
                let n = f.surf.normal(at.x, at.y) * side;
                if let Some(n) = n.try_normalize(tol::DEGENERATE) {
                    rows[v].push((n, d));
                }
            }
        }
    }
    rows.iter()
        .map(|rows| {
            if rows.iter().all(|r| r.1 == 0.0) {
                return V3::zeros();
            }
            let a = nalgebra::DMatrix::from_fn(rows.len(), 3, |i, j| rows[i].0[j]);
            let d = nalgebra::DVector::from_fn(rows.len(), |i, _| rows[i].1);
            let svd = a.svd(true, true);
            let least = tol::ANGULAR_POINT * svd.singular_values.amax();
            svd.solve(&d, least)
                .map_or(V3::zeros(), |x| V3::new(x[0], x[1], x[2]))
        })
        .collect()
}

/// The steps along `su` and `sv` that go `x` as far as their plane lets them. None where they
/// span no plane (a pole).
fn steps(su: &V3, sv: &V3, x: &V3) -> Option<(f64, f64)> {
    let (a, b, c) = (su.norm_squared(), su.dot(sv), sv.norm_squared());
    let det = a * c - b * b;
    if det <= tol::ANGULAR * a * c {
        return None;
    }
    let (p, q) = (su.dot(x), sv.dot(x));
    Some(((c * p - b * q) / det, (a * q - b * p) / det))
}
