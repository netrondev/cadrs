//! **Pre-build** a configurable product (CPQ, option B): every combination of a tab's
//! configuration inputs built ahead of time to a 3D model (`.glb`) and a bill of materials, so a
//! web page can show the picked combination with no CAD on its server.
//!
//! - **Combinations** ([`Choices`], [`combinations`]): every List row × each Checkbox on and off
//!   × the values given for each Value input (else its allowed values, each number of a
//!   whole-number range, or its default), in input
//!   order, or an explicit list ([`Spec::combinations`]). An `allowed` filter drops the
//!   combinations a product's rules forbid.
//! - **One combination** ([`build_one`]): the tab is switched to it as the Configuration panel
//!   would ([`SetActiveConfiguration`]), then its parts and the instances it places, where they
//!   are, are written as one GLB (metres, +Y up, each part's colour) and its BOM is computed.
//! - **The output** ([`write_all`]): `<out>/manifest.json` lists the inputs, their options and
//!   each combination's key, values, files and properties; `<out>/<key>/model.glb` and
//!   `<out>/<key>/bom.json` hold each combination. A key is each input's option index, joined
//!   with `-` in input order (`2-0-1`), so a page computes it from the picks.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::assembly::bom::{self, BomColumn, BomOptions, BomSettings};
use crate::command::Command;
use crate::configuration::{
    ConfigValues, Configuration, InputKind, InputValue, SetActiveConfiguration, ValueKind,
};
use crate::document::Document;
use crate::ids::{ElementId, PartId};
use crate::properties::{self, PropertyKey, PropertyOwner};
use crate::rebuild::Build;
use crate::rebuild::exchange::{ExportItem, ExportRequest, ModelFormat};

/// What to pre-build beyond the tab's inputs (read from a JSON file by the command line).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Spec {
    /// The values each Value input takes, by input name (else its default alone).
    pub values: HashMap<String, Vec<f64>>,
    /// Only these combinations, each a map of input name to a List row's name, a Checkbox's
    /// `true`/`false` or a Value's number (an input left out keeps its default).
    pub combinations: Vec<HashMap<String, Value>>,
    /// The mesh's chord tolerance, mm (0.2 when unset).
    pub deflection: Option<f64>,
}

impl Spec {
    /// A spec file's contents.
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        serde_json::from_slice(bytes).map_err(|e| e.to_string())
    }
}

/// An input and the options a combination picks from.
#[derive(Debug, Clone, PartialEq)]
pub struct Choices {
    pub name: String,
    pub options: Vec<InputValue>,
    /// Each option's label: a row's name, "on"/"off", a number with its unit.
    pub labels: Vec<String>,
}

/// One combination: an option index per input (the [`Choices`] order) and the values.
#[derive(Debug, Clone, PartialEq)]
pub struct Combination {
    pub picks: Vec<usize>,
    pub values: ConfigValues,
}

impl Combination {
    /// The folder name: the picks joined with `-`.
    pub fn key(&self) -> String {
        self.picks
            .iter()
            .map(usize::to_string)
            .collect::<Vec<_>>()
            .join("-")
    }
}

/// The options of each input of `cfg`; a Value input takes `spec.values` by its name.
pub fn choices(cfg: &Configuration, spec: &Spec) -> Vec<Choices> {
    cfg.inputs
        .iter()
        .map(|input| match &input.kind {
            InputKind::List { rows, .. } => Choices {
                name: input.name.clone(),
                options: rows.iter().map(|r| InputValue::Row(r.id)).collect(),
                labels: rows.iter().map(|r| r.name.clone()).collect(),
            },
            InputKind::Checkbox { .. } => Choices {
                name: input.name.clone(),
                options: vec![InputValue::Checked(false), InputValue::Checked(true)],
                labels: vec!["off".into(), "on".into()],
            },
            InputKind::Value {
                kind,
                default,
                limits,
            } => {
                let xs = spec
                    .values
                    .get(&input.name)
                    .filter(|v| !v.is_empty())
                    .cloned()
                    .unwrap_or_else(|| crate::product_package::value_choices(limits, *default));
                let unit = match kind {
                    ValueKind::Length => " mm",
                    ValueKind::Angle => "°",
                    ValueKind::Number => "",
                };
                Choices {
                    name: input.name.clone(),
                    labels: xs.iter().map(|x| format!("{x}{unit}")).collect(),
                    options: xs.into_iter().map(InputValue::Number).collect(),
                }
            }
        })
        .collect()
}

/// Every combination of `choices` that `allowed` lets through, the last input changing fastest;
/// `Err` past `max`.
pub fn combinations(
    cfg: &Configuration,
    choices: &[Choices],
    max: usize,
    allowed: &dyn Fn(&ConfigValues) -> bool,
) -> Result<Vec<Combination>, String> {
    let total = choices
        .iter()
        .try_fold(1usize, |n, c| n.checked_mul(c.options.len().max(1)))
        .unwrap_or(usize::MAX);
    if total > max {
        return Err(format!(
            "{total} combinations is more than {max}: list the wanted ones in a spec file, or raise the limit"
        ));
    }
    let mut out = Vec::new();
    let mut picks = vec![0usize; choices.len()];
    for _ in 0..total {
        let c = combination(cfg, choices, &picks);
        if allowed(&c.values) {
            out.push(c);
        }
        // The next picks, as an odometer.
        for k in (0..picks.len()).rev() {
            picks[k] += 1;
            if picks[k] < choices[k].options.len() {
                break;
            }
            picks[k] = 0;
        }
    }
    Ok(out)
}

fn combination(cfg: &Configuration, choices: &[Choices], picks: &[usize]) -> Combination {
    let mut values = ConfigValues::default();
    for ((input, c), k) in cfg.inputs.iter().zip(choices).zip(picks) {
        if let Some(v) = c.options.get(*k) {
            values.set(input.id, v.clone());
        }
    }
    Combination {
        picks: picks.to_vec(),
        values,
    }
}

/// The combinations `spec.combinations` names, each input by name and its option by label (a
/// List row's name), `true`/`false`, or number; an input left out takes its default's option.
pub fn listed(
    cfg: &Configuration,
    choices: &[Choices],
    spec: &Spec,
) -> Result<Vec<Combination>, String> {
    let defaults = cfg.complete(&ConfigValues::default());
    spec.combinations
        .iter()
        .enumerate()
        .map(|(n, wanted)| {
            if let Some(unknown) = wanted
                .keys()
                .find(|k| !choices.iter().any(|c| &c.name == *k))
            {
                return Err(format!("combination {}: no input \"{unknown}\"", n + 1));
            }
            let mut picks = Vec::new();
            for (input, c) in cfg.inputs.iter().zip(choices) {
                let k = match wanted.get(&c.name) {
                    None => {
                        let d = defaults.get(input.id);
                        c.options.iter().position(|o| Some(o) == d).unwrap_or(0)
                    }
                    Some(v) => c
                        .options
                        .iter()
                        .zip(&c.labels)
                        .position(|(o, label)| matches_json(o, label, v))
                        .ok_or_else(|| {
                            format!(
                                "combination {}: \"{}\" has no option {v} (it has: {})",
                                n + 1,
                                c.name,
                                c.labels.join(", ")
                            )
                        })?,
                };
                picks.push(k);
            }
            Ok(combination(cfg, choices, &picks))
        })
        .collect()
}

fn matches_json(option: &InputValue, label: &str, v: &Value) -> bool {
    match (option, v) {
        (InputValue::Row(_), Value::String(s)) => s.trim() == label,
        (InputValue::Checked(c), Value::Bool(b)) => c == b,
        (InputValue::Number(x), Value::Number(y)) => y
            .as_f64()
            .is_some_and(|y| (x - y).abs() <= 1e-9 * x.abs().max(1.0)),
        _ => false,
    }
}

/// What one combination built.
pub struct Built {
    pub glb: Vec<u8>,
    pub bom: Value,
    pub part_number: String,
    pub description: String,
    /// The rebuild errors of the studios it shows, as "tab: feature: why".
    pub errors: Vec<String>,
}

/// Switches `element` of `doc` to `values` and builds it.
pub fn build_one(
    doc: &mut Document,
    element: ElementId,
    values: &ConfigValues,
    deflection: f64,
) -> Result<Built, String> {
    SetActiveConfiguration {
        element,
        values: values.clone(),
    }
    .apply(doc)
    .map_err(|e| format!("cannot pick the configuration: {e:?}"))?;
    let doc = &*doc;
    let mut builds: HashMap<ElementId, Arc<Build>> = HashMap::new();
    let mut build_of = |doc: &Document, e: ElementId| -> Option<Arc<Build>> {
        if let Some(b) = builds.get(&e) {
            return Some(b.clone());
        }
        let b = crate::rebuild::build(&doc.element(e)?.active_part_features());
        builds.insert(e, b.clone());
        Some(b)
    };
    let items = export_items(doc, element, &mut build_of)?;
    if items.is_empty() {
        return Err("the configuration shows no parts".into());
    }
    let name = doc
        .element(element)
        .map(|e| e.name.clone())
        .unwrap_or_default();
    let mut req = ExportRequest::new(ModelFormat::Glb, &name, items);
    req.y_up = true;
    req.deflection = deflection;
    let glb = crate::rebuild::exchange::export_files(req)
        .wait()
        .ok_or("the kernel stopped while writing the model")??
        .into_iter()
        .next()
        .ok_or("the model came back empty")?
        .bytes;
    let bom = bom_json(doc, element, &mut build_of)?;
    let owner = PropertyOwner::Assembly { element };
    let text = |key| properties::text(doc, owner, key, None);
    let errors = builds
        .iter()
        .flat_map(|(e, b)| {
            let tab = doc.element(*e).map(|e| e.name.as_str()).unwrap_or("?");
            b.errors.iter().map(move |(f, why)| {
                let feature = doc
                    .element(*e)
                    .and_then(|el| el.features().iter().find(|x| x.id == *f))
                    .map(|x| x.name.clone())
                    .unwrap_or_else(|| format!("{f:?}"));
                format!("{tab}: {feature}: {why}")
            })
        })
        .collect();
    Ok(Built {
        glb,
        bom,
        part_number: text(PropertyKey::PartNumber),
        description: text(PropertyKey::Description),
        errors,
    })
}

/// The studio's own solid parts (not hidden), then every part instance it places where it is
/// (suppressed and hidden ones left out), as the Export dialog takes an assembly.
pub fn export_items(
    doc: &Document,
    element: ElementId,
    build_of: &mut dyn FnMut(&Document, ElementId) -> Option<Arc<Build>>,
) -> Result<Vec<ExportItem>, String> {
    let el = doc.element(element).ok_or("no such tab")?;
    let mut out = Vec::new();
    if el.has_own_parts() {
        let build = build_of(doc, element).ok_or("the tab has no parts")?;
        let features = Arc::new(el.active_part_features());
        for p in build
            .parts
            .iter()
            .filter(|p| p.kind == crate::PartKind::Solid)
        {
            if el.part_props().iter().any(|q| q.part == p.id && q.hidden) {
                continue;
            }
            let name = part_name(doc, element, p.id, &build);
            out.push(ExportItem {
                features: features.clone(),
                part: p.id,
                name: name.clone(),
                pose: None,
                source: (element, p.id),
                source_name: name,
                color: Some(crate::appearance::part_appearance(p, el.part_props())),
                id: Some(crate::product_package::part_key(p.id)),
            });
        }
    }
    let Some(asm) = el.assembly_model() else {
        return Ok(out);
    };
    for o in crate::assembly::structure::occurrences(doc, asm)
        .iter()
        .filter(|o| !o.own && !o.hidden)
    {
        let Some(studio) = doc.element(o.element) else {
            continue;
        };
        let build = build_of(doc, o.element);
        let src = crate::assembly::InstanceSource::Part {
            element: o.element,
            part: o.part,
        };
        let name = crate::assembly::source_part_name(doc, &src, build.as_deref());
        let color = o.appearance.or_else(|| {
            let part = build.as_deref()?.part(o.part)?;
            Some(crate::appearance::part_appearance(
                part,
                studio.part_props(),
            ))
        });
        out.push(ExportItem {
            features: Arc::new(studio.active_part_features()),
            part: o.part,
            name: name.clone(),
            pose: Some(o.pose),
            source: (o.element, o.part),
            source_name: name,
            color,
            id: Some(o.id.to_string()),
        });
    }
    Ok(out)
}

fn part_name(doc: &Document, element: ElementId, part: PartId, build: &Build) -> String {
    properties::text(
        doc,
        PropertyOwner::Part { element, part },
        PropertyKey::Name,
        Some(build),
    )
}

/// The tab's BOM as JSON: `columns`, then `rows` of `item`, `depth`, `quantity`, `unit_mass`
/// (kg) and `cells` (one per column). A tab that places nothing lists its own parts.
pub fn bom_json(
    doc: &Document,
    element: ElementId,
    build_of: &mut dyn FnMut(&Document, ElementId) -> Option<Arc<Build>>,
) -> Result<Value, String> {
    let el = doc.element(element).ok_or("no such tab")?;
    let cols = bom::default_columns();
    let labels: Vec<String> = cols.iter().map(|c| c.label(&doc.properties)).collect();
    if el.assembly_model().is_none() {
        // A Part Studio: a row per solid part.
        let build = build_of(doc, element).ok_or("the tab has no parts")?;
        let rows: Vec<Value> = build
            .parts
            .iter()
            .filter(|p| p.kind == crate::PartKind::Solid)
            .filter(|p| !el.part_props().iter().any(|q| q.part == p.id && q.hidden))
            .enumerate()
            .map(|(k, p)| {
                let owner = PropertyOwner::Part {
                    element,
                    part: p.id,
                };
                let cells: Vec<String> = cols
                    .iter()
                    .map(|c| match c {
                        BomColumn::Item => (k + 1).to_string(),
                        BomColumn::Quantity => "1".into(),
                        BomColumn::Property(key) => {
                            properties::text(doc, owner, *key, Some(&build))
                        }
                    })
                    .collect();
                json!({ "item": (k + 1).to_string(), "depth": 0, "quantity": 1, "cells": cells })
            })
            .collect();
        return Ok(json!({ "columns": labels, "rows": rows }));
    }
    let settings = BomSettings {
        columns: cols,
        ..el.assembly.bom.clone()
    };
    let units = doc.units.clone();
    let b = bom::compute_with(
        doc,
        element,
        &settings,
        &BomOptions::default(),
        &units,
        &mut |e| build_of(doc, e),
    )
    .map_err(|e| format!("cannot compute the BOM: {e:?}"))?;
    let rows: Vec<Value> = b
        .rows
        .iter()
        .filter(|r| !r.excluded && !r.top_level)
        .map(|r| {
            json!({
                "item": r.item,
                "depth": r.depth,
                "quantity": r.quantity,
                "unit_mass": r.unit_mass,
                "cells": r.cells,
            })
        })
        .collect();
    Ok(json!({
        "columns": b.labels,
        "rows": rows,
        "total_quantity": b.total_quantity,
        "total_mass": b.total_mass,
    }))
}

/// The tab a pre-build takes when none is named: the last studio with configuration inputs.
pub fn product_tab(doc: &Document) -> Option<ElementId> {
    doc.elements
        .iter()
        .rev()
        .find(|e| e.is_studio() && !e.configuration.inputs.is_empty())
        .map(|e| e.id)
}

/// A combination's outcome, as the manifest lists it.
pub struct Outcome {
    pub key: String,
    pub ok: bool,
    pub message: String,
}

/// Builds every combination of `element` (`spec` and `allowed` choose them, `max` caps them)
/// into `out`, calling `progress` after each; returns the outcomes.
pub fn write_all(
    doc: &Document,
    element: ElementId,
    spec: &Spec,
    max: usize,
    allowed: &dyn Fn(&ConfigValues) -> bool,
    out: &Path,
    progress: &mut dyn FnMut(usize, usize, &Outcome),
) -> Result<Vec<Outcome>, String> {
    let el = doc.element(element).ok_or("no such tab")?;
    let cfg = el.configuration.clone();
    let choices = choices(&cfg, spec);
    let combos = if spec.combinations.is_empty() {
        combinations(&cfg, &choices, max, allowed)?
    } else {
        listed(&cfg, &choices, spec)?
    };
    std::fs::create_dir_all(out).map_err(|e| format!("cannot make {}: {e}", out.display()))?;
    let deflection = spec.deflection.unwrap_or(0.2).max(1e-3);
    let mut doc = doc.clone();
    let mut entries = Vec::new();
    let mut outcomes = Vec::new();
    for (n, c) in combos.iter().enumerate() {
        let key = c.key();
        let picked: serde_json::Map<String, Value> = choices
            .iter()
            .zip(&c.picks)
            .map(|(ch, k)| (ch.name.clone(), Value::String(ch.labels[*k].clone())))
            .collect();
        let start = std::time::Instant::now();
        let outcome = match build_one(&mut doc, element, &c.values, deflection) {
            Ok(b) => {
                let dir = out.join(&key);
                let written = std::fs::create_dir_all(&dir)
                    .and_then(|_| std::fs::write(dir.join("model.glb"), &b.glb))
                    .and_then(|_| {
                        std::fs::write(
                            dir.join("bom.json"),
                            serde_json::to_vec_pretty(&b.bom).unwrap_or_default(),
                        )
                    });
                if let Err(e) = written {
                    return Err(format!("cannot write {}: {e}", dir.display()));
                }
                entries.push(json!({
                    "key": key,
                    "values": picked,
                    "model": format!("{key}/model.glb"),
                    "bom": format!("{key}/bom.json"),
                    "part_number": b.part_number,
                    "description": b.description,
                    "errors": b.errors,
                }));
                Outcome {
                    key: key.clone(),
                    ok: b.errors.is_empty(),
                    message: format!(
                        "{:.1} s, {} kB{}",
                        start.elapsed().as_secs_f64(),
                        b.glb.len() / 1024,
                        if b.errors.is_empty() {
                            String::new()
                        } else {
                            format!(
                                ", {} rebuild error(s): {}",
                                b.errors.len(),
                                b.errors.join("; ")
                            )
                        }
                    ),
                }
            }
            Err(why) => {
                entries.push(json!({ "key": key, "values": picked, "failed": why }));
                Outcome {
                    key: key.clone(),
                    ok: false,
                    message: why,
                }
            }
        };
        progress(n + 1, combos.len(), &outcome);
        outcomes.push(outcome);
    }
    let inputs: Vec<Value> = choices
        .iter()
        .map(|c| json!({ "name": c.name, "options": c.labels }))
        .collect();
    let manifest = json!({
        "format": 1,
        "tab": el.name,
        "inputs": inputs,
        "combinations": entries,
    });
    std::fs::write(
        out.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap_or_default(),
    )
    .map_err(|e| format!("cannot write the manifest: {e}"))?;
    Ok(outcomes)
}
