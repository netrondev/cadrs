# Feedback on SWEEP_WORK.md

Written 2026-12-12 15:44, from the uncommitted diff on `swept_exact` (on top of 9c5ecd9f). It covers `SWEEP_WORK.md` as saved at 15:33 and the code as saved at 15:39. The check was by reading the diff, the Lean statements and the logs in `target/sweep_ladder/logs`; nothing was built or run for it.

The report is mostly accurate. Three things need correcting, and the first should be settled before the Rust is committed.

## To correct

### 1. "The same volume to nine decimals" no longer holds

It is true of build `s9`, which the report describes. `sweep_contact.rs` and `sweep_cut.rs` changed at 15:39, after the report, and build `c2` (15:40) gives other volumes for two shapes. The other twelve measured shapes are unchanged, and every face count is the same.

| Shape | `s9` | `c2` | Difference |
|---|---|---|---|
| torus | 54749.925856037 | 54749.927036509 | 1.2e-3 mm³ |
| rounded | 52277.765960184 | 52277.765961046 | 8.6e-7 mm³ |

Two changes in the diff can alter the result, and the report mentions neither:

- `Env::pieces_refined` (`sweep_cut.rs:292`, called at 230 and 285) puts more points on the pieces a curve was split into. This is the likelier cause.
- The "too few left" case (`sweep_contact.rs:4819`) now drops an end's own point where it is there twice.

Which of the two moved the volumes has not been tested. The new values may well be the better ones, but that has to be shown. They look like work on the cone, which still fails on `c2`.

To do:

- Find which change moved the torus, and check the new volume against something independent of both builds.
- List both changes in the report as changes to the result, apart from the speedups.
- Measure again and update the table. Compare instructions: the `c2` wall times are about double those of `s9` for the same instruction counts, and the boat was running at the time.

### 2. The proof claim is too strong

The report says each change "is proved in `lean/Sweep/Prune.lean` to give the same answer, and the Rust names the theorem". All seven theorems in its table exist, but:

- Five of the table's rows say "none needed", and the first cites `in_face_boxed`, which is not a theorem. "Each" should be "each that needs it".
- The Rust does not name `clear_comm` or `stride_eq`.
- `mesh_distance.rs:294` cites `not_heldDeeper_of_near`, which does not exist. The theorem is `not_deeper_of_near`.
- The theorems are about exact numbers. The code uses small margins for rounding (`1e-11 * big` in `Patch::pierced`, `tol::REL` in `Env::next_within`), which the proofs do not cover. One sentence saying so is enough.

### 3. The boat's bad geometry is not mentioned

The report gives time as the only thing in the boat's way. `boat-s9full-band.log` also shows:

- Three contacts that no surface fits: faces 148, 1444 and 1958.
- Two cells with points that are no number: cell 10430 (576 of 12475) and cell 9034 (37 of 4183).
- A contact's point at about (2.3e9, -5.1e9, 2.4e9) mm, from a first parameter of 21235.6 where the box runs from 26.3 to 27.9.

`boat-ee05-band.log`, from before this work, shows the same, so the speedups did not cause it. It does mean the boat may finish and still have holes or wrong faces. It belongs under "What still limits it".

The full boat run uses the `s9` build. Its result will not include the 15:39 changes, and the report should say so when it comes in.

## What holds

- The shape times, faces and volumes match the logs of `base` and `s9`. The instruction counts fell too.
- The boat's contact set takes 74 + 67 + 16 = 157 s in `boat-s9.log`, down from about 770 s.
- Ball, cone and capsule also fail on the `base` build.
- No fault was found in the reuse between rounds, the samples a patch remembers, the strides through the motion or the raster's spread. This was a reading of the diff, not a test, and the sheet-fitting code was not read in full.

## Suggested order

1. Explain the torus and rounded volumes.
2. Correct the report and the comment in `mesh_distance.rs`.
3. Trace faces 148, 1444 and 1958, the two cells and the far point.
4. Then trace each buried crossing once instead of halving along it. The report is right that this is the next large speedup. It needs its own proof first.
