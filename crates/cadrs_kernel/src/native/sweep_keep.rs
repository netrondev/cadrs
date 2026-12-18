//! Which pieces of a sweep's sheets are its boundary, by the count ([`Env::spans`]).
//!
//! A piece has a low side: out of the body that made it where its contact is open, into it
//! where the contact has folded in. The count there is one less than across the piece, and
//! the piece is the sweep's boundary where it is zero. It is asked once, at a point off the
//! piece's widest ([`Env::witness`]). Where no such point stands clear of the other sheets
//! the count follows from a piece beside it: about an edge the pieces lie as rays about a
//! point, the count goes up or down by one across each, and so one piece's low count tells
//! every other's ([`about`]). Only a piece on the boundary tells another so: the sheets
//! within the sweep cross untraced, and a piece there has no one count. The counts about an
//! edge and their carrying on are [`proved::about`] and [`proved::spread`], which
//! `lean/Sweep` proves.

use super::super::split::Arc;
use super::super::topo::Edge;
use super::spans::Witness;
use super::*;
use std::collections::HashMap;

/// A trim's piece: its cell, its loops, those in the cell's (u, v), and whether no crossing
/// cuts the cell.
pub(super) type Made = (usize, Vec<Vec<Arc>>, Vec<Vec<P2>>, bool);

/// How many of a piece's points, widest first, a witness is tried at.
const TRIES: usize = 3;

/// How a piece's count was told.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum By {
    /// At a point off it.
    Witness(Witness),
    /// From this piece, beside it across an edge.
    Beside(usize),
    /// By itself: a point of it lies within the body at some instant, or nothing but what
    /// the sweep covers is beside it along an edge. Its low count is one or more.
    Within,
    /// Not at all: no point of it stands clear, and no piece beside it is told.
    Nothing,
}

/// What the count tells of a trim's pieces.
#[derive(Clone, Debug, Default)]
pub(crate) struct Counted {
    /// Each piece's count on its low side: the piece is the sweep's boundary where it is 0.
    pub(crate) low: Vec<Option<usize>>,
    /// How each was told.
    pub(crate) by: Vec<By>,
    /// Edges about which a piece on the sweep's boundary (its low count 0) and another do
    /// not agree on whether that other is on it too, with the two pieces: one of them is
    /// cut by a crossing that was not traced.
    pub(crate) torn: Vec<(usize, usize, usize)>,
    /// Edges within the sweep about which two pieces' counts do not agree: the crossings
    /// of sheets within the sweep are not traced, and a piece there has no one count.
    pub(crate) inner: usize,
    /// Edges whose pieces do not close about them (a piece is missing).
    pub(crate) loose: usize,
    /// Edges about which two pieces lie within [`tol::TANGENT`] of one another: which is
    /// over the other is not told there.
    pub(crate) touching: usize,
    /// Witnessed pieces whose count across them was asked too, and those of them where it
    /// is not one more on the high side.
    pub(crate) rule: [usize; 2],
    /// Witnessed pieces whose contact the closed form has open where the witness found it
    /// folded in, or the other way.
    pub(crate) unlike: usize,
}

impl Counted {
    /// How many pieces a witness told, a piece beside them, and nothing.
    pub(crate) fn told(&self) -> [usize; 3] {
        let mut n = [0; 3];
        for by in &self.by {
            n[match by {
                By::Witness(_) | By::Within => 0,
                By::Beside(_) => 1,
                By::Nothing => 2,
            }] += 1;
        }
        n
    }

    /// Whether no two pieces are told against one another at the sweep's boundary, and the
    /// count is one more across every piece it was asked across.
    pub(crate) fn sound(&self) -> bool {
        self.torn.is_empty() && self.rule[1] == 0
    }
}

/// What an edge's pieces say of one another ([`about`]): the widest gap between them and
/// each piece's count above the first wedge's, or why they say nothing.
type About = Result<(f64, Vec<(usize, i64)>), Mute>;

/// Why an edge's pieces say nothing of one another.
enum Mute {
    Loose,
    Touching,
    /// Of a stretch a third cell holds: that cell's own crossings were not traced there.
    Held,
}

/// The pieces about an edge, each with how far its low count is above that of the wedge
/// before the first of them: `rays` are the pieces as (piece, the way into it from the edge,
/// its high side's normal) at one point of the edge, `along` the edge's way there.
fn about(rays: &[(usize, V3, V3)], along: &V3) -> About {
    let x = rays[0].1;
    let y = along.cross(&x);
    // (Counter-clockwise about the edge's way: whether the count goes up across each.)
    let mut at: Vec<(f64, usize, bool)> = rays
        .iter()
        .map(|(k, into, high)| {
            let up = along.cross(into).dot(high) > 0.0;
            (into.dot(&y).atan2(into.dot(&x)), *k, up)
        })
        .collect();
    at.sort_by(|a, z| a.0.total_cmp(&z.0));
    let n = at.len();
    let gap = (0..n)
        .map(|i| match i + 1 < n {
            true => at[i + 1].0 - at[i].0,
            false => at[0].0 + TAU - at[i].0,
        })
        .fold(f64::INFINITY, f64::min);
    let ups: Vec<bool> = at.iter().map(|r| r.2).collect();
    let lows = proved::about(&ups).ok_or(Mute::Loose)?;
    Ok((gap, at.iter().map(|r| r.1).zip(lows).collect()))
}

impl Env<'_> {
    /// Each piece's count on its low side ([`Counted`]): `edges` are the pieces' edges, those
    /// of `held_edges` carrying no count from piece to piece (fewer edges that say leave
    /// every count said a true one: `lean/Sweep/Exec/About.lean`, `spread_sound`), those of
    /// `laid_parts` none by how the pieces lie about them (such an edge is as far off one of
    /// the sheets as a vertex reaches, and two sheets a thousandth of a radian apart there
    /// change sides within that), only by the pieces' number,
    /// `facing` the way out of the body that made a cell at a point of it, `instant` when
    /// the body touches that point and `open` whether the cell's contact is open there
    /// (None where that is not known). The pieces `alone` along an edge whose other cell is
    /// within the sweep are within it too (`lean/Sweep/Parity.lean`, `buried_of_alone`).
    /// With `both`, the count across each witnessed piece
    /// is asked too.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn counted(
        &self,
        shell: &Body,
        edges: &[Edge],
        held_edges: &std::collections::HashSet<usize>,
        laid_parts: &std::collections::HashSet<usize>,
        made: &[Made],
        facing: &(dyn Fn(usize, &P2) -> V3 + Sync),
        instant: &(dyn Fn(usize, &P2) -> Option<f64> + Sync),
        open: &(dyn Fn(usize, &P2) -> Option<bool> + Sync),
        alone: &[bool],
        both: bool,
    ) -> Counted {
        use rayon::prelude::*;
        // A piece's rim in space, and how far a point is from it.
        let rim_of = |k: usize| -> Vec<Vec<P3>> {
            let (fi, _, polys, _) = &made[k];
            let surf = &shell.faces[*fi].surf;
            polys
                .iter()
                .map(|l| l.iter().map(|q| surf.eval(q.x, q.y)).collect())
                .collect()
        };
        let clear = |rim: &[Vec<P3>], p: &P3| {
            rim.iter()
                .flat_map(|l| (0..l.len()).map(move |k| (l[k], l[(k + 1) % l.len()])))
                .map(|(a, z)| {
                    let d = z - a;
                    let s = ((p - a).dot(&d) / d.norm_squared().max(tol::TINY)).clamp(0.0, 1.0);
                    (a + d * s - p).norm()
                })
                .fold(f64::INFINITY, f64::min)
        };
        // Each piece's points a witness is tried at, widest first, and how wide the first is.
        let spots: Vec<(Vec<P2>, f64)> = (0..made.len())
            .into_par_iter()
            .map(|k| {
                let (fi, _, polys, _) = &made[k];
                let mut at = super::super::boolean::interior_points_of_polys(polys);
                at.truncate(TRIES);
                let wide = at.first().map_or(0.0, |q| {
                    clear(&rim_of(k), &shell.faces[*fi].surf.eval(q.x, q.y))
                });
                (at, wide)
            })
            .collect();
        // A witness of a piece: at the first of its widest points one stands at.
        let witness_of = |k: usize, steps: usize| -> Option<(Witness, P2)> {
            let fi = made[k].0;
            let surf = &shell.faces[fi].surf;
            let rim = rim_of(k);
            spots[k].0.iter().find_map(|q| {
                let p = surf.eval(q.x, q.y);
                // (How far the sheet's fit has the point off the body it touches.)
                let own = instant(fi, q).map_or(0.0, |t| self.own_at(t, &p));
                self.witness_in(&p, &facing(fi, q), 0.25 * clear(&rim, &p), own, steps)
                    .map(|w| (w, *q))
            })
        };
        let mut told = Counted {
            low: vec![None; made.len()],
            by: vec![By::Nothing; made.len()],
            ..Counted::default()
        };
        // The pieces within the sweep for certain, with no walk: those the body's mesh holds a point of deeper than the sheet's fit and the mesh's error at a
        // sample of the motion (`lean/Sweep/Prune.lean`, `HeldDeeper.of_standIn`,
        // `subset_buried_of_heldDeeper`): all about that point is in the sweep, so the piece
        // bounds nothing there, and no piece is the boundary in part.
        // (As deep as a point is taken to be within the body about its own instant:
        // [`Env::sunk_when`].)
        let deep = self.slack + 2.0 * tol::REL_CONFUSION * self.size;
        let within: Vec<bool> = (0..made.len())
            .into_par_iter()
            .map(|k| {
                let fi = made[k].0;
                let surf = &shell.faces[fi].surf;
                let at = |q: &P2| surf.eval(q.x, q.y);
                let by_mesh = |q: &P2| self.held_deeper(&at(q), deep, None, true).0.is_some();
                // (Less deep than the mesh's error the faces themselves tell. A count carried
                // here over an edge is no answer to it: a crossing nearer that edge than the
                // sheets' fit is not found, and the count beyond it is another.)
                let by_faces = |q: &P2| {
                    instant(fi, q).is_some_and(|t| self.sunk(&at(q), &[t.clamp(0.0, 1.0)]) > deep)
                };
                spots[k].0.iter().any(by_mesh) || spots[k].0.iter().any(by_faces)
            })
            .collect();
        for k in (0..made.len()).filter(|&k| within[k]) {
            told.low[k] = Some(1);
            told.by[k] = By::Within;
        }
        // A piece one of whose points is within the sweep and another on its boundary is cut
        // by a crossing that was not traced (`lean/Sweep/Trim.lean`, `bare_all_or_none`: a
        // piece between the creases is bare all over or nowhere).
        if both {
            let split: Vec<String> = (0..made.len())
                .into_par_iter()
                .filter(|&k| within[k] && !alone[k])
                .filter_map(|k| {
                    let fi = made[k].0;
                    let surf = &shell.faces[fi].surf;
                    let rim = rim_of(k);
                    let (mut held, mut bare) = (None, None);
                    for q in &spots[k].0 {
                        let p = surf.eval(q.x, q.y);
                        if let Some(at) = self.held_deeper(&p, deep, None, true).0 {
                            held = held.or(Some((p, *q, at)));
                            continue;
                        }
                        let own = instant(fi, q).map_or(0.0, |t| self.own_at(t, &p));
                        let w = self.witness(&p, &facing(fi, q), 0.25 * clear(&rim, &p), own);
                        if let Some(w) = w.filter(|w| w.low() == 0) {
                            bare = bare.or(Some((p, *q, w.off)));
                        }
                    }
                    let ((h, hq, at), (b, bq, off)) = (held?, bare?);
                    Some(format!(
                        "    piece {k} of cell {fi} is not cut whole: held at {:.4?} (uv {:.5?}, t {:.5}), bare at {:.4?} (uv {:.5?}, t {:.5?}, off {off:.2e})",
                        h.coords.as_slice(),
                        hq.coords.as_slice(),
                        at as f64 / (self.places.len() - 1) as f64,
                        b.coords.as_slice(),
                        bq.coords.as_slice(),
                        instant(fi, &bq),
                    ))
                })
                .collect();
            if crate::native::env_flag!("CADRS_SWEEP_DEBUG") {
                eprintln!(
                    "  crossings: {} pieces not cut whole, a crossing missing in each",
                    split.len()
                );
                for l in &split {
                    eprintln!("{l}");
                }
            }
        }
        // (`CADRS_SWEEP_CELL=<n>`: how each of that cell's pieces was told within the sweep.)
        let shown = std::env::var("CADRS_SWEEP_CELL")
            .ok()
            .and_then(|v| v.parse::<usize>().ok());
        for k in (0..made.len()).filter(|&k| shown == Some(made[k].0)) {
            let surf = &shell.faces[made[k].0].surf;
            let at: Vec<String> = spots[k]
                .0
                .iter()
                .map(|q| {
                    let p = surf.eval(q.x, q.y);
                    format!(
                        "{:.4?} (uv {:.5?}) held at sample {:?} of {}",
                        p.coords.as_slice(),
                        q.coords.as_slice(),
                        self.held_deeper(&p, deep, None, true).0,
                        self.places.len()
                    )
                })
                .collect();
            let edges: Vec<usize> = made[k].1.iter().flatten().map(|a| a.edge).collect();
            eprintln!(
                "    piece {k} of cell {}: alone {}, edges {edges:?}, {at:?}",
                made[k].0, alone[k]
            );
        }
        // Each edge's pieces, as many times as they run along it.
        let mut uses: HashMap<usize, Vec<(usize, &Arc)>> = HashMap::new();
        for (k, m) in made.iter().enumerate() {
            for a in m.1.iter().flatten().filter(|a| !a.deg) {
                uses.entry(a.edge).or_default().push((k, a));
            }
        }
        let mut uses: Vec<(usize, Vec<(usize, &Arc)>)> =
            uses.into_iter().filter(|u| u.1.len() > 1).collect();
        uses.sort_by_key(|u| u.0);
        // About each edge, its pieces' low counts above the least: at the point of the
        // edge where the pieces lie farthest apart about it.
        // (`CADRS_SWEEP_ABOUT=<edge>,…`: those edges' pieces as they lie about them.)
        let shown: Vec<usize> = std::env::var("CADRS_SWEEP_ABOUT")
            .ok()
            .iter()
            .flat_map(|v| v.split(','))
            .filter_map(|v| v.parse().ok())
            .collect();
        let lows: Vec<Result<Vec<(usize, i64)>, Mute>> = uses
            .par_iter()
            .map(|(e, us)| {
                if held_edges.contains(e) {
                    return Err(Mute::Held);
                }
                if laid_parts.contains(e) {
                    return Err(Mute::Touching);
                }
                // (A crossing only one cell is cut along parts nothing of the other's.)
                let one_cell = us.iter().all(|u| made[u.0].0 == made[us[0].0].0);
                if one_cell && us.iter().any(|u| u.1.cut) {
                    return Err(Mute::Loose);
                }
                let ed = &edges[*e];
                let mut best: Option<About> = None;
                for i in 0..5 {
                    let t = ed.t[0] + (ed.t[1] - ed.t[0]) * (0.1 + 0.2 * i as f64);
                    let Some(along) = ed.curve.d1(t).1.try_normalize(tol::TINY) else {
                        continue;
                    };
                    let rays: Option<Vec<(usize, V3, V3)>> = us
                        .iter()
                        .map(|&(k, a)| {
                            let fi = made[k].0;
                            let f = &shell.faces[fi];
                            let q = a.pc.point(t);
                            let q = P2::new(q.x, q.y);
                            let n = f.surf.normal(q.x, q.y) * if f.sense { 1.0 } else { -1.0 };
                            // (The piece lies to the left of its way along the edge, seen
                            // from its sheet's own outside.)
                            let way = if a.fwd { along } else { -along };
                            let into = n.cross(&way);
                            let into =
                                (into - along * into.dot(&along)).try_normalize(tol::TINY)?;
                            let out = facing(fi, &q);
                            let high = if open(fi, &q)? { -out } else { out };
                            Some((k, into, high))
                        })
                        .collect();
                    let Some(rays) = rays else {
                        continue;
                    };
                    let told = about(&rays, &along);
                    if shown.contains(e) {
                        let x = rays[0].1;
                        let y = along.cross(&x);
                        eprintln!(
                            "    edge {e} at {t:.5} of {:?}: {:?}; told {:?}",
                            ed.t,
                            rays.iter()
                                .map(|(k, into, high)| format!(
                                    "piece {k} of cell {} at {:.5} rad, up {}",
                                    made[*k].0,
                                    into.dot(&y).atan2(into.dot(&x)),
                                    along.cross(into).dot(high) > 0.0
                                ))
                                .collect::<Vec<_>>(),
                            told.as_ref().ok()
                        );
                    }
                    let gap = |r: &About| r.as_ref().map_or(-1.0, |r| r.0);
                    if best.as_ref().is_none_or(|b| gap(&told) > gap(b)) {
                        best = Some(told);
                    }
                }
                match best {
                    Some(Ok((gap, _))) if gap < tol::TANGENT => Err(Mute::Touching),
                    // (One piece at two counts has none: a crossing beside the edge is
                    // missing or there twice, and the edge tells nothing
                    // (`lean/Sweep/Exec/About.lean`, `one_piece_one_low`).)
                    Some(Ok((_, lows)))
                        if lows
                            .iter()
                            .any(|a| lows.iter().any(|z| a.0 == z.0 && a.1 != z.1)) =>
                    {
                        Err(Mute::Loose)
                    }
                    Some(Ok((_, lows))) => Ok(lows),
                    Some(Err(mute)) => Err(mute),
                    None => Err(Mute::Loose),
                }
            })
            .collect();
        told.loose = lows
            .iter()
            .filter(|l| matches!(l, Err(Mute::Loose)))
            .count();
        told.touching = lows
            .iter()
            .filter(|l| matches!(l, Err(Mute::Touching)))
            .count();
        // From the pieces on the boundary, across the edges that say, to those not told.
        let about: Vec<Vec<(usize, i64)>> = lows
            .iter()
            .map(|l| l.as_ref().map_or(Vec::new(), |l| l.clone()))
            .collect();
        // The pieces are witnessed a few at a time, the widest first, and the counts carried
        // across the edges after each few: a piece the pieces beside it tell is not walked
        // to (`lean/Sweep/Exec/About.lean`, `spread_sound`: a count carried from true ones
        // is the true one). No two of a few share an edge that says, so none of them is
        // told by another of them.
        let mut beside: Vec<Vec<usize>> = vec![Vec::new(); made.len()];
        for l in &about {
            for r in l {
                beside[r.0].extend(l.iter().map(|o| o.0).filter(|&o| o != r.0));
            }
        }
        let mut order: Vec<usize> = (0..made.len()).collect();
        order.sort_by(|&a, &z| spots[z].1.total_cmp(&spots[a].1).then(a.cmp(&z)));
        let mut witnessed: Vec<Option<(Witness, P2)>> = vec![None; made.len()];
        let mut torn: std::collections::BTreeSet<(usize, usize, usize)> = Default::default();
        // By short walks first, and longer ones for the pieces still not told
        // ([`Env::lengths`]): a walk that rides the body's boundary is long, and the piece
        // it is for is most often told by a piece beside it.
        for steps in Self::lengths() {
            let mut tried = vec![false; made.len()];
            loop {
                let mut held = vec![false; made.len()];
                let mut few = Vec::new();
                for &k in &order {
                    if tried[k] || held[k] || alone[k] || told.low[k].is_some() {
                        continue;
                    }
                    few.push(k);
                    for &j in &beside[k] {
                        held[j] = true;
                    }
                }
                if few.is_empty() {
                    break;
                }
                let got: Vec<Option<(Witness, P2)>> =
                    few.par_iter().map(|&k| witness_of(k, steps)).collect();
                for (&k, w) in few.iter().zip(got) {
                    tried[k] = true;
                    if let Some((w, _)) = &w {
                        told.low[k] = Some(w.low());
                        told.by[k] = By::Witness(*w);
                    }
                    witnessed[k] = w;
                }
                let by = &mut told.by;
                let (low, tears) =
                    proved::spread(&about, std::mem::take(&mut told.low), &mut |j, k| {
                        by[j] = By::Beside(k);
                    });
                told.low = low;
                torn.extend(tears.into_iter().map(|(i, a, z)| (uses[i].0, a, z)));
            }
        }
        // Across an edge that does not say by its pieces' lie (they touch there, or one folds
        // back on the other), by their number: those on the boundary are even in number about
        // any edge (`lean/Sweep/Parity.lean`, `boundary_iff_odd_others`), so of a piece not
        // told and others that all are, it is on the boundary where an odd number of them is.
        // Not across an edge with a cell of one piece alone, whose other was left out.
        loop {
            let mut more: std::collections::BTreeMap<usize, (u32, usize)> = Default::default();
            for ((_, us), _) in uses
                .iter()
                .zip(&lows)
                .filter(|(_, l)| matches!(l, Err(m) if !matches!(m, Mute::Held)))
            {
                // (A crossing only one cell is cut along parts nothing of the other's.)
                if us.iter().all(|u| made[u.0].0 == made[us[0].0].0) {
                    continue;
                }
                let mut unsaid = us.iter().filter(|u| told.low[u.0].is_none());
                if let (Some(&(k, _)), None) = (unsaid.next(), unsaid.next()) {
                    let others = us.iter().filter(|u| told.low[u.0] == Some(0));
                    let odd = others.clone().count() % 2 == 1;
                    let by = others
                        .map(|u| u.0)
                        .chain(us.iter().map(|u| u.0).filter(|&o| o != k));
                    if let Some(by) = by.into_iter().next() {
                        more.entry(k).or_insert((u32::from(!odd), by));
                    }
                }
            }
            if more.is_empty() {
                break;
            }
            for (k, (low, from)) in more {
                told.low[k] = Some(low as _);
                told.by[k] = By::Beside(from);
            }
            let by = &mut told.by;
            let (low, tears) =
                proved::spread(&about, std::mem::take(&mut told.low), &mut |j, k| {
                    by[j] = By::Beside(k);
                });
            told.low = low;
            torn.extend(tears.into_iter().map(|(i, a, z)| (uses[i].0, a, z)));
        }
        // The pieces alone beside a contact left out that no piece beside them has told. What
        // makes one within the sweep holds as far as the next crossing from that edge, and the
        // contact left out may be covered by less than the sheets' fit, its crossing too near
        // the edge to be found: the count carried from the pieces beside goes before it. But
        // it goes before a witness of the piece's own: in a strip as narrow as that a count of
        // none an offset away says no more than that it is held no deeper than the offset.
        for k in (0..made.len()).filter(|&k| alone[k]) {
            if told.low[k].is_some() {
                continue;
            }
            told.low[k] = Some(1);
            told.by[k] = By::Within;
        }
        let by = &mut told.by;
        let (low, tears) = proved::spread(&about, std::mem::take(&mut told.low), &mut |j, k| {
            by[j] = By::Beside(k);
        });
        told.low = low;
        torn.extend(tears.into_iter().map(|(i, a, z)| (uses[i].0, a, z)));
        if both {
            let across: Vec<(bool, bool, bool)> = made
                .par_iter()
                .zip(&witnessed)
                .filter_map(|((fi, ..), w)| {
                    let (w, q) = w.as_ref()?;
                    let p = shell.faces[*fi].surf.eval(q.x, q.y);
                    let within = self.count_within(&p, &facing(*fi, q), w.off);
                    let more = if w.open {
                        Some(w.count + 1)
                    } else {
                        w.count.checked_sub(1)
                    };
                    Some((
                        within.is_some(),
                        within.is_some() && within != more,
                        open(*fi, q).is_some_and(|o| o != w.open),
                    ))
                })
                .collect();
            told.rule = [
                across.iter().filter(|a| a.0).count(),
                across.iter().filter(|a| a.1).count(),
            ];
            told.unlike = across.iter().filter(|a| a.2).count();
        }
        told.inner = lows
            .iter()
            .flatten()
            .filter(|l| {
                let known: Vec<i64> = l
                    .iter()
                    .filter_map(|&(k, above)| Some(told.low[k]? as i64 - above))
                    .collect();
                l.iter().all(|r| told.low[r.0] != Some(0)) && known.iter().any(|&c| c != known[0])
            })
            .count();
        told.torn = torn.into_iter().collect();
        told
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two sheets crossing at a right angle: of each sheet's two pieces the one on the
    /// other's high side has a low count one above the other's, and the two pieces on the
    /// low sides have the same.
    #[test]
    fn four_pieces_about_a_crossing_are_one_apart() {
        let along = V3::z();
        // (Sheet A the plane y = 0, high above it; sheet B the plane x = 0, high to +x.)
        let rays = [
            (0, V3::x(), V3::y()),
            (1, -V3::x(), V3::y()),
            (2, V3::y(), V3::x()),
            (3, -V3::y(), V3::x()),
        ];
        let Ok((gap, lows)) = about(&rays, &along) else {
            panic!("not told");
        };
        assert!((gap - 0.25 * TAU).abs() < tol::ANGULAR, "{gap}");
        let low = |k: usize| lows.iter().find(|l| l.0 == k).unwrap().1;
        // (A's piece at +x is on B's high side, B's at +y on A's.)
        assert_eq!(low(0) - low(1), 1);
        assert_eq!(low(2) - low(3), 1);
        assert_eq!(low(1), low(3));
        assert_eq!(low(0), low(2));
    }

    /// One sheet carried on across an edge: its two pieces have the same low count. With
    /// a piece missing the edge says nothing.
    #[test]
    fn two_pieces_of_one_sheet_have_one_count() {
        let along = V3::z();
        let rays = [(0, V3::x(), V3::y()), (1, -V3::x(), V3::y())];
        let Ok((_, lows)) = about(&rays, &along) else {
            panic!("not told");
        };
        assert_eq!(lows[0].1, lows[1].1);
        let three = [rays[0], rays[1], (2, V3::y(), V3::x())];
        assert!(matches!(about(&three, &along), Err(Mute::Loose)));
    }
}
