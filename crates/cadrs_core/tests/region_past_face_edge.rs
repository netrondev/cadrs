//! A region an extrude picked whole stays whole when a face's imprinted edge comes to cut it
//! (#988): a pocket's circle on a face, grown past the face's edge, still cuts all it encloses.

use cadrs_core::FeatureId;
use cadrs_core::document::RegionRef;
use cadrs_sketch::region::{Region, regions};
use cadrs_sketch::{Imprint, ImprintShape, Sketch, SketchOp, Vec2, synthetic_curve};
use std::f64::consts::PI;

/// The face's edge: a circle of radius 13 about the origin.
const FACE: f64 = 13.0;

/// A sketch on the face with circles of the radii `drawn` about `at`.
fn on_face(drawn: &[(Vec2, f64)]) -> Sketch {
    let mut s = Sketch::new();
    s.imprint = vec![Imprint {
        id: synthetic_curve(1, 0),
        shape: ImprintShape::Circle(Vec2::ZERO, FACE),
        link: None,
    }];
    for (center, radius) in drawn {
        SketchOp::AddCircle {
            center: *center,
            radius: *radius,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
    }
    s
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6 * b.abs().max(1.0), "{a} is not {b}");
}

/// The region of `s` with the area `area`.
fn of_area(s: &Sketch, area: f64) -> Region {
    regions(s)
        .into_iter()
        .find(|r| (r.area() - area).abs() < 1e-6 * area)
        .unwrap_or_else(|| panic!("no region of area {area}"))
}

fn disc(r: f64) -> f64 {
    PI * r * r
}

#[test]
fn a_circle_grown_past_the_faces_edge_still_bounds_all_it_encloses() {
    let picked = RegionRef::new(
        FeatureId::new(),
        &of_area(&on_face(&[(Vec2::ZERO, 10.0)]), disc(10.0)),
    );
    for r in [10.0, 12.95, 13.05, 13.5] {
        let now = picked.resolve(&on_face(&[(Vec2::ZERO, r)])).unwrap();
        close(now.area(), disc(r));
        assert!(
            now.holes.is_empty(),
            "radius {r}: {} holes",
            now.holes.len()
        );
    }
}

#[test]
fn the_ring_past_the_faces_edge_picked_alone_stays_the_ring() {
    let s = on_face(&[(Vec2::ZERO, 13.5)]);
    let ring = disc(13.5) - disc(FACE);
    let picked = RegionRef::new(FeatureId::new(), &of_area(&s, ring));
    close(picked.resolve(&s).unwrap().area(), ring);
}

#[test]
fn a_hole_drawn_inside_what_the_circle_encloses_stays_a_hole() {
    // The circle past the face's edge, as picked whole; then a hole drawn inside the face, away
    // from the picked point.
    let picked = RegionRef::new(
        FeatureId::new(),
        &of_area(&on_face(&[(Vec2::ZERO, 10.0)]), disc(10.0)),
    );
    let toward_middle = if picked.seed.length() > 4.0 {
        picked.seed * (-3.0 / picked.seed.length())
    } else {
        Vec2::new(3.0, 0.0)
    };
    let hole_at = picked.seed + toward_middle;
    let s = on_face(&[(Vec2::ZERO, 13.5), (hole_at, 1.0)]);
    close(picked.resolve(&s).unwrap().area(), disc(13.5) - disc(1.0));
    // And a hole drawn round the picked point is a hole, not the region.
    let s = on_face(&[(Vec2::ZERO, 10.0), (picked.seed, 1.0)]);
    close(picked.resolve(&s).unwrap().area(), disc(10.0) - disc(1.0));
}
