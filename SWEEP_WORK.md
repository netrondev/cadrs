# Sweep work

Status on 2026-12-13, branch `swept_exact_boat` (from `main` after PR #869), commit 47f25582. The sections from "Shapes" on describe build `c16` of 2026-12-12 unless they say otherwise.

## Where it stands

- The eighteen test shapes are solids with the same face counts and volumes as the builds before. The kernel's integration tests pass on 5c8aa244 (967, 41 ignored).
- The boat's tumble is **not a valid solid yet**. After its first pass no edge is without two faces, and no part of the 1 mm band is without a kept face. The finished body is refused for 10 faults: one p-curve that does not meet the next, and nine loops that cross themselves, on faces with corners a few µm across.
- Also open on the boat: five edges run the same way in both their faces, all on one piece, the middle layer of a fold 1.9e-6 mm deep; and seven of the 4837 kept faces have points off the band (at the point printed for each, on 5c8aa244: five 2.6e-4 to 1.9e-3 mm inside the sweep, one 1.2e-5 mm inside, one 2e-4 mm outside). These seven are not explained yet.
- A whole run from a kept contact set takes about 250 s without the band check (363 s with it, 1048 s the day before, when it took four passes). The contact set itself takes 5 to 9 minutes on the loaded machine and is not in those times.

What closed the boat's last open edges: a contact's boundaries were followed from whichever curve came first, so a hole could run the same way round as its outline, and a cut that joined the two sewed the hole to the wrong part. On the letters of the boat's name whole contact pieces lay across the holes. Holes are now turned against their outline first (`against` in `sweep_contact.rs`, `sewn_leaves_out` in `lean/Sweep/Tip.lean`).

## brep-bench on build `c16`

This commit is the tree brep-bench was run on (2026-12-12, build `c16`), by the review session: the `sweep/` and `swept/` cases, 112 without `tumbling-benchy`, at 10 s a case.

- 98 pass.
- 13 are built: a valid solid with no agreed answer yet, so not proven right. Each is the same outcome as in the last recorded run (commit 22f0a2b).
- 1 regression: `swept/tapered-thread-turned-once-in-mesh` took 1.87 s in the recorded run and now runs past the 10 s limit (117 s of CPU, 867 MB). Which change did it is not yet known.
- No other case is slower by more than 1.5 times plus 0.05 s.

## Shapes

Sweep alone, whole tumble. "Before" is the committed code (`base`); "now" is `c12` for the times (the later builds changed only the ball), and `c16` for faces, volumes and the point check. Instructions are in thousands of millions, counted in user mode; seconds are wall time on this machine with nothing else running.

| Shape | Faces | Volume (mm³) | Seconds before | Seconds now | Instructions before | Instructions now |
|---|---|---|---|---|---|---|
| box | 36 | 60691.964114539 | 0.39 | 0.30 | 24.5 | 18.7 |
| cylinder | 31 | 36841.910631455 | 0.67 | 0.37 | 61.3 | 33.8 |
| ell | 45 | 53601.825784715 | 0.49 | 0.35 | 31.4 | 23.4 |
| washer | 59 | 41840.814193593 | 1.68 | 1.02 | 135.2 | 88.2 |
| cup | 42 | 60667.143526406 | 2.07 | 0.94 | 159.0 | 65.8 |
| rounded | 167 | 52277.765961046 | 3.93 | 1.78 | 335.2 | 124.4 |
| side_sharp | 155 | 223082.385077317 | 4.80 | 3.15 | 381.8 | 302.3 |
| side | 196 | 231688.004402683 | 5.37 | 4.02 | 493.4 | 392.5 |
| torus | 536 | 54749.927035703 | 27.56 | 14.31 | 2773.8 | 1230.0 |
| drilled (new) | 54 | 60565.799010582 | 0.97 | 0.69 | 66.0 | 49.7 |
| cabin (new) | 69 | 60254.884640266 | 2.93 | 1.42 | 214.0 | 100.1 |
| chimney (new) | 67 | 51701.862662358 | 1.15 | 0.65 | 74.0 | 48.5 |
| bracket (new) | 67 | 53589.257860423 | 1.27 | 0.84 | 80.1 | 59.9 |
| hull (new) | 36 | 51710.093406064 | 0.97 | 0.69 | 71.0 | 47.4 |
| capsule (new) | 254 | 32484.640336961 | failed | 4.69 | | 368.5 |
| cone (new) | 133 | 37418.818049716 | failed | 2.94 | | 233.8 |
| ball_tilted (new) | 6 | 36959.178205631 | not run | 0.18 | | 10.7 |
| ball (new) | 6 | 36959.177828410 | failed | 0.91 | | not measured |

Every shape has 0 of 800 points outside the solid that the body passes through, and 0 within it that the body never reaches.

### What changed in the results

Against `base`, these differ. Every other shape has the same face count and the same volume to nine decimals.

| Shape | Before | Now | Cause |
|---|---|---|---|
| torus, volume | 54749.925856037 | 54749.927035703 | Short pieces of a split contact curve were fitted through three points, two of them the same point, which bowed the curve. |
| torus, faces | 537 | 536 | One of the two later fixes for the boat (a corner's two near instants merged; the refinement's midpoint bounded). Which of the two was not tested. It also moved the volume by 8e-7. |
| rounded, volume | 52277.765960184 | 52277.765961046 | The split pieces refined. |
| side_sharp, side, faces | 154, 195 | 155, 196 | A face with two separate regions at the motion's start is now two faces. Volumes are the same to nine decimals. |

The torus volume was checked this way. With both curve changes switched off the old value comes back. Either change alone moves it by the same 1.18e-3 mm³, and the two agree to 4e-6. Tightening the refinement 4 and 16 times moves it by 2e-7 and 2e-5. So the old value carried the bowed curves' error, and the new one is the value the refinement settles on.

## Changes that correct the result

| Change | Where | What it fixes |
|---|---|---|
| Each piece a contact curve is split into is refined as the whole curve was | `Env::lead_refined`, `Env::pieces_refined` (`sweep_cut.rs`) | The cone's "p-curve off the edge by 6.6e-2"; the torus volume |
| The fit drops an end's own point where it is there twice | `contact_made`, the "too few left" case | The same bowed curves, where a piece has too few points to refine |
| The refinement's midpoint keeps the plain middle where its steps go farther off than the two points are apart | `Env::lead_refined` | A point thrown off its edge's end (the boat's face 1958, found by the review) |
| A corner's instants within 100 × `DIFF_STEP` are one corner | `time_cuts` (`sweep_cut.rs`) | A sliver a millionth of the motion thick (the boat's face 1444, found by the review) |
| One cell for each separate region of a face at the motion's ends, with its own holes | `contact_made` | The capsule: one witness decided for two islands and dropped the one that should stay |
| A sheet's crossing with itself that stalls short of its tip is ended at the tip | `cut_by_crossings` (`sweep_trim.rs`) | The cone: both sides of the crossing kept different ends, and the cell was left uncut |
| The march of a contact at one instant leaves a pole along the pole's edge, at the u where the lead a step into the face is zero | `contact_march` | The ball: both poles lie on its contact at the motion's start and end, and the march had no way on from them |
| A sheet's fit is not given up while its miss still halves each round | `sweep_pipe.rs`, "a miss that stays" | The boat's face 148 (proposed by the review; not yet run on the boat) |

Two of these are stopgaps to replace (the second is detailed under "Open on the shapes"):

- The corner merge works from a fixed limit. The preferred fix is one shared instant per corner: find a vertex's instant once for a face's contact and give it to every edge curve that ends there, keyed by the vertex and which of its instants. `face_cycles` uses the same limit and would go by the shared instant too. Not done yet.
- The tip is found by a straight-line fit of the gap squared against distance. It is taken only if the sheet at that point is where the tip is looked for, and only within one step of the trace. It has no proof.

Neither the tip nor the pole exit is proved in Lean.

## Speedups

Each that needs a proof has one in `lean/Sweep/Prune.lean`, and the Rust names it. The proofs are of exact numbers. The code keeps small margins for rounding (`1e-11 * big` in `Patch::pierced`, `tol::REL` in `Env::next_within`), which the proofs do not cover; the comments there say so.

| Change | Where | Theorem | Effect |
|---|---|---|---|
| A face's domain and its box in (u, v) are made once | `Env::within_face`, `Env::face_holds`, `Env::in_face` | none: the existing `in_face_boxed`, by its doc comment | side's point check; 3 to 6% of the boat |
| A patch's fold test asks a theta only while those before it are below zero | `Patch::folded` | `not_folded_of_nonneg` | most thetas are never asked |
| A triangle on one side of another's plane is not tested against it | `Patch::pierced` | `disjoint_of_side` | torus: the triangle test went from 22% to 2% |
| The plane between two patches is asked before their places in their sheets | `Cells::tell` | `clear_comm` | small |
| A patch remembers the samples it was asked at | `Cells::buried`, `Kept` | none needed: the same question | 25.6M asks became 1.1M on torus |
| A triangle nearer than the depth answers "not that deep" at once | `MeshDistance::deeper` | `not_deeper_of_near` | with the next, torus's asking went from 82 to 15 core-seconds |
| The walk through the motion strides by how far the point really moved | `Env::next_within` | `no_hold_within`, `stride_eq` | |
| The motion's rate at one instant is kept per thread | `Env::jet1` | none needed | torus and the contact march |
| The boat's per-face loop runs in parallel, curves numbered after in face order | `contact_made` | none needed | with the raster: 95 to 149 s became 12 s |
| The fit's raster spreads its margin along rows, then columns | `Outline::of` | `square_iff_rows_cols` | was 32% of the boat's CPU |
| The edges' regions, the cuts and the fitted face sheets are kept between rounds | `Env::edges_made`, `CutsMade`, `Fits` | none needed: same inputs | round 3: 82 s became 16 s |

## The boat

Contact set, seconds by round (`boat-s9.log`):

| Round | Before | Now |
|---|---|---|
| 1 (as the body is) | 192 | 74 |
| 2 (every face's contact cut smaller) | 277 | 67 |
| 3 (one more face cut at its corners) | 303 | 16 |

What is hot in the crossing search (the last 40% of a five-minute run):

- 18% making patches, most of it testing each patch's rectangle against the cell's whole outline.
- 24% evaluating the boat's spline faces and the fitted sheets.
- 5% the strides through the motion.

In the contact set, the face sheets' fits are what is left: 432 core-seconds in round 1 and 321 in round 2. The edges' sheets cost nothing.

Bad geometry, the same before this work (`boat-ee05-band.log`) and in `s9`. It means the boat could finish and still have holes or wrong faces.

| What | State |
|---|---|
| Face 1444's contact fits no surface | Cause found by the review (the corner cut twice). The merge above is in the tree; not yet run on the boat. |
| Face 1958's contact fits no surface | Cause found by the review (the unbounded midpoint). The bound above is in the tree; not yet run on the boat. |
| Face 148's contact fits no surface | Cause found by the review: the fit is given up while it is still converging. The change above is in the tree; not yet run on the boat. |
| Cells 10430 and 9034 had points that are no number; one contact point lay at about 2e9 mm | Gone in a run of build `c8` by the review. Which change cured them was not found; the doubled end point is the likely one. |
| Cell 9021 (face 1410) has 1 of 8940 points that is no number | New in `c8`. Not traced. |

The full boat run used build `s9`, so it had none of the corrections above.

## Open on the shapes

- `ball` and `ball_tilted` are the same solid, and their volumes differ by 3.8e-4 mm³ (1e-8 of the whole). Not explained.
- The tip of a self-crossing is a first-order estimate, and the review found its test too loose: the sheet may be a quarter of the extrapolated distance from where the tip is looked for, nothing checks that the sheet is singular there (Su × Sv = 0), and with two points the fit cannot show whether the gap really falls in a straight line. Proposed: use the estimate to start a solve of Su × Sv = 0 and take only what converges. Not done.
- The first pole exit I wrote took the slope across the pole, which is zero by symmetry, so it found a sign change in rounding. The review found that; the lead one step into the face is used now.

## What still limits it

- Bodies over 100 faces skip this route for the meshed fallback (`sweep_solid.rs:3059`, `:3778`).
- Path and Climb motions never reach it.
- `RIM = 0.002` is in mm and does not scale with the part.
- The crossing search bounds a patch's bend from nine points, so "no crossing missed" rests on an estimate.
- The crossing search halves along buried crossings instead of tracing each once. This is what the boat's time needs next, and it needs its own proof first.

## The first plan's items

1. Point-in-face: done.
2. Per-face loop in parallel: done. The arcs are not indexed by face; in parallel it no longer shows.
3. Limit the mesh distance searches: not done as written. A starting limit saves the search almost nothing, because it finds a near triangle first anyway. The early exit and the longer strides did the work instead.
4. Reject separated patches earlier: done, both parts.
5. Stop re-projecting onto the original face: not done. Projection is under 1% of the boat's profile now.
6. Reuse between rounds: done for rounds 2 and 3. Round 1's fits are still thrown away, because round 2 works on a body cut differently.

## How to measure

- `target/sweep_ladder/build.sh <tag>` builds the kernel's tests and copies the binary to `target/sweep_ladder/bin/<tag>`.
- `target/sweep_ladder/measure.sh <binary> <tag> [shapes]` prints each shape's faces, volume, sweep seconds and instructions.
- `target/sweep_ladder/boat_prof.sh <tag> [seconds]` runs the boat under `perf` for five minutes and prints its stages and hottest functions.
- `CADRS_SWEEP_ONLY_TIMED=1` makes a shape's test stop after the sweep, without the point check.
- `CADRS_SWEEP_USES=<cell>` prints a cell's boundary curves; `CADRS_SWEEP_LINKS=1` prints each face's contact at the motion's ends.
