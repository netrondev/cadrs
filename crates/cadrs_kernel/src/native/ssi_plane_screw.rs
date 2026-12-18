//! A plane and a B-spline surface a steady screw swept ([`super::nurbs::ScrewSheet`]: a
//! straight sweep twisted evenly, a thread's flank), met by the screw's own form.
//!
//! The sheet is its first curve `C(u)` screwed: at turn φ a point `c` of it, from the axis's
//! origin `o`, goes to `o + R(φ)c + z·ℓφ`. A plane `n·(x − p₀) = 0` meets it where
//!
//! ```text
//! f(u, φ) = K + n_z·(c_z(u) + ℓφ) + n_⊥·R(φ)c_⊥(u) = a(u) + Bφ + A(u)·cos(φ + γ(u))
//! ```
//!
//! (`K = n·(o − p₀)`, `B = n_z ℓ`, `A = |n_⊥||c_⊥|`). Along φ at a fixed u that is a line plus a
//! sinusoid, monotone between the turns where `sin(φ + γ) = B/A`, so every root along it is
//! bracketed in closed form; along u at a fixed φ it is the first curve against the plane turned
//! back by φ, whose crossings the curve's own B-spline form gives. Both are found on the lines of
//! a grid over (u, φ), every crossing of each line, and joined cell by cell into the curves, which
//! the numeric fit then follows on both surfaces. Nothing is traced through space, where a fine
//! screw's turns lie closer together than a marcher's steps.

use super::math::*;
use super::ssi_numeric::Pt;
use super::surface::Surface;
use super::tol;

/// A grid line's step along the turn: a sixteenth of a turn, so a cell holds at most one of
/// the sinusoid's swings in φ.
const STEP: f64 = std::f64::consts::PI / 32.0;

/// Cells along u per span of the first curve.
const PER_SPAN: usize = 16;

/// The plane `b` and the screw's sheet `a` (`a`'s p-curve first) over `a`'s parameter box
/// `ua`, as polylines on both (each closed or not) for [`super::ssi::fit_curve`]. None where
/// `a` is no screw's sheet or `b` no plane, or the sheet strays from its screw.
pub(super) fn plane_screw(
    a: &Surface,
    ua: ((f64, f64), (f64, f64)),
    b: &Surface,
) -> Option<Vec<(Vec<Pt>, bool)>> {
    let (Surface::Nurbs(ns), Surface::Plane { f: pf }) = (a, b) else {
        return None;
    };
    let w = ns.screw?;
    if !(w.rate.abs() > tol::ANGULAR) {
        return None;
    }
    let z = w.z.normalize();
    let n = pf.x.cross(&pf.y).normalize();
    let ((ru0, ru1), (rv0, rv1)) = ns.range();
    let (u0, u1) = (ua.0.0.max(ru0), ua.0.1.min(ru1));
    let (v0, v1) = (ua.1.0.max(rv0), ua.1.1.min(rv1));
    if !(u1 > u0 && v1 > v0) {
        return None;
    }
    let first = ns.iso_v_curve(rv0);
    let nz = n.dot(&z);
    let perp = n - z * nz;
    let np = perp.norm();
    let e1 = if np > tol::ANGULAR {
        perp / np
    } else {
        any_perpendicular(&z).normalize()
    };
    let e2 = z.cross(&e1);
    let k0 = n.dot(&(w.o - pf.o));
    let bb = nz * w.lift;
    // (A point of the first curve: its height along the axis and its place across it.)
    let local = |u: f64| {
        let c = first.point(u) - w.o;
        (c.dot(&z), c.dot(&e1), c.dot(&e2))
    };
    let exact = |u: f64, phi: f64| {
        let (h, x, y) = local(u);
        let (s, c) = phi.sin_cos();
        w.o + z * (h + w.lift * phi) + e1 * (x * c - y * s) + e2 * (x * s + y * c)
    };
    // The sheet as its screw has it, or it is not taken as one.
    let size = {
        let mut b = Bbox::empty();
        for h in ns.cps.iter().flatten() {
            b.add(&P3::new(h.x / h.w, h.y / h.w, h.z / h.w));
        }
        b.diagonal().max(tol::point())
    };
    for (fu, fv) in [(0.25, 0.3), (0.5, 0.5), (0.75, 0.9)] {
        let (u, v) = (ru0 + (ru1 - ru0) * fu, rv0 + (rv1 - rv0) * fv);
        if (exact(u, w.rate * (v - rv0)) - ns.point(u, v)).norm()
            > tol::point().max(tol::REL * size)
        {
            return None;
        }
    }
    let f = |u: f64, phi: f64| {
        let (h, x, y) = local(u);
        k0 + nz * h + bb * phi + np * (x * phi.cos() - y * phi.sin())
    };
    let (pa, pb) = {
        let (x, y) = (w.rate * (v0 - rv0), w.rate * (v1 - rv0));
        (x.min(y), x.max(y))
    };
    let spans = first
        .knots
        .windows(2)
        .filter(|k| k[1] > k[0])
        .count()
        .max(1);
    let nu = PER_SPAN * spans;
    let nphi = (((pb - pa) / STEP).ceil() as usize).max(1);
    let us: Vec<f64> = (0..=nu)
        .map(|i| u0 + (u1 - u0) * i as f64 / nu as f64)
        .collect();
    let phis: Vec<f64> = (0..=nphi)
        .map(|j| pa + (pb - pa) * j as f64 / nphi as f64)
        .collect();
    // (A zero counts as above: every line and cell agrees on each node's side.)
    let side = |x: f64| x >= 0.0;
    let node: Vec<Vec<bool>> = us
        .iter()
        .map(|&u| phis.iter().map(|&p| side(f(u, p))).collect())
        .collect();
    // Every root along each line of constant u, in each cell's stretch of it.
    let mut along_phi: Vec<Vec<Vec<f64>>> = vec![vec![Vec::new(); nphi]; nu + 1];
    for (i, &u) in us.iter().enumerate() {
        let (h, x, y) = local(u);
        let amp = np * x.hypot(y);
        let gamma = y.atan2(x);
        let g = |p: f64| k0 + nz * h + bb * p + amp * (p + gamma).cos();
        // The stretch's ends, its nodes and the sinusoid's turns between them.
        let mut cuts: Vec<f64> = phis.clone();
        if amp > bb.abs() {
            let s = (bb / amp).asin();
            for base in [s - gamma, std::f64::consts::PI - s - gamma] {
                let k_lo = ((pa - base) / TAU).ceil() as i64;
                let k_hi = ((pb - base) / TAU).floor() as i64;
                cuts.extend((k_lo..=k_hi).map(|k| base + TAU * k as f64));
            }
        }
        cuts.sort_by(f64::total_cmp);
        cuts.dedup();
        for c in cuts.windows(2) {
            let (ga, gb) = (g(c[0]), g(c[1]));
            if side(ga) == side(gb) {
                continue;
            }
            let r = bisect(&g, c[0], c[1], ga);
            let j = (phis.partition_point(|p| *p <= r)).clamp(1, nphi) - 1;
            along_phi[i][j].push(r);
        }
    }
    // Every crossing along each line of constant φ: the first curve against the plane turned
    // back by φ (its normal `m`, through `q`).
    let mut along_u: Vec<Vec<Vec<f64>>> = vec![vec![Vec::new(); nu]; nphi + 1];
    for (j, &p) in phis.iter().enumerate() {
        let (s, c) = p.sin_cos();
        let m = z * nz + (e1 * c - e2 * s) * np;
        let q = w.o - m * (k0 + bb * p);
        let mut roots = super::classify::nurbs_plane_crossings(&first, &m, &q);
        roots.retain(|r| *r > u0 && *r < u1);
        roots.sort_by(f64::total_cmp);
        for r in roots {
            let i = (us.partition_point(|u| *u <= r)).clamp(1, nu) - 1;
            along_u[j][i].push(r);
        }
    }
    // Each line's stretch with as many crossings as its ends' sides call for (a touch the curve's
    // rule counted, or missed, is not one).
    for i in 0..=nu {
        for j in 0..nphi {
            fix_parity(
                &mut along_phi[i][j],
                node[i][j] != node[i][j + 1],
                phis[j],
                phis[j + 1],
                &|p| f(us[i], p),
            );
        }
    }
    for j in 0..=nphi {
        for i in 0..nu {
            fix_parity(
                &mut along_u[j][i],
                node[i][j] != node[i + 1][j],
                us[i],
                us[i + 1],
                &|u| f(u, phis[j]),
            );
        }
    }
    // A first curve that closes (a profile's loop): its ends' lines of constant u are one, so a
    // curve across the seam is one curve, not two meeting there (whose fits near the meeting can
    // run onto each other, where the profile's tangent runs along the turn and the sheet's
    // parameters stretch thousands of times).
    let seam = u0 == ru0
        && u1 == ru1
        && (first.point(u0) - first.point(u1)).norm() <= tol::point()
        && (0..nphi).all(|j| along_phi[0][j].len() == along_phi[nu][j].len());
    // A crossing: on a line of constant φ (`true`, its u) or of constant u (its φ), its line, its
    // stretch and its place in it.
    type Id = (bool, usize, usize, usize);
    let one = |id: Id| -> Id {
        match id {
            (false, line, j, k) if seam && line == nu => (false, 0, j, k),
            _ => id,
        }
    };
    let uv_of = |id: Id| -> (f64, f64) {
        let (on_u, line, stretch, k) = id;
        if on_u {
            (along_u[line][stretch][k], phis[line])
        } else {
            (us[line], along_phi[line][stretch][k])
        }
    };
    let mut links: std::collections::HashMap<Id, Vec<Id>> = std::collections::HashMap::new();
    for i in 0..nu {
        for j in 0..nphi {
            // Round the cell anticlockwise in (u, φ): its bottom, right, top and left sides,
            // each crossing with its place along the round (0 to 4).
            let mut round: Vec<(f64, Id)> = Vec::new();
            let bottom = &along_u[j][i];
            for (k, &r) in bottom.iter().enumerate() {
                round.push(((r - us[i]) / (us[i + 1] - us[i]), (true, j, i, k)));
            }
            for (k, &r) in along_phi[i + 1][j].iter().enumerate() {
                round.push((
                    1.0 + (r - phis[j]) / (phis[j + 1] - phis[j]),
                    (false, i + 1, j, k),
                ));
            }
            for (k, &r) in along_u[j + 1][i].iter().enumerate() {
                round.push((
                    2.0 + (us[i + 1] - r) / (us[i + 1] - us[i]),
                    (true, j + 1, i, k),
                ));
            }
            for (k, &r) in along_phi[i][j].iter().enumerate() {
                round.push((
                    3.0 + (phis[j + 1] - r) / (phis[j + 1] - phis[j]),
                    (false, i, j, k),
                ));
            }
            if round.len() < 2 {
                continue;
            }
            round.sort_by(|x, y| x.0.total_cmp(&y.0));
            // (Crossings come in pairs round a cell; where there are more than two, the pairing
            // that leaves the middle's side joined to the sides of its sign.)
            let at = |s: f64| -> (f64, f64) {
                let s = s.rem_euclid(4.0);
                let (du, dp) = (us[i + 1] - us[i], phis[j + 1] - phis[j]);
                match s as usize {
                    0 => (us[i] + du * s, phis[j]),
                    1 => (us[i + 1], phis[j] + dp * (s - 1.0)),
                    2 => (us[i + 1] - du * (s - 2.0), phis[j + 1]),
                    _ => (us[i], phis[j + 1] - dp * (s - 3.0)),
                }
            };
            let shift = if round.len() > 2 {
                let mid = side(f((us[i] + us[i + 1]) * 0.5, (phis[j] + phis[j + 1]) * 0.5));
                let (pu, pp) = at((round[0].0 + round[1].0) * 0.5);
                // Joining the first to the second cuts off the stretch between them: wanted
                // where that stretch is on the other side from the middle.
                usize::from(side(f(pu, pp)) == mid)
            } else {
                0
            };
            let m = round.len();
            for k in (0..m / 2).map(|k| 2 * k + shift) {
                let (x, y) = (one(round[k % m].1), one(round[(k + 1) % m].1));
                links.entry(x).or_default().push(y);
                links.entry(y).or_default().push(x);
            }
        }
    }
    // Chained into polylines: open from a crossing with one link (on the box's side), then the
    // loops.
    // (u kept continuous along a curve across the seam: it runs on past the range there, where
    // the sheet's B-spline goes on round the same first curve.)
    let period = u1 - u0;
    let point = |id: Id, prev: Option<f64>| -> Pt {
        let (mut u, phi) = uv_of(id);
        if let Some(q) = prev.filter(|_| seam) {
            u = [u - period, u, u + period]
                .into_iter()
                .min_by(|x, y| (x - q).abs().total_cmp(&(y - q).abs()))
                .unwrap_or(u);
        }
        let p = if u < u0 || u > u1 {
            exact(u - period * ((u - u0) / period).floor(), phi)
        } else {
            exact(u, phi)
        };
        let l = pf.local(&p);
        Pt {
            p,
            a: (u, rv0 + phi / w.rate),
            b: (l.x, l.y),
        }
    };
    let points = |chain: Vec<Id>| -> Vec<Pt> {
        let mut prev: Option<f64> = None;
        chain
            .into_iter()
            .map(|id| {
                let q = point(id, prev);
                prev = Some(q.a.0);
                q
            })
            .collect()
    };
    let mut ids: Vec<Id> = links.keys().copied().collect();
    ids.sort();
    let mut used: std::collections::HashSet<Id> = std::collections::HashSet::new();
    let mut out = Vec::new();
    let walk = |start: Id, used: &mut std::collections::HashSet<Id>| -> (Vec<Pt>, bool) {
        let mut chain = vec![start];
        used.insert(start);
        let mut at = start;
        loop {
            let next = links[&at].iter().copied().find(|x| !used.contains(x));
            match next {
                Some(x) => {
                    used.insert(x);
                    chain.push(x);
                    at = x;
                }
                None => {
                    let closed = chain.len() > 2 && links[&at].contains(&start);
                    return (points(chain), closed);
                }
            }
        }
    };
    for &id in &ids {
        if !used.contains(&id) && links[&id].len() == 1 {
            out.push(walk(id, &mut used));
        }
    }
    for &id in &ids {
        if !used.contains(&id) {
            out.push(walk(id, &mut used));
        }
    }
    out.retain(|(c, _)| c.len() >= 2);
    if crate::native::env_flag!("CADRS_SSI_DEBUG") {
        eprintln!(
            "plane × screw: {nu} × {nphi} cells, {} polylines",
            out.len()
        );
        for (c, closed) in &out {
            let jump = c
                .windows(2)
                .map(|x| (x[1].p - x[0].p).norm())
                .fold(0.0f64, f64::max);
            eprintln!(
                "  {} points, closed {closed}, uv {:?} .. {:?}, longest step {jump:.3e}",
                c.len(),
                c[0].a,
                c[c.len() - 1].a
            );
        }
    }
    Some(out)
}

/// The root of `g` in `(lo, hi)`, its value at `lo` `glo` and at `hi` of the other side, to
/// rounding.
fn bisect(g: &dyn Fn(f64) -> f64, mut lo: f64, mut hi: f64, glo: f64) -> f64 {
    let below = glo >= 0.0;
    for _ in 0..200 {
        let m = 0.5 * (lo + hi);
        if m <= lo || m >= hi {
            break;
        }
        if (g(m) >= 0.0) == below {
            lo = m;
        } else {
            hi = m;
        }
    }
    0.5 * (lo + hi)
}

/// A stretch's crossings made as many as its ends' sides call for: one where they differ and
/// none were found (by bisection), the one nearest an end dropped where they agree and one was.
fn fix_parity(roots: &mut Vec<f64>, differ: bool, lo: f64, hi: f64, g: &dyn Fn(f64) -> f64) {
    if (roots.len() % 2 == 1) == differ {
        return;
    }
    if roots.is_empty() {
        roots.push(bisect(g, lo, hi, g(lo)));
        return;
    }
    let k = (0..roots.len())
        .min_by(|&x, &y| {
            let d = |r: f64| (r - lo).min(hi - r);
            d(roots[x]).total_cmp(&d(roots[y]))
        })
        .unwrap_or(0);
    roots.remove(k);
}
