//! The offset of a blend a ball rolled out, fitted as a B-spline: every section across it (a
//! constant u) is an arc of one circle's radius, the ball's, about the ball's centre, and the
//! surface's normal runs along the arc's radius. Its offset is the same arcs at another radius
//! about the same centres, so it is made of the blend's own sections in the blend's own spline
//! space, with as many poles: a grid of points would need a row for every place the blend's
//! speed along its spine changes, and a dozen times the poles.

use crate::native::math::*;
use crate::native::nurbs::{H, NurbsCurve, NurbsSurface, dehom, spline_through};
use crate::native::tol;

/// The offset of `surf` by `d` along its normal where it is a blend a ball rolled out, its arcs
/// running along v or along u: `Some(None)` where the offset leaves the ball no radius. `None`
/// where it is no such blend, or its offset isn't found this way.
pub(super) fn offset(surf: &NurbsSurface, d: f64) -> Option<Option<NurbsSurface>> {
    let along_v = |surf: &NurbsSurface, d: f64| -> Option<Option<NurbsSurface>> {
        let c = Canal::of(surf, d)?;
        if c.radius_moved(d) <= tol::ROUNDOFF {
            return Some(None);
        }
        c.offset(d).map(Some)
    };
    // (Its parameters changed over, a surface's normal points the other way.)
    along_v(surf, d).or_else(|| {
        let off = along_v(&surf.transposed(), -d)?;
        Some(off.map(|off| off.transposed()))
    })
}

/// A B-spline whose sections of constant u are arcs of radius `r`.
struct Canal<'a> {
    surf: &'a NurbsSurface,
    /// The curves the sections' three poles run along.
    rails: [NurbsCurve; 3],
    r: f64,
    /// Whether the surface's normal points away from the centres.
    outward: bool,
}

/// A section's poles and their weights.
type Section = [(P3, f64); 3];

/// The curves the three poles of each row run along.
fn rails<R: std::ops::Index<usize, Output = H>>(
    p: usize,
    knots: &[f64],
    rows: &[R],
) -> [NurbsCurve; 3] {
    [0, 1, 2].map(|j| NurbsCurve {
        degree: p,
        knots: knots.to_vec(),
        cps: rows.iter().map(|row| row[j]).collect(),
    })
}

/// The section at `u` of the surface the `rails` carry.
fn section_of(rails: &[NurbsCurve; 3], u: f64) -> Section {
    [0, 1, 2].map(|j| {
        let h = rails[j].hpoint(u);
        (dehom(&h), h.w)
    })
}

/// The places across a section it is looked at, 0 at its first pole and 1 at its last.
fn across() -> impl Iterator<Item = f64> {
    (0..=tol::CANAL_SECTION_STEPS).map(|i| i as f64 / tol::CANAL_SECTION_STEPS as f64)
}

/// The section's point at `x` of the way across.
fn at(s: &Section, x: f64) -> P3 {
    let y = 1.0 - x;
    let b = [y * y * s[0].1, 2.0 * x * y * s[1].1, x * x * s[2].1];
    let sum: V3 = (0..3).map(|j| s[j].0.coords * b[j]).sum();
    P3::from(sum / b.iter().sum::<f64>())
}

/// The middle of the section's chord, half the chord, and the sine of half the arc's turn (the
/// middle pole's weight, its ends' taken as one, is the cosine).
fn chord(s: &Section) -> Option<(P3, V3, f64)> {
    let cos2 = s[1].1 * s[1].1 / (s[0].1 * s[2].1);
    let half = (s[2].0 - s[0].0) * 0.5;
    (cos2 > 0.0 && cos2 < 1.0).then(|| (s[0].0 + half, half, (1.0 - cos2).sqrt()))
}

impl<'a> Canal<'a> {
    /// `surf` read as a canal surface whose offset by `d` is the arcs' own: its sections arcs of
    /// one radius to within [`tol::CONFUSION`], its normals along their radii but for the fit's
    /// ripple. Where the normal leans λ from the radius the arc stands λ off square to the centre
    /// line, and its point lies r(1 − cos λ) inside the tube of radius r about that line: the
    /// surface and its offset are both the tube's to within [`tol::CONFUSION`] while ½λ²(r + |d|)
    /// is. (An oblique cylinder's circles lean more and are no such sections.)
    fn of(surf: &'a NurbsSurface, d: f64) -> Option<Self> {
        if surf.dv != 2 || surf.cps.iter().any(|row| row.len() != 3) {
            return None;
        }
        if surf.cps.iter().flatten().any(|h| !(h.w > 0.0)) {
            return None;
        }
        let rails = rails(surf.du, &surf.ku, &surf.cps);
        let mut c = Canal {
            surf,
            rails,
            r: 0.0,
            outward: true,
        };
        let sites = greville(&surf.ku, surf.du);
        // The radius where the arc turns most: there its ends tell it best.
        let mut widest = 0.0;
        for &u in &sites {
            let (_, half, sin) = chord(&c.section(u))?;
            if sin > widest {
                (widest, c.r) = (sin, half.norm() / sin);
            }
        }
        let (_, (v0, v1)) = surf.range();
        let mut side = 0.0f64;
        for &u in &sites {
            let section = c.section(u);
            let centre = c.centre_of(&section)?;
            for x in across() {
                let out = at(&section, x) - centre;
                if (out.norm() - c.r).abs() > tol::CONFUSION {
                    return None;
                }
                let radial = out / out.norm();
                let (_, su, sv) = surf.ders1(u, v0 + (v1 - v0) * x);
                let n = su.cross(&sv).try_normalize(tol::DEGENERATE)?;
                if side == 0.0 {
                    side = n.dot(&radial).signum();
                }
                let lean = (n * side - radial).norm();
                if 0.5 * lean * lean * (c.r + d.abs()) > tol::CONFUSION {
                    return None;
                }
            }
        }
        c.outward = side > 0.0;
        Some(c)
    }

    fn section(&self, u: f64) -> Section {
        section_of(&self.rails, u)
    }

    /// The centre of the section's arc: `r` from both its ends, on the far side from its middle
    /// pole.
    fn centre_of(&self, s: &Section) -> Option<P3> {
        let (mid, half, _) = chord(s)?;
        let along = half.try_normalize(tol::DEGENERATE)?;
        let up = s[1].0 - mid;
        let up = (up - along * up.dot(&along)).try_normalize(tol::DEGENERATE)?;
        Some(mid - up * (self.r * self.r - half.norm_squared()).max(0.0).sqrt())
    }

    /// The arcs' radius once the surface has moved `d` along its normal: none left at zero or
    /// less.
    fn radius_moved(&self, d: f64) -> f64 {
        self.r + if self.outward { d } else { -d }
    }

    /// The surface moved `d` along its normal, in its own spline space, its knots' spans halved
    /// where that doesn't hold the moved arcs to [`tol::OFFSET_SURFACE_FIT`]. `None` where
    /// halving them doesn't bring it closer.
    fn offset(&self, d: f64) -> Option<NurbsSurface> {
        let grown = self.radius_moved(d) / self.r;
        let p = self.surf.du;
        let mut ku = self.surf.ku.clone();
        let mut last = f64::INFINITY;
        loop {
            // Each rail's poles moved out from the centres, at the space's own sites.
            let rows: Vec<[H; 3]> = greville(&ku, p)
                .iter()
                .map(|&u| {
                    let section = self.section(u);
                    let centre = self.centre_of(&section)?;
                    Some(section.map(|(q, w)| {
                        let moved = centre + (q - centre) * grown;
                        H::new(moved.x * w, moved.y * w, moved.z * w, w)
                    }))
                })
                .collect::<Option<_>>()?;
            let poles = spline_through(p, &ku, &rows)?;
            let moved = rails(p, &ku, &poles);
            let mut worst = 0.0f64;
            let mut finer = Vec::new();
            for w in ku.windows(2).filter(|w| w[1] > w[0]) {
                let u = 0.5 * (w[0] + w[1]);
                let section = self.section(u);
                let centre = self.centre_of(&section)?;
                let got = section_of(&moved, u);
                let miss = across()
                    .map(|x| {
                        let want = centre + (at(&section, x) - centre) * grown;
                        (at(&got, x) - want).norm()
                    })
                    .fold(0.0, f64::max);
                worst = worst.max(miss);
                if miss > tol::OFFSET_SURFACE_FIT {
                    finer.push(u);
                }
            }
            if finer.is_empty() {
                return Some(NurbsSurface {
                    cps: poles.iter().map(|row| row.to_vec()).collect(),
                    ku,
                    screw: None,
                    ..self.surf.clone()
                });
            }
            if worst > 0.5 * last {
                return None;
            }
            last = worst;
            ku.extend(finer);
            ku.sort_by(f64::total_cmp);
        }
    }
}

/// The sites a spline space of degree `p` is interpolated at: the means of each `p` knots in a
/// row (Greville's).
fn greville(knots: &[f64], p: usize) -> Vec<f64> {
    (1..knots.len() - p)
        .map(|i| knots[i..i + p].iter().sum::<f64>() / p as f64)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::native::nurbs::hom;

    /// A quarter of a tube of radius `r` about a quarter circle of radius `big` about z, exact:
    /// its arcs along v.
    fn tube(big: f64, r: f64) -> NurbsSurface {
        let w = std::f64::consts::FRAC_1_SQRT_2;
        let across = [((r, 0.0), 1.0), ((r, r), w), ((0.0, r), 1.0)];
        let along = [((1.0, 0.0), 1.0), ((1.0, 1.0), w), ((0.0, 1.0), 1.0)];
        let row = |&((cx, cy), wu): &((f64, f64), f64)| {
            let pole = |&((out, up), wv): &((f64, f64), f64)| {
                hom(&P3::new(cx * (big + out), cy * (big + out), up), wu * wv)
            };
            across.iter().map(pole).collect()
        };
        let knots = vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        NurbsSurface {
            du: 2,
            dv: 2,
            ku: knots.clone(),
            kv: knots,
            cps: along.iter().map(row).collect(),
            screw: None,
        }
    }

    /// A tube's offset is the tube about the same circle at another radius, whichever way its
    /// arcs run and on either side; and there is none once the radius is used up.
    #[test]
    fn a_tube_s_offset_is_the_tube_of_another_radius() {
        let (big, r) = (10.0, 2.0);
        let s = tube(big, r);
        let from_spine = |p: P3| (p.x.hypot(p.y) - big).hypot(p.z);
        for (s, outward) in [(s.transposed(), -1.0), (s, 1.0)] {
            let n = {
                let (p, su, sv) = s.ders1(0.5, 0.5);
                let out = p - P3::new(p.x, p.y, 0.0) * (big / p.x.hypot(p.y));
                su.cross(&sv).dot(&out).signum()
            };
            assert!(n == outward || n == -outward);
            for d in [0.5, -0.5, 1.9, -1.9] {
                let off = offset(&s, d).expect("a blend").expect("a radius left");
                assert_eq!((off.cps.len(), off.cps[0].len()), (3, 3));
                for i in 0..=10 {
                    for j in 0..=10 {
                        let (u, v) = (i as f64 / 10.0, j as f64 / 10.0);
                        let p = off.point(u, v);
                        assert!((from_spine(p) - (r + n * d)).abs() < tol::CONFUSION);
                        assert!(((p - s.point(u, v)).norm() - d.abs()).abs() < tol::CONFUSION);
                    }
                }
            }
            assert!(offset(&s, -n * r).expect("a blend").is_none());
        }
    }

    /// A bowl's sections are no arcs of one radius: it is offset another way.
    #[test]
    fn a_surface_whose_arcs_change_radius_is_no_blend() {
        let mut s = tube(10.0, 2.0);
        for h in &mut s.cps[2] {
            let (p, w) = (dehom(h), h.w);
            *h = hom(&P3::new(p.x, p.y, 2.0 * p.z), w);
        }
        assert!(offset(&s, 0.5).is_none());
    }
}
