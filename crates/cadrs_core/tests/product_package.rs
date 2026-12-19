use cadrs_core::configuration::{ConfigInput, ValueKind};
use cadrs_core::product_package::{self, Kind};
use cadrs_core::{Document, DocumentMeta, Store, native};

#[test]
fn package_lists_inputs_and_carries_the_model() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::new(temp.path().join("store"));
    let mut doc = Document::new("Tables");
    let studio = doc.elements[0].id;
    // Unconfigured: no inputs, one combination.
    assert!(
        product_package::manifest(&doc, studio)
            .unwrap()
            .inputs
            .is_empty()
    );
    assert!(product_package::manifest(&doc, cadrs_core::ElementId::from_u128(7)).is_err());
    let top = ConfigInput::list("Top", &["Oak", "Birch"]);
    let rows = top.row_names();
    let config = doc.elements[0].configuration_mut().unwrap();
    config.inputs.push(top);
    config
        .inputs
        .push(ConfigInput::value("Length", ValueKind::Length, 1200.0));
    config.inputs.push(ConfigInput::checkbox("Shelf", true));
    let meta = DocumentMeta::new("author", 100);
    store.create(&doc, &meta).unwrap();
    assert_eq!(product_package::studios(&doc).len(), 1);

    let bytes = product_package::pack(&doc, &meta, &store, studio, &[]).unwrap();
    let package = product_package::unpack(&bytes).unwrap();
    let m = &package.manifest;
    assert_eq!((m.format.as_str(), m.version), ("cadrs-product", 1));
    assert_eq!(m.studio.id, studio.to_string());
    assert_eq!(m.inputs.len(), 3);
    match &m.inputs[0].kind {
        Kind::List { options, default } => {
            let names: Vec<_> = options.iter().map(|o| o.name.clone()).collect();
            assert_eq!(names, rows);
            assert_eq!(*default, options[0].id);
        }
        k => panic!("{k:?}"),
    }
    match &m.inputs[1].kind {
        Kind::Value {
            unit,
            default,
            limits,
            ..
        } => {
            assert_eq!((unit.as_str(), *default), ("mm", 1200.0));
            assert_eq!(*limits, Default::default());
        }
        k => panic!("{k:?}"),
    }
    assert_eq!(m.inputs[2].kind, Kind::Checkbox { default: true });
    assert!(package.preview.is_some());
    let model = native::unpack(&package.model).unwrap();
    assert_eq!(model.file.document.id, doc.id);

    // The JSON a PHP or TypeScript reader sees.
    let json: serde_json::Value =
        serde_json::from_slice(&serde_json::to_vec(&package.manifest).unwrap()).unwrap();
    assert_eq!(json["inputs"][1]["type"], "value");
    assert_eq!(json["inputs"][1]["limits"]["min"], serde_json::Value::Null);
    assert_eq!(json["inputs"][0]["options"][1]["name"], "Birch");
    assert_eq!(json["rules"], serde_json::json!([]));
}

#[test]
fn newer_or_foreign_packages_are_refused() {
    assert!(product_package::unpack(b"not a zip").is_err());
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("product.json", zip::write::SimpleFileOptions::default())
        .unwrap();
    std::io::Write::write_all(
        &mut zip,
        br#"{"format":"cadrs-product","version":99,"name":"","generator":"","document":{"id":"","name":""},"studio":{"id":"","name":""},"inputs":[]}"#,
    )
    .unwrap();
    let bytes = zip.finish().unwrap().into_inner();
    let err = product_package::unpack(&bytes).err().unwrap();
    assert!(err.contains("newer"), "{err}");
}

/// The plate of `samples::with_hole` (60 × 40 with a Ø16 hole) with a "Size" List setting its
/// depth (Thin 10 mm, Thick 20 mm) and a "Marked" Checkbox: four combinations.
#[cfg(feature = "brep")]
#[test]
fn every_combination_is_prebuilt_with_its_model_and_bom() {
    use cadrs_core::configuration::{
        CellValue, ConfigureParameter, EditConfiguration, InputValue, ParamTarget,
    };
    use cadrs_core::samples::gear_cover::DocHistory;
    use cadrs_core::samples::with_hole::{self as wh, HOLE_VOLUME, PLATE};

    let mut doc = Document::new("Plates");
    let el = doc.elements[0].id;
    let mut h = cadrs_core::History::default();
    wh::build_in(&mut DocHistory(&mut doc, &mut h), el).unwrap();
    let mut config = doc.element(el).unwrap().configuration.clone();
    config
        .inputs
        .push(ConfigInput::list("Size", &["Thin", "Thick"]));
    config.inputs.push(ConfigInput::checkbox("Marked", false));
    let size = config.inputs[0].id;
    let edit = |doc: &mut Document, h: &mut cadrs_core::History, c| {
        h.execute(
            doc,
            &EditConfiguration {
                element: el,
                configuration: c,
                label: "Edit configuration".into(),
            },
        )
        .unwrap();
    };
    edit(&mut doc, &mut h, config);
    h.execute(
        &mut doc,
        &ConfigureParameter {
            element: el,
            input: size,
            target: ParamTarget::Field {
                feature: PLATE,
                label: "Depth".into(),
                occurrence: 0,
            },
            name: None,
        },
    )
    .unwrap();
    let mut config = doc.element(el).unwrap().configuration.clone();
    config.input_mut(size).unwrap().params[0].values[1] = CellValue::Expr("20 mm".into());
    edit(&mut doc, &mut h, config);

    let combos = product_package::combinations(&doc.element(el).unwrap().configuration).unwrap();
    assert_eq!(combos.len(), 4);
    let mut r = cadrs_core::rebuild::Rebuilder::new();
    let built = product_package::prebuild(&mut r, &doc, el, &combos).unwrap();
    let area = 60.0 * 40.0;
    let volumes: Vec<f64> = built
        .iter()
        .map(|b| b.combination.bom.iter().filter_map(|row| row.volume).sum())
        .collect();
    for (v, want) in volumes.iter().zip([10.0, 10.0, 20.0, 20.0]) {
        assert!(
            (v - (area * want - HOLE_VOLUME)).abs() < 1e-3,
            "{volumes:?}"
        );
    }
    assert!(cadrs_core::glb::read(&built[0].glb).is_ok());
    // Each node names its part, as the BOM row does, the same in every combination.
    let ids = node_ids(&built[0].glb);
    assert_eq!(ids.len(), 1);
    assert_eq!(built[0].combination.bom[0].parts, ids);
    assert_eq!(node_ids(&built[3].glb), ids);
    let thick = &built[2].combination;
    let InputValue::Row(row) = combos[2].get(size).unwrap().clone() else {
        panic!()
    };
    assert_eq!(thick.values[&size.to_string()], row.to_string());

    let temp = tempfile::tempdir().unwrap();
    let store = Store::new(temp.path().join("store"));
    let meta = DocumentMeta::new("author", 100);
    store.create(&doc, &meta).unwrap();
    let bytes = product_package::pack(&doc, &meta, &store, el, &built).unwrap();
    let package = product_package::unpack(&bytes).unwrap();
    assert_eq!(package.manifest.combinations.len(), 4);
    assert_eq!(package.models.len(), 4);
    assert_eq!(
        package.manifest.combinations[3].model,
        "combinations/c004/model.glb"
    );
    // The CPQ finds each model at combinations/<key>/model.glb and prices by its bom.json.
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    for c in &package.manifest.combinations {
        assert!(
            zip.by_name(&format!("combinations/{}/model.glb", c.key))
                .is_ok()
        );
        let bom: serde_json::Value = {
            let mut f = zip
                .by_name(&format!("combinations/{}/bom.json", c.key))
                .unwrap();
            let mut s = String::new();
            std::io::Read::read_to_string(&mut f, &mut s).unwrap();
            serde_json::from_str(&s).unwrap()
        };
        let row = &bom["rows"][0];
        assert_eq!(row["quantity"], 1);
        let id = row["parts"][0].as_str().unwrap();
        assert!(bom["parts"][id]["properties"]["Name"].is_string(), "{bom}");
    }
}

/// The `extras.partId` of each node of a GLB.
#[allow(dead_code)]
fn node_ids(glb: &[u8]) -> Vec<String> {
    let len = u32::from_le_bytes(glb[12..16].try_into().unwrap()) as usize;
    let json: serde_json::Value = serde_json::from_slice(&glb[20..20 + len]).unwrap();
    json["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["extras"]["partId"].as_str().map(str::to_string))
        .collect()
}

/// A Value's limits and the rules reach `product.json`; a whole-number range is pre-built at
/// each of its numbers, and a combination a rule refuses is not built.
#[test]
fn limits_and_rules_reach_the_package_and_rules_drop_combinations() {
    use cadrs_core::configuration::{ConfigRule, Effect, ValueLimits};
    let mut doc = Document::new("Tables");
    let studio = doc.elements[0].id;
    let top = ConfigInput::list("Top", &["Oak", "Glass"]);
    let (top_id, glass) = (top.id, top.row_names()[1].clone());
    let mut legs = ConfigInput::value("Legs", ValueKind::Number, 4.0);
    if let cadrs_core::configuration::InputKind::Value { limits, .. } = &mut legs.kind {
        *limits = ValueLimits {
            min: Some(3.0),
            max: Some(6.0),
            allowed: Vec::new(),
            whole: true,
        };
    }
    let legs_id = legs.id;
    let config = doc.elements[0].configuration_mut().unwrap();
    config.inputs.push(top);
    config.inputs.push(legs);
    let units = cadrs_sketch::units::Units::default();
    let (when, then) = config
        .parse_rule(&format!("if Top = {glass} then Legs: 4; 6"), &units)
        .unwrap();
    config.rules.push(ConfigRule {
        name: "Glass legs".into(),
        enabled: true,
        when,
        then,
    });
    assert!(matches!(config.rules[0].then, Effect::Limit { .. }));

    let m = product_package::manifest(&doc, studio).unwrap();
    let json = serde_json::to_value(&m).unwrap();
    let legs_json = &json["inputs"][1];
    assert_eq!(legs_json["limits"]["min"], 3.0);
    assert_eq!(legs_json["limits"]["max"], 6.0);
    assert_eq!(legs_json["limits"]["whole"], true);
    assert_eq!(legs_json["step"], 1.0);
    let rule = &json["rules"][0];
    assert_eq!(rule["name"], "Glass legs");
    assert_eq!(rule["when"]["input"], top_id.to_string());
    assert_eq!(rule["when"]["op"], "=");
    let glass_id = match &m.inputs[0].kind {
        Kind::List { options, .. } => options[1].id.clone(),
        k => panic!("{k:?}"),
    };
    assert_eq!(rule["when"]["value"], glass_id);
    assert_eq!(rule["then"]["restrict"], legs_id.to_string());
    assert_eq!(rule["then"]["allowed"], serde_json::json!([4.0, 6.0]));

    // Oak: 3, 4, 5, 6 legs; Glass: 4 and 6 only.
    let combos = product_package::combinations(&doc.elements[0].configuration).unwrap();
    assert_eq!(combos.len(), 6);
}

/// An assembly's exploded view goes into the package as steps on the GLB's nodes, in metres
/// with +Y up, each instance's nodes named by the instance.
#[cfg(feature = "brep")]
#[test]
fn an_exploded_view_reaches_the_package() {
    use cadrs_core::assembly::explode::{
        ExplodeMotion, ExplodeStep, ExplodedView, ExplodedViewId, SetExplodedView,
    };
    use cadrs_core::samples::flange as fl;
    let mut doc = fl::document().unwrap();
    let mut h = cadrs_core::History::default();
    let mut v = ExplodedView::new(ExplodedViewId::from_u128(0x850_1), "Exploded view 1");
    v.steps.push(ExplodeStep {
        instances: vec![fl::SCREW],
        motion: ExplodeMotion::Translate {
            direction: [0.0, 0.0, 1.0],
            distance: 100.0,
        },
    });
    v.steps.push(ExplodeStep {
        instances: vec![fl::SCREW],
        motion: ExplodeMotion::Rotate {
            point: [0.0, 0.0, 100.0],
            axis: [1.0, 0.0, 0.0],
            angle: std::f64::consts::FRAC_PI_2,
        },
    });
    h.execute(
        &mut doc,
        &SetExplodedView {
            element: fl::ASSEMBLY,
            view: v,
        },
    )
    .unwrap();
    doc.element_mut(fl::ASSEMBLY)
        .unwrap()
        .configuration
        .inputs
        .push(ConfigInput::checkbox("Painted", false));
    let el = doc.element(fl::ASSEMBLY).unwrap();
    let combos = product_package::combinations(&el.configuration).unwrap();
    assert_eq!(combos.len(), 2);
    let mut r = cadrs_core::rebuild::Rebuilder::new();
    let built = product_package::prebuild(&mut r, &doc, fl::ASSEMBLY, &combos).unwrap();
    let c = &built[0].combination;
    assert_eq!(c.bom.len(), 2, "{:?}", c.bom);
    let ids = node_ids(&built[0].glb);
    assert_eq!(ids.len(), 2);
    assert_eq!(c.explode.len(), 2);
    // bom.json carries it too, for the CPQ page's viewer.
    let bom = product_package::bom_file(&doc, fl::ASSEMBLY, c);
    let steps = bom["explode"].as_array().unwrap();
    assert_eq!(steps.len(), 2);
    // A turn: point in metres with +Y up, axis likewise, angle in radians.
    let turn = &steps[1]["rotate"];
    assert_eq!(steps[1]["order"], 2);
    assert!(
        (turn["point"][1].as_f64().unwrap() - 0.1).abs() < 1e-12,
        "{turn}"
    );
    assert_eq!(turn["axis"][0], 1.0);
    assert!((turn["angle"].as_f64().unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    let step = &c.explode[0];
    assert_eq!(step.order, 1);
    assert_eq!(step.parts.len(), 1);
    assert!(ids.contains(&step.parts[0]));
    // The Top plane's +Z is GLB's +Y; 100 mm is 0.1 m.
    assert_eq!(step.direction, Some([0.0, 1.0, -0.0]));
    assert!((step.distance.unwrap() - 0.1).abs() < 1e-12);
}

/// #850 in the package: a Material and an Appearance column give each combination's parts their
/// material, mass and colour, and a combined "Price code for CPQ" (`PLT-{Material}`) is read for
/// each combination.
#[cfg(feature = "brep")]
#[test]
fn configured_materials_appearances_and_properties_reach_the_package() {
    use cadrs_core::configuration::{
        CellValue, ConfigureParameter, EditConfiguration, ParamTarget,
    };
    use cadrs_core::properties::{
        AddPropertyDefinition, PropertyKey, PropertyKind, PropertyOwner, PropertyValue,
        SetProperties,
    };
    use cadrs_core::samples::gear_cover::DocHistory;
    use cadrs_core::samples::with_hole::{self as wh, PLATE_PART};

    let mut doc = Document::new("Plates");
    let el = doc.elements[0].id;
    let mut h = cadrs_core::History::default();
    wh::build_in(&mut DocHistory(&mut doc, &mut h), el).unwrap();
    let price = AddPropertyDefinition::id_in(&doc);
    h.execute(
        &mut doc,
        &AddPropertyDefinition {
            name: "Price code for CPQ".into(),
            kind: PropertyKind::Text,
        },
    )
    .unwrap();
    h.execute(
        &mut doc,
        &SetProperties {
            owners: vec![PropertyOwner::Part {
                element: el,
                part: PLATE_PART,
            }],
            values: vec![(
                PropertyKey::Custom(price),
                PropertyValue::Text("PLT-{Material}".into()),
            )],
            label: "Set".into(),
        },
    )
    .unwrap();
    let mut config = doc.element(el).unwrap().configuration.clone();
    config
        .inputs
        .push(ConfigInput::list("Finish", &["Plastic", "Metal"]));
    let finish = config.inputs[0].id;
    let edit = |doc: &mut Document, h: &mut cadrs_core::History, c| {
        h.execute(
            doc,
            &EditConfiguration {
                element: el,
                configuration: c,
                label: "Edit configuration".into(),
            },
        )
        .unwrap();
    };
    edit(&mut doc, &mut h, config);
    for key in [PropertyKey::Material, PropertyKey::Appearance] {
        h.execute(
            &mut doc,
            &ConfigureParameter {
                element: el,
                input: finish,
                target: ParamTarget::Property {
                    part: PLATE_PART,
                    key,
                },
                name: None,
            },
        )
        .unwrap();
    }
    let mut config = doc.element(el).unwrap().configuration.clone();
    let i = config.input_mut(finish).unwrap();
    i.params[0].values = vec![
        CellValue::Expr("ABS".into()),
        CellValue::Expr("Aluminum - 1060".into()),
    ];
    i.params[1].values = vec![
        CellValue::Expr("#FF0000".into()),
        CellValue::Expr("#0000FF 50%".into()),
    ];
    edit(&mut doc, &mut h, config);

    let combos = product_package::combinations(&doc.element(el).unwrap().configuration).unwrap();
    let mut r = cadrs_core::rebuild::Rebuilder::new();
    let built = product_package::prebuild(&mut r, &doc, el, &combos).unwrap();
    let rows: Vec<_> = built.iter().map(|b| b.combination.bom[0].clone()).collect();
    assert_eq!(rows[0].material.as_deref(), Some("ABS"));
    assert_eq!(rows[1].material.as_deref(), Some("Aluminum - 1060"));
    assert_eq!(rows[0].appearance.as_deref(), Some("#FF0000"));
    assert_eq!(rows[1].appearance.as_deref(), Some("#0000FF 50%"));
    // Same volume, so the masses differ by the densities alone.
    let (m0, m1) = (rows[0].mass.unwrap(), rows[1].mass.unwrap());
    assert!(m1 > 2.0 * m0, "{m0} {m1}");
    let code = |k: usize| {
        let c = &built[k].combination;
        c.parts[&c.bom[0].parts[0]].properties["Price code for CPQ"].clone()
    };
    assert_eq!(code(0), "PLT-ABS");
    assert_eq!(code(1), "PLT-Aluminum - 1060");
    // Area m²: the 60 × 40 top less the Ø16 hole.
    let area = |k: usize| {
        let c = &built[k].combination;
        c.parts[&c.bom[0].parts[0]].properties[product_package::AREA].clone()
    };
    let want = (60.0 * 40.0 - std::f64::consts::PI * 64.0) / 1e6;
    assert!(
        (area(0).parse::<f64>().unwrap() - want).abs() < 1e-6,
        "{}",
        area(0)
    );
    let c = &built[0].combination;
    assert_eq!(
        c.parts[&c.bom[0].parts[0]].properties[product_package::LENGTH],
        "0.06"
    );

    // A typed Area m² is kept.
    let typed = AddPropertyDefinition::id_in(&doc);
    h.execute(
        &mut doc,
        &AddPropertyDefinition {
            name: product_package::AREA.into(),
            kind: PropertyKind::Number,
        },
    )
    .unwrap();
    h.execute(
        &mut doc,
        &SetProperties {
            owners: vec![PropertyOwner::Part {
                element: el,
                part: PLATE_PART,
            }],
            values: vec![(
                PropertyKey::Custom(typed),
                PropertyValue::Text("1.5".into()),
            )],
            label: "Set".into(),
        },
    )
    .unwrap();
    let c = &product_package::prebuild(&mut r, &doc, el, &combos[..1]).unwrap()[0].combination;
    assert_eq!(
        c.parts[&c.bom[0].parts[0]].properties[product_package::AREA],
        "1.5"
    );
}

/// Publish product package notes parts without a "Price code for CPQ": the parts are listed once
/// each (an instance by its source part), and setting codes adds the property when the document
/// has none, in one undo step.
#[test]
fn price_codes_are_listed_and_set_adding_the_property() {
    use cadrs_core::properties::{self as pr, PropertyOwner};
    use cadrs_core::samples::flange as fl;
    let mut doc = fl::document().unwrap();
    assert!(product_package::price_code_key(&doc).is_none());
    let parts = product_package::priced_parts(&doc, fl::ASSEMBLY);
    assert!(!parts.is_empty());
    assert!(parts.iter().all(|p| p.code.is_empty()), "{parts:?}");
    // No code or part number yet: each is flagged (the studio has no combinations).
    assert!(parts.iter().all(|p| p.gaps == [String::new()]), "{parts:?}");
    let mut owners: Vec<PropertyOwner> = parts.iter().map(|p| p.owner).collect();
    owners.dedup();
    assert_eq!(owners.len(), parts.len());

    let mut h = cadrs_core::History::default();
    let codes: Vec<(PropertyOwner, String)> = parts
        .iter()
        .enumerate()
        .map(|(k, p)| (p.owner, format!(" P-{k} ")))
        .collect();
    h.execute(&mut doc, &product_package::SetPriceCodes { codes })
        .unwrap();
    let key = product_package::price_code_key(&doc).unwrap();
    let again = product_package::priced_parts(&doc, fl::ASSEMBLY);
    assert!(again.iter().all(|p| p.gaps.is_empty()), "{again:?}");
    assert!(again.iter().all(|p| p.missing.is_empty()), "{again:?}");
    for (k, p) in again.iter().enumerate() {
        assert_eq!(p.code, format!("P-{k}"));
        assert_eq!(pr::typed(&doc, p.owner, key, None), format!("P-{k}"));
    }
    h.undo(&mut doc).unwrap();
    assert!(product_package::price_code_key(&doc).is_none());
}

/// A dimension List and a separate Material List are pre-built in every pairing: 2 × 2.
#[cfg(feature = "brep")]
#[test]
fn dimension_and_material_lists_are_combined() {
    use cadrs_core::configuration::{
        self as cfg, CellValue, ConfigureParameter, EditConfiguration, ParamTarget,
    };
    use cadrs_core::properties::PropertyKey;
    use cadrs_core::samples::gear_cover::DocHistory;
    use cadrs_core::samples::with_hole::{self as wh, PLATE_PART};

    let mut doc = Document::new("Plates");
    let el = doc.elements[0].id;
    let mut h = cadrs_core::History::default();
    wh::build_in(&mut DocHistory(&mut doc, &mut h), el).unwrap();
    let units = doc.units;
    let target = {
        let e = doc.element(el).unwrap();
        e.features()
            .iter()
            .flat_map(|f| cfg::configurable(f))
            .find(|t| matches!(t, ParamTarget::Field { .. }) && cfg::exposable(e, t, &units))
            .unwrap()
    };
    let mut config = doc.element(el).unwrap().configuration.clone();
    config
        .inputs
        .push(ConfigInput::list("Size", &["Small", "Large"]));
    config
        .inputs
        .push(ConfigInput::list("Finish", &["Plastic", "Metal"]));
    let (size, finish) = (config.inputs[0].id, config.inputs[1].id);
    let edit = |doc: &mut Document, h: &mut cadrs_core::History, c| {
        h.execute(
            doc,
            &EditConfiguration {
                element: el,
                configuration: c,
                label: "Edit configuration".into(),
            },
        )
        .unwrap();
    };
    edit(&mut doc, &mut h, config);
    for (input, target) in [
        (size, target.clone()),
        (
            finish,
            ParamTarget::Property {
                part: PLATE_PART,
                key: PropertyKey::Material,
            },
        ),
    ] {
        h.execute(
            &mut doc,
            &ConfigureParameter {
                element: el,
                input,
                target,
                name: None,
            },
        )
        .unwrap();
    }
    let mut config = doc.element(el).unwrap().configuration.clone();
    let now = match &config.input(size).unwrap().params[0].values[0] {
        CellValue::Expr(e) => units
            .eval(
                e,
                target
                    .quantity(doc.element(el).unwrap().features())
                    .unwrap(),
            )
            .unwrap(),
        _ => unreachable!(),
    };
    config.input_mut(size).unwrap().params[0].values[1] =
        CellValue::Expr(format!("{} mm", now * 1.5));
    config.input_mut(finish).unwrap().params[0].values = vec![
        CellValue::Expr("ABS".into()),
        CellValue::Expr("Aluminum - 1060".into()),
    ];
    edit(&mut doc, &mut h, config);

    let combos = product_package::combinations(&doc.element(el).unwrap().configuration).unwrap();
    assert_eq!(combos.len(), 4);
    let mut r = cadrs_core::rebuild::Rebuilder::new();
    let built = product_package::prebuild(&mut r, &doc, el, &combos).unwrap();
    assert_eq!(built.len(), 4);
    let mut seen: Vec<(String, String, Option<String>)> = built
        .iter()
        .map(|b| {
            let c = &b.combination;
            (
                c.values[&size.to_string()].to_string(),
                c.values[&finish.to_string()].to_string(),
                c.bom[0].material.clone(),
            )
        })
        .collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 4, "{seen:?}");
}

/// Markku's case: a List of two rows (each a material and an appearance) and a dimension
/// exposed as a Value input with three allowed values: 2 × 3 = 6 models, each different.
#[cfg(feature = "brep")]
#[test]
fn a_finish_list_and_an_allowed_values_dimension_give_every_pairing() {
    use cadrs_core::configuration::{
        self as cfg, CellValue, ConfigureParameter, ConnectValue, EditConfiguration, ParamTarget,
        ValueLimits,
    };
    use cadrs_core::properties::PropertyKey;
    use cadrs_core::samples::gear_cover::DocHistory;
    use cadrs_core::samples::with_hole::{self as wh, PLATE_PART};

    let mut doc = Document::new("Plates");
    let el = doc.elements[0].id;
    let mut h = cadrs_core::History::default();
    wh::build_in(&mut DocHistory(&mut doc, &mut h), el).unwrap();
    let units = doc.units;
    let (target, now) = {
        let e = doc.element(el).unwrap();
        let t = e
            .features()
            .iter()
            .flat_map(|f| cfg::configurable(f))
            .find(|t| matches!(t, ParamTarget::Field { .. }) && cfg::exposable(e, t, &units))
            .unwrap();
        let q = t.quantity(e.features()).unwrap();
        let Some(CellValue::Expr(x)) = cfg::current_in(&t, &doc, e) else {
            unreachable!()
        };
        (t, units.eval(&x, q).unwrap())
    };
    let mut config = doc.element(el).unwrap().configuration.clone();
    config
        .inputs
        .push(ConfigInput::list("Finish", &["Plastic", "Metal"]));
    let mut width = ConfigInput::value("Width", ValueKind::Length, now);
    if let cadrs_core::configuration::InputKind::Value { limits, .. } = &mut width.kind {
        *limits = ValueLimits {
            allowed: vec![now, now * 1.5, now * 2.0],
            ..ValueLimits::default()
        };
    }
    config.inputs.push(width);
    let (finish, width) = (config.inputs[0].id, config.inputs[1].id);
    let edit = |doc: &mut Document, h: &mut cadrs_core::History, c| {
        h.execute(
            doc,
            &EditConfiguration {
                element: el,
                configuration: c,
                label: "Edit configuration".into(),
            },
        )
        .unwrap();
    };
    edit(&mut doc, &mut h, config);
    h.execute(
        &mut doc,
        &ConnectValue {
            element: el,
            input: width,
            target,
        },
    )
    .unwrap();
    for key in [PropertyKey::Material, PropertyKey::Appearance] {
        h.execute(
            &mut doc,
            &ConfigureParameter {
                element: el,
                input: finish,
                target: ParamTarget::Property {
                    part: PLATE_PART,
                    key,
                },
                name: None,
            },
        )
        .unwrap();
    }
    let mut config = doc.element(el).unwrap().configuration.clone();
    let i = config.input_mut(finish).unwrap();
    i.params[0].values = vec![
        CellValue::Expr("ABS".into()),
        CellValue::Expr("Aluminum - 1060".into()),
    ];
    i.params[1].values = vec![
        CellValue::Expr("#D63031".into()),
        CellValue::Expr("#0984E3".into()),
    ];
    edit(&mut doc, &mut h, config);

    let combos = product_package::combinations(&doc.element(el).unwrap().configuration).unwrap();
    assert_eq!(combos.len(), 6);
    let mut r = cadrs_core::rebuild::Rebuilder::new();
    let built = product_package::prebuild(&mut r, &doc, el, &combos).unwrap();
    let mut seen: Vec<String> = built
        .iter()
        .map(|b| {
            let c = &b.combination;
            let row = &c.bom[0];
            format!(
                "{} {:?} {:?} {:.6}",
                c.values[&width.to_string()],
                row.material,
                row.appearance,
                row.mass.unwrap()
            )
        })
        .collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 6, "{seen:?}");
    // Each width gives its own mass: the dimension reaches the model.
    let masses: std::collections::BTreeSet<String> = built
        .iter()
        .filter(|b| b.combination.bom[0].material.as_deref() == Some("ABS"))
        .map(|b| format!("{:.6}", b.combination.bom[0].mass.unwrap()))
        .collect();
    assert_eq!(masses.len(), 3, "{masses:?}");
    // No price code or part number anywhere: publishing names each combination's part.
    let gaps = product_package::unpriced(doc.element(el).unwrap(), &built);
    assert_eq!(gaps.len(), 6, "{gaps:?}");
    assert!(gaps[0].starts_with("Finish Plastic, Width "), "{gaps:?}");
    // The publish dialog shows the same before publishing.
    let parts = product_package::priced_parts(&doc, el);
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].gaps.len(), 6, "{:?}", parts[0].gaps);
}

/// An Assembly with no configuration publishes as one combination, its standard content screw
/// in the GLB and the BOM with the library's part number.
#[test]
fn an_unconfigured_assembly_publishes_its_standard_content() {
    use cadrs_core::assembly::standard::{
        Stacking, StandardPart, StandardSpec, plan_insert, site_of_edge,
    };
    use cadrs_core::assembly::{self, structure::occurrences};
    use cadrs_core::samples::flange as fl;
    use std::collections::HashMap;

    let mut doc = fl::document().unwrap();
    let mut h = cadrs_core::History::default();
    let model = doc
        .element(fl::ASSEMBLY)
        .unwrap()
        .assembly_model()
        .unwrap()
        .clone();
    let mut builds = HashMap::new();
    for o in occurrences(&doc, &model) {
        builds.entry(o.element).or_insert_with(|| {
            cadrs_core::rebuild::build(doc.element(o.element).unwrap().features())
        });
    }
    let solids = assembly::occurrence_solids(&doc, &model, |e| builds.get(&e).cloned());
    let flange = solids[&fl::FLANGE].clone();
    let site = flange
        .edges
        .iter()
        .filter(|e| e.circle.is_some())
        .find_map(|e| site_of_edge(&flange, fl::FLANGE, &e.name))
        .unwrap();
    let mut spec =
        StandardSpec::new("ANSI inch", "Bolts & screws", "Hex bolts", "Hex cap screw").unwrap();
    spec.size = "1/4-28".into();
    spec.normalize();
    let part = StandardPart::new(&spec).unwrap();
    let number = part.part_number.clone();
    let cmd = plan_insert(
        &doc,
        fl::ASSEMBLY,
        part,
        &[site],
        false,
        Stacking::Plain,
        &solids,
    )
    .unwrap();
    h.execute(&mut doc, &cmd).unwrap();
    let screw = cmd.inserts[0].instance.to_string();

    let el = doc.element(fl::ASSEMBLY).unwrap();
    assert!(el.configuration().is_none());
    assert!(
        product_package::manifest(&doc, fl::ASSEMBLY)
            .unwrap()
            .inputs
            .is_empty()
    );
    let combos = product_package::combinations(&el.configuration).unwrap();
    assert_eq!(combos.len(), 1);
    let mut r = cadrs_core::rebuild::Rebuilder::new();
    let built = product_package::prebuild(&mut r, &doc, fl::ASSEMBLY, &combos).unwrap();
    let c = &built[0].combination;
    assert!(
        node_ids(&built[0].glb).contains(&screw),
        "{:?}",
        node_ids(&built[0].glb)
    );
    let row = c.bom.iter().find(|r| r.parts == [screw.clone()]).unwrap();
    assert_eq!(row.part_number.as_deref(), Some(number.as_str()));
    assert!(row.description.is_some());
    assert_eq!(
        c.parts[&screw].part_number.as_deref(),
        Some(number.as_str())
    );
}

/// An assembly mate suppressed by a configuration column: each combination is built with the
/// mate as its row says.
#[test]
fn a_mate_suppressed_by_configuration_reaches_each_combination() {
    use cadrs_core::samples::flange as fl;
    let doc = loose_flange();
    let el = doc.element(fl::ASSEMBLY).unwrap();
    let combos = product_package::combinations(&el.configuration).unwrap();
    assert_eq!(combos.len(), 2);
    for (values, want) in combos.iter().zip([false, true]) {
        let mut d = doc.clone();
        cadrs_core::configuration::activate(&mut d, fl::ASSEMBLY, values).unwrap();
        let asm = &d.element(fl::ASSEMBLY).unwrap().assembly;
        assert_eq!(asm.mate(fl::FASTENED_1).unwrap().suppressed, want);
    }
    let mut r = cadrs_core::rebuild::Rebuilder::new();
    let built = product_package::prebuild(&mut r, &doc, fl::ASSEMBLY, &combos).unwrap();
    assert_eq!(built.len(), 2);
}

/// Publishing from the combination whose mate is suppressed: building the other one solves the
/// mate again, and the pre-build job still finishes (on the rebuild worker it waited on itself).
#[test]
fn a_combination_that_solves_mates_again_is_prebuilt() {
    use cadrs_core::samples::flange as fl;
    let mut doc = loose_flange();
    let combos =
        product_package::combinations(&doc.element(fl::ASSEMBLY).unwrap().configuration).unwrap();
    cadrs_core::configuration::activate(&mut doc, fl::ASSEMBLY, &combos[1]).unwrap();
    let job = product_package::prebuild_job(&doc, fl::ASSEMBLY).unwrap();
    let mut built = None;
    for _ in 0..600 {
        if let Some(r) = job.poll() {
            built = Some(r.expect("the job stopped").unwrap());
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let built = built.expect("pre-building did not finish in 60 s");
    assert_eq!(built.len(), 2);
    assert!(built.iter().all(|b| b.combination.bom.len() == 2));
}

/// The flange assembly with a "Loose" checkbox that suppresses its Fastened mate.
fn loose_flange() -> Document {
    use cadrs_core::configuration::{ConfigureParameter, EditConfiguration, ParamTarget};
    use cadrs_core::samples::flange as fl;
    let mut doc = fl::document().unwrap();
    let mut h = cadrs_core::History::default();
    let mut config = doc.element(fl::ASSEMBLY).unwrap().configuration.clone();
    config.inputs.push(ConfigInput::checkbox("Loose", false));
    let loose = config.inputs[0].id;
    h.execute(
        &mut doc,
        &EditConfiguration {
            element: fl::ASSEMBLY,
            configuration: config,
            label: "Edit configuration".into(),
        },
    )
    .unwrap();
    let target = ParamTarget::MateSuppressed {
        mate: fl::FASTENED_1,
    };
    h.execute(
        &mut doc,
        &ConfigureParameter {
            element: fl::ASSEMBLY,
            input: loose,
            target: target.clone(),
            name: None,
        },
    )
    .unwrap();
    let mut config = doc.element(fl::ASSEMBLY).unwrap().configuration.clone();
    let p = &mut config.input_mut(loose).unwrap().params[0];
    assert_eq!(p.target, target);
    p.values = vec![
        cadrs_core::configuration::CellValue::Bool(false),
        cadrs_core::configuration::CellValue::Bool(true),
    ];
    h.execute(
        &mut doc,
        &EditConfiguration {
            element: fl::ASSEMBLY,
            configuration: config,
            label: "Edit configuration".into(),
        },
    )
    .unwrap();
    doc
}

/// Markku's pricing case: a configuration with the plate alone and one with the plate and its
/// screw. Each combination's bom.json lists every part shown, each with its Price code for CPQ.
#[test]
fn bom_json_lists_each_shown_part_with_its_price_code() {
    use cadrs_core::configuration::{
        CellValue, ConfigureParameter, EditConfiguration, ParamTarget,
    };
    use cadrs_core::properties::{
        AddPropertyDefinition, PropertyKey, PropertyKind, PropertyOwner, PropertyValue,
        SetProperties,
    };
    use cadrs_core::samples::flange as fl;
    let mut doc = fl::document().unwrap();
    let mut h = cadrs_core::History::default();
    let price = AddPropertyDefinition::id_in(&doc);
    h.execute(
        &mut doc,
        &AddPropertyDefinition {
            name: "Price code for CPQ".into(),
            kind: PropertyKind::Text,
        },
    )
    .unwrap();
    for (element, part, code) in [
        (fl::FLANGE_STUDIO, fl::FLANGE_PART, "PLT"),
        (fl::SCREW_STUDIO, fl::SCREW_PART, "SCR"),
    ] {
        h.execute(
            &mut doc,
            &SetProperties {
                owners: vec![PropertyOwner::Part { element, part }],
                values: vec![(PropertyKey::Custom(price), PropertyValue::Text(code.into()))],
                label: "Set".into(),
            },
        )
        .unwrap();
    }
    let mut config = doc.element(fl::ASSEMBLY).unwrap().configuration.clone();
    config
        .inputs
        .push(ConfigInput::list("Kit", &["Plate", "Plate and screw"]));
    let kit = config.inputs[0].id;
    let edit = |doc: &mut Document, h: &mut cadrs_core::History, c| {
        h.execute(
            doc,
            &EditConfiguration {
                element: fl::ASSEMBLY,
                configuration: c,
                label: "Edit".into(),
            },
        )
        .unwrap();
    };
    edit(&mut doc, &mut h, config);
    h.execute(
        &mut doc,
        &ConfigureParameter {
            element: fl::ASSEMBLY,
            input: kit,
            target: ParamTarget::InstanceSuppressed {
                instance: fl::SCREW,
            },
            name: None,
        },
    )
    .unwrap();
    let mut config = doc.element(fl::ASSEMBLY).unwrap().configuration.clone();
    config.input_mut(kit).unwrap().params[0].values =
        vec![CellValue::Bool(true), CellValue::Bool(false)];
    edit(&mut doc, &mut h, config);

    let combos =
        product_package::combinations(&doc.element(fl::ASSEMBLY).unwrap().configuration).unwrap();
    let mut r = cadrs_core::rebuild::Rebuilder::new();
    let built = product_package::prebuild(&mut r, &doc, fl::ASSEMBLY, &combos).unwrap();
    let codes = |k: usize| -> Vec<(String, u64)> {
        let c = &built[k].combination;
        let bom = product_package::bom_file(&doc, fl::ASSEMBLY, c);
        let mut out: Vec<(String, u64)> = bom["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                let id = row["parts"][0].as_str().unwrap();
                (
                    bom["parts"][id]["properties"]["Price code for CPQ"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    row["quantity"].as_u64().unwrap(),
                )
            })
            .collect();
        out.sort();
        out
    };
    assert_eq!(codes(0), vec![("PLT".to_string(), 1)]);
    assert_eq!(
        codes(1),
        vec![("PLT".to_string(), 1), ("SCR".to_string(), 1)]
    );
    assert!(product_package::unpriced(doc.element(fl::ASSEMBLY).unwrap(), &built).is_empty());
    // The dialog lists the screw too, though the configuration shown suppresses it.
    let parts = product_package::priced_parts(&doc, fl::ASSEMBLY);
    assert_eq!(parts.len(), 2, "{parts:?}");
    assert!(parts.iter().all(|p| p.gaps.is_empty()));
}

/// A price code typed in the publish dialog for a configured instance's part goes on the part
/// itself, so every configuration of it carries the code (Markku's plate had it in one only).
#[cfg(feature = "brep")]
#[test]
fn a_price_code_reaches_every_configuration_of_a_configured_part() {
    use cadrs_core::samples::gear_cover::DocHistory;
    use cadrs_core::samples::with_hole as wh;
    let mut doc = Document::new("Configured plate");
    let plate = doc.elements[0].id;
    let mut h = cadrs_core::History::default();
    let asm = wh::configured_in(&mut DocHistory(&mut doc, &mut h), plate).unwrap();
    let parts = product_package::priced_parts(&doc, asm);
    // The Thin and the Thick plate are one part of one tab.
    assert_eq!(parts.len(), 1, "{parts:?}");
    assert!(
        matches!(parts[0].owner, cadrs_core::properties::PropertyOwner::Part { element, .. } if element == plate)
    );
    // No code yet: missing in every combination.
    let combos = product_package::combinations(&doc.element(asm).unwrap().configuration).unwrap();
    assert_eq!(parts[0].missing.len(), combos.len(), "{parts:?}");
    h.execute(
        &mut doc,
        &product_package::SetPriceCodes {
            codes: vec![(parts[0].owner, "PLT".into())],
        },
    )
    .unwrap();
    let again = product_package::priced_parts(&doc, asm);
    assert!(again[0].missing.is_empty(), "{again:?}");
    let mut r = cadrs_core::rebuild::Rebuilder::new();
    let built = product_package::prebuild(&mut r, &doc, asm, &combos).unwrap();
    let c = &built[0].combination;
    assert_eq!(c.parts.len(), 2, "{:?}", c.parts);
    for p in c.parts.values() {
        assert_eq!(
            p.properties.get("Price code for CPQ").map(String::as_str),
            Some("PLT"),
            "{p:?}"
        );
    }
}

/// Standard content (a screw from the library) is listed in the publish dialog like any part,
/// with its part number, which prices it when it has no code.
#[test]
fn standard_content_is_listed_with_its_part_number() {
    use cadrs_core::samples::{pneumatic_ex2 as ex2, pneumatic_ex3 as ex3};
    let doc = ex3::document().unwrap();
    let parts = product_package::priced_parts(&doc, ex2::ASSEMBLY);
    let screw = parts
        .iter()
        .find(|p| p.name.starts_with("Hex cap"))
        .unwrap_or_else(|| panic!("{parts:?}"));
    assert_eq!(screw.part_number, "HCS-1/4-28-0.75-SS");
    assert!(screw.gaps.is_empty(), "{screw:?}");
    // Its part number prices it, but its Price code for CPQ isn't defined: the dialog notes it.
    assert_eq!(screw.missing, [String::new()], "{screw:?}");
}

/// Frames and sheet metal publish like other parts: a frame member's suppression and a sheet
/// metal model's thickness as columns give each combination its own members and masses.
#[cfg(feature = "brep")]
#[test]
fn frames_and_sheet_metal_configure_and_publish() {
    use cadrs_core::configuration::{
        self as cfg, CellValue, ConfigureParameter, EditConfiguration, ParamTarget,
    };
    fn with_list(
        doc: &mut Document,
        el: cadrs_core::ElementId,
        target: ParamTarget,
        cells: Vec<CellValue>,
    ) {
        let mut h = cadrs_core::History::default();
        let mut c = doc.element(el).unwrap().configuration.clone();
        c.inputs.push(ConfigInput::list("Variant", &["A", "B"]));
        let input = c.inputs.last().unwrap().id;
        h.execute(
            doc,
            &EditConfiguration {
                element: el,
                configuration: c,
                label: "Edit".into(),
            },
        )
        .unwrap();
        h.execute(
            doc,
            &ConfigureParameter {
                element: el,
                input,
                target,
                name: None,
            },
        )
        .unwrap();
        let mut c = doc.element(el).unwrap().configuration.clone();
        c.input_mut(input).unwrap().params[0].values = cells;
        h.execute(
            doc,
            &EditConfiguration {
                element: el,
                configuration: c,
                label: "Edit".into(),
            },
        )
        .unwrap();
    }
    let publish = |doc: &Document, el| {
        let combos =
            product_package::combinations(&doc.element(el).unwrap().configuration).unwrap();
        let mut r = cadrs_core::rebuild::Rebuilder::new();
        product_package::prebuild(&mut r, doc, el, &combos).unwrap()
    };

    // Frames: the last frame feature suppressed in B.
    use cadrs_core::samples::frames;
    let mut doc = frames::document().unwrap();
    let el = doc.elements[0].id;
    with_list(
        &mut doc,
        el,
        ParamTarget::Suppressed {
            feature: frames::FRAMES[3],
        },
        vec![CellValue::Bool(false), CellValue::Bool(true)],
    );
    let built = publish(&doc, el);
    let (a, b) = (
        built[0].combination.bom.len(),
        built[1].combination.bom.len(),
    );
    assert!(a > b && b > 0, "{a} {b}");

    // Sheet metal: the model's thickness 2 mm in A, 4 mm in B.
    use cadrs_core::samples::sheetmetal_exercises as sm;
    let mut doc = sm::document_e3().unwrap();
    let el = doc.elements[0].id;
    let target = doc
        .element(el)
        .unwrap()
        .features()
        .iter()
        .flat_map(|f| cfg::configurable(f))
        .find(|t| matches!(t, ParamTarget::Field { label, .. } if label == "Thickness"))
        .unwrap();
    with_list(
        &mut doc,
        el,
        target,
        vec![
            CellValue::Expr("2 mm".into()),
            CellValue::Expr("4 mm".into()),
        ],
    );
    let built = publish(&doc, el);
    let vol = |k: usize| {
        built[k]
            .combination
            .bom
            .iter()
            .filter_map(|r| r.volume)
            .sum::<f64>()
    };
    assert!(vol(1) > 1.5 * vol(0), "{} {}", vol(0), vol(1));
}

/// Each combination says where it stands on the floor: the studio's plane named
/// "cpq-floor-plane" (its normal turned toward the model); without one, nothing.
#[cfg(feature = "brep")]
#[test]
fn the_floor_is_the_plane_named_cpq_floor_plane() {
    use cadrs_core::commands::{AddFeature, RenameFeature};
    use cadrs_core::plane::{PlaneEntity, PlaneFeature, PlaneType};
    use cadrs_core::samples::gear_cover::DocHistory;
    use cadrs_core::samples::with_hole as wh;
    use cadrs_core::{FeatureId, FeatureKind};
    use cadrs_sketch::PlaneRef;
    let mut doc = Document::new("Plate");
    let el = doc.elements[0].id;
    let mut h = cadrs_core::History::default();
    wh::build_in(&mut DocHistory(&mut doc, &mut h), el).unwrap();
    let publish = |doc: &Document| {
        let combos =
            product_package::combinations(&doc.element(el).unwrap().configuration).unwrap();
        let mut r = cadrs_core::rebuild::Rebuilder::new();
        product_package::prebuild(&mut r, doc, el, &combos).unwrap()
    };
    // No plane: no floor (the CPQ stands the model on its box's lowest point).
    assert!(product_package::floor_plane(doc.element(el).unwrap()).is_none());
    assert!(publish(&doc)[0].combination.floor.is_none());
    // A plane 25 mm under the Top plane, named for the floor (any case).
    let plane = FeatureId::new();
    h.execute(
        &mut doc,
        &AddFeature {
            element: el,
            feature: plane,
            base_name: "Plane".into(),
            kind: FeatureKind::Plane(PlaneFeature {
                kind: PlaneType::Offset,
                entities: vec![PlaneEntity::Plane(PlaneRef::Top)],
                offset: -25.0,
                offset_expr: "-25 mm".into(),
                ..PlaneFeature::default()
            }),
        },
    )
    .unwrap();
    h.execute(
        &mut doc,
        &RenameFeature {
            element: el,
            feature: plane,
            name: "CPQ-floor-plane".into(),
        },
    )
    .unwrap();
    assert_eq!(
        product_package::floor_plane(doc.element(el).unwrap()),
        Some(plane)
    );
    let built = publish(&doc);
    let f = built[0].combination.floor.clone().unwrap();
    assert_eq!(f.name, "CPQ-floor-plane");
    assert!((f.origin[1] + 0.025).abs() < 1e-9, "{f:?}");
    assert!((f.normal[1] - 1.0).abs() < 1e-9, "{f:?}");
    assert!(f.x_axis[1].abs() < 1e-9, "{f:?}");
    // As cadrs-cpq's package format names the fields, in bom.json too.
    let bom = product_package::bom_file(&doc, el, &built[0].combination);
    assert_eq!(bom["floor"]["name"], "CPQ-floor-plane");
    assert!(bom["floor"]["xAxis"].is_array(), "{bom}");
}
