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
- **Point at the model** and pull the trigger to select a face, an edge or a corner, as a click
  does on the desktop.
- **Grip** to grab the model and move it; grip with **both hands** to turn it and to make it
  larger or smaller (pull your hands apart or together). Grip a panel to move the panel.
- **Thumbstick**, pointing away from the panels: sideways turns the model on the table, forward and
  back make it larger and smaller. At life size it turns you 30°, and forward aims a teleport: let
  go to go there.
- Left hand: hold **X** to talk to the assistant, **Y** switches between the table and life
  size, **Menu** puts the monitor back in front of you.
- Right hand: **A** shows or hides the keyboard, **B** undoes.

The first time in VR a card on the monitor says how to begin; it goes when you choose something on
the tool shelf, or with **Got it**. The app menu's **VR controls** lists every button. Tick **I point with my left hand** to swap the hands: the right hand then talks
and carries the wrist panel, and the left hand's buttons show the keyboard and undo.

The keyboard also comes up by itself when a text field takes the focus (a number takes the number
pad). A keyboard and mouse on your desk still work: the mouse moves the pointer on the monitor.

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

## Drawing a part

Everything from an empty document to a finished part can be done with one hand on the trigger.

**The tool shelf** stands at your other hand's side, with the tools for what you are doing as
large buttons, and above them one line that says what to do next. It changes as you go: features
in a Part Studio; what draws, what sizes and changes, and constraints in a sketch, each under its heading; **OK** and **Cancel** in a
dialog (and New, Add, Remove and Intersect, **Through all**, **Symmetric** and **Other way** in an
extrude's). What isn't on it is on the monitor.

The line turns red when something can't be done, and says why: a radius too large for its corner,
a size of 0, an outline that isn't closed, constraints that conflict. A feature that can't be made
keeps its dialog open after **OK**, so you can change the value; an outline left open has a button
that leads back to it.

**The number pad** comes up at your pointing hand's side whenever there is a size to type, with
the size's name and value over the keys. **Next** goes to the next value (after a shape's last one, back to its first) and **OK** takes it;
**mm**, **in** and **°** say what the number is in, and **Clear** empties the value for you to
type another, and leaves the shape's others (**Cancel** leaves a dialog's feature as it was). **#** and **abc** bring the keyboard, for a variable or a formula. Or hold X and say the
number. In a feature's dialog the part shows a number as soon as you stop typing, before OK.

What you typed counts, with or without **OK**: the shape shows it as you type, and it is kept when
you pull the trigger where the shape ends, choose another tool, or go on to **Extrude** or
**Finish sketch**. On its way to the number pad your hand crosses the board; the shape goes back to
how it was when your hand last stood still, so a line you drew upright stays upright. A size that can't be is told instead, on the
pad too, and the next digit after a refused **OK**
starts a new number. A number is one **Undo**, however slowly it was typed: the pad goes back to what the model has, and
the next digit starts another. **Undo** also closes a size you opened in a sketch and leaves it as it was,
and from a rectangle's second size it goes back to the first.

1. **Sketch**, then point at a plane or a flat face and pull the trigger (or choose Top, Front or
   Right on the shelf). A curved face can't be sketched on, and the line says so. The sketch comes up on a **drafting board** in front of you, square on,
   standing as it stands on the part before you (turn the part round and its back face comes up
   upright too), with the part it is on, and fitted again when it outgrows the board or is too small on it; once that is undone or put right, it is seen as before. The thumbstick zooms, and
   where you zoomed to stays while you work there;
   **Fit** shows the sketch with its part, and from there the sketch alone up close. A hand snaps to corners, lines and guides from about twice
   as far off as a mouse.
2. Choose a shape and pull the trigger where it starts. Move, and pull it again where it ends, or
   type its size. A line drawn level or upright stays so when its length is typed. **Line** goes on
   from each end to the next until the outline is closed, or **Stop tool**; its corners line up with where it began. If Extrude finds an outline open, **Edit** leads back to it with its loose ends ringed in red: drag one onto the other. A slot goes from one end to the other, then takes its width, typed or
   pulled to. A polygon has six sides unless you type another number.
3. **Dimension**: the trigger on a line, a circle or two things, then where the dimension goes;
   type its value; then **OK**, or go straight on to the next line. The first size of a first sketch scales all of it to match, and says so; with a part on the table only what you measured changes. Between two things a circle counts from its middle. **Horizontal**, **Parallel**, **Tangent** and the other constraints: the
   trigger on each line or point; one that doesn't fit is refused with what the constraint takes,
   and those already picked stay (also after a miss); a second pull on one lets it go. **Fillet**: the trigger on a corner, then the radius; the next
   corners get the same. To change a size, pull the trigger on it, also with a shape's or a
   constraint's tool still on (with none, on its line too); **Delete dimension** then takes
   it away. What a point was snapped to (an axis, a line, another point) shows as a mark, a small square beside
   it. If that keeps a size from being typed the shelf says so, and **Free the point** lets go, to
   type the size; it does the same for a point you select. The line above the tools says what each tool asks for next, and
   how many things are selected. The trigger on a constraint's mark selects that, by name; **Delete** then
   lets go of it and keeps the lines. With **Construction** on, what you draw is a guide, and a pull on
   a line makes it one, or solid again. When a size or a constraint can't hold together with the others,
   the shelf names it and has a button to **remove** it, also when you come back to the sketch later;
   **Finish sketch** tells you first, and pressed again leaves it so.
4. **Extrude** finishes the sketch and makes it solid. Pull the blue arrow standing on it (the depth
   shows beside it, on a part a hand long in whole millimetres), or type the depth, then **OK**. When the arrow points at you, hold the trigger on
   it and move your hand nearer or further off. Of a sketch with several shapes, the trigger on
   one leaves it out, and again takes it back. What you left out is there the next time you choose
   **Extrude**: pull the trigger on it. A depth below 0 goes the other way, as **Other way** does. Turned into
   the part it is drawn on, it cuts (**Remove**), and **Through all** makes a hole, until you choose
   an operation yourself.
5. **Fillet**, **Chamfer** and the rest: choose the tool, pull the trigger on the edges on the
   table, or on a face, away from its edges, for all of them (on the face again to let it go). A pull on a round just made takes it off again. Then type the size, **OK**. A new one begins with a size
   that fits. Where the size you type is too large, the
   shelf says which one fits and has a button to **use** it. A pull that
   hits nothing says so. **Hole** goes on the points of a sketch: make one on the face first, with
   **Point**.
6. To change something, pull the trigger on it: the shelf has a button to edit the feature that
   made it, one for its sketch, and one to delete it, each with its name.

**Undo** first drops a shape you have started and not finished, then takes back what is done, a chain
of lines one at a time. In a sketch it goes back as far as choosing its plane; **Redo** there brings the sketch back.
Outside a sketch it takes back a whole feature, and says which.

The planes Top, Front and Right stand on the table until there is a part, and again whenever a plane
is asked for, with their names.

The model is kept in the middle of the table as it grows or shrinks, until you move it with a grip
or the thumbstick; **Fit** puts it back there. **Turn over** shows the underside, to draw on it or
pick there; again, or **Fit**, sets the model upright. Push the thumbstick sideways to turn it and reach its
other sides, forward to bring what you point at closer, back to make it smaller.

To change something, select it: the shelf then has **Edit** for the feature that made it, and for
that feature's sketch.

The ray is steadied while your hand rests, and a click lands where you pointed when you began to
pull the trigger, not where the pull took it. A controller ticks when the ray comes onto something
a click takes, and more firmly when it takes it. With a mouse on your desk, the pointer is
whichever moved last: the mouse keeps it until you touch a trigger or swing a hand.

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
