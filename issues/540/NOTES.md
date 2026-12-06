# #540 Cadrs crashes immediately upon open

Windows 10 22H2, Dell Latitude 5290 2-in-1, i7-8650U, Intel UHD 620. The terminal shows Bevy's
`AdapterInfo` line (`backend: Vulkan`, driver "Intel driver") and then Windows' "cadrs.exe has
stopped working" (`report.png`). No panic is printed: the process died outside Rust, in the
first moments of the renderer, which is what an old Intel Vulkan driver does.

1. **The problem.** cadrs cannot be started at all on this machine. wgpu prefers Vulkan on
   Windows, the machine's Vulkan driver crashes, and DirectX 12 (compiled in, and what such
   Intel graphics run best) is never tried. Every start crashes the same way.
2. **Does it fit.** Yes: a crash at start, on common hardware.
3. **The way.** The crash can't be caught where it happens (it isn't a panic), but
   `cadrs_app::crash` already knows at the next start that the last session ended without
   closing. A session now records the backend it asked for and whether it got past its first
   frames; one that ended before that with no panic moves the next start on to the other
   backend (Windows: Vulkan, then DirectX 12), and the choice is kept in `<data dir>/renderer`.
   So the second start works where the first crashed. `WGPU_BACKEND` still decides when set.

Not reproduced: no Windows machine or Intel GPU here. The test covers the choice; the author
is asked to confirm, and told `WGPU_BACKEND=dx12` as the way round it today.
