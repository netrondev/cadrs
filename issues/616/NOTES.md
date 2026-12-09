# #616 Sketch mate connector

**What they ask.** The Sketch dialog's implicit mate connector button does nothing; they want it
to work, as a way to rotate a whole sketch.

**What main does.** The button is drawn but has no handler. Transform takes parts and mate
connectors, never a sketch; a sketch's plane is a default plane, a face or a Plane feature.

**This run.**
1. The button works: it arms a pick of the origin, a face, an edge or a mate connector; the pick
   adds a Mate connector feature just above the sketch and the sketch sits on its frame, one undo
   step. Turned off unpicked it gives the plane back; a cancelled sketch takes its connectors
   with it. A Mate connector feature can also be picked as the plane directly.
2. Transform takes sketches: translate, rotate, uniform scale, to a connector, with Copy. The
   moved sketch is the feature's own; later features pick its regions in the view.
3. Left out: Scale XYZ of a sketch (its curves would stop being arcs and circles; the dialog says
   so), and a feature-list row for the moved sketch.

Scenarios `sketch_on_mate_connector`, `transform_sketch`; core tests in `tests/transform.rs`.
