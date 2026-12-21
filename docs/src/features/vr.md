# VR

cadrs runs in a VR headset through OpenXR (SteamVR, Monado, Meta Quest Link, Windows Mixed
Reality). The whole interface shows on a virtual monitor in front of you, so every studio works
as it does on the desktop, and the model stands in the room with you: on a table in front of
you, or life size.

## Starting

- **Enter VR** in the app menu (the cadrs logo) saves the document and starts cadrs again in the
  headset, in the same document. **Leave VR** goes back.
- Or start it so: `cadrs --xr` (the build needs the `xr` feature: `cargo build -r -F xr`).
- No headset or OpenXR runtime: cadrs says so and runs on the desktop.
- `cadrs --xr-sim` tries VR without a headset: the window is the headset's view, the mouse your
  right hand.

The desktop window shows what the headset shows, for anyone watching.

## Controllers

- **Point** at the monitor (or the keyboard, or the wrist panel): the ray is your mouse. The
  **trigger** clicks; the **thumbstick** scrolls what you point at.
- **Point at the model** and pull the trigger to select a face, as a click does on the desktop.
- **Grip** to grab the model and move it; grip with **both hands** to turn it and to make it
  larger or smaller (pull your hands apart or together). Grip a panel to move the panel.
- **Thumbstick** left or right (pointing away from the panels) turns you 30°; push it forward
  to aim a teleport and let go to go there.
- Left hand: hold **X** to talk to the assistant, **Y** switches between the table and life
  size, **Menu** puts the monitor back in front of you.
- Right hand: **A** shows or hides the keyboard, **B** undoes.

The first time in VR the controls show on the monitor (again from the app menu's **VR
controls**). Tick **I point with my left hand** to swap the hands: the right hand then talks
and carries the wrist panel, and the left hand's buttons show the keyboard and undo.

The keyboard also comes up by itself when a text field takes the focus. A keyboard and mouse on
your desk still work: the mouse moves the pointer on the monitor.

## Tools on the wrist

The wrist panel's buttons choose what the trigger does on the model:

- **Select** selects a face (the default).
- **Measure**: pull the trigger on two points of the model; the line between them is drawn and
  the wrist reads the distance. A third point starts again.
- **Section**: hold the trigger and your hand is a knife. The model is cut along your palm, in
  the direction your hand points, and the side to its right goes. Turn your wrist to turn the
  cut, and let go to keep it. **Section** again ends it.
- **Explode** (an assembly with an exploded view): hold the trigger and pull your hand towards
  you to spread the parts out, push it back to put them together; an arm's reach is the whole
  way.
- **Pull**: pull the trigger on a flat face and move your hand. The face is extruded as far as
  your hand goes along it (out, or back in to cut), in steps of a millimetre of your hand; let
  go and the extrude is made, one step you can undo.
- **Move** (an assembly): pull the trigger on a part and move your hand. The part goes where
  your hand takes it as far as its mates let it (a slider slides, a hinge turns), the parts
  mated to it following; let go to keep it there.

## Sketching

With a sketch open, point at its plane: where the ray meets it is your mouse there. Every sketch
tool works as it does with the mouse (pick it on the monitor or the keyboard), so pull the
trigger at the start and end of a line, the centre and edge of a circle. The plane takes the ray
even through a part, as the desktop sketches through parts; only the panels are in front of it.

## Dialogs

With **Select** on the wrist, the trigger on the model clicks it as the mouse clicks the same
spot on the monitor, so a dialog that picks in the view (a mate's connectors, a fillet's edges,
an extrude's faces, a sketch's plane) takes what you point at. Open the dialog on the monitor,
then point at the parts on the table or round you. To make a mate, choose its type and pull the
trigger on each part where it should meet the other. Where the monitor's view doesn't see the spot (it
looks from elsewhere), the trigger picks the face you point at, or its corner or edge if you
point next to one.

Files open in cadrs's own file picker on the monitor, not the system's (which would open on the
desktop). A link opens in the desktop's browser, and a toast says so.

## Ways of working

- **Seated at a desk**: the monitor where a screen would be, the model on the table. A
  **SpaceMouse** moves the model: push the cap to move it, twist to turn it, tilt it towards
  you to make it larger.
- **Seated with controllers**: the model on the table, grabbed, turned and scaled by hand.
- **Standing or walking**: life size (Y), walk round the model, teleport and turn with the
  thumbstick.

Whether you sit or stand, **Menu** puts the monitor in front of your eyes as they are now, and
the table the model is put on stands as far below your eyes as a desk is below a seated head:
sit down or stand up, then press Menu (and Y twice for the model).

While the room moves round you (the thumbstick turning or teleporting, a grip dragging or
scaling it), the edges of your view darken, which keeps it comfortable; they clear when it
stops.

## Machines

At life size a machine stands on the floor with its spindle at home an arm's length ahead, in
reach. On an assembly set up as a machine, grip the spindle's nose (the hand on it) to take the tool:
move your hand and the machine's slides follow, so that the tool goes where your hand goes as
the table sees it. Turn your wrist (more than a few degrees, so a steady hand doesn't wobble
it) and the machine's turns follow too, pointing the tool as your hand points it. The Machine Builder shows the jog as you move and
the wrist panel reads out the axes; each slide stops at the end of its travel. Let go and the
machine moves there, in one step you can undo.

While a CAM Studio previews a run, the wrist shows it: how far it has played, its collisions as
red marks, **Run** (or **Pause**) and **Next collision**. Point at the wrist and push the
thumbstick sideways to scrub through it, a quarter of the run a second. The machine and the
stock move with it in the room, and what collides is drawn red as on the monitor.

## Reviewing

In the Comments panel, **Pin to this spot** is on in VR: a comment is pinned to the face you
point at, seen from where you stand, and **Show where** takes anyone back there. **Approve**
and **Request changes** post your decision (in a document shared with you, when its owner gave
you **Approve**). Holding X with a text field in focus types what you
say into it.

## The assistant in VR

Hold X and say what you want ("make this hole 10 mm", while pointing at it). The wrist panel
on your left hand shows what the assistant heard, what it is doing and its answer, and the
toasts. The assistant can ask what you point at (`get_pointer_target`) and place the model for
you (`place_in_vr`), and show you what it means by selecting it (`highlight`: "this face
here"). When it asks before a change (an export, a deletion, a new tab), the
wrist asks too: **Allow** or **Deny** there. See [AI chat and voice](ai-chat.md) for choosing the AI and the speech
service.
