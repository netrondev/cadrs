# Sketch work list

Checked against `8b5a9793` (2026-12-09). "Journey N" is `docs/user-journeys.md`'s.

### ◐ Intersection takes planes only (#216)
Intersection makes a plane's line in the sketch; a part's face or a surface picked does nothing.

- **Wanted:** as Onshape's: the curve where a face or surface cuts the sketch plane, linked.
- **Done when:** a scenario picks a cylinder's face with Intersection and gets its curve.
- **Known:** planes are done (`sketch_intersection_planes`, `sketch_links::plane_picks`), the
  line held on the plane with free ends (`Sketch::carriers`). A constraint tool or Dimension
  takes a plane as its line in the sketch (`sketch_links::plane_refs`), not by a click on the
  plane's surface or its row, which RTnhN's fork allowed.

### ◐ A guided first sketch, and hints offered unasked
The Profile inspector lists loose ends and the Constraint manager marks errors
(`sketch_diagnostics.rs`), both behind the sketch dialog's diagnostics icon; nothing guides a
first sketch or says unasked that a shape doesn't close or a dimension over-constrains.

- **Done when:** someone who has never used CAD has a dimensioned file in under ten minutes
  without reading documentation (journey 1).

### ◐ A sketch as SVG, and printed at 1:1
A sketch's menu exports DXF and DWG (`viewport-export-sketch`, `export_dialog::Fmt::FLAT`); there
is no SVG and no printing.

### ☐ Undoing a sketch's change of plane leaves the view square to the plane undone
A sketch moved from one plane to another turns the view square to the new one (#673); Ctrl+Z puts
the sketch back and the view stays, so the plane can be edge-on until `N` is pressed
(`scenarios/sketch_connector_undo.ron` presses it).

- **Open:** whether undo should turn the view back; today it never moves the view.

### ☐ A fillet where a line meets an arc comes out a half circle, in conflict (#686)
The reporter's corner (a line meeting a gentle arc, filleted at 1 mm) gives an arc centred on the
line and "Over defined: constraints conflict"; not reproduced.

- **Wanted:** the arc tangent to both, inside the corner, as Onshape's.
- **Done when:** a test fillets the reporter's sketch with no conflict.
- **Known:** the corner alone is right, free or with either curve fixed, at 1 and 5 mm
  (`fillet_where_a_line_meets_an_arc_from_inside_its_circle`), so the cause is in what else the
  sketch holds.
- **Open:** the reporter's document, or its constraints and dimensions.

### ☐ Dragging a fillet's center in the app has no scenario
The solver resizes a tool-made fillet dragged by its center and the drop records the new radius
(`drag_commit`); only the solver's side is tested
(`dragging_a_tool_fillets_center_changes_its_radius_and_leaves_the_lines`).

- **Done when:** a scenario fillets a rectangle's corner, drags the fillet's center and expects
  the new radius, before and after an undo.
- **Known:** fillets where an arc meets the corner, and hand-drawn tangent arcs, keep their
  radius under a drag as before (`dragging_a_fillet_center_keeps_its_radius`).
