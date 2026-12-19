//! Pre-building the "CNC router" sample (`cadrs_core::prebuild`): its combinations, one
//! combination's model and BOM, and the folder a run writes.

use cadrs_core::configuration::{ConfigValues, InputValue};
use cadrs_core::prebuild::{self, Spec};
use cadrs_core::samples::cnc_router as cr;

fn spec(json: &str) -> Spec {
    serde_json::from_str(json).unwrap()
}

#[test]
fn every_option_of_every_input_is_a_combination() {
    let doc = cr::document().unwrap();
    assert_eq!(prebuild::product_tab(&doc), Some(cr::ROUTER));
    let cfg = &doc.element(cr::ROUTER).unwrap().configuration;
    let choices = prebuild::choices(cfg, &Spec::default());
    let sizes: Vec<usize> = choices.iter().map(|c| c.options.len()).collect();
    assert_eq!(sizes, [3, 3, 3, 2]);
    let all = prebuild::combinations(cfg, &choices, 1000, &|_| true).unwrap();
    assert_eq!(all.len(), 54);
    assert_eq!(all[0].key(), "0-0-0-0");
    assert_eq!(all[53].key(), "2-2-2-1");
    // A rule drops what it forbids; the limit refuses a run too large.
    let no_changer = |v: &ConfigValues| v.get(cr::TOOL_CHANGER) != Some(&InputValue::Checked(true));
    assert_eq!(
        prebuild::combinations(cfg, &choices, 1000, &no_changer)
            .unwrap()
            .len(),
        27
    );
    assert!(prebuild::combinations(cfg, &choices, 50, &|_| true).is_err());
}

#[test]
fn a_spec_names_combinations_by_their_options() {
    let doc = cr::document().unwrap();
    let cfg = &doc.element(cr::ROUTER).unwrap().configuration;
    let s = spec(r#"{"combinations": [{"Table": "1200 × 2400", "Toolchanger": true}, {}]}"#);
    let choices = prebuild::choices(cfg, &s);
    let listed = prebuild::listed(cfg, &choices, &s).unwrap();
    assert_eq!(
        listed.iter().map(|c| c.key()).collect::<Vec<_>>(),
        ["2-0-0-1", "0-0-0-0"]
    );
    let bad = spec(r#"{"combinations": [{"Table": "9 × 9"}]}"#);
    assert!(prebuild::listed(cfg, &choices, &bad).is_err());
}

#[test]
fn a_run_writes_a_model_and_a_bom_per_combination() {
    let doc = cr::document().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let s = spec(
        r#"{"combinations": [{}, {"Table": "1200 × 2400", "Spindle": "4.5 kW", "Axes": "5-axis", "Toolchanger": true}]}"#,
    );
    let outcomes = prebuild::write_all(
        &doc,
        cr::ROUTER,
        &s,
        1000,
        &|_| true,
        dir.path(),
        &mut |_, _, _| {},
    )
    .unwrap();
    assert!(
        outcomes.iter().all(|o| o.ok),
        "{:?}",
        outcomes.iter().map(|o| &o.message).collect::<Vec<_>>()
    );
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.path().join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["tab"], "CNC router");
    assert_eq!(manifest["inputs"][0]["options"][2], "1200 × 2400");
    let big = &manifest["combinations"][1];
    assert_eq!(big["key"], "2-2-2-1");
    assert_eq!(big["part_number"], "CR-1224");
    // The big router has more parts on it: 8 planks, the trunnion and the tool rack.
    let meshes = |key: &str| {
        let bytes = std::fs::read(dir.path().join(key).join("model.glb")).unwrap();
        cadrs_core::glb::read(&bytes).unwrap()
    };
    let (small, large) = (meshes("0-0-0-0"), meshes("2-2-2-1"));
    assert!(
        large.len() > small.len(),
        "{} vs {}",
        large.len(),
        small.len()
    );
    let bom: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.path().join("2-2-2-1/bom.json")).unwrap())
            .unwrap();
    let names: Vec<&str> = bom["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["cells"][3].as_str().unwrap())
        .collect();
    assert!(names.contains(&"Tool rack"), "{names:?}");
    assert!(names.contains(&"Platter"), "{names:?}");
}
