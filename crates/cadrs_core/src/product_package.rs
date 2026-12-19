//! **Product packages** (`.cadrs-product`): a configured Part Studio published for a CPQ
//! (configure, price, quote) tool, which reads it without CADrs.
//!
//! A ZIP of:
//! - `product.json` ([`Manifest`]): the product's inputs as the customer picks them, with their
//!   defaults, units and [`Limits`], and its [`rules`](Manifest::rules).
//! - `model.cadrs`: the whole document as [`crate::native::pack`] writes it.
//! - `preview.png`: the document's thumbnail, when it has one.
//! - `combinations/<key>/model.glb` and `combinations/<key>/bom.json`: each pre-built combination's model and BOM ([`prebuild`]), listed with its
//!   bill of materials and exploded view in [`Manifest::combinations`]. Each GLB node carries its
//!   part's id as `extras.partId`, the same in every combination.
//!
//! JSON rather than RON: the readers are PHP and TypeScript. `docs/product-package.md` is the
//! format's reference for them.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::configuration::{
    ConfigInput, ConfigValues, Configuration, InputKind, InputValue, ValueKind, ValueLimits,
};
use crate::document::{Document, Element};
use crate::ids::ElementId;
use crate::{DocumentMeta, Store};

/// [`Manifest::format`].
pub const FORMAT: &str = "cadrs-product";
/// [`Manifest::version`]: raised when a reader of the last one would misread the new one.
pub const VERSION: u32 = 1;
/// The file extension, without the dot.
pub const EXTENSION: &str = "cadrs-product";

const MAX_BYTES: u64 = 512 * 1024 * 1024;

/// `product.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// Always [`FORMAT`].
    pub format: String,
    /// [`VERSION`] when written.
    pub version: u32,
    /// The product's name: its Part Studio's.
    pub name: String,
    /// The CADrs that wrote it ("CADrs 0.1.0").
    pub generator: String,
    pub document: Named,
    /// The configured Part Studio in `model.cadrs` that builds the product.
    pub studio: Named,
    /// The inputs in the Configuration panel's order.
    pub inputs: Vec<Input>,
    /// The configuration's rules ([`rules`]), in order.
    #[serde(default)]
    pub rules: Vec<serde_json::Value>,
    /// The studio's first exploded view, in the default combination ([`explode`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub explode: Vec<ExplodeStep>,
    /// The pre-built combinations; empty when there were too many ([`MAX_COMBINATIONS`]).
    #[serde(default)]
    pub combinations: Vec<Combination>,
}

/// One combination built ahead of time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Combination {
    /// "c001", "c002", …: its model is `combinations/<key>/model.glb`, its BOM for the CPQ
    /// `combinations/<key>/bom.json` ([`bom_file`]).
    pub key: String,
    /// Every input's value by input id: an option's id, `true`/`false`, or a number.
    pub values: BTreeMap<String, serde_json::Value>,
    /// The model's entry in the package.
    pub model: String,
    pub bom: Vec<BomRow>,
    /// Each part's properties, by `extras.partId`.
    #[serde(default)]
    pub parts: BTreeMap<String, PartInfo>,
    /// Its exploded view, when the studio has one ([`explode`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub explode: Vec<ExplodeStep>,
    /// Where it stands on the floor ([`Floor`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor: Option<Floor>,
}

/// Where a model stands, from the studio's plane named [`FLOOR_PLANE`], in the GLB's frame
/// (metres, +Y up), as sloworks/cadrs-cpq `docs/package-format.md` "Floor plane (room mode)"
/// reads it. Without the plane there is none: the CPQ stands the model on its box's lowest
/// point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Floor {
    /// The plane's name as written in the model; not read by the CPQ.
    pub name: String,
    /// A point of the plane.
    pub origin: [f64; 3],
    /// A unit vector from the floor into the product.
    pub normal: [f64; 3],
    /// The plane's own x: the product's 0° direction in the room.
    pub x_axis: [f64; 3],
}

/// The name of the plane a product stands on in the CPQ (any case).
pub const FLOOR_PLANE: &str = "cpq-floor-plane";

/// The studio's plane named [`FLOOR_PLANE`], if it has one (not suppressed).
pub fn floor_plane(studio: &Element) -> Option<crate::ids::FeatureId> {
    studio
        .active_features()
        .iter()
        .find(|f| {
            matches!(f.kind, crate::document::FeatureKind::Plane(_))
                && f.name.trim().eq_ignore_ascii_case(FLOOR_PLANE)
        })
        .map(|f| f.id)
}

/// [`Floor`] on `plane` (model millimetres, +Z up; named `name`), its normal turned toward the
/// middle of the combination's GLB.
fn floor_of(glb: &[u8], name: &str, f: &cadrs_sketch::PlaneFrame) -> Floor {
    // GLB's +Y is the Top plane's +Z; millimetres to metres.
    let up = |v: cadrs_sketch::Vec3| [v[0], v[2], -v[1]];
    let origin = up(f.origin.map(|c| c * 1e-3));
    let mut normal = up(f.normal());
    let pts: Vec<[f64; 3]> = crate::glb::read(glb)
        .unwrap_or_default()
        .iter()
        .flat_map(|m| m.triangles.iter().flatten().copied())
        .collect();
    if let Some(&first) = pts.first() {
        let (lo, hi) = pts.iter().fold((first, first), |(lo, hi), p| {
            (
                std::array::from_fn(|i| lo[i].min(p[i])),
                std::array::from_fn(|i| hi[i].max(p[i])),
            )
        });
        let side: f64 = (0..3)
            .map(|i| ((lo[i] + hi[i]) / 2.0 - origin[i]) * normal[i])
            .sum();
        if side < 0.0 {
            normal = normal.map(|c| -c);
        }
    }
    Floor {
        name: name.to_string(),
        origin,
        normal,
        x_axis: up(f.u),
    }
}

/// A step of an exploded view, in the GLB's frame: metres, +Y up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExplodeStep {
    /// The GLB nodes it moves, by `extras.partId`.
    pub parts: Vec<String>,
    /// Steps play in this order, each from where the earlier left its parts.
    pub order: u32,
    /// A unit vector, with `distance`; `None` for a turn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<[f64; 3]>,
    /// m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub distance: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate: Option<ExplodeTurn>,
}

/// A turn about the axis through `point` (m) along `axis` by `angle` (radians).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExplodeTurn {
    pub point: [f64; 3],
    pub axis: [f64; 3],
    pub angle: f64,
}

/// A solid part of a combination.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BomRow {
    pub name: String,
    /// Its GLB node's `extras.partId`.
    #[serde(default)]
    pub parts: Vec<String>,
    #[serde(default)]
    pub part_number: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub material: Option<String>,
    /// mm³.
    #[serde(default)]
    pub volume: Option<f64>,
    /// kg; `None` without a material.
    #[serde(default)]
    pub mass: Option<f64>,
    /// Its colour as shown and in the GLB, `#RRGGBB` with ` 50%` when not opaque: a configured
    /// Appearance's, else the part's.
    #[serde(default)]
    pub appearance: Option<String>,
}

/// A part of a combination, by its GLB node's `extras.partId`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PartInfo {
    pub name: String,
    #[serde(default)]
    pub part_number: Option<String>,
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub appearance: Option<String>,
    /// kg.
    #[serde(default)]
    pub mass: Option<f64>,
    /// mm³.
    #[serde(default)]
    pub volume: Option<f64>,
    /// Every text property set, by its label, combined values read for this combination
    /// ("Price code for CPQ": "TOP-Oak").
    #[serde(default)]
    pub properties: BTreeMap<String, String>,
}

/// An id and the name shown for it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// One input the customer sets. `id` is the configuration input's, stable across republishing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Input {
    pub id: String,
    pub name: String,
    #[serde(flatten)]
    pub kind: Kind,
}

/// What kind of input, and its default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    /// One of named options; `default` is an option's id.
    List {
        options: Vec<Named>,
        default: String,
    },
    /// On or off.
    Checkbox { default: bool },
    /// A number in `unit` ("mm", "deg" or "" for a plain number).
    Value {
        unit: String,
        default: f64,
        #[serde(default)]
        limits: Limits,
        /// The step between values the CPQ offers in the range (1 for whole numbers).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        step: Option<f64>,
    },
}

/// What a Value input may be; empty fields mean no limit.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Limits {
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    /// When not empty, the only values accepted.
    #[serde(default)]
    pub allowed: Vec<f64>,
    /// Whole numbers only.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
}

/// The limits `input` declares (its [`ValueLimits`]; none for a List or a Checkbox).
pub fn limits(input: &ConfigInput) -> Limits {
    match &input.kind {
        InputKind::Value { limits, .. } => Limits {
            min: limits.min,
            max: limits.max,
            allowed: limits.allowed.clone(),
            whole: limits.whole,
        },
        _ => Limits::default(),
    }
}

/// The configuration's rules as JSON, in order: `name`, `enabled`, `when` (`{input, op, value}`:
/// an input id, `=` `!=` `<` `<=` `>` `>=`, and an option id, true/false or a number in mm or
/// degrees; left out: always) and `then` (`{restrict, min, max, allowed}`: a List's allowed
/// option ids, a Value's range and allowed values).
pub fn rules(config: &Configuration) -> Vec<serde_json::Value> {
    use crate::configuration::{CompareOp, Effect};
    use serde_json::json;
    config
        .rules
        .iter()
        .map(|r| {
            let mut out = json!({
                "name": if r.name.is_empty() { config.rule_text(r) } else { r.name.clone() },
                "enabled": r.enabled,
                "text": config.rule_text(r),
            });
            if let Some(c) = &r.when
                && let Some(input) = config.input(c.input)
            {
                let op = match c.op {
                    CompareOp::Eq => "=",
                    CompareOp::Ne => "!=",
                    CompareOp::Lt => "<",
                    CompareOp::Le => "<=",
                    CompareOp::Gt => ">",
                    CompareOp::Ge => ">=",
                };
                let value = match &input.kind {
                    InputKind::List { rows, .. } => rows
                        .iter()
                        .find(|x| x.name.trim().eq_ignore_ascii_case(c.value.trim()))
                        .map(|x| serde_json::Value::from(x.id.to_string()))
                        .unwrap_or_default(),
                    InputKind::Checkbox { .. } => matches!(
                        c.value.trim().to_ascii_lowercase().as_str(),
                        "on" | "true" | "yes" | "1" | "checked"
                    )
                    .into(),
                    InputKind::Value { kind, .. } => {
                        cadrs_sketch::units::eval(&c.value, kind.quantity())
                            .map(serde_json::Value::from)
                            .unwrap_or_default()
                    }
                };
                out["when"] = json!({ "input": c.input.to_string(), "op": op, "value": value });
            }
            out["then"] = match &r.then {
                Effect::Limit { input, limits } => json!({
                    "restrict": input.to_string(),
                    "min": limits.min,
                    "max": limits.max,
                    "allowed": limits.allowed,
                }),
                Effect::Rows { input, rows } => json!({
                    "restrict": input.to_string(),
                    "allowed": rows.iter().map(|x| x.to_string()).collect::<Vec<_>>(),
                }),
            };
            out
        })
        .collect()
}

/// The document's Part Studios that have a configuration, which [`pack`] can publish.
pub fn studios(doc: &Document) -> Vec<&Element> {
    doc.elements
        .iter()
        .filter(|e| e.configuration().is_some())
        .collect()
}

/// The manifest for `studio` of `doc`, a Part Studio or Assembly; one without a configuration
/// has no inputs and one combination (why not: no such studio).
pub fn manifest(doc: &Document, studio: ElementId) -> Result<Manifest, String> {
    let element = doc
        .element(studio)
        .filter(|e| e.is_studio())
        .ok_or_else(|| "The Part Studio is not in the document".to_string())?;
    let configuration = &element.configuration;
    Ok(Manifest {
        format: FORMAT.into(),
        version: VERSION,
        name: element.name.clone(),
        generator: format!("CADrs {}", env!("CARGO_PKG_VERSION")),
        document: Named {
            id: doc.id.to_string(),
            name: doc.name.clone(),
        },
        studio: Named {
            id: element.id.to_string(),
            name: element.name.clone(),
        },
        inputs: configuration.inputs.iter().map(input).collect(),
        rules: rules(configuration),
        explode: Vec::new(),
        combinations: Vec::new(),
    })
}

/// Most combinations [`combinations`] pre-builds.
pub const MAX_COMBINATIONS: usize = 200;

/// Every combination of the inputs that the rules allow: each List row, both Checkbox states,
/// and a Value's allowed values, each whole number of a whole-number range, or its default
/// alone (why not: more than [`MAX_COMBINATIONS`]).
pub fn combinations(config: &Configuration) -> Result<Vec<ConfigValues>, String> {
    let choices: Vec<(&ConfigInput, Vec<InputValue>)> = config
        .inputs
        .iter()
        .map(|i| {
            let values = match &i.kind {
                InputKind::List { rows, .. } => {
                    rows.iter().map(|r| InputValue::Row(r.id)).collect()
                }
                InputKind::Checkbox { .. } => {
                    vec![InputValue::Checked(false), InputValue::Checked(true)]
                }
                InputKind::Value {
                    default, limits, ..
                } => value_choices(limits, *default)
                    .into_iter()
                    .map(InputValue::Number)
                    .collect(),
            };
            (i, values)
        })
        .filter(|(_, v)| !v.is_empty())
        .collect();
    let count = choices
        .iter()
        .try_fold(1usize, |n, (_, v)| n.checked_mul(v.len()))
        .unwrap_or(usize::MAX);
    if count > MAX_COMBINATIONS {
        return Err(format!(
            "{count} combinations, more than the {MAX_COMBINATIONS} that can be pre-built"
        ));
    }
    let mut out = vec![ConfigValues::default()];
    for (input, values) in choices {
        out = out
            .iter()
            .flat_map(|base| {
                values.iter().map(move |v| {
                    let mut c = base.clone();
                    c.set(input.id, v.clone());
                    c
                })
            })
            .collect();
    }
    out.retain(|c| config.rule_problem(c).is_none());
    Ok(out)
}

/// The values of a Value input pre-built: its allowed values, each whole number of a bounded
/// whole-number range ([`MAX_COMBINATIONS`] at most), else its default.
pub fn value_choices(limits: &ValueLimits, default: f64) -> Vec<f64> {
    if !limits.allowed.is_empty() {
        return limits.allowed.clone();
    }
    if limits.whole
        && let (Some(lo), Some(hi)) = (limits.min, limits.max)
    {
        let (lo, hi) = (lo.ceil(), hi.floor());
        if lo <= hi && hi - lo < MAX_COMBINATIONS as f64 {
            return (0..=(hi - lo) as usize).map(|k| lo + k as f64).collect();
        }
    }
    vec![default]
}

/// A combination built: its entry in the manifest and its model.
#[derive(Debug, Clone)]
pub struct Prebuilt {
    pub combination: Combination,
    pub glb: Vec<u8>,
}

/// Builds `studio` of `doc` in each of `combinations` with the rebuild session `r`: a GLB of its
/// solid parts and its instances' (each node's `extras.partId`: [`part_key`]), their bill of
/// materials, and its first exploded view ([`explode`]). Why not: a combination that fails to
/// build.
pub fn prebuild(
    r: &mut crate::rebuild::Rebuilder,
    doc: &Document,
    studio: ElementId,
    combinations: &[ConfigValues],
) -> Result<Vec<Prebuilt>, String> {
    use crate::rebuild::exchange::{ExportItem, ExportRequest, ModelFormat};
    let mut out = Vec::new();
    for (n, values) in combinations.iter().enumerate() {
        let key = format!("c{:03}", n + 1);
        let mut doc = doc.clone();
        crate::configuration::activate(&mut doc, studio, values).map_err(|e| e.to_string())?;
        crate::configuration::refresh_copies(&mut doc);
        let el = doc
            .element(studio)
            .ok_or_else(|| "The Part Studio is not in the document".to_string())?;
        let mut items = Vec::new();
        let mut bom = Vec::new();
        let mut parts = BTreeMap::new();
        if el.has_own_parts() {
            let features = Arc::new(el.active_features());
            let build = r.rebuild(&features);
            if let Some((_, why)) = build.errors.first() {
                return Err(format!("{}: {why}", describe(el, values)));
            }
            let props = el.part_props();
            for p in build.parts.iter().filter(|p| {
                p.kind == crate::PartKind::Solid && !crate::publish::out_of_bom(&build, p.id)
            }) {
                let name = crate::parts::display_name(p, props).to_string();
                let id = part_key(p.id);
                items.push(ExportItem {
                    features: features.clone(),
                    part: p.id,
                    name: name.clone(),
                    pose: None,
                    source: (el.id, p.id),
                    source_name: name,
                    color: Some(crate::appearance::part_appearance(p, props)),
                    id: Some(id.clone()),
                });
                let look = crate::appearance::part_appearance(p, props);
                let mut row = bom_row(p, props, id.clone(), look);
                parts.insert(id, part_info(&doc, el.id, p, &build, &mut row));
                bom.push(row);
            }
        }
        let occurrences = crate::assembly::structure::occurrences(&doc, &el.assembly);
        let mut builds: Vec<(
            ElementId,
            Arc<Vec<crate::document::Feature>>,
            crate::rebuild::Build,
        )> = Vec::new();
        for o in occurrences.iter().filter(|o| !o.own && !o.hidden) {
            let Some(source) = doc.element(o.element) else {
                continue;
            };
            let k = match builds.iter().position(|(e, ..)| *e == o.element) {
                Some(k) => k,
                None => {
                    let features = Arc::new(source.active_part_features());
                    let build = r.rebuild(&features);
                    builds.push((o.element, features, build));
                    builds.len() - 1
                }
            };
            let (_, features, build) = &builds[k];
            let Some(p) = build.part(o.part) else {
                continue;
            };
            if p.kind != crate::PartKind::Solid {
                continue;
            }
            let props = source.part_props();
            let name = crate::parts::display_name(p, props).to_string();
            let id = o.id.to_string();
            let look = o
                .appearance
                .unwrap_or_else(|| crate::appearance::part_appearance(p, props));
            items.push(ExportItem {
                features: features.clone(),
                part: o.part,
                name: format!("{name} <{}>", o.index),
                pose: Some(o.pose),
                source: (o.element, o.part),
                source_name: name,
                color: Some(look),
                id: Some(id.clone()),
            });
            let mut row = bom_row(p, props, id.clone(), look);
            parts.insert(id, part_info(&doc, o.element, p, build, &mut row));
            bom.push(row);
        }
        if items.is_empty() {
            return Err(format!(
                "{}: no solid part to publish",
                describe(el, values)
            ));
        }
        let glb = r
            .export_files(&ExportRequest::new(ModelFormat::Glb, &key, items))?
            .into_iter()
            .next()
            .map(|f| f.bytes)
            .unwrap_or_default();
        let floor = floor_plane(el).and_then(|id| {
            let name = el.feature(id).map(|f| f.name.clone()).unwrap_or_default();
            let plane = r
                .rebuild(&Arc::new(el.active_features()))
                .planes
                .get(&id)
                .copied()?;
            Some(floor_of(&glb, &name, &plane))
        });
        out.push(Prebuilt {
            combination: Combination {
                values: json_values(el, values),
                model: format!("combinations/{key}/model.glb"),
                explode: explode(el, &occurrences),
                floor,
                key,
                bom,
                parts,
            },
            glb,
        });
    }
    Ok(out)
}

/// A studio's own part as a GLB node's `extras.partId`: its feature and index, the same in
/// every combination.
pub fn part_key(p: crate::ids::PartId) -> String {
    format!("{}-{}", p.feature.0, p.index)
}

fn part_info(
    doc: &Document,
    element: ElementId,
    p: &crate::Part,
    build: &crate::rebuild::Build,
    row: &mut BomRow,
) -> PartInfo {
    use crate::properties::{self as pr, PropertyKey, PropertyOwner};
    let owner = PropertyOwner::Part {
        element,
        part: p.id,
    };
    let text = |k| Some(pr::text(doc, owner, k, Some(build))).filter(|t| !t.is_empty());
    let mut properties = doc
        .properties
        .all_keys()
        .into_iter()
        .filter(|k| k.is_text() && *k != PropertyKey::Name)
        .filter_map(|k| Some((k.label(&doc.properties), text(k)?)))
        .collect::<BTreeMap<_, _>>();
    let solid = p.solid.as_arc();
    if !properties.contains_key(AREA) {
        if let Some(a) = flat_area_m2(solid) {
            properties.insert(AREA.into(), a);
        }
    }
    if !properties.contains_key(LENGTH) {
        if let Some(l) = length_m(solid) {
            properties.insert(LENGTH.into(), l);
        }
    }
    // A standard content part's Part number and Description are on it, not in its studio's props.
    let part_number = text(PropertyKey::PartNumber);
    row.part_number = row.part_number.take().or_else(|| part_number.clone());
    row.description = row
        .description
        .take()
        .or_else(|| text(PropertyKey::Description));
    PartInfo {
        name: row.name.clone(),
        part_number,
        material: row.material.clone(),
        appearance: row.appearance.clone(),
        mass: row.mass,
        volume: row.volume,
        properties,
    }
}

/// The part property the CPQ multiplies a per-m² price by.
pub const AREA: &str = "Area m²";

/// The part property the CPQ multiplies a per-metre price by.
pub const LENGTH: &str = "Length m";

/// A part's longest side in m (in its caps' frame for a flat profile), as [`flat_area_m2`]
/// writes it; `None` for a solid with no points.
pub fn length_m(solid: &crate::solid::Solid) -> Option<String> {
    let mm = crate::manufacture::part_summary(solid, "", None).size[0];
    (mm > 0.0).then(|| metres(mm / 1e3))
}

/// Up to six decimals, trailing zeros dropped.
fn metres(v: f64) -> String {
    let text = format!("{v:.6}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A part's largest flat side in m², faces in one plane facing one way added up (holes left
/// out); `None` without a planar face.
pub fn flat_area_m2(solid: &crate::solid::Solid) -> Option<String> {
    use crate::solid::dot;
    let planes: Vec<(usize, cadrs_sketch::PlaneFrame)> = solid
        .faces
        .iter()
        .enumerate()
        .filter_map(|(i, f)| Some((i, f.plane?)))
        .collect();
    let mm2 = planes
        .iter()
        .map(|(_, a)| {
            let (n, at) = (a.normal(), dot(a.origin, a.normal()));
            planes
                .iter()
                .filter(|(_, b)| {
                    dot(b.normal(), n) > 1.0 - 1e-6 && (dot(b.origin, n) - at).abs() < 1e-6
                })
                .map(|(j, _)| crate::manufacture::face_area(solid, *j))
                .sum::<f64>()
        })
        .fold(None, |m: Option<f64>, a| Some(m.map_or(a, |m| m.max(a))))?;
    Some(metres(mm2 / 1e6))
}

fn bom_row(
    p: &crate::Part,
    props: &[crate::document::PartProps],
    id: String,
    look: crate::appearance::Appearance,
) -> BomRow {
    let own = crate::parts::effective_props(p, props);
    let material = own.as_ref().and_then(|o| o.material.clone()).or_else(|| {
        let src = p.source?;
        props.iter().find(|q| q.part == src)?.material.clone()
    });
    let text = |key| {
        own.as_ref()
            .and_then(|o| o.properties.text(key))
            .map(str::to_string)
    };
    let volume = p.mass.map(|m| m.volume);
    BomRow {
        name: crate::parts::display_name(p, props).to_string(),
        parts: vec![id],
        appearance: Some(look.text()),
        part_number: text(crate::properties::PropertyKey::PartNumber),
        description: text(crate::properties::PropertyKey::Description),
        mass: volume
            .zip(material.as_ref())
            .map(|(v, m)| v * m.density_kg_mm3()),
        material: material.map(|m| m.name),
        volume,
    }
}

/// The first exploded view of `studio` as steps on GLB nodes: each step moves every part of its
/// instances (`occurrences`, by [`crate::assembly::structure::Occurrence::top`]), turned to the
/// GLB's +Y up and in metres. Empty without one.
pub fn explode(
    studio: &Element,
    occurrences: &[crate::assembly::structure::Occurrence],
) -> Vec<ExplodeStep> {
    use crate::assembly::explode::ExplodeMotion;
    // GLB's +Y is the Top plane's +Z (`rebuild::exchange`'s turn about X by -90°).
    let up = |v: cadrs_sketch::Vec3| [v[0], v[2], -v[1]];
    let m = |v: cadrs_sketch::Vec3| up(v.map(|c| c * 1e-3));
    let Some(view) = studio.assembly.exploded_views.first() else {
        return Vec::new();
    };
    view.steps
        .iter()
        .enumerate()
        .filter_map(|(k, step)| {
            let parts: Vec<String> = occurrences
                .iter()
                .filter(|o| step.instances.contains(&o.top) && !o.hidden)
                .map(|o| {
                    if o.own {
                        part_key(o.part)
                    } else {
                        o.id.to_string()
                    }
                })
                .collect();
            if parts.is_empty() {
                return None;
            }
            let order = k as u32 + 1;
            Some(match step.motion {
                ExplodeMotion::Translate {
                    direction,
                    distance,
                } => ExplodeStep {
                    parts,
                    order,
                    direction: Some(up(direction)),
                    distance: Some(distance * 1e-3),
                    rotate: None,
                },
                ExplodeMotion::Rotate { point, axis, angle } => ExplodeStep {
                    parts,
                    order,
                    direction: None,
                    distance: None,
                    rotate: Some(ExplodeTurn {
                        point: m(point),
                        axis: up(axis),
                        angle,
                    }),
                },
            })
        })
        .collect()
}

/// [`prebuild`] on a thread of its own with a rebuild session of its own, for every combination
/// of `studio` of `doc`. Not on the rebuild worker: activating an assembly's combination
/// re-solves its mates through [`crate::rebuild::build`], which queues on the worker and waits,
/// so a job on the worker waited on itself and never finished.
pub fn prebuild_job(
    doc: &Document,
    studio: ElementId,
) -> Result<crate::rebuild::PendingJob<Result<Vec<Prebuilt>, String>>, String> {
    let el = doc
        .element(studio)
        .ok_or_else(|| "The Part Studio is not in the document".to_string())?;
    let combos = combinations(&el.configuration)?;
    let doc = doc.clone();
    Ok(crate::rebuild::run_in_background(move || {
        prebuild(&mut crate::rebuild::Rebuilder::new(), &doc, studio, &combos)
    }))
}

/// "Top Oak, Shelf on, Length 1200": a combination for a message.
fn describe(studio: &Element, values: &ConfigValues) -> String {
    let config = &studio.configuration;
    config
        .inputs
        .iter()
        .map(|i| match i.resolve_value(values.get(i.id)) {
            crate::configuration::Resolved::Row(r) => {
                format!(
                    "{} {}",
                    i.name,
                    i.row_names().get(r).cloned().unwrap_or_default()
                )
            }
            crate::configuration::Resolved::Checked(c) => {
                format!("{} {}", i.name, if c { "on" } else { "off" })
            }
            crate::configuration::Resolved::Number(x) => format!("{} {x}", i.name),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn json_values(studio: &Element, values: &ConfigValues) -> BTreeMap<String, serde_json::Value> {
    studio
        .configuration
        .inputs
        .iter()
        .map(|i| {
            let v = match i.resolve_value(values.get(i.id)) {
                crate::configuration::Resolved::Row(r) => match &i.kind {
                    InputKind::List { rows, .. } => rows
                        .get(r)
                        .map(|r| serde_json::Value::from(r.id.to_string()))
                        .unwrap_or_default(),
                    _ => serde_json::Value::Null,
                },
                crate::configuration::Resolved::Checked(c) => c.into(),
                crate::configuration::Resolved::Number(x) => x.into(),
            };
            (i.id.to_string(), v)
        })
        .collect()
}

fn input(i: &ConfigInput) -> Input {
    let kind = match &i.kind {
        InputKind::List { rows, default } => Kind::List {
            options: rows
                .iter()
                .map(|r| Named {
                    id: r.id.to_string(),
                    name: r.name.clone(),
                })
                .collect(),
            default: rows
                .get(*default)
                .or(rows.first())
                .map(|r| r.id.to_string())
                .unwrap_or_default(),
        },
        InputKind::Checkbox { default } => Kind::Checkbox { default: *default },
        InputKind::Value {
            kind,
            default,
            limits: l,
        } => Kind::Value {
            unit: match kind {
                ValueKind::Length => "mm",
                ValueKind::Angle => "deg",
                ValueKind::Number => "",
            }
            .into(),
            default: *default,
            limits: limits(i),
            step: l.whole.then_some(1.0),
        },
    };
    Input {
        id: i.id.to_string(),
        name: i.name.clone(),
        kind,
    }
}

/// The bytes of a `.cadrs-product` file publishing `studio` of `doc`.
pub fn pack(
    doc: &Document,
    meta: &DocumentMeta,
    store: &Store,
    studio: ElementId,
    prebuilt: &[Prebuilt],
) -> Result<Vec<u8>, String> {
    let mut manifest = manifest(doc, studio)?;
    manifest.combinations = prebuilt.iter().map(|p| p.combination.clone()).collect();
    manifest.explode = prebuilt
        .first()
        .map(|p| p.combination.explode.clone())
        .unwrap_or_default();
    let model = crate::native::pack(doc, meta, store, true)?;
    let preview = match cadrs_fs::read(store.thumbnail_path(doc.id)) {
        Ok(bytes) => Some(bytes),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.to_string()),
    };
    let entries = vec![
        (
            "product.json",
            serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
        ),
        ("model.cadrs", model),
    ];
    let mut entries: Vec<(String, Vec<u8>)> = entries
        .into_iter()
        .map(|(n, b)| (n.to_string(), b))
        .collect();
    entries.extend(preview.map(|p| ("preview.png".to_string(), p)));
    for p in prebuilt {
        let c = &p.combination;
        entries.push((c.model.clone(), p.glb.clone()));
        entries.push((
            format!("combinations/{}/bom.json", c.key),
            serde_json::to_vec_pretty(&bom_file(doc, studio, c)).map_err(|e| e.to_string())?,
        ));
    }
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        // `model.cadrs` is a ZIP already: deflating it again gains nothing.
        let method = if name == "model.cadrs" {
            zip::CompressionMethod::Stored
        } else {
            zip::CompressionMethod::Deflated
        };
        zip.start_file(
            name,
            zip::write::SimpleFileOptions::default().compression_method(method),
        )
        .map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    Ok(zip.finish().map_err(|e| e.to_string())?.into_inner())
}

/// A combination's `bom.json` in the shape of the MCP `get_bom` that the CPQ prices by:
/// `properties` (the product's Part number and Description), `parts` (each part's part number
/// and text properties, by `extras.partId`, with "Price code for CPQ") and `rows`, one per BOM
/// row, with its `quantity`, `parts` and `cells` by column label; and its exploded view's moves
/// (`explode`, as in [`Combination::explode`]).
pub fn bom_file(doc: &Document, studio: ElementId, c: &Combination) -> serde_json::Value {
    use crate::properties::{self as pr, PropertyKey, PropertyOwner};
    use serde_json::json;
    let owner = PropertyOwner::Assembly { element: studio };
    let parts: serde_json::Map<String, serde_json::Value> = c
        .parts
        .iter()
        .map(|(id, p)| {
            let mut props = p.properties.clone();
            props.entry("Name".into()).or_insert_with(|| p.name.clone());
            if let Some(m) = &p.material {
                props.entry("Material".into()).or_insert_with(|| m.clone());
            }
            (
                id.clone(),
                json!({ "partNumber": p.part_number, "properties": props }),
            )
        })
        .collect();
    let rows: Vec<serde_json::Value> = c
        .bom
        .iter()
        .map(|r| {
            let mut cells = serde_json::Map::new();
            cells.insert("Name".into(), r.name.clone().into());
            for (label, v) in [
                ("Part number", &r.part_number),
                ("Description", &r.description),
                ("Material", &r.material),
                ("Appearance", &r.appearance),
            ] {
                if let Some(v) = v {
                    cells.insert(label.into(), v.clone().into());
                }
            }
            if let Some(m) = r.mass {
                cells.insert("Mass".into(), json!({ "value": m, "unit": "kg" }));
            }
            json!({ "quantity": r.parts.len().max(1), "parts": r.parts, "cells": cells })
        })
        .collect();
    json!({
        "properties": {
            "Part number": pr::text(doc, owner, PropertyKey::PartNumber, None),
            "Description": pr::text(doc, owner, PropertyKey::Description, None),
        },
        "parts": parts,
        "rows": rows,
        // The viewer's Explode button plays these: moves and turns.
        "explode": c.explode,
    })
    .as_object()
    .cloned()
    .map(|mut o| {
        // Where the model stands on the floor (none without a cpq-floor-plane).
        if let Some(f) = &c.floor {
            o.insert("floor".into(), json!(f));
        }
        serde_json::Value::Object(o)
    })
    .unwrap_or_default()
}

/// A `.cadrs-product` file read back.
pub struct Package {
    pub manifest: Manifest,
    /// `model.cadrs`, for [`crate::native::unpack`].
    pub model: Vec<u8>,
    pub preview: Option<Vec<u8>>,
    /// Each pre-built combination's GLB, in [`Manifest::combinations`]' order.
    pub models: Vec<Vec<u8>>,
}

/// Reads the bytes of a `.cadrs-product` file ([`pack`]).
pub fn unpack(bytes: &[u8]) -> Result<Package, String> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Product package exceeds size limit".into());
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut read = |name: &str| -> Result<Option<Vec<u8>>, String> {
        let mut entry = match zip.by_name(name) {
            Ok(entry) => entry,
            Err(zip::result::ZipError::FileNotFound) => return Ok(None),
            Err(e) => return Err(e.to_string()),
        };
        if entry.size() > MAX_BYTES {
            return Err("Product package exceeds size limit".into());
        }
        let mut out = Vec::new();
        entry
            .by_ref()
            .take(MAX_BYTES)
            .read_to_end(&mut out)
            .map_err(|e| e.to_string())?;
        Ok(Some(out))
    };
    let manifest: Manifest = serde_json::from_slice(
        &read("product.json")?.ok_or("Not a product package: no product.json")?,
    )
    .map_err(|e| e.to_string())?;
    if manifest.format != FORMAT {
        return Err(format!("Not a product package: format {}", manifest.format));
    }
    if manifest.version > VERSION {
        return Err(format!(
            "Product package version {} is newer than this CADrs reads ({VERSION})",
            manifest.version
        ));
    }
    let model = read("model.cadrs")?.ok_or("Product package has no model.cadrs")?;
    let models = manifest
        .combinations
        .iter()
        .map(|c| read(&c.model)?.ok_or_else(|| format!("Product package has no {}", c.model)))
        .collect::<Result<_, _>>()?;
    Ok(Package {
        preview: read("preview.png")?,
        manifest,
        model,
        models,
    })
}

/// The parts the CPQ can't price, as "combination: part" ("Size Large: Top"): those with
/// neither a [`PRICE_CODE`] nor a part number in that combination.
pub fn unpriced(studio: &Element, prebuilt: &[Prebuilt]) -> Vec<String> {
    let mut out = Vec::new();
    for p in prebuilt {
        let c = &p.combination;
        let label = combination_label(studio, c);
        for row in &c.bom {
            let coded = row.parts.iter().any(|id| {
                c.parts.get(id).is_some_and(|info| {
                    info.properties
                        .get(PRICE_CODE)
                        .is_some_and(|v| !v.trim().is_empty())
                        || info
                            .part_number
                            .as_deref()
                            .is_some_and(|v| !v.trim().is_empty())
                })
            }) || row
                .part_number
                .as_deref()
                .is_some_and(|v| !v.trim().is_empty());
            if !coded {
                let line = format!("{label}: {}", row.name);
                if !out.contains(&line) {
                    out.push(line);
                }
            }
        }
    }
    out
}

/// "Configuration config2, Painted on": a combination's values by name, for a message.
fn combination_label(studio: &Element, c: &Combination) -> String {
    let parts: Vec<String> = studio
        .configuration
        .inputs
        .iter()
        .filter_map(|i| {
            let v = c.values.get(&i.id.to_string())?;
            let shown = match (&i.kind, v) {
                (InputKind::List { rows, .. }, serde_json::Value::String(id)) => rows
                    .iter()
                    .find(|r| r.id.to_string() == *id)
                    .map(|r| r.name.clone())?,
                (_, serde_json::Value::Bool(b)) => if *b { "on" } else { "off" }.to_string(),
                (_, v) => v.to_string(),
            };
            Some(format!("{} {shown}", i.name))
        })
        .collect();
    if parts.is_empty() {
        c.key.clone()
    } else {
        parts.join(", ")
    }
}

/// The custom part property a CPQ prices a part by.
pub const PRICE_CODE: &str = "Price code for CPQ";

/// A part whose price code the publish dialog asks for.
#[derive(Debug, Clone, PartialEq)]
pub struct PricedPart {
    pub owner: crate::properties::PropertyOwner,
    pub name: String,
    /// Its [`PRICE_CODE`] as typed (a combined value's `{…}` kept), empty when not set.
    pub code: String,
    /// Its part number, which the CPQ prices it by when it has no code (empty: none).
    pub part_number: String,
    /// The combinations ("Size Large") where it has neither a price code nor a part number,
    /// so the CPQ couldn't price it ("" for a studio without combinations).
    pub gaps: Vec<String>,
    /// The combinations where it has no [`PRICE_CODE`] (part number or not): not empty means
    /// its price code isn't fully defined ("" for a studio without combinations).
    pub missing: Vec<String>,
}

/// The [`PRICE_CODE`] property's definition in `doc`, by name (any case).
pub fn price_code_key(doc: &Document) -> Option<crate::properties::PropertyKey> {
    doc.properties
        .definitions
        .iter()
        .find(|d| d.name.trim().eq_ignore_ascii_case(PRICE_CODE))
        .map(|d| crate::properties::PropertyKey::Custom(d.id))
}

/// The solid parts `studio` of `doc` shows in any of its combinations, each once (an
/// instance's by its source part on its own tab), with their price codes, and the combinations
/// where the CPQ couldn't price them (no price code and no part number there).
pub fn priced_parts(doc: &Document, studio: ElementId) -> Vec<PricedPart> {
    use crate::properties::{self as pr, PropertyKey};
    let Some(el) = doc.element(studio) else {
        return Vec::new();
    };
    let key = price_code_key(doc);
    // Each combination, or the studio as it is when it has none (or too many to walk).
    let combos: Vec<Option<ConfigValues>> = match combinations(&el.configuration) {
        Ok(c) if !el.configuration.is_empty() && !c.is_empty() => c.into_iter().map(Some).collect(),
        _ => vec![None],
    };
    let mut out: Vec<PricedPart> = Vec::new();
    for values in &combos {
        let mut d = doc.clone();
        if let Some(v) = values {
            if crate::configuration::activate(&mut d, studio, v).is_err() {
                continue;
            }
            crate::configuration::refresh_copies(&mut d);
        }
        let label = match (values, d.element(studio)) {
            (Some(v), Some(e)) => describe(e, v),
            _ => String::new(),
        };
        for (owner, read, build) in shown_parts(&d, studio) {
            let i = match out.iter().position(|p| p.owner == owner) {
                Some(i) => i,
                None => {
                    out.push(PricedPart {
                        owner,
                        name: pr::name(&d, read, Some(&build)),
                        code: key
                            .map(|k| pr::typed(doc, owner, k, None))
                            .unwrap_or_default(),
                        part_number: pr::text(&d, read, PropertyKey::PartNumber, Some(&build))
                            .trim()
                            .to_string(),
                        gaps: Vec::new(),
                        missing: Vec::new(),
                    });
                    out.len() - 1
                }
            };
            let has = |k: PropertyKey| !pr::text(&d, read, k, Some(&build)).trim().is_empty();
            if !key.is_some_and(has) && !out[i].missing.contains(&label) {
                out[i].missing.push(label.clone());
            }
            if !key.is_some_and(has)
                && !has(PropertyKey::PartNumber)
                && !out[i].gaps.contains(&label)
            {
                out[i].gaps.push(label.clone());
            }
        }
    }
    out
}

/// The solid parts `studio` of `doc` shows as it is: each as (the part on its own tab, the
/// part as shown — a configured instance's on its configuration's copy, the build that has
/// it).
fn shown_parts(
    doc: &Document,
    studio: ElementId,
) -> Vec<(
    crate::properties::PropertyOwner,
    crate::properties::PropertyOwner,
    Arc<crate::rebuild::Build>,
)> {
    use crate::properties::PropertyOwner;
    let Some(el) = doc.element(studio) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if el.has_own_parts() {
        let build = crate::rebuild::build(&el.active_features());
        for p in build.parts.iter().filter(|p| {
            p.kind == crate::PartKind::Solid && !crate::publish::out_of_bom(&build, p.id)
        }) {
            let owner = PropertyOwner::Part {
                element: studio,
                part: p.id,
            };
            out.push((owner, owner, build.clone()));
        }
    }
    let mut builds: Vec<(ElementId, Arc<crate::rebuild::Build>)> = Vec::new();
    for o in crate::assembly::structure::occurrences(doc, &el.assembly)
        .iter()
        .filter(|o| !o.own && !o.hidden)
    {
        // By its own tab, not the configuration's copy: a code set on the copy would hold in
        // that one configuration only.
        let tab = crate::configuration::tab_of(doc, o.element);
        // (A standard content part's studio is the document's standard content.)
        let Some(source) = doc
            .element(o.element)
            .or_else(|| doc.standard_part(o.element).map(|p| &p.element))
        else {
            continue;
        };
        let build = match builds.iter().find(|(e, _)| *e == o.element) {
            Some((_, b)) => b.clone(),
            None => {
                let b = crate::rebuild::build(&source.active_part_features());
                builds.push((o.element, b.clone()));
                b
            }
        };
        if build
            .part(o.part)
            .is_some_and(|p| p.kind == crate::PartKind::Solid)
        {
            let owner = PropertyOwner::Part {
                element: tab,
                part: o.part,
            };
            let read = PropertyOwner::Part {
                element: o.element,
                part: o.part,
            };
            out.push((owner, read, build));
        }
    }
    out
}

/// Sets parts' [`PRICE_CODE`], adding the property to the document first when it has none:
/// one undo step.
#[derive(Debug, Clone)]
pub struct SetPriceCodes {
    pub codes: Vec<(crate::properties::PropertyOwner, String)>,
}

impl crate::command::Command for SetPriceCodes {
    fn label(&self) -> String {
        format!("Set {PRICE_CODE}")
    }
    fn scope(&self) -> crate::command::Scope {
        crate::command::Scope::Whole
    }
    fn apply(&self, doc: &mut Document) -> Result<(), crate::command::CommandError> {
        use crate::properties::{
            AddPropertyDefinition, PropertyKind, PropertyValue, SetProperties,
        };
        let key = match price_code_key(doc) {
            Some(k) => k,
            None => {
                AddPropertyDefinition {
                    name: PRICE_CODE.into(),
                    kind: PropertyKind::Text,
                }
                .apply(doc)?;
                price_code_key(doc).ok_or_else(|| {
                    crate::command::CommandError::Invalid(format!("no {PRICE_CODE} property"))
                })?
            }
        };
        for (owner, code) in &self.codes {
            SetProperties {
                owners: vec![*owner],
                values: vec![(key, PropertyValue::Text(code.trim().to_string()))],
                label: String::new(),
            }
            .apply(doc)?;
        }
        Ok(())
    }
}
