# cadrs_ecad

Altium boards (`.PcbDoc`) and Gerber fab outputs (X2 layers, Excellon drills, a `.gbrjob`) read
as `cadrs_eda` boards. PCB Studio's Import ECAD files uses it (`cadrs_app_eda::pcb::ecad`, the
`ecad` feature), and the board it adds is a native one: its tracks, vias, footprints and zones
edit like any other.

The files are read by [Dutchman Electronics](https://github.com/dutchman-cad/dutchman-electronics)'
readers (Apache-2.0, pinned to a commit in `Cargo.toml`) into its neutral board model; this
crate turns that model into a `cadrs_eda::Design`. The module doc of `src/lib.rs` says what
becomes what.

What the model does not carry, and so what an imported board lacks:

- No schematic, and no nets on pads or vias: each takes the net of a track that ends on it.
- No pad numbers: a footprint's pads are numbered in file order.
- A Gerber set has no tracks or components of its own: its copper comes as filled zones, its
  pads as one board-only footprint ("Free pads"), and components only where the set has X3
  component layers.
- A pour is the copper the file holds for it; refilling the zone in cadrs replaces that.
- A 3D model's offset and turn are passed on as the file gives them, not yet checked against a
  board seen in 3D.

```sh
cargo test -r -p cadrs_ecad
```

`tests/boards/` holds CC0 sample boards from the same repository (`SOURCE.md`).
