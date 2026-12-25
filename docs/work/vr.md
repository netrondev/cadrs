# VR (`cadrs_app::xr`, `crates/bevy_mod_openxr`, `crates/bevy_mod_xr`)

How it is built: the interface draws into an image (`xr::prepare` swaps `RenderSurface` for it)
shown on a quad, the virtual monitor; the window or the harness's image becomes the spectator's
view, which screenshots take (`cadrs_ui::ShotTarget`). Everything in the room is a child of the
stage root, in metres; the model stays in millimetres and the root's transform (`xr::Stage`)
says where the room is in it, scaled 1000 per metre at life size. Hands (`xr::input::VrHand`)
are filled by a backend: OpenXR (`xr::openxr`, `--xr`) or the simulator (`xr::sim`,
`--xr-sim`, the `vr: true` of a scenario). `scenarios/vr_sim.ron` clicks a toolbar button by ray
and picks a face.

### ◐ Not yet tried in a headset
No OpenXR runtime on the build machine; the OpenXR path is compiled, the simulator tested.

- **Wanted:** the model in stereo at the headset's rate on SteamVR and Monado (its simulated
  device too), controllers bound on Touch, Index, Vive, WMR.
- **Done when:** the manual checklist below passes on two runtimes.
- **Monado without a headset, no root:** `tools/xr_monado.sh` builds the Khronos loader and
  Monado (in-process, simulated headset, null compositor: no window) under `target/xr-runtime`
  and runs `cadrs --xr` against them. Not yet run: building the fetched sources needs the
  user's go-ahead. (Or `sudo apt install monado-service libopenxr1-monado`, then
  `QWERTY_ENABLE=1 monado-service` and `cargo run -r -p cadrs -F xr -- --xr`.)
- **Checklist:** Enter VR from a document; monitor in front, readable; trigger clicks the
  toolbar; thumbstick scrolls the feature list; trigger on the model selects a face; grip
  drags, two grips turn and scale; snap turn; teleport; X talks to the assistant and the wrist
  shows the answer; A shows the keyboard and typing reaches a field; B undoes; Y table ↔ life;
  Menu recenters; SpaceMouse moves the model; Leave VR returns to the desktop in the document.

### ● Each eye draws the trio
`xr::eye_passes`: each eye (and the spectator) draws the occluded and overlay passes after its
main pass, into its own target; the eyes' passes are `XrCamera`s too, so OpenXR gives them the
eye's view, projection and late pose.

- Overlays sized in pixels (arrows, triads, connector glyphs, vertex and sketch dots) take
  `ViewState::px_at` / `px_flat`, which in VR is the headset's pixel at that point: the viewer
  camera's frustum height over its pixels (`xr::pixel_per_distance`), times the distance from
  the head (`camera::set_headset_pixel`, each frame).

### ✓ Reviewer: the approve right
`Rights::approve` (`#[serde(default)]`, by name in MessagePack: older owners' rights read
false, older peers ignore it): editors have it, viewers when ticked (**Approve** in the share
dialog). The composer shows Approve / Request changes only with it; the owner refuses a
decision without it. Tests: `the_approve_right_is_absent_from_older_rights`, and
`an_older_owner_passes_a_comment_on_without_its_anchor` for anchors and decisions.

### ✓ Co-presence
`HeadAndHands` (its own room message, so older peers ignore it) sent from VR as `Pointer` is
(`xr::presence`); `collab::bodies` draws each one's head and hands in their colour, at the size
of their room.

### ✓ Operator: jog by grabbing the tool
`xr::jog`: the grip on the spindle's nose takes the tool; the slides follow the hand (one linear
solve: with the turns held the tool's place over the table is affine in the slides), the
Machine Builder previews, the wrist reads out the axes, letting go is one "Jog machine" step
(`mcp_machine::commit_jog`). Life size, a machine stands with its spindle at home an arm's
length ahead (`xr::machine_tool_at_home`, `scenarios/vr_machine.ron`). A wrist turned past
`jog::TURN_FROM_DEG` turns the tool's axis as the table sees it, and `Chain::solve` gives every
axis (the slides alone where no solution is within travel).

### ✓ Operator: the run on the wrist
`xr::scrub::WristRun`: the CAM preview (`cadrs_app_cam::preview::wrist`) shows its progress and
collisions there each frame and takes back Seek, Run/Pause and Next collision; a stick pushed
sideways while pointing at the wrist scrubs (`scenarios/vr_cam.ron`). Post already asks in its
Export dialog; the assistant's exports, deletions and imports always ask, and the wrist answers
(`scenarios/vr_ai_confirm.ron`).

### ✓ Designer: pull, move, sketch
`xr::tools` Pull (the Extrude dialog's arrow drag, from the hand along the face's normal),
Move (`assembly::drag::hand_begin`/`hand_move`/`hand_end`, the view's drag in 3D) and
`xr::sketch_ray` (the hand on the sketch plane is the mouse where the desktop view shows that
point, so every sketch tool takes it; `scenarios/vr_sketch.ron`). The same for the model: where
the desktop view sees the face the hand is on (`Desk::seen`), the trigger is a click there, so
every dialog's picks (mates, fillets, a sketch's plane) take the hand; where it doesn't, the
face is sent as a `PickRequest` (`scenarios/vr_mate.ron`).

### ✓ Comfort
`xr::comfort`: a vignette on the head darkens the edges while the stage slides, turns or
scales. Seat height: recentering (Menu) puts the monitor at the eyes as they are, and the table
is the desk's gap below the eyes (`xr::table_height`), seated or standing.

### ✓ First run, handedness, tools
The controls on the monitor the first time (`xr::intro`, `Preferences.vr`), the pointing hand
swaps the buttons and the wrist; Measure and Section (a knife cut along the palm) on the wrist
(`xr::tools`, `SectionRef::Free`); the in-app file picker in VR, links toasted.

### ✓ Picks the desktop view doesn't see
Where the desktop view doesn't see the spot, the hand picks a corner, else an edge, of the face
the ray meets, within the vertex and edge picks' reach in headset pixels
(`xr::picker`; `vr_hidden_edge`), and of the part's outline from just outside it
(`vr_fillet_refused`).

### ✓ A part with one hand
`xr::shelf` (the tools for what is being done, a line that says the next step), `xr::keypad`,
`xr::board` (the monitor's 3D view on a slanted board while a sketch has its plane; the stage is
docked to it, `cadrs_sketch::hit::coarse_pointer()` is on), `xr::arrow` (the extrude's arrow in the
room). The shelf, the pad, the keyboard and the wrist have a pointer of their own (`SIDE_POINTER`)
and don't take the focus. Whatever refuses an input says so with `refusal::refuse`, and the shelf
shows it until the next pull of the trigger. `xr::keep_on_table` puts the model back on the table
when an edit makes it outgrow, shrink on or leave it (`fits_table`), unless a hand has moved it; a sketch's shapes count while an extrude or
revolve is chosen, so leaving one out moves nothing. In VR a sketch taken whole is taken apart when
one of its shapes is picked (`extrude::one_by_one`); on the desktop a click there only names it. Hand-only scenarios: `vr_constrain`, `vr_fillet`,
`vr_fillet_refused`, `vr_hole`, `vr_shapes`, `vr_corners`, `vr_slot`, `vr_open_outline`,
`vr_sizes`, `vr_conflict`, `vr_copies`, `vr_left_handed`, `vr_slot_width`, `vr_table_fit`,
`vr_delete_feature`, `vr_edit_hole`, `vr_polygon_side`, `vr_face_size`, `vr_bracket`,
`vr_delete_dimension`, `vr_erased_minus`, `vr_refused_pick`, `vr_curved_face`, `vr_tiny`,
`vr_angle`, `vr_revolve`, `vr_shell`, `vr_typed_lines`, `vr_leave_out`, `vr_leave_ring`,
`vr_wrong_pick`, `vr_dimension_selected`, `vr_guides_only`, `vr_rounds_meet`, `vr_beside_value`,
`vr_undo_plane`, `vr_negative_size`, `vr_near_misses`, `vr_last_face`, `vr_typed_kept`,
`vr_typed_then_pulled`, `vr_typed_again`, `vr_delete_picked`, `vr_small_on_large`,
`vr_closes_beside`, `vr_one_undo`. What is typed is never dropped silently: the draft in the open box
holds the shape (`Typed::draft`), and every way out of a tool goes through `sketch::keep_typed`
(`sketch_typed::end_shape`, `sketch_dimension::keep_open_value`), which places it or says why not. A hand takes what its tool
takes from `sketch_tools::BESIDE` times as far off as anything else, where there is nothing nearer.

### ✓ The room's own lines
`xr::lines`: the desktop's part edges are sized and biased for its own camera, so they stay on its
layer (`DESK_LAYER`) and the room draws its own (`ROOM_LAYER`): edges, highlights and round
faces' outlines, as wide as they need to be in headset pixels and drawn nearer than the faces they
lie between. The room's cameras are children of the scaled `VrRoot`: a shader that takes axes from
`world_from_view` must normalize them. The default planes leave the room while there is a part and
nothing asks for a plane (`Picker::planes_rest`).

### ✓ The way to a button
A hand crosses the board on its way to the number pad, and a shape being drawn followed it there.
`steady::Rest` keeps what the ray pointed at since the last click; when the hand reaches a side
panel, `input::point` puts the mouse back where the hand last stood still (slow for that hand, and
slower than the way it then went). `SketchDraw::hand` turns off what a mouse says by where it goes:
a polygon's sides, a tangent arc. The simulated hand sweeps between its aims (`SWEEP_FRAMES`)
instead of jumping, so every `vr_*` scenario crosses what lies between.

### ✓ The part turned and enlarged
A face the desktop's view doesn't show is picked as itself: `Desk::shows` gives the click to the
monitor only if the pixels round it pick the same (`vr_back_face`). `board::stand` turns the board's
view so the sketch stands as its plane stands before the user (a unit test goes round a box). The
hand's own panels win over a part that reaches through them (`vr_large_model`). A pull on a size
and the line that tells of it follow one rule, `SketchDraw::on_size`. Each `SideInterface` has a
render layer of its own, tested. Others of this round: `vr_face_beside_round` (the kernel passes
over a picked edge that is smooth already), `vr_guides`, `vr_line_under_size`.

### ✓ A snap can be let go
`cadrs_sketch::hold` says what holds a point (what it lies on or is in line with, a circle's centre
shared with another shape) and which of those alone keeps a dimension from being set (`blocking`).
`sketch_release` offers it on the shelf in Extrude's place, for a blocked dimension and for a
selected point. On the board coincidences have a mark (`SketchDraw::joins`), as there is no
right-click menu to delete them from. A new extrude, fillet or chamfer starts at a size the shape
has room for and that can be seen (`extrude::first_depth`, `applied::small_part_size`), in VR only.
Scenarios: `vr_held_axis`, `vr_held_middle`, `vr_free_point`, `vr_tiny_first`, `vr_delete_broken`.

### ✓ What a hand means
A hand picks a circle's rim for its place: between two things `dimension::from_centres` measures
from the middles (`vr_hole_spacing`). A chain of lines lines up with where it began
(`Sketch::run_start`, `vr_outline_by_hand`). After a line's length is taken on the pad the next one
has no direction until the hand points at the board (`SketchDraw::unaimed`, `vr_ok_twice`). A new
Perpendicular, Parallel or Tangent first turns or moves what is loose, at the size it has
(`ops::pre_place`): the solver's own first step made two free lines twice as long. That one is for
the desktop too.

### ✓ Said where it matters
A sketch whose sizes and constraints can't all hold names the one that brought the conflict
(`SketchAnalysis::culprit`) and takes it away with one button, whenever that was
(`sketch_release::settle`); Finish says so first and takes a second press (`vr_settle_conflict`). A
fillet that fails on a whole face says how to let the face go (`vr_face_let_go`). The board tells the
user's own view from the one it was fitted to (`Board::looked_at`) and leaves it; the desktop's
`follow_sketch` stands aside while the board is up, and an edge of the part that a dimension refers to
isn't growth (`drawn_extent`, `vr_zoom_kept`). An arrow seen end on follows the hand, not the ray
(`arrow::END_ON`, `vr_arrow_end_on`). Others of this round: `vr_already_so`, `vr_labels_apart`.

### ✓ What a sketch has left
`rebuild::shapes_left` tells which shapes of a sketch no feature takes. While an extrude is open in
VR such a sketch is shown again (`PartOverride::shapes_left`), and an Extrude that begins on a used
sketch takes only those (`vr_shapes_left`). Remove is chosen by itself when the extrude is turned
into the part, never because of which shapes are left in it (`ExtrudeSession::way`,
`vr_left_out_adds`). A cut that leaves no part says so before and after OK (`vr_nothing_left`). A
sketch still waiting for its plane has no board, so the light leaves a plane with the ray. A round
curve's middle is caught from an eighth of its radius and has a mark on the board
(`infer::MIDDLE_OF_RADIUS`, `vr_middle_of_round`). A size put over another moves across its line
(`sketch_draw::clear_of_sizes`), and a plane's name stands on a corner not seen against the part
(`plane_names::clear_corner`). Others of this round: `vr_only_shape`, `vr_pad_words`.

### ✓ What is lit is what is made
Pieces that overlapping shapes make of each other can be bounded by the same curves (the lens and
the crescents of two circles), so they have one `RegionRef::key`; a sketch taken whole kept only the
first of them. `rebuild::sweep_groups_of` now asks whether it is the same region
(`a_whole_sketch_of_overlapping_shapes_is_all_of_it` in cadrs_core, `vr_link`), on the desktop too.
A hand's pull inside a shape with Offset takes its outline (`vr_offset_outline`). For a fillet an
edge is taken from the quarter of the face beside it, up to twice as far off as before
(`picker::FACE_TO_SPARE`, `vr_edge_from_beside`). The outlines of small round parts lie on them
(`parts::EYE_PIXEL`).

### ✓ A pull is on what is seen, or it is said why not
With Offset a hand's pull is on a curve or on the shape round it, never on the origin or a point in
its middle (`vr_offset_middle`). The origin is not taken through a part (`picker::ON_FACE`,
`vr_edge_over_origin`). Mirror and Fillet say what they can't use, a pull inside a shape lets go of
a selected line, and Stop tool takes back what a shape asked for (`vr_said_why`). The diameters of
circles round one middle go different ways (`beside_concentric`, `vr_washer_sizes`).
A changed size that would lay a corner of the drawing flat moves everything evenly instead
(`ops::solve_moving_first`, `a_shorter_side_leaves_a_triangle`, `vr_short_side`), on the desktop too.
Fit turns the part back to its front on purpose (`vr_table_fit`).

### ✓ Too large says what fits
A fillet, chamfer or shell that fails is built with smaller round sizes in the background until the
largest that works is found (`xr/fits.rs`, `vr_fillet_fits`); the shelf says it and has a button
for it. Only the body whose edges were picked turns red (`FailedReferences::body`), on the desktop
too. Equal refuses an axis, which has no length (`an_axis_has_no_length`, `vr_equal_axis`), on the
desktop too. With a dimension's value open, a pull on the next line keeps the value and takes the
line (`vr_dimension_on`). The sketch tools stand under headings, a plane's name keeps off the
panels (`plane_names::over`), and Undo outside a sketch says what it took back.

### ✓ What is put on a part stays where it was put
The first size a hand types scales a sketch only while no part stands: on or about a part each
place drawn is a real one (`vr_first_size_placed`). A miss with a constraint's tool keeps what was
picked, and a second pull on that lets it go. Fit stands a board moved by the grip up again. A chain
of lines says how it ends, Finish says when no shape is closed, and an extrude that misses the part
which way to turn it (`vr_ways_on`) or, adding, that it makes a part of its own
(`extrude::adds_apart`).

### ✓ The board shows what it did before a mistake
A sketch's sizes are all on the board in the view it is fitted to, also those written well off its
shape (`board::fitted`, `vr_sizes_in_view`). Undoing a sketch's first shape, or putting right the
size that made it outgrow the board, brings back the view from before it (`board::refit`,
`vr_wrong_size`). A distance made much smaller leaves the point its drawing was begun from in its
place (`ops::solve_from_beginning`, `a_rectangle_made_much_smaller_stays_put`), on the desktop too.
A hand's drag no longer than what it picks a point from is a slip, not a shape
(`sketch_tools::shape_drag`), and Next after a shape's last size goes back to its first
(`sketch_typed::go_back`, `vr_slip_and_back`). A line made tangent to a circle that is held comes to
it (`a_loose_line_comes_to_a_held_circle`, `vr_line_to_circle`), a hand's Offset goes by round steps,
and Finish says when a sketch has nothing in it. A line pointed at is meant before a size beside it
(`sketch_dimension::dim_meant`, `vr_close_holes`).

### ✓ An outline that looks closed is closed
A corner two guides fix, square to the last line and level with a point or on an axis, stays there
with Snap to grid on (`sketch_tools::candidate_on_grid`, `an_outline_drawn_off_square_closes`,
`vr_off_square`): rounded, it was off its own guides, solving moved it back, and the next line began
beside it. This held for the mouse too. An outline that is open has its loose ends ringed when the
shelf leads back to it (`infer::loose_ends`, `vr_loose_ends`).

### ✓ A size to the part's edge, a depth of two digits
A distance to an edge of the part is that distance also with its label beyond the edge: the edge is
construction once it is used, and was taken for a centreline, so 10 typed put a hole 5 from it, with
the mouse too (`dimension::is_centreline`, `a_distance_to_an_edge_is_never_doubled`,
`vr_size_to_edge`). A depth of -12 typed slowly is -12: the extrude cut from its first digit on, and
its dialog, built anew for Remove, took the 2 for all of it. The rows wait now while a number is
typed (`extrude_dialog::Layout::waits_for`, `vr_minus_twelve`; the revolve's too). The extrude's
arrow is taken wherever it is seen (`manipulator::ray_passes`, `vr_arrow_rim`), the shapes of an
extrude stay in place while the only one is left out and put back (`vr_shape_off_and_on`), and a line
whose middle a constraint is to take lights up with its middle (`constraint::at_its_middle`,
`vr_edge_middle`).

### ✓ After a refusal the next thing works
A number that was asked for and is still up on the pad can't be, whatever refused it: the next digit
begins another (`keypad::Pad::refused`, `vr_refused_begins_again`). A corner's radius that is too
large offers one that fits in a sketch too (`sketch_dimension::past_limit`, `vr_corner_refused`), and
an offset that can't be made says so on the shelf and the pad (`vr_offset_refused`). Edit on a sketch
whose face is gone asks for another plane at once (`sketch::let_go_of_plane`, `vr_new_plane`). A
circle through a point is dragged by its centre across it without coming to nothing, with the mouse
too: the point is no target (`infer::tied_to`), and a drag whose nearest place leaves something no
size waits where it was (`solve::Near::Collapses`, `a_circle_through_the_origin_is_dragged_across_it`,
`vr_circle_across_origin`). One Undo takes away a dimension just set, a pull on a shape of a selected
sketch takes the shape alone, and Through all asks for no depth (`vr_one_undo_a_size`).

### ✓ Undo and the number pad agree
With a number on the pad, Undo (the shelf's, or the button on the hand, which is the shelf's) takes
back what was typed: the model, the dialog and the pad are at the number from before, and the next
digit begins another (`keypad::take_back`, `vr_undo_a_number`). A size opened again in a sketch is
left as it was, and the shape stays (`vr_size_left`). An operation chosen by itself is part of the
step it followed (`extrude::with_the_last_step`). A number that more is to follow is not called wrong
while it rests: only OK does that (`keypad::unfinished`, `vr_half_typed`).

### ✓ The underside
Turn over, beside Fit, turns the model half round about the level line from side to side
(`Stage::turned_over`, `vr_turn_over`); it is kept on the table that way until Fit. One pull leaves a
shape out while another sketch's is taken (`vr_one_of_two_sketches`), a pull between two keys is the
nearer one's (`input::Keys`, `vr_between_keys`), and an angle or a diameter put down over another
size moves clear of it (`an_angle_stands_clear_of_a_length`).

### ✓ Marks give way to what is drawn
For a hand (or a finger) a line or a corner within its reach comes before the constraint mark beside
it, except nearer the mark's middle (`sketch_glyphs::glyph_meant`); a corner's mark is as much larger
as the hand's reach is. A mark lights alone, and the shelf names it: "Horizontal is selected", Delete
Horizontal (`vr_marks_give_way`).

### ✓ A round is taken off by pulling on it
While a feature's dialog picks from the part before it, an edge behind that part is not picked
through the gap the round has left (`parts::behind_its_ghost`, for the mouse too), and a pull on the
round itself means the edge it was made from (`parts::edge_of_round`, `vr_round_taken_off`). A slot's
width is part of drawing it: one Undo (`vr_slot_one_undo`; joined steps of one element are one plain
step, `a_joined_step_squashes_with_the_next`). A sketch's Undo says what it took back, and degrees
for a length are called that.

### ✓ Beside the model is not on the monitor
The monitor shows the same model as the table, and a pull a little past the top of a tall part took
another edge there. A ray that passes the model's outline within about 5°, for the hand or as the
eyes see the spot, is beside the model (`picker::beside`, `vr_beside_a_tall_part`), unless a dialog
or a button is what is there (`sketch_ray::Bare`). A pull on the monitor's empty view while something
is asked for says "Nothing there" as well.

A size kept by choosing another tool is told (`vr_size_kept_is_told`), so is an open outline that
Extrude leaves out (`vr_open_left_out`) and a curved face Sketch can't use; abc takes the letters
away again (`vr_curved_and_letters`). A conflict told once is short, before what the tool asks for.

### ✓ Undo stays where it is, small things are within reach
Undo and Redo come before Turn over on the shelf, which goes when the last part does: pulled again
with the hand held still, Undo stays Undo (`vr_undo_stays_put`). While a rectangle's second size is
open it takes back that, then goes to the first, then drops the shape (`keypad::take_back`,
`vr_undo_second_size`). The rim of a small circle is taken before its middle where it is nearer, for
the mouse too (`hit::rim_before_middle`, `vr_small_circle_sized`,
`a_small_circle_is_hit_on_its_rim`). With nothing asking, the origin gives way to the face it lies on
(`vr_middle_of_the_underside`).

Whether a cut reaches a part is weighed against the smaller of the two bodies: a bolt hole in a
machine's bed was told that it doesn't reach (`kernel::shares`, `a_small_cut_reaches_a_large_part`,
`vr_small_hole_in_a_bed`). A new fillet, chamfer or shell whose first size doesn't fit takes one that
does, as long as nobody has typed one (`fits::give_way`, `vr_first_size_fits`).

### ✓ The panels in twelve languages
Every text of the shelf, the number pad and the hints is in the eleven other catalogs (LLM drafts, to
be reviewed). A hint names a button by the button's own words, so the shelf takes a tool's name from
the catalog of now (`shelf::named`), not from the top bar, which keeps the language it was made in.
Words too long for their button are written smaller (`shelf::fit_labels`,
`long_words_come_within_their_button`).
