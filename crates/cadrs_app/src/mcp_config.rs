//! The MCP server's configuration tools ([`cadrs_core::configuration`]): read a Part Studio's
//! configuration, define it whole, pick the one it shows, and set assembly instances'. Inputs,
//! rows and parameters are named as the Configuration panel shows them; each change is one
//! undo step of the open document.

use std::collections::BTreeMap;

use bevy::prelude::*;
use cadrs_core::configuration::{
    self as cfg, CellValue, ConfigInput, ConfigValues, Configuration, ConfiguredParam,
    EditConfiguration, InputKind, InputValue, InstanceConfiguration, ListRow, ParamTarget,
    SetActiveConfiguration, SetInstanceConfiguration, ValueLimits,
};
use cadrs_core::document::Element;
use cadrs_core::variables::VariableType;
use cadrs_core::{ConfigInputId, ConfigRowId, ElementId};
use cadrs_mcp::tools;
use cadrs_sketch::units::{Quantity, Units};
use serde_json::{Value, json};

use crate::mcp::{assembly, describe_assembly, doc, doc_mut, part_studio};

fn units(world: &World) -> Units {
    world.resource::<crate::WorkspaceUnits>().0
}

fn studio_el(world: &World, name: Option<&str>) -> Result<(ElementId, Element), String> {
    let d = doc(world)?;
    let id = part_studio(d, name)?;
    let el = d.doc.element(id).ok_or("the Part Studio is gone")?.clone();
    Ok((id, el))
}

/// A JSON value as an expression of quantity `q` (a number takes the workspace unit).
fn expr_of(v: &Value, q: Option<Quantity>, units: &Units) -> Result<String, String> {
    let t = match q {
        Some(Quantity::Length) => VariableType::Length,
        Some(Quantity::Angle) => VariableType::Angle,
        _ => VariableType::Number,
    };
    match v {
        Value::String(s) if !s.trim().is_empty() => Ok(t.with_unit(s, units)),
        Value::Number(n) => Ok(t.with_unit(&n.to_string(), units)),
        _ => Err(format!("{v} is not an expression or a number")),
    }
}

fn bool_of(v: &Value) -> Result<bool, String> {
    match v {
        Value::Bool(b) => Ok(*b),
        Value::Number(n) => Ok(n.as_f64().is_some_and(|x| x != 0.0)),
        Value::String(s) if s.eq_ignore_ascii_case("true") => Ok(true),
        Value::String(s) if s.eq_ignore_ascii_case("false") => Ok(false),
        _ => Err(format!("{v} is not true or false")),
    }
}

/// An input's value from JSON.
fn value_of(input: &ConfigInput, v: &Value) -> Result<InputValue, String> {
    Ok(match &input.kind {
        InputKind::List { rows, .. } => {
            let row = match v {
                Value::String(s) => rows.iter().find(|r| r.name == *s),
                Value::Number(n) => n.as_u64().and_then(|i| rows.get(i as usize)),
                _ => None,
            }
            .ok_or_else(|| {
                let names: Vec<&str> = rows.iter().map(|r| r.name.as_str()).collect();
                format!(
                    "{}: no configuration {v}; its configurations are {}",
                    input.name,
                    names.join(", ")
                )
            })?;
            InputValue::Row(row.id)
        }
        InputKind::Checkbox { .. } => {
            InputValue::Checked(bool_of(v).map_err(|e| format!("{}: {e}", input.name))?)
        }
        // A number (mm, degrees) or a value with its unit ("12 mm", "0.5 in").
        InputKind::Value { kind, .. } => InputValue::Number(match v {
            Value::Number(n) => n
                .as_f64()
                .ok_or_else(|| format!("{}: {v} is not a number", input.name))?,
            Value::String(t) if input.unit.is_empty() => {
                cadrs_sketch::units::eval(t, kind.quantity())
                    .map_err(|e| format!("{}: {t}: {e}", input.name))?
            }
            Value::String(t) => input.parse(t, &Units::default())?,
            _ => return Err(format!("{}: {v} is not a value", input.name)),
        }),
    })
}

/// Values from JSON (input name → value) over `base`.
fn values_of(
    c: &Configuration,
    map: &BTreeMap<String, Value>,
    base: &ConfigValues,
    units: &Units,
) -> Result<ConfigValues, String> {
    let mut out = base.clone();
    for (name, v) in map {
        let input = c.input_named(name).ok_or_else(|| {
            let names: Vec<&str> = c.inputs.iter().map(|i| i.name.as_str()).collect();
            format!(
                "no configuration input {name:?}; the inputs are {}",
                names.join(", ")
            )
        })?;
        let value = value_of(input, v)?;
        out.set(input.id, input.admit(&value, units)?);
    }
    Ok(out)
}

/// The values as JSON: input name → row name or boolean.
fn values_json(c: &Configuration, values: &ConfigValues) -> Value {
    let mut out = serde_json::Map::new();
    for (input, r) in c.inputs.iter().zip(c.resolve(values)) {
        let v = match (r, &input.kind) {
            (cfg::Resolved::Row(i), InputKind::List { rows, .. }) => json!(rows[i].name),
            (cfg::Resolved::Checked(b), _) => json!(b),
            (cfg::Resolved::Number(x), _) => json!(x),
            _ => continue,
        };
        out.insert(input.name.clone(), v);
    }
    Value::Object(out)
}

/// The instance a target names when its part was never renamed: as a label without a build
/// names it ("Part <1>"), and as get_assembly does ("Part 1 <1>").
fn built_name(
    d: &crate::ActiveDocument,
    el: &Element,
    t: &ParamTarget,
) -> Option<(String, String)> {
    use cadrs_core::assembly::{InstanceSource, source_part_name};
    let id = match t {
        ParamTarget::InstanceSuppressed { instance }
        | ParamTarget::InstanceInput { instance, .. } => *instance,
        _ => return None,
    };
    let i = el.assembly.instance(id)?;
    let InstanceSource::Part { element, part } = i.source else {
        return None;
    };
    let studio = d.doc.element(element)?;
    if studio.part_prop(part).is_some_and(|p| p.name.is_some()) {
        return None;
    }
    let build = cadrs_core::rebuild::build(&studio.part_features());
    Some((
        i.name(&source_part_name(&d.doc, &i.source, None)),
        i.name(&source_part_name(&d.doc, &i.source, Some(&build))),
    ))
}

/// A parameter's name as the tools take it ("Extrude 1 · Depth", "Part 1 · Part number": a part
/// named as the Parts list shows it).
fn label(world: &World, el: &Element, t: &ParamTarget) -> String {
    // An instance's, a mate's, the studio's own property as an assembly: "Bolt <1> ·
    // Suppressed", "Gearbox · Part number".
    if t.of_assembly()
        && let Ok(d) = doc(world)
    {
        let label = cfg::label_in(t, &d.doc, el, &|_| String::new());
        return match built_name(d, el, t) {
            Some((plain, built)) => match label.strip_prefix(&plain) {
                Some(rest) => format!("{built}{rest}"),
                None => label,
            },
            None => label,
        };
    }
    crate::configuration_ui::target_label(world, el, t)
}

/// The studio's parts the tools can configure the properties of: the ones the Parts list shows
/// when it is the open tab, and those with settings or configured properties.
fn parts_of(world: &World, el: &Element) -> Vec<cadrs_core::PartId> {
    let mut out: Vec<cadrs_core::PartId> = Vec::new();
    let active = doc(world)
        .ok()
        .and_then(|d| d.active_element())
        .is_some_and(|a| a.id == el.id);
    if active && let Some(cache) = world.get_resource::<crate::parts::PartCache>() {
        out.extend(cache.parts.iter().map(|p| p.id));
    }
    out.extend(el.part_props().iter().map(|p| p.part));
    for i in &el.configuration.inputs {
        for p in &i.params {
            if let ParamTarget::Property { part, .. } = p.target {
                out.push(part);
            }
        }
    }
    let mut seen = Vec::new();
    out.retain(|p| {
        let new = !seen.contains(p);
        seen.push(*p);
        new
    });
    out
}

/// Every configurable parameter of the studio's features, parts, instances and mates, and its
/// own properties as an assembly, by the names the tools take.
fn configurable(world: &World, el: &Element) -> Vec<(ParamTarget, String)> {
    let settings = doc(world)
        .map(|d| d.doc.properties.clone())
        .unwrap_or_default();
    el.features()
        .iter()
        .flat_map(cfg::configurable)
        .chain(
            parts_of(world, el)
                .into_iter()
                .flat_map(|p| cfg::configurable_properties(p, &settings)),
        )
        .chain(el.assembly.instances.iter().flat_map(|i| match doc(world) {
            Ok(d) => cfg::assembly_targets::configurable_instance(&d.doc, i),
            Err(_) => Vec::new(),
        }))
        .chain(
            el.assembly
                .mates
                .iter()
                .flat_map(cfg::assembly_targets::configurable_mate),
        )
        .chain(cfg::assembly_targets::configurable_own(el, &settings))
        // A folder's suppression, as "<folder> · Suppressed".
        .chain(el.folders().iter().map(|f| ParamTarget::FolderSuppressed {
            folder: f.id,
            features: cfg::folder_members(el.folders(), f.id),
        }))
        .map(|t| {
            let label = label(world, el, &t);
            (t, label)
        })
        // An instance's or a mate's suppression is listed as its feature's too: once, as the
        // assembly's.
        .fold(Vec::new(), |mut out: Vec<(ParamTarget, String)>, (t, l)| {
            match out.iter_mut().find(|(_, x)| *x == l) {
                Some(seen) if t.of_assembly() => seen.0 = t,
                Some(_) => {}
                None => out.push((t, l)),
            }
            out
        })
}

fn target_named(world: &World, el: &Element, name: &str) -> Result<ParamTarget, String> {
    let norm = |s: &str| {
        s.replace(" · ", "/")
            .replace('·', "/")
            .replace(" / ", "/")
            .to_lowercase()
    };
    let want = norm(name.trim());
    // A plain output (an Input Configuration's row of its own): its kind.
    let free = match want.as_str() {
        "length" => Some(cfg::ColumnKind::Length),
        "angle" => Some(cfg::ColumnKind::Angle),
        "number" => Some(cfg::ColumnKind::Number),
        _ => None,
    };
    if let Some(kind) = free {
        return Ok(ParamTarget::Free { kind });
    }
    configurable(world, el)
        .into_iter()
        .find(|(_, l)| norm(l) == want)
        .map(|(t, _)| t)
        .ok_or_else(|| {
            format!(
                "no configurable parameter {name:?}: get_configuration lists them under `configurable` (\"Extrude 1 · Depth\")"
            )
        })
}

/// The configuration as get_configuration answers it.
pub fn describe(world: &World, element: ElementId) -> Result<Value, String> {
    let d = doc(world)?;
    let el = d.doc.element(element).ok_or("the Part Studio is gone")?;
    let c = &el.configuration;
    let inputs: Vec<Value> = c
        .inputs
        .iter()
        .map(|i| {
            let mut v = json!({ "name": i.name, "kind": i.kind.label() });
            match &i.kind {
                InputKind::List { rows, default } => {
                    v["rows"] = json!(rows.iter().map(|r| &r.name).collect::<Vec<_>>());
                    v["default"] = json!(rows.get(*default).map(|r| &r.name));
                }
                InputKind::Checkbox { default } => v["default"] = json!(default),
                InputKind::Value {
                    default, limits, ..
                } => {
                    v["default"] = json!(default);
                    if let Some(min) = limits.min {
                        v["min"] = json!(min);
                    }
                    if let Some(max) = limits.max {
                        v["max"] = json!(max);
                    }
                    if !limits.allowed.is_empty() {
                        v["allowed"] = json!(limits.allowed);
                    }
                    if limits.whole {
                        v["whole"] = json!(true);
                    }
                    if !i.unit.is_empty() {
                        v["unit"] = json!(i.unit);
                    }
                }
            }
            if !i.description.is_empty() {
                v["description"] = json!(i.description);
            }
            v["access"] = json!(i.access.key());
            // `#name` in expressions: a Checkbox's and a Value's own, each column's.
            if i.defines_variable() {
                v["variable"] = json!(format!("#{}", i.name));
            }
            {
                v["parameters"] = json!(
                    i.params
                        .iter()
                        .map(|p| json!({
                            "parameter": label(world, el, &p.target),
                            "variable": p.binds().then(|| format!("#{}", p.name)),
                            "values": p.values.iter().map(|x| match x {
                                CellValue::Bool(b) => json!(b),
                                CellValue::Expr(e) => json!(e),
                            }).collect::<Vec<_>>(),
                        }))
                        .collect::<Vec<_>>()
                );
            }
            v
        })
        .collect();
    let configurable: Vec<String> = configurable(world, el)
        .into_iter()
        .map(|(_, l)| l)
        .collect();
    let presets: Vec<Value> = c
        .presets
        .iter()
        .map(|p| {
            json!({
                "name": p.name,
                "description": p.description,
                "values": values_json(c, &p.values),
            })
        })
        .collect();
    let default = c.default_preset.and_then(|id| c.preset(id));
    Ok(json!({
        "part_studio": el.name,
        "inputs": inputs,
        "presets": presets,
        "default_preset": default.map(|p| &p.name),
        "offer": c.offer.key(),
        "own_presets": !c.no_own_presets,
        "active_preset": c.shown_preset().map(|(p, modified)| json!({
            "name": p.name, "modified": modified,
        })),
        "active": values_json(c, &c.active),
        "rules": c.rules.iter().map(|r| json!({
            "name": r.name,
            "enabled": r.enabled,
            "rule": c.rule_text(r),
        })).collect::<Vec<_>>(),
        "shows": c.describe(&c.active),
        "problem": c.problem(),
        "configurable": configurable,
    }))
}

pub fn get_configuration(world: &mut World, p: &tools::GetConfiguration) -> Result<Value, String> {
    let (element, _) = studio_el(world, p.part_studio.as_deref())?;
    describe(world, element)
}

/// The one of `all` called `name` by `key`.
fn keyed<T: Copy>(name: &str, all: &[T], key: fn(T) -> &'static str) -> Result<T, String> {
    all.iter()
        .copied()
        .find(|x| key(*x) == name.trim().to_ascii_lowercase())
        .ok_or_else(|| {
            let names: Vec<&str> = all.iter().map(|x| key(*x)).collect();
            format!("{name:?} is none of {}", names.join(", "))
        })
}

/// The preset of `presets` called `name` (in any case).
fn preset_named<'a>(
    presets: impl IntoIterator<Item = &'a cfg::Preset>,
    name: &str,
) -> Result<&'a cfg::Preset, String> {
    let all: Vec<&cfg::Preset> = presets.into_iter().collect();
    let want = name.trim().to_lowercase();
    all.iter()
        .find(|p| p.name.to_lowercase() == want)
        .copied()
        .ok_or_else(|| {
            let names: Vec<&str> = all.iter().map(|p| p.name.as_str()).collect();
            format!("no preset {name:?}; the presets are {}", names.join(", "))
        })
}

/// The changes a preset and values by name make, for the instances of a studio configured by
/// `el`.
fn changes(
    world: &World,
    el: &Element,
    preset: Option<&str>,
    map: Option<&BTreeMap<String, Value>>,
) -> Result<Vec<cfg::ConfigChange>, String> {
    let c = &el.configuration;
    let own = cfg::own_presets(&doc(world)?.doc, el.id);
    let mut out = Vec::new();
    if let Some(name) = preset {
        let p = preset_named(c.offered_presets().iter().chain(&own), name)?;
        out.push(cfg::ConfigChange::Preset(p.id));
    }
    if let Some(map) = map {
        let values = values_of(c, map, &ConfigValues::default(), &units(world))?;
        out.extend(
            values
                .0
                .into_iter()
                .map(|(id, v)| cfg::ConfigChange::Input(id, v)),
        );
    }
    Ok(out)
}

/// The configuration a spec describes, keeping the ids of the inputs and rows it names again.
fn build(
    world: &World,
    el: &Element,
    specs: &[tools::ConfigInputSpec],
    units: &Units,
) -> Result<Configuration, String> {
    let old = &el.configuration;
    // (The presets and the parts' properties per configuration are kept.)
    let mut c = Configuration {
        inputs: Vec::new(),
        ..old.clone()
    };
    for s in specs {
        let before = old.input_named(&s.name);
        let id = before.map_or_else(ConfigInputId::new, |i| i.id);
        let unit = s
            .unit
            .clone()
            .unwrap_or_else(|| before.map(|i| i.unit.clone()).unwrap_or_default());
        let kind = match s.kind.to_ascii_lowercase().as_str() {
            "list" => {
                if s.rows.is_empty() {
                    return Err(format!("{}: a List needs `rows`", s.name));
                }
                let old_rows: &[ListRow] = match before.map(|i| &i.kind) {
                    Some(InputKind::List { rows, .. }) => rows,
                    _ => &[],
                };
                let rows: Vec<ListRow> = s
                    .rows
                    .iter()
                    .map(|n| ListRow {
                        id: old_rows
                            .iter()
                            .find(|r| r.name == *n)
                            .map_or_else(ConfigRowId::new, |r| r.id),
                        name: n.clone(),
                    })
                    .collect();
                let default = match &s.default {
                    None => 0,
                    Some(v) => s
                        .rows
                        .iter()
                        .position(|r| v.as_str() == Some(r.as_str()))
                        .ok_or_else(|| format!("{}: the default {v} is not a row", s.name))?,
                };
                InputKind::List { rows, default }
            }
            "checkbox" => InputKind::Checkbox {
                default: s
                    .default
                    .as_ref()
                    .map(bool_of)
                    .transpose()?
                    .unwrap_or(false),
            },
            k @ ("length" | "angle" | "number") => {
                let kind = match k {
                    "length" => cadrs_core::configuration::ValueKind::Length,
                    "angle" => cadrs_core::configuration::ValueKind::Angle,
                    _ => cadrs_core::configuration::ValueKind::Number,
                };
                let number = |what: &str, v: &Value| match v {
                    Value::Number(n) => n
                        .as_f64()
                        .ok_or_else(|| format!("{}: the {what} {v} is not a number", s.name)),
                    Value::String(t) => {
                        let t = t.trim();
                        let plain = t
                            .strip_suffix(unit.trim())
                            .filter(|_| kind == cfg::ValueKind::Number);
                        units
                            .eval(plain.unwrap_or(t).trim(), kind.quantity())
                            .map_err(|e| format!("{}: {t}: {e}", s.name))
                    }
                    v => Err(format!("{}: the {what} {v} is not a value", s.name)),
                };
                // (What isn't given stays, for an input of the same kind.)
                let (was, had) = match before.map(|i| &i.kind) {
                    Some(InputKind::Value {
                        kind: k,
                        default,
                        limits,
                    }) if *k == kind => (*default, limits.clone()),
                    _ => (0.0, ValueLimits::default()),
                };
                let default = match &s.default {
                    None => was,
                    Some(v) => number("default", v)?,
                };
                let limit = |what: &str, v: &Option<Value>, had: Option<f64>| match v {
                    None => Ok(had),
                    Some(Value::String(t)) if t.trim().is_empty() => Ok(None),
                    Some(v) => number(what, v).map(Some),
                };
                let limits = ValueLimits {
                    min: limit("minimum", &s.min, had.min)?,
                    max: limit("maximum", &s.max, had.max)?,
                    allowed: match &s.allowed {
                        None => had.allowed,
                        Some(all) => all
                            .iter()
                            .map(|v| number("allowed value", v))
                            .collect::<Result<_, _>>()?,
                    },
                    whole: s.whole.unwrap_or_else(|| {
                        matches!(
                            before.map(|i| &i.kind),
                            Some(InputKind::Value { limits, .. }) if limits.whole
                        )
                    }),
                };
                InputKind::Value {
                    kind,
                    default,
                    limits,
                }
            }
            k => {
                return Err(format!(
                    "{}: no input kind {k:?} (List, Checkbox, Length, Angle, Number)",
                    s.name
                ));
            }
        };
        let n = match &kind {
            InputKind::List { rows, .. } => rows.len(),
            InputKind::Checkbox { .. } => 2,
            InputKind::Value { .. } => 0,
        };
        let mut params = Vec::new();
        for p in &s.parameters {
            let target = target_named(world, el, &p.parameter)?;
            if p.values.len() != n {
                return Err(format!(
                    "{}: {} has {} values for {n} rows",
                    s.name,
                    p.parameter,
                    p.values.len()
                ));
            }
            let q = match &target {
                ParamTarget::Free { kind } => Some(kind.quantity()),
                t => t.quantity(el.features()),
            };
            let values = p
                .values
                .iter()
                .map(|v| match target {
                    ParamTarget::Suppressed { .. }
                    | ParamTarget::FolderSuppressed { .. }
                    | ParamTarget::InstanceSuppressed { .. }
                    | ParamTarget::MateSuppressed { .. }
                    | ParamTarget::InstanceInput {
                        kind: cfg::ColumnKind::Boolean,
                        ..
                    } => bool_of(v).map(CellValue::Bool),
                    // A property's text as given (a number or boolean as it reads).
                    ParamTarget::Property { .. }
                    | ParamTarget::AssemblyProperty { .. }
                    | ParamTarget::InstanceInput {
                        kind: cfg::ColumnKind::Text,
                        ..
                    } => Ok(CellValue::Expr(match v {
                        Value::String(s) => s.clone(),
                        Value::Null => String::new(),
                        v => v.to_string(),
                    })),
                    _ => expr_of(v, q, units).map(CellValue::Expr),
                })
                .collect::<Result<Vec<_>, String>>()
                .map_err(|e| format!("{}: {}: {e}", s.name, p.parameter))?;
            params.push(ConfiguredParam {
                target,
                values,
                name: p.name.clone().unwrap_or_default(),
            });
        }
        c.inputs.push(ConfigInput {
            id,
            name: s.name.clone(),
            kind,
            params,
            no_variable: before.is_some_and(|i| i.no_variable),
            description: s
                .description
                .clone()
                .unwrap_or_else(|| before.map(|i| i.description.clone()).unwrap_or_default()),
            unit: unit.trim().to_string(),
            access: match &s.access {
                None => before.map(|i| i.access).unwrap_or_default(),
                Some(a) => keyed(a, &cfg::Access::ALL, cfg::Access::key)
                    .map_err(|e| format!("{}: access: {e}", s.name))?,
            },
        });
    }
    Ok(c)
}

pub fn set_configuration(world: &mut World, p: &tools::SetConfiguration) -> Result<Value, String> {
    let units = units(world);
    let (element, el) = studio_el(world, p.part_studio.as_deref())?;
    let mut c = build(world, &el, &p.inputs, &units)?;
    if let Some(rules) = &p.rules {
        c.rules.clear();
        for r in rules {
            let (when, then) = c
                .parse_rule(&r.rule, &units)
                .map_err(|e| format!("{}: {e}", r.rule))?;
            c.rules.push(cfg::ConfigRule {
                name: r.name.clone().unwrap_or_default(),
                enabled: r.enabled.unwrap_or(true),
                when,
                then,
            });
        }
    }
    if let Some(map) = &p.active {
        c.active = values_of(&c, map, &c.active, &units)?;
    }
    if let Some(specs) = &p.presets {
        let old = std::mem::take(&mut c.presets);
        for s in specs {
            let values = values_of(&c, &s.values, &ConfigValues::default(), &units)
                .map_err(|e| format!("preset {}: {e}", s.name))?;
            let mut preset = cfg::Preset::new(&s.name, values);
            preset.description = s.description.clone();
            if let Ok(before) = preset_named(&old, &s.name) {
                preset.id = before.id;
            }
            c.presets.push(preset);
        }
    }
    if let Some(name) = &p.default_preset {
        c.default_preset = match name.trim() {
            "" => None,
            name => Some(preset_named(&c.presets, name)?.id),
        };
    }
    if let Some(offer) = &p.offer {
        c.offer =
            keyed(offer, &cfg::Offer::ALL, cfg::Offer::key).map_err(|e| format!("offer: {e}"))?;
    }
    if let Some(on) = p.own_presets {
        c.no_own_presets = !on;
    }
    doc_mut(world)?
        .execute(&EditConfiguration {
            element,
            configuration: c,
            label: "Edit configuration".into(),
        })
        .map_err(|e| e.to_string())?;
    describe(world, element)
}

pub fn set_active_configuration(
    world: &mut World,
    p: &tools::SetActiveConfiguration,
) -> Result<Value, String> {
    let (element, el) = studio_el(world, p.part_studio.as_deref())?;
    let c = &el.configuration;
    if c.is_empty() {
        return Err(format!("{} has no configuration", el.name));
    }
    let values = values_of(c, &p.values, &ConfigValues::default(), &units(world))?;
    let mut commands: Vec<Box<dyn cadrs_core::Command>> = Vec::new();
    if let Some(name) = &p.preset {
        let preset = preset_named(&c.presets, name)?.id;
        commands.push(Box::new(cfg::ShowPreset { element, preset }));
    }
    if !p.values.is_empty() || commands.is_empty() {
        commands.push(Box::new(SetActiveConfiguration { element, values }));
    }
    doc_mut(world)?
        .execute(&cadrs_core::command::Batch {
            label: "Change configuration".into(),
            scope: cadrs_core::command::Scope::Element(element),
            commands,
        })
        .map_err(|e| e.to_string())?;
    let mut out = describe(world, element)?;
    out["document"] = crate::mcp::describe(world)?;
    Ok(out)
}

/// The instances a call names (as get_assembly lists them, or by id).
fn instances_named(
    world: &World,
    assembly: ElementId,
    names: &[String],
) -> Result<Vec<cadrs_core::assembly::InstanceId>, String> {
    let listed = describe_assembly(doc(world)?, assembly)?;
    let all = listed["instances"].as_array().cloned().unwrap_or_default();
    names
        .iter()
        .map(|n| {
            let hit = all
                .iter()
                .find(|i| i["name"].as_str() == Some(n) || i["id"].as_str() == Some(n))
                .ok_or_else(|| format!("no instance {n:?}: get_assembly lists them"))?;
            let id = hit["id"].as_str().unwrap_or_default();
            uuid::Uuid::parse_str(id)
                .map(cadrs_core::assembly::InstanceId)
                .map_err(|e| e.to_string())
        })
        .collect()
}

pub fn set_instance_configuration(
    world: &mut World,
    p: &tools::SetInstanceConfiguration,
) -> Result<Value, String> {
    let element = assembly(doc(world)?, p.assembly.as_deref())?;
    let instances = instances_named(world, element, &p.instances)?;
    if p.configuration.is_some() || p.preset.is_some() {
        let d = doc(world)?;
        let first = d
            .doc
            .element(element)
            .and_then(|e| e.assembly_model()?.instance(*instances.first()?))
            .ok_or("give the instances")?;
        let studio = cfg::assembly_targets::studio_of(first);
        let el = d
            .doc
            .elements
            .iter()
            .find(|e| e.id == studio)
            .ok_or("the instance's Part Studio is not a tab here")?;
        let changes = changes(world, el, p.preset.as_deref(), p.configuration.as_ref())?;
        doc_mut(world)?
            .execute(&cfg::ConfigureInstances {
                assembly: element,
                instances: instances.clone(),
                changes,
            })
            .map_err(|e| e.to_string())?;
    } else if p.expressions.is_none() {
        // (With expressions alone, the instances' values stay as they are.)
        doc_mut(world)?
            .execute(&SetInstanceConfiguration {
                assembly: element,
                instances: instances.clone(),
                values: None,
            })
            .map_err(|e| e.to_string())?;
    }
    if let Some(exprs) = &p.expressions {
        let mut commands: Vec<Box<dyn cadrs_core::Command>> = Vec::new();
        {
            let d = doc(world)?;
            let a = d
                .doc
                .element(element)
                .map(|e| &e.assembly)
                .ok_or("the tab is gone")?;
            for id in &instances {
                let i = a.instance(*id).ok_or("the instance is gone")?;
                let c = cfg::assembly_targets::source_configuration(&d.doc, i)
                    .ok_or("the instance's studio has no configuration")?;
                let mut wired = i.configuration_exprs.clone();
                for (name, e) in exprs {
                    let input = c
                        .inputs
                        .iter()
                        .find(|x| x.name.eq_ignore_ascii_case(name))
                        .ok_or_else(|| format!("the instance's studio has no input {name:?}"))?
                        .id;
                    wired.retain(|(x, _)| *x != input);
                    if !e.trim().is_empty() {
                        wired.push((input, e.trim().to_string()));
                    }
                }
                commands.push(Box::new(
                    cadrs_core::assembly::commands::SetInstanceExpressions {
                        element,
                        instance: *id,
                        suppress_by: i.suppress_by.clone(),
                        configuration: wired,
                    },
                ));
            }
        }
        doc_mut(world)?
            .execute(&cadrs_core::command::Batch {
                label: "Edit instance inputs".into(),
                scope: cadrs_core::command::Scope::Element(element),
                commands,
            })
            .map_err(|e| e.to_string())?;
    }
    describe_assembly(doc(world)?, element)
}

/// A property by its label (any case), as get_bom's columns and set_properties name them.
fn property_named(
    settings: &cadrs_core::properties::PropertySettings,
    name: &str,
) -> Result<cadrs_core::properties::PropertyKey, String> {
    let keys = settings.all_keys();
    keys.iter()
        .find(|k| k.label(settings).eq_ignore_ascii_case(name.trim()))
        .copied()
        .ok_or_else(|| {
            format!(
                "no property {name:?}: {}",
                keys.iter()
                    .map(|k| k.label(settings))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })
}

/// An owner's text properties that are set, by label.
fn properties_of(d: &cadrs_core::Document, owner: cadrs_core::properties::PropertyOwner) -> Value {
    use cadrs_core::properties::{self, PropertyKey};
    let mut out = serde_json::Map::new();
    for k in d.properties.all_keys() {
        if !(k.is_text() || k == PropertyKey::Configuration) {
            continue;
        }
        let v = properties::text(d, owner, k, None);
        if !v.is_empty() {
            out.insert(k.label(&d.properties), json!(v));
        }
    }
    Value::Object(out)
}

pub fn get_bom(world: &mut World, p: &tools::GetBom) -> Result<Value, String> {
    use cadrs_core::assembly::bom::{self, BomColumn, BomOptions, BomView};
    use cadrs_core::properties::PropertyOwner;
    let d = doc(world)?;
    let element = assembly(d, p.assembly.as_deref())?;
    let el = d.doc.element(element).ok_or("the tab is gone")?;
    let asm = el
        .assembly_model()
        .ok_or_else(|| format!("{:?} places nothing: it has no bill of materials", el.name))?;
    let mut settings = asm.bom.clone();
    if let Some(columns) = &p.columns {
        settings.columns = columns
            .iter()
            .map(|c| match c.trim().to_lowercase().as_str() {
                "item" => Ok(BomColumn::Item),
                "quantity" => Ok(BomColumn::Quantity),
                _ => property_named(&d.doc.properties, c).map(BomColumn::Property),
            })
            .collect::<Result<_, String>>()?;
    }
    if let Some(flat) = p.flattened {
        settings.view = if flat {
            BomView::Flattened
        } else {
            BomView::Structured
        };
    }
    settings.top_level_row = false;
    let mut builds: std::collections::HashMap<ElementId, _> = Default::default();
    let options = BomOptions {
        expand_all: true,
        ..Default::default()
    };
    let b = bom::compute_with(
        &d.doc,
        element,
        &settings,
        &options,
        &d.doc.units,
        &mut |e| {
            if !builds.contains_key(&e) {
                let s = d.doc.element(e)?;
                builds.insert(e, cadrs_core::rebuild::build(&s.part_features()));
            }
            builds.get(&e).cloned()
        },
    )
    .map_err(|e| e.to_string())?;
    let rows: Vec<Value> = b
        .rows
        .iter()
        .map(|r| {
            let cells: serde_json::Map<String, Value> = b
                .labels
                .iter()
                .zip(&r.cells)
                .map(|(l, c)| (l.clone(), json!(c)))
                .collect();
            json!({
                "item": r.item,
                "depth": r.depth,
                "quantity": r.quantity,
                "excluded": r.excluded,
                "cells": cells,
            })
        })
        .collect();
    Ok(json!({
        "assembly": el.name,
        "properties": properties_of(&d.doc, PropertyOwner::Assembly { element }),
        "columns": b.labels,
        "rows": rows,
        "total_quantity": b.total_quantity,
        "total_mass_kg": b.total_mass,
    }))
}

pub fn set_properties(world: &mut World, p: &tools::SetProperties) -> Result<Value, String> {
    use cadrs_core::properties::{PropertyKey, PropertyOwner, PropertyValue, SetProperties};
    let element = assembly(doc(world)?, p.tab.as_deref())?;
    let owner = match (&p.part, &p.instance) {
        (Some(_), Some(_)) => return Err("give a part or an instance, not both".into()),
        (None, Some(name)) => {
            let id = instances_named(world, element, std::slice::from_ref(name))?[0];
            let d = doc(world)?;
            let i = d
                .doc
                .element(element)
                .and_then(|e| e.assembly.instance(id))
                .ok_or("the instance is gone")?;
            PropertyOwner::from(i.source)
        }
        (Some(name), None) => {
            let d = doc(world)?;
            let e = d.doc.element(element).ok_or("the tab is gone")?;
            let b = cadrs_core::rebuild::build(&e.active_features());
            let part = b
                .parts
                .iter()
                .find(|q| {
                    cadrs_core::parts::display_name(q, e.part_props()) == *name || q.name == *name
                })
                .ok_or_else(|| format!("no part named {name:?}"))?
                .id;
            PropertyOwner::Part { element, part }
        }
        (None, None) => PropertyOwner::Assembly { element },
    };
    let d = doc(world)?;
    if !cadrs_core::properties::exists(&d.doc, owner) {
        return Err(match owner {
            PropertyOwner::Assembly { .. } if p.instance.is_some() => {
                "the instance places a whole Part Studio, which has no properties of its own: \
                 name one of its parts in its tab"
                    .into()
            }
            PropertyOwner::Assembly { .. } => {
                "the tab places nothing, so it is no assembly: name one of its parts".into()
            }
            _ => "nothing has these properties".to_string(),
        });
    }
    let mut values = Vec::new();
    for (name, v) in &p.values {
        let key = property_named(&d.doc.properties, name)?;
        let value = match (key, v) {
            (PropertyKey::Mass, Value::Null) => PropertyValue::Mass(None),
            (PropertyKey::Mass, v) => {
                PropertyValue::Mass(Some(v.as_f64().ok_or("Mass is a number of kg, or null")?))
            }
            (k, _) if !k.is_text() => {
                return Err(format!(
                    "{name} is not a text property: set_properties can't set it"
                ));
            }
            (_, Value::String(s)) => PropertyValue::Text(s.clone()),
            (_, Value::Null) => PropertyValue::Text(String::new()),
            (_, v) => PropertyValue::Text(v.to_string()),
        };
        values.push((key, value));
    }
    doc_mut(world)?
        .execute(&SetProperties {
            owners: vec![owner],
            values,
            label: "Edit properties".into(),
        })
        .map_err(|e| e.to_string())?;
    let d = doc(world)?;
    Ok(json!({
        "name": cadrs_core::properties::name(&d.doc, owner, None),
        "properties": properties_of(&d.doc, owner),
    }))
}

/// An instance's configuration from insert_instance's `preset` and `configuration` (`None`
/// with neither: what the studio starts from).
pub fn instance_configuration(
    world: &World,
    studio: ElementId,
    p: &tools::InsertInstance,
) -> Result<Option<InstanceConfiguration>, String> {
    if p.configuration.is_none() && p.preset.is_none() {
        return Ok(None);
    }
    let d = doc(world)?;
    let el = d
        .doc
        .elements
        .iter()
        .find(|e| e.id == studio)
        .ok_or("the Part Studio is gone")?;
    if el.configuration.is_empty() {
        return Err(format!("{} has no configuration", el.name));
    }
    let c = &el.configuration;
    let own = cfg::own_presets(&d.doc, studio);
    let mut choice = c.starting();
    for change in changes(world, el, p.preset.as_deref(), p.configuration.as_ref())? {
        choice = c.change(&own, &choice, &change, &units(world))?;
    }
    Ok(Some(InstanceConfiguration::chosen(studio, choice)))
}

/// What get_assembly says of an instance's configuration ("M5, Chamfered").
pub fn instance_label(
    d: &crate::ActiveDocument,
    c: &InstanceConfiguration,
    exprs: &[(cadrs_core::ConfigInputId, String)],
) -> Value {
    let Some(el) = d.doc.elements.iter().find(|e| e.id == c.studio) else {
        return Value::Null;
    };
    let mut v = json!({
        "values": values_json(&el.configuration, &c.values),
        "shows": el.configuration.describe(&c.values),
    });
    let own = cfg::own_presets(&d.doc, c.studio);
    if let Some((p, modified)) = el.configuration.preset_of(&own, &c.choice()) {
        v["preset"] = json!({ "name": p.name, "modified": modified });
    }
    // Inputs that read the assembly's variables: input name → expression.
    if !exprs.is_empty() {
        let wired: serde_json::Map<String, Value> = exprs
            .iter()
            .filter_map(|(id, e)| {
                let input = el.configuration.inputs.iter().find(|i| i.id == *id)?;
                Some((input.name.clone(), json!(e)))
            })
            .collect();
        v["expressions"] = Value::Object(wired);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ActiveDocument;
    use cadrs_core::Document;
    use cadrs_mcp::Call;

    /// A new document with an Assembly tab, "Assembly 1", added.
    fn doc_with_assembly() -> Document {
        let mut doc = Document::new("Doc");
        doc.elements
            .push(cadrs_core::Element::assembly("Assembly 1"));
        doc
    }

    fn p<T: serde::de::DeserializeOwned>(v: Value) -> T {
        serde_json::from_value(v).unwrap()
    }

    fn call(w: &mut World, c: Call) -> Value {
        crate::mcp::run(w, &c).unwrap()
    }

    /// A plate with a Size list and a Width value, placed once in "Assembly 1", whose Kit
    /// list picks the plate's size, a width and the assembly's part number.
    fn kit() -> World {
        let mut w = World::new();
        w.insert_resource(ActiveDocument::new(doc_with_assembly()));
        w.init_resource::<crate::WorkspaceUnits>();
        let sketch = call(
            &mut w,
            Call::AddSketch(p(json!({ "plane": "Top", "entities": [
                { "type": "rectangle", "x0": 0, "y0": 0, "x1": 10, "y1": 10 },
            ] }))),
        );
        call(
            &mut w,
            Call::Extrude(p(json!({ "sketch": sketch["sketch"], "depth": 5 }))),
        );
        call(
            &mut w,
            Call::SetConfiguration(p(json!({ "inputs": [
                { "name": "Size", "kind": "List", "rows": ["Small", "Large"], "parameters": [
                    { "parameter": "Extrude 1 · Depth", "values": ["5 mm", "10 mm"] },
                ] },
                { "name": "Width", "kind": "Length", "default": 10 },
            ] }))),
        );
        call(
            &mut w,
            Call::InsertInstance(p(json!({
                "assembly": "Assembly 1", "part_studio": "CAD Studio 1", "part": "Part 1",
                "fixed": true,
            }))),
        );
        call(
            &mut w,
            Call::SetConfiguration(p(json!({ "part_studio": "Assembly 1", "inputs": [
                { "name": "Kit", "kind": "List", "rows": ["A", "B"], "parameters": [
                    { "parameter": "Part 1 <1> · Size", "values": ["Small", "Large"] },
                    { "parameter": "Length", "name": "W", "values": ["20 mm", "40 mm"] },
                    { "parameter": "Assembly 1 · Part number", "values": ["K-A", "K-B"] },
                ] },
            ] }))),
        );
        w
    }

    fn instance(w: &World) -> cadrs_core::assembly::Instance {
        let d = w.resource::<ActiveDocument>();
        let a = d.doc.elements.iter().find(|e| e.name == "Assembly 1");
        a.unwrap().assembly.instances[0].clone()
    }

    /// The assembly's own properties follow its configuration, and get_bom reads them.
    #[test]
    fn an_assembly_s_properties_follow_its_configuration() {
        let mut w = kit();
        call(
            &mut w,
            Call::SetProperties(p(json!({
                "tab": "Assembly 1", "values": { "Description": "Kit {Kit}" },
            }))),
        );
        let bom = call(&mut w, Call::GetBom(p(json!({ "assembly": "Assembly 1" }))));
        assert_eq!(bom["properties"]["Part number"], "K-A", "{bom}");
        assert_eq!(bom["properties"]["Description"], "Kit A", "{bom}");
        call(
            &mut w,
            Call::SetActiveConfiguration(p(json!({
                "part_studio": "Assembly 1", "values": { "Kit": "B" },
            }))),
        );
        let bom = call(
            &mut w,
            Call::GetBom(p(json!({
                "assembly": "Assembly 1", "columns": ["Item", "Name", "Configuration", "Quantity"],
            }))),
        );
        assert_eq!(bom["properties"]["Part number"], "K-B", "{bom}");
        assert_eq!(bom["properties"]["Description"], "Kit B", "{bom}");
        assert_eq!(
            bom["columns"],
            json!(["Item", "Name", "Configuration", "Quantity"])
        );
        assert_eq!(bom["rows"].as_array().unwrap().len(), 1, "{bom}");
        assert_eq!(
            bom["rows"][0]["cells"]["Configuration"], "Large, Width 10 mm",
            "{bom}"
        );
    }

    /// set_properties names a part by its tab, or by an instance that places it.
    #[test]
    fn set_properties_reaches_a_part_through_its_instance() {
        let mut w = kit();
        let r = call(
            &mut w,
            Call::SetProperties(p(json!({
                "tab": "Assembly 1", "instance": "Part 1 <1>",
                "values": { "Part number": "PL-1", "Vendor": "Acme" },
            }))),
        );
        assert_eq!(r["properties"]["Part number"], "PL-1", "{r}");
        assert_eq!(r["properties"]["Vendor"], "Acme", "{r}");
        // (What an instance of a configured studio is given is that configuration's alone.)
        let r = call(
            &mut w,
            Call::SetProperties(p(json!({
                "tab": "CAD Studio 1", "part": "Part 1",
                "values": { "Part number": "PL-0", "Vendor": null },
            }))),
        );
        assert_eq!(r["properties"]["Part number"], "PL-0", "{r}");
        assert!(r["properties"].get("Vendor").is_none(), "{r}");
        let bom = call(
            &mut w,
            Call::GetBom(p(
                json!({ "assembly": "Assembly 1", "columns": ["Part number"] }),
            )),
        );
        assert_eq!(bom["rows"][0]["cells"]["Part number"], "PL-1", "{bom}");
        let e = crate::mcp::run(
            &mut w,
            &Call::SetProperties(p(json!({
                "tab": "Assembly 1", "values": { "Colour": "red" },
            }))),
        )
        .unwrap_err();
        assert!(e.contains("no property"), "{e}");
    }

    /// Presets, access and the offer through the tools: kept when not given, held to by the
    /// instance tools, followed by the instances.
    #[test]
    fn presets_through_the_tools() {
        let mut w = kit();
        let inputs = |max: u32| {
            json!([
                { "name": "Size", "kind": "List", "rows": ["Small", "Large"],
                  "parameters": [
                    { "parameter": "Extrude 1 · Depth", "values": ["5 mm", "10 mm"] },
                ] },
                { "name": "Width", "kind": "Length", "default": 10, "max": max,
                  "description": "Across the plate" },
                { "name": "Holes", "kind": "Number", "default": "4 pcs", "whole": true,
                  "unit": "pcs", "min": 1, "access": "private" },
            ])
        };
        let set = |w: &mut World, v: Value| crate::mcp::run(w, &Call::SetConfiguration(p(v)));
        // (The assembly sets Size: it can't be closed to it.)
        let mut closed = inputs(50);
        closed[0]["access"] = json!("private");
        let e = set(
            &mut w,
            json!({ "part_studio": "Part Studio 1", "inputs": closed }),
        )
        .unwrap_err();
        assert!(e.contains("Size is set by Assembly 1"), "{e}");
        let c = set(
            &mut w,
            json!({ "part_studio": "Part Studio 1", "inputs": inputs(50), "presets": [
                { "name": "Wide", "values": { "Width": 40, "Size": "Large" } },
            ], "default_preset": "wide" }),
        )
        .unwrap();
        assert_eq!(c["default_preset"], "Wide", "{c}");
        assert_eq!(c["inputs"][2]["access"], "private");
        assert_eq!(c["inputs"][2]["unit"], "pcs");
        // Omitted: kept.
        let mut plain = inputs(60);
        for k in ["description", "unit", "whole", "access", "min", "max"] {
            for i in plain.as_array_mut().unwrap() {
                i.as_object_mut().unwrap().remove(k);
            }
        }
        let c = set(
            &mut w,
            json!({ "part_studio": "Part Studio 1", "inputs": plain }),
        )
        .unwrap();
        assert_eq!(c["presets"][0]["values"]["Width"], 40.0, "{c}");
        assert_eq!(c["inputs"][1]["description"], "Across the plate");
        assert_eq!(c["inputs"][2]["whole"], true);
        assert_eq!(c["inputs"][1]["max"], 50.0);
        assert_eq!(c["inputs"][2]["min"], 1.0);
        assert_eq!(c["inputs"][2]["access"], "private");
        let e = set(
            &mut w,
            json!({ "part_studio": "Part Studio 1", "inputs": inputs(30) }),
        )
        .unwrap_err();
        assert!(e.contains("preset Wide"), "{e}");

        let put = |w: &mut World, v: Value| {
            let mut v = v;
            v["assembly"] = json!("Assembly 1");
            v["instances"] = json!(["Part 1 <1>"]);
            crate::mcp::run(w, &Call::SetInstanceConfiguration(p(v)))
        };
        let a = put(&mut w, json!({ "preset": "Wide" })).unwrap();
        assert_eq!(
            a["instances"][0]["configuration"]["preset"],
            json!({ "name": "Wide", "modified": false }),
            "{a}"
        );
        let a = put(&mut w, json!({ "configuration": { "Width": 20 } })).unwrap();
        assert_eq!(
            a["instances"][0]["configuration"]["preset"]["modified"],
            true
        );
        for bad in [
            json!({ "configuration": { "Holes": 5 } }),
            json!({ "configuration": { "Width": 70 } }),
            json!({ "configuration": { "Holes": 1.5 } }),
            json!({ "preset": "Narrow" }),
        ] {
            put(&mut w, bad).unwrap_err();
        }
        // A new instance starts from the default preset.
        let a = call(
            &mut w,
            Call::InsertInstance(p(json!({
                "assembly": "Assembly 1", "part_studio": "Part Studio 1", "part": "Part 1",
            }))),
        );
        assert_eq!(
            a["instances"][1]["configuration"]["values"]["Width"], 40.0,
            "{a}"
        );
    }

    /// An instance's input wired to the assembly's variable is a value in each configuration.
    #[test]
    fn an_instance_s_input_reads_the_assembly_s_variable() {
        let mut w = kit();
        call(
            &mut w,
            Call::SetInstanceConfiguration(p(json!({
                "assembly": "Assembly 1", "instances": ["Part 1 <1>"],
                "expressions": { "Width": "#W" },
            }))),
        );
        assert_eq!(instance(&w).configuration_exprs.len(), 1);
        let e = crate::mcp::run(
            &mut w,
            &Call::SetInstanceConfiguration(p(json!({
                "assembly": "Assembly 1", "instances": ["Part 1 <1>"],
                "expressions": { "Height": "#W" },
            }))),
        )
        .unwrap_err();
        assert!(e.contains("no input"), "{e}");
        call(
            &mut w,
            Call::SetInstanceConfiguration(p(json!({
                "assembly": "Assembly 1", "instances": ["Part 1 <1>"],
                "expressions": { "Width": "" },
            }))),
        );
        assert!(instance(&w).configuration_exprs.is_empty());
    }
}
