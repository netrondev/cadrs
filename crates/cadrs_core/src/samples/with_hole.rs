//! IR5.5's Suppress by variable stand-in: a plate with a hole that a Number variable switches.
//!
//! - **#withHole** = 1 (a Number Variable, first in the list).
//! - **Sketch 1** on Top: a 60 × 40 rectangle (x 0…60, y 0…40); **Extrude 1** New, 10 mm:
//!   the plate, V = 60·40·10 = 24 000 mm³.
//! - **Sketch 2** on Top: a Ø16 circle at (30, 20); **Extrude 2** Remove, 10 mm: the hole
//!   through the plate, π·8²·10 = 2 010.619 mm³ ([`HOLE_VOLUME`]).
//!
//! Extrude 2 gets its suppression variable (`#withHole`) in the scenario and the tests, not
//! here.

use cadrs_sketch::units::Units;
use cadrs_sketch::{PlaneRef, SketchOp, Vec2};

use super::gear_cover::Studio;
use crate::command::CommandError;
use crate::commands::{AddExtrude, AddFeature, AddSketch, EditSketch, SetExtrude};
use crate::document::{BooleanOp, ExtrudeFeature};
use crate::ids::{ElementId, FeatureId, PartId};
use crate::variables::{VariableFeature, VariableType};

const fn fid(n: u128) -> FeatureId {
    FeatureId::from_u128(0x1e55_0000_0000_0000_0000_0000_0000_0000 + n)
}

pub const WITH_HOLE: FeatureId = fid(1);
pub const PLATE_SKETCH: FeatureId = fid(2);
pub const PLATE: FeatureId = fid(3);
pub const HOLE_SKETCH: FeatureId = fid(4);
pub const HOLE: FeatureId = fid(5);
/// The plate's part (Extrude 1's).
pub const PLATE_PART: PartId = PartId::new(PLATE, 0);

/// The plate without the hole, mm³.
pub const PLATE_VOLUME: f64 = 60.0 * 40.0 * 10.0;
/// The hole, mm³.
pub const HOLE_VOLUME: f64 = std::f64::consts::PI * 64.0 * 10.0;

/// The `#withHole` Variable: a Number, `expr`.
pub fn with_hole(expr: &str) -> VariableFeature {
    let mut v = VariableFeature {
        name: "withHole".into(),
        var_type: VariableType::Number,
        expr: expr.into(),
        ..VariableFeature::default()
    };
    let _ = v.evaluate(&Units::default(), &Vec::new());
    v
}

/// Adds the model to the Part Studio `el`.
pub fn build_in(s: &mut dyn Studio, el: ElementId) -> Result<(), CommandError> {
    s.run(&AddFeature::variable(el, WITH_HOLE, with_hole("1")))?;
    for (sketch, extrude, op, shape, seed) in [
        (
            PLATE_SKETCH,
            PLATE,
            BooleanOp::New,
            SketchOp::AddPolyline {
                points: vec![
                    Vec2::new(0.0, 0.0),
                    Vec2::new(60.0, 0.0),
                    Vec2::new(60.0, 40.0),
                    Vec2::new(0.0, 40.0),
                ],
                closed: true,
                construction: false,
                label: "Add rectangle",
            },
            Vec2::new(5.0, 5.0),
        ),
        (
            HOLE_SKETCH,
            HOLE,
            BooleanOp::Remove,
            SketchOp::AddCircle {
                center: Vec2::new(30.0, 20.0),
                radius: 8.0,
                construction: false,
            },
            Vec2::new(30.0, 20.0),
        ),
    ] {
        s.run(&AddSketch {
            element: el,
            feature: sketch,
            plane: Some(PlaneRef::Top),
        })?;
        s.run(&EditSketch {
            element: el,
            feature: sketch,
            op: shape,
        })?;
        let g = s
            .document()
            .element(el)
            .and_then(|x| x.feature(sketch))
            .and_then(|f| f.sketch())
            .map(|s| s.geometry.clone())
            .ok_or_else(|| CommandError::Invalid("sketch not found".into()))?;
        let regions = super::region_refs(sketch, &g, &[seed]);
        if regions.len() != 1 {
            return Err(CommandError::Invalid("no region".into()));
        }
        let mut x = super::extrude_of(regions, 10.0);
        x.op = op;
        s.run(&AddExtrude {
            element: el,
            feature: extrude,
            extrude: ExtrudeFeature::default(),
        })?;
        s.run(&SetExtrude {
            element: el,
            feature: extrude,
            extrude: x,
            label: "Extrude".into(),
        })?;
    }
    Ok(())
}

/// Configurations' stand-in: the plate of [`build_in`] with a **Size** List (Thin, Thick)
/// configuring Extrude 1's depth (10 mm, 20 mm), a **Hole** Checkbox (checked by default;
/// unchecked suppresses Extrude 2, the hole), and an Assembly ("Assembly 1") with the plate
/// in each configuration, Thin at the origin and Thick 80 mm along X. Returns the Assembly.
pub fn configured_in(s: &mut dyn Studio, el: ElementId) -> Result<ElementId, CommandError> {
    use crate::assembly::commands::InsertInstance;
    use crate::assembly::{Instance, InstanceId, InstanceSource, Pose};
    use crate::configuration::{
        CellValue, ConfigInput, ConfigValues, Configuration, ConfiguredParam, EditConfiguration,
        InputKind, InputValue, InstanceConfiguration, ParamTarget,
    };
    build_in(s, el)?;
    let size = ConfigInput {
        params: vec![ConfiguredParam {
            target: ParamTarget::Field {
                feature: PLATE,
                label: "Depth".into(),
                occurrence: 0,
            },
            values: vec![
                CellValue::Expr("10 mm".into()),
                CellValue::Expr("20 mm".into()),
            ],
            // (Named by the edit after the parameter: `#Extrude_1_Depth`.)
            name: String::new(),
        }],
        ..ConfigInput::list("Size", &["Thin", "Thick"])
    };
    let InputKind::List { rows, .. } = &size.kind else {
        unreachable!()
    };
    let (input, thin, thick) = (size.id, rows[0].id, rows[1].id);
    let hole = ConfigInput {
        params: vec![ConfiguredParam {
            target: ParamTarget::Suppressed { feature: HOLE },
            values: vec![CellValue::Bool(true), CellValue::Bool(false)],
            name: String::new(),
        }],
        ..ConfigInput::checkbox("Hole", true)
    };
    s.run(&EditConfiguration {
        element: el,
        configuration: Configuration {
            inputs: vec![size, hole],
            ..Default::default()
        },
        label: "Edit configuration".into(),
    })?;
    let asm = ElementId::new();
    s.run(&crate::commands::AddElement {
        id: asm,
        kind: crate::commands::NewElementKind::Assembly,
        name: None,
        after: None,
    })?;
    for (row, x) in [(thin, 0.0), (thick, 80.0)] {
        let mut values = ConfigValues::default();
        values.set(input, InputValue::Row(row));
        let mut i = Instance::new(
            InstanceId::new(),
            InstanceSource::Part {
                element: el,
                part: PLATE_PART,
            },
            Pose::translation([x, 0.0, 0.0]),
        );
        i.configuration = Some(InstanceConfiguration { studio: el, values });
        s.run(&InsertInstance {
            element: asm,
            instance: i,
        })?;
    }
    Ok(asm)
}

pub const BENCH_SKETCH: FeatureId = fid(6);
pub const BENCH_BASE: FeatureId = fid(7);
/// The Bench's own part (its base).
pub const BENCH_PART: PartId = PartId::new(BENCH_BASE, 0);
/// The Bench's base, mm³.
pub const BENCH_VOLUME: f64 = 100.0 * 60.0 * 5.0;
pub const BENCH_PLATE: crate::assembly::InstanceId =
    crate::assembly::InstanceId::from_u128(0x1e55_0000_0000_0000_0000_0000_0000_1001);
pub const BENCH_SPARE: crate::assembly::InstanceId =
    crate::assembly::InstanceId::from_u128(0x1e55_0000_0000_0000_0000_0000_0000_1002);
pub const BENCH_MATE: crate::assembly::mate::MateId =
    crate::assembly::mate::MateId::from_u128(0x1e55_0000_0000_0000_0000_0000_0000_2001);

/// One studio's stand-in: [`configured_in`] plus a Part Studio **Bench** that holds all three
/// kinds of thing:
///
/// - its own part, a 100 × 60 × 5 mm base (Sketch 1, Extrude 1);
/// - the plate placed twice: **Part 1 <1>** Fastened on the base's top at (20, 10, 5), and a
///   spare **Part 1 <2>** loose at (20, 10, 60);
/// - a **Variant** List (Light, Heavy): Heavy makes the fastened plate Thick, Light suppresses
///   the spare.
///
/// Returns the Bench.
pub fn bench_in(s: &mut dyn Studio, el: ElementId) -> Result<ElementId, CommandError> {
    use crate::assembly::commands::{AddMateFeature, GroundOwnParts, InsertInstance};
    use crate::assembly::connector::MateConnector;
    use crate::assembly::mate::{Mate, MateFeature, MateKind, MateOffset, MateType};
    use crate::assembly::structure::own_part_instance;
    use crate::assembly::{Instance, InstanceSource, Pose};
    use crate::configuration::{
        CellValue, ColumnKind, ConfigInput, ConfigValues, Configuration, ConfigureParameter,
        EditConfiguration, InputKind, InputValue, InstanceConfiguration, ParamTarget,
    };
    configured_in(s, el)?;
    let bench = ElementId::new();
    s.run(&crate::commands::AddElement {
        id: bench,
        kind: crate::commands::NewElementKind::PartStudio,
        name: Some("Bench".into()),
        after: None,
    })?;
    s.run(&AddSketch {
        element: bench,
        feature: BENCH_SKETCH,
        plane: Some(PlaneRef::Top),
    })?;
    s.run(&EditSketch {
        element: bench,
        feature: BENCH_SKETCH,
        op: SketchOp::AddPolyline {
            points: vec![
                Vec2::new(0.0, 0.0),
                Vec2::new(100.0, 0.0),
                Vec2::new(100.0, 60.0),
                Vec2::new(0.0, 60.0),
            ],
            closed: true,
            construction: false,
            label: "Add rectangle",
        },
    })?;
    let g = s
        .document()
        .element(bench)
        .and_then(|x| x.feature(BENCH_SKETCH))
        .and_then(|f| f.sketch())
        .map(|s| s.geometry.clone())
        .ok_or_else(|| CommandError::Invalid("sketch not found".into()))?;
    let regions = super::region_refs(BENCH_SKETCH, &g, &[Vec2::new(5.0, 5.0)]);
    if regions.len() != 1 {
        return Err(CommandError::Invalid("no region".into()));
    }
    s.run(&AddExtrude {
        element: bench,
        feature: BENCH_BASE,
        extrude: ExtrudeFeature::default(),
    })?;
    s.run(&SetExtrude {
        element: bench,
        feature: BENCH_BASE,
        extrude: super::extrude_of(regions, 5.0),
        label: "Extrude".into(),
    })?;
    s.run(&EditConfiguration {
        element: bench,
        configuration: Configuration {
            inputs: vec![ConfigInput::list("Variant", &["Light", "Heavy"])],
            ..Default::default()
        },
        label: "Edit configuration".into(),
    })?;

    let plate = s
        .document()
        .element(el)
        .map(|e| e.configuration.clone())
        .unwrap_or_default();
    let size = plate
        .input_named("Size")
        .ok_or_else(|| CommandError::Invalid("no Size".into()))?;
    let InputKind::List { rows, .. } = &size.kind else {
        return Err(CommandError::Invalid("Size is not a list".into()));
    };
    let (size, thin) = (size.id, rows[0].id);
    let at = [20.0, 10.0, 5.0];
    for (id, pose) in [
        (BENCH_PLATE, Pose::translation(at)),
        (BENCH_SPARE, Pose::translation([20.0, 10.0, 60.0])),
    ] {
        let mut values = ConfigValues::default();
        values.set(size, InputValue::Row(thin));
        let mut i = Instance::new(
            id,
            InstanceSource::Part {
                element: el,
                part: PLATE_PART,
            },
            pose,
        );
        i.configuration = Some(InstanceConfiguration { studio: el, values });
        s.run(&InsertInstance {
            element: bench,
            instance: i,
        })?;
    }
    s.run(&GroundOwnParts {
        element: bench,
        parts: vec![BENCH_PART],
    })?;
    let mut mate = Mate::new(
        MateType::Fastened,
        MateConnector::at(BENCH_PLATE, Default::default()),
        MateConnector::at(own_part_instance(BENCH_PART), Default::default()),
    );
    mate.offset = Some(MateOffset {
        translation: at,
        axis: 2,
        angle: 0.0,
    });
    s.run(&AddMateFeature {
        element: bench,
        feature: MateFeature::new(BENCH_MATE, "Fastened 1", MateKind::Mate(mate)),
        poses: Vec::new(),
    })?;

    let variant = s
        .document()
        .element(bench)
        .and_then(|e| e.configuration.input_named("Variant").map(|i| i.id))
        .ok_or_else(|| CommandError::Invalid("no Variant".into()))?;
    let thick = ParamTarget::InstanceInput {
        instance: BENCH_PLATE,
        input: size,
        kind: ColumnKind::Text,
    };
    let spare = ParamTarget::InstanceSuppressed {
        instance: BENCH_SPARE,
    };
    for target in [&thick, &spare] {
        s.run(&ConfigureParameter {
            element: bench,
            input: variant,
            target: target.clone(),
            name: None,
        })?;
    }
    let mut c = s
        .document()
        .element(bench)
        .map(|e| e.configuration.clone())
        .unwrap_or_default();
    if let Some(input) = c.input_mut(variant) {
        for p in &mut input.params {
            if p.target == thick {
                p.values[1] = CellValue::Expr("Thick".into());
            } else if p.target == spare {
                p.values[0] = CellValue::Bool(true);
            }
        }
    }
    s.run(&EditConfiguration {
        element: bench,
        configuration: c,
        label: "Edit configuration".into(),
    })
    .map(|_| bench)
}
