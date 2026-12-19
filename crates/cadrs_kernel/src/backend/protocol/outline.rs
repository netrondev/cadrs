//! Profiles as the protocol writes them: loops of lines, circular arcs, conic arcs and whole
//! periodic splines, in the coordinates of a frame.

use std::f64::consts::{FRAC_PI_2, TAU};

use nalgebra::Complex;
use serde_json::{Value, json};

use crate::native::curve::Curve;
use crate::native::math::{Affine, P2, P3, V2, V3};
use crate::native::nurbs::{NurbsCurve, dehom};
use crate::native::profile::{self, Loop2, Piece, Region2};
use crate::native::tol;
use crate::{KernelError, Plane, Result};

/// A frame a profile is drawn in: the profile's coordinates run along `x` and `y` from `o`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Axes {
    pub o: P3,
    pub x: V3,
    pub y: V3,
}

impl Axes {
    pub fn z(&self) -> V3 {
        self.x.cross(&self.y)
    }

    /// The frame as a request writes it.
    pub fn json(&self) -> Value {
        json!({
            "origin": at(&self.o),
            "x": along(&self.x),
            "y": along(&self.y),
            "z": along(&self.z()),
        })
    }

    /// The map from a sketch plane's coordinates to this frame's (a plane parallel to it).
    fn of(&self, plane: &Plane) -> Affine {
        let to = |v: &V3| V3::new(v.dot(&self.x), v.dot(&self.y), 0.0);
        let columns = [
            to(&plane.x_dir),
            to(&plane.y_dir()),
            // (Out of the plane: nothing is drawn there.)
            V3::z(),
        ];
        Affine {
            m: nalgebra::Matrix3::from_columns(&columns),
            t: to(&(plane.origin - self.o)),
        }
    }

    /// A point in this frame's coordinates (with z).
    /// Where the place `q` of a profile drawn in the frame is.
    pub fn place(&self, q: &P2) -> P3 {
        self.o + self.x * q.x + self.y * q.y
    }

    pub fn local(&self, p: &P3) -> V3 {
        let d = p - self.o;
        V3::new(d.dot(&self.x), d.dot(&self.y), d.dot(&self.z()))
    }
}

pub(super) fn at(p: &P3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

pub(super) fn along(v: &V3) -> [f64; 3] {
    [v.x, v.y, v.z]
}

/// A sketch region drawn in `axes`: its outer loop counter-clockwise there, its holes clockwise.
pub(super) fn drawn(region: &Region2, plane: &Plane, axes: &Axes) -> Region2 {
    let m = axes.of(plane);
    let mirrored = m.det() < 0.0;
    let place = |l: &Loop2| -> Loop2 {
        let l: Loop2 = l
            .iter()
            .map(|p| Piece {
                c: p.c.transformed(&m),
                ..p.clone()
            })
            .collect();
        if mirrored {
            profile::reverse_loop(&l)
        } else {
            l
        }
    };
    Region2 {
        outer: place(&region.outer),
        holes: region.holes.iter().map(place).collect(),
        source: region.source,
    }
}

/// A region as the protocol's profile. `axis`: the region lies beside the line x = 0 and may
/// touch it, so a corner within the merge distance of it is put on it.
pub(super) fn profile_json(region: &Region2, axis: bool) -> Result<Value> {
    let loops = std::iter::once(&region.outer).chain(&region.holes);
    Ok(Value::Array(
        loops.map(|l| loop_json(l, axis)).collect::<Result<_>>()?,
    ))
}

fn loop_json(l: &Loop2, axis: bool) -> Result<Value> {
    let n = l.len();
    let is_line = |p: &Piece| matches!(p.c, Curve::Line { .. });
    let is_circle = |p: &Piece| matches!(p.c, Curve::Circle { .. });
    let on_axis = |p: P2| {
        if axis && p.x.abs() < tol::point() {
            P2::new(0.0, p.y)
        } else {
            p
        }
    };
    // The corner after each piece: one point for both, where a sketch leaves a gap of its
    // solver's. A line ends on its neighbour's end, and an arc on any curve's but a line's; two
    // arcs meet halfway.
    let corner = |i: usize| {
        let (p, next) = (&l[i % n], &l[(i + 1) % n]);
        if is_line(next) || (is_circle(next) && !is_line(p) && !is_circle(p)) {
            p.end()
        } else if is_circle(p) && is_circle(next) {
            nalgebra::center(&p.end(), &next.start())
        } else {
            next.start()
        }
    };
    let mut out = Vec::new();
    for (i, p) in l.iter().enumerate() {
        let (a, b) = (corner(i + n - 1), corner(i));
        if is_line(p) {
            let (a, b) = (on_axis(a), on_axis(b));
            out.push(json!({"line": [[a.x, a.y], [b.x, b.y]]}));
        } else {
            curved(p, (n > 1).then_some((a, b)), &mut out)?;
        }
    }
    Ok(Value::Array(out))
}

/// The turn and scale (one complex number) that take the chord from `a` to `b` to the one from
/// `to_a` to `to_b`.
fn chord_map(a: P2, b: P2, to_a: P2, to_b: P2) -> Option<Complex<f64>> {
    let c = |p: P2, q: P2| Complex::new(q.x - p.x, q.y - p.y);
    let by = c(to_a, to_b) / c(a, b);
    by.is_finite().then_some(by)
}

/// `p` as segments; `ends`, the corners it runs between (none: it is the whole of its loop).
fn curved(p: &Piece, ends: Option<(P2, P2)>, out: &mut Vec<Value>) -> Result<()> {
    let sweep = |x: &V3, y: &V3| {
        // Which way the curve's parameter runs in the plane, and the piece along it.
        let ccw = x.x * y.y - x.y * y.x > 0.0;
        (p.t1 - p.t0) * if ccw == p.rev { -1.0 } else { 1.0 }
    };
    match &p.c {
        Curve::Line { .. } => {}
        Curve::Circle { c, x, y, r } => {
            let s = p.start();
            // An arc moved with its ends onto the corners is an arc still.
            let (mut c, mut r, mut start) = (P2::new(c.x, c.y), *r, (s - c.xy()).to_owned());
            let moved = ends.and_then(|(a, b)| Some((a, chord_map(s, p.end(), a, b)?)));
            if let Some((a, by)) = moved {
                let turned = |v: V2| {
                    let v = by * Complex::new(v.x, v.y);
                    V2::new(v.re, v.im)
                };
                c = a - turned(start);
                r *= by.norm();
                start = turned(start);
            }
            out.push(json!({"arc": {
                "center": [c.x, c.y],
                "radius": r,
                "start": start.y.atan2(start.x),
                "sweep": sweep(x, y).clamp(-TAU, TAU),
            }}));
        }
        Curve::Ellipse { .. } => {
            // Quarters: each the conic whose corner is where its ends' tangents cross. The arc
            // is an affine image of a circle's, so its weight is the cosine of half its turn.
            let parts = ((p.t1 - p.t0) / FRAC_PI_2).ceil().max(1.0);
            for k in 0..parts as usize {
                let (s0, s1) = (k as f64 / parts, (k as f64 + 1.0) / parts);
                let half = 0.5 * (p.t1 - p.t0) * (s1 - s0);
                // At the arc's middle m: its corner is c + (m − c) / cos(half).
                let Curve::Ellipse { c, .. } = &p.c else {
                    continue;
                };
                let c = P2::new(c.x, c.y);
                let corner = c + (p.at(0.5 * (s0 + s1)) - c) / half.cos();
                out.push(conic(p.at(s0), corner, p.at(s1), half.cos()));
            }
        }
        Curve::Nurbs(n) => {
            let n = if (p.t0, p.t1) == n.range() {
                n.as_ref().clone()
            } else {
                n.piece(p.t0, p.t1)
            };
            let n = if p.rev { n.reversed() } else { n };
            spline(&n, ends.is_none(), out)?;
        }
    }
    Ok(())
}

fn conic(a: P2, apex: P2, b: P2, w: f64) -> Value {
    json!({"conic": {"a": [a.x, a.y], "apex": [apex.x, apex.y], "b": [b.x, b.y], "w": w}})
}

fn spline(n: &NurbsCurve, whole: bool, out: &mut Vec<Value>) -> Result<()> {
    let flat = |p: P3| P2::new(p.x, p.y);
    match n.degree {
        // Its spans are straight.
        1 => {
            for (_, _, q) in n.bezier_segments() {
                let (a, b) = (dehom(&q[0]), dehom(&q[1]));
                out.push(json!({"line": [[a.x, a.y], [b.x, b.y]]}));
            }
            Ok(())
        }
        // Its spans are conics: the middle weight over the ends' geometric mean.
        2 => {
            for (_, _, q) in n.bezier_segments() {
                let w = q[1].w / (q[0].w * q[2].w).sqrt();
                let [a, m, b] = [0, 1, 2].map(|i| flat(dehom(&q[i])));
                out.push(conic(a, m, b, w));
            }
            Ok(())
        }
        _ if whole && !n.is_rational() => {
            out.push(periodic(&n.clamped()));
            Ok(())
        }
        _ => Err(KernelError::Unsupported(
            "a profile with an open or rational spline of degree 3 or more",
        )),
    }
}

/// A clamped closed spline as a periodic one: the same curve, its ends' knot of multiplicity `p`
/// in the period, where the periodic basis takes the value of its one pole there. The period
/// starts at a simple knot, so that however a kernel counts the knots at its seam, they count the
/// same at both ends.
fn periodic(n: &NurbsCurve) -> Value {
    let p = n.degree;
    let simple = |n: &NurbsCurve| {
        (p + 1..n.knots.len() - p - 1)
            .find(|&i| n.knots[i - 1] < n.knots[i] && n.knots[i] < n.knots[i + 1])
    };
    let mut n = n.clone();
    let start = match simple(&n) {
        Some(i) => i,
        None => {
            // (A knot more, in the middle of the first span: the same curve.)
            n = n.insert_knot(0.5 * (n.knots[p] + n.knots[p + 1]));
            p + 1
        }
    };
    let (a, b) = n.range();
    let poles: Vec<P3> = n.cps.iter().map(dehom).collect();
    // (The last pole is the first. One knot of each of the clamped ends' p + 1 goes, and one
    // end's p: the period's knots are those after the start, one for each pole.)
    let m = poles.len() - 1;
    let knot = |i: usize| n.knots[p + 1 + i % m] + (i / m) as f64 * (b - a);
    // The new first pole's span opens p knots before the start.
    let first = start - (p + 1);
    let knots: Vec<f64> = (0..m + 2 * p + 1)
        .map(|i| {
            // (Counted from a period before, to stay above zero.)
            knot(first + m + i - p) - (b - a)
        })
        .collect();
    let ctrl: Vec<[f64; 2]> = (0..m + p)
        .map(|i| {
            let q = poles[(first + 1 + i) % m];
            [q.x, q.y]
        })
        .collect();
    json!({"spline": {"degree": p, "knots": knots, "ctrl": ctrl}})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::nurbs::H;

    fn floats(v: &Value) -> Vec<f64> {
        let all = v.as_array().into_iter().flatten();
        all.map(|x| x.as_f64().unwrap()).collect()
    }

    /// A closed cubic over clamped `knots`, its poles on an oval.
    fn closed(knots: Vec<f64>) -> NurbsCurve {
        let m = knots.len() - 5;
        let pole = |i: usize| {
            let a = TAU * (i % m) as f64 / m as f64;
            H::new(7.0 * a.cos(), 4.0 * a.sin() + a, 0.0, 1.0)
        };
        NurbsCurve::new(3, knots, (0..=m).map(pole).collect()).unwrap()
    }

    /// A clamped spline that closes is the same curve written as a periodic one, whichever of its
    /// knots are simple; and the period opens and closes on a simple knot.
    #[test]
    fn a_periodic_spline_is_the_clamped_one() {
        for inner in [
            vec![1.0, 2.0, 3.5],
            vec![1.0, 1.0, 2.0],
            vec![2.0; 3],
            vec![],
        ] {
            let mut knots = vec![0.0; 4];
            knots.extend(&inner);
            knots.extend([5.0; 4]);
            let n = closed(knots);
            let v = &periodic(&n)["spline"];
            let knots = floats(&v["knots"]);
            let ctrl: Vec<_> = v["ctrl"].as_array().unwrap().iter().map(floats).collect();
            assert_eq!(knots.len(), ctrl.len() + 4, "{inner:?}");
            let (from, to) = (knots[3], knots[ctrl.len()]);
            assert_eq!(to - from, 5.0);
            assert!(knots[2] < from && from < knots[4], "{knots:?}");
            let poles = ctrl.iter().map(|c| H::new(c[0], c[1], 0.0, 1.0)).collect();
            let periodic = NurbsCurve::new(3, knots, poles).unwrap().clamped();
            for i in 0..=40 {
                let t = from + 5.0 * i as f64 / 40.0;
                let off = periodic.point(t) - n.point(t.rem_euclid(5.0));
                assert!(off.norm() < tol::point(), "{inner:?} at {t}: {off:?}");
            }
        }
    }

    /// Arcs a sketch leaves a gap between are written with their ends on one another.
    #[test]
    fn arcs_close_on_each_other() {
        let source = crate::native::profile::Src::Curve {
            region: 0,
            curve: 0,
        };
        let arc = |c: P2, r: f64, start: f64, sweep: f64| {
            let c = crate::Curve2::Arc {
                center: c,
                radius: r,
                start_angle: start,
                sweep,
                source: None,
            };
            profile::piece_of(&c, source).unwrap()
        };
        // A lens, its corners at (±3, 0), one arc a micron aside.
        let half = (3.0f64 / 5.0).asin();
        let (up, down) = (FRAC_PI_2 - half, -FRAC_PI_2 - half);
        let gap = tol::point();
        let lens = vec![
            arc(P2::new(0.0, -4.0), 5.0, up, 2.0 * half),
            arc(P2::new(gap, 4.0), 5.0, down, 2.0 * half),
        ];
        let v = loop_json(&lens, false).unwrap();
        let ends: Vec<[P2; 2]> = v
            .as_array()
            .unwrap()
            .iter()
            .map(|s| {
                let a = &s["arc"];
                let (c, r) = (floats(&a["center"]), a["radius"].as_f64().unwrap());
                let (t, w) = (a["start"].as_f64().unwrap(), a["sweep"].as_f64().unwrap());
                [t, t + w].map(|t| P2::new(c[0] + r * t.cos(), c[1] + r * t.sin()))
            })
            .collect();
        assert_eq!(ends.len(), 2);
        for (i, p) in ends.iter().enumerate() {
            assert!((p[1] - ends[1 - i][0]).norm() < tol::REL_FINE, "{ends:?}");
            assert!((p[0] - lens[i].start()).norm() <= gap);
        }
    }

    /// Every point of an ellipse's conics is on the ellipse.
    #[test]
    fn an_ellipse_is_conics() {
        let (c, x, y) = (
            P3::new(1.0, 2.0, 0.0),
            V3::new(0.6, 0.8, 0.0),
            V3::new(-0.8, 0.6, 0.0),
        );
        let (a, b) = (9.0, 2.0);
        let (c2, x2, y2) = (c.xy(), x.xy(), y.xy());
        let curve = Curve::Ellipse { c, x, y, a, b };
        let piece = Piece {
            c: curve,
            t0: 0.3,
            t1: 0.3 + 4.0,
            rev: true,
            src: crate::native::profile::Src::Curve {
                region: 0,
                curve: 0,
            },
            more: Vec::new(),
        };
        let mut out = Vec::new();
        curved(&piece, Some((piece.start(), piece.end())), &mut out).unwrap();
        assert_eq!(out.len(), 3);
        for v in &out {
            let q = ["a", "apex", "b"].map(|k| floats(&v["conic"][k]));
            let w = v["conic"]["w"].as_f64().unwrap();
            for i in 0..=8 {
                let t = i as f64 / 8.0;
                let n = [(1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t) * w, t * t];
                let sum: f64 = n.iter().sum();
                let at = |d: usize| q.iter().zip(n).map(|(q, n)| q[d] * n).sum::<f64>() / sum;
                let p = P2::new(at(0), at(1)) - c2;
                let (u, v) = (p.dot(&x2) / a, p.dot(&y2) / b);
                assert!((u.hypot(v) - 1.0).abs() < tol::REL);
            }
        }
        let start = floats(&out[0]["conic"]["a"]);
        assert!((P2::new(start[0], start[1]) - piece.start()).norm() < tol::REL);
    }
}
