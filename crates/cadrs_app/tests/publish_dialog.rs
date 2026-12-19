//! The Publish product package dialog opens: its widgets spawn without clashing components
//! (a bundle with a component twice only panics when spawned), the price-code notice included.

use bevy::prelude::*;
use cadrs_app::ActiveDocument;
use cadrs_core::Document;
use cadrs_core::samples::gear_cover::DocHistory;
use cadrs_core::samples::with_hole as wh;

#[test]
fn the_publish_dialog_opens_with_a_part_the_cpq_cant_price() {
    let mut doc = Document::new("Configured plate");
    let plate = doc.elements[0].id;
    let mut h = cadrs_core::History::default();
    wh::configured_in(&mut DocHistory(&mut doc, &mut h), plate).unwrap();
    // The plate has no price code: the dialog notes it.
    let parts = cadrs_core::product_package::priced_parts(&doc, plate);
    assert!(parts.iter().any(|p| !p.missing.is_empty()), "{parts:?}");
    let mut world = World::new();
    let mut active = ActiveDocument::new(doc);
    active.active = Some(plate);
    world.insert_resource(active);
    world.insert_resource(cadrs_ui::Theme::default());
    cadrs_app::native_document::open_product_export(&mut world);
    world.flush();
    let mut q = world.query::<&Name>();
    let names: Vec<String> = q.iter(&world).map(|n| n.to_string()).collect();
    assert!(names.iter().any(|n| n == "product-uncoded"), "{names:?}");
    // A notice only: no fields to type codes in.
    assert!(
        !names.iter().any(|n| n.starts_with("product-price-")),
        "{names:?}"
    );
    // No plane named cpq-floor-plane: the dialog says so.
    assert!(names.iter().any(|n| n == "product-no-floor"), "{names:?}");
}
