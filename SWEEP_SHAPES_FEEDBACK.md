# Why the capsule, cone and ball sweeps fail

2026-12-12. Found by reading the code and running the existing `c2` test binary with its debug switches. The fixes below are proposals; none has been tried.

| Shape | Cause | Where |
|---|---|---|
| Capsule | Two separate regions are stored as one face | `contact_made`, `sweep_contact.rs` |
| Cone | A sheet's crossing with itself stops just short of its tip | `cut_by_crossings`, `sweep_trim.rs`; `one`, `sweep_cross.rs` |
| Ball | The contact passes through a pole, and the code finds no way on | `contact_march` and `time_links`, `sweep_contact.rs` |

Suggested order: capsule (the smallest fix), cone, ball.

## Capsule

**What happens.** Cell 285 is the part of face 19 that counts at the motion's start. It is two islands far apart: u from 0 to 0.46, and u from 2.17 to 2.59. No crossing cuts the cell, so one witness decides for both islands. It says covered, and both are dropped.

**Evidence.** The neighbours of the first island are kept. Its three edges are the only open edges in the whole result.

**Cause.** The block under "The faces where the motion starts and ends" puts every ring it finds into one cell, without asking whether one lies within another.

**Fix.** Sort the rings by which lies within which in (u, v). Make one cell of each outer ring with its own holes.

## Cone

**What happens.** Cells 51 and 65 each cross themselves. Such a crossing ends at a tip, where its two points in (u, v) become one. The trace stops before the tip, so the two sides keep different ends. In cell 51 they are (0.6981, 0.7623) and (0.6855, 0.7381).

`split_face` sees two loose ends and prunes the whole chain of cuts back from them. The cells are left uncut.

**Evidence.**

- The log says "5 cuts kept of 5, split into 1 pieces that use 0 of them" for cell 51, and 0 of 3 for cell 65.
- Along cell 51's trace, the square of the (u, v) gap falls in proportion to the distance left. It reaches zero about 3e-4 mm past where the trace stops, so the tip is there.
- `one` allows 4 vertex tolerances, about 1.6e-4 mm, and says the layers have not come together.
- In cell 65 the same estimate gives roughly 2e-3 mm, less surely.
- Every self-crossing of the capsule that ends inside a cell does join.

**Fix.** Solve for the tip from the last good steps: the gap squared against the distance, then a correction onto the sheet. End both sides there. A wider tolerance in `one` might hide this case, but would not settle it in general.

## Ball

**What happens.** No face's contact closes, so no sheet is made and the volume is 0.

**Cause.** A pole is an edge with no length, and the contact's boundary skips it. At a pole on the contact, the lead is zero for every u. The march from there finds no way on and returns one point.

This test hits that exactly. The ball's axis is upright, and the motion's velocity at the ball is level at the start and at the end, so both poles are on the contact at both times.

**Evidence.** All four links of face 0 at the motion's ends reach nothing: "from (0, 0) to None, 1 points". The lead at the poles is about 1e-15 at the start and 6e-14 at the end.

**Fix.** At a pole, run along the pole's edge to the u where the contact leaves it, and go on from there. The faces at the motion's ends already get such an edge (`Shared::Pole`), but only after the contact has been followed.

**Also check.** The contact crosses both poles again at t = 0.2427. The curves do join there, but at different u, so the same pole edge is probably needed. A second test with the ball's axis tilted would show whether the start and end are the only fault.

## Checking the fixes

- The three tests pass with the point check, and their `#[ignore]` marks come off.
- The other fourteen shapes keep their face counts, and their volumes apart from changes that are explained.
- Add a test for each cause: a face with two separate regions at the start, a self-crossing with its tip inside a cell, and a ball with a tilted axis.
