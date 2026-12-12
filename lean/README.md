# The exact sweep and its trim, proved

Lean 4 with Mathlib. The library `Sweep` states the kernel's exact sweep
(`crates/cadrs_kernel/src/native/sweep_*.rs`) as mathematics and proves each rule the trim
decides by. No `sorry`; every theorem rests on Lean's three standard axioms only.

```
cd lean
lake exe cache get   # Mathlib's built files, once
lake build
```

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
