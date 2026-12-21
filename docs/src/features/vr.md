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

Files open in cadrs's own file picker on the monitor, not the system's (which would open on the
desktop). A link opens in the desktop's browser, and a toast says so.

## Ways of working

- **Seated at a desk**: the monitor where a screen would be, the model on the table. A
  **SpaceMouse** moves the model: push the cap to move it, twist to turn it, tilt it towards
  you to make it larger.
- **Seated with controllers**: the model on the table, grabbed, turned and scaled by hand.
- **Standing or walking**: life size (Y), walk round the model, teleport and turn with the
  thumbstick.

## Machines

On an assembly set up as a machine, grip the spindle's nose (the hand on it) to take the tool:
move your hand and the machine's slides follow, so that the tool goes where your hand goes as
the table sees it. The turns stay as they are. The Machine Builder shows the jog as you move and
the wrist panel reads out the axes; each slide stops at the end of its travel. Let go and the
machine moves there, in one step you can undo.

## Reviewing

In the Comments panel, **Pin to this spot** is on in VR: a comment is pinned to the face you
point at, seen from where you stand, and **Show where** takes anyone back there. **Approve**
and **Request changes** post your decision. Holding X with a text field in focus types what you
say into it.

## The assistant in VR

Hold X and say what you want ("make this hole 10 mm", while pointing at it). The wrist panel
on your left hand shows what the assistant heard, what it is doing and its answer, and the
toasts. The assistant can ask what you point at (`get_pointer_target`) and place the model for
you (`place_in_vr`). See [AI chat and voice](ai-chat.md) for choosing the AI and the speech
service.
