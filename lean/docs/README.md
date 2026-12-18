# Notes by file

One note per file of the library: what it covers, and the statements that
Lean's `comparator` checks, which are all of the file's public theorems.
Written by `tools/make_challenges.py`.

| Note | File | Covers | Theorems |
|---|---|---|---|
| [001](001.md) | `BRep/Boolean.lean` | Booleans | 23 |
| [002](002.md) | `BRep/Family.lean` | The union of a family of solids | 15 |
| [003](003.md) | `BRep/Trim.lean` | The trim of a compact family | 22 |
| [004](004.md) | `BRep/Finite.lean` | Booleans as finite families | 4 |
| [005](005.md) | `BRep/Contact.lean` | The contact conditions of a sweep | 24 |
| [006](006.md) | `BRep/SweepTrim.lean` | The trim of a smooth sweep | 14 |
| [007](007.md) | `BRep/Certificate.lean` | Finite certificates | 7 |
| [008](008.md) | `BRep/Motion.lean` | The sweep of a solid by a motion | 8 |
| [009](009.md) | `BRep/Extrude.lean` | Extrusion | 15 |
| [010](010.md) | `BRep/Revolve.lean` | Revolution | 17 |
| [011](011.md) | `BRep/Parametric.lean` | Faces and bodies swept as images | 6 |
| [012](012.md) | `BRep/Sheet.lean` | The trim by sheets | 31 |
| [013](013.md) | `BRep/Regular.lean` | The trim in a kernel's terms | 34 |
| [014](014.md) | `BRep/Assemble.lean` | The boundary representation | 15 |
| [015](015.md) | `BRep/Envelope.lean` | The envelope as patches | 7 |
| [016](016.md) | `BRep/Cuts.lean` | The least cut set | 8 |
| [017](017.md) | `BRep/Merge.lean` | Patches that lie on one another | 7 |
| [018](018.md) | `BRep/General.lean` | The general trim | 8 |
| [019](019.md) | `BRep/Count.lean` | The count | 4 |
| [020](020.md) | `BRep/Search.lean` | The search and its shortcuts | 13 |
| [021](021.md) | `BRep/Walk.lean` | The walk through time | 12 |
| [022](022.md) | `BRep/Prune.lean` | What may be skipped | 18 |
| [023](023.md) | `BRep/Exec/Boxes.lean` | Runs: subdivision over the rationals | 5 |
| [024](024.md) | `BRep/Exec/About.lean` | Runs: the count about a cut | 12 |
| [025](025.md) | `BRep/Exec/Spans.lean` | Runs: the spans of time that hold a point | 17 |
| [026](026.md) | `BRep/Exec/Slide.lean` | Runs: a point against an extrusion | 10 |
| [027](027.md) | `BRep/Example.lean` | A worked trim on the line | 26 |
| [028](028.md) | `BRep/Corner.lean` | A worked Boolean with a crease | 23 |
| [029](029.md) | `BRep/Push.lean` | A worked sweep of a solid with corners | 47 |
| [030](030.md) | `BRep/Capsule.lean` | A worked sweep in space, with curved faces | 47 |
| [031](031.md) | `BRep/Orbit.lean` | A worked sweep in the plane, with a turn | 63 |
| [032](032.md) | `BRep/Turn.lean` | A worked sweep in space of a turning box | 66 |
| [033](033.md) | `BRep/Swallow.lean` | A worked sweep whose envelope folds and crosses itself | 46 |
| [034](034.md) | `BRep/Arcs.lean` | The edges are arcs | 4 |
| [035](035.md) | `BRep/Solids.lean` | The boundary representations of a prism and a turn | 6 |
| [036](036.md) | `BRep/Parity.lean` | The pieces about an edge | 6 |
| [037](037.md) | `BRep/Clear.lean` | A sheet that could not be made | 3 |
| [038](038.md) | `BRep/Layers.lean` | Where two layers of one sheet come together | 3 |
| [039](039.md) | `BRep/Near.lean` | Two faces' contacts along an almost smooth edge | 4 |
| [040](040.md) | `BRep/Fold.lean` | A fold taken out of a shell | 6 |
| [041](041.md) | `BRep/Shared.lean` | Two cuts that lie along each other | 3 |
| [042](042.md) | `BRep/Back.lean` | The sweep run backwards | 3 |
| [043](043.md) | `BRep/Refit.lean` | A surface on fewer knots | 1 |
| [044](044.md) | `BRep/Over.lean` | A surface on fewer points over its face | 2 |
| [045](045.md) | `BRep/Knots.lean` | Rounded knots | 5 |
| [046](046.md) | `BRep/Cover.lean` | A face shown to be boundary from finitely many points | 4 |
| [047](047.md) | `BRep/Ray.lean` | A line against a spline patch | 3 |
| [048](048.md) | `BRep/Tip.lean` | Which side of a hole's tip a cut leaves by | 1 |
| [049](049.md) | `BRep/Exec/Alone.lean` | Runs: a walk that may stop early | 4 |
| [050](050.md) | `BRep/Exec/Rides.lean` | Runs: a walk with less patience | 3 |

Total: 735 theorems.
