# Issue 557: zoom when sketching

"Automatically zoom to fit while drawing the sketch if the sketch gets too small or large to be
viewed properly."

## The three questions

1. **What problem did they have?** A sketch drawn by eye and then given its real sizes jumps
   away: a 30 px circle dimensioned to 4 m leaves the view, one dimensioned to 0.5 mm shrinks
   to a dot. The next thing to do is always F (zoom to fit).
2. **Does solving it serve cadrs?** Yes: it is the ordinary start of every sketch (draw, then
   dimension), and SolidWorks and Fusion users know the view following the first dimension.
3. **Best way in cadrs?** Not a zoom to fit after every change (that moves the view under the
   hands of someone working on a detail), and no preference. The view follows only when a
   change takes a sketch that *was* in view out of it, or shrinks one that was large enough to
   a speck (under 24 px). A sketch someone had already panned or zoomed away from is left
   alone, and nothing moves while a mouse button is held (a drag is judged on release).

## What was built

`cadrs_app::sketch::follow_sketch`: each frame it compares the sketch's bounds
(`contents_bounds`) with the last it saw.
- A change that takes a sketch that was in view out of it: zoom to fit, exactly as F does (the
  parts and planes stay framed with it, so what the sketch refers to is still there).
- A change that shrinks a sketch that was large enough to under 24 px: the view zooms in on the
  sketch alone, at 60% of the viewport (F would leave it a dot beside a large part).
- A change that only removes geometry (undo, delete) never moves the view: the first version
  dived into the one hole left after an undo (scenario `sketch_pattern_part_edge` caught it).

The view is not part of the document, so no undo step.

## Tests

- `cargo test -r -p cadrs_app --lib the_view_follows_a_sketch_that_outgrows_it`
- scenario `sketch_view_follows` (a circle dimensioned to 4000 mm: `view-scale` checked).

No screenshots: the session that did this had no GPU.
