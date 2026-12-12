//! Where the cells of a sweep's contact set cross, found by halving.
//!
//! A cell's sheet over its box is halved into patches, each held by a box in space. Two
//! patches are searched together ([`super::proved::search`]): the pair is dropped where a
//! bound shows it holds no crease of the sweep, kept where its flat stand-ins cross at a
//! point the body holds within itself at no instant, which starts a crossing's trace, and
//! halved otherwise, down to the fit. The bounds: the patches' boxes are apart; a plane parts
//! them; they lie side by side in one sheet that does not fold between them; the body holds
//! one of them within itself whole. A pair is dropped by a bound only, so every crease above
//! the fit is in a pair kept (`lean/Sweep/Search.lean`: `search_complete`,
//! `crossings_found`, `disjoint_of_boxes`, `disjoint_of_buried`, `injOn_of_slope_near`).
//!
//! Whether the body holds a patch is a walk through the whole motion, so the search asks it
//! as seldom as the proofs allow (`lean/Sweep/Prune.lean`). The body's mesh answers for the
//! body, deeper by its error (`HeldDeeper.of_standIn`). One answer stands for all the ball
//! it clears, about a patch's middle or about the point two patches cross at
//! (`disjoint_of_heldDeeper`), and for no wider ball (`ball_widest`). The walk strides over
//! the instants an answer rules out (`no_hold_near`), no farther (`stride_longest`), and
//! starts at the instant that held the pair's last answer. A patch is made and asked once,
//! for every pair it is searched in; a bound that clears more costs the search no box
//! (`visits_mono`).

use super::super::bvh::Bvh;
use super::super::surface::Surface;
use super::proved::search;
use super::*;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, Weak};

/// A start of a crossing's trace: where on the first cell's box it was found, the other
/// cell, the crossing's point in each cell's parameters and in space.
pub(super) type Start = (P2, usize, P2, P2, P3);

/// How many times a cell's box is halved before another cell is looked at: so far down a
/// patch's box holds the boxes of those it is halved into.
const HALVINGS: usize = 6;
/// A patch lies flat that strays from its triangles by no more than this share of its
/// length: its normals turn by a quarter of a radian at most.
const FLAT: f64 = 1.0 / 64.0;
/// How many times a patch is halved at most: a guard, the fit stops it long before.
const DEEPEST: usize = 48;
/// How deep a pair of patches is searched at most: each halved [`DEEPEST`] times, and a
/// patch against itself as many.
const FUEL: usize = 3 * DEEPEST + 1;
/// How deep a pair is searched in one run ([`Cells::run`]).
const TOP: usize = 8;
/// How many chords stand in for an edge where a point is asked whether it is on it.
const CHORDS: usize = 64;
/// The sine of the least angle between two flat patches along one edge at which they are
/// taken to meet at an angle: twice what a flat patch's own normals turn by.
const CREASE: f64 = 0.5;
/// How many stretches an edge two cells share is told by.
const STRETCHES: usize = 32;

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

/// (qf, qg) moved the least onto the two surfaces' crossing; their common point.
pub(super) fn onto(sf: &Surface, sg: &Surface, qf: &mut P2, qg: &mut P2, close: f64) -> Option<P3> {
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

/// The sine of the angle under which two sheets touch, and have no crossing to follow: where
/// two sheets each off its contact by the fit have their crossing a twentieth of a step or
/// more off the contacts' own. (The fit and the step are both a part of the body's size, so
/// this is of every size.) Do not go by how near both a point is solved to instead: at a
/// hundredth of this the search followed the sheets' errors, and the box never ended.
pub(super) fn touching() -> f64 {
    static SET: OnceLock<Option<f64>> = OnceLock::new();
    SET.get_or_init(|| std::env::var("CADRS_SWEEP_TOUCH").ok()?.parse().ok())
        .unwrap_or(20.0 * tol::REL_CONFUSION / super::contact::COVER_STEP)
}

/// The least of those sines a crossing is looked for at: where a point solved onto both
/// sheets may be a fiftieth of a step along them from their crossing. Only about what did
/// not close at [`touching`].
pub(super) fn flattest() -> f64 {
    0.5 * tol::REL_CONFUSION / super::contact::COVER_STEP
}

/// The crossing's direction at a point of it, none where the surfaces touch.
pub(super) fn along(sf: &Surface, sg: &Surface, qf: &P2, qg: &P2) -> Option<V3> {
    along_over(touching(), sf, sg, qf, qg)
}

/// [`along`], two sheets that meet at less than the sine `flat` taken to touch.
pub(super) fn along_over(flat: f64, sf: &Surface, sg: &Surface, qf: &P2, qg: &P2) -> Option<V3> {
    let n = |s: &Surface, q: &P2| {
        let (_, su, sv) = s.d1(q.x, q.y);
        su.cross(&sv).try_normalize(tol::TINY)
    };
    let t = n(sf, qf)?.cross(&n(sg, qg)?);
    (t.norm() > flat).then(|| t.normalize())
}

/// Whether two points of one sheet's parameters are the same point of it, as near as a
/// solve to `close` tells.
pub(super) fn same(s: &Surface, qa: &P2, qz: &P2, close: f64) -> bool {
    let (_, su, sv) = s.d1(qa.x, qa.y);
    (qa.x - qz.x).abs() * su.norm() + (qa.y - qz.y).abs() * sv.norm() <= 64.0 * close
}

/// Whether one sheet's two layers have come together: the sheet between its two points
/// lies within `reach` of `p`, where both are.
pub(super) fn one(s: &Surface, qa: &P2, qz: &P2, p: &P3, reach: f64) -> bool {
    [0.25, 0.5, 0.75].iter().all(|w| {
        let q = qa + (qz - qa) * *w;
        (s.eval(q.x, q.y) - p).norm() <= reach
    })
}

/// How far p is from the segment a to z.
fn off(p: &P3, a: &P3, z: &P3) -> f64 {
    let d = z - a;
    let l = d.norm_squared();
    let s = if l < tol::TINY {
        0.0
    } else {
        ((p - a).dot(&d) / l).clamp(0.0, 1.0)
    };
    (a + d * s - p).norm()
}

/// Whether the segment a to z has a point in the rectangle.
fn clips(a: &P2, z: &P2, lo: &P2, hi: &P2) -> bool {
    let d = z - a;
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for k in 0..2 {
        if d[k].abs() <= f64::MIN_POSITIVE {
            if a[k] < lo[k] || a[k] > hi[k] {
                return false;
            }
        } else {
            let (x, y) = ((lo[k] - a[k]) / d[k], (hi[k] - a[k]) / d[k]);
            from = from.max(x.min(y));
            to = to.min(x.max(y));
            if from > to {
                return false;
            }
        }
    }
    true
}

/// Whether the rectangle holds a point of the cell, and if so whether the cell's outline
/// passes through it.
fn meets(polys: &[Vec<P2>], lo: &P2, hi: &P2) -> Option<bool> {
    let rim = polys
        .iter()
        .any(|poly| (0..poly.len()).any(|k| clips(&poly[k], &poly[(k + 1) % poly.len()], lo, hi)));
    (rim || within(polys, &nalgebra::center(lo, hi))).then_some(rim)
}

/// Where the segment a to z passes through the triangle: how far along it, and the point's
/// weights of the triangle's corners.
fn pierces(a: &P3, z: &P3, t: [&P3; 3]) -> Option<(f64, [f64; 3])> {
    let (d, e1, e2) = (z - a, t[1] - t[0], t[2] - t[0]);
    let h = d.cross(&e2);
    let det = e1.dot(&h);
    if det.abs() <= f64::MIN_POSITIVE {
        return None;
    }
    let s = a - t[0];
    let u = s.dot(&h) / det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(&e1);
    let v = d.dot(&q) / det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let at = e2.dot(&q) / det;
    (0.0..=1.0)
        .contains(&at)
        .then_some((at, [1.0 - u - v, u, v]))
}

/// A cell's sheet over a rectangle of its parameters.
#[derive(Clone)]
struct Patch {
    lo: P2,
    hi: P2,
    /// Its points at the corners, the sides' middles and the centre, row by row of v.
    at: [P3; 9],
    /// How open its contact is at the corners and the centre, as far as [`Patch::folded`]
    /// had to ask.
    theta: [Theta; 5],
    /// How far the sheet strays from the eight triangles between its points, at most:
    /// twice what its points' second differences say.
    stray: f64,
    bb: Bbox,
    /// Whether the cell's outline passes through it.
    rim: bool,
    depth: usize,
    /// The way it faces, where each of its eight triangles faces within a sixth of a turn
    /// of that: a patch that folds over, or narrows to a line, faces no one way.
    faces: Option<V3>,
    /// What a walk through the motion told of it, once made ([`Cells::buried`]).
    held: OnceLock<Asked>,
    /// What the samples asked of it without a walk told.
    kept: Kept,
}

/// How open a cell's contact is at a point of a patch: told (None where the cell does not
/// say), or not asked yet, with the cell's parameters to ask at.
#[derive(Clone, Copy)]
enum Theta {
    At(P2),
    Told(Option<f64>),
}

/// What a patch asked of the samples last given it ([`Cells::buried`]): a sample and
/// whether the body held the patch whole at it, or [`Kept::NONE`].
struct Kept([std::sync::atomic::AtomicU32; 4]);

impl Kept {
    const NONE: u32 = u32::MAX;

    fn new() -> Self {
        Kept([const { std::sync::atomic::AtomicU32::new(Kept::NONE) }; 4])
    }

    /// Whether the body held the patch at sample k, where that was asked.
    fn get(&self, k: usize) -> Option<bool> {
        self.0.iter().find_map(|slot| {
            let x = slot.load(std::sync::atomic::Ordering::Relaxed);
            (x != Kept::NONE && (x >> 1) as usize == k).then_some(x & 1 == 1)
        })
    }

    fn set(&self, k: usize, held: bool) {
        if k >= (Kept::NONE >> 1) as usize {
            return;
        }
        let x = (k as u32) << 1 | u32::from(held);
        // (The first slot free, else the one the sample falls on.)
        let slot = self
            .0
            .iter()
            .find(|slot| slot.load(std::sync::atomic::Ordering::Relaxed) == Kept::NONE)
            .unwrap_or(&self.0[k % self.0.len()]);
        slot.store(x, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Clone for Kept {
    fn clone(&self) -> Self {
        Kept::new()
    }
}

/// The eight triangles between a patch's nine points, each the way round the patch is.
const TRIANGLES: [[usize; 3]; 8] = [
    [0, 1, 4],
    [0, 4, 3],
    [1, 2, 5],
    [1, 5, 4],
    [3, 4, 7],
    [3, 7, 6],
    [4, 5, 8],
    [4, 8, 7],
];

impl Patch {
    /// The parameters of its k-th point.
    fn q(&self, k: usize) -> P2 {
        let d = self.hi - self.lo;
        P2::new(
            self.lo.x + 0.5 * d.x * (k % 3) as f64,
            self.lo.y + 0.5 * d.y * (k / 3) as f64,
        )
    }

    /// Its length: the longer of its diagonals.
    fn span(&self) -> f64 {
        (self.at[8] - self.at[0])
            .norm()
            .max((self.at[6] - self.at[2]).norm())
    }

    fn flat(&self, fit: f64) -> bool {
        self.stray <= (FLAT * self.span()).max(fit)
    }

    /// Whether it is halved no more: its triangles are the sheet, within the fit.
    fn fine(&self, fit: f64) -> bool {
        self.stray <= fit || self.depth >= DEEPEST
    }

    /// The way it faces, by its parameters.
    fn normal(&self) -> Option<V3> {
        (self.at[8] - self.at[0])
            .cross(&(self.at[6] - self.at[2]))
            .try_normalize(tol::TINY)
    }

    /// [`Patch::faces`].
    fn facing(&self) -> Option<V3> {
        let n = self.normal()?;
        TRIANGLES
            .iter()
            .all(|t| {
                (self.at[t[1]] - self.at[t[0]])
                    .cross(&(self.at[t[2]] - self.at[t[0]]))
                    .try_normalize(tol::TINY)
                    .is_some_and(|of| of.dot(&n) > CREASE)
            })
            .then_some(n)
    }

    /// Whether it lies flat and faces one way: its sheet is then one to one over it, and
    /// over it and such a patch beside it that faces the same way
    /// (`lean/Sweep/Search.lean`, `injOn_of_slope_near`).
    fn plain(&self, fit: f64) -> Option<V3> {
        self.faces.filter(|_| self.flat(fit))
    }

    /// Whether its contact is folded in all over it: the body then holds it within itself
    /// (`lean/Sweep/Contact.lean`, `buried_of_folded`). `theta` is asked of a point only
    /// while those before it are below zero: one that is not tells the answer
    /// (`lean/Sweep/Prune.lean`, `not_folded_of_nonneg`).
    fn folded(&mut self, theta: impl Fn(&P2) -> Option<f64>) -> bool {
        let mut told = [0.0; 5];
        for (t, x) in told.iter_mut().zip(&mut self.theta) {
            let known = match *x {
                Theta::Told(known) => known,
                Theta::At(q) => {
                    let known = theta(&q);
                    *x = Theta::Told(known);
                    known
                }
            };
            match known {
                Some(known) if known < 0.0 => *t = known,
                _ => return false,
            }
        }
        // (Between its corners it bends by twice what its centre is off their mean.)
        let bend = 2.0 * (told[4] - 0.25 * (told[0] + told[1] + told[2] + told[3])).abs();
        told.iter().copied().fold(f64::NEG_INFINITY, f64::max) + bend < 0.0
    }

    /// Whether q is a point of its rectangle, or within a quarter of its size of that.
    fn holds(&self, q: &P2) -> bool {
        (0..2).all(|k| {
            let slack = 0.25 * (self.hi[k] - self.lo[k]);
            self.lo[k] - slack <= q[k] && q[k] <= self.hi[k] + slack
        })
    }

    /// Whether q is a point of its rectangle an eighth of its size or more from its sides.
    fn well_in(&self, q: &P2) -> bool {
        (0..2).all(|k| {
            let margin = 0.125 * (self.hi[k] - self.lo[k]);
            self.lo[k] + margin <= q[k] && q[k] <= self.hi[k] - margin
        })
    }

    /// Whether a plane across this patch's sheet, through one of its sides, has every point
    /// of this patch on one side of it and every point of `o` beyond it: the two then
    /// share no point (`lean/Sweep/Prune.lean`, `disjoint_of_side`). What [`Patch::parts`]
    /// cannot tell of two patches that lie side by side in one surface, as two of a sheet
    /// sheared long and thin do with their boxes through one another (a thread's edge
    /// swept nearly along itself: four hundred million such pairs halved to the fit).
    fn aside(&self, o: &Patch) -> bool {
        let Some(n) = self.normal() else {
            return false;
        };
        const SIDES: [(usize, usize); 4] = [(0, 2), (2, 8), (8, 6), (6, 0)];
        SIDES.iter().any(|&(from, to)| {
            let Some(across) = (self.at[to] - self.at[from])
                .cross(&n)
                .try_normalize(tol::TINY)
            else {
                return false;
            };
            let off = |p: &P3| (p - self.at[from]).dot(&across);
            let range = |x: &Patch| {
                x.at.iter()
                    .map(off)
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), d| {
                        (lo.min(d), hi.max(d))
                    })
            };
            let ((lo, hi), (olo, ohi)) = (range(self), range(o));
            olo - o.stray > hi + self.stray || ohi + o.stray < lo - self.stray
        })
    }

    /// Whether every point of `o` lies beyond this patch's sheet, on one side of the plane
    /// through its middle.
    fn parts(&self, o: &Patch) -> bool {
        let Some(n) = self.normal() else {
            return false;
        };
        let off = |p: &P3| (p - self.at[4]).dot(&n);
        let thick = self.at.iter().map(|p| off(p).abs()).fold(0.0, f64::max) + self.stray;
        let (lo, hi) =
            o.at.iter()
                .map(off)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), d| {
                    (lo.min(d), hi.max(d))
                });
        lo - o.stray > thick || hi + o.stray < -thick
    }

    /// Where its triangles and `o`'s pass through one another, in each one's parameters:
    /// the middle of all such points.
    fn pierced(&self, o: &Patch) -> Option<(P2, P2)> {
        let (mut qa, mut qz, mut n) = (V2::zeros(), V2::zeros(), 0.0);
        let corners = |p: &Patch, t: &[usize; 3]| [p.q(t[0]), p.q(t[1]), p.q(t[2])];
        // Which side of each triangle's plane the other patch's points lie on, where
        // clear of it: a triangle wholly on one side of another's plane has no point in
        // that one (`lean/Sweep/Prune.lean`, `disjoint_of_side`), so no side of either
        // passes through the other.
        let big = self
            .at
            .iter()
            .chain(&o.at)
            .map(|p| p.coords.amax())
            .fold(1.0, f64::max);
        let sides = |x: &Patch, y: &Patch| -> [[i8; 9]; 8] {
            TRIANGLES.map(|t| {
                let normal = (x.at[t[1]] - x.at[t[0]]).cross(&(x.at[t[2]] - x.at[t[0]]));
                // (The proof is of exact numbers; this margin is for the rounding of
                // these, and the proof does not cover it.)
                let clear = 10.0 * tol::REL_FINE * big * normal.norm();
                y.at.map(|p| {
                    let h = (p - x.at[t[0]]).dot(&normal);
                    i8::from(h > clear) - i8::from(h < -clear)
                })
            })
        };
        let (of_a, of_z) = (sides(self, o), sides(o, self));
        let aside = |s: &[i8; 9], t: &[usize; 3]| {
            let sum = s[t[0]] + s[t[1]] + s[t[2]];
            sum == 3 || sum == -3
        };
        for (ia, ta) in TRIANGLES.iter().enumerate() {
            for (iz, tz) in TRIANGLES.iter().enumerate() {
                if aside(&of_a[ia], tz) || aside(&of_z[iz], ta) {
                    continue;
                }
                // (Each one's sides through the other.)
                for (x, tx, y, ty, swap) in [(self, ta, o, tz, false), (o, tz, self, ta, true)] {
                    let (cx, cy) = (corners(x, tx), corners(y, ty));
                    for k in 0..3 {
                        let (i, j) = (tx[k], tx[(k + 1) % 3]);
                        let hit = pierces(
                            &x.at[i],
                            &x.at[j],
                            [&y.at[ty[0]], &y.at[ty[1]], &y.at[ty[2]]],
                        );
                        let Some((s, w)) = hit else {
                            continue;
                        };
                        let on = cx[k].coords + (cx[(k + 1) % 3] - cx[k]) * s;
                        let in_ = cy[0].coords * w[0] + cy[1].coords * w[1] + cy[2].coords * w[2];
                        let (a, z) = if swap { (in_, on) } else { (on, in_) };
                        qa += a;
                        qz += z;
                        n += 1.0;
                    }
                }
            }
        }
        (n > 0.0).then(|| (P2::from(qa / n), P2::from(qz / n)))
    }
}

/// A patch of a cell's tree, and the two it is halved into, where they hold a point of the
/// cell.
struct Node {
    patch: Patch,
    /// Its halves in the tree's top, [`HALVINGS`] deep: the tree's own.
    top: OnceLock<[Option<Arc<Node>>; 2]>,
    /// Its halves below that, once made: each lives as long as a pair searched or
    /// [`Lately`] holds it, and is made again when next asked for. (Every cell's whole
    /// tree is too much to keep.)
    lent: Mutex<Option<[Option<Weak<Node>>; 2]>>,
}

impl Node {
    fn of(patch: Patch) -> Self {
        Node {
            patch,
            top: OnceLock::new(),
            lent: Mutex::new(None),
        }
    }
}

/// The patches made lately below the trees' tops, held so that the pairs searched next find
/// them made: as many as [`LATELY`] to a part, a part let go whole when it is full.
struct Lately {
    parts: Vec<Mutex<Vec<Arc<Node>>>>,
}

/// How many patches each of [`Lately`]'s parts holds at most, and how many parts there are:
/// a patch is half a kilobyte, so about a gigabyte in all.
const LATELY: (usize, usize) = (1 << 15, 64);

impl Default for Lately {
    fn default() -> Self {
        Lately {
            parts: (0..LATELY.1).map(|_| Mutex::new(Vec::new())).collect(),
        }
    }
}

impl Lately {
    /// Holds a cell's patches just made.
    fn hold(&self, cell: usize, kids: &[Option<Arc<Node>>; 2]) {
        let mut part = self.parts[cell % LATELY.1]
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if part.len() >= LATELY.0 {
            part.clear();
        }
        part.extend(kids.iter().flatten().cloned());
    }
}

/// An edge two cells share, or one cell runs along twice: points along it in each one's
/// parameters and in space.
struct Joint {
    at: Vec<(P2, P2, P3)>,
}

/// How two patches lie in their sheets.
enum Touch {
    /// Apart.
    No,
    /// Side by side in one cell's parameters.
    Same,
    /// Along an edge their cells share, which passes on through both: a point of it and
    /// its way there.
    Along(P3, V3),
    /// At an end of such an edge.
    End,
}

/// What two flat patches tell of their sheets.
enum Found {
    Start(Start),
    /// They do not cross.
    Apart,
    /// Not told at this size: the sheets touch, or are one, as near as the patches lie
    /// flat. Halved to the fit.
    Shape,
    /// They cross where a contact is folded in, past a cell's outline, or where the body
    /// holds the crossing within itself: the cells may cross elsewhere in the patches.
    /// Halved to the vertex tolerance.
    Place,
}

/// A patch of a cell: the cell, and the patch's place in the cell's tree.
type Part = (usize, Arc<Node>);

/// How deep the body holds a point within itself, and the instant it does so at.
pub(super) type Held = (f64, Option<f64>);

/// The sample of the motion at which the body holds a point within itself deeper than was
/// asked, and the sample at which it holds it deepest of those looked at.
pub(super) type Asked = (Option<usize>, Option<usize>);

/// How deep the body holds a point within itself, deeper than a depth asked and at a
/// sample of the motion to start from ([`Cells::depth`]).
pub(super) type DepthOf<'a> = dyn Fn(&P3, f64, Option<usize>, bool) -> Asked + Sync + 'a;

/// How deep the body holds the crossing of two cells at a point ([`Cells::sunk`]).
pub(super) type SunkOf<'a> = dyn Fn(usize, usize, &P2, &P2, &P3, Option<f64>) -> Held + Sync + 'a;

/// A patch's halves' boxes, each half's points as (the half's, the patch's), and its thetas.
type Halves = (
    [(P2, P2); 2],
    [[(usize, usize); 6]; 2],
    [[(usize, usize); 2]; 2],
);

/// The sample at which the body last held a patch of each cell, in one pair of cells' search.
type Hints = RefCell<HashMap<usize, usize>>;

/// The sample of the motion nearest an instant, and a sample's instant.
fn sample_at(t: f64) -> usize {
    (t * SAMPLES as f64).round() as usize
}

fn instant_of(k: usize) -> f64 {
    k as f64 / SAMPLES as f64
}

/// What the search does with a pair of patches.
enum Told {
    /// No crease of the sweep in it.
    Apart,
    /// A crossing's start in it.
    Start(Start),
    /// Not told at the least size.
    Floor,
    /// Halved: whether the first patch (else the second).
    Halve(bool),
}

/// Two patches searched together for their sheets' crossing, or one for its sheet's
/// crossing with itself.
struct Pair {
    a: Part,
    b: Option<Part>,
    told: OnceCell<Told>,
    /// The instant at which the body held the last point asked of the pair or of those it was
    /// halved from: the first asked of the next. (The instant, not the sample nearest it: a
    /// body passes over a point beside its own sheets in far less than from one to the next.)
    hint: Cell<Option<f64>>,
}

impl Pair {
    fn of(a: Part, b: Option<Part>, hint: Option<f64>) -> Self {
        Pair {
            a,
            b,
            told: OnceCell::new(),
            hint: Cell::new(hint),
        }
    }
}

/// What the halving came to, for `CADRS_SWEEP_DEBUG`.
#[derive(Clone, Copy, Default, Debug)]
pub(super) struct Tally {
    /// Pairs of patches whose boxes met.
    pub pairs: usize,
    /// Of those, pairs side by side in one sheet that does not fold between them, or that
    /// meet at an angle along their cells' edge.
    pub beside: usize,
    /// Pairs of flat patches looked at.
    pub flat: usize,
    /// Of those, parted by a plane.
    pub parted: usize,
    /// Pairs with a patch the body holds within itself whole.
    pub buried: usize,
    /// Patches asked whether the body holds them so, those it does, those asked by a walk
    /// through the whole motion, and the seconds the asking took.
    pub asked: usize,
    pub held: usize,
    pub walked: usize,
    /// Samples asked of a patch that it had not been asked before.
    pub fresh: usize,
    pub asking: f64,
    /// Crossings' points asked how deep the body holds them, and the seconds that took.
    pub sunk: usize,
    pub sinking: f64,
    /// Pairs not told at the fit: their sheets touch there, or are one.
    pub touching: usize,
    /// Patches made below the first [`HALVINGS`] of the cells' trees.
    pub made: usize,
    /// Flat pairs by what their crossing told: a patch folds over; their stand-ins do not
    /// cross; no point on both sheets; one point, a joint, a touch or an outline; a point
    /// out of the patches; out of an outline; on a folded contact; one the body holds.
    pub why: [usize; 8],
    /// Pairs not told at the fit whose crossing has a place, and those with none.
    pub floors: [usize; 2],
}

impl Tally {
    fn add(&mut self, o: &Tally) {
        self.pairs += o.pairs;
        self.beside += o.beside;
        self.flat += o.flat;
        self.parted += o.parted;
        self.buried += o.buried;
        self.asked += o.asked;
        self.held += o.held;
        self.walked += o.walked;
        self.fresh += o.fresh;
        self.asking += o.asking;
        self.sunk += o.sunk;
        self.sinking += o.sinking;
        self.touching += o.touching;
        self.made += o.made;
        for (w, o) in self.why.iter_mut().zip(o.why) {
            *w += o;
        }
        for (w, o) in self.floors.iter_mut().zip(o.floors) {
            *w += o;
        }
    }
}

/// A contact set's cells, for their crossings.
pub(super) struct Cells<'a> {
    pub shell: &'a Body,
    /// Each cell's outline in its parameters.
    pub polys: &'a [Vec<Vec<P2>>],
    /// The outlines' boxes.
    pub boxes: &'a [(P2, P2)],
    /// The cells looked at.
    pub live: &'a [bool],
    /// Only pairs both of these cells, where given.
    pub among: Option<&'a std::collections::HashSet<usize>>,
    /// The sine of the angle under which two cells touch ([`touching`]).
    pub flat: f64,
    /// How open a cell's contact is at a point of it: above zero where the body comes to
    /// the point and leaves, below where it has folded in, None where not told.
    pub theta: &'a (dyn Fn(usize, &P2) -> Option<f64> + Sync),
    /// A sample of the motion at which the body holds a point within itself deeper than a
    /// depth: the sample given, or with `true` one found by a walk through the motion. All
    /// within that depth of the point is held then too, and holds no crease
    /// (`lean/Sweep/Prune.lean`, `disjoint_of_heldDeeper`).
    pub depth: &'a DepthOf<'a>,
    /// How deep the body holds a point of two cells' crossing within itself, given in each
    /// one's parameters, apart from the instants at which the two touch it there, and the
    /// sample it does so at: zero on a crease. What the sample given holds is deep enough.
    pub sunk: &'a SunkOf<'a>,
    /// Each cell's edges.
    pub face_edges: &'a [Vec<usize>],
    /// Each edge's chords and how far it strays from them, once asked for.
    pub lines: &'a [OnceLock<(Vec<P3>, f64)>],
    /// For `CADRS_SWEEP_DEBUG`: how many pairs of each two cells were not told at the fit.
    pub floors: Option<&'a std::sync::Mutex<HashMap<(usize, usize), usize>>>,
    pub fit: f64,
    pub close: f64,
    pub vtol: f64,
}

impl Cells<'_> {
    fn surf(&self, c: usize) -> &Surface {
        &self.shell.faces[c].surf
    }

    /// The cell's sheet over a rectangle: None where that holds no point of the cell, its
    /// contact is folded in all over it, or a point of it is no number. `known` are its
    /// points and thetas already told.
    fn patch(
        &self,
        c: usize,
        (lo, hi): (P2, P2),
        depth: usize,
        whole: bool,
        known: ([Option<P3>; 9], [Option<Theta>; 5]),
    ) -> Option<Patch> {
        let rim = if whole {
            false
        } else {
            meets(&self.polys[c], &lo, &hi)?
        };
        let mut p = Patch {
            lo,
            hi,
            at: [P3::origin(); 9],
            theta: [Theta::Told(None); 5],
            stray: 0.0,
            bb: Bbox::empty(),
            rim,
            depth,
            faces: None,
            held: OnceLock::new(),
            kept: Kept::new(),
        };
        let s = self.surf(c);
        for k in 0..9 {
            p.at[k] = known.0[k].unwrap_or_else(|| {
                let q = p.q(k);
                s.eval(q.x, q.y)
            });
            if !p.at[k].coords.iter().all(|x| x.is_finite()) {
                return None;
            }
            p.bb.add(&p.at[k]);
        }
        for (k, at) in [0, 2, 6, 8, 4].into_iter().enumerate() {
            p.theta[k] = known.1[k].unwrap_or_else(|| Theta::At(p.q(at)));
        }
        // (Only within the cell: past its outline the contact is not the cell's.)
        if !rim && p.folded(|q| (self.theta)(c, q)) {
            return None;
        }
        let bend = |a: usize, m: usize, z: usize| {
            (p.at[a].coords + p.at[z].coords - p.at[m].coords * 2.0).norm()
        };
        let along_u = (0..3)
            .map(|j| bend(3 * j, 3 * j + 1, 3 * j + 2))
            .fold(0.0, f64::max);
        let along_v = (0..3).map(|i| bend(i, 3 + i, 6 + i)).fold(0.0, f64::max);
        let twist = (p.at[0].coords + p.at[8].coords - p.at[2].coords - p.at[6].coords).norm();
        p.stray = 0.25 * (along_u + along_v) + 0.125 * twist;
        p.bb = p.bb.grow(p.stray);
        p.faces = p.facing();
        Some(p)
    }

    /// A patch's two halves, across its longer way in space.
    fn halves(&self, c: usize, p: &Patch) -> [Option<Patch>; 2] {
        let by_u = (p.at[5] - p.at[3]).norm() >= (p.at[7] - p.at[1]).norm();
        let mid = nalgebra::center(&p.lo, &p.hi);
        // Each half's points and thetas the patch has: (the half's, the patch's).
        let (boxes, points, thetas): Halves = if by_u {
            (
                [
                    (p.lo, P2::new(mid.x, p.hi.y)),
                    (P2::new(mid.x, p.lo.y), p.hi),
                ],
                [
                    [(0, 0), (2, 1), (3, 3), (5, 4), (6, 6), (8, 7)],
                    [(0, 1), (2, 2), (3, 4), (5, 5), (6, 7), (8, 8)],
                ],
                [[(0, 0), (2, 2)], [(1, 1), (3, 3)]],
            )
        } else {
            (
                [
                    (p.lo, P2::new(p.hi.x, mid.y)),
                    (P2::new(p.lo.x, mid.y), p.hi),
                ],
                [
                    [(0, 0), (1, 1), (2, 2), (6, 3), (7, 4), (8, 5)],
                    [(0, 3), (1, 4), (2, 5), (6, 6), (7, 7), (8, 8)],
                ],
                [[(0, 0), (1, 1)], [(2, 2), (3, 3)]],
            )
        };
        // (The thetas at the two points where the cut meets the patch's sides: asked at
        // the patch's own points, and what the first half asked told the second.)
        let (a, z) = if by_u { (1, 7) } else { (3, 5) };
        let mut cut = [Theta::At(p.q(a)), Theta::At(p.q(z))];
        let cut_at: [[usize; 2]; 2] = if by_u {
            [[1, 3], [0, 2]]
        } else {
            [[2, 3], [0, 1]]
        };
        [0, 1].map(|half| {
            let mut known: ([Option<P3>; 9], [Option<Theta>; 5]) = ([None; 9], [None; 5]);
            for (mine, theirs) in points[half] {
                known.0[mine] = Some(p.at[theirs]);
            }
            for (mine, theirs) in thetas[half] {
                known.1[mine] = Some(p.theta[theirs]);
            }
            for (k, mine) in cut_at[half].into_iter().enumerate() {
                known.1[mine] = Some(cut[k]);
            }
            let made = self.patch(c, boxes[half], p.depth + 1, !p.rim, known);
            if let Some(made) = &made {
                for (k, mine) in cut_at[half].into_iter().enumerate() {
                    cut[k] = made.theta[mine];
                }
            }
            made
        })
    }

    /// The sample at which the body holds the patch's whole sheet within itself, where one
    /// is found, by how deep it holds the patch's middle; and the sample it holds that
    /// deepest at. The samples of `firsts` are asked first; `walk` then lets the whole
    /// motion be walked through, once for the patch.
    fn buried(
        &self,
        p: &Patch,
        firsts: [Option<usize>; 2],
        walk: bool,
        tally: &RefCell<Tally>,
    ) -> Asked {
        if let Some(&told) = p.held.get() {
            return told;
        }
        let t0 = web_time::Instant::now();
        let mid = p.at[4];
        let need = p.at.iter().map(|x| (x - mid).norm()).fold(0.0, f64::max) + p.stray + self.fit;
        let mut told = (None, None);
        for (i, k) in firsts.into_iter().enumerate() {
            if told.0.is_none()
                && let Some(k) = k
                && (i == 0 || Some(k) != firsts[0])
            {
                // (A sample asked of the patch before tells the same again.)
                told = match p.kept.get(k) {
                    Some(true) => (Some(k), Some(k)),
                    Some(false) => (None, None),
                    None => {
                        let told = (self.depth)(&mid, need, Some(k), false);
                        p.kept.set(k, told.0.is_some());
                        tally.borrow_mut().fresh += 1;
                        told
                    }
                };
            }
        }
        if told.0.is_none() && walk {
            told = *p.held.get_or_init(|| {
                tally.borrow_mut().walked += 1;
                (self.depth)(&mid, need, None, true)
            });
        }
        let mut t = tally.borrow_mut();
        t.asked += 1;
        t.held += usize::from(told.0.is_some());
        t.asking += t0.elapsed().as_secs_f64();
        told
    }

    /// Whether the patch's whole sheet lies in the ball about `p` that the body holds
    /// within itself, `deep` wide.
    fn in_ball(&self, patch: &Patch, p: &P3, deep: f64) -> bool {
        let far = patch.at.iter().map(|x| (x - p).norm()).fold(0.0, f64::max);
        far + patch.stray + self.fit < deep
    }

    /// The cell's tree: its root, halved [`HALVINGS`] times or to the fit.
    fn tree(&self, c: usize) -> Option<Arc<Node>> {
        let (lo, hi) = self.boxes[c];
        if !self.live[c] || !(hi.x > lo.x && hi.y > lo.y) {
            return None;
        }
        let mut root = Node::of(self.patch(c, (lo, hi), 0, false, ([None; 9], [None; 5]))?);
        self.grow(c, &mut root);
        Some(Arc::new(root))
    }

    /// A node of a cell's tree halved [`HALVINGS`] deep, its box that of its halves.
    fn grow(&self, c: usize, node: &mut Node) {
        if node.patch.depth >= HALVINGS || node.patch.fine(self.fit) {
            return;
        }
        let mut bb = Bbox::empty();
        let kids = self.halves(c, &node.patch).map(|half| {
            let mut kid = Node::of(half?);
            self.grow(c, &mut kid);
            bb.union(&kid.patch.bb);
            Some(Arc::new(kid))
        });
        node.patch.bb = bb;
        node.top = OnceLock::from(kids);
    }

    /// The edges cells share, by the two cells (the lower first).
    fn joints(&self) -> HashMap<(usize, usize), Vec<Joint>> {
        let mut uses: Vec<Vec<(usize, &super::super::topo::Coedge)>> =
            vec![Vec::new(); self.shell.edges.len()];
        for (c, f) in self.shell.faces.iter().enumerate() {
            for co in f.loops.iter().flatten() {
                uses[co.edge].push((c, co));
            }
        }
        let mut joints: HashMap<(usize, usize), Vec<Joint>> = HashMap::new();
        for (e, uses) in uses.iter().enumerate() {
            let ed = &self.shell.edges[e];
            if ed.degenerate {
                continue;
            }
            for (i, a) in uses.iter().enumerate() {
                for z in &uses[i + 1..] {
                    let (a, z) = if a.0 <= z.0 { (a, z) } else { (z, a) };
                    let at = (0..=STRETCHES)
                        .map(|k| {
                            let t = ed.t[0] + (ed.t[1] - ed.t[0]) * k as f64 / STRETCHES as f64;
                            let (qa, qz) = (a.1.pc.point(t), z.1.pc.point(t));
                            (P2::new(qa.x, qa.y), P2::new(qz.x, qz.y), ed.curve.point(t))
                        })
                        .collect();
                    joints.entry((a.0, z.0)).or_default().push(Joint { at });
                }
            }
        }
        joints
    }

    /// How two patches lie in their sheets ([`Touch`]).
    fn touch(
        &self,
        joints: &HashMap<(usize, usize), Vec<Joint>>,
        (ca, a): (usize, &Patch),
        (cb, b): (usize, &Patch),
    ) -> Touch {
        if ca == cb && (0..2).all(|k| a.lo[k] <= b.hi[k] && b.lo[k] <= a.hi[k]) {
            return Touch::Same;
        }
        let (key, swap) = if ca <= cb {
            ((ca, cb), false)
        } else {
            ((cb, ca), true)
        };
        let Some(shared) = joints.get(&key) else {
            return Touch::No;
        };
        let (first, second) = if swap { (b, a) } else { (a, b) };
        let holds = |p: &Patch, q: &P2| (0..2).all(|k| p.lo[k] <= q[k] && q[k] <= p.hi[k]);
        let mut along = None;
        for joint in shared {
            // (One cell along an edge twice: either way round.)
            let ways: &[bool] = if ca == cb { &[false, true] } else { &[false] };
            for &turned in ways {
                let pick = |k: usize| {
                    let (qa, qz, p) = &joint.at[k];
                    if turned { (qz, qa, p) } else { (qa, qz, p) }
                };
                for end in [0, STRETCHES] {
                    let (qa, qz, _) = pick(end);
                    if holds(first, qa) && holds(second, qz) {
                        return Touch::End;
                    }
                }
                let both: Vec<usize> = (0..STRETCHES)
                    .filter(|&k| {
                        let ((a0, z0, _), (a1, z1, _)) = (pick(k), pick(k + 1));
                        clips(a0, a1, &first.lo, &first.hi) && clips(z0, z1, &second.lo, &second.hi)
                    })
                    .collect();
                if let Some(&k) = both.get(both.len() / 2) {
                    let (p0, p1) = (joint.at[k].2, joint.at[k + 1].2);
                    along = along.or(Some((nalgebra::center(&p0, &p1), p1 - p0)));
                }
            }
        }
        along.map_or(Touch::No, |(mid, way)| Touch::Along(mid, way))
    }

    /// Whether p is on an edge, or at a vertex, that both cells have: where they join.
    fn joined(&self, ca: usize, cb: usize, p: &P3) -> bool {
        let reach = 4.0 * self.vtol;
        let on = |e: usize| {
            let ed = &self.shell.edges[e];
            if ed.degenerate {
                return (self.shell.verts[ed.v[0]].p - p).norm() <= reach;
            }
            let s = ed.curve.closest(p, ed.t[0], ed.t[1]);
            (ed.curve.point(s) - p).norm() <= reach
        };
        let at = |e: usize| {
            self.shell.edges[e]
                .v
                .iter()
                .any(|&v| (self.shell.verts[v].p - p).norm() <= reach)
        };
        if ca == cb {
            // (An edge the cell runs along twice.)
            let es = &self.face_edges[ca];
            return es
                .iter()
                .enumerate()
                .any(|(k, e)| es[k + 1..].contains(e) && on(*e));
        }
        self.face_edges[ca].iter().any(|&e| {
            (self.face_edges[cb].contains(&e) && on(e))
                || (at(e)
                    && self.face_edges[cb].iter().any(|&o| {
                        let (ve, vo) = (self.shell.edges[e].v, self.shell.edges[o].v);
                        ve.iter()
                            .any(|v| vo.contains(v) && (self.shell.verts[*v].p - p).norm() <= reach)
                    }))
        })
    }

    /// Whether p is on the cell's own outline.
    fn on_rim(&self, c: usize, p: &P3) -> bool {
        self.face_edges[c].iter().any(|&e| {
            let ed = &self.shell.edges[e];
            !ed.degenerate && self.by_line(e, p) && {
                let s = ed.curve.closest(p, ed.t[0], ed.t[1]);
                (ed.curve.point(s) - p).norm() <= 4.0 * self.vtol
            }
        })
    }

    /// Whether p is near enough to an edge's chords to be on the edge.
    fn by_line(&self, e: usize, p: &P3) -> bool {
        let Some(line) = self.lines.get(e) else {
            return true;
        };
        let (at, sag) = line.get_or_init(|| {
            let ed = &self.shell.edges[e];
            let t = |k: f64| ed.t[0] + (ed.t[1] - ed.t[0]) * k / CHORDS as f64;
            let at: Vec<P3> = (0..=CHORDS).map(|k| ed.curve.point(t(k as f64))).collect();
            // (An edge strays from a chord most about the chord's middle: four times what
            // the middles do is taken for the most.)
            let sag = (0..CHORDS)
                .map(|k| off(&ed.curve.point(t(k as f64 + 0.5)), &at[k], &at[k + 1]))
                .fold(0.0, f64::max);
            (at, 4.0 * sag)
        });
        let reach = 4.0 * self.vtol + sag;
        at.windows(2).any(|w| off(p, &w[0], &w[1]) <= reach)
    }

    /// What two flat patches tell of their sheets' crossing, and the instant at which the
    /// body holds the crossing's point, where it does. `first` is the instant tried first.
    fn cross(
        &self,
        (ca, a): (usize, &Patch),
        (cb, b): (usize, &Patch),
        first: Option<f64>,
        tally: &mut Tally,
    ) -> (Found, Option<f64>) {
        // (A patch that folds over is no stand-in for its sheet.)
        if a.faces.is_none() || b.faces.is_none() {
            tally.why[0] += 1;
            return (Found::Shape, None);
        }
        let Some((mut qa, mut qb)) = a.pierced(b) else {
            tally.why[1] += 1;
            return (Found::Shape, None);
        };
        let (sa, sb) = (self.surf(ca), self.surf(cb));
        let Some(p) = onto(sa, sb, &mut qa, &mut qb, self.close) else {
            tally.why[2] += 1;
            return (Found::Shape, None);
        };
        // One sheet's one point, the cells' own joint, a touch, along an outline, or a
        // point the solve took out of the patches: no crossing of the two is told there.
        // (A point well within a patch the outline does not pass through is not on it.)
        let on_rim = |c: usize, x: &Patch, q: &P2| {
            (x.rim || !x.well_in(q) || x.span() < 64.0 * self.vtol) && self.on_rim(c, &p)
        };
        if (ca == cb && one(sa, &qa, &qb, &p, 4.0 * self.vtol))
            || along_over(self.flat, sa, sb, &qa, &qb).is_none()
            || self.joined(ca, cb, &p)
            || on_rim(ca, a, &qa)
            || on_rim(cb, b, &qb)
        {
            tally.why[3] += 1;
            return (Found::Shape, None);
        }
        if !a.holds(&qa) || !b.holds(&qb) {
            tally.why[4] += 1;
            return (Found::Shape, None);
        }
        if !within(&self.polys[ca], &qa) || !within(&self.polys[cb], &qb) {
            tally.why[5] += 1;
            return (Found::Place, None);
        }
        let open = |c: usize, q: &P2| (self.theta)(c, q).is_none_or(|t| t > 0.0);
        if !open(ca, &qa) || !open(cb, &qb) {
            tally.why[6] += 1;
            return (Found::Place, None);
        }
        let t0 = web_time::Instant::now();
        let (deep, when) = (self.sunk)(ca, cb, &qa, &qb, &p, first);
        tally.sunk += 1;
        tally.sinking += t0.elapsed().as_secs_f64();
        // On a crease the body holds the point within itself at no instant; where it holds
        // it, it holds all as near, and a patch within that has no crease.
        if deep <= 0.0 {
            (Found::Start((qa, cb, qa, qb, p)), None)
        } else if self.in_ball(a, &p, deep) || self.in_ball(b, &p, deep) {
            tally.buried += 1;
            (Found::Apart, when)
        } else {
            tally.why[7] += 1;
            (Found::Place, when)
        }
    }

    /// A patch's halves: made here where none holds them, and held in `lately` from then.
    fn kids(&self, (cell, node): &Part, lately: &Lately, tally: &RefCell<Tally>) -> Vec<Part> {
        let parts = |kids: [Option<Arc<Node>>; 2]| -> Vec<Part> {
            kids.into_iter().flatten().map(|kid| (*cell, kid)).collect()
        };
        if let Some(top) = node.top.get() {
            return parts(top.clone());
        }
        let mut lent = node.lent.lock().unwrap_or_else(|e| e.into_inner());
        // (A half that was never there is None; one let go is Some(None).)
        let live = |half: &Option<Weak<Node>>| half.as_ref().map(Weak::upgrade);
        let gone = |half: &Option<Option<Arc<Node>>>| matches!(half, Some(None));
        if let Some(halves) = lent.as_ref().map(|halves| halves.each_ref().map(live))
            && !halves.iter().any(gone)
        {
            return parts(halves.map(Option::flatten));
        }
        tally.borrow_mut().made += 2;
        let made = self
            .halves(*cell, &node.patch)
            .map(|half| half.map(|patch| Arc::new(Node::of(patch))));
        // (A half some pair still holds stays the one every pair is given.)
        let kids = match lent.as_ref() {
            Some(old) => [0, 1].map(|k| live(&old[k]).flatten().or(made[k].clone())),
            None => made,
        };
        *lent = Some(kids.each_ref().map(|kid| kid.as_ref().map(Arc::downgrade)));
        lately.hold(*cell, &kids);
        parts(kids)
    }

    /// What the search does with a pair ([`Told`]).
    fn tell(
        &self,
        joints: &HashMap<(usize, usize), Vec<Joint>>,
        hints: &Hints,
        pair: &Pair,
        tally: &RefCell<Tally>,
    ) -> Told {
        let near = |c: usize| hints.borrow().get(&c).copied();
        // A patch asked whether the body holds it whole: by the samples that held the
        // pair's last answer and the cell's, and by a walk through the motion in the
        // cells' first halvings alone. (An ask only clears pairs, so one left out loses no
        // crossing: `lean/Sweep/Search.lean`, `search_complete`, holds for any `clear` that
        // passes no more than it may. Below the first halvings a walk costs more than the
        // pairs it clears: on a thread in its mesh 194,000 walks of 213,000 cleared 0.3% of
        // the pairs.)
        let ask = |c: usize, p: &Patch| -> bool {
            let walk = p.depth <= HALVINGS;
            let (held, deepest) =
                self.buried(p, [pair.hint.get().map(sample_at), near(c)], walk, tally);
            if let Some(k) = held {
                hints.borrow_mut().insert(c, k);
                if pair.hint.get().map(sample_at) != Some(k) {
                    pair.hint.set(Some(instant_of(k)));
                }
            } else if pair.hint.get().is_none() {
                pair.hint.set(deepest.map(instant_of));
            }
            held.is_some()
        };
        let (ca, a) = (pair.a.0, &pair.a.1.patch);
        let Some(other) = &pair.b else {
            // A sheet meets itself only where it stops lying flat one way up; and no
            // crease is where the body holds it.
            return if a.plain(self.fit).is_some() {
                Told::Apart
            } else if a.fine(self.fit) {
                Told::Floor
            } else if ask(ca, a) {
                tally.borrow_mut().buried += 1;
                Told::Apart
            } else {
                Told::Halve(true)
            };
        };
        let (cb, b) = (other.0, &other.1.patch);
        if !a.bb.overlaps(&b.bb) {
            return Told::Apart;
        }
        tally.borrow_mut().pairs += 1;
        let (fa, fb) = (a.flat(self.fit), b.flat(self.fit));
        let (mut place, mut held) = (false, false);
        if fa && fb {
            // (A plane between them first: it costs the least, and a pair one bound clears
            // is cleared whichever is asked first: `lean/Sweep/Prune.lean`, `clear_comm`.)
            if a.parts(b) || b.parts(a) || a.aside(b) || b.aside(a) {
                let mut t = tally.borrow_mut();
                t.flat += 1;
                t.parted += 1;
                return Told::Apart;
            }
            // Side by side in their sheets: the sheet runs on from one into the other
            // and does not meet itself there, or the two meet at an angle, along their
            // edge alone.
            let touching = self.touch(joints, (ca, a), (cb, b));
            let beside = match (&touching, a.faces, b.faces) {
                (Touch::Same, Some(na), Some(nb)) => na.dot(&nb) > CREASE,
                (&Touch::Along(mid, way), na, nb) => {
                    let side = |p: &Patch, n: &V3| (p.at[4] - mid).cross(&way).dot(n);
                    let angled = a
                        .normal()
                        .zip(b.normal())
                        .is_some_and(|(na, nb)| na.cross(&nb).norm() >= CREASE);
                    angled
                        || na
                            .zip(nb)
                            .is_some_and(|(na, _)| side(a, &na) * side(b, &na) < 0.0)
                }
                _ => false,
            };
            if beside {
                tally.borrow_mut().beside += 1;
                return Told::Apart;
            }
            let mut t = tally.borrow_mut();
            t.flat += 1;
            let (found, when) = self.cross((ca, a), (cb, b), pair.hint.get(), &mut t);
            if let Some(t) = when {
                pair.hint.set(when);
                let k = sample_at(t);
                let mut hints = hints.borrow_mut();
                hints.insert(ca, k);
                hints.insert(cb, k);
            }
            match found {
                Found::Start(start) => return Told::Start(start),
                Found::Apart => return Told::Apart,
                Found::Shape => {}
                Found::Place => place = true,
            }
            // (A crossing's point the body holds tells of the patches about it.)
            held = when.is_some();
        }
        if !held && (ask(ca, a) || ask(cb, b)) {
            tally.borrow_mut().buried += 1;
            return Told::Apart;
        }
        let done = |p: &Patch| match place {
            true => p.span() <= 4.0 * self.vtol || p.depth >= DEEPEST,
            false => p.fine(self.fit),
        };
        match (fa, fb) {
            (false, true) => Told::Halve(true),
            (true, false) => Told::Halve(false),
            _ => match (done(a), done(b)) {
                (true, true) => {
                    let mut t = tally.borrow_mut();
                    t.touching += 1;
                    t.floors[usize::from(!place)] += 1;
                    if let Some(Ok(mut at)) = self.floors.map(|at| at.lock()) {
                        *at.entry((ca, cb)).or_default() += 1;
                    }
                    Told::Floor
                }
                (true, false) => Told::Halve(false),
                (false, true) => Told::Halve(true),
                _ => Told::Halve(a.span() >= b.span()),
            },
        }
    }

    /// A pair's parts: one of its patches halved; of a patch against itself, each half
    /// against itself and the two against one another.
    fn split(
        &self,
        pair: &Pair,
        first: bool,
        lately: &Lately,
        tally: &RefCell<Tally>,
    ) -> Vec<Pair> {
        let hint = pair.hint.get();
        let Some(b) = &pair.b else {
            let kids = self.kids(&pair.a, lately, tally);
            let mut parts: Vec<Pair> = kids
                .iter()
                .map(|k| Pair::of(k.clone(), None, hint))
                .collect();
            if let [k0, k1] = &kids[..] {
                parts.push(Pair::of(k0.clone(), Some(k1.clone()), hint));
            }
            return parts;
        };
        let (halved, whole) = if first { (&pair.a, b) } else { (b, &pair.a) };
        self.kids(halved, lately, tally)
            .into_iter()
            .map(|kid| match first {
                true => Pair::of(kid, Some(whole.clone()), hint),
                false => Pair::of(whole.clone(), Some(kid), hint),
            })
            .collect()
    }

    /// A pair searched `fuel` deep: the pairs kept of it, and what the search came to.
    fn hunt(
        &self,
        (joints, lately): (&HashMap<(usize, usize), Vec<Joint>>, &Lately),
        pair: Pair,
        fuel: usize,
    ) -> (Vec<Pair>, Tally) {
        let (mut kept, tally) = (Vec::new(), RefCell::new(Tally::default()));
        let hints = Hints::default();
        let told = |pair: &Pair| -> bool {
            pair.told
                .get_or_init(|| self.tell(joints, &hints, pair, &tally))
                .is_apart()
        };
        let small = |pair: &Pair| matches!(pair.told.get(), Some(Told::Start(_) | Told::Floor));
        let split = |pair: &Pair| match pair.told.get() {
            Some(Told::Halve(first)) => self.split(pair, *first, lately, &tally),
            _ => Vec::new(),
        };
        search(&told, &small, &split, fuel, pair, &mut |pair| {
            kept.push(pair)
        });
        (kept, tally.into_inner())
    }

    /// A pair's starts of crossings, and what the search came to: the pair searched with
    /// `left` halvings in runs [`TOP`] deep, each run of every pair the one before kept, all
    /// at once. The same search (`lean/Sweep/Prune.lean`, `runs_eq_search`), and a run's pairs
    /// are held only while it is searched: no more than two to the [`TOP`] of them a run.
    fn run(
        &self,
        shared: (&HashMap<(usize, usize), Vec<Joint>>, &Lately),
        pair: Pair,
        left: usize,
    ) -> (Vec<Start>, Tally) {
        use rayon::prelude::*;
        let fuel = TOP.min(left);
        let (kept, mut tally) = self.hunt(shared, pair, fuel);
        if left == fuel {
            let starts = kept.iter().filter_map(|pair| match pair.told.get() {
                Some(Told::Start(start)) => Some(*start),
                _ => None,
            });
            return (starts.collect(), tally);
        }
        let found: Vec<(Vec<Start>, Tally)> = kept
            .into_par_iter()
            .map(|pair| self.run(shared, pair, left - fuel))
            .collect();
        let mut starts = Vec::new();
        for (found, t) in found {
            starts.extend(found);
            tally.add(&t);
        }
        (starts, tally)
    }

    /// Each cell's starts of crossings with itself and the cells after it.
    pub(super) fn starts(&self) -> (Vec<Vec<Start>>, Tally) {
        use rayon::prelude::*;
        let nf = self.shell.faces.len();
        let trees: Vec<Option<Arc<Node>>> = (0..nf).into_par_iter().map(|c| self.tree(c)).collect();
        let joints = self.joints();
        let roots = Bvh::new(
            trees
                .iter()
                .map(|t| t.as_ref().map_or(Bbox::empty(), |n| n.patch.bb))
                .collect(),
        );
        // Each cell with itself, then with each cell after it whose box touches its own.
        let mut pairs: Vec<(usize, Option<usize>)> = Vec::new();
        for ca in 0..nf {
            let Some(root) = &trees[ca] else {
                continue;
            };
            pairs.push((ca, None));
            let mut near = roots.query(&root.patch.bb);
            near.sort_unstable();
            near.retain(|&cb| cb > ca && trees[cb].is_some());
            pairs.extend(near.into_iter().map(|cb| (ca, Some(cb))));
        }
        if let Some(among) = self.among {
            pairs.retain(|(a, b)| among.contains(a) && b.is_none_or(|b| among.contains(&b)));
        }
        // (`CADRS_SWEEP_AMONG=<cell>,…`: only the pairs with one of those cells, to look at
        // a few crossings of a body of thousands.)
        if let Ok(among) = std::env::var("CADRS_SWEEP_AMONG") {
            let among: Vec<usize> = among.split(',').filter_map(|v| v.parse().ok()).collect();
            pairs.retain(|(a, b)| among.contains(a) || b.is_some_and(|b| among.contains(&b)));
        }
        let part = |c: usize| trees[c].as_ref().map(|root| (c, root.clone()));
        let lately = Lately::default();
        let found: Vec<(usize, Vec<Start>, Tally)> = pairs
            .into_par_iter()
            .filter_map(|(ca, cb)| {
                let other = cb.map_or(Some(None), |cb| part(cb).map(Some));
                let pair = Pair::of(part(ca)?, other?, None);
                let t0 = web_time::Instant::now();
                let (found, tally) = self.run((&joints, &lately), pair, FUEL);
                // (A pair that takes long is told as it ends: which, and what it was asked.)
                let took = t0.elapsed().as_secs_f64();
                if took > 10.0 && self.floors.is_some() {
                    eprintln!(
                        "  crossings: cells {ca} and {cb:?} took {took:.0} s: {} starts, {tally:?}",
                        found.len()
                    );
                }
                Some((ca, found, tally))
            })
            .collect();
        let mut tally = Tally::default();
        let mut starts = vec![Vec::new(); nf];
        for (ca, found, t) in found {
            tally.add(&t);
            starts[ca].extend(found);
        }
        (starts, tally)
    }
}

impl Told {
    fn is_apart(&self) -> bool {
        matches!(self, Told::Apart)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Machine precision, and well above what a solve to it misses by.
    const EXACT: f64 = 1024.0 * f64::EPSILON;
    const NEAR: f64 = 1.0e6 * f64::EPSILON;

    fn plane(o: P3, x: V3, z: V3) -> Surface {
        Surface::Plane {
            f: Frame::from_xz(o, x, z),
        }
    }

    #[test]
    fn two_planes_are_brought_onto_their_line() {
        // z = 0 and x = 1: their crossing is the line x = 1, z = 0, along y.
        let sf = plane(P3::origin(), V3::x(), V3::z());
        let sg = plane(P3::new(1.0, 0.0, 0.0), V3::y(), V3::x());
        let (mut qf, mut qg) = (P2::new(0.3, 0.4), P2::new(0.7, -0.2));
        let p = onto(&sf, &sg, &mut qf, &mut qg, EXACT).expect("the planes cross");
        assert!((p.x - 1.0).abs() < NEAR && p.z.abs() < NEAR, "{p:?}");
        assert!((sf.eval(qf.x, qf.y) - sg.eval(qg.x, qg.y)).norm() < NEAR);
        let t = along(&sf, &sg, &qf, &qg).expect("the planes are not one");
        assert!((t.y.abs() - 1.0).abs() < EXACT, "{t:?}");
        // Two parallel planes have no line.
        let sh = plane(P3::new(0.0, 0.0, 1.0), V3::x(), V3::z());
        assert!(along(&sf, &sh, &qf, &qf).is_none());
    }

    #[test]
    fn a_segment_pierces_a_triangle_at_its_weights() {
        let t = [
            P3::new(0.0, 0.0, 0.0),
            P3::new(2.0, 0.0, 0.0),
            P3::new(0.0, 2.0, 0.0),
        ];
        let (a, z) = (P3::new(0.5, 0.5, -1.0), P3::new(0.5, 0.5, 3.0));
        let (at, w) = pierces(&a, &z, [&t[0], &t[1], &t[2]]).expect("it passes through");
        assert!((at - 0.25).abs() < EXACT);
        let p = t[0].coords * w[0] + t[1].coords * w[1] + t[2].coords * w[2];
        assert!((p - (a + (z - a) * at).coords).norm() < EXACT);
        // Beside the triangle, and short of it.
        let b = P3::new(1.5, 1.5, -1.0);
        assert!(pierces(&b, &(b + V3::z() * 4.0), [&t[0], &t[1], &t[2]]).is_none());
        assert!(pierces(&a, &P3::new(0.5, 0.5, -0.5), [&t[0], &t[1], &t[2]]).is_none());
    }

    #[test]
    fn a_cell_with_a_hole_holds_its_ring_only() {
        let square = |r: f64| {
            vec![
                P2::new(-r, -r),
                P2::new(r, -r),
                P2::new(r, r),
                P2::new(-r, r),
            ]
        };
        let polys = [square(2.0), square(1.0)];
        assert!(within(&polys, &P2::new(1.5, 0.0)));
        assert!(!within(&polys, &P2::new(0.0, 0.0)));
        assert!(!within(&polys, &P2::new(3.0, 0.0)));
        // A rectangle in the hole holds none of the cell; one across the hole's rim holds
        // the rim; one in the ring holds the cell and no rim.
        let r = |a: f64, b: f64, c: f64, d: f64| (P2::new(a, b), P2::new(c, d));
        let (lo, hi) = r(-0.5, -0.5, 0.5, 0.5);
        assert_eq!(meets(&polys, &lo, &hi), None);
        let (lo, hi) = r(0.5, -0.5, 1.5, 0.5);
        assert_eq!(meets(&polys, &lo, &hi), Some(true));
        let (lo, hi) = r(1.2, -0.5, 1.8, 0.5);
        assert_eq!(meets(&polys, &lo, &hi), Some(false));
    }

    #[test]
    fn a_sheets_two_points_are_one_only_where_the_sheet_between_is_there() {
        let s = plane(P3::origin(), V3::x(), V3::z());
        let p = s.eval(0.5, 0.25);
        assert!(same(&s, &P2::new(0.5, 0.25), &P2::new(0.5, 0.25), EXACT));
        assert!(!same(&s, &P2::new(0.5, 0.25), &P2::new(0.5, -0.25), EXACT));
        // The flat sheet between (0.5, 0.25) and (0.5, 0.26) lies within 0.01 of p; between
        // (0.5, 0.25) and (0.5, -0.25) it does not.
        assert!(one(&s, &P2::new(0.5, 0.25), &P2::new(0.5, 0.26), &p, 0.01));
        assert!(!one(
            &s,
            &P2::new(0.5, 0.25),
            &P2::new(0.5, -0.25),
            &p,
            0.01
        ));
    }
}
