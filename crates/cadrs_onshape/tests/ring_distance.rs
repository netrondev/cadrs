//! A distance between two circles keeps the sides Onshape measures from (#977).
//!
//! The fixture (`tests/fixtures/ring_distance`) is the Onshape document of the report: "Ring
//! fixed" has concentric circles R10 and R13 with the distance between them 3 mm (the ring's
//! width), "Ring variable" the same with the distance `#w` (3 mm), "Gap" circles R10 and R4
//! 16 mm apart with the distance between them 2 mm.

use cadrs_onshape::raw::RawDocument;
use cadrs_onshape::{Options, import_document};
use cadrs_sketch::{DimensionKind, Sketch};

fn sketch(name: &str) -> Sketch {
    let raw = RawDocument {
        dir: std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ring_distance"),
        id: "bb2383019e8e7f7559fff9a2".into(),
        name: "Ring distance".into(),
    };
    let imported = import_document(&raw, "test", &Options::default());
    imported
        .doc
        .elements
        .iter()
        .flat_map(|e| e.features().iter())
        .find(|f| f.name == name)
        .and_then(|f| Some(f.sketch()?.geometry.clone()))
        .unwrap_or_else(|| panic!("no sketch {name}"))
}

/// The sketch's distance between circles: its far sides, its value and its formula.
fn circle_distance(s: &Sketch) -> ((bool, bool), f64, Option<String>) {
    s.dimensions
        .iter()
        .find_map(|(id, d)| match d.kind {
            DimensionKind::CircleCircle { far_a, far_b, .. } => {
                Some(((far_a, far_b), d.value, s.expression(id).map(String::from)))
            }
            _ => None,
        })
        .expect("a distance between two circles")
}

const NEAR: f64 = 1e-9;

#[test]
fn a_ring_width_stays_the_ring_width() {
    let (far, value, _) = circle_distance(&sketch("Ring fixed"));
    // One circle's near side to the other's far side: 13 − 10, not 10 + 13.
    assert_eq!(far, (false, true));
    assert!((value - (13.0 - 10.0)).abs() < NEAR, "width {value}");
}

#[test]
fn a_ring_width_keeps_its_variable() {
    let (far, value, expr) = circle_distance(&sketch("Ring variable"));
    assert_eq!(far, (false, true));
    assert!((value - 3.0).abs() < NEAR, "width {value}");
    assert_eq!(expr.as_deref(), Some("#w"));
}

#[test]
fn a_gap_between_circles_stays_a_gap() {
    let (far, value, _) = circle_distance(&sketch("Gap"));
    assert_eq!(far, (false, false));
    // Centres 16 apart, radii 10 and 4.
    assert!((value - (16.0 - 10.0 - 4.0)).abs() < NEAR, "gap {value}");
}
