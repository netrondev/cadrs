//! The count a sweep's boundary is told by ([`Env::spans`]): how many separate spans of the
//! motion's time the body holds a point through.
//!
//! Away from the sweep's sheets the count is constant, and across a sheet it changes by one:
//! up on the side the body is on at the sheet's instant where the contact is open (the body
//! comes to the point and leaves it), up on the other side where it has folded in (the body
//! leaves the point and comes back). The sweep is where the count is not zero, so a point of
//! a sheet is on the sweep's boundary where the count just out of the body there, at the
//! sheet's instant, is zero ([`Env::witness`]): one fact at one point, no vote.

use super::*;

/// Where a point's distance out of the body turns: a sheet of the sweep passes that near it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Turn {
    /// The instant.
    pub(crate) t: f64,
    /// The point's distance out of the body then (negative within it).
    pub(crate) far: f64,
    /// Whether the distance is least there (the body comes toward the point and goes): else
    /// most.
    pub(crate) least: bool,
}

/// [`Env::spans`]' answer.
#[derive(Clone, Debug, Default)]
pub(crate) struct Spans {
    /// The separate spans of the motion's time through which the body holds the point:
    /// None of a point that rides the body's boundary.
    pub(crate) count: Option<usize>,
    /// The point's turns within the reach asked. With the motion's start where the body is
    /// leaving the point then, and its end where it is coming to it.
    pub(crate) turns: Vec<Turn>,
}

/// [`Env::witness`]' answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Witness {
    /// The count out of the body from the sheet's point.
    pub(crate) count: usize,
    /// How far out of the body it was asked.
    pub(crate) off: f64,
    /// Whether the sheet's contact is open there: the body comes to the point and leaves it.
    /// Else it has folded in, and the body leaves the point and comes back.
    pub(crate) open: bool,
}

impl Witness {
    /// The count on the sheet's low side: out of the body where its contact is open, into it
    /// where it has folded in. The sheet is the sweep's boundary there where this is zero.
    pub(crate) fn low(&self) -> usize {
        if self.open {
            self.count
        } else {
            self.count.saturating_sub(1)
        }
    }
}

/// How many steps of the least length in a row a point is followed along the body's boundary
/// before it is taken to ride it: one that crosses it a two thousandth of a radian off it,
/// within the slack of another sheet, is followed through.
const RIDES: usize = 1 << 14;

/// How many steps a point is followed through the body's frame, at most.
const STEPS: usize = 1 << 17;

/// The share of a witness's offset its own sheet may be found nearer than it: within it the
/// sheet curves, and nearer than that another sheet is. A quarter of [`tol::TANGENT`]: a
/// sheet that crosses the witness's a thousandth of a radian off it, no nearer than four
/// times the offset, is told from it.
const OWN: f64 = 0.25 * tol::TANGENT;

/// (`CADRS_SWEEP_DEBUG`: the walks made, the distances they asked, the walks that told no
/// count and the distances those asked.)
pub(crate) static WALKS: [std::sync::atomic::AtomicUsize; 4] =
    [const { std::sync::atomic::AtomicUsize::new(0) }; 4];

impl Env<'_> {
    /// How many separate spans of the motion's time the body holds w through, and where a
    /// sheet of the sweep passes within `reach` of w.
    ///
    /// The point is walked through the body's frame by steps no longer than its distance from
    /// the body's boundary, so no span is passed over; a dip into the body no deeper than half
    /// [`Env`]'s slack is none. The walk is [`proved::spans`], which `lean/Sweep` proves.
    pub(crate) fn spans(&self, w: &P3, reach: f64) -> Spans {
        self.spans_until(w, reach, STEPS, &|_| false)
    }

    /// [`Env::spans`], the walk left once `enough` says so of the turns found so far: the
    /// turns are then those up to there, and the count is not one to be used. For an ask
    /// whose answer the turns so far have settled ([`Env::count_alone`]: a turn that is not
    /// the sheet's own, or a second one, and no later turn takes that back:
    /// `lean/Sweep/Exec/Alone.lean`, `walkAlone_eq`). The walk is `steps` long at
    /// most: a count a short one tells is the count a longer one tells
    /// (`lean/Sweep/Exec/Rides.lean`, `spans_longer`).
    pub(crate) fn spans_until(
        &self,
        w: &P3,
        reach: f64,
        steps: usize,
        enough: &dyn Fn(&[Turn]) -> bool,
    ) -> Spans {
        let n = self.places.len() - 1;
        let dt = 1.0 / n as f64;
        // How far w moves through the body's frame over each sample of the motion, at most:
        // the longest of its chord and those beside it (a way that turns back within one).
        let ys: Vec<P3> = self.places.iter().map(|pl| Self::seat(pl, w)).collect();
        let chord = |i: usize| (ys[i + 1] - ys[i]).norm();
        let moved: Vec<f64> = (0..n)
            .map(|i| {
                let (lo, hi) = (i.saturating_sub(1), (i + 1).min(n - 1));
                1.01 * (lo..=hi).map(chord).fold(0.0, f64::max)
            })
            .collect();
        // The instant by which w has moved `far` from where it is at t, at most.
        let advance = |t: f64, far: f64| -> f64 {
            let (mut at, mut left) = (t, far);
            let first = ((t * n as f64) as usize).min(n - 1);
            for (i, m) in moved.iter().enumerate().skip(first) {
                let end = (i + 1) as f64 * dt;
                let within = m * (end - at).max(0.0) / dt;
                if within >= left {
                    return at + left / m * dt;
                }
                left -= within;
                at = end;
            }
            1.0
        };
        let fine = 2.0 * reach;
        let noise = (0.5 * OWN * reach).max(tol::REL * self.size);
        // A step from a distance d out of the body, or into it: no longer than the distance.
        let step = |d: f64| {
            // (The mesh's distance is its error off the body's.)
            let room = match d > 4.0 * self.defl {
                true => d - self.defl,
                false => 0.9 * d,
            };
            if d < fine { 0.25 * room } else { room }
        };
        let next = |t: f64, d: f64| advance(t, step(d).max(self.slack)).max(t + 4.0 * f64::EPSILON);
        let still = |d: f64| step(d) < self.slack;
        let mut turns = Vec::new();
        // The way the distance goes (0 until it is told), its extreme sample since it went
        // so, the sample before that, and the last sample.
        let mut way = 0.0;
        let (mut best, mut before) = ((0.0, 0.0), 0.0);
        let mut last: Option<(f64, f64)> = None;
        let left = std::cell::Cell::new(false);
        let mut seen = |next: f64, gn: f64| {
            if left.get() {
                return;
            }
            let Some((t, _)) = last.replace((next, gn)) else {
                (best, before) = ((next, gn), next);
                return;
            };
            if way == 0.0 {
                if (gn - best.1).abs() > noise {
                    way = (gn - best.1).signum();
                    if way > 0.0 && best.1.abs() < reach {
                        turns.push(Turn {
                            t: 0.0,
                            far: best.1,
                            least: true,
                        });
                        left.set(enough(&turns));
                    }
                    (before, best) = (t, (next, gn));
                }
                return;
            }
            let ahead = (gn - best.1) * way;
            if ahead >= 0.0 {
                (before, best) = (t, (next, gn));
            } else if ahead < -noise {
                // (A turn between samples farther than the reach doubled is beyond it.)
                if best.1.abs() < fine {
                    let (t, far) = self.turn_of(w, (before, next), -way);
                    if far.abs() < reach {
                        turns.push(Turn {
                            t,
                            far,
                            least: way < 0.0,
                        });
                        left.set(enough(&turns));
                    }
                }
                way = -way;
                (before, best) = (t, (next, gn));
            }
        };
        let asked = std::cell::Cell::new(0usize);
        // (Once left, the point is told to be far off: the walk then steps to its end.)
        let g = |t: f64| {
            if left.get() {
                return f64::INFINITY;
            }
            asked.set(asked.get() + 1);
            self.outside(t, w)
        };
        let dip = 0.5 * self.slack;
        let count = proved::spans(&next, &still, RIDES, dip, &g, (0.0, 1.0), steps, &mut seen);
        {
            use std::sync::atomic::Ordering::Relaxed;
            WALKS[0].fetch_add(1, Relaxed);
            WALKS[1].fetch_add(asked.get(), Relaxed);
            if count.is_none() {
                WALKS[2].fetch_add(1, Relaxed);
                WALKS[3].fetch_add(asked.get(), Relaxed);
            }
        }
        if left.get() {
            return Spans { count: None, turns };
        }
        if let (Some(_), Some((_, g))) = (count, last) {
            // (As far from the body all the way: it slides along the point.)
            let end = if way < 0.0 {
                Some(1.0)
            } else if way == 0.0 {
                Some(0.0)
            } else {
                None
            };
            turns.extend(end.filter(|_| g.abs() < reach).map(|t| Turn {
                t,
                far: g,
                least: true,
            }));
        }
        Spans { count, turns }
    }

    /// Where `sign` times w's distance out of the body is least between two instants it turns
    /// between (a golden section), and the distance there.
    fn turn_of(&self, w: &P3, (mut a, mut z): (f64, f64), sign: f64) -> (f64, f64) {
        let f = |t: f64| sign * self.outside(t, w);
        let r = 0.5 * (5f64.sqrt() - 1.0);
        let (mut c, mut d) = (z - r * (z - a), a + r * (z - a));
        let (mut fc, mut fd) = (f(c), f(d));
        // (To a thousandth of the span: a smooth turn's distance to a millionth of its fall.)
        for _ in 0..16 {
            if fc < fd {
                (z, d, fd) = (d, c, fc);
                c = z - r * (z - a);
                fc = f(c);
            } else {
                (a, c, fc) = (c, d, fd);
                d = a + r * (z - a);
                fd = f(d);
            }
        }
        if fc < fd {
            (c, sign * fc)
        } else {
            (d, sign * fd)
        }
    }

    /// The least a witness is set off its sheet: under it the sheet's own fit is no small
    /// share of the offset.
    pub(crate) fn witness_least(&self) -> f64 {
        32.0 * self.slack
    }

    /// The most a witness is set off its sheet: within it the body's distance is its faces'
    /// own, not its mesh's.
    pub(crate) fn witness_most(&self) -> f64 {
        2.0 * self.defl
    }

    /// The count at w, `off` from a point of one of the sweep's sheets along the way out of
    /// the body there at the sheet's instant, or the way into it, with the sheet's own turn:
    /// None unless that sheet is the only one within the offset of w (`own` says its turn
    /// is its own), so that no other lies between and the count is that of the sheet's side.
    fn count_alone(
        &self,
        w: &P3,
        off: f64,
        steps: usize,
        own: impl Fn(&Turn) -> bool,
    ) -> Option<(usize, Turn)> {
        let s = self.spans_until(w, off * (1.0 + OWN), steps, &|turns| {
            turns.len() > 1 || turns.last().is_some_and(|turn| !own(turn))
        });
        match (s.count, &s.turns[..]) {
            (Some(count), &[turn]) if own(&turn) => Some((count, turn)),
            _ => None,
        }
    }

    /// The count `off` out of the body from p, a point of one of the sweep's sheets whose
    /// way out of the body at its instant is `out` ([`Env::count_alone`]); `own` is how far
    /// out of the body p itself is at that instant (the sheet's fit).
    pub(crate) fn count_beside(&self, p: &P3, out: &V3, off: f64, own: f64) -> Option<Witness> {
        self.count_beside_in(p, out, off, own, STEPS)
    }

    /// [`Env::count_beside`], the walk `steps` long at most.
    fn count_beside_in(
        &self,
        p: &P3,
        out: &V3,
        off: f64,
        own: f64,
        steps: usize,
    ) -> Option<Witness> {
        self.count_alone(&(p + out * off), off, steps, |turn| {
            turn.far >= off * (1.0 - OWN) + own
        })
        .map(|(count, turn)| Witness {
            count,
            off,
            open: turn.least,
        })
    }

    /// The count just out of the body from p, a point of one of the sweep's sheets: asked at
    /// the widest of `widest` and its quarters, down to [`Env::witness_least`], at which the
    /// sheet is alone ([`Env::count_beside`]). None where no offset stands: another sheet
    /// runs along this one nearer than the least.
    pub(crate) fn witness(&self, p: &P3, out: &V3, widest: f64, own: f64) -> Option<Witness> {
        self.witness_in(p, out, widest, own, STEPS)
    }

    /// How long the walks of a witness may be, round by round, up to the longest: a point
    /// along which the body slides is followed by steps no longer than its distance from it,
    /// a hundred thousand of them, where the piece's next point, or a piece beside it, tells
    /// as well by a thousand. What a short walk tells at a point a longer one tells there
    /// too (`spans_longer`); a piece may be witnessed at another of its points, and a count
    /// is true at each. Each round is four times the one before, so all of them together are
    /// no more than a third longer than the last.
    pub(crate) fn lengths() -> impl Iterator<Item = usize> {
        (0..=4).rev().map(|k| STEPS >> (2 * k))
    }

    /// [`Env::witness`], each walk `steps` long at most.
    pub(crate) fn witness_in(
        &self,
        p: &P3,
        out: &V3,
        widest: f64,
        own: f64,
        steps: usize,
    ) -> Option<Witness> {
        let mut off = widest.min(self.witness_most());
        for _ in 0..12 {
            if off < self.witness_least() {
                break;
            }
            if let Some(told) = self.count_beside_in(p, out, off, own, steps) {
                return Some(told);
            }
            off *= 0.25;
        }
        None
    }

    /// How far out of the body w is at t: [`Env::outside`], for a sheet's own point at its
    /// own instant.
    pub(crate) fn own_at(&self, t: f64, w: &P3) -> f64 {
        self.outside(t.clamp(0.0, 1.0), w)
    }

    /// The count as far into the body from a sheet's point as a witness of it was asked out
    /// of it, where it is told ([`Env::count_alone`]; within the body an edge's sweep is
    /// nearer than the offset, by its faces): one more than the witness's where the contact
    /// is open, one less where it has folded in.
    pub(crate) fn count_within(&self, p: &P3, out: &V3, off: f64) -> Option<usize> {
        self.count_alone(&(p - out * off), off, STEPS, |turn| turn.far < 0.0)
            .map(|c| c.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Axis, BoolOp, Kernel, RigidStep};

    type Native = super::super::super::kernel::NativeKernel;

    /// The counts `off` out of the body from a sheet's point and as far into it.
    fn about(env: &Env, p: &P3, out: &V3, off: f64) -> [Option<usize>; 2] {
        [
            env.count_beside(p, out, off, 0.0).map(|w| w.count),
            env.count_within(p, out, off),
        ]
    }

    fn block(k: &mut Native, min: P3, max: P3) -> crate::BodyId {
        k.primitive(&crate::Primitive::Box { min, max })
            .unwrap()
            .bodies[0]
    }

    /// A block turned about an axis beside it: a point of the ring it sweeps is held once
    /// by one turn, twice by two, and across each of the ring's two walls the count goes
    /// from one to none. Turned twice each wall is two sheets in one place, and none is told.
    #[test]
    fn a_turned_blocks_spans_are_counted() {
        let mut k = Native::default();
        let id = block(&mut k, P3::origin(), P3::new(10.0, 6.0, 4.0));
        let b = k.get(id).unwrap().clone();
        let axis = Axis::new(P3::new(3.0, -20.0, 0.0), V3::z());
        // The near side's line over the axis sweeps the cylinder of radius 20, the farther
        // of the far corners' edges the one of radius hypot(7, 26).
        let walls = [(20.0, 1.0), (7f64.hypot(26.0), -1.0)];
        for (turns, held) in [(1.0, 1), (2.0, 2)] {
            let steps = [RigidStep::turn(axis, 0.0, turns * TAU)];
            let motion = Motion::Steps(&steps);
            let env = Env::new(&b, &motion).unwrap();
            // (23 from the axis, a quarter of the way round, at half the block's height.)
            let s = env.spans(&P3::new(3.0 - 23.0, -20.0, 2.0), 0.1);
            assert!(s.count == Some(held) && s.turns.is_empty(), "{s:?}");
            for (radius, into) in walls {
                let wall = P3::new(3.0 - radius, -20.0, 2.0);
                let out = V3::new(into, 0.0, 0.0);
                for off in [0.01, 0.0005] {
                    let about = about(&env, &wall, &out, off);
                    let told = if held == 1 {
                        [Some(0), Some(1)]
                    } else {
                        [None, None]
                    };
                    assert_eq!(about, told, "radius {radius}, {off} off, {turns} turns");
                }
                let witnessed = env
                    .witness(&wall, &out, 1.0, 0.0)
                    .map(|w| (w.low(), w.open));
                assert_eq!(
                    witnessed,
                    (held == 1).then_some((0, true)),
                    "radius {radius}"
                );
            }
        }
    }

    /// A block with a slot slid across a point: the point is held by one prong, let go in
    /// the slot and held by the other, two spans; under the slot's floor one, over the block
    /// none. The slot's floor slides along itself: a point over it is beside a sheet.
    #[test]
    fn a_slotted_blocks_spans_are_counted() {
        let mut k = Native::default();
        let whole = block(&mut k, P3::origin(), P3::new(12.0, 6.0, 6.0));
        let slot = block(&mut k, P3::new(4.0, -1.0, 2.0), P3::new(8.0, 7.0, 7.0));
        let id = k.boolean(BoolOp::Subtract, whole, &[slot]).unwrap().bodies[0];
        let b = k.get(id).unwrap().clone();
        let steps = [RigidStep::slide(V3::zeros(), V3::new(-30.0, 0.0, 0.0))];
        let motion = Motion::Steps(&steps);
        let env = Env::new(&b, &motion).unwrap();
        let count = |z: f64| {
            let s = env.spans(&P3::new(-5.0, 3.0, z), 0.01);
            s.count
        };
        assert_eq!(
            [count(4.0), count(1.0), count(6.5)],
            [Some(2), Some(1), Some(0)]
        );
        let floor = env.spans(&P3::new(-5.0, 3.0, 2.004), 0.01);
        assert_eq!(floor.count, Some(2), "{floor:?}");
        assert!(!floor.turns.is_empty(), "{floor:?}");
    }

    /// A box slid along a line holds the points Lean's `inSlide` says it does, which
    /// `lean/Sweep/Exec/Slide.lean` proves is the sweep (`inSlide_iff_mem_swept`): the count
    /// is above zero at those points and zero at the others.
    #[test]
    fn a_slid_boxes_points_are_leans() {
        use super::super::proved::vectors::*;
        let cases = cases("slide");
        assert_eq!(cases.len(), 200);
        let (mut boxes, mut points) = (0, 0);
        for (n, c) in cases.iter().enumerate() {
            // (A box's faces are +x, -x, +y, -y, +z, -z, each with how far out it is.)
            let faces: Vec<Vec<f64>> = list(&c["faces"]).iter().map(nums).collect();
            if faces.len() != 6 {
                continue;
            }
            let far = |k: usize| faces[k][3];
            let mut k = Native::default();
            let id = block(
                &mut k,
                P3::new(-far(1), -far(3), -far(5)),
                P3::new(far(0), far(2), far(4)),
            );
            let b = k.get(id).unwrap().clone();
            let slide = nums(&c["slide"]);
            let steps = [RigidStep::slide(
                V3::zeros(),
                V3::new(slide[0], slide[1], slide[2]),
            )];
            let motion = Motion::Steps(&steps);
            let env = Env::new(&b, &motion).unwrap();
            for p in list(&c["points"]) {
                let at = nums(&p["at"]);
                let s = env.spans(&P3::new(at[0], at[1], at[2]), 0.001);
                let held = s.count.map(|count| count > 0);
                assert_eq!(held, p["in"].as_bool(), "case {n} at {at:?}: {s:?}");
                points += 1;
            }
            boxes += 1;
        }
        assert_eq!((boxes, points), (165, 6356));
    }

    /// A ball slid along a line: the tube it sweeps is told by one witness on each side of
    /// its wall, whatever the offset, and its two ends by the body's own faces there.
    #[test]
    fn a_slid_balls_wall_is_witnessed() {
        let mut k = Native::default();
        let id = k
            .primitive(&crate::Primitive::Sphere {
                center: P3::origin(),
                radius: 5.0,
                axis: V3::z_axis(),
                seam: V3::x_axis(),
            })
            .unwrap()
            .bodies[0];
        let b = k.get(id).unwrap().clone();
        let steps = [RigidStep::slide(V3::zeros(), V3::new(40.0, 0.0, 0.0))];
        let motion = Motion::Steps(&steps);
        let env = Env::new(&b, &motion).unwrap();
        let out = V3::new(0.0, 0.6, 0.8);
        let wall = P3::new(17.0, 0.0, 0.0) + out * 5.0;
        for off in [0.01, 0.001, 0.0001] {
            assert_eq!(
                about(&env, &wall, &out, off),
                [Some(0), Some(1)],
                "{off} off"
            );
        }
        assert_eq!(env.witness(&wall, &out, 1.0, 0.0).map(|w| w.low()), Some(0));
        // Where the ball starts, the half of it that leaves: out of it no instant holds
        // the point; where it stops, the half that arrives.
        let back = V3::new(-0.8, 0.6, 0.0);
        assert_eq!(
            about(&env, &(P3::origin() + back * 5.0), &back, 0.001),
            [Some(0), Some(1)]
        );
        let fore = V3::new(0.8, 0.0, 0.6);
        assert_eq!(
            about(&env, &(P3::new(40.0, 0.0, 0.0) + fore * 5.0), &fore, 0.001),
            [Some(0), Some(1)]
        );
        // The half that arrives where it starts is within the sweep: no sheet is there.
        let s = env.spans(&(P3::origin() + V3::new(0.8, 0.6, 0.0) * 5.001), 0.01);
        assert!(s.count == Some(1) && s.turns.is_empty(), "{s:?}");
    }
}
