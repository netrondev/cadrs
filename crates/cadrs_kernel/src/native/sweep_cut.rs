//! A face's contact cut where its boundary turns back in t, so that every piece lies between
//! two sides that go on in t and has a chart over (how far along the contact, t).
//!
//! A face's part of the contact set is a surface in the face's (u, v) and t; its slice at one
//! instant is the face's contact then. Where the boundary of that part turns back in t with
//! the part on both sides of the instant (a notch's tip, a hole's top), the slice there splits
//! in two, and no one chart holds both: Adsul, Machchhar and Sohoni leave it open ("a more
//! Morse-theoretic analysis", arXiv 1305.7351, section 7). The slice at that instant, from the
//! turning point across the face to the boundary again, cuts the part in two. So does the
//! slice through a point within the face where the contact crosses itself (the lead and its
//! slopes over the face all zero): two contacts on one side of that instant are two others on
//! the other side, and the four ways out of the point cut the part in four.

use super::*;

/// A face's contact at an instant within the motion, from a point where its boundary turns
/// back in t across the face to its boundary again, or from the boundary to a point where
/// the contact crosses itself.
#[derive(Clone, Debug)]
pub(crate) struct TimeCut {
    pub face: usize,
    pub t: f64,
    /// Its points in the face's (u, v), in pieces end to end (two through a point where the
    /// contact crosses itself): its ends are points of the boundary's curves or of an
    /// earlier cut, to the bit.
    pub legs: Vec<Vec<P2>>,
}

/// A cut before the curves are split: the curve each of its ends on the boundary is on, and
/// its point of the edge's (s, t) there.
#[derive(Clone)]
pub(in super::super) struct Found {
    cut: TimeCut,
    ends: Vec<(usize, P2)>,
}

/// A face's cuts at the motion's slices, by the face and the instants of its corners.
type Slices =
    std::sync::Mutex<std::collections::HashMap<(usize, Vec<u64>), (Vec<Found>, [usize; 2])>>;

/// The cuts an envelope has found: where the boundaries of the faces cut smaller turn
/// back (with those faces), and each face's at the motion's slices.
#[derive(Default)]
pub(in super::super) struct CutsMade {
    turns: std::sync::OnceLock<(Vec<usize>, Vec<(Vec<Found>, [usize; 5])>)>,
    slices: Slices,
}

/// How many steps along a contact a cut has to come strictly within its face.
const ENTER: usize = 8;

/// The motion's slices a contact that no surface fits is cut between: over one it turns
/// little enough to be a sheet over its face's u or v and t (the boat's strips along its
/// hull had none through the whole of the motion).
const SLICES: usize = 8;

/// How long before and after an instant at which a contact no surface fits crosses itself
/// it is cut again: an eighth of a slice.
const BESIDE: f64 = 1.0 / (8 * SLICES) as f64;

/// The points of a closed run of instants where it turns back by more than `slack`: the
/// lowest first, then highest and lowest in turn.
pub(super) fn turn_backs(ts: &[f64], slack: f64) -> Vec<usize> {
    let n = ts.len();
    let Some(low) = (0..n).min_by(|&a, &z| ts[a].total_cmp(&ts[z])) else {
        return Vec::new();
    };
    let mut out = vec![low];
    let (mut best, mut up) = (low, true);
    for step in 1..=n {
        let k = (low + step) % n;
        if up {
            if ts[k] > ts[best] {
                best = k;
            } else if ts[k] < ts[best] - slack {
                out.push(best);
                (best, up) = (k, false);
            }
        } else if ts[k] < ts[best] {
            best = k;
        } else if ts[k] > ts[best] + slack {
            out.push(best);
            (best, up) = (k, true);
        }
    }
    out
}

/// A run's first and last points the way it is run.
fn run_ends(r: &FaceRun) -> ((P2, f64), (P2, f64)) {
    let (a, z) = (r.2[0], r.2[r.2.len() - 1]);
    if r.1 { (a, z) } else { (z, a) }
}

/// The way a run goes off from its first point (`first`) or its last, the way it is run, in
/// the face's (u, v) and t.
fn way_off(r: &FaceRun, first: bool) -> Option<V3> {
    let of = |q: &(P2, f64)| V3::new(q.0.x, q.0.y, q.1);
    let off = |a: V3, z: V3| (z - a).try_normalize(tol::TINY);
    let n = r.2.len();
    match first == r.1 {
        true => (1..n).find_map(|k| off(of(&r.2[0]), of(&r.2[k]))),
        false => (1..n).find_map(|k| off(of(&r.2[n - 1]), of(&r.2[n - 1 - k]))),
    }
}

/// Where a point is a joint of the cycles' runs: (cycle, the run it ends).
fn joints(cycles: &[Vec<FaceRun>], at: (P2, f64)) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for (c, cycle) in cycles.iter().enumerate() {
        let n = cycle.len();
        for j in 0..n {
            if run_ends(&cycle[j]).1 == at || run_ends(&cycle[(j + 1) % n]).0 == at {
                out.push((c, j));
            }
        }
    }
    out
}

/// Whether a boundary lies within the doubt about when its corners are: no side of it lasts as
/// long as the time between the instants two of its sides come to one corner at. (Along an
/// edge two faces meet at all but smoothly the one curve is the next face's, and comes to a
/// vertex when that one touches there. The sheet of such a part has its boundary to no
/// tolerance: seven of a boat's letters had one, 2e-5 mm wide, its sides 3e-5 of the motion
/// long and 1e-4 apart.)
fn in_doubt(part: &[FaceRun]) -> bool {
    let next = part.iter().cycle().skip(1);
    let apart = part
        .iter()
        .zip(next)
        .map(|(a, z)| (run_ends(a).1.1 - run_ends(z).0.1).abs())
        .fold(0.0, f64::max);
    let lasts = part.iter().map(|r| {
        let ts = || r.2.iter().map(|q| q.1);
        ts().fold(f64::NEG_INFINITY, f64::max) - ts().fold(f64::INFINITY, f64::min)
    });
    lasts.fold(0.0, f64::max) < apart
}

/// The cycles with one cut along `legs` (each its curve and its points, end to end from one
/// end of the cut to the other): a cycle with both ends is two, two cycles with an end each
/// are one. False where an end is no joint of the cycles' runs, and where a part it would
/// split off lies within the doubt about its own corners ([`in_doubt`]). A cut only makes
/// the sheets' fit easier: the parts have together the boundary the one had
/// (`lean/Sweep/Fold.lean`, `boundary_merge`), and one may always be left out.
///
/// `holes`: the curves of the boundaries that are holes. A cut joins a hole to what it is
/// in, never two parts of an outline: where two contacts come to one vertex at two instants
/// a cut at either divides the same two parts, and the second sewed them up again along
/// itself.
pub(super) fn cut_cycles(
    cycles: &mut Vec<Vec<FaceRun>>,
    legs: &[(usize, Vec<(P2, f64)>)],
    holes: &std::collections::HashSet<usize>,
) -> bool {
    let ends = (
        legs.first().and_then(|l| l.1.first()),
        legs.last().and_then(|l| l.1.last()),
    );
    let (Some(&first), Some(&last)) = ends else {
        return false;
    };
    let (from, to) = (joints(cycles, first), joints(cycles, last));
    let there: Vec<FaceRun> = legs
        .iter()
        .map(|l| (l.0, true, l.1.clone(), None))
        .collect();
    let back: Vec<FaceRun> = legs
        .iter()
        .rev()
        .map(|l| (l.0, false, l.1.clone(), None))
        .collect();
    // The runs of a cycle after its j-th, all the way round to it.
    let round = |cycle: &[FaceRun], j: usize| -> Vec<FaceRun> {
        let n = cycle.len();
        (1..=n).map(|k| cycle[(j + k) % n].clone()).collect()
    };
    // Of one cycle's joints at an end of the cut, the one the cut leaves by: a hole joined to
    // the outline at its tip has the outline pass the tip twice, and the cut that goes on
    // across lies on the side of the hole's nearer way off (`lean/Sweep/Tip.lean`,
    // `nearer_side`). By the other the two parts were sewn crosswise, the hole's whole
    // boundary to the part under it.
    let nearest = |at: &[(usize, usize)], c: usize, leg: Option<V3>| -> Vec<usize> {
        let mut of: Vec<([f64; 2], usize)> = (at.iter())
            .filter(|j| j.0 == c)
            .map(|&(_, j)| {
                let n = cycles[c].len();
                let ways = [
                    way_off(&cycles[c][j], false),
                    way_off(&cycles[c][(j + 1) % n], true),
                ];
                let mut near = ways.map(|w| match (w, leg) {
                    (Some(w), Some(leg)) => w.dot(&leg),
                    _ => -1.0,
                });
                near.sort_by(|a, z| z.total_cmp(a));
                (near, j)
            })
            .collect();
        of.sort_by(|a, z| (z.0[0].total_cmp(&a.0[0])).then(z.0[1].total_cmp(&a.0[1])));
        of.into_iter().map(|j| j.1).collect()
    };
    let (leaves, comes) = (
        there.first().and_then(|r| way_off(r, true)),
        there.last().and_then(|r| way_off(r, false)),
    );
    let same = from.iter().find_map(|&(c, _)| {
        let (ps, qs) = (nearest(&from, c, leaves), nearest(&to, c, comes));
        ps.iter()
            .find_map(|&p| qs.iter().find(|&&q| q != p).map(|&q| (c, p, q)))
    });
    if let Some((c, p, q)) = same {
        let n = cycles[c].len();
        let whole = round(&cycles[c], p);
        // (From the cut's first point round to its last, then back along it.)
        let reach = (q + n - p) % n;
        let mut a: Vec<FaceRun> = whole[..reach].to_vec();
        a.extend(back);
        let mut b: Vec<FaceRun> = whole[reach..].to_vec();
        b.extend(there);
        if in_doubt(&a) || in_doubt(&b) {
            return false;
        }
        cycles[c] = a;
        cycles.push(b);
        return true;
    }
    let Some(&(c, p)) = from.first() else {
        return false;
    };
    let Some(&(d, q)) = to.iter().find(|j| j.0 != c) else {
        return false;
    };
    let outline = |cycle: &[FaceRun]| {
        let mut on_edges = cycle.iter().filter(|r| r.3.is_some());
        on_edges.any(|r| !holes.contains(&r.0))
    };
    if outline(&cycles[c]) && outline(&cycles[d]) {
        return false;
    }
    let mut merged = round(&cycles[c], p);
    merged.extend(there);
    merged.extend(round(&cycles[d], q));
    merged.extend(back);
    cycles[c] = merged;
    cycles.remove(d);
    true
}

impl Env<'_> {
    /// The contacts of the faces `sliced` cut where their boundaries turn back in t and at
    /// the motion's slices, and those of `cornered` at the instants a boundary comes to a
    /// vertex of its face and [`BESIDE`] those at which the contact crosses itself: the
    /// curves split at the cuts' ends (each piece its own curve, in
    /// the old one's place), the contacts at the motion's ends with their curves' new
    /// numbers, and the cuts.
    pub(super) fn time_cuts(
        &self,
        arcs: Vec<LeadArc>,
        links: Vec<TimeLink>,
        sliced: &[usize],
        cornered: &[usize],
    ) -> (Vec<LeadArc>, Vec<TimeLink>, Vec<TimeCut>) {
        use rayon::prelude::*;
        let told = crate::native::env_flag!("CADRS_SWEEP_DEBUG");
        if sliced.is_empty() {
            return (arcs, links, Vec::new());
        }
        // (The same faces of the same curves cut again, as when one more face is cut at
        // its corners: what was found the first time.)
        let again = self.cuts_made.turns.get().filter(|kept| kept.0 == sliced);
        let by_face: Vec<(Vec<Found>, [usize; 5])> = match again {
            Some(kept) => kept.1.clone(),
            None => {
                let made: Vec<(Vec<Found>, [usize; 5])> = sliced
                    .par_iter()
                    .map(|&face| self.face_cuts(face, &arcs, &links))
                    .collect();
                self.cuts_made
                    .turns
                    .get_or_init(|| (sliced.to_vec(), made.clone()));
                made
            }
        };
        // (And so a face's cuts at the slices, where its corners are the same.)
        let again = self
            .cuts_made
            .turns
            .get()
            .is_some_and(|kept| kept.0 == sliced);
        let mut found: Vec<Found> = Vec::new();
        let mut n = [0usize; 5];
        for (cuts, counted) in by_face {
            found.extend(cuts);
            for k in 0..n.len() {
                n[k] += counted[k];
            }
        }
        if told {
            eprintln!(
                "  contact set: {} cuts where a contact's boundary turns back in t ({} turns, {} of them tips, {} cuts that reach no curve; {} crossings of a contact with itself looked for, {} found)",
                found.len(),
                n[0],
                n[1],
                n[2],
                n[3],
                n[4]
            );
        }
        let (arcs, links, mut cuts) = Self::split_at(arcs, links, found);
        let arcs = self.pieces_refined(arcs);
        let by_face: Vec<(Vec<Found>, [usize; 2])> = sliced
            .par_iter()
            .map(|&face| {
                // (The instants one of the face's curves ends at a vertex.)
                let mut corners: Vec<f64> = arcs
                    .iter()
                    .filter(|a| cornered.contains(&face) && a.faces.contains(&face))
                    .flat_map(|a| a.ends)
                    .filter_map(|end| match end {
                        ArcEnd::Vertex(_, t) => Some(t),
                        _ => None,
                    })
                    .collect();
                // And the instants beside one at which its contact crosses itself: about the
                // crossing the contact is a sheet over its face or over a plane, the rest
                // of the part over the face's u or v and t, and no one of them holds both
                // (a torus's part from such a crossing to the next slice never fitted).
                if cornered.contains(&face) {
                    corners.extend(
                        cuts.iter()
                            .filter(|c| c.face == face && c.legs.len() > 1)
                            .flat_map(|c| [c.t - BESIDE, c.t + BESIDE]),
                    );
                }
                corners.sort_by(f64::total_cmp);
                // (One corner where two edges' curves find a vertex's instant a little
                // apart, by the measure the faces' cycles join such ends by: cut at both,
                // the boat's face 1444 had a sliver a millionth of the motion thick.)
                corners.dedup_by(|a, z| (*a - *z).abs() <= 100.0 * tol::DIFF_STEP);
                let key = (
                    face,
                    corners.iter().map(|t| t.to_bits()).collect::<Vec<u64>>(),
                );
                let kept = |slices: &Slices| slices.lock().ok()?.get(&key).cloned();
                if again && let Some(made) = kept(&self.cuts_made.slices) {
                    return made;
                }
                let made = self.slice_cuts(face, &arcs, &links, &cuts, &corners);
                if again && let Ok(mut slices) = self.cuts_made.slices.lock() {
                    slices.insert(key, made.clone());
                }
                made
            })
            .collect();
        let mut found: Vec<Found> = Vec::new();
        let mut n = [0usize; 2];
        for (more, counted) in by_face {
            found.extend(more);
            n = [n[0] + counted[0], n[1] + counted[1]];
        }
        if told {
            eprintln!(
                "  contact set: {} cuts where a contact of {} faces passes one of the motion's {SLICES} slices ({} passings, {} cuts that reach no curve)",
                found.len(),
                sliced.len(),
                n[0],
                n[1]
            );
        }
        let (arcs, links, more) = Self::split_at(arcs, links, found);
        let arcs = self.pieces_refined(arcs);
        cuts.extend(more);
        (arcs, links, cuts)
    }

    /// The curves with each piece one was split into followed as closely as the whole was
    /// ([`Env::lead_refined`]).
    fn pieces_refined(&self, mut arcs: Vec<LeadArc>) -> Vec<LeadArc> {
        use rayon::prelude::*;
        arcs.par_iter_mut()
            .filter(|a| a.ends.iter().any(|end| matches!(end, ArcEnd::Split(_))))
            .for_each(|a| {
                a.pts = self.lead_refined(a.edge, a.faces[0], std::mem::take(&mut a.pts));
            });
        arcs
    }

    /// The curves split at the ends of the cuts `found` (each piece its own curve, in the
    /// old one's place), the contacts at the motion's ends with their curves' new numbers,
    /// and the cuts.
    fn split_at(
        arcs: Vec<LeadArc>,
        links: Vec<TimeLink>,
        found: Vec<Found>,
    ) -> (Vec<LeadArc>, Vec<TimeLink>, Vec<TimeCut>) {
        if found.is_empty() {
            return (arcs, links, Vec::new());
        }
        // Each curve's points to split it at, in its order: (place along, point).
        let mut at: Vec<Vec<(f64, P2)>> = vec![Vec::new(); arcs.len()];
        for f in &found {
            for &(i, p) in &f.ends {
                let pts = &arcs[i].pts;
                let place = match pts.iter().position(|q| *q == p) {
                    Some(m) => m as f64,
                    None => {
                        // (A new point: in the piece of the curve it is nearest.)
                        let k = (0..pts.len().saturating_sub(1))
                            .min_by(|&a, &z| {
                                let off = |k: usize| {
                                    let (d, w) = (pts[k + 1] - pts[k], p - pts[k]);
                                    let s = (w.dot(&d) / d.norm_squared().max(tol::TINY))
                                        .clamp(0.0, 1.0);
                                    (w - d * s).norm()
                                };
                                off(a).total_cmp(&off(z))
                            })
                            .unwrap_or(0);
                        let (d, w) = (pts[k + 1] - pts[k], p - pts[k]);
                        let s = w.dot(&d) / d.norm_squared().max(tol::TINY);
                        k as f64 + s.clamp(tol::DIFF_STEP_FINE, 1.0 - tol::DIFF_STEP_FINE)
                    }
                };
                at[i].push((place, p));
            }
        }
        let mut out: Vec<LeadArc> = Vec::with_capacity(arcs.len() + 2 * found.len());
        // Each old curve's first and last piece.
        let mut pieces: Vec<(usize, usize)> = Vec::with_capacity(arcs.len());
        for (i, a) in arcs.iter().enumerate() {
            let mut at = std::mem::take(&mut at[i]);
            at.sort_by(|p, q| p.0.total_cmp(&q.0));
            at.dedup_by(|p, q| p.1 == q.1);
            let closed = a.ends[0] == ArcEnd::Closed;
            let last = (a.pts.len() - 1) as f64;
            // (An open curve's own ends split nothing; a closed one's two are one point.)
            if closed {
                for p in &mut at {
                    if p.0 == last {
                        p.0 = 0.0;
                    }
                }
                at.sort_by(|p, q| p.0.total_cmp(&q.0));
                at.dedup_by(|p, q| p.0 == q.0);
            } else {
                at.retain(|p| p.0 > 0.0 && p.0 < last);
            }
            let first = out.len();
            if at.is_empty() {
                out.push(a.clone());
                pieces.push((first, first));
                continue;
            }
            // The curve's points with the new ones among them, and where each split falls.
            let mut pts: Vec<P2> = Vec::with_capacity(a.pts.len() + at.len());
            let mut splits: Vec<usize> = Vec::new();
            let mut next = 0;
            for (m, q) in a.pts.iter().enumerate() {
                while next < at.len() && at[next].0 < m as f64 {
                    splits.push(pts.len());
                    pts.push(at[next].1);
                    next += 1;
                }
                if next < at.len() && at[next].0 == m as f64 {
                    splits.push(pts.len());
                    next += 1;
                }
                pts.push(*q);
            }
            let piece = |pts: Vec<P2>, ends: [ArcEnd; 2]| LeadArc {
                edge: a.edge,
                faces: a.faces.clone(),
                pts,
                ends,
                source: a.source,
            };
            if closed {
                // (From each split round to the next, the last through the curve's joint.)
                let n = pts.len() - 1;
                for (x, &from) in splits.iter().enumerate() {
                    let to = splits[(x + 1) % splits.len()];
                    let steps = match to > from {
                        true => to - from,
                        false => to + n - from,
                    };
                    let run: Vec<P2> = (0..=steps).map(|k| pts[(from + k) % n]).collect();
                    out.push(piece(
                        run,
                        [ArcEnd::Split(pts[from]), ArcEnd::Split(pts[to])],
                    ));
                }
            } else {
                let mut from = 0;
                for &to in splits.iter().chain([&(pts.len() - 1)]) {
                    out.push(piece(
                        pts[from..=to].to_vec(),
                        [
                            match from {
                                0 => a.ends[0],
                                _ => ArcEnd::Split(pts[from]),
                            },
                            match to == pts.len() - 1 {
                                true => a.ends[1],
                                false => ArcEnd::Split(pts[to]),
                            },
                        ],
                    ));
                    from = to;
                }
            }
            pieces.push((first, out.len() - 1));
        }
        let moved = |(i, k): (usize, usize)| match k {
            0 => (pieces[i].0, 0),
            _ => (pieces[i].1, 1),
        };
        let links = links
            .into_iter()
            .map(|l| TimeLink {
                from: moved(l.from),
                to: l.to.map(moved),
                ..l
            })
            .collect();
        (out, links, found.into_iter().map(|f| f.cut).collect())
    }

    /// A face's cuts, and how many: turns of its boundaries within the motion, those of them
    /// that are tips, cuts that reach no curve, crossings of its contact with itself that
    /// its boundaries' turns ask for, and those found.
    fn face_cuts(
        &self,
        face: usize,
        arcs: &[LeadArc],
        links: &[TimeLink],
    ) -> (Vec<Found>, [usize; 5]) {
        let slack = tol::DIFF_STEP;
        let surf = &self.b.faces[face].surf;
        let mut found: Vec<Found> = Vec::new();
        let mut n = [0usize; 5];
        let (cycles, _) = self.face_cycles(face, arcs, links);
        // (`CADRS_SWEEP_CELL=<face>`: its boundaries' curves and their ends.)
        let shown = crate::native::env_flag!("CADRS_SWEEP_DEBUG")
            && std::env::var("CADRS_SWEEP_CELL")
                .ok()
                .and_then(|v| v.parse::<usize>().ok())
                == Some(face);
        let fine = |uvs: Vec<P2>, t: f64| {
            refined(
                uvs,
                &|p, q| self.contact_between(face, t, p, q),
                &|q| self.world(&surf.eval(q.x, q.y), t),
                0.25 * tol::REL_CONFUSION * self.size,
            )
        };
        // The instants its contact may cross itself between, and how many times.
        let mut crossed: Option<([f64; 2], usize)> = None;
        for cycle in &cycles {
            if shown {
                eprintln!("    face {face}: a boundary of {} curves", cycle.len());
                for &(i, back) in cycle {
                    let a = &arcs[i];
                    eprintln!(
                        "      curve {i} on edge {} (vertices {:?}) back {back}: from {:.5?} to {:.5?}, ends {:?}",
                        a.edge,
                        self.b.edges[a.edge].v,
                        a.pts[0],
                        a.pts[a.pts.len() - 1],
                        a.ends
                    );
                }
            }
            // The boundary's points the way round: (curve, which of its points, t).
            let mut ring: Vec<(usize, usize, f64)> = Vec::new();
            for &(i, back) in cycle {
                let n = arcs[i].pts.len();
                let at = |k: usize| (i, k, arcs[i].pts[k].y);
                match back {
                    true => ring.extend((0..n).rev().map(at)),
                    false => ring.extend((0..n).map(at)),
                }
            }
            let ts: Vec<f64> = ring.iter().map(|p| p.2).collect();
            let turns = turn_backs(&ts, slack);
            // (Two turns: a lowest and a highest instant, and two sides between them.)
            if turns.len() <= 2 {
                continue;
            }
            // Lowest instants the contact begins at, highest it goes on past.
            let (mut begun, mut passed) = (0usize, 0usize);
            for (x, &k) in turns.iter().enumerate() {
                let (i, m, t) = ring[k];
                let lowest = x % 2 == 0;
                if t <= slack || t >= 1.0 - slack {
                    begun += usize::from(lowest);
                    continue;
                }
                n[0] += 1;
                // At the turning point itself, not the curve's point beside it: between that
                // point's instant and the turn's the contact leaves the face there, and the
                // way along it that goes out makes no cut.
                let turn = self.turn_at(&arcs[i], m).unwrap_or(arcs[i].pts[m]);
                let t = turn.y;
                let from = self.uv_on(face, arcs[i].edge, turn.x);
                let ways = self.contact_ways(face, t, from, ENTER);
                if shown {
                    eprintln!(
                        "    face {face}: a turn at t {t:.9} (its curve's point at {:.9}; lowest {lowest}) on edge {} at ({:.5} {:.5}), {} ways in, to {:?}",
                        arcs[i].pts[m].y,
                        arcs[i].edge,
                        from.x,
                        from.y,
                        ways.len(),
                        ways.iter()
                            .map(|w| w.last().map(|q| format!(
                                "({:.5} {:.5}) by {}",
                                q.x,
                                q.y,
                                w.len()
                            )))
                            .collect::<Vec<_>>()
                    );
                }
                n[1] += usize::from(ways.is_empty());
                begun += usize::from(lowest && ways.is_empty());
                passed += usize::from(!lowest && !ways.is_empty());
                for mut uvs in ways {
                    let Some((end, uv)) = self.cut_end(face, arcs, t, &uvs, Some((i, m))) else {
                        if shown {
                            eprintln!("    face {face}: the cut at t {t:.6} reaches no curve");
                        }
                        n[2] += 1;
                        continue;
                    };
                    // (A cut between two turning points is found from both.)
                    if self.cut_twice(face, &found, t, &from, &uv) {
                        if shown {
                            eprintln!("    face {face}: the cut at t {t:.6} is found twice");
                        }
                        continue;
                    }
                    if shown {
                        eprintln!(
                            "    face {face}: the cut at t {t:.9} ends on curve {} at ({:.6} {:.6}); followed by {:.6?}",
                            end.0,
                            uv.x,
                            uv.y,
                            uvs.iter().map(|q| (q.x, q.y)).collect::<Vec<_>>()
                        );
                    }
                    uvs.push(uv);
                    found.push(Found {
                        cut: TimeCut {
                            face,
                            t,
                            legs: vec![fine(uvs, t)],
                        },
                        ends: vec![(i, turn), end],
                    });
                }
            }
            // A part with one boundary begins once more than it is passed and crosses
            // itself: each further beginning is a crossing (the part's Euler number).
            let more = begun.saturating_sub(passed + 1);
            if more > 0 {
                let (lo, hi) = ts
                    .iter()
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &t| {
                        (lo.min(t), hi.max(t))
                    });
                let (span, of) = crossed.get_or_insert(([lo, hi], 0));
                *span = [span[0].min(lo), span[1].max(hi)];
                *of += more;
            }
        }
        let Some((span, of)) = crossed else {
            return (found, n);
        };
        n[3] += of;
        for (at, t, ways) in self.crossings(face, span) {
            // Each way out of the crossing, to the boundary.
            let mut out: Vec<(Vec<P2>, (usize, P2))> = Vec::new();
            for way in [ways[0], -ways[0], ways[1], -ways[1]] {
                let Some(mut uvs) = self.contact_along(face, t, at, way) else {
                    n[2] += 1;
                    continue;
                };
                let Some((end, uv)) = self.cut_end(face, arcs, t, &uvs, None) else {
                    n[2] += 1;
                    continue;
                };
                uvs.push(uv);
                let mut uvs = fine(uvs, t);
                // (From the boundary to the crossing.)
                uvs.reverse();
                out.push((uvs, end));
            }
            if shown {
                eprintln!(
                    "    face {face}: its contact crosses itself at ({:.5} {:.5}) at t {t:.6}, {} ways out reach the boundary",
                    at.x,
                    at.y,
                    out.len()
                );
            }
            let mut out = out.into_iter();
            // Two of them are one cut through the crossing; each other then ends at it.
            let (Some((first, a)), Some((mut second, z))) = (out.next(), out.next()) else {
                continue;
            };
            n[4] += 1;
            second.reverse();
            found.push(Found {
                cut: TimeCut {
                    face,
                    t,
                    legs: vec![first, second],
                },
                ends: vec![a, z],
            });
            for (leg, end) in out {
                found.push(Found {
                    cut: TimeCut {
                        face,
                        t,
                        legs: vec![leg],
                    },
                    ends: vec![end],
                });
            }
        }
        (found, n)
    }

    /// Whether a cut at t from `from` to `to` is one of `found` the other way.
    fn cut_twice(&self, face: usize, found: &[Found], t: f64, from: &P2, to: &P2) -> bool {
        let surf = &self.b.faces[face].surf;
        let world = |q: &P2| self.world(&surf.eval(q.x, q.y), t);
        let near = tol::REL_POINT * self.size;
        found.iter().any(|f| {
            let (Some(a), Some(z)) = (
                f.cut.legs.first().and_then(|l| l.first()),
                f.cut.legs.last().and_then(|l| l.last()),
            ) else {
                return false;
            };
            (f.cut.t - t).abs() <= tol::DIFF_STEP
                && (world(a) - world(to)).norm() <= near
                && (world(z) - world(from)).norm() <= near
        })
    }

    /// A boundary of a face's contact as runs: each of its curves with its points in the
    /// face's (u, v) and t, and between two curves joined at the motion's start or end the
    /// contact across the face there, where it has a length. Each with what it is; a run's
    /// own number is the curve's of `arcs`, or none.
    pub(super) fn face_runs(
        &self,
        face: usize,
        cycle: &[(usize, bool)],
        arcs: &[LeadArc],
        links: &[TimeLink],
    ) -> Vec<(Shared, FaceRun)> {
        let mut run = Vec::new();
        for (k, &(i, back)) in cycle.iter().enumerate() {
            let a = &arcs[i];
            // (A curve of one point joins those either side of it and is no run.)
            let span = self.b.edges[a.edge].t;
            let point = a.pts.iter().all(|q| {
                let d = q - a.pts[0];
                (d.x / (span[1] - span[0])).abs().max(d.y.abs()) <= tol::DIFF_STEP
            });
            if !point {
                run.push((
                    Shared::Lead(i),
                    (
                        i,
                        !back,
                        a.pts
                            .iter()
                            .map(|q| (self.uv_on(face, a.edge, q.x), q.y))
                            .collect(),
                        Some((a.edge, a.pts.clone())),
                    ),
                ));
            }
            // The end it is left by, and the end the next is entered at.
            let far = (i, usize::from(!back));
            let (j, next_back) = cycle[(k + 1) % cycle.len()];
            let near = (j, usize::from(next_back));
            let joins = |l: &TimeLink| {
                l.face == face
                    && ((l.from == far && l.to == Some(near))
                        || (l.from == near && l.to == Some(far)))
            };
            if let Some((li, l)) = links.iter().enumerate().find(|(_, l)| joins(l))
                && !self.link_is_point(l)
            {
                run.push((
                    Shared::Link(li),
                    (
                        usize::MAX,
                        l.from == far,
                        l.uvs
                            .iter()
                            .map(|&q| (q, f64::from(u8::from(l.end))))
                            .collect(),
                        None,
                    ),
                ));
            }
        }
        run
    }

    /// Where the curve `a` turns back in t beside its point m, in the edge's (s, t): there its
    /// first face's lead and that lead's slope along the edge are both zero. None at the
    /// curve's ends, or with no such point between the two points about m.
    fn turn_at(&self, a: &LeadArc, m: usize) -> Option<P2> {
        let first = a.faces.first()?;
        let k = self.edge_faces[a.edge].iter().position(|f| f == first)?;
        let (p, x, q) = (
            *a.pts.get(m.checked_sub(1)?)?,
            *a.pts.get(m)?,
            *a.pts.get(m + 1)?,
        );
        if (p.x - x.x) * (q.x - x.x) >= 0.0 {
            return None;
        }
        let e = &self.b.edges[a.edge];
        let h = tol::DIFF_STEP * (e.t[1] - e.t[0]);
        let g = |s: f64, t: f64| self.edge_lead(a.edge, k, s, t);
        // The curve's instant at s, and the lead's slope along the edge there.
        let at = |s: f64| {
            let beside = if (s - x.x) * (p.x - x.x) > 0.0 { p } else { q };
            let mut t = x.y + (beside.y - x.y) * (s - x.x) / (beside.x - x.x);
            for _ in 0..8 {
                let rate =
                    (g(s, t + tol::DIFF_STEP) - g(s, t - tol::DIFF_STEP)) / (2.0 * tol::DIFF_STEP);
                if rate.abs() <= tol::TINY {
                    return None;
                }
                let step = g(s, t) / rate;
                t -= step;
                if step.abs() <= tol::STALL {
                    break;
                }
            }
            t.is_finite()
                .then(|| (t, (g(s + h, t) - g(s - h, t)) / (2.0 * h)))
        };
        let (fa, fz) = (at(p.x)?.1, at(q.x)?.1);
        if fa * fz > 0.0 {
            return None;
        }
        let s = crate::native::math::bracket_root(|s| at(s).map(|x| x.1), (p.x, fa), (q.x, fz));
        let t = at(s)?.0;
        // (A turn no nearer the curve's point than that point's neighbours is another's.)
        let reach = (p.y - x.y).abs().max((q.y - x.y).abs()) + tol::DIFF_STEP;
        ((t - x.y).abs() <= reach && (0.0..=1.0).contains(&t)).then(|| P2::new(s, t))
    }

    /// The point of the curve `a` between its points w and w + 1 where it is at t, in the
    /// edge's (s, t): where the face's lead along the edge is zero then.
    fn arc_at(&self, face: usize, a: &LeadArc, w: usize, t: f64) -> Option<P2> {
        let k = self.edge_faces[a.edge].iter().position(|&f| f == face)?;
        let e = &self.b.edges[a.edge];
        let span = e.t[1] - e.t[0];
        let (p, q) = (*a.pts.get(w)?, *a.pts.get(w + 1)?);
        // (One of the curve's own points where it is at t.)
        if let Some(own) = [p, q]
            .into_iter()
            .find(|x| (x.y - t).abs() <= tol::DIFF_STEP_FINE)
        {
            return Some(own);
        }
        let mut s = p.x + (q.x - p.x) * (t - p.y) / (q.y - p.y);
        if !s.is_finite() {
            return None;
        }
        let h = tol::DIFF_STEP * span;
        for _ in 0..8 {
            let g = self.edge_lead(a.edge, k, s, t);
            let slope = (self.edge_lead(a.edge, k, s + h, t) - self.edge_lead(a.edge, k, s - h, t))
                / (2.0 * h);
            if slope.abs() <= tol::TINY {
                break;
            }
            let step = g / slope;
            // (Within its piece of the curve: a root beyond is another's.)
            let to = (s - step).clamp(p.x.min(q.x), p.x.max(q.x));
            let done = (to - s).abs() <= tol::STALL * span.abs();
            s = to;
            if done {
                break;
            }
        }
        Some(P2::new(s, t))
    }

    /// A face's cuts where a part of its contact (as `cuts` leave it) passes one of the
    /// motion's slices or an instant of `also`; and how many passings, and cuts that reach
    /// no curve.
    fn slice_cuts(
        &self,
        face: usize,
        arcs: &[LeadArc],
        links: &[TimeLink],
        cuts: &[TimeCut],
        also: &[f64],
    ) -> (Vec<Found>, [usize; 2]) {
        let surf = &self.b.faces[face].surf;
        let mut found: Vec<Found> = Vec::new();
        let mut n = [0usize; 2];
        let slices = SLICES;
        let (cycles, _) = self.face_cycles(face, arcs, links);
        if cycles.is_empty() || slices < 2 {
            return (found, n);
        }
        let runs: Vec<Vec<FaceRun>> = cycles
            .iter()
            .map(|c| {
                self.face_runs(face, c, arcs, links)
                    .into_iter()
                    .map(|r| r.1)
                    .collect()
            })
            .collect();
        let within = self.holes_among(face, &runs);
        for (k, run) in runs.iter().enumerate() {
            // (A contact with a hole keeps to its cuts where its boundary turns back.)
            if within[k].is_some() || within.contains(&Some(k)) {
                continue;
            }
            let mut parts: Vec<Vec<FaceRun>> = vec![run.clone()];
            for c in cuts.iter().filter(|c| c.face == face) {
                let legs: Vec<(usize, Vec<(P2, f64)>)> = c
                    .legs
                    .iter()
                    .map(|l| (usize::MAX, l.iter().map(|&q| (q, c.t)).collect()))
                    .collect();
                cut_cycles(&mut parts, &legs, &Default::default());
            }
            for part in &parts {
                let (first, last) = part
                    .iter()
                    .flat_map(|r| r.2.iter())
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, z), q| {
                        (a.min(q.1), z.max(q.1))
                    });
                // (Not by an end of the part: a slice there leaves a sliver.)
                let apart = tol::TANGENT.max(tol::TANGENT * (last - first));
                let at: Vec<f64> = (1..slices)
                    .map(|k| k as f64 / slices as f64)
                    .chain(also.iter().copied())
                    .filter(|t| *t > first + apart && *t < last - apart)
                    .collect();
                if crate::native::env_flag!("CADRS_SWEEP_DEBUG")
                    && std::env::var("CADRS_SWEEP_CELL")
                        .ok()
                        .and_then(|v| v.parse::<usize>().ok())
                        == Some(face)
                {
                    eprintln!(
                        "    face {face}: a part of {} runs over t {first:.6}..{last:.6} sliced at {at:?}",
                        part.len()
                    );
                }
                for t in at {
                    n[0] += 1;
                    for r in part {
                        let Some((_, pts)) = &r.3 else {
                            continue;
                        };
                        let i = r.0;
                        for w in 0..pts.len().saturating_sub(1) {
                            // (A point of the curve at the instant itself is the
                            // crossing of the piece that comes up to it.)
                            if (pts[w].y < t) == (pts[w + 1].y < t) {
                                continue;
                            }
                            let Some(start) = self.arc_at(face, &arcs[i], w, t) else {
                                continue;
                            };
                            let from = self.uv_on(face, arcs[i].edge, start.x);
                            let mut uvs = self.contact_across(face, t, from);
                            let Some((end, uv)) = self.cut_end(face, arcs, t, &uvs, None) else {
                                n[1] += 1;
                                if std::env::var("CADRS_SWEEP_CELL")
                                    .ok()
                                    .and_then(|v| v.parse::<usize>().ok())
                                    == Some(face)
                                {
                                    eprintln!(
                                        "    face {face}: at t {t:.6} from curve {i} at {start:.5?} ({from:.5?}): {} points to {:.5?}, lead there {:.2e}",
                                        uvs.len(),
                                        uvs.last(),
                                        uvs.last().map_or(0.0, |q| self.lead(face, *q, t))
                                    );
                                }
                                continue;
                            };
                            if self.cut_twice(face, &found, t, &from, &uv) {
                                continue;
                            }
                            // (At a vertex two of the face's curves may come up to the
                            // instant, and a cut where the boundary turns back may be
                            // there already: the same cut is made once.)
                            let made = |line: &[Vec<P2>]| {
                                let (Some(a), Some(z)) = (
                                    line.first().and_then(|l| l.first()),
                                    line.last().and_then(|l| l.last()),
                                ) else {
                                    return false;
                                };
                                let world = |q: &P2| self.world(&surf.eval(q.x, q.y), t);
                                let near = tol::REL_POINT * self.size;
                                let same = |p: &P2, q: &P2| (world(p) - world(q)).norm() <= near;
                                same(a, &from) && same(z, &uv) || same(a, &uv) && same(z, &from)
                            };
                            if !also.is_empty()
                                && found.iter().map(|f| &f.cut).chain(cuts.iter()).any(|c| {
                                    c.face == face
                                        && (c.t - t).abs() <= tol::DIFF_STEP
                                        && made(&c.legs)
                                })
                            {
                                continue;
                            }
                            if std::env::var("CADRS_SWEEP_CELL")
                                .ok()
                                .and_then(|v| v.parse::<usize>().ok())
                                == Some(face)
                            {
                                eprintln!(
                                    "    face {face}: the slice at t {t:.9} from curve {i} ends on curve {} at ({:.6} {:.6}); followed by {:.6?}, the lead's slope there {:.4?}",
                                    end.0,
                                    uv.x,
                                    uv.y,
                                    uvs.iter().map(|q| (q.x, q.y)).collect::<Vec<_>>(),
                                    uvs.iter()
                                        .map(|q| {
                                            let h = tol::DIFF_STEP;
                                            let g =
                                                |u: f64, v: f64| self.lead(face, P2::new(u, v), t);
                                            (
                                                (g(q.x + h, q.y) - g(q.x - h, q.y)) / (2.0 * h),
                                                (g(q.x, q.y + h) - g(q.x, q.y - h)) / (2.0 * h),
                                            )
                                        })
                                        .collect::<Vec<_>>()
                                );
                            }
                            uvs.push(uv);
                            let legs = vec![refined(
                                uvs,
                                &|p, q| self.contact_between(face, t, p, q),
                                &|q| self.world(&surf.eval(q.x, q.y), t),
                                0.25 * tol::REL_CONFUSION * self.size,
                            )];
                            found.push(Found {
                                cut: TimeCut { face, t, legs },
                                ends: vec![(i, start), end],
                            });
                        }
                    }
                }
            }
        }
        (found, n)
    }

    /// The lines of u and of v beside each point a face's contact crosses itself at, to cut
    /// the face along: about such a point the contact is a sheet over the face (its instant
    /// given by u and v), far along either way through it a sheet over u or v and t, and
    /// none of them holds a part that reaches from the point along a way (a torus's part
    /// between such a crossing and the next cut never fitted).
    pub(in super::super) fn beside_crossings(&self, face: usize) -> (Vec<f64>, Vec<f64>) {
        /// How far beside a crossing the face is cut, by its box: at the most, and the
        /// times that is halved while the contact is no sheet over the face within it.
        const BESIDE: (f64, usize) = (0.125, 4);
        /// The points a side at which the contact within the lines is asked for.
        const ASKED: usize = 5;
        let mut all = self.polys[face].iter().flatten();
        let Some(&first) = all.next() else {
            return (Vec::new(), Vec::new());
        };
        let (lo, hi) = all.fold((first, first), |(lo, hi), p| (lo.inf(p), hi.sup(p)));
        let size = hi - lo;
        let slope = |q: P2, t: f64| {
            let h = tol::DIFF_STEP;
            (self.lead(face, q, t + h) - self.lead(face, q, t - h)) / (2.0 * h)
        };
        // The instant of the contact at a point of the face, from one near: where the lead's
        // slope in t keeps the sign `up` all the way there.
        let instant = |q: P2, from: f64, up: bool| -> Option<f64> {
            let mut t = from;
            for _ in 0..16 {
                let (g, d) = (self.lead(face, q, t), slope(q, t));
                if (d > 0.0) != up || d.abs() <= tol::TINY {
                    return None;
                }
                let step = g / d;
                t -= step;
                if !(-0.5..=1.5).contains(&t) {
                    return None;
                }
                if step.abs() <= tol::REL {
                    return Some(t);
                }
            }
            None
        };
        let (mut us, mut vs) = (Vec::new(), Vec::new());
        for (q, t, _) in self.crossings(face, [0.0, 1.0]) {
            let up = slope(q, t) > 0.0;
            // Whether the contact is a sheet over the face within `by` of the box about q.
            let sheet = |by: f64| {
                (0..ASKED * ASKED).all(|k| {
                    let part = |i: usize| 2.0 * i as f64 / (ASKED - 1) as f64 - 1.0;
                    let (a, z) = (part(k % ASKED), part(k / ASKED));
                    // (From the crossing a quarter of the way at a time.)
                    (1..=4)
                        .try_fold(t, |from, n| {
                            let w = 0.25 * n as f64 * by;
                            instant(
                                P2::new(q.x + a * w * size.x, q.y + z * w * size.y),
                                from,
                                up,
                            )
                        })
                        .is_some()
                })
            };
            let mut by = BESIDE.0;
            for _ in 0..BESIDE.1 {
                if sheet(by) {
                    break;
                }
                by *= 0.5;
            }
            us.extend([q.x - by * size.x, q.x + by * size.x]);
            vs.extend([q.y - by * size.y, q.y + by * size.y]);
        }
        (us, vs)
    }

    /// Where a face's contact crosses itself at an instant within `span`: a point of the
    /// face and an instant at which its lead and the lead's slopes over the face are zero
    /// and the lead is a saddle; each with the two ways the contact runs through the point
    /// then, in the measure of the face's box.
    fn crossings(&self, face: usize, span: [f64; 2]) -> Vec<(P2, f64, [V2; 2])> {
        /// Seeds a side of the face's box, and instants.
        const SEEDS: (usize, usize) = (6, 12);
        type M3 = nalgebra::Matrix3<f64>;
        let polys = &self.polys[face];
        let mut all = polys.iter().flatten();
        let Some(&first) = all.next() else {
            return Vec::new();
        };
        let (lo, hi) = all.fold((first, first), |(lo, hi), p| (lo.inf(p), hi.sup(p)));
        let size = (hi - lo).map(|x| x.max(tol::TINY));
        // The lead over (the box's measure of u, of v, t).
        let uv = |z: &V3| P2::new(lo.x + size.x * z.x, lo.y + size.y * z.y);
        let g = |z: &V3| self.lead(face, uv(z), z.z);
        let h = tol::TANGENT;
        // The lead, its slopes and theirs.
        let jet = |z: &V3| -> (f64, V3, M3) {
            let e = |i: usize| {
                let mut d = V3::zeros();
                d[i] = h;
                d
            };
            let g0 = g(z);
            let (mut d1, mut d2) = (V3::zeros(), M3::zeros());
            for i in 0..3 {
                let (p, m) = (g(&(z + e(i))), g(&(z - e(i))));
                d1[i] = (p - m) / (2.0 * h);
                d2[(i, i)] = (p - 2.0 * g0 + m) / (h * h);
                for j in 0..i {
                    let c = (g(&(z + e(i) + e(j))) - g(&(z + e(i) - e(j))) - g(&(z - e(i) + e(j)))
                        + g(&(z - e(i) - e(j))))
                        / (4.0 * h * h);
                    d2[(i, j)] = c;
                    d2[(j, i)] = c;
                }
            }
            (g0, d1, d2)
        };
        let slack = tol::DIFF_STEP;
        let mut out: Vec<(V3, [V2; 2])> = Vec::new();
        let (side, instants) = SEEDS;
        for k in 0..side * side * instants {
            let part = |i: usize, of: usize| (i as f64 + 0.5) / of as f64;
            let mut z = V3::new(
                part(k % side, side),
                part(k / side % side, side),
                span[0] + (span[1] - span[0]) * part(k / (side * side), instants),
            );
            let mut at = None;
            for _ in 0..16 {
                let (g0, d1, d2) = jet(&z);
                let rows = M3::new(
                    d1.x,
                    d1.y,
                    d1.z,
                    d2[(0, 0)],
                    d2[(0, 1)],
                    d2[(0, 2)],
                    d2[(1, 0)],
                    d2[(1, 1)],
                    d2[(1, 2)],
                );
                let Some(inverse) = rows.try_inverse() else {
                    break;
                };
                let mut step = inverse * V3::new(g0, d1.x, d1.y);
                let far = step.norm();
                if !far.is_finite() {
                    break;
                }
                if far > 0.25 {
                    step *= 0.25 / far;
                }
                z -= step;
                // (Out of the box by half of it: another seed's, or none.)
                if z.x.min(z.y) < -0.5 || z.x.max(z.y) > 1.5 || z.z < -0.5 || z.z > 1.5 {
                    break;
                }
                if far <= tol::REL {
                    at = Some(d2);
                    break;
                }
            }
            let Some(d2) = at else {
                continue;
            };
            let q = uv(&z);
            let (xx, xy, yy) = (d2[(0, 0)], d2[(0, 1)], d2[(1, 1)]);
            let saddle = xy * xy - xx * yy;
            if z.z <= span[0] + slack
                || z.z >= span[1] - slack
                || saddle <= tol::DIFF_STEP * (xx * xx + yy * yy + 2.0 * xy * xy)
                || !self.face_holds(face, q.x, q.y, true)
                || out.iter().any(|o| (o.0 - z).norm() <= tol::TANGENT)
            {
                continue;
            }
            // The ways (a, b) with xx a² + 2 xy a b + yy b² zero.
            let root = saddle.sqrt();
            let ways = match xx.abs() >= yy.abs() {
                true => [V2::new(-xy + root, xx), V2::new(-xy - root, xx)],
                false => [V2::new(yy, -xy + root), V2::new(yy, -xy - root)],
            };
            let (Some(a), Some(b)) = (
                ways[0].try_normalize(tol::TINY),
                ways[1].try_normalize(tol::TINY),
            ) else {
                continue;
            };
            out.push((z, [a, b]));
        }
        out.into_iter()
            .map(|(z, ways)| (uv(&z), z.z, ways))
            .collect()
    }

    /// Where a cut that left its face (`uvs`, at t) meets the face's boundary: the curve it
    /// ends on and its point of the edge's (s, t) there, with that point in the face's
    /// (u, v). Not the point it set out from (`from`: its curve and which of its points).
    fn cut_end(
        &self,
        face: usize,
        arcs: &[LeadArc],
        t: f64,
        uvs: &[P2],
        from: Option<(usize, usize)>,
    ) -> Option<((usize, P2), P2)> {
        let surf = &self.b.faces[face].surf;
        let at = |q: &P2| surf.eval(q.x, q.y);
        // (A contact followed no step is no cut.)
        let [.., before, end] = uvs else {
            return None;
        };
        let last = at(end);
        let reach = 3.0 * (last - at(before)).norm();
        let start = at(&uvs[0]);
        let near = tol::REL_POINT * self.size;
        let mut best: Option<(f64, (usize, P2), P2)> = None;
        for (j, a) in arcs
            .iter()
            .enumerate()
            .filter(|a| a.1.faces.contains(&face))
        {
            for w in 0..a.pts.len().saturating_sub(1) {
                let (p, q) = (a.pts[w], a.pts[w + 1]);
                if (p.y - t) * (q.y - t) > 0.0 {
                    continue;
                }
                // One of the curve's own points where it is at t, else the edge's point
                // between two of them where the face's lead is zero then.
                let own = [(w, p), (w + 1, q)]
                    .into_iter()
                    .find(|x| (x.1.y - t).abs() <= tol::DIFF_STEP_FINE);
                let point = match own {
                    Some((m, x)) => {
                        if Some((j, m)) == from {
                            continue;
                        }
                        x
                    }
                    None => match self.arc_at(face, a, w, t) {
                        Some(point) => point,
                        None => continue,
                    },
                };
                let uv = self.uv_on(face, a.edge, point.x);
                let x = at(&uv);
                if (x - start).norm() <= near {
                    continue;
                }
                let far = (x - last).norm();
                if far <= reach && best.as_ref().is_none_or(|b| far < b.0) {
                    best = Some((far, (j, point), uv));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_of_instants_turns_back_where_it_falls_by_more_than_the_slack() {
        // Up to 3, a dip of 2 to 1, up to 4, down again: four turns.
        let ts = [0.0, 1.0, 3.0, 2.0, 1.0, 2.5, 4.0, 2.0, 0.5];
        assert_eq!(turn_backs(&ts, 0.1), vec![0, 2, 4, 6]);
        // The dip is within the slack: two.
        let ts = [0.0, 1.0, 3.0, 2.95, 3.5, 4.0, 2.0, 0.5];
        assert_eq!(turn_backs(&ts, 0.1), vec![0, 5]);
    }

    #[test]
    fn a_cut_between_two_joints_of_a_cycle_makes_two() {
        let p = |x: f64, y: f64| (P2::new(x, y), y);
        // A square's four sides, anticlockwise from its lower left corner.
        let side =
            |c: usize, a: (P2, f64), z: (P2, f64)| -> FaceRun { (c, true, vec![a, z], None) };
        let (a, b, c, d) = (p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0));
        let mut cycles = vec![vec![
            side(0, a, b),
            side(1, b, c),
            side(2, c, d),
            side(3, d, a),
        ]];
        assert!(cut_cycles(
            &mut cycles,
            &[(9, vec![a, c])],
            &Default::default()
        ));
        let curves = |cycle: &[FaceRun]| cycle.iter().map(|r| (r.0, r.1)).collect::<Vec<_>>();
        assert_eq!(cycles.len(), 2);
        assert_eq!(curves(&cycles[0]), vec![(0, true), (1, true), (9, false)]);
        assert_eq!(curves(&cycles[1]), vec![(2, true), (3, true), (9, true)]);
        // A second cut from the same corner, to a point no run ends at: none.
        assert!(!cut_cycles(
            &mut cycles,
            &[(8, vec![a, p(0.5, 0.5)])],
            &Default::default()
        ));
        // A cut in two pieces across the first half, and one more to their joint.
        let (m, n) = (p(0.5, 0.0), p(0.75, 0.25));
        let (ab, ba) = (side(0, a, m), side(4, m, b));
        cycles[0] = vec![ab, ba, side(1, b, c), (9, false, vec![a, c], None)];
        assert!(cut_cycles(
            &mut cycles,
            &[(5, vec![m, n]), (6, vec![n, c])],
            &Default::default()
        ));
        assert_eq!(cycles.len(), 3);
        assert_eq!(
            curves(&cycles[0]),
            vec![(4, true), (1, true), (6, false), (5, false)]
        );
        assert_eq!(
            curves(&cycles[2]),
            vec![(9, false), (0, true), (5, true), (6, true)]
        );
        assert!(cut_cycles(
            &mut cycles,
            &[(7, vec![b, n])],
            &Default::default()
        ));
        assert_eq!(cycles.len(), 4);
    }

    #[test]
    fn a_cut_joins_a_hole_to_its_outline_and_no_two_parts_of_one() {
        let p = |x: f64, y: f64| (P2::new(x, y), y);
        let on = |c: usize, a: (P2, f64), z: (P2, f64)| -> FaceRun {
            (c, true, vec![a, z], Some((c, vec![a.0, z.0])))
        };
        let (a, b, c) = (p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0));
        let (d, e, f) = (p(2.0, 0.0), p(3.0, 0.0), p(3.0, 1.0));
        let two = vec![
            vec![on(0, a, b), on(1, b, c), on(2, c, a)],
            vec![on(3, d, e), on(4, e, f), on(5, f, d)],
        ];
        let cut = [(9, vec![b, d])];
        assert!(!cut_cycles(&mut two.clone(), &cut, &Default::default()));
        let mut one = two;
        assert!(cut_cycles(&mut one, &cut, &[3, 4, 5].into()));
        assert_eq!((one.len(), one[0].len()), (1, 8));
    }

    /// A boundary whose corner two sides come to at two instants is not cut into a part that
    /// is shorter than those are apart; one of sides that last longer is.
    #[test]
    fn no_cut_is_made_within_the_doubt_about_a_corner() {
        let on = |c: usize, a: (P2, f64), z: (P2, f64)| -> FaceRun {
            (c, true, vec![a, z], Some((c, vec![a.0, z.0])))
        };
        let (a, b, c, d) = (
            P2::new(0.0, 0.0),
            P2::new(1.0, 0.0),
            P2::new(1.0, 1.0),
            P2::new(0.0, 1.0),
        );
        // (The side from b to c is the next face's curve, `early` before this one's.)
        let cut = |early: f64| {
            let mut cycles = vec![vec![
                on(0, (a, 0.2), (b, 0.5)),
                on(1, (b, 0.5 - early), (c, 0.51 - early)),
                on(2, (c, 0.51), (d, 0.5)),
                on(3, (d, 0.5), (a, 0.2)),
            ]];
            let legs = [(9, vec![(b, 0.5), (d, 0.5)])];
            (
                cut_cycles(&mut cycles, &legs, &Default::default()),
                cycles.len(),
            )
        };
        assert_eq!(cut(0.0), (true, 2));
        assert_eq!(cut(0.005), (true, 2));
        assert_eq!(cut(0.1), (false, 1));
    }

    /// A ring (a square with a diamond's hole) cut at the hole's lowest point and at its
    /// highest, to the left and to the right: the part under the hole, the part over it and
    /// the two beside it, whichever way each boundary was followed (the hole then turned
    /// against the outline) and whatever the order of the cuts.
    #[test]
    fn a_ring_is_cut_in_four_at_its_holes_tips() {
        let at = |u: f64, t: f64| (P2::new(u, 0.0), t);
        let outline = [
            (0.0, 0.0),
            (4.0, 0.0),
            (4.0, 1.0),
            (4.0, 3.0),
            (4.0, 4.0),
            (0.0, 4.0),
            (0.0, 3.0),
            (0.0, 1.0),
        ];
        let hole = [(2.0, 1.0), (1.0, 2.0), (2.0, 3.0), (3.0, 2.0)];
        let cycle = |of: &[(f64, f64)], from: usize, turned: bool| -> Vec<FaceRun> {
            let n = of.len();
            let mut runs: Vec<FaceRun> = (0..n)
                .map(|k| {
                    let (a, z) = (of[k], of[(k + 1) % n]);
                    let pts = vec![at(a.0, a.1), at(z.0, z.1)];
                    (from + k, !turned, pts, Some((0, Vec::new())))
                })
                .collect();
            if turned {
                runs.reverse();
            }
            runs
        };
        let holes: std::collections::HashSet<usize> = (10..14).collect();
        let cuts = [(0.0, 1.0), (4.0, 1.0), (0.0, 3.0), (4.0, 3.0)];
        for (turned, hole_turned) in [(false, false), (true, true), (false, true), (true, false)] {
            for order in [[0, 1, 2, 3], [1, 0, 3, 2], [3, 2, 1, 0], [0, 2, 1, 3]] {
                let about = cycle(&outline, 0, turned);
                let held = super::super::contact::against(&about, cycle(&hole, 10, hole_turned));
                let mut cycles = vec![about, held];
                for k in order {
                    let (u, t) = cuts[k];
                    let legs = [(20 + k, vec![at(2.0, t), at(u, t)])];
                    assert!(
                        cut_cycles(&mut cycles, &legs, &holes),
                        "cut {k} of {order:?}"
                    );
                }
                let mut parts: Vec<(Vec<usize>, f64, f64)> = cycles
                    .iter()
                    .map(|c| {
                        let mut of: Vec<usize> = c.iter().map(|r| r.0).collect();
                        of.sort_unstable();
                        let ts = || c.iter().flat_map(|r| r.2.iter().map(|q| q.1));
                        let lo = ts().fold(f64::INFINITY, f64::min);
                        (of, lo, ts().fold(f64::NEG_INFINITY, f64::max))
                    })
                    .collect();
                parts.sort_by(|a, z| a.0.cmp(&z.0));
                assert_eq!(
                    parts,
                    [
                        (vec![0, 1, 7, 20, 21], 0.0, 1.0),
                        (vec![2, 12, 13, 21, 23], 1.0, 3.0),
                        (vec![3, 4, 5, 22, 23], 3.0, 4.0),
                        (vec![6, 10, 11, 20, 22], 1.0, 3.0),
                    ],
                    "turned {turned}, the hole {hole_turned}, {order:?}"
                );
            }
        }
    }
}
