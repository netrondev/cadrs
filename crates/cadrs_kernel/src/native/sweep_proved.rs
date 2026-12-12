//! The steps of the sweep that `lean/Sweep` proves, each written as its Lean definition is:
//! the kernel's own code calls these, and `lean/vectors` holds cases they are held to.

/// The search by halving (`lean/Sweep/Search.lean`, `search`): a box the bound clears is
/// dropped, a box small enough is kept, any other is split and its parts searched, `fuel`
/// deep at most. `keep` is given the boxes kept, in the order the search comes to them.
///
/// Every point sought in the box is in a box kept, where `clear` passes only boxes that
/// hold none and a box's parts hold all the box does (`search_complete`).
pub(crate) fn search<B>(
    clear: &impl Fn(&B) -> bool,
    small: &impl Fn(&B) -> bool,
    split: &impl Fn(&B) -> Vec<B>,
    fuel: usize,
    b: B,
    keep: &mut impl FnMut(B),
) {
    if fuel == 0 {
        return keep(b);
    }
    if clear(&b) {
        return;
    }
    if small(&b) {
        return keep(b);
    }
    for part in split(&b) {
        search(clear, small, split, fuel - 1, part, keep);
    }
}

/// The walk through time that counts the separate spans through which the body holds a
/// point (`lean/Sweep/Exec/Spans.lean`, `spans`): `g` is the point's distance out of the
/// body at an instant, `next` the instant stepped to from an instant and the distance's
/// size there, `still` whether a step from that distance is the least one. None where the
/// fuel runs out, or more than `rides` steps in a row are still: the point rides the body's
/// boundary. `seen` is shown each instant asked and the distance there, in turn.
///
/// A count of zero: no instant holds the point deeper than twice `dip` and what a step can
/// lose (`spans_zero`). A count above zero: an instant holds it (`spans_pos`), and as many
/// instants as the count do, with an instant farther out than `dip` between each two
/// (`spans_witnesses`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn spans(
    next: &impl Fn(f64, f64) -> f64,
    still: &impl Fn(f64) -> bool,
    rides: usize,
    dip: f64,
    g: &impl Fn(f64) -> f64,
    (a, b): (f64, f64),
    fuel: usize,
    seen: &mut impl FnMut(f64, f64),
) -> Option<usize> {
    let (mut t, mut far) = (a, g(a));
    seen(t, far);
    let mut inside = far < 0.0;
    let mut count = usize::from(inside);
    let mut riding = 0;
    for _ in 0..fuel {
        if b <= t {
            return Some(count);
        }
        let d = far.abs();
        riding = if still(d) { riding + 1 } else { 0 };
        if rides < riding {
            return None;
        }
        t = b.min(next(t, d));
        far = g(t);
        if inside {
            inside = !(dip < far);
        } else if far < -dip {
            inside = true;
            count += 1;
        }
        seen(t, far);
    }
    None
}

/// Going round an edge, each piece's count on its low side above the count of the wedge
/// before the first piece (`lean/Sweep/Exec/About.lean`, `about`): `ups` is whether the
/// count goes up across each piece, in turn. None where the pieces do not close up: the
/// count does not come back (`about_spec`).
pub(crate) fn about(ups: &[bool]) -> Option<Vec<i64>> {
    let across = |c: i64, up: bool| if up { c + 1 } else { c - 1 };
    if ups.iter().fold(0, |c, &up| across(c, up)) != 0 {
        return None;
    }
    let mut c = 0;
    let lows = ups.iter().map(|&up| {
        let before = c;
        c = across(c, up);
        before.min(c)
    });
    Some(lows.collect())
}

/// The count carried from the pieces a witness told to the pieces about their edges
/// (`lean/Sweep/Exec/About.lean`, `spread`): `low` is each piece's count where a witness
/// told it, `edges` each edge's pieces with their counts above a base of the edge's own
/// ([`about`]). A piece on the boundary (its count zero) tells the others about each of its
/// edges; the counts come back, with the places (edge, piece, piece) where two pieces do
/// not agree. `by` is shown each piece told and the piece that told it.
///
/// Where the counts given and the edges' are true ones nothing is torn and every count
/// told is the true one (`spread_sound`); a count given stays (`spread_seeds`). An edge is
/// looked at only from its own pieces (`lean/Sweep/Prune.lean`, `foldl_skip`).
/// Each piece's count told, and the torn edges as (edge, piece, piece) ([`spread`]).
pub(crate) type Spread = (Vec<Option<usize>>, Vec<(usize, usize, usize)>);

pub(crate) fn spread(
    edges: &[Vec<(usize, i64)>],
    mut low: Vec<Option<usize>>,
    by: &mut impl FnMut(usize, usize),
) -> Spread {
    let mut of: std::collections::HashMap<usize, Vec<usize>> = Default::default();
    for (i, l) in edges.iter().enumerate() {
        for r in l {
            let at = of.entry(r.0).or_default();
            if at.last() != Some(&i) {
                at.push(i);
            }
        }
    }
    let mut torn = Vec::new();
    let mut queue: std::collections::VecDeque<usize> =
        (0..low.len()).filter(|&k| low[k] == Some(0)).collect();
    for _ in 0..=low.len() {
        let Some(k) = queue.pop_front() else {
            break;
        };
        for &i in of.get(&k).into_iter().flatten() {
            let l = &edges[i];
            let Some(&(_, base)) = l.iter().find(|r| r.0 == k) else {
                continue;
            };
            for &(j, above) in l {
                let theirs = above - base;
                match low.get(j).copied().flatten() {
                    Some(known) if (known == 0) != (theirs == 0) => {
                        torn.push((i, k.min(j), k.max(j)));
                    }
                    Some(_) => {}
                    None if theirs < 0 => torn.push((i, k.min(j), k.max(j))),
                    None => {
                        if let Some(slot) = low.get_mut(j) {
                            *slot = usize::try_from(theirs).ok();
                            by(j, k);
                        }
                        if theirs == 0 {
                            queue.push_back(j);
                        }
                    }
                }
            }
        }
    }
    (low, torn)
}

/// The cases `lean/Vectors.lean` writes under `lean/vectors`: what the Lean definitions
/// give, for the ports here to be held to.
#[cfg(test)]
pub(crate) mod vectors {
    pub(crate) use serde_json::Value;

    /// A file's cases.
    pub(crate) fn cases(name: &str) -> Vec<Value> {
        let path = format!(
            "{}/../../lean/vectors/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut file: Value = serde_json::from_str(&text).unwrap();
        match file["cases"].take() {
            Value::Array(cases) => cases,
            other => panic!("{path}: {other}"),
        }
    }

    /// A rational `[numerator, denominator]`.
    pub(crate) fn num(v: &Value) -> f64 {
        v[0].as_f64().unwrap() / v[1].as_f64().unwrap()
    }

    pub(crate) fn nums(v: &Value) -> Vec<f64> {
        list(v).iter().map(num).collect()
    }

    pub(crate) fn list(v: &Value) -> &Vec<Value> {
        v.as_array().unwrap()
    }

    pub(crate) fn whole(v: &Value) -> usize {
        usize::try_from(v.as_u64().unwrap()).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::vectors::*;
    use super::*;

    /// The walk's counts are the Lean walk's: by count, by fuel and by rides.
    #[test]
    fn the_walk_counts_what_leans_does() {
        let cases = cases("spans");
        assert_eq!(cases.len(), 200);
        for (n, c) in cases.iter().enumerate() {
            let knots: Vec<(f64, f64)> = list(&c["knots"])
                .iter()
                .map(|k| (num(&k[0]), num(&k[1])))
                .collect();
            // (Linear between the knots, the first's value before it, the last's after.)
            let g = |t: f64| {
                let i = knots.partition_point(|k| k.0 <= t);
                match (i.checked_sub(1).map(|i| knots[i]), knots.get(i)) {
                    (None, _) => knots[0].1,
                    (Some(a), None) => a.1,
                    (Some(a), Some(z)) => a.1 + (z.1 - a.1) * (t - a.0) / (z.0 - a.0),
                }
            };
            let [lip, least, share, dip] = ["lip", "least", "share", "dip"].map(|k| num(&c[k]));
            let next = |t: f64, d: f64| t + least.max(share * d / lip);
            let still = |d: f64| share * d / lip < least;
            let ends = (num(&c["from"]), num(&c["until"]));
            let (rides, fuel) = (whole(&c["rides"]), whole(&c["fuel"]));
            let mut asked = 0;
            let count = spans(&next, &still, rides, dip, &g, ends, fuel, &mut |_, _| {
                asked += 1
            });
            assert_eq!(count, c["count"].as_u64().map(|c| c as usize), "case {n}");
            assert!(asked <= fuel + 1, "case {n}: {asked} instants asked");
        }
    }

    /// The counts about an edge are Lean's, and none where the pieces do not close up.
    #[test]
    fn the_counts_about_an_edge_are_leans() {
        let cases = cases("about");
        assert_eq!(cases.len(), 200);
        for c in &cases {
            let ups: Vec<bool> = list(&c["ups"])
                .iter()
                .map(|u| u.as_bool().unwrap())
                .collect();
            let lows = c["lows"]
                .as_array()
                .map(|l| l.iter().map(|v| v.as_i64().unwrap()).collect::<Vec<_>>());
            assert_eq!(about(&ups), lows, "{ups:?}");
        }
    }

    /// The counts carried about the edges are Lean's, torn places and their order too.
    #[test]
    fn the_counts_carried_are_leans() {
        let cases = cases("spread");
        assert_eq!(cases.len(), 200);
        let count = |v: &Value| v.as_u64().map(|c| c as usize);
        for (n, c) in cases.iter().enumerate() {
            let low: Vec<Option<usize>> = list(&c["low"]).iter().map(count).collect();
            let edges: Vec<Vec<(usize, i64)>> = list(&c["edges"])
                .iter()
                .map(|e| {
                    list(e)
                        .iter()
                        .map(|r| (whole(&r[0]), r[1].as_i64().unwrap()))
                        .collect()
                })
                .collect();
            let mut by = Vec::new();
            let (told, torn) = spread(&edges, low.clone(), &mut |j, k| by.push((j, k)));
            let theirs: Vec<Option<usize>> = list(&c["told"]).iter().map(count).collect();
            assert_eq!(told, theirs, "case {n}");
            let theirs: Vec<(usize, usize, usize)> = list(&c["torn"])
                .iter()
                .map(|t| (whole(&t[0]), whole(&t[1]), whole(&t[2])))
                .collect();
            assert_eq!(torn, theirs, "case {n}");
            // Each piece told was not told before, by a piece on the boundary.
            for (j, k) in by {
                assert!(
                    low[j].is_none() && told[j].is_some() && told[k] == Some(0),
                    "case {n}"
                );
            }
        }
    }

    /// The search by halving keeps Lean's boxes, in Lean's order.
    #[test]
    fn the_search_keeps_leans_boxes() {
        type Rect = [f64; 4];
        let cases = cases("find");
        assert_eq!(cases.len(), 200);
        let holds =
            |b: &Rect, p: &[f64]| b[0] <= p[0] && p[0] <= b[2] && b[1] <= p[1] && p[1] <= b[3];
        for (n, c) in cases.iter().enumerate() {
            let rect = |v: &Value| -> Rect { nums(v).try_into().unwrap() };
            let pts: Vec<Vec<f64>> = list(&c["pts"]).iter().map(nums).collect();
            let eps = num(&c["eps"]);
            let clear = |b: &Rect| !pts.iter().any(|p| holds(b, p));
            let small = |b: &Rect| b[2] - b[0] <= eps && b[3] - b[1] <= eps;
            let halves = |b: &Rect| -> Vec<Rect> {
                if b[3] - b[1] <= b[2] - b[0] {
                    let m = (b[0] + b[2]) / 2.0;
                    vec![[b[0], b[1], m, b[3]], [m, b[1], b[2], b[3]]]
                } else {
                    let m = (b[1] + b[3]) / 2.0;
                    vec![[b[0], b[1], b[2], m], [b[0], m, b[2], b[3]]]
                }
            };
            let mut found = Vec::new();
            let fuel = whole(&c["fuel"]);
            search(&clear, &small, &halves, fuel, rect(&c["box"]), &mut |b| {
                found.push(b)
            });
            let theirs: Vec<Rect> = list(&c["found"]).iter().map(rect).collect();
            assert_eq!(found, theirs, "case {n}");
        }
    }
}
