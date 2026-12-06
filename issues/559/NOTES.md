# 559: Sheet metal: cut for flattened part, not fully working

`report.png` is the issue's screenshot: the 3D Extrude dialog (Solid, Remove, Through all) with
"Face of Sketch 2", a circle drawn on the flat pattern across Bend A. The cut took the circle out
of one wall and the bend, and left the wall past the bend whole.

## What main did

Cutting in the flat was there and right (`cadrs_sheetmetal::flat_edit`, the abbreviated flat
Extrude, `FeatureKind::FlatExtrude`), but the app only opens it when the region is selected
*before* Extrude (`flat_ui::extrude_redirect`). With Extrude opened first and the region picked
afterwards the feature is an ordinary `Extrude`. The rebuild was meant to refuse that (SM14.3,
Onshape's "Feature defined in model space can not reference sheet metal flat geometry"), but
`sheet_metal_aware` ran first and took a Remove as a 3D cut of the sheet metal part: a prism along
the anchor wall's normal, from the flat pattern plane lying on that wall. It reaches the anchor
wall and some of the bend, never the wall on the other side.

## The three questions

1. The problem: a sketch on the flat should cut in the flat, however Extrude was opened.
2. It fits: exact flat geometry is what gets cut on a machine; one Extrude for both cases.
3. The way, in two places:
   - The app: a flat-pattern sketch or region picked into a new, still empty Extrude ends that
     Extrude and opens the abbreviated flat Extrude with it (`extrude::take_pick`), as selecting
     it first always did: Remove when it lies on material, the region orange in the flat view.
   - The rebuild: a solid Extrude Add or Remove of flat-pattern sketches alone is the flat
     extrude (`sheetmetal_flat::as_flat_extrude`), for an Extrude edited onto one, or made by a
     script. Any other Extrude of a flat sketch (New, Intersect, Surface, Thin, mixed with other
     input) fails with the SM14.3 message, now before the sheet metal cut can take it.
   Onshape refuses all of them; that limit is not carried over.

## Tests

- `cadrs_core` `sheetmetal_flat::an_ordinary_extrude_remove_of_a_flat_sketch_cuts_in_the_flat`
  (failed on main: `fix/before.txt`), and `…_add_of_a_flat_sketch_adds_in_the_flat`.
- `…an_extrude_remove_mixing_flat_and_model_sketches_fails`.
- Scenario `sm_559_extrude_flat_circle`: the report's steps in the app (`fix/after.txt`).

A round cut on a bend region is folded in 24 slices (`wedge_boxes`), so the folded volume is a
little under the exact one; that was so before and is left alone.
