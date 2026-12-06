# #571 Dimensioning with virtual sharp

The issue, in full: "Virtual sharp should work also in model sketches" and "Dimension tool
should attach to virtual sharp".

## The three questions

1. **The problem.** Measuring to a corner that a fillet or a chamfer took away.
2. **Does it fit.** Yes: a drawing or a sketch that can be measured as the part is made.
3. **The way.**
   - Drawings had the Virtual sharp tool, but its mark was only a mark: nothing snapped to it.
     A point reference can now be a virtual sharp (`PointOf::Sharp`, the point's edge and one
     more), and a view's marks are snap points (`hover_in`), so everything that takes a point
     takes one: the dimension tools, a dimension's attachment grip, centerlines, a note's
     leader, a section line's end. The reference holds both edges, not the mark, so it outlives
     the mark and dangles when either edge goes.
   - Sketches already keep a fillet's or chamfer's corner as a hollow point on both lines, and
     the Dimension tool picks it as any point; a Point made Coincident with two lines is drawn
     the same way. Nothing was built there: `sketch_dimension_virtual_sharp` proves it and the
     documentation now says it.

## Left out

A sketch tool that makes a virtual sharp from two picked lines in one step (SolidWorks: two
lines, then Point). Today it is three steps (Point, Coincident, Coincident). Whether that is
worth a tool or a gesture is the owner's call; asked in the issue.

## Tests

- `cadrs_drawing`: `a_dimension_ends_on_a_virtual_sharp`.
- Scenarios `drawing_dimension_virtual_sharp` (`drawing-dimension 1` = 63.5) and
  `sketch_dimension_virtual_sharp` (`sketch-dimensions` 1 → 2; typing 30 puts `sketch-max-x`
  at 30).
- No screenshots: the session has no GPU.
