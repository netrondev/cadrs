# The interface

### ☐ Scenarios run a toolbar nobody else has
Every scenario but `toolbar_labels` runs with `cadrs_ui::ToolbarFlat`: every tool at once, as
icons in two rows, with no tabs or groups. People only have the toolbar with tabs.

- **Wanted:** scenarios click tools as a person reaches them (the tool's tab, then the tool or
  its group's menu), and `ToolbarFlat`, `ToolbarRows` and the flat branch of
  `cadrs_ui::toolbar::layout_toolbars` are gone.
- **Done when:** `grep -r ToolbarFlat crates` finds nothing and CI's "Scenarios" job passes.
- **Known:** a scenario asks for the tabs with `toolbar_tabs: true`. A step that clicks a tool
  outside its group's first few, or on another tab, fails there: the tool isn't displayed. The
  group's menu names its items `toolbar-group-menu-<place in the group>`, not by tool.
- **Open:** whether a `Click(ui("draft"))` step should find the tool's tab and menu itself
  (default: yes, in the harness, so the scenarios stay as they are).

### ☐ A studio's toolbar tab is forgotten when the document closes
A studio left on Surface opens on Model after the document is closed and opened again (#627
keeps the tab only while the document is open).

- **Wanted:** each studio opens on the toolbar tab it was last left on, also in a later run.
- **Done when:** a scenario leaves a studio on Surface, reopens the document and reads
  `ExpectValue("toolbar-tab", 1)`.
- **Known:** the tabs are in `cadrs_app::document::ToolbarTab` (`left`, by element), in memory
  alone, like the feature list's split (`FeatureSplit`).
- **Open:** whether it is saved in the document (it then syncs to collaborators) or beside the
  preferences, as the tabs' arrangement is (default: beside the preferences).

### ☐ A copy keeps per-configuration part numbers and an imported tab's numbers without asking
Copying documents or a folder, and duplicating or pasting a tab, ask whether to give the copies
new part numbers (`cadrs_app::copy_part_numbers`), but numbers kept per configuration
(`Configuration::part_properties`, configuration table rows) stay as they are, and **+ ▸
Import…** of a `.cadrs` file doesn't ask.

- **Wanted:** the choice covers those numbers and that import.
- **Done when:** a test copies a configured Part Studio with a number per configuration, chooses
  new numbers, and every configuration's number differs from the original's.
- **Known:** `cadrs_core::properties::numbered_owners` lists only the tabs' own numbers;
  `RenumberParts` renumbers what it lists. The import goes through `tab_clipboard::paste_package`.
- **Open:** whether an import should ask at all (default: yes, as Paste does).

### ◐ The graphics-trouble messages are untried on Windows' software renderer
A start on a software renderer opens *No graphics card driver*, and a renderer out of memory
ends in a message box, not a panic (issue #687, `cadrs_app::gpu_trouble`); neither has run on
Windows' "Microsoft Basic Render Driver", where the issue's crash was.

- **Wanted:** on that machine, the dialog at start, and the message box where 0.2.11 panicked
  with `Failed to get mapped range for buffer created with mapped_at_creation`.
- **Done when:** a person's run on a Windows machine with no graphics driver (a VM will do)
  shows both, and why it runs out of memory is known.
- **Known:** the issue's first error is wgpu's `Out of Memory` creating a texture in
  `prepare_assets<GpuImage>`, 28 s after the start, 133 of them in one frame; every later
  error is a use of those invalid textures and buffers. Bevy's `DeviceErrorHandler` only
  records the error for the next frame's extract, so `create_buffer_init` panics on the
  invalid buffer in the same frame (wgpu 30.0.1 `util/device.rs:72`); `gpu_trouble::guard`
  holds that panic until the extract. Seen working on Linux with llvmpipe under Xvfb
  (2026-12-11): the dialog at start, `CADRS_CRASH=gpu-memory` (a 137 GB texture, then a
  panic) closing with the message box, exit code 1 and no crash report, and
  `CADRS_CRASH=render-panic` still crashing with one.
- **Open:** which texture WARP on Windows 10 19041 cannot allocate, and its size; whether the
  person's start was moved to DirectX 12 by `crash.rs` after a Vulkan start that ended early
  (asked on the issue); whether the dialog should offer "don't show again" (it shows at every
  such start now).

### ☐ The window's place is put back untried on Windows and macOS
Preferences › Interface › *Remember size and position* (`cadrs_app::window_place`) was built and
tested on Linux without a display; no one has yet seen it put a window back on Windows with
several monitors.

- **Wanted:** on Windows 11 with two monitors, the window reopens where it was, maximized on the
  monitor it was maximized on, and in the middle of the main monitor once its own is unplugged.
- **Done when:** those three are seen on Windows, and the window moved onto a monitor with
  another display scale reopens at its size.
- **Known:** the place is winit's outer position and inner size in physical pixels; a monitor
  that is switched off but still reported (HDMI often keeps it listed) counts as there, so the
  window can still open on it. Wayland gives no position: only the size and maximized come back.
- **Open:** whether a monitor that is listed but asleep can be told apart (default: no).
