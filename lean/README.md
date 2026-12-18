# The exact sweep and its trim, proved

Lean 4 with Mathlib. The library `Sweep` states the kernel's exact sweep
(`crates/cadrs_kernel/src/native/sweep_*.rs`) as mathematics and proves each rule the trim
decides by. No `sorry`; every theorem rests on Lean's three standard axioms only.

```
cd lean
lake exe cache get   # Mathlib's built files, once
lake build
```

A second library, `BRep`, is the general theory: Booleans, extrusion, revolution and the trim
of any sweep, up to the boundary representation itself. It is described in
[`BRep/README.md`](BRep/README.md), with a manuscript in
[`papers/exact-trim.md`](papers/exact-trim.md), and `tools/check.sh` builds and checks it.

## The model

`g x t` is how far the point `x` is out of the body at the instant `t`: below zero within
the body, zero on its boundary. `Env::outside` is this function. Nothing else about the body
or the motion is used, so the theorems hold for any body and any motion.

| Lean | Meaning |
|---|---|
| `swept g` | the sweep: `∃ t, g x t ≤ 0` |
| `buried g` | held within the body at some instant: `∃ t, g x t < 0` |
| `Bare g x` | held within the body at none: `∀ t, 0 ≤ g x t` |
| `skin g` | bare and touched |
| `crease g` | bare and touched at two instants |
| `contacts g a b` | the contact set of a sweep through `[a, b]` |

## What is proved

| File | Theorem | What it says | In the kernel |
|---|---|---|---|
| `Basic` | `swept_outside` | a rigid motion's sweep is the union of the body's places | `Env::outside`, `Env::seat` |
| `Boundary` | `frontier_swept_subset_skin`, `frontier_swept_eq` | the sweep's boundary is bare and touched: the part of the skin that outside points come up to | the keep rule |
| `Contact` | `deriv_eq_zero_of_least`, `normal_velocity` | at a bare point the body's normal is square to the point's velocity through the body's frame | the faces' contacts (`sweep_contact.rs`) |
| `Contact` | `deriv_nonneg_of_least_at_start`, `deriv_nonpos_of_least_at_end` | at the motion's ends the body is leaving, or arriving | `ends_whole` |
| `Contact` | `buried_of_folded` | a contact whose distance turns down in time is buried | `Env::exposure` below zero |
| `Contact` | `contact_convex_edge`, `contact_hollow_edge` | a convex edge sweeps boundary only where the velocity lies between its faces; a hollow edge sweeps none | the edges' sheets |
| `Contact` | `contacts_of_crease` | a crease solves four equations in the point and its two instants | the crossing trace |
| `Kernel` | `skin_subset_contacts` | the contact set holds all of the boundary | the candidates are complete |
| `Kernel` | `openAt_of_convex` | a contact whose distance curves up in time is open | `Env::exposure` above zero |
| `Certificate` | `closedBall_disjoint_swept`, `closedBall_subset_buried`, `ball_disjoint_frontier` | one point decides a ball: farther out than the ball is wide at every instant, or deeper in at one | bounds for halving |
| `Search` | `search_complete`, `crossings_found` | the search by halving keeps every crossing, where a pair is dropped only by a bound that shows it holds none | `sweep_cross.rs` |
| `Search` | `disjoint_of_boxes`, `disjoint_of_buried`, `injOn_of_slope_near` | three such bounds: boxes apart, a patch buried whole, a patch too flat to meet itself | the pair rules |
| `Search` | `pair_split_left`, `twice_split`, `twice_eq_empty_of_injOn` | halving one patch of a pair only loses no crossing; a patch's crossings with itself are those of its two parts and of the one part with the other; a patch the sheet is one to one on has none | `Cells::split`, a `Pair` of one patch |
| `Walk` | `walk_true`, `walk_false`, `walk_ends` | the walk through time by steps no longer than the point's distance from the body passes over no instant that holds it, and ends | `Env::spans` |
| `Walk` | `not_mem_swept_of_walk`, `mem_swept_of_walk` | so it tells whether the sweep holds a point | a witness's count is zero |
| `Trim` | `exists_second_instant` | where a sheet goes from bare to buried a second instant touches: the trim curves are the creases | cuts are crossings |
| `Trim` | `bare_all_or_none` | a connected piece no crease crosses is bare all over or buried all over | one decision a piece |
| `Trim` | `mem_frontier_iff_witness` | a sheet's point is boundary exactly where a point beside it, with no sheet between, is clear of the sweep | `Env::witness` |
| `Trim` | `subset_frontier_of_collar`, `subset_buried_of_collar` | the same for a whole piece | `keep::counted` |
| `Count` | `count_eq_zero_iff` | the count is zero exactly outside the sweep | `Witness::low` |
| `Count` | `count_eq_add_one`, `count_eq_of_clear` | across one sheet the count changes by one, and by nothing else | the plus-one rule, `keep::about` |
| `Algorithm` | `trim_eq_frontier` | off the cuts, the boundary is exactly the pieces whose witness is clear of the sweep | `cut_by_crossings` |
| `Kernel` | `trim_sweep` | the same for a sweep through `[a, b]`, from its contact set | `swept_exact` |

## What the proofs ask of the kernel

`trim_sweep` holds under hypotheses the kernel has to make true. Each is a check it makes or
a bound it computes, not something the proof gives:

1. The cuts hold every crease (`hC`). This is the search: it is complete only as far as each
   bound that drops a pair is sound.
2. The pieces hold the contact set off the cuts (`hcover`): no sheet is refused.
3. Each piece has a collar clear of every sheet with its witness in it (`Piece.clear`,
   `Piece.mem`): `Env::witness` asks only where its own sheet is the one sheet within the
   offset.
4. The contact is open beside each piece (`Piece.opens`): the witness's own turn is a least.

Not modelled: floating point, the sheets' fits to tolerance, and the sewing of the kept
pieces into a shell.

## The computable layer

`Sweep/Exec` holds definitions that run: lists, arrays and plain recursion, with no
`Finset` and no choice. `spans` is written over any ordered field, so the same text runs
over `ℚ` and is stated over `ℝ`; the others are over `ℚ`, `ℤ` and `ℕ`. The kernel's
functions are ported from them line by line. Each has a theorem that ties it to the model
above, and `Vectors.lean` writes cases with their answers for the port to be held against.

| Lean (`Sweep.Exec`) | What it is | Theorems | Rust function |
|---|---|---|---|
| `spans`, `spansFrom` (`Exec/Spans`) | the walk through time from `a` to `b` that counts the separate spans through which the body holds a point; `none` where the fuel runs out, or more than `rides` steps in a row are `still` | see below | `proved::spans`, which `Env::spans` runs |
| `about`, `lowsFrom` (`Exec/About`) | going round an edge, each piece's count on its low side above the count of the wedge before the first piece; `none` where the pieces do not close up | `about_spec`: `none` exactly where the count does not come back, else entry `i` is the lower count of the two wedges beside piece `i`, above the first wedge's | `proved::about`, which `keep::about` runs |
| `spread`, `spreadLoop`, `tell` (`Exec/About`) | the count carried from the pieces a witness told to the pieces about their edges, and the places `(edge, piece, piece)` where two disagree | `spread_sound`: where the seeds and the edges' entries are true counts, nothing is torn and every count told is the true one. `spread_seeds`: a count given stays, and as many come back as were given | `proved::spread`, which `Env::counted` runs |
| `find`, `Box.holds`, `Box.small`, `Box.halves` (`Exec/Boxes`) | `Sweep.search` on rational boxes in the plane: the boxes no wider than `eps`, or `fuel` halvings deep, that hold a point sought | `find_complete`: every point sought that the box holds is in a box kept. `find_subset`: the boxes kept lie within the box | `proved::search`, which `Cells::hunt` runs on pairs of patches |
| `inSlide`, `dot` (`Exec/Slide`) | whether a convex body, given by its faces, slid along a straight line holds a point at some instant | `inSlide_iff`, `inSlide_iff_real`: true exactly where an instant from 0 to 1, rational or real, has every face hold the point. `inSlide_iff_mem_swept`, `inSlide_iff_mem_places`: so exactly where the point is in `swept` of the body carried by the slide, the union of the body's places | none: it is what `Env::spans` is held to |

The theorems of `spans`:

| Theorem | What it says |
|---|---|
| `spans_zero` | a count of zero: no instant from `a` to `b` holds the point deeper than `2 * dip + ε`, where a step loses no more of the point's distance than its share `ρ ≤ 1`, or `ε` |
| `spans_pos` | a count above zero: an instant from `a` to `b` holds the point within the body |
| `spans_witnesses` | a count of `c`: `c` instants in order that hold the point, and between each two an instant at which the point is farther out than `dip` |
| `spans_ends` | with a least step `σ` above zero that is never `still`, the walk ends from any fuel above `⌈(b - a) / σ⌉` |
| `stepBound_of_lipschitz` | the kernel's step `t + max σ (ρ * d / L)`, with the distance changing no faster than `L`, goes forward and meets the step bound with `ε = L * σ` |
| `not_mem_buried_of_spans`, `not_mem_buried_of_spans_lipschitz` | so a count of zero tells that the point is not within the sweep of the body shrunk by `2 * dip + ε` |
| `mem_buried_of_spans`, `mem_swept_of_spans` | and a count above zero tells that the point is in the sweep through `[a, b]` |
| `spans_cast` | the walk run over `ℚ` gives what the walk over `ℝ` gives |

The ports are in `crates/cadrs_kernel/src/native/sweep_proved.rs`, and the kernel's own code
calls them: what runs in a sweep is what the cases below are held to. Its tests read the
five files:

| Test (`cargo test -p cadrs_kernel --lib`) | Holds |
|---|---|
| `proved::tests::the_walk_counts_what_leans_does` | `proved::spans` to `spans.json` |
| `proved::tests::the_counts_about_an_edge_are_leans` | `proved::about` to `about.json` |
| `proved::tests::the_counts_carried_are_leans` | `proved::spread` to `spread.json`, the torn places and their order too |
| `proved::tests::the_search_keeps_leans_boxes` | `proved::search` to `find.json`, the boxes in order |
| `spans::tests::a_slid_boxes_points_are_leans` | `Env::spans`, on the kernel's own box slid along a line, to `slide.json`: the count is above zero exactly at the points `inSlide` holds |

## The shortcuts

`Sweep/Prune.lean`. A shortcut in the kernel is proved here before it is written there: that
it loses nothing, and where it can be said, that it is the most its answer allows.

| Theorem | What it says | In the kernel |
|---|---|---|
| `HeldDeeper.of_standIn`, `not_heldDeeper_of_standIn` | a stand-in for the body that strays from it by `e` at most answers for it: held deeper than `n + e` by the stand-in is held deeper than `n` by the body | `Env::held_deeper`: the body's mesh, by its deflection |
| `HeldDeeper.near`, `subset_buried_of_heldDeeper` | where the distance changes no faster than `K` from point to point, a point held deeper than `n` holds the ball of radius `n / K` about it | `Cells::buried`: one question for a whole patch |
| `disjoint_of_heldDeeper` | a pair of patches holds no crease where one of them lies in such a ball | `Cells::in_ball`, at the pair's crossing point |
| `ball_widest` | no wider ball follows from that answer: a body gives it and leaves the ball's rim bare | the ball is not grown |
| `no_hold_near` | where the distance changes no faster than `L` in time, an instant at which the point is `m` short of held rules out every instant within `m / L` | the strides of `Env::held_deeper` |
| `stride_longest` | no longer stride follows from that answer | the stride is not lengthened |
| `visits_mono`, `search_mono` | a bound that clears more costs the search no box, and keeps no box more | every bound is tried, cheapest first |
| `search_add` | the search `n + m` deep is the search `n` deep, then the search `m` deep of each box that kept | `Cells::run`: a run, then each of its pairs at once |
| `runs`, `runs_eq_search` | the search in runs at most `top` deep, each of every box the one before kept, is the search, in the same order | `Cells::run`: runs [`TOP`] deep, so no run holds more than 2^`TOP` pairs |
| `spread_step_skip` | what a piece tells about every edge it tells about its own edges | `proved::spread`'s list of each piece's edges |
| `not_folded_of_nonneg` | a patch is not folded once one of its thetas is not below zero | `Patch::folded` asks a theta only while those before it are below zero |
| `disjoint_of_side` | two flat pieces have no common point where the corners of one lie on one side of a plane holding the other | `Patch::pierced`: a triangle on one side of another's plane is not tested against it |
| `clear_comm` | a pair cleared by one of two bounds is cleared whichever is asked first | `Cells::tell`: the plane between two patches before their places in their sheets |
| `not_deeper_of_near` | a point with a boundary point nearer than `n` is not held deeper than `n` | `MeshDistance::deeper` stops at the first triangle nearer than the depth |
| `no_hold_within` | a point `m` short of held at one seat in the body's frame is not held at any seat nearer that one than `m` | `Env::next_within`: the walk passes over samples by how far the point has moved |
| `stride`, `stride_some`, `stride_none`, `stride_eq` | a walk that passes over only samples that are not deep finds the first deep sample, whatever its strides | `Env::held_deeper`, `Env::deep_at`: a longer stride changes the cost, not the answer |
| `square_iff_rows_cols` | a cell lies in the square about a marked cell exactly where a row within `m` has a marked cell within `m` | `Outline::of`: the margin spread along rows, then columns |

### The vectors

```
lake exe vectors                  # from this directory
lake env lean --run Vectors.lean  # the same files, without building the executable
```

The first writes the five files under `vectors/` anew; its first build compiles Mathlib's C
files, which takes long. The cases come from a fixed generator with no clock in it, so the
files are the same on every run. Each file is `{"cases":[…]}` with one case to a line. A
rational is the pair `[numerator, denominator]` of whole numbers, in lowest terms.

| File | A case | Its answer |
|---|---|---|
| `spans.json` | `knots` (pairs `[t, v]` of rationals, `t` rising), `lip`, `least`, `share`, `dip`, `from`, `until` (rationals), `rides`, `fuel` (whole numbers) | `count`: `spans next still rides dip g from until fuel`, a whole number, or `null` for `none` |
| `about.json` | `ups`: 0 to 8 flags | `lows`: the list `about ups` gives, or `null` |
| `spread.json` | `low`: a whole number or `null` for each piece; `edges`: for each edge its entries `[piece, above]` | `told`, `torn`: the two parts of `spread edges low`, `torn` as triples `[edge, piece, piece]` in the order `spread` gives them |
| `find.json` | `box` (`[lo.x, lo.y, hi.x, hi.y]`), `pts` (pairs `[x, y]`), `eps` (rationals), `fuel` | `found`: the boxes of `find pts eps fuel box`, in order, each as `box` is |
| `slide.json` | `faces` (each `[nx, ny, nz, c]`), `slide` (`[x, y, z]`), `points` (each with `at`: `[x, y, z]`) | `in` at each point: `inSlide faces slide at` |

In `spans.json`, `g` is the piecewise linear function through the knots: the first knot's
value before it, the last knot's after it. `next t d = t + max least (share * d / lip)` and
`still d = (share * d / lip < least)`. Every number is a dyadic rational. A walk in floating
point does not have the walk's values exactly, so a case is kept only where it is decided
with room: no comparison the walk makes on such values (`dip < g'`, `g' < -dip`, the `still`
test, `g from < 0`, the step against `until`) is nearer than `1/1048576`, and a tie is kept
only between values that are exact (`from`, `until`, and least steps on from them). The
cases end by count (none, one, two, more), by fuel and by rides.

In `slide.json` a body is a box by its six faces, the normals along the axes, a few with one
or two more faces whose unit normals are rational. The slide has no part zero and lies along
no face. A point is kept only where the answer is the same for the body grown by 1/64 and
shrunk by 1/64 (each face's `c` raised or lowered), so a kernel in floating point must
agree. The first case is the box `[-10, 10] × [-6, 6] × [0, 8]` slid by `(7, 3, 2)`, the
second the same box slid by `(-4, 9, 5)`.

In `find.json` every number is a dyadic rational, so the halving is exact in floating point
too. Some points lie outside the box and some on its sides or its middle, and in some cases
the fuel runs out before the boxes are small.

In `spread.json` some cases are made to agree (true counts above a common base about each
edge), some are those with an entry or a seed changed, and some are made of anything.
