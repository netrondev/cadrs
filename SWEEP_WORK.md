The general sweep route is generic in body shape, but it only handles rigid motions and only bodies of up to 100 faces. Most of the time goes into a few wasteful inner loops. Several can be fixed without changing any answer.

I read the sweep code and profiled existing builds on side and torus (4 threads), and also sampled the boat run that was going. I changed nothing in ~/work/cadrs. The speedups below are ceilings worked out from the profile; I haven't tried any of them.

Is it generic?

What is general: swept_exact takes any closed body with any surface types, and any chain of turns, slides and glides. It builds the contact set, cuts it at its own crossings, then counts which pieces to keep. I found no benchy-specific numbers in the parts I read.

What limits it:
- Face limit: bodies over 100 faces skip it and use the meshed fallback (sweep_solid.rs:3059, :3778).
- Motion types: Path and Climb motions never reach it. The core only needs a position for each time, so this looks fixable.
- Special cases first: about a dozen shape-specific routes run before it. They are shortcuts, but also more code paths to keep correct.
- Fixed size in mm: RIM = 0.002 (sweep_envelope.rs:65) doesn't scale with the part, so very small bodies are at risk.
- Not fully proven: the crossing search bounds how far a patch bends from 9 sample points. That is an estimate, so "no crossing missed" depends on it.
- The boat doesn't finish yet: the newest log ends during the crossings stage with no result.

Easy, high-impact speedups

#: 1
Change: Use the existing in_face_boxed for the
  point-in-face test, and build each FaceDomain once
Evidence: About 46% of side's CPU time, so up to 1.8×
  there
Same answer?: Yes, according to its doc comment
────────────────────────────────────────
#: 2
Change: Run the boat's per-face loop in parallel
  (sweep_contact.rs:3328)
Evidence: 95 + 128 + 149 s over three rounds
Same answer?: Yes, if results are merged in face order
────────────────────────────────────────
#: 3
Change: Limit the mesh distance searches
Evidence: Mesh search is about 24% of torus
Same answer?: Yes
────────────────────────────────────────
#: 4
Change: Reject separated patches earlier
Evidence: 12.3M of torus's 17.9M flat pairs don't cross
Same answer?: Yes, under the same bend estimate
────────────────────────────────────────
#: 5
Change: Stop re-projecting points onto the original
  face
Evidence: Projection and spline evaluation are 35%+ of
  the boat sample
Same answer?: To rounding
────────────────────────────────────────
#: 6
Change: Reuse work between contact rounds
Evidence: The boat does three rounds: 192, 277 and 303
  s
Same answer?: Yes

1. Point-in-face: Env::outside (sweep_envelope.rs:1103) tests every polygon edge and rebuilds the face's box and area on each call.
2. Per-face loop: the loop shares a curve table, so compute each face in parallel and merge serially. face_cycles also rescans every arc for every face, so index arcs by face.
3. Distance limit: held_deeper, deep_at and dips_in_ search with no limit. The previous distance plus the movement since then is a valid limit, and distance_within already accepts one.
4. Patch rejection:
   - Run the cheap plane test (parts) before touch.
   - Add a separating-axis test before pierced, which does up to 384 segment–triangle tests per pair.
5. Projection: theta (sweep_trim.rs) projects each point back with no starting guess, but the swept sheet has already solved for those coordinates. Return them directly.
6. Contact rounds: keep the edge regions (12–20 s each round) and any sheet whose inputs didn't change. Don't re-cut only the failed faces: the code comments say that left the boat with 2631 mm² of holes instead of 764.

Bigger win, but not easy

On side, the search asks "how deep is this crossing buried?" 416,923 times to find 1,146 starts for 201 crossings. That costs 66 core-seconds, and 89% of the answers are "buried".

It keeps halving along buried crossing curves down to vertex tolerance. Tracing each curve once and splitting it where it goes in or out of the body would remove most of that. It needs its own proof first. Number 1 makes each of these questions cheaper in the meantime.

Order I'd do it in

Start with 1 and 3, which are small and help every shape. Then do 4 for torus, and 2, 5 and 6 for the boat. Check each one by confirming the nine simple shapes keep the same faces and volume, and compare instruction counts, because this machine is too loaded for wall times.
