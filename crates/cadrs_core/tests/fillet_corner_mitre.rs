//! Issue #934: a plate with a leaning rib that starts at the plate's front top edge, the rib's
//! sides drafted 4°, an R30 round under the rib (between its lower face and the plate's front)
//! and then one r5 fillet of, on each side, the edge between the rib's side and the plate's top
//! and the edge between the rib's side and the plate's front. The two meet at the plate's convex
//! front top edge: each r5 stopped there in a flat face, with a notch between them. The fixture
//! is the reporter's document (`tests/fixtures/issue934_fillet_corner_mitre.ron`) with the r5's
//! two picks below the top moved to the rib's side: the R30 now ends on the side's plane, as
//! Onshape's does, and no longer leaves the flat end face those picks were on. The kernel's own
//! test builds the same part (`cadrs_kernel`'s `tests/issue_reports.rs`).

use cadrs_kernel::SurfaceKind;

#[test]
fn two_rounds_meeting_at_a_convex_edge_mitre() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/issue934_fillet_corner_mitre.ron"
    );
    let doc = cadrs_core::Store::load_path(std::path::Path::new(path))
        .unwrap()
        .document;
    let studio = doc
        .elements
        .iter()
        .find(|e| !e.features().is_empty())
        .unwrap();
    let features = studio.active_features();
    assert_eq!(features.last().unwrap().name, "R5 sides and corners");
    let before = cadrs_core::rebuild::build(&features[..features.len() - 1]);
    let after = cadrs_core::rebuild::build(&features);
    assert!(after.errors.is_empty(), "{:?}", after.errors);
    assert_eq!((before.parts.len(), after.parts.len()), (1, 1));

    // The r5 adds its four rounds and no flat face: no end faces where the rounds meet.
    let count = |b: &cadrs_core::rebuild::Build, kind| {
        let faces = &b.parts[0].solid.faces;
        faces.iter().filter(|f| f.kind == Some(kind)).count()
    };
    assert_eq!(
        count(&after, SurfaceKind::Plane),
        count(&before, SurfaceKind::Plane)
    );
    assert_eq!(
        count(&after, SurfaceKind::Cylinder),
        count(&before, SurfaceKind::Cylinder) + 4
    );
    // The rounds' areas as Onshape has them (81.75 mm² along the top, 29.10 mm² down the front).
    let mut rounds: Vec<f64> = after.parts[0]
        .solid
        .faces
        .iter()
        .filter(|f| f.kind == Some(SurfaceKind::Cylinder) && f.radius == Some(5.0))
        .filter_map(|f| f.area)
        .collect();
    rounds.sort_by(f64::total_cmp);
    assert_eq!(rounds.len(), 4, "{rounds:?}");
    for (got, want) in rounds.iter().zip([29.10, 29.10, 81.75, 81.75]) {
        assert!((got - want).abs() < 0.03, "rounds of {rounds:?} mm²");
    }
}
