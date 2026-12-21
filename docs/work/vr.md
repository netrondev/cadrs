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
- **Checklist:** Enter VR from a document; monitor in front, readable; trigger clicks the
  toolbar; thumbstick scrolls the feature list; trigger on the model selects a face; grip
  drags, two grips turn and scale; snap turn; teleport; X talks to the assistant and the wrist
  shows the answer; A shows the keyboard and typing reaches a field; B undoes; Y table ↔ life;
  Menu recenters; SpaceMouse moves the model; Leave VR returns to the desktop in the document.

### ◐ The eyes draw the main pass only
The eye cameras draw layer 0 and the VR layer: hidden-edge and overlay passes (the occluded and
overlay cameras of `viewport.rs`) are not drawn per eye; the monitor still shows them.

- **Wanted:** each eye draws the trio, with the overlay sized by the angle a pixel subtends
  (`xr::stage::pixel_size_at`) rather than `ViewState.scale`.

### ✓ Co-presence
`HeadAndHands` (its own room message, so older peers ignore it) sent from VR as `Pointer` is
(`xr::presence`); `collab::bodies` draws each one's head and hands in their colour, at the size
of their room.

### ✓ Operator: jog by grabbing the tool
`xr::jog`: the grip on the spindle's nose takes the tool; the slides follow the hand (one linear
solve: with the turns held the tool's place over the table is affine in the slides), the
Machine Builder previews, the wrist reads out the axes, letting go is one "Jog machine" step
(`mcp_machine::commit_jog`). Left: anchoring the stage at the machine's home, jogging turns.

### ✓ First run, handedness, tools
The controls on the monitor the first time (`xr::intro`, `Preferences.vr`), the pointing hand
swaps the buttons and the wrist; Measure and Section (a knife cut along the palm) on the wrist
(`xr::tools`, `SectionRef::Free`); the in-app file picker in VR, links toasted.

### ○ Still open
- Explode as a VR tool; ray sketching on a plane in the room; pulling faces to extrude;
  mates by grabbing parts.
- The operator's stage anchored at the machine's home; the CAM preview bar on the wrist with
  the thumbstick scrubbing; collisions highlighted.
- A vignette while turning and teleporting; seat height in the first run.
