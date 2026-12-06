# #574: a Remove extrude misses a sweep that bulges out of its base circle

**The problem.** A disc of radius 5 swept up from a block's top along a path that leaves the
disc's axis and returns to it. A Remove whose wall is the cylinder on the disc's own circle (a
ring r 5…7, a disc r 5) took the sweep's side face whole: nothing removed and no error with
*merge all*, "Nothing to remove" without it, or the whole sweep gone.

**Does it fit.** Yes: wrong geometry from the kernel's boolean. A bugfix; nothing to see changes
but the result.

**The way.** The cause, in `native::boolean::run`: the sweep's side face and the tool's cylinder
meet in two curves that run from the base circle to the end circle. Both circles are edges of the
two faces lying one on the other, and the faces cross along them: the sweep leans out of the
cylinder on one half of the circle and into it on the other. At the two points between, the
surfaces are tangent and the curves leave the circle. An edge lying on the other surface crosses
no face, so the edge stages make no vertex there; the curves, with no vertex to end at, were
dropped, and the side face was never split. Now an open curve of a boolean left without two
vertices ends at its own end where that lies on a boundary edge of one face that lies on the
other's surface; the edge is split there as at any vertex of a curve.

The new edge ends where the traced curve does, on the shared circle. Next to the tangent point
the two surfaces lie within the tolerance of each other for a stretch of that circle, and the
trace can stop anywhere in it: one of the four ends here is 0.037 mm along the circle from the
exact point (0, −5, 20), the others within 0.001. The removed volumes are right to 2e-5 mm³.
Ending the curve at the exact tangent point would need the trace refitted through it; left.

The document's gist could not be fetched from this session (the host is not allowed), so the
model is rebuilt from the issue's description, which gives every dimension. In that rebuild main
gets three rows wrong, as reported: the ring r 5…7 (nothing removed and no error with merge all,
"Nothing to remove" without) and the disc r 5 (the whole sweep gone). The rows r 4.9…7 and disc
r 5.5 come out right on main here, where the report has them wrong; they are in the tests all the
same, and the reporter is asked to try theirs.

**Tested.**
- `cadrs_core`, `part_studio_options::a_remove_about_a_bulging_sweeps_base_circle`: the features
  as the app builds them (block, sweep Add with Keep profile orientation along a sketched Bézier,
  Remove extrude), the ring r 5…7 with and without merge all, rings r 4.9…7 and 5.1…7, discs r 5
  and 5.5: no error, and the removed volume the closed form gives within 1e-3 mm³.
- `cadrs_kernel`, `issue_reports::a_cut_about_a_bulging_sweeps_base_circle_takes_its_share`: the
  same body cut by rings r 5…7, 4.9…7, 5.1…7, 4…7 and discs r 5, 5.5, 4.5: each overlaps the body
  (what a Remove with no parts chosen asks first), removes the closed form's volume within
  1e-3 mm³ and leaves bodies that pass the full check.

Output before and after: `fix/test-output.txt`.
