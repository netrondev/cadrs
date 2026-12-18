//! "CNC router" (issue #490): the fixture for configurations of an assembly. A gantry router
//! sold in three table sizes, with a choice of spindle, of axes and of a tool changer, as one
//! configured assembly of configured Part Studios.
//!
//! | Tab | What | Its configuration |
//! |---|---|---|
//! | Extrusion | a 150 × 30 T-slot plank of the table | `Length` (a length) |
//! | Rail | a 60 × 230 side wall the gantry rides on | `Length` |
//! | Gantry | the 100 × 150 beam across the rails | `Width` |
//! | Carriage | the Z axis's plate on the beam | none |
//! | Spindle | the motor with its collet nose | `Power`: 1.5 kW, 2.2 kW, 4.5 kW (diameter, length, part number) |
//! | 4th axis | a rotary body and a three-jaw chuck | none |
//! | Trunnion | a tilting cradle with a platter, between two supports | none |
//! | Tool rack | a bar of six tool holders | none |
//! | CNC router | the assembly ([`ROUTER`]) | below |
//!
//! The router's inputs ([`table`], [`spindle`], [`axes`], [`tool_changer`]):
//!
//! | Input | Rows | Sets |
//! |---|---|---|
//! | Table | 600 × 900, 1200 × 1200, 1200 × 2400 | `#Table_X`, `#Table_Y` (the planks' and rails' `Length` and the gantry's `Width` read them); planks 5 to 8 suppressed on the 600 table; the right rail's offset; the router's Part number |
//! | Spindle | 1.5 kW, 2.2 kW, 4.5 kW | the spindle instance's `Power` |
//! | Axes | 3-axis, 4-axis, 5-axis | the 4th axis and the trunnion, each suppressed but in its row |
//! | Toolchanger | a checkbox | the tool rack, suppressed unless checked |
//!
//! Units are mm. The origin is the table top's back left corner, at the left rail's outer
//! face: X across the table, the table running towards −Y (a part with a length is extruded
//! from its Front plane, so it grows that way), Z up. Every id is fixed, so
//! `fixtures/cnc_router.cadrs` is regenerated exactly (`cadrs_core/tests/cnc_router.rs`).

use cadrs_sketch::{ConstraintOf, CurveKind, Dimension, DimensionKind, PointSpec, SketchOp, Vec2};

use super::cnc_machines::{On, circle, parts::chuck, poly, rect, solid, v};
use crate::assembly::commands::{
    AddMateFeature, InsertInstance, SetInstanceExpressions, SetInstancesFixed,
};
use crate::assembly::connector::MateConnector;
use crate::assembly::mate::{
    Mate, MateFeature, MateId, MateKind, MateOffset, MateType, OffsetSlot,
};
use crate::assembly::{Instance, InstanceId, InstanceSource, Pose};
use crate::command::{CommandError, History};
use crate::commands::{AddElement, EditSketch, NewElementKind, RenamePart, SetExtrude};
use crate::configuration::{
    CellValue, ColumnKind, ConfigInput, Configuration, ConfiguredParam, EditConfiguration,
    InputKind, ListRow, ParamTarget, ValueKind,
};
use crate::document::{BooleanOp, Document, FeatureKind};
use crate::ids::{ConfigInputId, ConfigRowId, DocumentId, ElementId, FeatureId, PartId};
use crate::properties::{PropertyKey, PropertyOwner, PropertyValue, SetProperties};
use crate::studio::{DocHistory, Studio};

/// What every id of the document starts with.
const PREFIX: u128 = 0xc4c0_0490_0000_0000_0000_0000_0000_0000;

const fn element(n: u128) -> ElementId {
    ElementId::from_u128(PREFIX | n)
}

/// A feature of the Part Studio numbered `studio` (1 Extrusion … 8 Tool rack).
const fn feature(studio: u128, n: u128) -> FeatureId {
    FeatureId::from_u128(PREFIX | (studio << 92) | n)
}

const fn input(studio: u128, n: u128) -> ConfigInputId {
    ConfigInputId::from_u128(PREFIX | (0xa << 92) | (studio << 8) | n)
}

const fn row(studio: u128, n: u128) -> ConfigRowId {
    ConfigRowId::from_u128(PREFIX | (0xb << 92) | (studio << 8) | n)
}

const fn inst(n: u128) -> InstanceId {
    InstanceId::from_u128(PREFIX | (0xc << 92) | n)
}

pub const DOCUMENT: DocumentId = DocumentId::from_u128(PREFIX | 0x100);
pub const DOCUMENT_NAME: &str = "CNC router";

pub const EXTRUSION: ElementId = element(0x101);
pub const RAIL: ElementId = element(0x102);
pub const GANTRY: ElementId = element(0x103);
pub const CARRIAGE: ElementId = element(0x104);
pub const SPINDLE: ElementId = element(0x105);
pub const FOURTH_AXIS: ElementId = element(0x106);
pub const TRUNNION: ElementId = element(0x107);
pub const TOOL_RACK: ElementId = element(0x108);
/// The assembly.
pub const ROUTER: ElementId = element(0x109);

/// The tabs after the first, in order.
const TABS: [(ElementId, NewElementKind, &str); 8] = [
    (RAIL, NewElementKind::PartStudio, "Rail"),
    (GANTRY, NewElementKind::PartStudio, "Gantry"),
    (CARRIAGE, NewElementKind::PartStudio, "Carriage"),
    (SPINDLE, NewElementKind::PartStudio, "Spindle"),
    (FOURTH_AXIS, NewElementKind::PartStudio, "4th axis"),
    (TRUNNION, NewElementKind::PartStudio, "Trunnion"),
    (TOOL_RACK, NewElementKind::PartStudio, "Tool rack"),
    (ROUTER, NewElementKind::Assembly, "CNC router"),
];

/// The parts: the one a studio's first extrude makes, and those of the studios with more.
pub const PLANK: PartId = PartId::new(feature(1, 2), 0);
pub const RAIL_PART: PartId = PartId::new(feature(2, 2), 0);
pub const BEAM: PartId = PartId::new(feature(3, 2), 0);
pub const CARRIAGE_PLATE: PartId = PartId::new(feature(4, 2), 0);
pub const SPINDLE_BODY: PartId = PartId::new(feature(5, 2), 0);
pub const ROTARY_BODY: PartId = PartId::new(feature(6, 2), 0);
pub const CHUCK: PartId = PartId::new(feature(6, 4), 0);
pub const SUPPORT_LEFT: PartId = PartId::new(feature(7, 2), 0);
pub const SUPPORT_RIGHT: PartId = PartId::new(feature(7, 4), 0);
pub const CRADLE: PartId = PartId::new(feature(7, 6), 0);
pub const PLATTER: PartId = PartId::new(feature(7, 8), 0);
pub const RACK: PartId = PartId::new(feature(8, 2), 0);

/// The Value inputs of the parts with a length.
pub const PLANK_LENGTH: ConfigInputId = input(1, 1);
pub const RAIL_LENGTH: ConfigInputId = input(2, 1);
pub const BEAM_WIDTH: ConfigInputId = input(3, 1);
/// The Spindle studio's List.
pub const POWER: ConfigInputId = input(5, 1);
/// The spindles: the row's name, its diameter and length, and its part number.
pub const SPINDLES: [(&str, f64, f64, &str); 3] = [
    ("1.5 kW", 65.0, 200.0, "SP-15"),
    ("2.2 kW", 80.0, 230.0, "SP-22"),
    ("4.5 kW", 100.0, 300.0, "SP-45"),
];

/// The router's inputs.
pub const TABLE: ConfigInputId = input(9, 1);
pub const SPINDLE_INPUT: ConfigInputId = input(9, 2);
pub const AXES: ConfigInputId = input(9, 3);
pub const TOOL_CHANGER: ConfigInputId = input(9, 4);
/// The tables: the row's name, the table's size in X and Y, and the router's part number.
pub const TABLES: [(&str, f64, f64, &str); 3] = [
    ("600 × 900", 600.0, 900.0, "CR-0609"),
    ("1200 × 1200", 1200.0, 1200.0, "CR-1212"),
    ("1200 × 2400", 1200.0, 2400.0, "CR-1224"),
];
pub const AXES_ROWS: [&str; 3] = ["3-axis", "4-axis", "5-axis"];

/// A row of a router input (0-based).
pub const fn table_row(k: usize) -> ConfigRowId {
    row(9, 0x10 + k as u128)
}
pub const fn spindle_row(k: usize) -> ConfigRowId {
    row(9, 0x20 + k as u128)
}
pub const fn axes_row(k: usize) -> ConfigRowId {
    row(9, 0x30 + k as u128)
}
/// A row of the Spindle studio's Power (0-based).
pub const fn power_row(k: usize) -> ConfigRowId {
    row(5, 0x10 + k as u128)
}

/// A plank's width, the most planks a table takes, and a rail's thickness.
pub const PLANK_WIDTH: f64 = 150.0;
pub const PLANKS: usize = 8;
pub const RAIL_THICKNESS: f64 = 60.0;
/// The rails' top (z), where the gantry sits.
pub const RAIL_TOP: f64 = 200.0;

/// The router's instances.
pub const LEFT_RAIL: InstanceId = inst(1);
pub const RIGHT_RAIL: InstanceId = inst(2);
pub const GANTRY_BEAM: InstanceId = inst(3);
pub const Z_CARRIAGE: InstanceId = inst(4);
pub const SPINDLE_INSTANCE: InstanceId = inst(5);
pub const ROTARY: InstanceId = inst(6);
pub const TRUNNION_INSTANCE: InstanceId = inst(7);
pub const RACK_INSTANCE: InstanceId = inst(8);
/// The `k`th plank from the left rail (0-based).
pub const fn plank(k: usize) -> InstanceId {
    inst(0x10 + k as u128)
}
/// The mate that holds the right rail off the left one.
pub const RIGHT_RAIL_MATE: MateId = MateId::from_u128(PREFIX | (0xd << 92) | 1);

fn mm(x: f64) -> String {
    format!("{x} mm")
}

/// Makes the extrude `feature` of `el` as deep as `expr` says.
fn depth_reads(
    s: &mut dyn Studio,
    el: ElementId,
    feature: FeatureId,
    expr: &str,
) -> Result<(), CommandError> {
    let mut x = match s
        .document()
        .element(el)
        .and_then(|e| e.feature(feature))
        .map(|f| &f.kind)
    {
        Some(FeatureKind::Extrude(x)) => x.clone(),
        _ => return Err(CommandError::Invalid("extrude not found".into())),
    };
    x.depth_expr = expr.into();
    s.run(&SetExtrude {
        element: el,
        feature,
        extrude: x,
        label: "Extrude".into(),
    })
}

fn configure(
    s: &mut dyn Studio,
    el: ElementId,
    inputs: Vec<ConfigInput>,
) -> Result<(), CommandError> {
    s.run(&EditConfiguration {
        element: el,
        configuration: Configuration {
            inputs,
            ..Default::default()
        },
        label: "Edit configuration".into(),
    })
}

fn value_input(id: ConfigInputId, name: &str, default: f64) -> ConfigInput {
    ConfigInput {
        id,
        ..ConfigInput::value(name, ValueKind::Length, default)
    }
}

fn list_input(id: ConfigInputId, name: &str, rows: Vec<(ConfigRowId, &str)>) -> ConfigInput {
    ConfigInput {
        id,
        kind: InputKind::List {
            rows: rows
                .into_iter()
                .map(|(id, name)| ListRow {
                    id,
                    name: name.into(),
                })
                .collect(),
            default: 0,
        },
        ..ConfigInput::list(name, &[])
    }
}

fn column(target: ParamTarget, name: &str, values: Vec<CellValue>) -> ConfiguredParam {
    ConfiguredParam {
        target,
        values,
        name: name.into(),
    }
}

fn text(values: impl IntoIterator<Item = impl Into<String>>) -> Vec<CellValue> {
    values
        .into_iter()
        .map(|v| CellValue::Expr(v.into()))
        .collect()
}

fn name(s: &mut dyn Studio, el: ElementId, part: PartId, name: &str) -> Result<(), CommandError> {
    s.run(&RenamePart {
        element: el,
        part,
        name: name.into(),
    })
}

/// A box of `el`: its sketch `n` and extrude `n + 1`, on the Top plane.
fn block(
    s: &mut dyn Studio,
    (studio, n): (u128, u128),
    el: ElementId,
    x: (f64, f64),
    y: (f64, f64),
    z: (f64, f64),
) -> Result<(), CommandError> {
    solid(
        s,
        el,
        (feature(studio, n), feature(studio, n + 1)),
        On::Top,
        vec![rect(x.0, y.0, x.1, y.1)],
        &[v((x.0 + x.1) / 2.0, (y.0 + y.1) / 2.0)],
        z,
        BooleanOp::New,
        &[],
    )
}

/// The plank's section on the Front plane (x, z): 150 × 30 with two T-slots in its top.
fn plank_section() -> Vec<(f64, f64)> {
    let mut p = vec![(0.0, -30.0), (PLANK_WIDTH, -30.0), (PLANK_WIDTH, 0.0)];
    for c in [112.5, 37.5] {
        p.extend([
            (c + 5.0, 0.0),
            (c + 5.0, -4.0),
            (c + 9.0, -4.0),
            (c + 9.0, -10.0),
            (c - 9.0, -10.0),
            (c - 9.0, -4.0),
            (c - 5.0, -4.0),
            (c - 5.0, 0.0),
        ]);
    }
    p.push((0.0, 0.0));
    p
}

/// The parts with a length: a section on the Front plane, extruded `default` towards −Y, its
/// depth reading the Value input `value`.
#[allow(clippy::too_many_arguments)]
fn profile(
    s: &mut dyn Studio,
    studio: u128,
    el: ElementId,
    on: On,
    section: SketchOp,
    seed: Vec2,
    value: (ConfigInputId, &str, f64),
    part: &str,
) -> Result<(), CommandError> {
    let ids = (feature(studio, 1), feature(studio, 2));
    let range = match on {
        On::Front => (-value.2, 0.0),
        _ => (0.0, value.2),
    };
    solid(
        s,
        el,
        ids,
        on,
        vec![section],
        &[seed],
        range,
        BooleanOp::New,
        &[],
    )?;
    configure(s, el, vec![value_input(value.0, value.1, value.2)])?;
    depth_reads(s, el, ids.1, &format!("#{}", value.1))?;
    name(s, el, PartId::new(ids.1, 0), part)
}

/// The Spindle: a Ø65 × 200 motor standing on z 0 with a Ø30 nose 30 below it, its diameter
/// and length the Power's.
fn spindle(s: &mut dyn Studio) -> Result<(), CommandError> {
    let el = SPINDLE;
    let (sk, body) = (feature(5, 1), feature(5, 2));
    let (_, d, l, _) = SPINDLES[0];
    solid(
        s,
        el,
        (sk, body),
        On::Top,
        vec![circle(0.0, 0.0, d)],
        &[v(0.0, 0.0)],
        (0.0, l),
        BooleanOp::New,
        &[],
    )?;
    solid(
        s,
        el,
        (feature(5, 3), feature(5, 4)),
        On::Top,
        vec![circle(0.0, 0.0, 30.0)],
        &[v(0.0, 0.0)],
        (-30.0, 0.0),
        BooleanOp::Add,
        &[SPINDLE_BODY],
    )?;
    // The motor's circle held on the origin, its diameter a dimension the Power sets.
    let g = s
        .document()
        .element(el)
        .and_then(|e| e.feature(sk))
        .and_then(|f| f.sketch())
        .map(|k| k.geometry.clone())
        .ok_or_else(|| CommandError::Invalid("the spindle's sketch is missing".into()))?;
    let curve = g
        .curves
        .iter()
        .find_map(|(id, k)| matches!(k.kind, CurveKind::Circle { .. }).then_some(id))
        .ok_or_else(|| CommandError::Invalid("the spindle's circle is missing".into()))?;
    s.run(&EditSketch {
        element: el,
        feature: sk,
        op: SketchOp::Batch(vec![
            SketchOp::AddConstraints(vec![ConstraintOf::Coincident(
                PointSpec::At(Vec2::new(0.0, 0.0)),
                PointSpec::Origin,
            )]),
            SketchOp::SetDimension {
                dimension: Dimension {
                    kind: DimensionKind::Diameter { curve },
                    value: d,
                    offset: std::f64::consts::FRAC_PI_4,
                    along: 0.0,
                    driven: false,
                },
                moves: vec![],
                radii: vec![],
            },
        ]),
    })?;
    let dimension = s
        .document()
        .element(el)
        .and_then(|e| e.feature(sk))
        .and_then(|f| f.sketch())
        .and_then(|k| k.geometry.dimensions.iter().next().map(|(id, _)| id))
        .ok_or_else(|| CommandError::Invalid("the spindle's diameter is missing".into()))?;
    name(s, el, SPINDLE_BODY, "Spindle")?;
    let mut power = list_input(
        POWER,
        "Power",
        SPINDLES
            .iter()
            .enumerate()
            .map(|(k, x)| (power_row(k), x.0))
            .collect(),
    );
    power.params = vec![
        column(
            ParamTarget::Dimension {
                feature: sk,
                dimension,
            },
            "Diameter",
            text(SPINDLES.map(|x| mm(x.1))),
        ),
        column(
            ParamTarget::Field {
                feature: body,
                label: "Depth".into(),
                occurrence: 0,
            },
            "Length",
            text(SPINDLES.map(|x| mm(x.2))),
        ),
        column(
            ParamTarget::Property {
                part: SPINDLE_BODY,
                key: PropertyKey::PartNumber,
            },
            "",
            text(SPINDLES.map(|x| x.3)),
        ),
    ];
    configure(s, el, vec![power])
}

fn parts(s: &mut dyn Studio) -> Result<(), CommandError> {
    profile(
        s,
        1,
        EXTRUSION,
        On::Front,
        poly(&plank_section()),
        v(75.0, -20.0),
        (PLANK_LENGTH, "Length", 900.0),
        "Plank",
    )?;
    profile(
        s,
        2,
        RAIL,
        On::Front,
        rect(0.0, -30.0, RAIL_THICKNESS, RAIL_TOP),
        v(30.0, 50.0),
        (RAIL_LENGTH, "Length", 900.0),
        "Rail",
    )?;
    // (The beam's section is on the Right plane (y, z); it grows along +X.)
    profile(
        s,
        3,
        GANTRY,
        On::Right,
        rect(-50.0, 0.0, 50.0, 150.0),
        v(0.0, 75.0),
        (BEAM_WIDTH, "Width", 720.0),
        "Beam",
    )?;
    block(
        s,
        (4, 1),
        CARRIAGE,
        (-70.0, 70.0),
        (-30.0, 0.0),
        (-20.0, 230.0),
    )?;
    name(s, CARRIAGE, CARRIAGE_PLATE, "Carriage plate")?;
    spindle(s)?;

    // The 4th axis: its chuck's axis along X, 100 over the table.
    block(
        s,
        (6, 1),
        FOURTH_AXIS,
        (0.0, 150.0),
        (-160.0, 0.0),
        (0.0, 170.0),
    )?;
    chuck(
        s,
        FOURTH_AXIS,
        [
            (feature(6, 3), feature(6, 4)),
            (feature(6, 5), feature(6, 6)),
        ],
        195.0,
        (-80.0, 100.0),
    )?;
    name(s, FOURTH_AXIS, ROTARY_BODY, "Rotary body")?;
    name(s, FOURTH_AXIS, CHUCK, "Chuck")?;

    // The trunnion: a cradle between two supports, a platter on it.
    for (n, x, part, label) in [
        (1, (0.0, 40.0), SUPPORT_LEFT, "Support left"),
        (3, (360.0, 400.0), SUPPORT_RIGHT, "Support right"),
    ] {
        block(s, (7, n), TRUNNION, x, (-200.0, 0.0), (0.0, 180.0))?;
        name(s, TRUNNION, part, label)?;
    }
    block(
        s,
        (7, 5),
        TRUNNION,
        (40.0, 360.0),
        (-180.0, -20.0),
        (60.0, 90.0),
    )?;
    name(s, TRUNNION, CRADLE, "Cradle")?;
    solid(
        s,
        TRUNNION,
        (feature(7, 7), feature(7, 8)),
        On::Top,
        vec![circle(200.0, -100.0, 140.0)],
        &[v(200.0, -100.0)],
        (90.0, 120.0),
        BooleanOp::New,
        &[],
    )?;
    name(s, TRUNNION, PLATTER, "Platter")?;

    // The tool rack: a bar with six Ø40 holders on it.
    block(
        s,
        (8, 1),
        TOOL_RACK,
        (0.0, 440.0),
        (-40.0, 0.0),
        (0.0, 60.0),
    )?;
    let holders: Vec<f64> = (0..6).map(|k| 40.0 + 72.0 * k as f64).collect();
    solid(
        s,
        TOOL_RACK,
        (feature(8, 3), feature(8, 4)),
        On::Top,
        holders.iter().map(|x| circle(*x, -20.0, 40.0)).collect(),
        &holders.iter().map(|x| v(*x, -20.0)).collect::<Vec<_>>(),
        (60.0, 110.0),
        BooleanOp::Add,
        &[RACK],
    )?;
    name(s, TOOL_RACK, RACK, "Tool rack")
}

fn insert(
    s: &mut dyn Studio,
    id: InstanceId,
    source: InstanceSource,
    at: [f64; 3],
    parts: &[PartId],
) -> Result<(), CommandError> {
    let mut i = Instance::new(id, source, Pose::translation(at));
    i.parts = parts.to_vec();
    s.run(&InsertInstance {
        element: ROUTER,
        instance: i,
    })
}

fn part(element: ElementId, part: PartId) -> InstanceSource {
    InstanceSource::Part { element, part }
}

fn studio(element: ElementId) -> InstanceSource {
    InstanceSource::Studio {
        element,
        board: None,
    }
}

/// An instance's input of its studio reads `expr` of the router's variables.
fn reads(
    s: &mut dyn Studio,
    instance: InstanceId,
    input: ConfigInputId,
    expr: &str,
) -> Result<(), CommandError> {
    s.run(&SetInstanceExpressions {
        element: ROUTER,
        instance,
        suppress_by: None,
        configuration: vec![(input, expr.into())],
    })
}

fn suppressed(instance: InstanceId, name: &str, rows: &[bool]) -> ConfiguredParam {
    column(
        ParamTarget::InstanceSuppressed { instance },
        name,
        rows.iter().map(|b| CellValue::Bool(*b)).collect(),
    )
}

fn assembly(s: &mut dyn Studio) -> Result<(), CommandError> {
    let (x0, y0) = (TABLES[0].1, TABLES[0].2);
    insert(s, LEFT_RAIL, part(RAIL, RAIL_PART), [0.0; 3], &[])?;
    s.run(&SetInstancesFixed {
        element: ROUTER,
        instances: vec![LEFT_RAIL],
        fixed: true,
    })?;
    for k in 0..PLANKS {
        let x = RAIL_THICKNESS + PLANK_WIDTH * k as f64;
        insert(s, plank(k), part(EXTRUSION, PLANK), [x, 0.0, 0.0], &[])?;
    }
    let right = [RAIL_THICKNESS + x0, 0.0, 0.0];
    insert(s, RIGHT_RAIL, part(RAIL, RAIL_PART), right, &[])?;
    insert(
        s,
        GANTRY_BEAM,
        part(GANTRY, BEAM),
        [0.0, -300.0, RAIL_TOP],
        &[],
    )?;
    insert(
        s,
        Z_CARRIAGE,
        part(CARRIAGE, CARRIAGE_PLATE),
        [360.0, -350.0, RAIL_TOP],
        &[],
    )?;
    insert(
        s,
        SPINDLE_INSTANCE,
        part(SPINDLE, SPINDLE_BODY),
        [360.0, -430.0, 120.0],
        &[],
    )?;
    insert(
        s,
        ROTARY,
        studio(FOURTH_AXIS),
        [100.0, -400.0, 0.0],
        &[ROTARY_BODY, CHUCK],
    )?;
    insert(
        s,
        TRUNNION_INSTANCE,
        studio(TRUNNION),
        [110.0, -520.0, 0.0],
        &[SUPPORT_LEFT, SUPPORT_RIGHT, CRADLE, PLATTER],
    )?;
    insert(
        s,
        RACK_INSTANCE,
        studio(TOOL_RACK),
        [140.0, 0.0, 0.0],
        &[RACK],
    )?;

    // The right rail is held off the left one: the Table sets how far.
    let mut mate = Mate::new(
        MateType::Fastened,
        MateConnector::at(RIGHT_RAIL, Default::default()),
        MateConnector::at(LEFT_RAIL, Default::default()),
    );
    mate.offset = Some(MateOffset {
        translation: right,
        axis: 2,
        angle: 0.0,
    });
    s.run(&AddMateFeature {
        element: ROUTER,
        feature: MateFeature::new(RIGHT_RAIL_MATE, "Right rail", MateKind::Mate(mate)),
        poses: Vec::new(),
    })?;

    let free = |name: &str, values: [f64; 3]| {
        column(
            ParamTarget::Free {
                kind: ColumnKind::Length,
            },
            name,
            text(values.map(mm)),
        )
    };
    let mut table = list_input(
        TABLE,
        "Table",
        TABLES
            .iter()
            .enumerate()
            .map(|(k, t)| (table_row(k), t.0))
            .collect(),
    );
    table.params = vec![
        free("Table_X", TABLES.map(|t| t.1)),
        free("Table_Y", TABLES.map(|t| t.2)),
        column(
            ParamTarget::MateValue {
                mate: RIGHT_RAIL_MATE,
                slot: OffsetSlot::X,
            },
            "Right_rail_X",
            text(TABLES.map(|t| mm(RAIL_THICKNESS + t.1))),
        ),
        column(
            ParamTarget::AssemblyProperty {
                key: PropertyKey::PartNumber,
            },
            "",
            text(TABLES.map(|t| t.3)),
        ),
    ];
    // The planks past the 600 table's four are on the wider ones only.
    let wide = TABLES.map(|t| (t.1 / PLANK_WIDTH).round() as usize);
    for k in 0..PLANKS {
        if wide.iter().all(|n| k < *n) {
            continue;
        }
        table.params.push(suppressed(
            plank(k),
            &format!("No_plank_{}", k + 1),
            &wide.map(|n| k >= n),
        ));
    }
    let mut spindle = list_input(
        SPINDLE_INPUT,
        "Spindle",
        SPINDLES
            .iter()
            .enumerate()
            .map(|(k, x)| (spindle_row(k), x.0))
            .collect(),
    );
    spindle.params = vec![column(
        ParamTarget::InstanceInput {
            instance: SPINDLE_INSTANCE,
            input: POWER,
            kind: ColumnKind::Text,
        },
        "",
        text(SPINDLES.map(|x| x.0)),
    )];
    let mut axes = list_input(
        AXES,
        "Axes",
        AXES_ROWS
            .iter()
            .enumerate()
            .map(|(k, n)| (axes_row(k), *n))
            .collect(),
    );
    axes.params = vec![
        suppressed(ROTARY, "No_4th_axis", &[true, false, true]),
        suppressed(TRUNNION_INSTANCE, "No_trunnion", &[true, true, false]),
    ];
    let mut changer = ConfigInput {
        id: TOOL_CHANGER,
        ..ConfigInput::checkbox("Toolchanger", false)
    };
    changer.params = vec![suppressed(RACK_INSTANCE, "No_tool_rack", &[true, false])];
    configure(s, ROUTER, vec![table, spindle, axes, changer])?;

    // The lengths follow the table.
    for k in 0..PLANKS {
        reads(s, plank(k), PLANK_LENGTH, "#Table_Y")?;
    }
    for rail in [LEFT_RAIL, RIGHT_RAIL] {
        reads(s, rail, RAIL_LENGTH, "#Table_Y")?;
    }
    reads(
        s,
        GANTRY_BEAM,
        BEAM_WIDTH,
        &format!("#Table_X + {}", mm(2.0 * RAIL_THICKNESS)),
    )?;
    debug_assert!((y0 - 900.0).abs() < 1e-9);
    s.run(&SetProperties {
        owners: vec![PropertyOwner::Assembly { element: ROUTER }],
        values: vec![(
            PropertyKey::Description,
            PropertyValue::Text("CNC router {Table}, {Spindle} spindle, {Axes}".into()),
        )],
        label: "Edit properties".into(),
    })
}

/// Adds everything to a document whose first tab is the empty Part Studio [`EXTRUSION`].
pub fn build_in(s: &mut dyn Studio) -> Result<(), CommandError> {
    let mut after = EXTRUSION;
    for (id, kind, name) in TABS {
        s.run(&AddElement {
            id,
            kind,
            name: Some(name.into()),
            after: Some(after),
        })?;
        after = id;
    }
    parts(s)?;
    assembly(s)
}

/// A new document holding the sample, as `fixtures/cnc_router.cadrs` stores it.
pub fn document() -> Result<Document, CommandError> {
    let mut doc = Document::empty(DOCUMENT_NAME);
    doc.id = DOCUMENT;
    doc.units.length = cadrs_sketch::units::LengthUnit::Millimeter;
    let mut el = crate::document::Element::part_studio("Extrusion");
    el.id = EXTRUSION;
    doc.elements.push(el);
    let mut h = History::default();
    build_in(&mut DocHistory(&mut doc, &mut h))?;
    Ok(doc)
}

/// The sample as a document file (`fixtures/cnc_router.cadrs`), dated 2026-12-09.
pub fn file(document: Document) -> crate::store::DocumentFile {
    let now = 1_796_774_400;
    crate::store::DocumentFile {
        version: crate::store::SCHEMA_VERSION,
        meta: crate::library::DocumentMeta::new("cadrs", now),
        document,
    }
}
