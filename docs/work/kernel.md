# Kernel work list

Measured at `68228ad7` (2026-12-09) unless an entry says otherwise.

"Histories" are the 400 random feature histories of
`procedural_measures::histories_of_features_keep_what_any_solid_keeps` (`--ignored`): a prism of
4–10 mm takes two to five steps (round, chamfer, hole, boss, draft, grow, shell) of 0.15–0.6 mm and
must keep the identities of `kept`. Seeds 20261208 (the default), 101 and 303; `CADRS_PROC_CASES`,
`CADRS_PROC_SEED`, `CADRS_PROC_CASE` choose them.

## Reported issues

### ◐ #629: the reporter's own model has not been tried
A round beside a drafted face and its root's round builds on shapes made to match the report
(`issue_reports::a_round_beside_a_drafted_face_and_its_roots_round`: drafts of 2° and 5°, root 30,
r 1, 3 and 8, to 2e-5); the model itself, and whether "a rail that doesn't leave its face" was
what it showed, are unchecked.

### ☐ #629: a fill over several faces beyond needs them square to the side face
`blend::swept_square` lets `cut_chain` cut only by a plane square to the side or a cylinder along
its normal, in one open run; otherwise the sampled check decides and usually refuses.

- **Wanted:** drafted or conical faces beyond, joined smoothly, each cutting over its own stretch.
- **Open:** no test shape yet.

### ☐ #629: an overhang is found by samples
`blend::faces_beyond` samples the strip 33 × 16 and runs on only past vertices inside it; a far
edge that clips the strip with no vertex inside may be missed, leaving a sliver of fill past the
face. No case found.

### ☐ #629: with Allow edge overflow off, a round hanging over a single face is not refused
Only a round over a chain of faces is (`blend_once`): one face may be the edge's own end face.
No case found.

### ☐ #629: overflow is built only where a round fills a straight edge between flat faces
A convex edge (a rim or wall narrower than its round), a curved edge or face, and a chain of
edges are refused as before.

- **Wanted:** the same rule for each: the round's surface runs on and the face beyond cuts it.
- **Done when:** a generator for each holds its closed form, and the histories have no "too large
  for the face beside edge" (16 of 400 on seed 20261208).
- **Known:** `faces_beyond` asks for a fill, a `Curve::Line` edge and `Surface::Plane` sides; the
  chain tool's `check_fits` is untouched;
  `procedural_measures::a_round_wider_than_the_rim_it_rolls_on_says_which_face` expects the refusal.
- **Open:** what Onshape builds for a rim narrower than its round has not been read.

### ◐ #629: with the root's round the result is good to 4e-6 mm³, not exact
The cut between the round's cylinder and the root's is a fitted curve.

- **Wanted:** that cut exact, the root shapes held as the plain ones are (1e-7).
- **Done when:** `issue_reports::a_round_wider_than_the_face_beside_its_edge_runs_onto_the_next`
  holds its root cases at 1e-7 (2e-5 now).
- **Known:** r ≤ 4.5 goes through the local fillet (1.4e-7); r ≥ 4.6 through the tool and the
  curved cut (3.0e-6 to 3.9e-6 in volume, 2.3e-6 to 3.0e-6 in the strip's area). Where the round
  is larger than the root (root 5, r 8, leans of 75° and over) the same cut is 2.1e-5 to 4.1e-5
  off: `upright_rounds(75.0, 6.0, 5.0, Some(5.0), 8.0, &[-1.0, 1.0])` fails at 2e-5.

### ☐ #628: leaning sides with a middle face not along their line, and faces that are not flat
`blend::full_round` refuses both ("needs side faces parallel to one direction with the middle
face", "needs flat side and middle faces").

- **Wanted:** three planes through a point: the ball's centre runs on a line through the apex, its
  radius growing with the distance, so the blend is a right circular cone touching all three.
- **Known:** parallel sides under any flat middle face build the cylinder of half their distance
  and match Onshape on six shapes (`full_rounds_over_leaning_tops_measure_as_onshapes`). The tool
  is a prism; a cone needs a revolve or a loft of two circles.
- **Open:** what Onshape builds for the cone case has not been read.

### ☐ #628, #629: nothing is pushed and the issues are not answered
- **Open:** push `claude/rolling-ball-surface` and reply on the issues when the owner says.

## brep-bench (595 of 612 on 2026-12-09; `~/work/brep-bench`, `python3 harness/run.py --kernel cadrs`)

### ☐ A fill wider than a pocket's corners has two answers
Cylinder corners get springrep's quarter-ellipse patch (`fillet::rim_corners`), cone corners the
spindle torus's lemon (`blend::clipped_at_axis`): 58.165 against 58.057 mm³ on a 20 × 16
pocket, corners 1, fill 2.

- **Wanted:** one answer as the draft goes to 0.
- **Known:** NIST CTC-02's reference is within 4e-6 of the lemon with full-length strips;
  `a_pocket_floor_fillet_over_smaller_corner_rounds_closes_each_corner_with_a_patch` asserts the
  patch.
- **Open:** which one. The lemon is tested at 90° corners only (NIST's 60° and 30° turns by the
  bench's numbers), and a rim whose wall is a sphere or torus is not clipped.

### ☐ The blend tool's loft of a closed edge leaves its two end sections in the solid
Two coincident planes back to back, zero volume, and `Body::check()` passes them: +37.9 mm² on
NIST CTC-02's +x side pad before the local fillet took that edge.

- **Wanted:** a closed chain's tool that closes on itself, and a check that refuses coincident
  opposite faces.
- **Known:** `blend_chain::chain_tool` lofts from s = 0 to s = len with end caps. To see it,
  take `closed_turn` out of `fillet::split`:
  `fillet_round_a_drafted_pads_root_either_way_round` then fails with "the boolean left an open
  shell".

### ☐ NIST CTC-02 as read from STEP less cadrs's rebuild fails, after 75 s
"the boolean left an open shell", each way round; the reference in common with a box failed for
25 of 48 boxes (not run again).

- **Wanted:** the pieces that differ, in seconds.
- **Known:** two solids of 637 and 487 faces a hair apart all over. A run takes 13 to 25 s and
  12 to 18 million units of work, nearly all in nine pairs of faces: the reference's B-spline
  blends against the rebuild's blends, which touch along a rail. The numeric search
  (`ssi_numeric::search`) cuts such a pair down to its smallest cells all along the curve: 2.2
  million cell pairs and 160 000 touching points a pair, each a projection onto a B-spline
  (`CADRS_SSI_DEBUG=1` prints the counts). The ladders and the kernel's second try ran it nine
  times and more (over 580 s, not ended) until a boolean's retries shared one work budget. The
  file declares an uncertainty of 0.01 and some edges stand 0.0096 off their faces.
  Scratch programs: `kernels/cadrs/examples/boxcmp.rs`, `stepdiff.rs` in the bench checkout.
- **Open:** a curve two surfaces touch along followed from its first point, not found cell by
  cell.

### ☐ NIST CTC-02 read from STEP measures 3.8e-6 high
`import_step` then `mass_properties`: 47106994.945 mm³ against the harness's 47106816.176 (Open
CASCADE reads 47106842.253).

### ☐ NIST CTC-02's STEP as an Import feature measures 1.3e-4 low
`cargo test -r -p cadrs_cadir --test nist -- --ignored --nocapture`: the twin imported into a
Part Studio (`cadrs_core::import::AddImport`) has parts of 47100785.505 mm³ and 2481839.185 mm²
(2026-12-09) against 47106816.176 and 2480623.935; `import_step` alone reads 3.8e-6 high (above).

### ☐ The benchy's construction takes 6.7 s
`integration/benchy` in the bench's runner: 6.71 s (17.6 s of CPU), 7.97 s before a spline
farther than the tolerance by its poles' box was left out of `on_curve` and of the nearest
edge's choice (640,000 misses of the 32 samples kept per thread made 55 million points).

- **Wanted:** as near instant as it can be made (the person, 2026-12-10).
- **Done when:** the bench's time for it, with the same volume to the last digit
  (15550.87590880753).
- **Known:** its 109 booleans take 5.2 s of the profiled 6.0 (70 subtractions 4.1 s), their
  surface-surface intersections 3.1 s; the largest are the union of 1106 by 271 faces
  (0.48 s, 0.18 of it splitting faces) and the subtractions of 164 by 58 (0.42 s), 216 by 24
  (0.27 s), 131 by 35 and 92 by 26 (0.22 s each), nine tenths of each intersecting. By
  function, of 18.6 CPU-seconds sampled after the change: a spline curve's point 21%,
  `Surface::project_grid` 17% (`check_faces::sided_roots` 4.7, `ssi_numeric::sdist` 3.6,
  `ssi::sdist_hint` 3.4), the mass integrals of the result 16%, the check of the whole body
  after each boolean (`NativeKernel::whole_of`, `blend::made_problem`) 7%.
  `cargo build --profile profiling` in the runner's folder with
  `RUSTFLAGS="-C force-frame-pointers=yes"` gives `perf record --call-graph fp` its stacks.
- **Open:** whether the check after a boolean can keep to the faces it changed; why the
  intersections of 164 by 58 faces take 0.36 s.

### ☐ Steps of the benchy's construction the kernel refuses
`integration/benchy` passes (15550.876 mm³ against 15550.9999, 9432.403 mm² against 9432.404)
by a runner that goes round these (`kernels/cadrs/src/shared/benchy` in the bench checkout);
none is a test of the kernel's yet.

- **Known:** built in 6.8 to 8.0 s by the bench's release runner (4 cores, 2026-12-10) when the
  pads, parts, openings, fittings and lettering each go in one boolean (`cut_all`, `union_all`;
  in no pushed runner yet), 16.1 to 16.7 s one at a time, with the same measures. Of what is
  left, projection onto surfaces (`Surface::project_grid`) takes 31%, surface intersections
  21%, fillets 8% and the check after each boolean 8% (perf, inclusive).

- **Wanted:** each built, or refused for a reason a person can act on.
- **Known:** `BENCHY_STAGE=<stage> BENCHY_DEBUG=1 brep-bench-cadrs integration/benchy out.stl`
  builds one part (stages in `shared/benchy/mod.rs`).
  - A rim of the rail's band rounded alone at 0.2 (any one of its edges; stage `band`): "a
    fillet end that doesn't cross an edge round its vertex". The rim runs on smoothly into the
    next edge at both ends, and a Fillet has no end partway along a smooth chain.
  - The well's creases at 1, running over rounds of 1 (stage `open_round`): "the fillet is too
    large for the faces at the edge"; at 0.8 the fillet end's refusal; 0.5 is built. The runner
    leaves that corner sharp and rounds it in the same Fillet.
  - The well's upright corners at 0.6 after its rims are rounded 0.2: "a fillet along an edge
    that is convex in part". Where two rims' rounds meet in the well's concave corner the rim
    Fillet leaves a pinched patch (its normal swings 170° along an edge 0.0138 long) where the
    part has a mitre, so the corner's crease runs on over it; it is the mitre below. The runner
    rounds the corners first.
  - A round's fill (the rounded body less the sharp one, a sliver lying on the hull's faces)
    united with the hull: "the boolean left an open shell". The fill has a lens of the round's
    strip between its rail and the imprint of the hull's edge, 4.4e-4 apart, inside the band
    where the strip and the hull's cylinder are tangent. The runner rounds the hull itself.

### ☐ A fillet has no mitred corner
Where fills along two edges meet at a sharp corner the Fillet rolls round it as a torus; the
part's fills meet in a mitre. NIST CTC-01, CTC-02 and CTC-05 carry the workaround for it (CTC-02's
foot is six slabs in common, each wall's fill drawn in its section).

- **Wanted:** a corner style on `FilletSpec`, as `ChamferCorners::Miter` is on a chamfer's: each
  edge's round run on past the corner and cut by its neighbour's, the rounds rolling balls'
  surfaces.
- **Done when:** the three cases build their fills with one Fillet and lose the workaround.

### ☐ A round as tight as a rim it turns is not built by the local fillet
A pocket's floor rim rounded at its corners' own radius: "a fillet welding to its neighbour down
to nothing", then "the fillet's trimming leaks into faces it doesn't touch"
(`CADRS_FILLET_DEBUG=1`); the blend tool builds it.

- **Wanted:** the local fillet's strip closed to a sphere's pole where its rail on the floor is
  one point.
- **Known:** the straight sides' strips are welded across the floor and narrowed towards the
  corner (their laws fall from 4 to 1.4), which is not the round asked for.

### ☐ Two probes of the parameterized cases are refused
- `chamfer/sector-rim-distance-angle` at an angle of 7.2e-5°: "the blend left edge 2 as it was"
  (the local chamfer: "the local fillet doesn't close: edge 0 used (0, 1) times").
- `offset/blind-bored-block-grown` with a bore 2e-5 across: "the boolean left an open shell".

### ☐ 17 cases are "built", not passed
15 swept cases, `offset/elliptic-cylinder-shrunk-past-its-curvature` and
`fillet/drafted-cross-inside-corners-run-into-its-rounds` (292043.602 mm³; the bench has no
answer for it yet, `settled = false`).

### ☐ The bench's tumbling benchy is a faceted stand-in
`swept/tumbling-benchy` (three turns and a glide): 335918.250 mm³ in 61769 faces on a grid of
3.2 mm, 12.3 s in the bench's runner (the sweep itself 4.1 s, 371 G instructions; 452 G before
its distances were asked within the bounds its lattice already has), a STEP of 68 MB the
bench's page cannot draw. `CADRS_SWEEP_DEBUG=1` says why each exact way declined.

- **Wanted:** the envelope's sheets as faces, trimmed where the solid covers them, as the
  tumbling torus and the hobbed gears have them. The tumbling benchy is to be a clean exact
  B-rep (decided 2026-12-09): the faceted solid does not count as done.
- **Known:** the bench's other stand-in, `swept/tapered-thread-turned-once-in-mesh` (two turns
  about skew axes: 136381 planes, a STEP of 157 MB the bench neither kept nor drew), is exact
  by the contact set's route below: 241 faces (239 B-spline, 2 planes) on 568 edges,
  4167.161 mm³ by the bench's measure of its STEP (4.5 MB, kept and drawn), 2.5 s in the
  bench's runner.
- **Needed:** `sweep_faces` knows a leading piece of a face only for a slide, a turn or a screw,
  where it stays leading; under a motion whose screw axis moves, a face's contact curve moves
  over it, so each face sweeps its envelope (the contact curves' locus, fitted) between the
  solids of its leading pieces, and the boat's 1385 faces' sheets have to be united where they
  pass through one another.
- **Known:** `sweep_faces::by_faces` takes a slide, a turn or a screw only. A ball glided along
  a cubic is meshed as well: `ball_along`'s pipe united with its end balls fails the check
  ("degenerate edge 5: p-curve strays 1.500e-6 from its point").
- **Known:** neither exact back end there is takes the benchy's motion even for a convex
  polyhedron (an icosahedron stretched to 60 × 30 × 48 mm, tumbled as the boat is: 134 chunks,
  2028 candidate faces). `sweep_moving::polyhedron` refuses with "no face covers" at five
  places: a contact line's sheet is the tangent developable of its plane's motion, and where
  its regression curve runs near a polygon's edge the faces are slivers (0.3 × 0.4 mm) that
  meet their neighbours at 1e-3 to 1e-2 rad, so the judged change from outside to inside lies
  2e-4 mm from any candidate's crossing and Newton from there runs off to the chunk's corner.
  Uniting the chunks' pieces by the boolean fails at the first ("a face that doesn't close").
- **Open:** the way to build it. Cutting candidate faces along traced crossings is what fails
  above; the other is to take the topology from the meshed sweep and the geometry from the
  body: each point of the swept boundary has what made it (a face's contact at an instant, an
  edge's point at an instant, a face of the body at the start or the end), the regions of one
  maker are the faces (its sheet fitted over the region), and the curves between two makers
  are the edges, each point of them refined on both makers. Begun: `sweep_envelope::Env::maker`
  names a boundary point's maker and moves the point onto its sheet (tested on a turned
  block), and `sweep_envelope::survey` gives every corner of the meshed sweep its maker
  (`CADRS_SWEEP_SURVEY=1` prints it before the sweep is meshed): a block of 10 × 6 × 4 turned
  about two skew axes, which `sweep_moving::polyhedron` refuses ("face 17's piece 0 is both"),
  has all 59772 corners made, in 50 regions (6 of the start's faces, 5 of the end's, 11
  contacts' sheets, 28 edges' sweeps), 19 of them strips narrower than the grid. The boat
  tumbled: 31117 of 31650 corners made (533 have no maker within a grid step of 3.2 mm, and
  the farthest a made one moved is 2.6 mm), 1979 regions (145, 169, 1351, 314), 1381 of them
  under four corners, in 66 s (2048 distances a corner: the lattice's bounds that the meshed
  sweep prunes instants by are not used here yet).
- **Needed**, in order (`sweep_envelope`):
  1. *Judging* (done): of the sheets passing a point, the nearest whose point no instant
     covers (`Env::buried`: the mesh's distance over the motion, and within the mesh's error
     the nearest face's own surface); a sheet one of the seeds is of is taken first, and sheets
     lying on one another in a fixed order. Two makers are of one sheet when the point midway
     between their parameters lies near midway between their points (`Env::one_sheet`: an edge
     sliding along itself changes its parameters fifty times faster than its point, and its
     normal by a third of a radian between neighbours).
  2. *Refining* (`Net::refine`, slow to end): a triangle's side whose ends lie on different
     sheets is halved, its middle (or a point nearer an end, where a ridge is sharper than a
     right angle) given its maker from the ends' own. The skew-turned block (59772 corners):
     at a quarter of the grid's step 93735 corners, 52 regions, 23 of them under four corners,
     43 sides left long after 14 rounds, 9 s; at 0.06 of it 292288 corners, 54 regions, 21
     small, 1469 left long, 30 s. Open: the sides left long are between two passes of one edge
     (edges 4 and 5); the small regions are corners of the first mesh on a curve between two
     regions that took a third sheet passing there (an edge's end on a vertex's path), to be
     given a neighbour's sheet where one passes; and the time
     (`CADRS_SWEEP_FINE=<part of the step> CADRS_SWEEP_SURVEY=1 CADRS_SWEEP_DEBUG=1` prints
     the pairs left long and the small regions by what surrounds them).
  3. *Curves.* The combinatorics are done (`Net::chains`): a triangle of three regions is a
     junction, the sides between two regions chain from junction to junction; the skew-turned
     block gives 48 regions, 138 chains and 92 junctions, vertices less edges plus faces 2.
     `Env::crossing` moves a side's middle onto both its sheets (each sheet's nearest point,
     then the point of both tangent planes, again until the two meet), and `Env::border`
     finds it where the curve is by construction (a contact running off its face's edge, the
     contact at an end, an edge at an end, a vertex's path): of the block's 27130 sides
     between regions at a quarter of the step, 27010 are found, 8 of them farther off than
     twice the side. Open: the 120 others (edge 5 and the start's face 5, 30; edges 2 and 9,
     25; edges 8 and 9, 22; edge 9 and the end's face 2, 19: `CADRS_SWEEP_DEBUG=1` lists them),
     each junction's point on its three sheets, and the points put in order as the edge's
     curve.
  4. *Sheets* (`Env::sheet`, done for the block). A start's or end's face keeps the body's
     surface, placed. An edge's sweep is Place(t) · e(s), fitted over the region's (s, t) box.
     A contact's sheet is fitted over (w, t), w the face's u or v (the one the contact curve
     runs along less steeply) and the other found where g = 0 then: over (u, v) with t found,
     a region's box holds points no instant touches. All of the block's regions of more than a
     corner fit to 1e-7 of the size (4 contacts' sheets, 22 edges' sweeps) in under 0.1 s.
     Open: a sheet whose box holds its regression curve or a contact curve turning back in w.
     `Net::absorb` gives a small region's corner a neighbouring region's sheet where one
     passes it on the boundary: the block at a quarter of the step is then 33 regions (5, 5, 7
     contacts' sheets, 16 edges' sweeps), 93 chains, 62 junctions, vertices less edges plus
     faces 2, with 3 contacts' regions of one corner left (face 4 between edge 10's sweep and
     the end's face 4; face 5 by the start's face 5), not looked at.
  5. *The body* (`sweep_envelope::swept_body`, `CADRS_SWEEP_ENVELOPE=1` tries it before the
     sweep is meshed and prints its check and tolerances). Junctions are vertices, chains
     edges (a cubic through their points, with a p-curve on each hand from the makers' own
     parameters), regions faces; shells assembled, tolerances fitted. Two blocks come out
     sound (tests `a_skew_turned_block_by_makers`, `a_block_turned_about_two_skew_axes_by_makers`):
     turned 1.2 rad about one skew axis, 17 faces, 841.126801 mm³ for the sweep by faces'
     841.126844 (5e-8 of it), 4.6 s; turned about two skew axes in turn (which both other
     sweeps refuse), 27 faces, nothing in its check, 849.928 mm³ (the meshed sweep: 849.400),
     8.2 s. What the second needed, all in `swept_body`:
     - A side is cut where its corners are on two passes (`Env::one_sheet`: the one found
       from the other's parameters), also within one region: an edge's sweep crosses itself
       along a curve that ends where the sweep pinches (`Env::pinch`: the edge runs along
       its own motion, a Whitney umbrella's point), so a chain may have one region on both
       hands and end at a triangle of one cut side. Makers are kept by hand of the chain,
       loops joined at the junction triangles' corners.
     - A junction not on its three sheets has the sides about it halved further; one that
       stays off (sheets that glance) is put at the point nearest all three.
     - A chain is its sheets' tangent join or their crossing, whichever its sides lie nearer,
       throughout; points past its end junction, lobes out of a vertex and back, and chains
       between two dangling ends are dropped; junctions within a tenth of a side are one
       vertex; a p-curve off its edge between two points gets a point more there.
     Open: the tolerances it leaves (edges' median 4e-7 mm, but five of 3e-3 to 8e-3 and a
     vertex of 6e-3: the glancing junction, vertices merged from near junctions, the
     stretches next to a pinch, where the double curve closes like a square root; 48
     stretches still off their edge by more than 2e-6 after three rounds); a contact's sheet
     crossing itself has no pinch (its curve ends at the sheet's regression curve), and
     such chains are dropped; a volume to compare with that is not a mesh's; then the boat.
  6. *The two bench cases* (`CADRS_SWEEP_FINE=1 CADRS_SWEEP_DEBUG=1 CADRS_SWEEP_ENVELOPE=1`
     prints each stage's time and the regions by kind and size; `CADRS_SWEEP_STOP=1` stops
     after the first round; `CADRS_SWEEP_PROBE=x,y,z,t` prints one point's faces and feet).
     Neither comes out yet, for two reasons each:
     - *Too coarse.* The boat at sides of a grid step: every corner has a maker, 837 regions
       (57 start, 65 end, 565 contacts, 150 edges' sweeps) of 124 faces and 71 edges, 323
       of the contacts' regions of ten corners or fewer; 906 of 1736 junctions are off their
       sheets and halving the sides about them doubles the regions (1734) and the junctions
       (4612) instead of settling. The thread: 197727 corners, 326 regions (29, 28, 66,
       203), 196 of 590 junctions off. Wanted: regions under the sides' length found from
       the body (which faces' contacts and edges' sweeps reach the boundary near a point)
       rather than by halving the mesh until they show.
     - *Too slow* for the bench's 60 s. The boat: makers 17 s, refining 34 s, the first
       round done by 59 s, the second by 187 s. The thread (187000 corners for a body of 39
       faces): makers 53 s, refining 80 s, the first round by 136 s, the second by 382 s
       (halving the sides within four steps of its 78 junctions off their sheets makes
       506000 corners), four rounds by 425 s. It turns in place, so a boundary point has
       the body near it at 650 of the 2048 instants and the cover test (`Env::buried`) is
       half of the time. Wanted: a starting mesh no finer than the body's features need
       (`meshed_triangles` takes the meshed sweep's grid), the cover test from the
       instants' intervals a neighbour already found, and the exact inside test
       (`Env::outside`) without a search of the face's outline each time.
     - *Junctions off their sheets.* The thread's first round has 189 without
       `Env::at_vertex` and 78 with it (three sheets that all hold one vertex's path meet
       where the path ends, a contact reaches the vertex or two edges' sweeps are tangent
       there; used where the three sheets don't cross in a point). Of the 78, 34 are three
       edges' sweeps with no common vertex: consecutive edges (2, 1, 9 through vertices 2
       and 1) whose middle one sweeps a strip narrower than the sides; where two of the
       three share a vertex and are one surface across its path, the junction is where that
       path goes through the third (`Env::path_through`), which places 8. Four rounds leave 59
       (23 of three edges, 8 of a start face and two edges, 6 of an end, a contact and a start, …),
       and the body then stops at "the sheet of Face { face: 10, … } won't fit": 9 of its
       118 fitted sheets fail (`CADRS_SWEEP_DEBUG=1` lists each), all contacts' and all but
       one over a box stretched past their makers by the curves' points (makers at
       t 0.49..0.73, box to 1.005; t to 0.9999, box to 1.19), so the off junctions come first.
       The three-edge ones sit 1e-3 from two of their sheets and 1e-4 from the third in every
       round: two sweeps a strip's width apart, a step the mesh's side (0.3) can't hold.
       Corners no longer take makers at instants outside the motion (`Env::in_motion`), but
       `Env::foot` still follows a sheet past the motion's ends: refusing such feet breaks
       the block turned about two axes ("p-curve off the edge by 6.2e-2"), whose curves'
       ends lean on them.
   - *From the body, not the mesh* (the person, 2026-12-10: no substeps, the exact
       mathematics; Adsul, Machchhar and Sohoni's solid sweeps, arXiv 1204.0908, 1305.7351,
       1404.0119 and 1405.7457 for sharp edges). The contact set's cells are regions of each
       entity's own parameters: an edge's of its (s, t), bounded by the curves where one of
       its faces' leads is zero, its ends and the motion's (`Env::edge_loops`,
       `sweep_contact.rs`; `CADRS_SWEEP_CONTACT=1` lists them: the thread's 124 on 52 of its
       85 edges in 0.8 s, where the mesh's rounds find 251 pieces of them by 138 s), their
       corners solved. A face's part is bounded by those curves of its edges
       (`Env::lead_arcs`), which meet in pairs at the body's vertices, and by its contact
       at the motion's start and end across the face (`Env::time_links`): every one of the
       thread's 264 curves' ends has its partner, and each face's close into two or three
       boundaries (`Env::face_cycles`). `Env::contact_body` makes the whole set a body
       (`CADRS_SWEEP_CONTACT=body`, with `CADRS_SWEEP_USE=1` the sweep's result): a face for
       each cell (the faces at the motion's ends that trail and lead too), joined along the
       curves they share, each refined until its cubic follows it; a face's contact is a
       sheet over its u or v and t, or, where it covers the face, over (u, v) with each
       point at its instant (`Env::sheet_by_time`). The thread's: 271 faces on 574 curves,
       every curve with its two faces, in 38 s, three p-curves 4e-6 to 5e-6 off their edges
       (the tolerance is 3.6e-6). It crosses itself: of its 271 faces the body covers 37
       whole and 72 in part. *The trimming*, two tries. By the
       kernel's imprint (`Env::trimmed`, `CADRS_SWEEP_CONTACT=trim`): each face cut by the
       others near it, 5 s a face and up to 450 s, 533 s in all, seven faces refused, the
       pieces not sewn. By its own crossings (`Env::cut_by_crossings`, `sweep_trim.rs`,
       `CADRS_SWEEP_CONTACT=cut`): where the cover changes across a face's grid the
       crossing with the other face there is traced on the two surfaces, the faces split
       along the traces (`split::split_face`) and the covered pieces dropped; a trace
       that leaves a face by an edge goes on into the face beyond it, and a start on a
       crossing already traced is passed over (one was traced 72 times): 125 crossings
       and 18 points of three faces in 11 s after the cover's 16 s (asked at every fourth
       node first), and 21 of 573 edges left with one face; the contact set before it
       takes 21 s, its sheets fitted side by side. Known of that: the cover test (`Env::buried`) reads a point as
       covered at its own instant of contact along stripes of an edge's sweep, so about
       that instant it is covered only deeper than the slack and twice the sheet's fit
       (`Env::buried_apart`, each cell's instant from `contact::Own`; the instants about
       it were passed over instead, four samples either way, and a body smaller than
       four samples' movement was past the point by then: the wall's glyph, 0.3 mm on a
       path of 150, read 157 of its edges open for 97) and
       a face's contact is asked on its own surface just before and after whether it
       folds there; most crossings left with one face have their cut on both faces, so
       one of the two faces dropped the piece beside it (the pieces are judged by the
       cover at a few points inside, more than half deciding); a chain of cuts across a
       face is dropped whole where one link is missing; two faces that touch along their
       shared curve give no point of three faces with a third (the solve is singular);
       a face crossing itself is not looked for; a face at the motion's start crossed by
       the sweep of one of its own edges (cells 245 and 58) gives crossings that end a
       hair apart on one edge, and `split_face` returns no piece of it. `CADRS_SWEEP_CELL=<n>` draws a
       face's cover and lists its seeds, `CADRS_SWEEP_NAMES=1` names the cells. A crossing leaves a narrow face by the edge the
       other surface meets nearest (it took the nearest edge, one it ran beside), and where
       its faces touch it is carried on a few steps by the way it came. A face's fold is
       the papers' θ (1305.7351, Theorem 39) as a second difference of the point's depth
       under its own face just before and after. Ten of the thread's sheets are covered in
       part and get no cut, most on faces that nearly slide in themselves (cell 215, face 0
       at the start: its cover reads in stripes).
       *The papers' own cases, first* (the person, 2026-12-10; `CADRS_SWEEP_ENVELOPE=first`
       takes this route before the others, scratch test `ball_sweep`): a ball of four faces
       (theirs has no seam) slid along an S gives a closed solid of 12 faces, volume
       1670.690617 for 1670.690951, and swung a quarter turn 1001.361720 for 1001.361732,
       each in 11 to 13 s. What they needed: a face's parameters taken in the face's own
       turn of a closed surface and from its own curve along an edge (a projection has no u
       at a pole); a contact that turns across its face fitted over (how far along the
       contact, t), a spline through the contact at 17 instants cut in equal lengths with
       each point brought down the lead's slope onto the contact (`Env::chord_of`, the
       papers' Appendix E; a chord between the contact's ends has no slope at them when
       the contact is half a circle); a pole's edge in a face at the motion's start or end.
       Sweeps that cover their own contact close too: the ball swung 5.9 rad so that its
       end overlaps its start, 886.125921 for 886.125893; the ball and a box along a helix
       whose turns overlap, 1929.888156 for 1929.888159 and 622.827281 for 622.827189.
       What they needed: two edges of the contact set that cross (a body's edge at the
       motion's start and at its end, with a symmetry) cut at one node; a crossing carried
       on into a face whose grid found it covered whole (a corner under the grid was not);
       the last step of a crossing halved down to where it leaves, since an edge that lies
       in the other surface gives the solve no point of its own (the thread's open edges
       fell from 63 to 32 by it); a crossing ended on an edge its two faces share, and at
       the vertex within a quarter step where the two surfaces touch (a face at the
       motion's start, its funnel and the sheet of an edge of it all touch at the corner
       where the face's contact curve meets that edge, and a crossing that runs into the
       corner has no place of its own there: 32 to 21). The fold test is taken against the
       whole body (against a face's surface carried on past its boundary it called the
       last 0.002 of ten funnels covered; seeds fell from 2046 to 1260 and the trim from
       26 s to 21 s). Crossings are now looked for between every face and
       every other whose box holds one of its grid's nodes, where the other's surface
       passes between two nodes, and an uncut cell is kept or dropped by points within it
       (Rossignac et al., CAD 39, 2007, steps 6 and 7), in place of a grid of cover tests
       and seeds where it changed, the ladder's volumes unchanged. The thread takes 3.9 s
       in all (38 s before), by: an edge's leads read from its own curve in each face, one
       foot a column of the (s, t) grid and one velocity a row (the edges' regions 2.3 s to
       0.9 s, the boat's 131 s to 5 s); a sheet's fit given up at the first point with no
       contact (three tries that fail took 50 core-seconds of the sheets' 19 s, now 1.7 s);
       a passing looked for only where a node is within three steps of the other face's
       own points (`Reach`, a grid of cells about them) and its foot within that face,
       each node's foot sought from its neighbour's, the starts brought onto their
       crossings side by side (2.4 s to 0.4 s, the boat's 182 s to 20 s); the pieces'
       points asked side by side (the trim 5.4 s to 1.0 s). The contact set's edges and
       p-curves are fitted without points crowding their ends (a point 3.5e-4 from a corner
       and 5.7e-6 off it made a hook that `split_face` read as a cut on the wrong side).
       *The thread closes*: 241 faces on 568 edges, each edge in two faces that run it
       opposite ways, 4167.160586 mm³ in 4.1 s, its STEP 4.5 MB (the route in use: 136,381
       facets, 157 MB, 4149.776, the union of its instants). By the case's own
       inequalities, counted on a grid (a point is in where its slack in them reaches
       zero over t, bounded by its rate): 4168.0 at 0.05 mm, 4163.1 to 4172.2 at 0.1 mm.
       What its last edges needed: a crossing of a face's contact with that face at the
       motion's end runs in beside the curve the two share and ends on it where the
       contact folds (`parting`: where the sheets' own normals turn against each other
       along the curve, or one stops bending away from the other; it had left its cell by
       the polygon four vertex tolerances short of the curve and was ended on the edge it
       came in by); a crossing that ends at a corner of its cell within the other cell
       goes on along an edge of the contact set from that corner that lies in the other
       cell, which is cut along the edge itself (an edge's sheet under a contact folded
       back over it 7e-3 mm wide, the next cell starting along the fold's far edge), the
       piece on that edge's own cell's side dropped as lying under it, and into the cells
       round the corner that cross the other cell there.
       *The route is the sweep's own* (`sweep_envelope::swept_exact`): `sweep_solid` takes
       it for a rigid body of up to 100 faces (`EXACT_FACES`: the boat's 1454 take minutes
       and don't close) once the closed-form routes decline, and keeps its solid only as
       far as `Env::is_sweep` passes it: nothing in `Body::check`, a volume from the body's
       up to that of the box the body's own box sweeps, and no face with more than half of
       five points just out of it covered by the body at some instant; else the sweep is
       meshed as before (`CADRS_SWEEP_MESHED=1` goes straight there). The thread by it: 241
       faces, 4167.161035 mm³ in 4.2 s, nothing in its check. The case's own inequalities
       counted on an octree (a cell in or out whole by its centre's slack and the slack's
       steepest slope, else cut in eight, the last cells decided by their centres):
       4167.345 at cells of 0.1 mm, 4167.197 at 0.05, 4167.167 at 0.025, 4167.162 at 0.0125.
       What the check's 20 p-curves off their edges (6e-5 to 1.8e-2 mm) needed: a crossing's
       points put closer until its cubic and its curves in both faces agree to a quarter of
       the vertex tolerance between every two (`refine`; a new point is the two surfaces'
       in the plane through the span's middle, `onto_in`, kept where it lies between its
       neighbours in space and in each face's parameters: the surfaces' nearest common
       point slides along the crossing out of the span, and a point on another fold of a
       funnel sent a face's curve 13 units off in its parameters, a volume of 1e26 that
       `Body::check` let by, hence the box's bound); a face's curve along an edge fitted
       through the feet of the edge's own curve (`contact::curve_on`: a cubic in (u, v) is
       no cubic in space, and the contact set's own curves were up to 8e-3 mm off near
       their ends on the hull); an edge's tolerance raised to its faces' curves' measured
       strays, up to the vertex tolerance (a sheet and a curve each within the fit of the
       contact are up to twice that apart).
       `Env::outside` by an edge: the faces' polygons (1e-3 mm) don't tell a foot within a
       face that near its boundary, and a point just past a sharp end's edge is over a
       third face, under it, and outside (the thread's tip cone, end plane and flank: a
       kept face read as 3e-2 mm deep in the body). Within 0.002 mm of the nearest edge
       (`RIM`), or nearer it than any face the point is over, the side is the wedge's of
       the edge's two faces' tangent planes (the greater height at a convex edge, the
       lesser at a concave one), and within reach of an end of the edge that of the
       nearest of the vertex's faces' sectors, its edges' rays and the vertex itself, by
       the angle-weighted normal (`Fan`, `about_vertex`).
       *The body is cut first* (`swept_body`): faces closed on themselves in two
       (`heal_split::split_closed`), faces and edges where a B-spline's second derivative
       breaks (`heal_split::split_curvature`, each piece's surface restricted to its
       stretch, so that it runs on past the piece as it is there), and B-spline curves and
       surfaces reparametrised to about a millimetre a unit (`heal_split::unit_speed`).
       Why: across a knot where only the tangent is continuous the lead's slope breaks, so
       the contact turns a corner there (the march stood still on the boat's hull, 18 s,
       and a sheet over the knot never fits, its miss halving a round); a glyph's outline
       runs a metre a unit, and the kernel's bands in (u, v) (a face's boundary, 1e-3)
       swallow a face 10 µm wide.
       *The boat by its parts* (the person, 2026-12-10: turn parts off, sweep a degree;
       `tools/sweep_ladder.sh` runs 16 parts through 1°, 5° and the whole tumble, a line
       a run with its sheets, refusals, open edges by why, volume and seconds by stage:
       a part written by the bench's runner with `BENCHY_STAGE=<part> BREP_BODY=<file>`,
       swept by the test `sweep_ladder::part`, `CADRS_UNTIL=0.002778` for 1° of the
       tumble, `0.013889` for 5°; 33 of its 48 rows pass, all but the stern's glyph and
       the wheelhouse at 1° and 5°). Solids that pass `Env::is_sweep` at both, each within
       0.5% of the meshed sweep and all but a hawse bridge above it (its mesh lies within
       the curved faces): the keel's glyph (12 faces in 0.2 s, 2.361544 mm³ at 1°; meshed
       2.360917 with 55,760 facets in 1.4 s), a wall's glyph, both hawse bridges and the
       bored one, the well's half, the stern limit (142225.080121 and 156058.137681;
       meshed 142185.640320 and 156025.193540), the hull (39748.720401 and 43195.373666;
       39649.443676 and 43088.497038) and the sharp one, the opened hull, the rail's band (178 faces, 2.0 s, 3223.175194 at 1°; 3209.634527) and
       the raw rail, the opened sharp hull at 5° (26525.106433) and the bow support
       (9046.156075 and 10854.337566). The last two closed once a crossing that finds
       no point of both cells a step on, within a step of an edge of one, ends on that
       edge: the cells touch along it, or the cell's sheet folds there (face 36's
       contact of the opened sharp hull has its two directions parallel to 2e-8 at
       (16.072, 0.021) of its parameters, and lies twice over itself beside that).
       Edges left with one face, at 1° and at 5°: the stern's glyph 12 and 16, the
       wheelhouse 21 and 58 (an edge's end 6e-6 from its vertex); none takes over 3 s. (The opened hull's side, fitted smooth round its chine with knots 2e-4 mm
       apart, has a contact that bends there within a thousandth of the sheet's width: a
       fit goes on past twelve rounds while every three more halve its worst miss, 16
       here, 1.3 s for the 8 s it took to fail.) Through the whole tumble the keel's glyph
       (4 faces) closes: 26 faces on 58 edges, 562.490298 mm³, 0.2 s (10.577366 at 10°,
       116.130240 at 90°, 279.568188 at half the tumble); of 3000 points each way, one of
       the body at an instant read outside it and three within it are in the body at no
       instant, not traced. Both hawse bridges close too: 321 faces, 1961.713071 mm³,
       5.8 s, and 348 faces, 2048.875009 mm³, 6.9 s. What they needed: a crossing
       that ends on an edge the two cells share takes its end in the other cell from
       that cell's own curve along the edge (the nearest point of a sheet laid nearly
       flat on itself was another, 0.03 mm along, and two cuts that should have met
       at the edge's vertex left a piece open); a crossing's points are filled in
       from half a span's step along it as well as from between its ends'
       parameters (at the tip of a contact 0.15 mm wide whose end runs at a degree to
       its sides, two points 0.015 mm apart are 0.15 apart in u, and the curve through
       them was 2.4e-3 off the sheet); and a curve's own in a sheet is refined past a
       foot the sheet is a hair off (a lead curve 6.2e-7 off its sheet for a fit of
       6.16e-7 left the span beside it 1.4e-3 out). The stern limit (8 faces) closes,
       81 faces in 0.7 s, but is not the sweep (below: a lens of it is outside). The band (the hull's upper strake) closes:
       408 faces on 1018 edges, 182835.479099 mm³, 7.7 s. What it needed: where no
       edge near a crossing's way out meets the other sheet by the solve, the
       crossing ends at a corner of both cells within a quarter step (the two sheets
       touch at such a corner, and its crossing had stopped 1.4 mm short of it); a
       crossing that leaves both cells at one step leaves by the one it leaves at a
       corner of both (an edge from that corner met the other sheet 0.12 mm along);
       a step is not taken onto a stretch the crossing's direction turns back by
       more than 60° on (beside a pinch of an edge's sweep, where the edge slides
       along itself, the steps went to and fro between two stretches 0.01 mm
       apart); a point of three faces is taken within its two chords of where they
       cross (the solve had run 4 mm out of the cell from such a pinch, and both
       crossings were cut there); and a crossing's points are filled in between two
       whose parameters in a sheared sheet lie twice their span aside, if the point
       is all but on their chord (a curve through an unfilled span of 0.28 mm was
       0.41 mm off its sheet). The others don't:
       the bridges' bore 68 of 413, 33 of them at refused sheets; a
       wall's glyph 82 of 513, 2.7 s (30 s
       while its crossings, a hundred times the glyph long, were stepped at one length
       and ended at their 4000th point: a step now grows by half, to 64 of the first
       or an eighth of the smaller cell, while the crossing turns under 0.02 a step and
       halves over 0.08; 124 crossings from 22710 seeds); the wheelhouse 626 of 1697
       with 175 refusals when
       last measured, before the folds below were told apart. Why an edge has one kept
       piece is counted in the debug output (`edges with one kept piece, by why`): of
       the wall's glyph's, 41 are a cell's edge whose other cell was left out as within
       the sweep (the piece beside such a cell should be dropped too: a crossing is
       missing from it), 40 have the piece across them dropped. A crossing is not
       started beside an edge its two cells share and touch along, nearer it than the
       sheets' fit can tell (the way from the edge times the sine between the sheets
       there under half the vertex tolerance: two sheets that part as the square of
       that way cross, by the fit's error alone, where that product is twice the
       error; the band has such a crossing 0.024 mm beside 1.4 mm of the edge where a
       face's contact meets the face at the motion's end). The stern limit's
       crossings that ended within a face (16) all end at a fold of a face's contact
       (the papers' theta = 0: the crossing turns a cusp in space where it runs on in
       the sheet's parameters): halved steps now bring such an end within the vertex
       tolerance of the turn and a job of its own carries the crossing on from as far
       beyond the fold, in the sheet's parameters along the direction they lose there.
       A crossing that leaves a cell beside a corner the other cell has too ends at
       that corner (both surfaces hold it), in the other cell's own parameters of it:
       beside a fold the nearest point of the sheet is on its other layer, and a cut
       whose end is there joins nothing (10 of the stern limit's open edges). A
       crossing through a strip of a cell narrower than its grid passes between no two
       nodes: passings are looked for along a cell's boundary too, between points as
       far apart as the nodes, each halved six times onto the passing before it is a
       start (8 more of them; a start from the span's middle was brought to no
       crossing). What closed its last 12: two crossings of a cell
       that cross a quarter step from one's end were both run through that end's
       node, as far as 0.05 mm from the point of the three faces, with the cut
       crossing's parameters of the point and not of the node (its curve in the cell
       5e-2 off its edge there); they share the end only where it is on all three
       faces, with its own parameters in each. A sheet that
       crosses itself is not looked for: cut along its folds into cells of their own
       (those under the fold left out, being within the sweep) it would cross as two
       cells do. `CADRS_SWEEP_CELL=<n>` draws that cell's cover and pieces over its
       parameters (`CADRS_SWEEP_MAP=<u0>,<u1>,<v0>,<v1>` a window of them,
       `CADRS_SWEEP_AT=<u>,<v>` the cells by a point, how far out of the body the point
       is at the samples about its instant and an edge's two leads there),
       `CADRS_SWEEP_OPEN=1` lists the open edges' pieces with their votes and the cells
       on the shell's edge, `CADRS_SWEEP_EDGES=<cell>,…` those cells' edges with their
       vertices and cells.
       What the parts needed in the trim: a crossing carried into the face beyond an edge
       is not followed back out by that edge (the funnel's surface carried on past its
       boundary crosses the other face too, beside the true crossing: a cut of 0.46 mm the
       face never had); a crossing's points are put closer where it or its curve in either
       face bends between them (an edge's sheet whose edge runs along the motion has
       three points 0.05 and 0.44 mm apart in space that are 0.57 and 0.06 apart in its
       parameters); `split_face` goes on from the boundary by a cut wherever one leaves (a
       sliver's tip leaves a corner 0.01 rad from the boundary and read as outside it); a
       piece narrower than 32 vertex tolerances, or with a quarter to three quarters of
       its points covered, is kept or dropped with the pieces beside it across the contact
       set's own edges (a sliver 6.4e-3 mm wide lies within the cover's error of the body
       that made its crossing).
       *Sheets exact, fitted last* (2026-12-11; 1305.7351 App. E): under a rigid motion in
       steps a cell's surface through the trim is `Surface::Swept` (`sweep_sheet`): an
       edge's sweep `R(t)·e(s) + d(t)` in closed form; a face's contact over (u or v, t) by
       Newton onto the lead from a chart of 24 by 24 seeds with their slopes, its rates by
       the implicit function. The fit at full tolerance stays as the check that there is a
       sheet and as the projection's first guess (`Swept::foot`: the fit's foot, then six
       Gauss–Newton steps by first rates, a step that ends farther off halved); each kept
       face is fitted over its own extent once the trim is done (`splined`).
       `CADRS_SWEEP_FITTED=1` trims on the fits as before. The ladder: the same 33 of 48
       rows, every closing volume within 5.6e-9 of the fitted route's, 134 s for 120; the
       thread 241 faces, 4167.160985 (4167.161037 fitted), 241.7 G instructions for 237.1;
       the wheelhouse through the whole tumble 2127 G for 1817 (5091 before the chart kept
       slopes and the projection began from the fit). What it needed: the motion's place
       and rates kept by instant, a thread's last few (`sweep_tube::jet_kept`), and its
       3 by 3 products written out; a crossing sent to a cell's corner only where that
       corner is on the crossing's own layer of the sheet (`corner_on` in `leave`: a
       contact a few 1e-4 wide whose rulings slide along themselves passes its corner
       again on another layer, and the second hawse bridge lost 9 edges to it); a foot
       that keeps the nearest point it had (by a fold the step ran to the sheet's rim, a
       cut curve through that foot left its face, and the thread's volume came out 874);
       an edge's cell of no extent left out (the L block at 1° panicked in its fit).
       Open: the fits before the trim cost what they did (to be loosened to what a first
       guess needs); `Over::Face` and `Over::Chord` cells and other motions are fitted
       sheets still. `Env::exposure` is the papers' θ in closed form already.
       *Simple shapes first* (the person, 2026-12-11: prove the sweep on shapes whose
       answer can be checked before the boat): `tools/sweep_ladder.sh -s` sweeps a box, a
       cylinder, an L block, a torus, a washer, an open cup and a box with every edge
       rounded (`sweep_shapes::shape`) through the same tumble, and `-w <n>` checks a
       solid at n points of its box and n of the body's against where the body goes
       (`sweep_ladder::witnessed`: a point is in the sweep when the body holds it at some
       instant, walked a tenth of a millimetre of the point's way at a time; the meshed
       box fails it at 147 of 10000 points, the exact one at none). Two more stand
       between them and the boat: `side`, the boat's outline seen from the side
       (`sweep_flat::boat`: 20 sides, three arcs, a window and a porthole) as a plate
       10 mm thick, and `side_sharp`, its outer loop with corners for its arcs; neither
       has a sheet refused, and a run takes 0.3 to 2.3 s, so what they leave open is
       pieces kept or dropped. 22 of 27 rows close with no point wrong of 8000 each. Not
       closing: the torus through the whole tumble (6 contacts won't fit, 26 edges
       open), the cup at 1° (6 open: "the other cell's piece without it" 4, "the piece
       across it dropped" 2) and the rounded box at all three (4 to 6 contacts "have
       curves that don't close").
       *A crossing turns where it comes in across a crease* (`side` at 1°, 3 edges open
       round one sliver 6e-4 mm wide): the end position's big face and its window's wall
       meet square, and the crossing they make with the start's window sill turns a right
       angle at their edge. The way on was taken by the way it came (their dot product
       there is nothing, so by chance); it ran out of the wall's cell, the allowance
       beside the edge a crossing comes in by passed the 1.9e-3 mm to the sill's own edge
       for a crossing, and the triangle it cut from the sill was dropped as behind the
       wall. The way on is now the one into the cell entered (`onward`): 86 faces,
       13324.626372 mm³, no point wrong of 8000; no other row of either ladder changes.
       *A crossing traced out of its cell and back* (`side` at 5°, 5 edges open round the
       porthole): the porthole's wall at the start and at the end are equal cylinders a
       little askew. The start's wall crosses the sheet beside the end's wall in two
       curves that reach the edge between that sheet and the end's wall 0.16 mm apart,
       and between those two points the walls' own crossing runs along the edge, 0.0004
       of a parameter outside the end wall's cell. It was traced through both points as
       one curve, so the way on from the second counted as traced already, the start
       wall's cut there ended loose and was pruned, and its bare strip was dropped as
       behind. A crossing that ends on a cell's edge now cuts the crossing of the cell
       beyond with the same face where that one is traced through the point (itself
       within the vertex tolerance of it, not a branch 0.12 mm beside as on the sharp
       plate; not at its own end; not where it was traced on from the point as well, an
       edge of one cell lying in the other on the stern's glyph), and its stretch
       between two such points along their edge is no crossing: 85 faces,
       16734.261067 mm³, no point wrong of 8000; no other row of either ladder changes,
       the thread 241 faces and 4167.160985 as before.
       *A crossing ends where its two sheets touch* (`side_sharp` through the whole
       tumble, 8 edges open): two edges' sweeps both hold the path of the vertex the
       edges share, and touch where one of them ends on it, a corner of both cells. A
       crossing headed for that corner took a step of 1.016 mm past it, came down on the
       path 2.7 mm along, and was sent back to its own start as the nearest edge the
       other sheet meets; its cut of 7.565 mm ended loose. A crossing now ends at a
       corner of both cells where their sheets touch (no way along their crossing there)
       that lies straight ahead within a step and a half, and its steps towards one
       farther ahead stop a step short, then go by halves: 154 faces, 223082.360510 mm³,
       no point wrong of 8000. Not at any corner the cells share: the band's crossing
       left a rim 6° off its line to a corner 0.34 mm along that rim, and the cell was
       dropped as behind it (9, 6 and 6 edges open on the second hawse bridge, the band
       and the raw rail). Of the rows that do not close the open sharp hull went 33 to
       29 and the roof 13, 33, 403 to 14, 25, 373; every closing volume is as it was, the
       thread 241 faces and 4167.160982.
       *The whole boat again* (2026-12-11, no limit on its time). The boat as built on
       9 December (1454 faces) panicked in the trim (`Reach::new`: four cells' grids hold
       points that are no number, 154 to 481 of 4150 each; such a cell is now taken for
       near everywhere) and then ran through in 709 s: 15595 sheets, 10 refused, 7667
       left out; of 10676 cells 4461 not covered whole by 130 s; the passings by 582 s
       (3.32 M candidates: 2.29 M past the other face, 520 k not brought together, 201 k
       far); 17314 crossings traced, 23714 pieces, 3564 kept on 10525 edges, 2606 open
       ("a cell's edge, the piece across it dropped" 1048, "a crossing, the piece across
       it dropped" 1012, a refusal 418, "the other cell's piece without it" 112, "a
       crossing no other piece has" 10, "the other cell not trimmed" 5), and the fit of
       the kept faces refused ("face 127's sheet has no B-spline").
       `CADRS_SWEEP_KEPT=<file>` writes the kept faces as an open shell (STEP), less
       those a reader refuses for size (2 of 3560, an edge fitted through such a point).
       Today's boat (1388 faces) was refused at once, "the body's mesh doesn't close":
       a curvature break's line wove along an edge of face 71 (tolerance 2.7e-4 mm),
       met it twice 1.7e-5 mm apart at [10.12868, 15.32038, 19.33937] and cut it at
       both, an edge shorter than the mesh's weld step of 8.3e-5. A stretch of a line
       that lies along the face's boundary within an edge's own tolerance (at a
       quarter, a half and three quarters of it) is now no cut and splits no edge
       (`heal_split::split_in`: stretches are decided before edges are split): the
       conditioned boat has 2383 faces on 6658 edges for 2385 on 6663, its mesh closes,
       and through 1° it runs to the final fit (2615 sheets, 4013 cells, 3064 kept on
       8569 edges, 917 open; refused, "face 1054's sheet has no B-spline"; 163 s on a
       loaded machine, the cover 76 s of it). Every ladder volume, the kernel's tests
       (949) and its gate (1313 pass, 23 known, no regression) are as they were.
       *The sweep by a band of grid cells* (the person, 2026-12-11: Sellán, Aigerman
       and Jacobson's spacetime continuation as a second answer to check and steer the
       exact sweep by). `NativeKernel::sweep_band(body, motion, cell)`
       (`native/sweep_band.rs`) grows the cells the boundary passes through from seed
       contacts, across every cell edge with an end on either side, and gives each grid
       corner the body's least signed distance over the motion with its instant
       (`SweptBand`: the boundary's triangles, closed; their volume; `value(x)`). A
       corner's instant is sought from its neighbour's, as theirs; its least is then
       made the whole motion's by a walk over the motion's 2048 samples that passes over
       those the point's speed keeps above it, where theirs mends a wrong dip when a
       better one reaches it. Measured: a block turned a quarter, within 2% of its
       2570.796 mm³ at 1 mm and 1% at 0.5 mm; `side_sharp` through the whole tumble at 1 mm
       221784.364 for the exact 223082.361, 1.35 s for 1.53; today's whole boat, which
       the exact route refuses, 333905.474 mm³ at 2 mm (17007 cells, 16.3 M distances,
       9.0 s) and 335813.716 at 1 mm (69074 cells, 159796 corners, 59.2 M distances,
       30.7 s; the meshed sweep's 335918.250 is 0.03% over), with four voids inside it
       (361.7, 178.4, 12.4 and 0.3 mm³ at 2 mm). 18 to 27% of the boat's corners have
       their least at another dip than their neighbour's instant leads to.
       `CADRS_BAND=<mm>` sweeps so in the ladder's tests (`CADRS_BAND_OUT=<file>`: STL;
       `CADRS_BAND_ONLY=1`). `CADRS_SWEEP_BAND=<mm>` holds the exact route's kept faces
       against it (`SweptBand::against`): the points of them off the boundary, and the
       cells no kept face lies in or beside, grouped into holes, each with the cells of
       the contact set that pass through its middle. `side` through the whole tumble at
       0.5 mm, 73 edges open: none of 3067986 points off; 16197 of 226091 cells bare,
       about 2847 of 39735 mm², in two holes, through cells 37 and 80, both pieces
       dropped as behind a crossing with none of their points covered (5.26 and 4.78 mm
       wide); their cause is the next paragraph's, and with it no cell is bare. Over
       both ladders such a piece wider than 0.05 mm is only in rows that do not close
       (the open sharp hull 3.81 mm, the stern's glyph 0.31, the bow support 0.112); in
       rows that close the widest is 0.0425. Open: those three rows read the same way;
       the band's distances asked under a bound (6 µs each, whole); the band told to
       the trim (see the passings below).
       *A hole in a contact that passes its face twice* (`side` through the whole
       tumble, 73 edges open). The plate's big faces' contact, a line, passes over the
       window twice: from the start, where the window's edges join the outline's in one
       boundary, and again from t 0.377 to 0.777, a boundary of its own. That one was
       not taken for a hole: a boundary is a hole in another where its points lie
       within the other's in the face's own (u, v) at the instants the other's contact
       reaches there, and over the window the other's outline lies twice (within, by
       odd and even, said no) and the instant found is the first pass's. So the window
       was a cell of its own, the face's cell lay over it as well, and each cell they
       cross was cut twice along one curve (20 cuts of the edge sweep's 39), its
       piece on both sides of that curve dropped as behind it. A boundary is now a hole
       also where it lies within the other over the face's u or v and t
       (`Env::within_over`: an outline that does not lap over itself there, and the
       contact followed at the point's instant from the outline's nearest point of that
       instant comes to the point): 4 holes for 2, 188 cells for 189, 195 faces on 530
       edges, 231687.982785 mm³, no point wrong of 8000 and no cell of the 0.5 mm band
       bare (the band's volume 230904.590, 0.34% under). No other row of either ladder
       changes but the bored bridge's sheets through the whole tumble, 210 for 211, its
       71 open edges as they were; the thread 241 faces and 4167.160982.
       *The flat sweep first* (the person, 2026-12-11: the boat seen from the side, tumbled
       in its plane, before the solid). `sweep_profile` (`native/sweep_flat.rs`) sweeps a
       profile of lines, arcs and circles by `PlanarStep`s with no sampling of the motion:
       every candidate in closed form (a corner's path while one side leads and one
       trails, a side's envelope while it is exposed, the outline at the two ends), the
       instants they begin and end by a bound on how fast a lead or an exposure changes,
       cut where they cross or end on one another, and at each point they meet sorted
       round it: a piece whose outer side faces another's inner side is in the sweep, two
       facing one another's outer sides are kept or dropped together, and one point's
       test (the point's way through the profile's frame, walked by its distance from
       the outline) settles each set so joined. This is the scheme the solid's trim is to
       XX
       (20 sides, a window, a porthole) through a whole turn in 35 ms, 42 curves, none
       wrong of 4084 points; an L, a ring slid past its own hole, a disc, and the
       bench's three planar cases (`tests/sweep_flat.rs`: the planet carrier's bar
       155.336677239 mm³ for 155.3366775343, the rack's tooth space 9042.502788620 for
       9042.502788955, the plus's wheel 17485.524450344 for 17485.5244499). A prism moved
       in its planes takes it (`sweep_planar`, which falls back to its sampled route). It
       does not show the solid's other two causes: there a sheet can be missing, and a
       crossing is a curve to trace, not a point.
       *An edge's sweep touches itself* where the edge runs along its own motion (a
       pinch: both its faces' leads are zero there). The parts of its contact on either
       side have their leads' signs the other way round and are cells of their own that
       meet at that one point (`edge_loops` joined them through a grid square into one
       cell with one sense: the keel's glyph read a volume of 0 with 4 edges running the
       same way in both faces); their crossing starts at the pinch and may be shorter
       than the grid, so it is started beside the vertex the two cells share, the way the
       sheet stands still there, and ends on it. A face's contact fitted over one of its
       parameters and t takes the other from its neighbours inward over the box, not
       from the nearest known point (a cylinder's lead has another zero half a turn on,
       and Newton from 1.17 rad off lands on it: misses of 1.3 to 2.7 mm that no fit
       closes). `Env::exposure` is the second derivative in t of how far out of the body
       a contact's point lies (negative: the instants beside it cover it; zero on a
       fold): nothing uses it yet but `CADRS_SWEEP_BODY_FACE=<n>`, which maps a face's
       lead and exposure (`CADRS_SWEEP_BODY_EDGE=<n>` maps an edge's two leads). Open:
       cells cut along their folds before the trim, the covered side left out.
       *A face's contact folds* (the papers' theta = 0) wherever the edge of regression
       of its positions' envelope runs within the face: the stern limit's 67 mm plane
       does at 5°. Beyond the fold the sheet's own normal points into the sweep, so one
       sense for the cell is wrong on one side: the trim asks the body's face for the way
       a cell faces at a point (`facing`), turns a kept piece over that lies beyond a
       fold (10 pieces on the thread, one on the stern limit, whose edges ran the same way
       in two faces and whose volume read 0 though every edge had two faces), and drops a
       piece that lies behind the body that made the other face at a crossing (the hull's
       slivers at 1°, covered a tenth of a micron deep). At the motion's end the fold
       meets the face's last position at the point where that position's own contact
       stops being touched and starts being entered; a crossing of the two runs into it
       along the contact, a third of the way out for each step back in time. A fold is
       still within its cell: crossings are traced across it.
       In the contact set: a strip of an edge's (s, t) narrower
       than the grid is found where both leads change sign between two nodes alike
       (`edge_loops`; the wheelhouse's patches meet at 1.6e-5 rad, their two leads change
       sign 7e-3 mm apart, and the strip between was missed, which left 12 faces'
       contacts open: 32 refusals at 1°).
       The whole boat (1454 faces cut into 2448) ran through in 93 s at
       1° before those changes: 2967 faces on 9272 edges, 2637 with one face, 255 refusals
       (171 faces at the motion's ends whose boundary doesn't close, 84 contacts whose
       curves don't close), one edge with a knot that is no number. By stage: the
       edges' regions 5 s, the contacts at the ends 3 s, the sheets 10 s (9 s of it one fit
       that fails), the passings 20 s, the pieces' points 47 s (a point's cover is scanned
       at all 2048 samples when the whole motion moves the body a millimetre: the cost of
       so short a motion, not of the boat). The whole motion (the boat as the bench
       builds it now: 1388 faces cut into 2384) asks for 15489 sheets (10802 of edges,
       4687 of faces; 58 refusals before fitting): the edges' regions take 13 s and the
       sheets 28 s, of which 362 fits that fail take 125 core-seconds (one 17 s) and 12
       of whole faces that fit 24; 7637 of them are left out for being within the sweep
       wherever they are (5243 sweeps of hollow edges, 2147 of the body's 4362 sharp
       ones, before they are fitted; 2394 contacts that the instants beside them cover
       at every point of their boundary and of a grid of 12 by 12 within, once fitted),
       which leaves 10470 cells (18103 with them) on 44256 shared curves, 182 refusals.
       The trim drops 3049 more that the body holds, at each of their points and at one
       sample of the motion or another, deeper than those points are apart (9.5 s).
       Asked of every cell near it, each node of a cell's grid is within the reach of
       300 others and a foot is looked for on every one (0.54 billion for the boat,
       1250 of the 7421 cells in 140 s, three quarters of it the sheets' points and
       derivatives); a node held that deep is rare, the hull being a shell 2 mm thick,
       and leaving such nodes out of the grids saved nothing. So above 2000 cells
       (`BY_PAIRS`) only the cells with a node of their grid that no instant covers
       are trimmed, 2926 of them: the boat goes through in 327 s (the contact set 46,
       the cover 81, the passings 157, 7254 crossings traced from 881,227 seeds in 2,
       10988 pieces cut in 4, sewn in 19) and is no solid: 2714 faces on 8977 edges,
       3184 of them with one face, and 208 problems in its faces, the first a curve
       1.6e-4 off its edge in face 261 (990 before two crossings that cross beside
       one's end stopped sharing that end: 782 cuts were over ten tolerances off
       their edges at an end, 12 are, and 68 more edges are open, at the small pieces
       between such a point and the end). Of
       the edges with one kept piece, 763 are a cell's edge with no other cell (a
       sheet refused or left out), 600 a cell's edge whose other cell that choice left
       untrimmed, 853 a cell's edge and 950 a crossing with the piece across dropped,
       18 others. 72 of them run within the vertex tolerance of another and 185
       within ten of it (the boat now: 2736 faces on 8753 edges, 3011 with one face,
       513, 601, 964 and 909 by why, in 320 s: the sheets 33, the cover 75, the
       passings 160; of the wheelhouse's passings, 96 of 108 s of cores go to its
       nodes' feet on the faces near them, 6.8 million projections, of which 3.9
       million are within a step of the face; a projection's last Newton step,
       too short to come measurably closer, was halved 32 times before it was
       given up, and is now taken: 274 million distances to 136 million for the
       part, its passings 99 s of cores to 75) (the debug output says so): a sew within a tolerance closes
       none of the rest. Trimming the untrimmed cells that are bare at a point of an
       edge they share with a trimmed one (589 of them) leaves 30 edges of that kind
       and 3174 open, the pieces beside those edges being dropped, for 220 s more.
       643 of the crossings with one face have both their pieces in one cell: the cut
       is pruned from the other cell, where an end of it joins nothing (1962 cuts end
       so: 1062 where the crossing leaves a cell by an edge no other cell has, 432 by
       one whose other cell is untrimmed, 248 within both cells). On the bridge such
       a crossing, 8.3 mm of two neighbouring edges' sweeps, left one cell 0.013 mm
       short of the corner the two share, along a boundary whose other cell was left
       out: a crossing headed for a corner both cells have ends there from as far as
       a step (the bridge 8 open edges to 4, the wall's glyph 97 to 88, the boat 3131
       to 3117). A refused solid's problems are all listed in the debug output.
       The parts through the whole tumble, edges with one face of all (2026-12-11):
       the keel's glyph, both bridges and the band close; the stern limit closes
       and is refused, rightly: a face's point just out of it is held by the body
       deeper than the mesh's error (`is_sweep` now looks at 16 points of each face
       for one, not only for most of 5 covered: before, a lens of 46 mm³ between
       its cells 12 and 50, which the body holds through a tenth of the motion,
       passed, its faces covered over 3 % of their area). Cells 12 and 50 touch
       along 12's edge 57, within 1e-6 mm, and cross inside it in a strip 1.45 mm
       wide that the grid's 3 mm steps over; where another cell runs along a cell's
       rim the trim now also looks on rings a quarter and a sixteenth of a step
       inside it, which finds that crossing. What is left there: the point
       (128.31, 35.18, 55.83) on cell 50, held through 0.578 to 0.785, in a band of
       the cell that faces the body's way between two bands turned over (an
       unturned layer under its own folds, 5 of the piece's 12 points covered): no
       crossing with another cell cuts it off, and the cell crosses itself nowhere
       on its grid (no node turned over lies inside the unturned layer, and no
       grid edge passes through a triangle of the cell apart from it): its turned
       band lies 0.5 mm over its unturned one without crossing it. The rail
       closes (414 faces, 7.8 s): a seed brought onto a crossing outside its cell
       left a trace of one point at the cell's edge, which passed for the crossing
       traced in from the neighbour, so the neighbour's stretch was never traced;
       open edges: the bow support 14 of
       780, the well's half 21 of 396, open_sharp 37 of 379, hull_sharp 40 of 234,
       the bore 66 of 415, the hull 70 of 282, the wall's glyph 76 of 516, the
       opened hull 73 of 400, the stern's glyph 117 of 1869, the wheelhouse 415 of
       2392; sheets refused: the bore, the well's half and open_sharp 3 each,
       hull_sharp 6, the hull and the opened hull 10 each, the wheelhouse 13, the
       others none (none of their contacts left open since a vertex's end is joined to the
       nearest at that vertex within 1e-4 in time, two edges' curves finding its
       instant 1.3e-6 apart, and a contact at the motion's start or end shorter
       than a step, 0.0007 mm by a corner, joins the nearest end within one). These counts move with changes of a feet's place under a millionth of
       a millimetre (a projection's last Newton step taken rather than halved:
       the wheelhouse 438 to 464, the wall's glyph 82 to 76).
       The bow support's: the body's faces are cut at their curvature breaks into
       24 strips (faces 16 to 39), and cell 40's crossing with their contacts runs
       through cells 0.001 mm wide whose edges it meets out of order (713, 711 and
       709 at x 130.1409, 130.1421 and 130.1404): the strips' cells overlap there.
       A trace that enters such a cell from just outside it finds the edge it came
       in by as near as the far one and leaves by it, one point, which then counts
       as traced; leaving by the other edge (and back by the one it came in by)
       traces each cell through, but the cuts then close loops of 0.002 mm in cell
       40 and the count stays 14.
       The wall's glyph's open edges: 30 cuts end loose (pruned), every one of them
       on another cell's edge, most of those edges with one cell only: the crossing
       goes on into a sheet left out as within the sweep, and the cut has no end.
       With those sheets traced as cuts of the others (their own pieces dropped)
       the wall's glyph has 65 open edges and the bore 61, but the bow support 46
       and the stern's glyph 128: a cell crossing such a sheet has its pieces
       either side covered at 11 of 11 and at 0 of 11, so the left-out sheet bounds
       the cover there as a face of the sweep would. Of the boat's 2994 open edges
       (302 s): 397 beside a refused sheet, 596 beside a cell left untrimmed, 997
       a cell's edge and 954 a crossing with the piece across dropped. Seeding a
       second trim where the cover changes between a kept piece's edge and the
       dropped piece across it finds crossings already traced (40 asks in the
       wall's glyph, 17 covered at the edge itself). Above `BY_PAIRS` a cell is
       also trimmed where a point of its rim is bare, not only a node of its grid:
       the boat 2999 open edges to 2595 (3425 faces on 9998 edges, 22360 pieces
       for 11720, 252 problems for 211), the run 280 s to 510 s on a loaded machine.
       A crossing stepped out of a cell it was never in, with no way out found, is
       dropped (from a start 0.4 mm outside a cell one was stepped on 3 mm beside it
       as if it had come to a fold; dropping every crossing that steps out with no
       way out found loses the ones that do come to a fold: hull_sharp 48 to 59).
       A chart over (how far along the contact, t) now takes a cell whose sides
       meet at its first or last instant (a tip: the row there is the sheet's pole,
       and a curve of one point closes the cell's ring across it), places a side's
       point from that side's edge of the chart in damped steps, and brings the seed
       onto the contact past the surface's range (a side on the surface's edge was
       reached by steps beyond it). Why a contact still has no such chart, of the
       sheets that won't fit (`CADRS_SWEEP_CHORD=1`): a side of its boundary turns
       back in t (the well's half's face 12 has a notch in its edge 41, which the
       contact touches at t 0.0697 and crosses twice until 0.0794: one stretch of
       contact there becomes two, and the cell cut along the contact at 0.0697 is
       three cells whose sides each go on in t; letting a side turn back by up to
       0.002 changed nothing, its points then finding no place), or a point near a
       tip where the contact leaves the face along an edge, where the instant goes
       as the square of the distance from the tip and the chart's rows near it are
       shorter than the contact there (hull_sharp's face 7: a point 2.3e-6 before
       the tip and 0.009 mm from the row's end). At a tip where the sides part as
       the root of the time the chart's second parameter is the instant through a
       square (`warped`, flat at the tip; the trim reads the instant through it,
       `Own::Chord`): one more of the well's half's sheets fits. Cutting a cell in
       three along the contact at the instant it touches an edge (a lead arc's
       turn in t: from the touching point both ways across the face to where the
       contact runs off, the lead arcs cut there for every cell that uses them)
       took the well's half from 21 open edges to 11, but cutting the lead arcs
       alone, with no cell cut, took hull_sharp from 40 to 56 (the trim does worse
       with an edge in pieces), and cut cells can fit worse than whole ones (a side
       with a corner). Cut only where a face won't fit whole, in a second pass over
       the contact set, it took the well's half to 12, the opened hull and
       open_sharp up 2 each, and the hull's time from 7 s to 29 s, refitting every
       sheet: the patch waits on reusing the first pass's sheets for the faces it
       doesn't cut. Fitting is most of a part's time (the hull's sheets 5.6 s of
       6.2 s), most of it in charts that fail. A fit three rounds a hundred thousand
       tolerances off without halving is given up after four rounds, not six (a jump
       to another branch of the contact: misses of 1 to 10000 mm that 257 by 257
       sites didn't shrink); what is left is fits that converge too slowly at the
       box's margin (hull_sharp: two of 3.6 and 4 s, out at 0.2 % of the box past
       the cell, a third of the miss each round). Where a sheet won't fit (the well's half 3,
       hull_sharp 6, the hull 10, the opened hull 9, the wheelhouse 13, the bore 3,
       open_sharp 3) its edges are most of the open ones, and at ten times the fit's tolerance the same sheets are
       refused. The wheelhouse's 13 (quarter turns of rounds, cylinders, and
       faces of 0.12 by 0.53 mm) are faces touched twice in time: along an
       edge the contact's instant rises and comes back (face 80's edge 22 up to
       0.4176 and back from 0.9046), so a chart over the face's parameters jumps
       branch; and the chart along the contact (`chord_of`) is refused too, its
       sides turning back by 2e-4 to 2e-3 in time where that fold meets them (one
       side of 0.2 back by 1 % and more as the allowance grows), or a boundary point
       by a pole lying on another branch of the contact at its instant than the
       chart's row (the row's ends 0.03 mm from it on a row 0.03 to 0.1 long; a
       wider reach for the place, -1 to 2 rather than -0.25 to 1.25, refuses the
       same 13 in twice the time). The hull's 10 are the same: sides turning back
       by 5e-6 to 1.6e-3 in time, more as more is allowed. A side that leaves
       out its points turned back, with rows run on past the face round the
       notch, passes every side but then places no boundary point in the notch's
       instants (the side's point there is taken across the notch, inside the
       face). What would chart them: the cell cut along its contact at each
       instant its boundary turns back (the notch's tip, where that contact
       touches the edge), so each piece has two sides rising in time; the cut
       meets the boundary inside an edge's curve, so the edges' curves are split
       there for every cell that uses them, before the cells are made. What the bow support and the wheelhouse gained: a crossing's leaving
       point is taken within four steps of where it stepped out (an edge 0.9 mm off
       met the other sheet again 27 mm along, and the crossing was run there
       through neither cell), and a step counts as entering by the edge it came in
       by only within the cell's own parameters (a sheet carried on four boxes past
       them ran back along that edge). Of the boat's 2123 faces' contacts 120 fold
       (their sheets turn over within the cell, the debug output counts them) and 38
       of those are trimmed. Of the boat's 1803 open edges that have a dropped piece
       beside them, 614 are a crossing with one cell's two pieces, one kept and one
       covered and behind, and nothing of the other cell (its cut pruned).
       A face's contact with a hole in it is one cell with the hole
       (`Env::holes_among`: a boundary within another in the face's parameters, at
       the instants that one's contact reaches there), where it was two cells, one
       laid over the other's middle: 173 of the boat's boundaries, and 2852 open
       edges became 3137, the sheet over the hole having hidden the edges about it.
       Where a flat face turns back (its lead changes sign all across it within a
       sample) the edges about a hole in it sweep the hole's floor: each one's sweep
       is bare from the rim for as long as the body takes to move half across the
       hole and under the sweep of the edge across from there, the two crossing at a
       thousandth of a radian, 1e-5 mm under the face on the wall's glyph (holes of
       0.05 mm, 0.07 mm moved a sample). No grid sees that strip (20 nodes a side
       over a cell's box whatever its length, the boundary's points as far apart):
       crossings are also started beside a corner two cells share with no edge
       between them, along the sheets' crossing there or, where they touch, between
       points round the corner on either side of the other sheet (98 on the boat).
       The glyph's floors are still open: such a crossing strays 2e-5 from its
       sheets and the strip's piece is voted covered. A hole the contact carried on
       across it closes within the vertex tolerance (the sweep that near under it,
       none that far over it: `Env::hole_shut`) is left out of the cell; none of the
       boat's is, its slack being 8.3e-4 for an edge's tolerance. What closed 19 of the stern limit's 33 open edges (crossings on
       beyond folds, ends at shared corners, starts from the boundary) left the
       boat's count where it was (2857 before). The 749 are the first to
       take: a sheet that is missing leaves a hole nothing closes. Of the 161
       refusals 86 are a face's contact that won't fit, 58 a contact whose curves
       don't close, 12 an edge's sweep that won't fit and 5 a face at the motion's
       start or end whose boundary doesn't close. Each way to lay a face's sheet
       fitted it over the whole box of the cell's parameters and gave up at a point of
       the box with no contact, though the cell has none there either (a slanted end,
       a corner, the contact past the face's patch): a cell none fits whole is fitted
       over itself alone (`fit_patch_asked`, by `Outline`'s raster of the cell and a
       margin, the rest filled from the points beside it), which fits 17 of the boat's
       103 (14 over the face, 3 over u or v and t). Of the 86 left
       (`CADRS_SWEEP_DEBUG` prints each one's boundary, `CADRS_SWEEP_FIT=<face>` fits
       that face alone, `CADRS_SWEEP_CHORD=1` says why a cell has no chord): 51 have a
       boundary that turns back in t, 27 a corner where their two sides meet (there the
       contact has no length for the chord, and over u or v and t its other parameter
       is found within 2e-5 at best, the contact running along the parameter's own
       line), 8 are a closed curve of three points on one edge. One of the first
       traced, the wheelhouse roof's
       face 57 at 5° (`CADRS_SWEEP_CELL=57 CADRS_SWEEP_CHORD=1`): its contact is one
       curve bent like an L until t = 0.7306 of the span, where its corner reaches the
       face's corner and the boundary cuts it in two for the rest. The cell is no
       graph over u or v (the L); over the face its leg is 0.4% of the box wide with
       all the motion across it, which 326 by 354 sites fit within 1e-4 and no
       nearer; and its
       boundary is not two sides going on in t (`chord_of` gives none: 4530 of the
       boat's 4687 cells have none, 2534 for a contact of no length at an instant,
       1684 for a point of the boundary it finds no place for, 290 for a side that
       turns back). A
       face's contact is cut at the motion's start and end only (`time_links`): cut
       too at each instant where its boundary turns back in t, by the contact at that
       instant from the turn to the boundary across, every cell would be two sides
       going on in t and fit over (how far along the contact, t), given a chord that
       ends in a point where the sides meet. The parts that close and the thread
       are the same solids with and without the sheets left out
       (`CADRS_SWEEP_HOLLOW=1` keeps them); an L-shaped block along five screws too. What that took (the same run
       was 55 s and 153 s, 870 of the fits' 1070 core-seconds on ones that fail): the
       motion's rate at an instant written out (nalgebra's products of 3 by 3 matrices
       are calls that are not inlined: 45% of the run) and without its second
       derivative where only the first is read; an edge's region's roots by
       `root_from`, not sixty halvings, with the edge's foot found once along a grid
       line in t and the rate once along one in s; a fit given up when six rounds leave
       its worst miss where it was, sixteen times what is asked or more; the faces
       whose box holds a node from a tree of the boxes. Open: two edges a few millionths of their parameter long (3925, 4540) get
       cells with instants of -500 to 100, which then don't fit; a covered contact is
       fitted before it is known to be covered, and one covered in part is kept whole
       (to be cut along its fold, where its exposure is zero); 95% of the trim's seeds
       find no crossing. A contact through
       a corner of its face at the motion's
       very start or end ends on that vertex (`time_links`; the stern limit's plane, whose
       lead is exactly zero at a corner at t = 0).
       A torus whole (one face closed both ways; brep-bench's tumbling torus is 25.275073
       by the route in use, 0.25 s) is cut into four: along a helix its contact set is 16
       cells with nothing refused, and the trim leaves 17 edges with one face (237.409441
       by the route in use); slid along an S or swung, its quarters' contacts "have curves
       that don't close" (not traced). Any body with a whole cylinder or cone face goes
       this way (the benchy's holes).
       Not closing: the ball swung about a line through it (the point of it on the axis
       never moves, so its sheets are pinched to a point there for all t and the crossing
       has no length; 195.761126 by the route in use); a box turned about z (its top and
       bottom slide in their own planes: the lead is zero all over them, "a boundary that
       doesn't close"); a box slid along an S (a panic in `nurbs.rs:31`). The papers'
       implementation stops at sweeps that don't cross themselves (1405.7457 §8), and
       Blackmore's trimming (CAD 31, 1999) is a mesh's: the tests are theirs, the exact
       trim is not in them.
       Not handled: a seam (an edge with one face on both sides is passed over: a ball of
       one face gives one cell), a pole in contact throughout (a ball's poles square to a
       flat motion), a contact closed within a face.
       The regions' curves are first read on a grid of (s, t), 64 by 256, each point then
       put on its curve: a lead that changes sign twice between two nodes is missed, and
       so is a region within one square of the grid.
     `CADRS_SWEEP_NET=<file>` keeps the mesh's net as each round starts and starts from the
     file where there is one, so the last stages run again in 35 s, not 470.
     Of the thread's nine sheets that wouldn't fit, four were junctions merged into one
     vertex whose makers, sought again from the vertex, ran on past the motion's end
     (t 1.21); five are left, with about 19 junctions a round put at a body vertex up to
     7.9 sides away (`CADRS_SWEEP_DEBUG=1`: "a junction at a vertex … of the side away").
     What the boat needed so far: a contact sought on the faces across the edges near a
     point; a point by an edge judged by the face whose foot is within it and square under
     it (a spline surface's projection stops at its rim), else outside by its distance
     from the edge; cover counted from the body's own edge tolerances (8e-4 mm) down; a
     corner no sheet is found for (39 of 31650) given a neighbour's (`Net::adopt`).
- **Known:** on the boat's meshed sweep (31322 vertices on a 3.2 mm grid) 239 of its 1454
  faces make the boundary. Vertices joined where the maker is the same and the instant within
  0.02 fall into about 2500 regions (115 of the start's faces, 116 of the end's, 1465 of
  faces' contacts, 835 of edges with an edge taken as within 0.07 mm), of which 641 have four
  vertices or more: the rest are features under the grid, so the grid has to be refined where
  makers change before the regions are the faces.

## Results that are valid but not exact

### ☐ The flat sweep takes lines, arcs and circles only
`sweep_profile` refuses a profile with an ellipse, a Bézier or a spline ("sweeping a profile
of curves other than lines and arcs"), and `Kernel::sweep_solid` takes it only for a prism on
one polygon: a prism with arcs or holes in its section, and a prism carried along a path
(`sweep_planar_by`), go the sampled or the general route.

- **Wanted:** any profile curve as a side (its contact with the motion by its normal's
  direction, as an arc's is), and every prism moved in its planes swept as its section.
- **Done when:** `tests/sweep_flat.rs` has a profile with a spline side and a cylinder moved in
  its planes, each with no point wrong.

### ☐ A corner at a tangent touch on a curve's own start leaves a splinter edge
A rod whose circle touches a hemisphere's rim inside, its corner 2e-6 along from the touch, unites
with an edge 1.7e-6 long where the touch is also where the rim's revolve starts (0° in
`boolean_regressions::rod_into_a_hemisphere_touching_its_rim_leaves_no_splinter`'s shape; the
test leaves 0° out).

- **Wanted:** one vertex there, as at the other angles.
- **Done when:** that test passes with 0° in its list.
- **Known:** at the other angles the tangency's singular point snaps to the corner (`run`, the
  `singular` loop); at 0° the rod's circle (a plane×cylinder curve) and the rim are also split at
  their own starts there, a path that snap doesn't reach.

### ☐ Eleven histories return a body that fails an identity
Seed 20261208 cases 93, 155; seed 101 cases 179, 222, 246, 315; seed 303 cases 63, 180, 260,
264, 323 (at `a650f099`).

- **Wanted:** every history's result keeps the identities of `kept` to 1e-9.
- **Done when:** the three seeds report no identity failure.
- **Known:** what is left by mechanism: edges against fitted strips (1e-6 to 1e-5); vertex
  tolerances from boolean merges and retries inside grow and shell (20261208/1, 14, 241; 101/240,
  315; 303/45, 219, 323); chamfer p-curves (101/26, 159); a round on a torus boss (101/222); a
  shell 3.9e-3 off (101/384). Newly failing at `a650f099`: 20261208/275 (a later shell refused),
  101/28, 101/352 (a chamfer 5.1e-7 off, then the check's union refused), 303/257 (an open shell).

### ☐ 35 features return a body over ten times looser than their input
Shell 14, round 10, grow 9, chamfer 2 over the three seeds (at `a650f099`; 90 at `cfe671f8`).

- **Wanted:** a feature's result no looser than its input, or the loosening reported.
- **Known:** refusing every looser result breaks 25 suite tests: near-coincident booleans
  (`cylinder_in_a_bore_*`, `rod_joined_on_a_hair…`, `cube_tilted_*`, `a_box_screwed…`), chamfers
  and fillets over fillets or lofts, thickened or shelled trays, lofts and tapered blocks.

### ☐ A fill's tool is kept inside the material at five points of its edge only
`blend::room_behind` casts five rays; a wall thinner between them is not seen.

- **Wanted:** the tool inside the material all along the edge, or the union held to the wedge
  outside the body.
- **Done when:** a generator whose wall has a pocket behind the edge keeps its closed form.
- **Known:** `blend::finish` pushes the tool's back corner half the section's size into the
  material. On a step 2.1 wide under a round of 8.9 it came out of the back: 1.7–3% too much
  volume in a body that passed the full check, found by
  `a_round_higher_than_the_riser_it_rolls_on_is_cut_by_the_tread`.

### ☐ A strip narrower than the point tolerance is dropped
A round 6e-4 higher than its riser leaves the tread a strip 1.4e-7 wide; the result is 2.3e-9 of
its volume low, and the riser generator skips the case.

- **Open:** take this as the kernel's resolution, or keep faces under the tolerance.

### ☐ A wedge cut by a drilled hole is 3e-9 off; two three-solid booleans are refused
`procedural_measures` at 400 cases, seed 8: `three_solids_keep_inclusion_and_exclusion` cases 279
and 293. Not traced.

## Refusals

### ☐ 117, 117 and 126 of 400 histories fail, nearly all on a refused step
(at `a650f099`)

- **Wanted:** a step is refused only when it is impossible: the three messages of `DECLINED`
  ("tangent: nothing to blend", "larger than the edge's curve", "A degenerate edge or a seam").
- **Done when:** under 4 of 400 fail on each seed.
- **Known:** by kind on seed 20261208:
  - a round too large for the face beside its edge: 16 left after #629;
  - a shell whose walls would intersect: 12;
  - a shell thicker than a round it insets: 7;
  - grow and draft: moved faces that no longer meet at a corner (`local::parted_corners`,
    `UNMET_CORNER`);
  - a tube round a rim curved tighter than the tube (`offset::round::fitted_tube`: the canal
    surface passes through itself);
  - a concave face that should vanish as the body grows;
  - 12 rounds and chamfers not traced; case 174 needs `geom::rolling_strip` on a spine that is no
    ellipse.

## Speed

### ☐ The fast suite runs 3.2% more instructions than at `cfe671f8`
2.72e12 against 2.638e12 (`perf stat -e instructions:u -x, <kernel test binary> --test-threads 1
--skip procedural_measures`).

- **Wanted:** at or under 2.638e12 for the same tests.
- **Known:** by function, before and after `a650f099`: `nurbs::Band::solve` 1.21% → 2.57% and
  `NurbsCurve::interpolate` twice its share; suspects are the stricter p-curve rule
  (`fillet::pcurve_close_enough`, `quick_pcurve`'s eight spans) and `strip_cut` at four more
  sites. `ssi::cylinder_loops` (1.2%) is already back, by an early return.

### ☐ Some histories take 8–20 s where most take 0.1–0.5 s
Seed 20261208: case 359 20 s, 166 15 s, 262 9 s, 1 8 s; seed 101: 300 6 s; seed 303: 42 7 s.

- **Wanted:** no step over 5 s; a refusal returns as fast as a build.
- **Done when:** the histories print no "took" line (`CADRS_PROC_SLOW`, 5 s).
- **Known:** 359 is a refused chamfer's tool booleans; 166 a grow with 73 broken booleans, 61
  never mended; case 1 fell from 31 s when touching cylinders got a closed form.

### ☐ The boolean's retries mend few of the booleans that break
Of 931 first runs that broke over the three seeds, 800 were mended by no rung (at `cfe671f8`).

- **Wanted:** a boolean that will fail fails once; a rung stays only if it mends something.
- **Known:** mended by rung, seeds 20261208 / 101 / 303 / the fast suite: fuzzy 4 / 0 / 0 / 2,
  per solid 15 / 2 / 5 / 2, retry 1 26 / 8 / 12 / 19, retry 2 25 / 15 / 16 / 6, wide 2
  2 / 0 / 0 / 0, glued caps 0 / 0 / 1 / 0, none 318 / 194 / 288 / 23. "Wide merge 1" mended
  none. The glued-caps runs at wider tolerances are gone since `a650f099`; the slow set was not
  run against that. Nothing found predicts which broken boolean a retry mends.
- **Open:** drop "wide merge 1".

### ☐ Shell and grow run one boolean per face
From the review at `ee6876a7`; not measured.

## Exactness the user can see

### ☐ Nothing shows how exact a part is
The app never calls `Kernel::max_tolerance`, and a fitted face does not report its fit error.

- **Wanted:** the app shows a part's loosest tolerance and the feature that loosened it; a fitted
  face carries the error of its fit.
- **Known:** `max_tolerance(BodyId)` reads vertex and edge tolerances only
  (`tests/fine_tolerances.rs`).

## Rolling ball's surface (rated 8.1 at `ee6876a7`)

### ☐ Exact only between a plane and a cylinder along an ellipse
Contacts with a cone, a sphere, a torus or a second cylinder, and spines that are circles or
B-splines, get fitted strips.

- **Wanted:** the exact surface for each contact and spine, the fitted strip only as the fallback.
- **Known:** history 174 of seed 20261208 fails for want of it.

### ☐ The fallback does not say how far it fell
The spline taken when the exact surface fails does not report the tolerance it reached,
`section_through` gives no sign of not converging, and a failing fillet may rebuild six times.

### ☐ Interchange and upkeep
A strip read from STEP is not recognised as one; the partial fallback has no test on a real
body; the cache keeps eight surfaces, first in first out; the writer has `unreachable!` arms.

## Coverage

### ☐ No native offset surface, parabola or hyperbola
From the review at `ee6876a7`; a plane's cut through a cone is measured exactly
(`mass::cut_by_weight`) but its curve is a B-spline.

## Meshing

### ☐ #622's seed columns are in; its row spacing gave way to main's
The pull request's `steps_at` change (seed columns keep the edges' angle on a face narrower than
the chord) is merged; in `seed_grid` main's own rows (`exact_v`, `ruled_between_ends`, and no
more than 64 columns apart) were kept over the pull request's.

- **Open:** the pull request is unanswered on GitHub; its 541-part assembly (11.1 M triangles to
  4.5 M) has not been measured on this tree.

## Tests and measures

### ☐ The histories have no full round and no base that is a union, a sweep or a revolve
- **Wanted:** each as a step or a base, so features land on narrow, three-sided and cusped faces.
- **Known:** the step is drawn by `r.below(7)` in `history`; another kind renumbers every case of
  a seed, and with it the case numbers in this file. `DECLINED` then needs the full round's
  impossible requests.

### ☐ The histories are ignored, with no time limit per case
From the review at `ee6876a7`.

### ☐ No list of the kernel's operations that no generator runs
#628 was missed because no generator called `Kernel::full_round`.

### ☐ 12 of the slow set's 25 tests fail
`<kernel test binary> --ignored --skip histories_of`, unchanged since 2026-12-08 (at `cfe671f8`).

### ☐ The Fusion replay and the ratings are from an older kernel; brep-bench stands at 595 of 612
- **Known:** brep-bench 595 of 612 on 2026-12-09 (59.7 s), with 17 built. Fusion replay 8267 of 8625 on 2026-12-08.
  Independent ratings at `ee6876a7`: kernel 6.3, rolling ball 8.1.

## Structure (from the review at `ee6876a7`)

### ☐ `boolean::run` is 3,078 lines, and 48 functions are over 300

### ☐ A refusal does not always say where, and some routes skip the full check
- **Known:** features are held to it by `NativeKernel::whole_of` → `blend::made_problem` (in
  `at_size`, `replace_faces`, `move_faces` and at the end of `Kernel::boolean`), for 3.5% more
  instructions. A boolean's early returns, sweeps and surfacing operations are not, nor anything
  under the Springrep rules.

### ☐ 1,084 tolerance literals remain in the kernel's source
By the review's count; `tests/tolerance_literals.rs` keeps the number from rising, the names are
in `native::tol`.

## Housekeeping

### ☐ Work that exists only on this machine
`benchy_complete`'s commits after `38c3e7dc` are not pushed (the person, 2026-12-10: no more
pushes there). In `~/work/brep-bench` the last commits are not pushed, and
the runner's `Cargo.toml` path to this checkout and `kernels/cadrs/examples/` are uncommitted.
