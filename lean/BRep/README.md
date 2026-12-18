# Exact B-rep algorithms, proved in Lean

The mathematics under exact B-rep operations, stated as theorems and proved in Lean 4 with
Mathlib: Booleans, extrusion, revolution, and the trim of a general sweep.

The aim is a trim rule for swept solids that holds for any solid and any motion, with no
thresholds: which surfaces can bound the sweep, where each can change from kept to dropped,
and how one test decides a whole piece.

| Where | What |
|---|---|
| [`papers/exact-trim.md`](../papers/exact-trim.md) | The manuscript: definitions, theorems, proofs in words, seven worked cases, and what is and is not proved |
| `BRep/` | The Lean library that proves every theorem in the manuscript |
| [`ComparatorChallenges/`](../ComparatorChallenges) | The same statements with proofs left out, for Lean's `comparator` to check the library against |
| [`docs/`](../docs/README.md) | One note per file of the library, listing each checked statement |
| [`formalization.yaml`](../formalization.yaml) | The catalogue: every checked declaration, its file and its challenge |
| [`tools/`](../tools) | `make_challenges.py` writes the challenges, notes and catalogue from the library; `check_citations.py` checks that every name the documents cite exists; `check.sh` builds and checks everything |

## The result in one paragraph

A Boolean union is the union of two solids, and a sweep is the union of a solid's places over
an interval of time: both are a family of solids over a compact set of parameters.
(Intersection and difference are not, and are proved on their own.) A boundary point of the union is
touched by a member and strictly inside none. A surface of candidates can pass from the
boundary into the union only across a crease (a second member touches) or a fold (the
contact turns over in time), and both are solution sets of equations. Cut along those, and
each connected piece is on the boundary all over or inside all over. One point of the piece
decides it, or one witness beside it: the piece is kept exactly when the solid is strictly
away from the witness at every instant.

For a solid with edges and corners the same is proved with no derivative at all. Cut the
candidate surfaces wherever they are not a single two-sided sheet: where two cross or
touch, and where one ends. Each connected piece is then on the boundary all over or off it
all over, and it is on the boundary exactly when, of two probe points across the sheet, one
is in the sweep and the other is not. Each probe is decided by a walk through the motion's
time that is proved to end with the right answer. The kept pieces are a boundary
representation: finitely many faces, with their edges and an outward side.

The general theorem (`General.lean`, Theorems 41 and 43 of the manuscript) leaves nothing to
choose by hand. From a solid with smooth faces and a smooth motion it constructs finitely
many patches that hold the sweep's boundary. It merges those that lie on one another, cuts
them along their least cut set, and keeps each connected component by two probes. What it
asks of the data is that singular points, self-contacts and the borders of overlaps take no
area, and that the components are finite in number. Crossings at an angle need no hypothesis.
What it does not give is an algorithm that draws the crossing curves; the manuscript's
Section 9 lists this and the other open points.

## Check it

```sh
tools/check.sh
```

builds the library, scans it for unfinished proofs, checks that the challenges and the
documents are in step with it, and runs `lake comparator` on every challenge: one per file
of the library, covering every public theorem. It needs Lean through `elan` (the toolchain is pinned in `lean-toolchain`)
and `bubblewrap` for the comparator's sandbox. The first build fetches Mathlib's prebuilt
files with `lake exe cache get`, run from `lean/`.

## Layout of the library

| File | Contents |
|---|---|
| `Family.lean` | The union of a compact family; buried set, shell; the boundary lies on the shell |
| `Boolean.lean` | Union, intersection, difference; the trim by pieces; results are solids; regularized intersection; coincident faces |
| `Trim.lean` | Creases, folds, one decision per piece; the trim by one point, by witnesses, by one probe; creases as local Booleans |
| `Finite.lean` | A Boolean union as a finite family |
| `Contact.lean` | A sweep over `[0, 1]`: the contact condition to first and second order, ends and edges; crossing, fold and rim sets |
| `SweepTrim.lean` | When a contact has not folded and a sheet has an outside; the trim of a sweep in its three forms |
| `Certificate.lean` | Finite certificates for the trim's tests; boxes that hold every crossing and close in on them |
| `Motion.lean` | The sweep of a solid by a motion; the lead is zero |
| `Extrude.lean`, `Revolve.lean` | The two simple sweeps, with the boundary of a prism, and of a solid of revolution through a full or a partial turn |
| `Parametric.lean` | Swept faces and bodies as images; the candidate sheets of a B-rep; the envelope |
| `Sheet.lean` | The trim by sheets, for solids with edges: the parity rule across a sheet, one decision per piece, the trim decided by two probes a piece, when candidates are a sheet, Booleans as a case |
| `Example.lean` | A worked trim on the line, checked three ways |
| `Regular.lean` | The trim in a kernel's terms: candidates by equations or by patches, the two-probe test, arrangements |
| `Assemble.lean` | What a boundary representation is, and the proof that the trim gives one; cuts of no area hide nothing; certified probe steps; the sweep from faces and motion |
| `Envelope.lean` | The envelope of a moving face as finitely many smooth patches |
| `Cuts.lean` | The least cut set of any family of patches; a crossing at an angle takes no area |
| `Merge.lean` | Patches that lie on one another over an area, merged |
| `General.lean` | The general trim, and the general sweep |
| `Count.lean` | In how many spans of time a point is held, and how that changes across a sheet |
| `Walk.lean` | The walk through time that decides a probe, proved to end with the right answer |
| `Search.lean`, `Prune.lean` | Searches by subdivision that lose nothing, and what may be skipped |
| `Exec/` | The same as programs over the rationals and the integers, proved against the real statements |
| `Corner.lean` | A worked trim in the plane with a crease: a Boolean union, by regular pieces and by equations |
| `Push.lean` | A worked sweep of a solid with corners: a square pushed half its width, candidates from its edges, trimmed by sheets |
| `Capsule.lean` | A ball pushed along a line in space: spheres and a tube, seven pieces, three kept, the whole boundary |
| `Orbit.lean` | A disc carried half way round a point: the envelope, seven arcs, three kept, and the three-face boundary representation |
| `Turn.lean` | A box turned a full circle about an axis beside it: ten patches, eight faces kept, by the stated cuts and by the general theorem |
| `Swallow.lean` | A rigid motion whose envelope folds twice and crosses itself: the flaps past the crossing dropped |
| `Arcs.lean` | Crossings and folds are finitely many smooth arcs |
| `Solids.lean` | The boundary representations of a prism and of a turn |
| `Parity.lean`, `Clear.lean` | The boundary pieces about an edge are even in number, and which sheets that could not be made spoil it |
| `Layers.lean`, `Near.lean` | Where a sheet's crossing with itself ends; how far apart two faces' contacts lie along an almost smooth edge |
| `Fold.lean`, `Shared.lean` | A fold taken out of a shell; two cuts that lie along each other, as one |
| `Back.lean` | The sweep run backwards; a spline moves no farther than its control points |
| `Refit.lean`, `Over.lean`, `Knots.lean` | How far a surface moves on fewer knots, on fewer points over its face, and with its knots rounded |
| `Cover.lean` | A face shown to be boundary all over from finitely many of its points |
| `Ray.lean`, `Tip.lean` | A line against a spline patch; which side of a hole's tip a cut leaves by |

## Beside `Sweep`

`Sweep` is the kernel's own sweep, rule by rule, with the vectors its Rust is held to. `BRep`
is the general theory, on definitions of its own; neither imports the other. `Search.lean`,
`Prune.lean`, `Count.lean`, `Walk.lean`, `Parity.lean` and `Exec/` state on `BRep`'s
definitions what `Sweep` states on its own, and `Refit.lean`, `Knots.lean`, `Ray.lean` and
`Tip.lean` are in both.
