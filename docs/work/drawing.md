# Drawings work list

Checked against `8b5a9793` (2026-12-09). PR #496 (merged 2026-12-04) closed #489, #330, #493 and
#494; #318 is open, and #267 closes with PR #683 (explode lines split into #684).

### ◐ Assemblies on drawings (#684): no explode lines
A view shows an exploded view or a named position (`cadrs_drawing::view::Arrangement`), without
the trail lines the assembly draws (`cadrs_core::assembly::explode::trails`; nothing in
`cadrs_drawing` or `cadrs_app_drawing` reads them).

### ☐ An assembly's section hatches every part alike (from #267)
It also cuts screws and shafts, and a shaded view's section is drawn as lines: the issue's comment
of 2026-12-02, with no hatch commit since `d43a45f9` (not verified).

### ◐ Cut list (#318): one Part Studio only
`cadrs_drawing::cut_list::CutListData` names one `studio`.

- **Wanted:** a cut list of several Part Studios' frames in one table.
- **Known:** #318's checklist comment still shows "A new view is always 1:1" and "The cut list on
  a drawing" unticked, both done in #496. Its other asks: sketching against geometry off the
  sketch plane (a hole placed from another member's edge); bodies without colours in a shaded
  view and a library of one's own profiles (the comment of 2026-12-06).

### ☐ A frame's first drawing view takes 3 to 5 s (#318)
Measured on the sample frames on 2026-12-02 (the issue's comment, no commit given), nearly all of
it building the Part Studio; not traced.

### ☐ A drawing dimension drives a sketch dimension or a Blind extrude's depth only
`cadrs_core::drawing_drive::Driver` has `SketchDimension` and `ExtrudeDepth`, the depth for
`EndType::Blind` with no second end.

- **Wanted:** hole sizes, fillet and chamfer sizes, revolve angles, Symmetric and second-end
  extrudes, each one undo step with the drawing's update.
- **Known:** two candidates as likely, or a value from a variable, change nothing and say why
  (`Lookup::Ambiguous`, `Lookup::Variable`).
