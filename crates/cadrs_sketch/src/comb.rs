//! Curvature combs of sketch curves (#856), taken from the curves themselves.
//!
//! A comb is a row of **teeth** spread evenly along a curve's parameter ([`DEFAULT_TEETH`]
//! of them unless asked for another number, [`MIN_TEETH`] to [`MAX_TEETH`]): evenly in the
//! parameter, not in length, so they stand closer where the curve's parameter runs slowly
//! (an ellipse's major ends, a Bézier curve near a short handle). Each tooth
//! stands on the curve, square to it, on the side away from its centre of curvature, as long
//! as the curvature there times a scale (mm of tooth per unit of curvature); the line through
//! the tips (the envelope) shows how smoothly the curvature changes. Tuning a spline until its
//! comb is smooth is what a comb is for.
//!
//! The curvature comes from the curve's own first and second derivatives (a circle's, an
//! arc's, an ellipse's and its offset's, a Bézier curve's, each span of a spline), never from
//! a polyline drawn of it, so it does not change with how finely the curve is drawn: an arc
//! of radius 10 gives 0.1 at every tooth, a line gives none, and a spline (C2 through its
//! points) gives a comb with no step where two spans meet.
//!
//! [`auto_scale`] sets one scale for every comb shown, so the teeth compare across curves:
//! the longest tooth is a fifth of the combs' overall size. [`combs`] leaves out the combs of
//! curves that are straight all along (a Bézier curve with its control points in line), which
//! would only draw over the curve.

use crate::spline::{self, Bez};
use crate::{CurveId, CurveKind, Sketch, Vec2};

/// Teeth per curve unless another number is asked for.
pub const DEFAULT_TEETH: usize = 40;
/// The fewest teeth a comb has (its two ends).
pub const MIN_TEETH: usize = 2;
/// The most teeth a comb has.
pub const MAX_TEETH: usize = 2000;

/// The longest tooth, as a fraction of the combs' overall size (see [`auto_scale`]).
pub const LONGEST_TOOTH: f64 = 0.2;

/// A curvature under which a curve counts as straight (1/mm: a radius of a thousand km).
pub const STRAIGHT: f64 = 1e-9;

/// How close an offset ellipse may come to a cusp (where its offset reaches the ellipse's
/// radius of curvature and its own curvature has no bound) before a tooth there is left out:
/// one tooth a thousand times the ellipse's curvature would shrink every other comb to nothing.
const NEAR_CUSP: f64 = 1e-3;

/// One tooth of a comb.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tooth {
    /// Where it stands on the curve.
    pub at: Vec2,
    /// The curve's unit normal there, to the left of the direction of travel.
    pub normal: Vec2,
    /// The signed curvature (1/mm): positive where the curve turns left, toward
    /// [`Tooth::normal`]. Its centre of curvature is at `at + normal / curvature`.
    pub curvature: f64,
}

impl Tooth {
    /// The tooth's tip for a scale (mm of tooth per unit of curvature): away from the centre
    /// of curvature, whichever way the curve turns.
    pub fn tip(&self, scale: f64) -> Vec2 {
        self.at - self.normal * (self.curvature * scale)
    }
}

/// A curve's comb.
#[derive(Debug, Clone, PartialEq)]
pub struct Comb {
    pub curve: CurveId,
    /// In order along the curve; empty for a line.
    pub teeth: Vec<Tooth>,
    /// The curve closes on itself (a circle, an ellipse, a closed spline): the envelope runs
    /// from the last tooth back to the first.
    pub closed: bool,
}

impl Comb {
    /// The largest curvature along the comb (1/mm, unsigned; 0 for a line).
    pub fn max_curvature(&self) -> f64 {
        self.teeth
            .iter()
            .map(|t| t.curvature.abs())
            .fold(0.0, f64::max)
    }

    /// No tooth is curved (a line, a Bézier curve with its control points in line): the comb
    /// would only draw over the curve.
    pub fn is_straight(&self) -> bool {
        self.max_curvature() <= STRAIGHT
    }

    /// The tips of the teeth for a scale, in order, back to the first for a closed curve.
    pub fn envelope(&self, scale: f64) -> Vec<Vec2> {
        let mut tips: Vec<Vec2> = self.teeth.iter().map(|t| t.tip(scale)).collect();
        if self.closed
            && let Some(first) = tips.first().copied()
        {
            tips.push(first);
        }
        tips
    }
}

/// The comb of a sketch curve with `teeth` teeth (held to [`MIN_TEETH`]..=[`MAX_TEETH`]),
/// evenly spaced along its parameter: an open curve's first and last are at its ends, a closed
/// curve's (a circle, an ellipse, a closed spline, an arc whose ends meet) are spread around it
/// once. `None` for a curve that is not in the sketch; a line's comb has no teeth. A tooth
/// where the curvature has no bound (see [`sample`], and an offset ellipse's cusps) is left out,
/// and the envelope runs straight across the gap.
pub fn curve_comb(s: &Sketch, id: CurveId, teeth: usize) -> Option<Comb> {
    let kind = s.curves.get(id)?.kind;
    let n = teeth.clamp(MIN_TEETH, MAX_TEETH);
    let comb = |teeth, closed| {
        Some(Comb {
            curve: id,
            teeth,
            closed,
        })
    };
    match kind {
        CurveKind::Line { .. } => comb(Vec::new(), false),
        CurveKind::Circle { center, radius } => {
            let c = s.pos(center);
            let eval = |t: f64| {
                let u = Vec2::from_angle(t);
                (c + u * radius, u.perp() * radius, -u * radius)
            };
            comb(
                teeth_of(sample(n, 0.0, std::f64::consts::TAU, true, eval)),
                true,
            )
        }
        CurveKind::Arc { .. } => {
            let g = s.arc_geom(id)?;
            let eval = |t: f64| {
                let u = Vec2::from_angle(t);
                (g.center + u * g.radius, u.perp() * g.radius, -u * g.radius)
            };
            // An arc whose ends meet is a whole turn (`ArcGeom::ccw`): combed as a circle.
            let closed = g.sweep >= std::f64::consts::TAU - 1e-12;
            let (t0, t1) = (g.start_angle, g.start_angle + g.sweep);
            comb(teeth_of(sample(n, t0, t1, closed, eval)), closed)
        }
        CurveKind::Ellipse { .. } | CurveKind::EllipseOffset { .. } => {
            let e = s.ellipse_geom(id)?;
            let (a, b) = (e.a, e.b());
            let eval = |t: f64| {
                let (sn, cs) = t.sin_cos();
                (
                    e.center + a * cs + b * sn,
                    b * cs - a * sn,
                    -(a * cs + b * sn),
                )
            };
            let teeth = sample(n, 0.0, std::f64::consts::TAU, true, eval)
                .into_iter()
                .filter_map(|(t, mut tooth)| {
                    if e.offset != 0.0 {
                        // The offset curve shares the ellipse's centres of curvature: moved `d`
                        // along the tooth's normal, a radius of curvature `1/k` becomes
                        // `1/k − d`. Near a cusp (`1 − d·k` near 0) the tooth is left out.
                        let d = e.offset * e.normal_at(t).dot(tooth.normal);
                        let stretch = 1.0 - d * tooth.curvature;
                        if stretch.abs() < NEAR_CUSP {
                            return None;
                        }
                        tooth.at = e.point_at(t);
                        tooth.curvature /= stretch;
                    }
                    tooth.curvature.is_finite().then_some(tooth)
                })
                .collect();
            comb(teeth, true)
        }
        CurveKind::EllipseArc { .. } => {
            let g = s.ellipse_arc_geom(id)?;
            let (a, b) = (g.e.a, g.e.b());
            let eval = |t: f64| {
                let (sn, cs) = t.sin_cos();
                (
                    g.e.center + a * cs + b * sn,
                    b * cs - a * sn,
                    -(a * cs + b * sn),
                )
            };
            comb(
                teeth_of(sample(n, g.t0, g.t0 + g.sweep, false, eval)),
                false,
            )
        }
        CurveKind::Bezier { .. } => {
            let g = s.bezier_geom(id)?;
            let eval = |t: f64| (g.point_at(t), g.tangent_at(t), g.second_at(t));
            comb(teeth_of(sample(n, 0.0, 1.0, false, eval)), false)
        }
        CurveKind::Spline { .. } => {
            let data = s.splines.get(id)?;
            let pts: Vec<Vec2> = data.points.iter().map(|p| s.pos(*p)).collect();
            let spans = spline::spans(&pts, data.periodic, data.start_tangent, data.end_tangent);
            if spans.is_empty() {
                return comb(Vec::new(), data.periodic);
            }
            let h = spline::knots(&pts, data.periodic);
            let eval = |u: f64| spline_eval(&spans, &h, u);
            comb(
                teeth_of(sample(n, 0.0, 1.0, data.periodic, eval)),
                data.periodic,
            )
        }
    }
}

/// A spline's point and derivatives at `u` in its whole parameter (`0..=1`, the spans taking
/// their [`spline::knots`] lengths of it). The derivatives are a span's own: scaled from the
/// whole parameter's, which leaves the curvature as it is.
fn spline_eval(spans: &[Bez], h: &[f64], u: f64) -> (Vec2, Vec2, Vec2) {
    let mut start = 0.0;
    for (i, (b, len)) in spans.iter().zip(h).enumerate() {
        if u <= start + len || i + 1 == spans.len() {
            let t = ((u - start) / len.max(1e-300)).clamp(0.0, 1.0);
            return (
                spline::bez_point(b, t),
                spline::bez_deriv(b, t),
                spline::bez_second(b, t),
            );
        }
        start += len;
    }
    unreachable!("a spline has a span")
}

/// `n` teeth of the curve `eval` (its point, first and second derivatives at a parameter)
/// over `t0..=t1`, each with its parameter: at both ends for an open curve, around it once for
/// a closed one. A tooth where the curve has no tangent (a Bézier curve whose handle sits on
/// its end, where the curvature grows without bound) is left out.
fn sample(
    n: usize,
    t0: f64,
    t1: f64,
    closed: bool,
    eval: impl Fn(f64) -> (Vec2, Vec2, Vec2),
) -> Vec<(f64, Tooth)> {
    let gaps = if closed { n } else { n - 1 };
    let step = (t1 - t0) / gaps as f64;
    (0..n)
        .filter_map(|i| {
            let t = t0 + step * i as f64;
            let (at, d1, d2) = eval(t);
            let l = d1.length();
            if l <= 1e-9 * d2.length().max(1.0) {
                return None;
            }
            let curvature = d1.cross(d2) / (l * l * l);
            curvature.is_finite().then(|| {
                let normal = (d1 / l).perp();
                (
                    t,
                    Tooth {
                        at,
                        normal,
                        curvature,
                    },
                )
            })
        })
        .collect()
}

/// The teeth of [`sample`], without their parameters.
fn teeth_of(sampled: Vec<(f64, Tooth)>) -> Vec<Tooth> {
    sampled.into_iter().map(|(_, t)| t).collect()
}

/// The curves a sketch's combs are drawn on: the `selected` ones that are not lines (in the
/// order given, construction geometry too), or, when none of the selection is (nothing
/// selected, or only points and lines, say a line picked to dimension it), every circle, arc,
/// ellipse, offset ellipse, elliptical arc, Bézier curve and spline that is not construction
/// geometry. A line has no comb.
pub fn combed_curves(s: &Sketch, selected: &[CurveId]) -> Vec<CurveId> {
    let curved = |id: &CurveId| {
        s.curves
            .get(*id)
            .is_some_and(|c| !matches!(c.kind, CurveKind::Line { .. }))
    };
    let picked: Vec<CurveId> = selected.iter().copied().filter(curved).collect();
    if !picked.is_empty() {
        return picked;
    }
    s.curves
        .iter()
        .filter(|(id, c)| !c.construction && curved(id))
        .map(|(id, _)| id)
        .collect()
}

/// The combs of `curves` with `teeth` teeth each, less those that are straight all along
/// ([`Comb::is_straight`]).
pub fn combs(s: &Sketch, curves: &[CurveId], teeth: usize) -> Vec<Comb> {
    curves
        .iter()
        .filter_map(|c| curve_comb(s, *c, teeth))
        .filter(|c| !c.is_straight())
        .collect()
}

/// One scale (mm of tooth per unit of curvature) for all of `combs`, so their teeth compare:
/// the longest tooth is [`LONGEST_TOOTH`] of the combs' overall size (the diagonal of the box
/// around the points they stand on). `None` when nothing is curved, or the combs have no size.
pub fn auto_scale(combs: &[Comb]) -> Option<f64> {
    let max = combs.iter().map(Comb::max_curvature).fold(0.0, f64::max);
    let mut points = combs.iter().flat_map(|c| &c.teeth).map(|t| t.at);
    let first = points.next()?;
    let (lo, hi) = points.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)));
    let size = lo.distance(hi);
    (max > STRAIGHT && size > 1e-9).then(|| LONGEST_TOOTH * size / max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    fn arc(s: &mut Sketch, c: Vec2, r: f64, a0: f64, a1: f64) -> CurveId {
        let center = s.add_point(c);
        let start = s.add_point(c + Vec2::from_angle(a0) * r);
        let end = s.add_point(c + Vec2::from_angle(a1) * r);
        s.curves.insert(crate::Curve {
            kind: CurveKind::Arc { center, start, end },
            construction: false,
        })
    }

    #[test]
    fn an_arc_of_radius_10_is_a_tenth_at_every_tooth_whatever_the_density() {
        let mut s = Sketch::new();
        let id = arc(&mut s, Vec2::new(3.0, -2.0), 10.0, 0.3, 2.4);
        for n in [2, 7, 40, 2000] {
            let comb = curve_comb(&s, id, n).unwrap();
            assert_eq!(comb.teeth.len(), n);
            assert!(!comb.closed);
            for t in &comb.teeth {
                assert!(close(t.curvature, 0.1, 1e-12), "{}", t.curvature);
                assert!(close(t.at.distance(Vec2::new(3.0, -2.0)), 10.0, 1e-9));
                // The tip stands outside the arc, away from its centre.
                assert!(close(
                    t.tip(50.0).distance(Vec2::new(3.0, -2.0)),
                    15.0,
                    1e-9
                ));
            }
            // The first and last teeth are at the arc's ends.
            let g = s.arc_geom(id).unwrap();
            assert!(comb.teeth[0].at.distance(g.start()) < 1e-9);
            assert!(comb.teeth[n - 1].at.distance(g.end()) < 1e-9);
        }
    }

    #[test]
    fn the_density_is_held_to_its_range() {
        let mut s = Sketch::new();
        let id = arc(&mut s, Vec2::ZERO, 5.0, 0.0, 1.0);
        assert_eq!(curve_comb(&s, id, 0).unwrap().teeth.len(), MIN_TEETH);
        assert_eq!(curve_comb(&s, id, 1).unwrap().teeth.len(), MIN_TEETH);
        assert_eq!(curve_comb(&s, id, 9999).unwrap().teeth.len(), MAX_TEETH);
    }

    #[test]
    fn a_circle_is_combed_once_around() {
        let mut s = Sketch::new();
        let center = s.add_point(Vec2::new(1.0, 1.0));
        let id = s.curves.insert(crate::Curve {
            kind: CurveKind::Circle {
                center,
                radius: 4.0,
            },
            construction: false,
        });
        let comb = curve_comb(&s, id, 8).unwrap();
        assert!(comb.closed);
        assert_eq!(comb.teeth.len(), 8);
        // No tooth twice at the seam; the envelope closes instead.
        assert!(comb.teeth[0].at.distance(comb.teeth[7].at) > 1.0);
        let env = comb.envelope(1.0);
        assert_eq!(env.len(), 9);
        assert_eq!(env[0], env[8]);
        assert!(comb.teeth.iter().all(|t| close(t.curvature, 0.25, 1e-12)));
    }

    #[test]
    fn a_line_has_no_teeth_and_is_not_combed() {
        let mut s = Sketch::new();
        let line = s.add_line(Vec2::ZERO, Vec2::new(10.0, 3.0));
        let comb = curve_comb(&s, line, 40).unwrap();
        assert!(comb.teeth.is_empty());
        assert_eq!(comb.max_curvature(), 0.0);
        assert!(combed_curves(&s, &[]).is_empty());
        assert!(combed_curves(&s, &[line]).is_empty());
        assert_eq!(auto_scale(&[comb]), None);
    }

    #[test]
    fn an_ellipse_is_most_curved_at_its_major_ends() {
        let mut s = Sketch::new();
        let center = s.add_point(Vec2::ZERO);
        let major = s.add_point(Vec2::new(0.0, 8.0));
        let id = s.curves.insert(crate::Curve {
            kind: CurveKind::Ellipse {
                center,
                major,
                minor: 2.0,
            },
            construction: false,
        });
        let comb = curve_comb(&s, id, 4).unwrap();
        // a/b² at the major ends, b/a² at the minor ends.
        assert!(close(comb.teeth[0].curvature.abs(), 8.0 / 4.0, 1e-12));
        assert!(close(comb.teeth[1].curvature.abs(), 2.0 / 64.0, 1e-12));
        assert!(close(comb.max_curvature(), 2.0, 1e-12));
        // Every tooth points out of the ellipse.
        for t in &comb.teeth {
            assert!(t.tip(1.0).length() > t.at.length());
        }
    }

    #[test]
    fn an_offset_ellipse_shares_the_ellipses_centres_of_curvature() {
        let mut s = Sketch::new();
        let center = s.add_point(Vec2::ZERO);
        let major = s.add_point(Vec2::new(6.0, 0.0));
        let id = s.curves.insert(crate::Curve {
            kind: CurveKind::EllipseOffset {
                center,
                major,
                minor: 3.0,
                distance: 1.5,
            },
            construction: false,
        });
        let comb = curve_comb(&s, id, 4).unwrap();
        // At the major end the ellipse's radius of curvature is b²/a = 1.5; 1.5 outside, 3.
        assert!(close(comb.teeth[0].at.x, 7.5, 1e-12));
        assert!(close(comb.teeth[0].curvature.abs(), 1.0 / 3.0, 1e-12));
        // At the minor end it is a²/b = 12; 1.5 outside, 13.5.
        assert!(close(comb.teeth[1].at.y, 4.5, 1e-12));
        assert!(close(comb.teeth[1].curvature.abs(), 1.0 / 13.5, 1e-12));
        for t in &comb.teeth {
            assert!(t.tip(1.0).length() > t.at.length());
        }
    }

    #[test]
    fn a_clockwise_ellipse_offset_inward_keeps_its_signs() {
        let mut s = Sketch::new();
        let center = s.add_point(Vec2::ZERO);
        let major = s.add_point(Vec2::new(6.0, 0.0));
        // A negative minor radius runs the ellipse clockwise.
        let id = s.curves.insert(crate::Curve {
            kind: CurveKind::EllipseOffset {
                center,
                major,
                minor: -3.0,
                distance: -1.0,
            },
            construction: false,
        });
        let comb = curve_comb(&s, id, 4).unwrap();
        let tooth = comb.teeth[0];
        // At the major end the ellipse's radius of curvature is 1.5; 1 inside, 0.5. Clockwise,
        // the curve turns right: the curvature is negative.
        assert!(tooth.at.distance(Vec2::new(5.0, 0.0)) < 1e-12);
        assert!(close(tooth.curvature, -2.0, 1e-12));
        // Its centre of curvature is the ellipse's, and the tip stands on the far side.
        let centre = tooth.at + tooth.normal / tooth.curvature;
        assert!(centre.distance(Vec2::new(4.5, 0.0)) < 1e-12);
        assert!(tooth.tip(1.0).distance(centre) > tooth.at.distance(centre));
        // At the minor end: 12, 1 inside, 11.
        assert!(comb.teeth[1].at.distance(Vec2::new(0.0, -2.0)) < 1e-12);
        assert!(close(comb.teeth[1].curvature, -1.0 / 11.0, 1e-12));
        for t in &comb.teeth {
            assert!(t.tip(1.0).length() > t.at.length());
        }
    }

    #[test]
    fn an_offset_ellipse_leaves_out_its_cusps() {
        let mut s = Sketch::new();
        let center = s.add_point(Vec2::ZERO);
        let major = s.add_point(Vec2::new(6.0, 0.0));
        // Just short of the radius of curvature at the major ends (1.5) inside: there the
        // curvature has (almost) no bound.
        let id = s.curves.insert(crate::Curve {
            kind: CurveKind::EllipseOffset {
                center,
                major,
                minor: 3.0,
                distance: -1.4999,
            },
            construction: false,
        });
        let comb = curve_comb(&s, id, 4).unwrap();
        // The two major ends are left out, the minor ends kept (12 − 1.4999).
        assert_eq!(comb.teeth.len(), 2);
        for t in &comb.teeth {
            assert!(t.at.x.abs() < 1e-9);
            assert!(close(t.curvature.abs(), 1.0 / (12.0 - 1.4999), 1e-12));
        }
    }

    #[test]
    fn an_elliptical_arc_runs_from_its_start_to_its_end() {
        let mut s = Sketch::new();
        let center = s.add_point(Vec2::ZERO);
        let major = s.add_point(Vec2::new(5.0, 0.0));
        let start = s.add_point(Vec2::new(5.0, 0.0));
        let end = s.add_point(Vec2::new(0.0, 2.0));
        let id = s.curves.insert(crate::Curve {
            kind: CurveKind::EllipseArc {
                center,
                major,
                minor: 2.0,
                start,
                end,
            },
            construction: false,
        });
        let comb = curve_comb(&s, id, 5).unwrap();
        assert!(!comb.closed);
        assert!(comb.teeth[0].at.distance(Vec2::new(5.0, 0.0)) < 1e-9);
        assert!(comb.teeth[4].at.distance(Vec2::new(0.0, 2.0)) < 1e-9);
        assert!(close(comb.teeth[0].curvature, 5.0 / 4.0, 1e-9));
        assert!(close(comb.teeth[4].curvature, 2.0 / 25.0, 1e-9));
    }

    #[test]
    fn a_spline_comb_has_no_step_where_its_spans_meet() {
        let mut s = Sketch::new();
        let pts = [
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 6.0),
            Vec2::new(18.0, -2.0),
            Vec2::new(30.0, 4.0),
            Vec2::new(36.0, 0.0),
        ];
        let id = s.add_spline(&pts, false, None, None, false).unwrap();
        let data = &s.splines[id];
        let spans = data.spans(&s);
        let h = spline::knots(&pts, false);
        let k = |(_, d1, d2): (Vec2, Vec2, Vec2)| d1.cross(d2) / d1.length().powi(3);
        let mut at = 0.0;
        for len in &h[..h.len() - 1] {
            at += len;
            let before = k(spline_eval(&spans, &h, at - 1e-9));
            let after = k(spline_eval(&spans, &h, at + 1e-9));
            assert!(close(before, after, 1e-6), "{before} vs {after} at {at}");
        }
        // The comb runs from the first point to the last, the teeth on either side of each
        // inflection, and a natural spline has none at its ends.
        let comb = curve_comb(&s, id, 200).unwrap();
        assert!(comb.teeth[0].at.distance(pts[0]) < 1e-9);
        assert!(comb.teeth[199].at.distance(pts[4]) < 1e-9);
        assert!(close(comb.teeth[0].curvature, 0.0, 1e-9));
        assert!(comb.teeth.iter().any(|t| t.curvature > 0.0));
        assert!(comb.teeth.iter().any(|t| t.curvature < 0.0));
        // Neighbouring teeth change little (a loose smoke check; the knots above are the test).
        let k0 = comb.max_curvature();
        for w in comb.teeth.windows(2) {
            assert!((w[0].curvature - w[1].curvature).abs() < 0.1 * k0);
        }
    }

    #[test]
    fn a_closed_spline_is_combed_around() {
        let mut s = Sketch::new();
        let pts = [
            Vec2::new(0.0, 0.0),
            Vec2::new(10.0, 0.0),
            Vec2::new(10.0, 10.0),
            Vec2::new(0.0, 10.0),
        ];
        let id = s.add_spline(&pts, true, None, None, false).unwrap();
        let comb = curve_comb(&s, id, 40).unwrap();
        assert!(comb.closed);
        assert_eq!(comb.teeth.len(), 40);
        // Counter-clockwise and convex: it turns left all the way round.
        assert!(comb.teeth.iter().all(|t| t.curvature > 0.0));
        assert!(comb.teeth[0].at.distance(pts[0]) < 1e-9);
        // No step at the seam, where its last span meets its first.
        let spans = s.splines[id].spans(&s);
        let h = spline::knots(&pts, true);
        let k = |(_, d1, d2): (Vec2, Vec2, Vec2)| d1.cross(d2) / d1.length().powi(3);
        let (end, start) = (
            k(spline_eval(&spans, &h, 1.0 - 1e-9)),
            k(spline_eval(&spans, &h, 1e-9)),
        );
        assert!(close(end, start, 1e-6), "{end} vs {start}");
    }

    #[test]
    fn a_bezier_with_a_handle_on_its_end_leaves_that_tooth_out() {
        let mut s = Sketch::new();
        let a = s.add_point(Vec2::new(0.0, 0.0));
        let c1 = s.add_point(Vec2::new(0.0, 0.0));
        let c2 = s.add_point(Vec2::new(10.0, 10.0));
        let b = s.add_point(Vec2::new(20.0, 0.0));
        let id = s.curves.insert(crate::Curve {
            kind: CurveKind::Bezier { a, c1, c2, b },
            construction: false,
        });
        // No tangent at its start, so no tooth there; the rest are as the curve has them.
        let comb = curve_comb(&s, id, 10).unwrap();
        assert_eq!(comb.teeth.len(), 9);
        let g = s.bezier_geom(id).unwrap();
        for (i, t) in comb.teeth.iter().enumerate() {
            let u = (i + 1) as f64 / 9.0;
            assert!(t.at.distance(g.point_at(u)) < 1e-12);
            assert!(close(t.curvature, g.curvature_at(u), 1e-12));
        }
    }

    #[test]
    fn the_curves_combed_are_the_selection_or_every_curved_one() {
        let mut s = Sketch::new();
        let line = s.add_line(Vec2::ZERO, Vec2::new(5.0, 0.0));
        let a1 = arc(&mut s, Vec2::ZERO, 5.0, 0.0, 1.0);
        let a2 = arc(&mut s, Vec2::ZERO, 8.0, 0.0, 1.0);
        let guide = arc(&mut s, Vec2::ZERO, 2.0, 0.0, 1.0);
        s.curves[guide].construction = true;
        let mut all = combed_curves(&s, &[]);
        all.sort();
        let mut want = vec![a1, a2];
        want.sort();
        assert_eq!(all, want);
        // A selection is taken as it is (construction too), less its lines.
        assert_eq!(combed_curves(&s, &[guide, line, a2]), vec![guide, a2]);
        // A selection of lines only (one picked to dimension it) combs everything, as none.
        let mut only_line = combed_curves(&s, &[line]);
        only_line.sort();
        assert_eq!(only_line, want);
    }

    #[test]
    fn a_straight_bezier_has_no_comb_drawn() {
        let mut s = Sketch::new();
        let p: Vec<_> = [0.0, 3.0, 7.0, 10.0]
            .iter()
            .map(|x| s.add_point(Vec2::new(*x, 2.0 * x)))
            .collect();
        let straight = s.curves.insert(crate::Curve {
            kind: CurveKind::Bezier {
                a: p[0],
                c1: p[1],
                c2: p[2],
                b: p[3],
            },
            construction: false,
        });
        let round = arc(&mut s, Vec2::ZERO, 5.0, 0.0, 1.0);
        let comb = curve_comb(&s, straight, 40).unwrap();
        assert_eq!(comb.teeth.len(), 40);
        assert!(comb.is_straight());
        // `combs` leaves it out: its envelope would only draw over the curve.
        let shown = combs(&s, &combed_curves(&s, &[]), 40);
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].curve, round);
        assert!(combs(&s, &[straight], 40).is_empty());
    }

    #[test]
    fn an_arc_whose_ends_meet_is_combed_as_a_circle() {
        let mut s = Sketch::new();
        let id = arc(&mut s, Vec2::ZERO, 3.0, 0.5, 0.5);
        let comb = curve_comb(&s, id, 12).unwrap();
        assert!(comb.closed);
        assert_eq!(comb.teeth.len(), 12);
        // No two teeth on the same spot.
        assert!(comb.teeth[0].at.distance(comb.teeth[11].at) > 1.0);
    }

    #[test]
    fn one_scale_fits_the_longest_tooth_to_a_fifth_of_the_combs() {
        let mut s = Sketch::new();
        let small = arc(&mut s, Vec2::ZERO, 5.0, 0.0, std::f64::consts::PI);
        let big = arc(&mut s, Vec2::ZERO, 20.0, 0.0, std::f64::consts::PI);
        let combs: Vec<Comb> = [small, big]
            .iter()
            .map(|id| curve_comb(&s, *id, 41).unwrap())
            .collect();
        let scale = auto_scale(&combs).unwrap();
        // The combs span 40 × 20 mm; the most curved (1/5) has the longest tooth.
        let size = Vec2::new(40.0, 20.0).length();
        assert!(close(scale * 0.2, size / 5.0, 1e-9));
        // The flatter arc's teeth are a quarter as long, at the same scale.
        let tooth = |c: &Comb| c.teeth[0].at.distance(c.teeth[0].tip(scale));
        assert!(close(tooth(&combs[1]), tooth(&combs[0]) / 4.0, 1e-9));
        assert_eq!(auto_scale(&[]), None);
    }
}
