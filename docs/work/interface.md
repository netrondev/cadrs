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

### ◐ The graphics-trouble messages are untried on Windows' software renderer
A start on a software renderer opens *No graphics card driver*, and a renderer out of memory
ends in a message box, not a panic (issue #687, `cadrs_app::gpu_trouble`); neither has run on
Windows' "Microsoft Basic Render Driver", where the issue's crash was: in Windows Sandbox.

- **Wanted:** on that machine, the dialog at start, and the message box where 0.2.11 panicked
  with `Failed to get mapped range for buffer created with mapped_at_creation`.
- **Done when:** a person's run in Windows Sandbox (its defaults: 4 GB of memory, no graphics
  card) shows both.
- **Known:** the issue's first error is wgpu's `Out of Memory` creating a texture in
  `prepare_assets<GpuImage>`, 28 s after the start, 133 of them in one frame; every later
  error is a use of those invalid textures and buffers. Bevy's `DeviceErrorHandler` only
  records the error for the next frame's extract, so `create_buffer_init` panics on the
  invalid buffer in the same frame (wgpu 30.0.1 `util/device.rs:72`); `gpu_trouble::guard`
  holds that panic until the extract. Seen working on Linux with llvmpipe under Xvfb
  (2026-12-11): the dialog at start, `CADRS_CRASH=gpu-memory` (a 137 GB texture, then a
  panic) closing with the message box, exit code 1 and no crash report, and
  `CADRS_CRASH=render-panic` still crashing with one.
  The reporter ran cadrs in Windows Sandbox with its defaults (4 GB of memory, no graphics
  card: the software renderer's textures come out of those 4 GB); on the computer itself
  (Windows 10 22H2, GeForce GTX 1650, 32 GB) cadrs runs well.
- **Open:** whether cadrs should draw less on a software renderer (no MSAA, smaller shadow
  maps) so that 4 GB is enough; whether the dialog should offer "don't show again" (it shows
  at every such start now).
