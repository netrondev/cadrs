//! A body's sweep as a band of grid cells about its boundary, each corner with the least
//! signed distance the body comes to it over the motion and the instant of it: a faceted
//! answer within about a cell, found without the sweep's faces, to check an exact sweep
//! against and to tell it where its boundary is.
//!
//! After Sellán, Aigerman and Jacobson, "Swept Volumes via Spacetime Numerical Continuation"
//! (ACM Trans. Graph. 40(4), 2021; their code, https://github.com/sgsellan/swept-volumes,
//! MIT): the band grows from cell to cell along the boundary, never through the sweep's
//! inside, and a corner's instant is sought from its neighbour's. Theirs keeps the dip that
//! search comes down in and mends a wrong one when a better reaches it from beside; here
//! each corner's least is made the whole motion's at once, by a walk over the motion's
//! samples that passes over those the body's speed keeps above it.

use super::*;
use crate::{BodyId, KernelError, Result, SolidMotion};
use std::collections::{HashMap, HashSet};

/// A corner of the grid, or a cell by its lowest corner: its steps from the origin.
type Ijk = [i32; 3];

/// The most corners a band is grown to: past it the cell is too fine for the sweep.
const MOST: usize = 1 << 25;
/// How near a cell's corner a boundary's point is not put: at a corner two triangles have
/// no area.
const SNAP: f64 = 1.0 / 1024.0;

/// A swept solid's boundary as [`NativeKernel::sweep_band`](crate::native::NativeKernel)
/// finds it.
#[derive(Debug, Clone)]
pub struct SweptBand {
    /// The grid's step, mm.
    pub cell: f64,
    /// The boundary's triangles, counter-clockwise seen from outside: closed where the band
    /// found all of it.
    pub triangles: Vec<[P3; 3]>,
    /// The volume the triangles enclose, mm³.
    pub volume: f64,
    /// The triangles' area, mm².
    pub area: f64,
    /// The cells the boundary passes through, by their lowest corner's steps from the origin.
    pub cells: Vec<[i32; 3]>,
    /// How many times the body's distance was asked.
    pub asked: usize,
    /// The corners whose least distance is not the dip their neighbour's instant led to.
    pub lowered: usize,
    /// Each corner asked: the body's least signed distance from it and the instant.
    corners: HashMap<Ijk, (f64, f64)>,
}

impl SweptBand {
    /// How many corners of the grid were asked.
    pub fn corners(&self) -> usize {
        self.corners.len()
    }

    /// The least signed distance the body comes to `x` over the motion (negative within the
    /// sweep), between the corners of x's cell, and the instant of the corner nearest the
    /// boundary; None where the cell is not one the band asked all of, farther than a cell
    /// from the boundary.
    pub fn value(&self, x: &P3) -> Option<(f64, f64)> {
        let at = [0, 1, 2].map(|a| x[a] / self.cell);
        let v: Ijk = at.map(|c| c.floor() as i32);
        let w = [0, 1, 2].map(|a| at[a] - v[a] as f64);
        let (mut f, mut near) = (0.0, (f64::INFINITY, 0.0));
        for o in 0..8 {
            let &(d, t) = self.corners.get(&corner(&v, o))?;
            let part: f64 = (0..3)
                .map(|a| if o >> a & 1 == 1 { w[a] } else { 1.0 - w[a] })
                .product();
            f += part * d;
            if d.abs() < near.0 {
                near = (d.abs(), t);
            }
        }
        Some((f, near.1))
    }
}

/// An exact sweep's faces held against a band ([`Env::against`]).
#[derive(Debug, Default)]
pub(crate) struct Against {
    /// How many points of the faces were asked.
    pub points: usize,
    /// How many of them lie off the band's boundary: no cell of it beside them, or the
    /// body's least distance from them over three quarters of a cell.
    pub off: usize,
    /// The faces with more points off than on: (face, off, of, one of the points off).
    pub faces_off: Vec<(usize, usize, usize, P3)>,
    /// How many of the band's cells have no point of a face in them or beside them.
    pub bare: usize,
    /// The bare cells that touch, as one hole each, the largest first: how many, the one
    /// nearest their middle and the instant the body touches it at.
    pub holes: Vec<(usize, P3, f64)>,
}

/// A cell's corner `o` (bit a: a step along axis a).
fn corner(v: &Ijk, o: usize) -> Ijk {
    [0, 1, 2].map(|a| v[a] + (o >> a & 1) as i32)
}

/// A dip of `f` followed down from `t`, where it is `ft`, in steps of `h` at first: its
/// least and the instant, and how many times `f` was asked.
fn dip(f: &impl Fn(f64) -> f64, t: f64, ft: f64, h: f64) -> (f64, f64, usize) {
    let (mut at, mut f0, mut h, mut asked) = (t, ft, h, 0);
    for _ in 0..64 {
        if h < tol::DIFF_STEP_FINE {
            break;
        }
        let (a, z) = ((at - h).max(0.0), (at + h).min(1.0));
        let (fa, fz) = (f(a), f(z));
        asked += 2;
        // (Downhill: farther each step, a dip may be a sixteenth of the motion away.)
        if fa.min(fz) < f0 {
            (at, f0) = if fa <= fz { (a, fa) } else { (z, fz) };
            h = (2.0 * h).min(1.0 / 16.0);
            continue;
        }
        // (Between two higher instants: the lowest of the parabola through the three.)
        let (da, dz) = (a - at, z - at);
        if da < 0.0 && dz > 0.0 {
            let (sa, sz) = ((fa - f0) / da, (fz - f0) / dz);
            let curve = (sz - sa) / (dz - da);
            if curve > 0.0 {
                let next = (at + 0.5 * da - 0.5 * sa / curve).clamp(a, z);
                let fn_ = f(next);
                asked += 1;
                if fn_ < f0 {
                    (at, f0) = (next, fn_);
                }
            }
        }
        h *= 0.25;
    }
    (f0, at, asked)
}

impl Env<'_> {
    /// The least of the body's signed distance from `w` over the whole motion and its
    /// instant; how many times the distance was asked; whether it is lower than the dip
    /// `first` leads down to.
    pub(super) fn least(&self, w: &P3, first: Option<f64>) -> (f64, f64, usize, bool) {
        let f = |t: f64| self.md.distance(&Self::seat(&self.motion.place(t), w));
        let dt = 1.0 / SAMPLES as f64;
        let mut asked = 0;
        let mut best = (f64::INFINITY, 0.0);
        if let Some(t) = first {
            let (v, at, n) = dip(&f, t, f(t), 2.0 * dt);
            asked += n + 1;
            best = (v, at);
        }
        let led = best.0;
        // (A sample on, w has moved no farther in the body's frame.)
        let moved = (self.stride.0 * w.coords.norm() + self.stride.1).max(tol::TINY);
        // The samples a dip lower than the best may lie beside: an instant between two
        // samples is half a sample's movement under the nearer at most.
        let mut near: Vec<(usize, f64)> = Vec::new();
        let mut k = 0;
        while k < self.places.len() {
            let d = self.md.distance(&Self::seat(&self.places[k], w));
            asked += 1;
            if d < best.0 + moved {
                near.push((k, d));
            }
            if d < best.0 {
                best = (d, k as f64 * dt);
            }
            // (The samples passed over stay a sample's movement above the best.)
            k += ((d - best.0) / moved - 1.0).max(1.0) as usize;
        }
        for (i, &(k, d)) in near.iter().enumerate() {
            let lower = |j: usize| near.get(j).is_some_and(|o| o.0.abs_diff(k) == 1 && o.1 < d);
            if d >= best.0 + moved || (i > 0 && lower(i - 1)) || lower(i + 1) {
                continue;
            }
            let (v, at, n) = dip(&f, k as f64 * dt, d, 0.5 * dt);
            asked += n;
            if v < best.0 {
                best = (v, at);
            }
        }
        (
            best.0,
            best.1,
            asked,
            best.0 < led - tol::REL_POINT * self.size,
        )
    }

    /// Cells the sweep's boundary is likely to pass through, each with an instant the body
    /// touches it at: where a triangle of the body's mesh trails as the motion starts, leads
    /// as it ends or moves in its own plane in between, and where the body reaches farthest
    /// along each axis.
    fn band_seeds(&self, cell: f64) -> Vec<(Ijk, f64)> {
        /// How many instants triangles are taken at, and how many at each.
        const INSTANTS: usize = 32;
        const EACH: usize = 256;
        /// The sine of the most a triangle's velocity leaves its plane by.
        const LEAN: f64 = 1.0 / 32.0;
        let cell_of = |p: &P3| -> Ijk { [0, 1, 2].map(|a| (p[a] / cell).floor() as i32) };
        let mut seeds = Vec::new();
        let tris: Vec<(P3, V3)> = self
            .md
            .triangles()
            .map(|(c, n)| (P3::from((c[0].coords + c[1].coords + c[2].coords) / 3.0), n))
            .collect();
        for i in 0..=INSTANTS {
            let t = i as f64 / INSTANTS as f64;
            let place = self.motion.place(t);
            let on: Vec<&P3> = tris
                .iter()
                .filter(|(mid, n)| {
                    let w = self.speed(t, mid);
                    let lean = w.dot(n) / w.norm().max(tol::TINY);
                    match i {
                        0 => lean <= LEAN,
                        INSTANTS => lean >= -LEAN,
                        _ => lean.abs() <= LEAN,
                    }
                })
                .map(|(mid, _)| mid)
                .collect();
            for mid in on.iter().step_by(on.len().div_ceil(EACH).max(1)) {
                seeds.push((cell_of(&P3::from(place.0 * mid.coords + place.1)), t));
            }
        }
        // The body's farthest reach along an axis is on the boundary whatever lies within.
        let pts = self.md.points();
        let dt = 1.0 / SAMPLES as f64;
        for axis in 0..3 {
            for way in [1.0, -1.0] {
                let mut d = V3::zeros();
                d[axis] = way;
                let reach = |k: usize| {
                    let (r, s) = &self.places[k];
                    let e = r.tr_mul(&d);
                    pts.iter()
                        .map(|p| (e.dot(&p.coords), p))
                        .max_by(|a, z| a.0.total_cmp(&z.0))
                        .map(|(h, p)| (h + d.dot(s), P3::from(r * p.coords + s)))
                };
                let far = |ks: &mut dyn Iterator<Item = usize>| {
                    ks.filter_map(|k| reach(k).map(|(h, x)| (h, k, x)))
                        .max_by(|a, z| a.0.total_cmp(&z.0))
                };
                let Some((_, k, _)) = far(&mut (0..self.places.len()).step_by(8)) else {
                    continue;
                };
                let about = k.saturating_sub(8)..(k + 9).min(self.places.len());
                if let Some((_, k, x)) = far(&mut about.into_iter()) {
                    seeds.push((cell_of(&x), k as f64 * dt));
                    seeds.push((cell_of(&(x - d * (0.5 * cell))), k as f64 * dt));
                }
            }
        }
        seeds
    }

    /// The sweep's boundary by a grid of step `cell`: the cells it passes through, grown
    /// from [`Env::band_seeds`] across every cell edge with an end on either side.
    pub(crate) fn band(&self, cell: f64) -> std::result::Result<SweptBand, String> {
        use rayon::prelude::*;
        let at = |c: &Ijk| P3::from(V3::new(c[0] as f64, c[1] as f64, c[2] as f64) * cell);
        let mut corners: HashMap<Ijk, (f64, f64)> = HashMap::new();
        let mut seen: HashSet<Ijk> = HashSet::new();
        let mut wave: Vec<(Ijk, f64)> = self
            .band_seeds(cell)
            .into_iter()
            .filter(|s| seen.insert(s.0))
            .collect();
        let mut cells = Vec::new();
        let (mut asked, mut lowered) = (0, 0);
        // (A wave is the cells found from the last one's: no more of them than cells.)
        for _ in 0..MOST {
            if wave.is_empty() {
                break;
            }
            let mut asking: HashSet<Ijk> = HashSet::new();
            let need: Vec<(Ijk, f64)> = wave
                .iter()
                .flat_map(|(v, t)| (0..8).map(move |o| (corner(v, o), *t)))
                .filter(|(c, _)| !corners.contains_key(c) && asking.insert(*c))
                .collect();
            if corners.len() + need.len() > MOST {
                return Err(format!(
                    "a grid of {cell} mm has over {MOST} corners at the sweep's boundary"
                ));
            }
            let got: Vec<(f64, f64, usize, bool)> = need
                .par_iter()
                .map(|(c, t)| self.least(&at(c), Some(*t)))
                .collect();
            for ((c, _), g) in need.iter().zip(&got) {
                corners.insert(*c, (g.0, g.1));
                asked += g.2;
                lowered += g.3 as usize;
            }
            let mut next = Vec::new();
            for (v, _) in &wave {
                let vals: Vec<(f64, f64)> = (0..8).map(|o| corners[&corner(v, o)]).collect();
                let inside = |o: usize| vals[o].0 < 0.0;
                if (0..8).all(inside) || !(0..8).any(inside) {
                    continue;
                }
                cells.push(*v);
                // Across each edge with an end on either side, the three other cells on it.
                for o in 0..8 {
                    for axis in (0..3).filter(|a| o >> a & 1 == 0) {
                        let p = o | 1 << axis;
                        if inside(o) == inside(p) {
                            continue;
                        }
                        let t = if vals[o].0.abs() <= vals[p].0.abs() {
                            vals[o].1
                        } else {
                            vals[p].1
                        };
                        let e = corner(v, o);
                        let (b, c) = ((axis + 1) % 3, (axis + 2) % 3);
                        for (db, dc) in [(0, 0), (-1, 0), (0, -1), (-1, -1)] {
                            let mut n = e;
                            n[b] += db;
                            n[c] += dc;
                            if seen.insert(n) {
                                next.push((n, t));
                            }
                        }
                    }
                }
            }
            wave = next;
        }
        let (triangles, volume, area) = contour(cell, &cells, &corners);
        Ok(SweptBand {
            cell,
            triangles,
            volume,
            area,
            cells,
            asked,
            lowered,
            corners,
        })
    }
}

impl SweptBand {
    /// The cell x lies in.
    fn cell_of(&self, x: &P3) -> Ijk {
        [0, 1, 2].map(|a| (x[a] / self.cell).floor() as i32)
    }

    /// `solid`'s faces (an exact sweep's kept faces, closed or not) against the band: the
    /// points of them off its boundary, and the boundary no face lies on, within a cell.
    pub(crate) fn against(&self, solid: &Body) -> Against {
        use rayon::prelude::*;
        let band: HashSet<Ijk> = self.cells.iter().copied().collect();
        let around = |v: &Ijk| {
            let v = *v;
            (0..27).map(move |o| [v[0] + o % 3 - 1, v[1] + o / 3 % 3 - 1, v[2] + o / 9 - 1])
        };
        // Per face: its points off (and one of them) and on, and the band's cells its
        // points touch.
        let by_face: Vec<(usize, usize, Vec<Ijk>, Option<P3>)> = solid
            .faces
            .par_iter()
            .map(|f| {
                let polys = super::super::classify::face_polygons_coarse(solid, f, 100.0);
                let mut uv: Vec<P2> = polys.iter().flatten().copied().collect();
                let Some(&first) = uv.first() else {
                    return (0, 0, Vec::new(), None);
                };
                let (mut lo, mut hi) = (first, first);
                let mut bb = Bbox::empty();
                for q in &uv {
                    (lo, hi) = (lo.inf(q), hi.sup(q));
                    bb.add(&f.surf.eval(q.x, q.y));
                }
                // (Nodes half a cell apart where the face is as long as its box.)
                let n = ((bb.diagonal() / (0.5 * self.cell)).ceil() as usize).clamp(4, 256);
                for j in 0..=n {
                    for i in 0..=n {
                        let q = P2::new(
                            lo.x + (hi.x - lo.x) * i as f64 / n as f64,
                            lo.y + (hi.y - lo.y) * j as f64 / n as f64,
                        );
                        if super::trim::within(&polys, &q) {
                            uv.push(q);
                        }
                    }
                }
                let (mut off, mut of) = (0, 0);
                let mut stray = None;
                let mut touched: Vec<Ijk> = Vec::new();
                for q in &uv {
                    let x = f.surf.eval(q.x, q.y);
                    if !x.iter().all(|c| c.is_finite()) {
                        continue;
                    }
                    of += 1;
                    let beside: Vec<Ijk> = around(&self.cell_of(&x))
                        .filter(|c| band.contains(c))
                        .collect();
                    let deep = self.value(&x).is_some_and(|v| v.0.abs() > 0.75 * self.cell);
                    if beside.is_empty() || deep {
                        off += 1;
                        stray = Some(x);
                    } else {
                        touched.extend(beside);
                    }
                }
                touched.sort_unstable();
                touched.dedup();
                (off, of, touched, stray)
            })
            .collect();
        let mut at = Against::default();
        let mut touched: HashSet<Ijk> = HashSet::new();
        for (fi, (off, of, cells, stray)) in by_face.into_iter().enumerate() {
            at.points += of;
            at.off += off;
            if let Some(x) = stray.filter(|_| 2 * off > of) {
                at.faces_off.push((fi, off, of, x));
            }
            touched.extend(cells);
        }
        // The bare cells, grouped where they touch.
        let mut bare: HashSet<Ijk> = band.difference(&touched).copied().collect();
        at.bare = bare.len();
        let mut starts: Vec<Ijk> = bare.iter().copied().collect();
        starts.sort_unstable();
        for start in starts {
            if !bare.remove(&start) {
                continue;
            }
            let mut group = vec![start];
            let mut k = 0;
            while k < group.len() {
                for c in around(&group[k].clone()) {
                    if bare.remove(&c) {
                        group.push(c);
                    }
                }
                k += 1;
            }
            let mid = |c: &Ijk| {
                P3::from(
                    V3::new(c[0] as f64 + 0.5, c[1] as f64 + 0.5, c[2] as f64 + 0.5) * self.cell,
                )
            };
            let mean = group.iter().map(|c| mid(c).coords).sum::<V3>() / group.len() as f64;
            let Some(near) = group.iter().map(mid).min_by(|a, z| {
                (a.coords - mean)
                    .norm()
                    .total_cmp(&(z.coords - mean).norm())
            }) else {
                continue;
            };
            let t = self.value(&near).map_or(0.0, |v| v.1);
            at.holes.push((group.len(), near, t));
        }
        at.holes.sort_by_key(|h| std::cmp::Reverse(h.0));
        at
    }
}

/// The surface where the corners' distance is zero through `cells`, each cut into six
/// tetrahedra about its diagonal (the same cut of a face from both its cells, so the
/// triangles close): the triangles, outward, the volume they enclose and their area.
fn contour(
    cell: f64,
    cells: &[Ijk],
    corners: &HashMap<Ijk, (f64, f64)>,
) -> (Vec<[P3; 3]>, f64, f64) {
    const ORDERS: [[usize; 3]; 6] = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    let mut tris: Vec<[P3; 3]> = Vec::new();
    let (mut volume, mut area) = (0.0, 0.0);
    for v in cells {
        let at = |o: usize| {
            let c = corner(v, o);
            (
                P3::from(V3::new(c[0] as f64, c[1] as f64, c[2] as f64) * cell),
                corners[&c].0,
            )
        };
        for order in ORDERS {
            let (first, second) = (1 << order[0], 1 << order[0] | 1 << order[1]);
            let tet = [at(0), at(first), at(second), at(7)];
            let (ins, outs): (Vec<usize>, Vec<usize>) = (0..4).partition(|&i| tet[i].1 < 0.0);
            if ins.is_empty() || outs.is_empty() {
                continue;
            }
            let cut = |i: usize, j: usize| {
                let s = (tet[i].1 / (tet[i].1 - tet[j].1)).clamp(SNAP, 1.0 - SNAP);
                tet[i].0 + (tet[j].0 - tet[i].0) * s
            };
            let mean =
                |of: &[usize]| of.iter().map(|&i| tet[i].0.coords).sum::<V3>() / of.len() as f64;
            let out = mean(&outs) - mean(&ins);
            let ring: Vec<P3> = match (ins.as_slice(), outs.as_slice()) {
                (&[i], &[j, k, l]) => vec![cut(i, j), cut(i, k), cut(i, l)],
                (&[i, k, l], &[j]) => vec![cut(i, j), cut(k, j), cut(l, j)],
                (&[i, k], &[j, l]) => vec![cut(i, j), cut(i, l), cut(k, l), cut(k, j)],
                _ => continue,
            };
            for m in 1..ring.len() - 1 {
                let (a, mut b, mut c) = (ring[0], ring[m], ring[m + 1]);
                let n = (b - a).cross(&(c - a));
                if n.dot(&out) < 0.0 {
                    (b, c) = (c, b);
                }
                volume += a.coords.dot(&b.coords.cross(&c.coords)) / 6.0;
                area += 0.5 * n.norm();
                tris.push([a, b, c]);
            }
        }
    }
    (tris, volume, area)
}

impl crate::native::NativeKernel {
    /// The sweep of `body` under a rigid `motion` by a grid of step `cell` mm
    /// ([`SweptBand`]): its boundary's triangles within about a cell, their volume, and
    /// each grid corner's least distance from the body. Slower by the square of a finer
    /// cell, and no B-rep: a second answer to hold an exact sweep against.
    pub fn sweep_band(&self, body: BodyId, motion: &SolidMotion, cell: f64) -> Result<SweptBand> {
        let SolidMotion::Rigid { steps } = motion else {
            return Err(KernelError::InvalidParameter(
                "A band sweep takes a rigid motion".into(),
            ));
        };
        if !(cell > 0.0 && cell.is_finite()) {
            return Err(KernelError::InvalidParameter(
                "A band sweep's cell is a length above zero".into(),
            ));
        }
        let b = self.get(body)?;
        let motion = Motion::Steps(steps);
        let env = Env::new(b, &motion)
            .ok_or_else(|| KernelError::OperationFailed("The body's mesh doesn't close".into()))?;
        env.band(cell).map_err(KernelError::OperationFailed)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Axis, Kernel, Primitive, RigidStep, SolidMotion};
    use nalgebra::{Point3, Vector3};

    /// A block turned a quarter about one of its upright edges, off the grid's planes: the
    /// band's volume is the swept solid's (two half blocks and a quarter disc of the block's
    /// diagonal, 2570.796 mm³), nearer by a finer grid, and its triangles close.
    #[test]
    fn a_turned_block_by_its_band() {
        let mut k = crate::native::NativeKernel::default();
        let id = k
            .primitive(&Primitive::Box {
                min: Point3::new(0.37, 0.23, 0.11),
                max: Point3::new(10.37, 10.23, 10.11),
            })
            .unwrap()
            .bodies[0];
        let axis = Axis::new(Point3::new(0.37, 0.23, 0.0), Vector3::z());
        let motion = SolidMotion::rigid(vec![RigidStep::turn(
            axis,
            0.0,
            std::f64::consts::FRAC_PI_2,
        )]);
        let exact = 1000.0 + 500.0 * std::f64::consts::PI;
        let mut was = f64::INFINITY;
        for cell in [1.0, 0.5] {
            let band = k.sweep_band(id, &motion, cell).unwrap();
            let off = (band.volume - exact).abs() / exact;
            assert!(off < 0.02 * cell, "{} for {exact} at {cell}", band.volume);
            assert!(off < was, "no nearer at {cell}: {off} after {was}");
            was = off;
            // (Closed: every side of a triangle is another's, the other way.)
            let mut sides = std::collections::HashMap::new();
            let key = |p: &Point3<f64>| [p.x, p.y, p.z].map(|x| (x + 0.0).to_bits());
            for t in &band.triangles {
                for i in 0..3 {
                    *sides.entry((key(&t[i]), key(&t[(i + 1) % 3]))).or_insert(0) += 1;
                }
            }
            assert!(
                sides
                    .iter()
                    .all(|(s, n)| *n == 1 && sides.get(&(s.1, s.0)) == Some(&1))
            );
            // (A point the block passes through, one it never reaches.)
            let within = band.value(&Point3::new(-5.2, 9.3, 5.1));
            assert!(within.is_none_or(|v| v.0 < 0.0), "{within:?}");
            let beyond = band.value(&Point3::new(-9.93, 5.2, 5.1)).unwrap();
            assert!(beyond.0 > 0.0, "{beyond:?}");
        }
    }
}
