//! A face's contact as a height over a plane of the face's (u, v, t): the chart of a piece
//! that is a sheet over no two of those three, nor over its chord.
//!
//! A face's part of the contact set is the surface where its lead is zero in the face's
//! (u, v) and t, smooth wherever the lead's slopes are not all zero. About a point where the
//! contact crosses itself that surface is square to t, and further along the same piece
//! square to u or v: no pair of the three holds all of it, and the place along its chord
//! has a corner at the crossing. Any piece whose normals keep to one side of a plane is a
//! height over that plane, whichever way the plane lies.

use super::*;

/// The least cosine between the way off the plane and the contact's normals a tilt is taken
/// with: past it the height's slope over the plane runs away.
const LEAN: f64 = 0.25;

/// How many of a piece's points the plane is laid by.
const LAID_BY: usize = 256;

/// The most a height found from the one beside it may differ from it, in the piece's own
/// size: more is another pass of the contact.
const LEAP: f64 = 0.5;

/// A plane of a face's (u, v, t), the way off it, and heights of the face's contact over it.
#[derive(Clone)]
pub(crate) struct Tilt {
    pub(crate) face: usize,
    origin: V3,
    /// What one of each parameter and of the height moves a point of (u, v, t) by.
    axes: [V3; 3],
    /// What a move in (u, v, t) changes each parameter and the height by.
    duals: [V3; 3],
    /// The box of the parameters the heights are over.
    lo: P2,
    span: V2,
    /// The contact's height at the middles of [`INSTANTS`] by [`INSTANTS`] cells of the box.
    heights: Vec<Option<f64>>,
    /// Points of the contact: their parameters and heights.
    seeds: Vec<(P2, f64)>,
    /// Which of u, v and t the first parameter is along, if one.
    kept: Option<usize>,
    /// The least cosine between the way off the plane and the contact's normals at the
    /// points the plane was laid by.
    least: f64,
}

impl Tilt {
    /// (For [`super::replay`].)
    pub(in crate::native) fn write(&self, w: &mut crate::native::bodyio::W) {
        w.u32(self.face);
        w.v(&self.origin);
        for v in self.axes.iter().chain(&self.duals) {
            w.v(v);
        }
        w.fs(&[self.lo.x, self.lo.y, self.span.x, self.span.y, self.least]);
        w.u8(self.kept.map_or(0, |k| k as u8 + 1));
        w.u32(self.heights.len());
        for h in &self.heights {
            w.u8(h.is_some() as u8);
            w.f(h.unwrap_or(0.0));
        }
        w.u32(self.seeds.len());
        for (q, h) in &self.seeds {
            w.fs(&[q.x, q.y, *h]);
        }
    }

    pub(in crate::native) fn read(r: &mut crate::native::bodyio::Rd) -> Result<Self, String> {
        let face = r.u32()?;
        let origin = r.v()?;
        let axes = [r.v()?, r.v()?, r.v()?];
        let duals = [r.v()?, r.v()?, r.v()?];
        let (lo, span) = (P2::new(r.f()?, r.f()?), V2::new(r.f()?, r.f()?));
        let least = r.f()?;
        let kept = (r.u8()? as usize).checked_sub(1);
        let heights = (0..r.u32()?)
            .map(|_| {
                let is = r.bool()?;
                let h = r.f()?;
                Ok(is.then_some(h))
            })
            .collect::<Result<_, String>>()?;
        let seeds = (0..r.u32()?)
            .map(|_| Ok((P2::new(r.f()?, r.f()?), r.f()?)))
            .collect::<Result<_, String>>()?;
        Ok(Self {
            face,
            origin,
            axes,
            duals,
            lo,
            span,
            heights,
            seeds,
            kept,
            least,
        })
    }

    /// The face's (u, v) and the instant at parameters q and height h.
    pub(crate) fn at(&self, q: P2, h: f64) -> (P2, f64) {
        let x = self.origin + self.axes[0] * q.x + self.axes[1] * q.y + self.axes[2] * h;
        (P2::new(x.x, x.y), x.z)
    }

    /// The parameters and the height of the face's (u, v) at t.
    pub(crate) fn over(&self, uv: P2, t: f64) -> (P2, f64) {
        let y = V3::new(uv.x, uv.y, t) - self.origin;
        (
            P2::new(self.duals[0].dot(&y), self.duals[1].dot(&y)),
            self.duals[2].dot(&y),
        )
    }

    /// The first parameter at `x` of the axis the tilt keeps ([`Env::tilt_of`]'s `keep`).
    pub(crate) fn along(&self, x: f64) -> f64 {
        let k = self.duals[0].iamax();
        (x - self.origin[k]) * self.duals[0][k]
    }

    /// The height known nearest q: its cell's, or the nearest seed's.
    fn near(&self, q: P2) -> Option<f64> {
        let cell = |x: f64| ((x * INSTANTS as f64).floor().max(0.0) as usize).min(INSTANTS - 1);
        let held = self.heights.get(
            cell((q.y - self.lo.y) / self.span.y) * INSTANTS
                + cell((q.x - self.lo.x) / self.span.x),
        );
        held.copied().flatten().or_else(|| {
            self.seeds
                .iter()
                .min_by(|a, z| {
                    (a.0 - q)
                        .norm_squared()
                        .total_cmp(&(z.0 - q).norm_squared())
                })
                .map(|s| s.1)
        })
    }
}

impl Env<'_> {
    /// The plane a face's contact through `pts` (each a point of the face and its instant)
    /// is a height over: square to the way the contact's normals there lean least from, with
    /// u, v and t each measured by the points' own extent. With `keep`, of the planes along
    /// that one of u, v and t, which is then the chart's first parameter: a crease of the
    /// face's own surface at one u or v (a spline's knots crowded about a bend a ten
    /// thousandth of the face wide) is then a line of the chart, where a fit's sites can
    /// crowd too. None where the normals lean further than [`LEAN`] from every such way.
    pub(super) fn tilt_of(
        &self,
        face: usize,
        pts: &[(P2, f64)],
        keep: Option<usize>,
    ) -> Option<Tilt> {
        let at = |(q, t): &(P2, f64)| V3::new(q.x, q.y, *t);
        let first = at(pts.first()?);
        let (lo, hi) = pts.iter().fold((first, first), |(lo, hi), p| {
            (lo.inf(&at(p)), hi.sup(&at(p)))
        });
        let size = hi - lo;
        if size.min() <= 0.0 {
            return None;
        }
        let lead = |x: V3| self.lead(face, P2::new(x.x, x.y), x.z);
        let h = tol::DIFF_STEP;
        let every = pts.len().div_ceil(LAID_BY);
        let normals: Vec<V3> = pts
            .iter()
            .step_by(every)
            .filter_map(|p| {
                let x = at(p);
                let slope = |k: usize| {
                    let mut d = V3::zeros();
                    d[k] = h * size[k];
                    (lead(x + d) - lead(x - d)) / (2.0 * h)
                };
                V3::new(slope(0), slope(1), slope(2)).try_normalize(tol::TINY)
            })
            .collect();
        // The way the normals lean least from: from their mean, toward whichever leans most.
        let unit = |mut way: V3| {
            if let Some(k) = keep {
                way[k] = 0.0;
            }
            way.try_normalize(tol::TINY)
        };
        let mut way = unit(normals.iter().sum::<V3>())?;
        let least = |way: &V3| {
            normals
                .iter()
                .map(|n| (n.dot(way), n))
                .min_by(|a, z| a.0.total_cmp(&z.0))
        };
        for k in 0..64 {
            let (_, worst) = least(&way)?;
            way = unit(way + worst / (k + 2) as f64)?;
        }
        let leant = least(&way)?.0;
        if leant < LEAN {
            return None;
        }
        // (The first parameter: along the axis kept, or square to the one the way off is
        // least along.)
        let mut axis = V3::zeros();
        axis[keep.unwrap_or(way.iamin())] = 1.0;
        let along = match keep {
            Some(_) => axis,
            None => axis.cross(&way).try_normalize(tol::TINY)?,
        };
        let across = way.cross(&along);
        let frame = [along, across, way];
        Some(Tilt {
            face,
            origin: lo + size * 0.5,
            axes: frame.map(|e| e.component_mul(&size)),
            duals: frame.map(|e| e.component_div(&size)),
            lo: P2::origin(),
            span: V2::new(1.0, 1.0),
            heights: Vec::new(),
            seeds: Vec::new(),
            kept: keep,
            least: leant,
        })
    }

    /// The contact's height over a tilt's parameters q, sought from `h`.
    fn tilt_height(&self, tilt: &Tilt, q: P2, mut h: f64) -> Option<f64> {
        let surf = &self.b.faces[tilt.face].surf;
        let lead = |h: f64| {
            let (uv, t) = tilt.at(q, h);
            self.lead(tilt.face, uv, t)
        };
        for _ in 0..40 {
            let (uv, t) = tilt.at(q, h);
            let g = lead(h);
            let p = surf.eval(uv.x, uv.y);
            if g.abs() <= tol::REL * self.speed(t, &p).norm().max(tol::TINY) {
                return Some(h);
            }
            let e = tol::DIFF_STEP;
            let step = -g * 2.0 * e / (lead(h + e) - lead(h - e));
            if !step.is_finite() {
                return None;
            }
            h += step;
        }
        None
    }

    /// The cosine between the way off a tilt's plane and its contact's normal over q.
    fn tilt_lean(&self, tilt: &Tilt, q: P2) -> Option<f64> {
        let h = self.tilt_height(tilt, q, tilt.near(q)?)?;
        let lead = |d: V3| {
            let (uv, t) = tilt.at(P2::new(q.x + d.x, q.y + d.y), h + d.z);
            self.lead(tilt.face, uv, t)
        };
        let e = tol::DIFF_STEP;
        let slope = |d: V3| (lead(d * e) - lead(-d * e)) / (2.0 * e);
        let n = V3::new(slope(V3::x()), slope(V3::y()), slope(V3::z()));
        Some(n.z / n.norm())
    }

    /// The instant of a tilt's contact at its parameters q.
    pub(crate) fn tilt_instant(&self, tilt: &Tilt, q: P2) -> Option<f64> {
        self.tilt_point(tilt, q).map(|x| x.1)
    }

    /// The face's (u, v) and the instant of a tilt's contact at its parameters q.
    pub(crate) fn tilt_point(&self, tilt: &Tilt, q: P2) -> Option<(P2, f64)> {
        let from = tilt.near(q)?;
        let h = self.tilt_height(tilt, q, from)?;
        let (uv, t) = tilt.at(q, h);
        // (No contact past an end of the face's own surface: a spline carried on there is
        // not the face's.)
        let on = self
            .surface_ends(tilt.face)
            .iter()
            .zip([uv.x, uv.y])
            .all(|(end, x)| end.is_none_or(|(a, z)| (a..=z).contains(&x)));
        (on && (h - from).abs() <= LEAP).then_some((uv, t))
    }

    /// A tilt with the contact's heights over the box of its parameters where `ask` asks
    /// for them: each found from the one beside it, outward from the contact's points
    /// `pts`.
    pub(super) fn tilt_over(
        &self,
        tilt: &Tilt,
        pts: &[(P2, f64)],
        lo: P2,
        hi: P2,
        ask: &dyn Fn(f64, f64) -> Ask,
    ) -> Tilt {
        const GRID: usize = INSTANTS;
        let span = hi - lo;
        let seeds: Vec<(P2, f64)> = pts.iter().map(|(uv, t)| tilt.over(*uv, *t)).collect();
        let mut at: Vec<Option<f64>> = vec![None; GRID * GRID];
        let cell = |x: f64| ((x * GRID as f64).floor().max(0.0) as usize).min(GRID - 1);
        for (q, h) in &seeds {
            at[cell((q.y - lo.y) / span.y) * GRID + cell((q.x - lo.x) / span.x)].get_or_insert(*h);
        }
        let mut reached: std::collections::VecDeque<(usize, usize)> = (0..GRID * GRID)
            .filter(|&k| at[k].is_some())
            .map(|k| (k % GRID, k / GRID))
            .collect();
        while let Some((i, j)) = reached.pop_front() {
            let Some(from) = at[j * GRID + i] else {
                continue;
            };
            let beside = [
                (i > 0).then(|| (i - 1, j)),
                (i + 1 < GRID).then(|| (i + 1, j)),
                (j > 0).then(|| (i, j - 1)),
                (j + 1 < GRID).then(|| (i, j + 1)),
            ];
            for (a, z) in beside.into_iter().flatten() {
                if at[z * GRID + a].is_some() {
                    continue;
                }
                let q = P2::new(
                    lo.x + span.x * (a as f64 + 0.5) / GRID as f64,
                    lo.y + span.y * (z as f64 + 0.5) / GRID as f64,
                );
                if ask(q.x, q.y) == Ask::No {
                    continue;
                }
                if let Some(h) = self
                    .tilt_height(tilt, q, from)
                    .filter(|h| (h - from).abs() <= LEAP)
                {
                    at[z * GRID + a] = Some(h);
                    reached.push_back((a, z));
                }
            }
        }
        if std::env::var_os("CADRS_SWEEP_FIT").is_some() {
            // (How the plane holds the contact: by what is asked, the cells with a height
            // and the least cosine of the contact's normal there with the way off.)
            let mut told = [(0, 0, f64::INFINITY); 2];
            for (k, h) in at.iter().enumerate().take(GRID * GRID) {
                let q = P2::new(
                    lo.x + span.x * ((k % GRID) as f64 + 0.5) / GRID as f64,
                    lo.y + span.y * ((k / GRID) as f64 + 0.5) / GRID as f64,
                );
                let which = match ask(q.x, q.y) {
                    Ask::Must => 0,
                    Ask::May | Ask::Soft => 1,
                    Ask::No => continue,
                };
                told[which].0 += 1;
                let Some(h) = *h else {
                    continue;
                };
                told[which].1 += 1;
                let lead = |d: V3| {
                    let (uv, t) = tilt.at(P2::new(q.x + d.x, q.y + d.y), h + d.z);
                    self.lead(tilt.face, uv, t)
                };
                let e = tol::DIFF_STEP;
                let slope = |d: V3| (lead(d * e) - lead(-d * e)) / (2.0 * e);
                let n = V3::new(slope(V3::x()), slope(V3::y()), slope(V3::z()));
                told[which].2 = told[which].2.min(n.z / n.norm());
            }
            eprintln!(
                "    face {}{}: a plane square to {:?} of (u, v, t) by their extents {:?}; of {} cells within {} have a height, the least cosine {:.3}; of {} about it {}, {:.3}",
                tilt.face,
                self.face_over(tilt.face),
                tilt.duals[2]
                    .component_mul(&tilt.axes[2])
                    .zip_map(&tilt.axes[2], |x, a| x.sqrt().copysign(a)),
                tilt.axes[2]
                    .component_div(&tilt.duals[2])
                    .map(|x| x.abs().sqrt()),
                told[0].0,
                told[0].1,
                told[0].2,
                told[1].0,
                told[1].1,
                told[1].2
            );
        }
        Tilt {
            lo,
            span,
            heights: at,
            seeds,
            ..tilt.clone()
        }
    }

    /// A face's contact over a box of a tilt's parameters, each point at the height its lead
    /// is zero.
    pub(super) fn sheet_by_tilt(
        &self,
        tilt: &Tilt,
        lo: P2,
        hi: P2,
        fit: f64,
        ask: &Asked,
    ) -> Option<crate::native::nurbs::NurbsSurface> {
        if !(lo.x < hi.x && lo.y < hi.y) {
            return None;
        }
        let surf = &self.b.faces[tilt.face].surf;
        let found = |p: f64, q: f64| {
            self.tilt_point(tilt, P2::new(p, q))
                .map(|(uv, t)| self.world(&surf.eval(uv.x, uv.y), t))
        };
        // (Along the face's own u or v, the sites begin at its surface's knots.)
        let knots: Vec<f64> = match tilt.kept {
            Some(k @ (0 | 1)) => crate::native::sweep_pipe::knots_of(surf)[k]
                .iter()
                .map(|x| tilt.along(*x))
                .collect(),
            _ => Vec::new(),
        };
        // Past the cell the contact may turn square to the plane, its height running away
        // by the root of the way there: a point about the cell where the contact leans
        // further than anywhere on the cell's boundary is taken unheld. (The roof's corner:
        // past the point where a torus's contact crosses itself, a hundredth of the cell
        // beyond its corner; held there, a fit had 348 by 224 sites and still missed.)
        // Where it leans further than a plane is laid by, or has turned over, nothing is
        // asked: the heights there are another layer's, a jump beside the cell's own.
        let most = tilt.least * (1.0 - tol::TANGENT);
        let asked = |p: f64, q: f64| match ask(p, q) {
            a @ (Ask::May | Ask::Soft) => match self.tilt_lean(tilt, P2::new(p, q)) {
                Some(c) if c < LEAN => Ask::No,
                Some(c) if c < most => Ask::Soft,
                _ => a,
            },
            a => a,
        };
        crate::native::sweep_pipe::fit_patch_sited(
            &found,
            &asked,
            ((lo.x, hi.x), (lo.y, hi.y)),
            (8, 8),
            (&knots, &[]),
            fit,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tilts_parameters_and_height_give_back_its_point() {
        let frame = [
            V3::new(0.6, 0.8, 0.0),
            V3::new(-0.8, 0.6, 0.0),
            V3::new(0.0, 0.0, 1.0),
        ];
        let size = V3::new(2.0, 5.0, 0.125);
        let tilt = Tilt {
            face: 0,
            origin: V3::new(1.0, -2.0, 0.5),
            axes: frame.map(|e| e.component_mul(&size)),
            duals: frame.map(|e| e.component_div(&size)),
            lo: P2::origin(),
            span: V2::new(1.0, 1.0),
            heights: Vec::new(),
            seeds: Vec::new(),
            kept: None,
            least: 1.0,
        };
        let (uv, t) = (P2::new(1.7, -3.1), 0.56);
        let (q, h) = tilt.over(uv, t);
        let (back, at) = tilt.at(q, h);
        assert!((back - uv).norm() < tol::REL && (at - t).abs() < tol::REL);
    }
}
