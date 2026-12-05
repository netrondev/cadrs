//! The sample boards of `tests/boards` (CC0, from Dutchman Electronics; `SOURCE.md`), each
//! holding one thing whose numbers its author typed, read into cadrs.

use cadrs_ecad::{Imported, read_altium, read_gerber};
use cadrs_eda::footprint::{PadKind, PadShape};
use cadrs_eda::layer::{Layer, Side};
use cadrs_eda::units::{Pt, Size, mm};

fn altium(name: &str) -> Imported {
    let path = format!(
        "{}/tests/boards/altium/{name}.PcbDoc",
        env!("CARGO_MANIFEST_DIR")
    );
    read_altium(name, &std::fs::read(path).unwrap()).unwrap()
}

/// Within 6 nm: Altium counts in 2.54 nm steps, and a mirrored pad is two of its roundings off.
fn close(a: i64, b: i64) -> bool {
    (a - b).abs() <= 6
}

fn near(a: Pt, b: Pt) -> bool {
    close(a.x, b.x) && close(a.y, b.y)
}

fn sized(a: Size, w: f64, h: f64) -> bool {
    close(a.w, mm(w)) && close(a.h, mm(h))
}

#[test]
fn a_resistor_is_a_footprint_with_its_pads() {
    let i = altium("one-resistor");
    let b = &i.design.board;
    assert_eq!(b.footprints.len(), 1, "{:?}", i.warnings);
    let r = &b.footprints[0];
    assert_eq!(r.reference(), "R1");
    assert_eq!(r.footprint.id, "R0603-TEST");
    assert!(near(r.placement.at, Pt::mm(25.0, 15.0)));
    assert_eq!((r.placement.angle, r.placement.side), (0.0, Side::Top));
    let pads = &r.footprint.pads;
    assert_eq!(pads.len(), 2);
    let mut xs: Vec<_> = pads.iter().map(|p| p.at).collect();
    xs.sort_by_key(|p| p.x);
    assert!(near(xs[0], Pt::mm(-0.8, 0.0)) && near(xs[1], Pt::mm(0.8, 0.0)));
    for p in pads {
        assert_eq!(p.kind, PadKind::Smd);
        assert_eq!(p.shape, PadShape::Rect);
        assert!(sized(p.size, 0.8, 1.0), "{:?}", p.size);
        assert!(p.layers.contains(Layer::TopCopper) && !p.layers.contains(Layer::BottomCopper));
    }
}

#[test]
fn a_bottom_resistor_is_mirrored_onto_the_bottom() {
    let i = altium("one-bottom-resistor");
    let r = &i.design.board.footprints[0];
    assert_eq!(r.placement.side, Side::Bottom);
    let mut at: Vec<Pt> = r
        .footprint
        .pads
        .iter()
        .map(|p| r.placement.apply(p.at))
        .collect();
    at.sort_by_key(|p| p.x);
    assert!(
        near(at[0], Pt::mm(24.2, 15.0)) && near(at[1], Pt::mm(25.8, 15.0)),
        "{at:?}"
    );
    for p in &r.footprint.pads {
        let layers = r.placement.layers(p.layers);
        assert!(layers.contains(Layer::BottomCopper) && !layers.contains(Layer::TopCopper));
        assert_eq!(r.placement.apply_angle(p.angle), 180.0);
    }
}

#[test]
fn a_via_a_net_and_a_pour() {
    let i = altium("one-via");
    let v = &i.design.board.vias;
    assert_eq!(v.len(), 1);
    assert!(near(v[0].at, Pt::mm(25.0, 15.0)));
    assert!(close(v[0].diameter, mm(1.0)) && close(v[0].drill, mm(0.5)));
    assert_eq!(
        (v[0].from, v[0].to),
        (Layer::TopCopper, Layer::BottomCopper)
    );

    let i = altium("one-net");
    let b = &i.design.board;
    assert_eq!(b.nets, ["GND"]);
    assert_eq!(b.tracks.len(), 1);
    let t = &b.tracks[0];
    assert_eq!((t.net.as_str(), t.layer), ("GND", Layer::TopCopper));
    assert!(close(t.width, mm(0.5)));
    assert!(near(t.a, Pt::mm(10.0, 15.0)) && near(t.b, Pt::mm(20.0, 15.0)));

    let i = altium("one-pour");
    let z = &i.design.board.zones;
    assert!(!z.is_empty(), "{:?}", i.warnings);
    assert!(z.iter().all(|z| z.layers.contains(Layer::TopCopper)));
    assert!(z.iter().all(|z| !z.filled.is_empty()));
}

#[test]
fn an_outline_a_cutout_and_a_free_hole() {
    let i = altium("outline-with-hole");
    let b = &i.design.board;
    let edge = b
        .shapes
        .iter()
        .filter(|s| s.layer == Layer::Outline)
        .count();
    assert_eq!(edge, 8, "four sides and a four-sided cutout");
    assert!(close(b.thickness, mm(1.6)));
    let free = &b.footprints[0];
    assert!(free.footprint.attrs.board_only);
    let pad = &free.footprint.pads[0];
    assert_eq!(pad.kind, PadKind::NonPlated);
    assert!(near(free.placement.apply(pad.at), Pt::mm(10.0, 15.0)));
    assert!(pad.drill.is_some_and(|d| sized(d.size, 3.0, 3.0)));
}

#[test]
fn a_gerber_set_is_a_four_layer_board() {
    let dir = format!("{}/tests/boards/gerber", env!("CARGO_MANIFEST_DIR"));
    let files: Vec<(String, Vec<u8>)> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                std::fs::read(e.path()).unwrap(),
            )
        })
        .collect();
    let i = read_gerber("k10-all-features-job.gbrjob", files).unwrap();
    let b = &i.design.board;
    assert_eq!(i.name, "k10-all-features");
    assert_eq!(b.copper_layers, 4);
    assert!(b.shapes.iter().any(|s| s.layer == Layer::Outline));
    assert!(!b.tracks.is_empty() || !b.zones.is_empty());
    assert!(b.tracks.iter().any(|t| matches!(t.layer, Layer::Inner(_))) || !b.vias.is_empty());
    println!(
        "{} footprints, {} tracks, {} vias, {} zones, {} shapes, {} warnings",
        b.footprints.len(),
        b.tracks.len(),
        b.vias.len(),
        b.zones.len(),
        b.shapes.len(),
        i.warnings.len()
    );
}
