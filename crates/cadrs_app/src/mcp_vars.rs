//! The MCP server's variable tools (#476): read a tab's variables (a Part Studio's Variable
//! features and the Variable Studios' variables it can use, or a Variable Studio's table), set
//! (or rename, every use following, #849) or delete one by name, and add a Variable Studio
//! tab. Each change is one undo step of the open document; Variable features are made with
//! add_feature's "Variable".
//!
//! Also `set_threads_cosmetic` (#493): every Thread feature of a Part Studio cosmetic or
//! modelled at once, as the Thread dialog's *All threads* button.

use bevy::prelude::*;
use cadrs_core::commands::{
    AddElement, DeleteFeature, NewElementKind, SetFeature, SetThreadsCosmetic,
};
use cadrs_core::document::{Element, ElementKind};
use cadrs_core::variable_rename::{RenameVariable, VariableTarget};
use cadrs_core::variable_studio::{self as vs, SetVariableStudio, StudioVariable};
use cadrs_core::variables::{VariableFeature, VariableType};
use cadrs_core::{ElementId, FeatureKind};
use cadrs_mcp::tools;
use cadrs_sketch::units::Units;
use serde_json::{Value, json};

use crate::ActiveDocument;
use crate::mcp::{doc, doc_mut};

fn units(world: &World) -> Units {
    world
        .get_resource::<crate::WorkspaceUnits>()
        .map(|u| u.0)
        .unwrap_or_default()
}

/// The tab named `name`, or the active one.
fn tab<'a>(world: &'a World, name: Option<&str>) -> Result<&'a Element, String> {
    let d = doc(world)?;
    match name {
        Some(n) => d
            .doc
            .elements
            .iter()
            .find(|e| e.name == n)
            .ok_or_else(|| format!("no tab named {n:?}")),
        None => d.active_element().ok_or_else(|| "no tab is active".into()),
    }
}

/// A variable's name as given: with or without its `#`.
fn bare(name: &str) -> &str {
    name.trim().trim_start_matches('#')
}

fn round(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

/// A variable as the tools show it.
fn var_json(v: &VariableFeature, units: &Units) -> Value {
    json!({
        "name": v.name,
        "expr": v.expr,
        "value": round(v.value),
        "shows": v.display(units),
        "var_type": v.var_type,
        "kind": v.kind,
        "description": v.description,
    })
}

/// get_variables: a Part Studio's Variable features (in list order, each with its feature's
/// name and any error) and the Variable Studios' variables it can use; or a Variable Studio's
/// own rows (each with its value or error), the tables it inserts and whether it is available.
pub fn get_variables(world: &World, p: &tools::GetVariables) -> Result<Value, String> {
    let e = tab(world, p.tab.as_deref())?;
    describe(world, e)
}

fn describe(world: &World, e: &Element) -> Result<Value, String> {
    let d = doc(world)?;
    let units = units(world);
    match &e.kind {
        ElementKind::PartStudio { .. } => {
            let problems = cadrs_core::variables::check(&e.active_features(), &units);
            let variables: Vec<Value> = e
                .features()
                .iter()
                .filter_map(|f| match &f.kind {
                    FeatureKind::Variable(v) => {
                        let mut j = var_json(v, &units);
                        j["feature"] = json!(f.name);
                        if let Some((_, m)) = problems.iter().find(|(id, _)| *id == f.id) {
                            j["error"] = json!(m);
                        }
                        Some(j)
                    }
                    _ => None,
                })
                .collect();
            let studios: Vec<Value> = vs::document_variables(&d.doc)
                .iter()
                .map(|v| {
                    json!({
                        "name": v.name,
                        "value": round(v.value),
                        "kind": v.kind,
                        "studio": d.doc.element(v.studio).map(|s| s.name.clone()),
                        "description": v.description,
                    })
                })
                .collect();
            Ok(json!({
                "tab": e.name,
                "kind": "Part Studio",
                "variables": variables,
                "from_variable_studios": studios,
            }))
        }
        ElementKind::VariableStudio(s) => {
            let eval = vs::evaluate(&d.doc, e.id);
            let variables: Vec<Value> = s
                .variables
                .iter()
                .map(|r| {
                    let mut j = var_json(&r.var, &units);
                    if let Some(err) = eval
                        .as_ref()
                        .and_then(|ev| ev.table.row(r.id))
                        .and_then(|row| row.error.clone())
                    {
                        j["error"] = json!(err);
                    }
                    j
                })
                .collect();
            Ok(json!({
                "tab": e.name,
                "kind": "Variable Studio",
                "available": s.available,
                "variables": variables,
                "inserted": s.inserted.iter().map(|t| t.label(&d.doc)).collect::<Vec<_>>(),
            }))
        }
        _ => Err(format!(
            "{:?} has no variables: they live in a Part Studio or a Variable Studio",
            e.name
        )),
    }
}

/// The variable `v` with set_variable's changes.
fn changed(
    v: &VariableFeature,
    p: &tools::SetVariable,
    units: &Units,
) -> Result<VariableFeature, String> {
    let var_type: VariableType = match &p.var_type {
        Some(t) => serde_json::from_value(json!(t)).map_err(|e| format!("var_type: {e}"))?,
        None => v.var_type,
    };
    let expr = match &p.expr {
        Some(Value::String(s)) if !s.trim().is_empty() => var_type.with_unit(s, units),
        Some(Value::Number(n)) => var_type.with_unit(&n.to_string(), units),
        Some(other) => return Err(format!("expr: {other} is not an expression or a number")),
        None => v.expr.clone(),
    };
    let mut out = VariableFeature::typed(var_type, &v.name, &expr);
    out.description = p
        .description
        .clone()
        .unwrap_or_else(|| v.description.clone());
    if let Some(problem) = out.problem() {
        return Err(problem.into());
    }
    Ok(out)
}

/// set_variable: changes a variable by name. In a Part Studio, its Variable feature (made with
/// add_feature); in a Variable Studio, its row, or a new row at the end if there is none. With
/// `new_name`, renamed first, every use following ([`RenameVariable`]); the rename and the
/// other changes are one undo step, and a change refused takes the rename back.
pub fn set_variable(world: &mut World, p: &tools::SetVariable) -> Result<Value, String> {
    let units = units(world);
    let name = bare(&p.name).to_string();
    let e = tab(world, p.tab.as_deref())?.clone();
    let new_name = p
        .new_name
        .as_deref()
        .map(bare)
        .filter(|n| *n != name)
        .map(str::to_string);
    let mut d = doc_mut(world)?;
    let mark = d.history.undo_len();
    if let Some(to) = &new_name {
        rename(&mut d, &e, &name, to)?;
    }
    let current = new_name.clone().unwrap_or(name);
    let edits = p.expr.is_some() || p.var_type.is_some() || p.description.is_some();
    if edits || new_name.is_none() {
        if let Err(err) = change(&mut d, e.id, &current, p, &units, new_name.is_some()) {
            if new_name.is_some() {
                d.undo();
                d.discard_since(mark);
            }
            return Err(err);
        }
        // The rename and the change: one step (same scope, see `change`), else neither.
        if new_name.is_some() && !d.squash_since(mark, format!("Set #{current}")) {
            d.undo();
            d.undo();
            d.discard_since(mark);
            return Err("set_variable: the rename and the change can't be one undo step".into());
        }
    }
    let e = tab(world, Some(&e.name))?;
    describe(world, e)
}

/// set_variable's `new_name`: the variable `#from` of the tab `e` renamed to `#to`.
fn rename(d: &mut ActiveDocument, e: &Element, from: &str, to: &str) -> Result<(), String> {
    let missing = || format!("{:?} has no variable #{from} to rename", e.name);
    let target = match &e.kind {
        ElementKind::PartStudio { .. } => VariableTarget::Feature {
            element: e.id,
            feature: e
                .features()
                .iter()
                .find(|f| matches!(&f.kind, FeatureKind::Variable(v) if v.name == from))
                .ok_or_else(missing)?
                .id,
        },
        ElementKind::VariableStudio(s) => VariableTarget::StudioRow {
            element: e.id,
            row: s
                .variables
                .iter()
                .find(|r| r.var.name == from)
                .ok_or_else(missing)?
                .id,
        },
        _ => return Err(format!("{:?} has no variables", e.name)),
    };
    d.execute(&RenameVariable {
        target,
        from: from.into(),
        to: to.into(),
    })
    .map_err(|e| e.to_string())
}

/// set_variable's changes but the name, to the variable `#name` of the tab `element`. After a
/// rename (`renamed`), a Variable Studio's change holds the whole document as the rename did,
/// so the two merge into one undo step.
fn change(
    d: &mut ActiveDocument,
    element: ElementId,
    name: &str,
    p: &tools::SetVariable,
    units: &Units,
    renamed: bool,
) -> Result<(), String> {
    let e = d.doc.element(element).ok_or("the tab is gone")?.clone();
    match &e.kind {
        ElementKind::PartStudio { .. } => {
            let f = e
                .features()
                .iter()
                .find(|f| matches!(&f.kind, FeatureKind::Variable(v) if v.name == name))
                .ok_or_else(|| {
                    format!(
                        "{:?} has no variable #{name}: add_feature {{\"type\": \"Variable\"}} makes one",
                        e.name
                    )
                })?;
            let FeatureKind::Variable(v) = &f.kind else {
                unreachable!("found as a Variable")
            };
            let v = changed(v, p, units)?;
            d.execute(&SetFeature {
                element: e.id,
                feature: f.id,
                kind: FeatureKind::Variable(v),
                label: format!("Edit {}", f.name),
            })
            .map_err(|e| e.to_string())?;
        }
        ElementKind::VariableStudio(s) => {
            let mut s = (**s).clone();
            match s.variables.iter_mut().find(|r| r.var.name == name) {
                Some(r) => r.var = changed(&r.var, p, units)?,
                None => {
                    if p.expr.is_none() {
                        return Err(format!(
                            "{:?} has no variable #{name}: give its expr to add it",
                            e.name
                        ));
                    }
                    let blank = VariableFeature::typed(VariableType::Length, name, "0 mm");
                    s.variables
                        .push(StudioVariable::new(changed(&blank, p, units)?));
                }
            }
            let mut cmd = SetVariableStudio::new(&d.doc, e.id, s, format!("Set #{name}"));
            cmd.reaches_others |= renamed;
            d.execute(&cmd).map_err(|e| e.to_string())?;
        }
        _ => return Err(format!("{:?} has no variables", e.name)),
    }
    Ok(())
}

/// delete_variable: removes a Part Studio's Variable feature, or a Variable Studio's row.
pub fn delete_variable(world: &mut World, p: &tools::DeleteVariable) -> Result<Value, String> {
    let name = bare(&p.name).to_string();
    let e = tab(world, p.tab.as_deref())?.clone();
    let mut d = doc_mut(world)?;
    let missing = || format!("{:?} has no variable #{name}", e.name);
    match &e.kind {
        ElementKind::PartStudio { .. } => {
            let f = e
                .features()
                .iter()
                .find(|f| matches!(&f.kind, FeatureKind::Variable(v) if v.name == name))
                .ok_or_else(missing)?;
            d.execute(&DeleteFeature {
                element: e.id,
                feature: f.id,
                label: format!("Delete {}", f.name),
            })
            .map_err(|e| e.to_string())?;
        }
        ElementKind::VariableStudio(s) => {
            let mut s = (**s).clone();
            let before = s.variables.len();
            s.variables.retain(|r| r.var.name != name);
            if s.variables.len() == before {
                return Err(missing());
            }
            let cmd = SetVariableStudio::new(&d.doc, e.id, s, format!("Delete #{name}"));
            d.execute(&cmd).map_err(|e| e.to_string())?;
        }
        _ => return Err(format!("{:?} has no variables", e.name)),
    }
    let e = tab(world, Some(&e.name))?;
    describe(world, e)
}

/// add_variable_studio: a new, empty Variable Studio tab after the active one (not made active,
/// so the tools keep working on the active Part Studio). Its variables reach every Part Studio
/// and Assembly of the document.
pub fn add_variable_studio(world: &mut World, p: &tools::AddPartStudio) -> Result<Value, String> {
    let mut d = doc_mut(world)?;
    let id = ElementId::new();
    let after = d.active;
    d.execute(&AddElement {
        id,
        kind: NewElementKind::VariableStudio,
        name: p.name.clone(),
        after,
    })
    .map_err(|e| e.to_string())?;
    let e = doc(world)?.doc.element(id).ok_or("the new tab is gone")?;
    describe(world, e)
}

/// set_threads_cosmetic: every Thread feature of the tab cosmetic or modelled (one undo step).
pub fn set_threads_cosmetic(
    world: &mut World,
    p: &tools::SetThreadsCosmetic,
) -> Result<Value, String> {
    let e = tab(world, p.tab.as_deref())?;
    if !e.is_studio() {
        return Err(format!("{:?} is not a Part Studio", e.name));
    }
    let (id, name) = (e.id, e.name.clone());
    let count = |e: &Element| {
        let threads: Vec<bool> = e
            .features()
            .iter()
            .filter_map(|f| match &f.kind {
                FeatureKind::Thread(x) => Some(x.cosmetic),
                _ => None,
            })
            .collect();
        let cosmetic = threads.iter().filter(|c| **c).count();
        (threads.len(), cosmetic)
    };
    let (threads, cosmetic) = count(e);
    if threads == 0 {
        return Err(format!("{name:?} has no Thread feature"));
    }
    let already = if p.cosmetic {
        cosmetic
    } else {
        threads - cosmetic
    };
    if already < threads {
        doc_mut(world)?
            .execute(&SetThreadsCosmetic {
                element: id,
                cosmetic: p.cosmetic,
            })
            .map_err(|e| e.to_string())?;
    }
    let e = doc(world)?.doc.element(id).ok_or("the tab is gone")?;
    let (threads, cosmetic) = count(e);
    Ok(json!({ "tab": name, "threads": threads, "cosmetic": cosmetic }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ActiveDocument;
    use cadrs_core::Document;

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

    fn world() -> World {
        let mut world = World::new();
        world.insert_resource(ActiveDocument::new(doc_with_assembly()));
        world.insert_resource(crate::WorkspaceUnits::default());
        world
    }

    fn volume(world: &World) -> f64 {
        let d = &world.resource::<ActiveDocument>().doc;
        cadrs_core::rebuild::build(&d.elements[0].active_features())
            .parts
            .iter()
            .map(|q| q.mass.as_ref().unwrap().volume)
            .sum()
    }

    /// A 10 × 10 block whose height is `expr`.
    fn block(world: &mut World, expr: &str) {
        let sketch = crate::mcp::add_sketch(
            world,
            &p(json!({ "plane": "Top", "entities": [
                { "type": "rectangle", "x0": 0, "y0": 0, "x1": 10, "y1": 10 },
            ] })),
        )
        .unwrap();
        crate::mcp::extrude(world, &p(json!({ "sketch": sketch["sketch"], "depth": 5 }))).unwrap();
        crate::mcp::edit_feature(
            world,
            &p(json!({ "name": "Extrude 1", "params": { "depth_expr": expr } })),
        )
        .unwrap();
    }

    /// A Part Studio's Variable: read, set (the block follows), refused when missing, deleted.
    #[test]
    fn a_part_studios_variables() {
        let mut world = world();
        crate::mcp::add_feature(
            &mut world,
            &p(json!({ "type": "Variable", "params": { "name": "h", "expr": "5 mm" } })),
        )
        .unwrap();
        block(&mut world, "#h");
        assert!((volume(&world) - 500.0).abs() < 1e-6);

        let v = get_variables(&world, &p(json!({}))).unwrap();
        assert_eq!(v["kind"], "Part Studio");
        assert_eq!(v["variables"][0]["name"], "h");
        assert_eq!(v["variables"][0]["feature"], "#h");
        assert_eq!(v["variables"][0]["value"], 5.0);

        // A number takes the type's unit; `#` is optional.
        let v = set_variable(
            &mut world,
            &p(json!({ "name": "#h", "expr": 12, "description": "height" })),
        )
        .unwrap();
        assert_eq!(v["variables"][0]["expr"], "12 mm");
        assert_eq!(v["variables"][0]["description"], "height");
        assert!((volume(&world) - 1200.0).abs() < 1e-6, "{}", volume(&world));

        assert!(set_variable(&mut world, &p(json!({ "name": "w", "expr": "1 mm" }))).is_err());
        assert!(set_variable(&mut world, &p(json!({ "name": "h", "expr": "" }))).is_err());

        let v = delete_variable(&mut world, &p(json!({ "name": "h" }))).unwrap();
        assert_eq!(v["variables"], json!([]));
        assert!(delete_variable(&mut world, &p(json!({ "name": "h" }))).is_err());
    }

    /// `new_name` renames the variable and its uses, with the other changes, in one undo
    /// step; a taken name, or a change refused, leaves everything as it was.
    #[test]
    fn renaming_a_variable_renames_its_uses() {
        let mut world = world();
        for (name, expr) in [("h", "5 mm"), ("w", "2 mm")] {
            crate::mcp::add_feature(
                &mut world,
                &p(json!({ "type": "Variable", "params": { "name": name, "expr": expr } })),
            )
            .unwrap();
        }
        block(&mut world, "#h * 2");
        let depth = |world: &World| {
            let d = &world.resource::<ActiveDocument>().doc;
            let f = d.elements[0]
                .features()
                .iter()
                .find(|f| f.name == "Extrude 1");
            f.unwrap().extrude().unwrap().depth_expr.clone()
        };
        let steps = |world: &World| world.resource::<ActiveDocument>().history.undo_len();
        let before = steps(&world);

        let v = set_variable(
            &mut world,
            &p(json!({ "name": "h", "new_name": "#height", "expr": 6 })),
        )
        .unwrap();
        assert_eq!(v["variables"][0]["name"], "height");
        assert_eq!(v["variables"][0]["feature"], "#height");
        assert_eq!(v["variables"][0]["expr"], "6 mm");
        assert_eq!(depth(&world), "#height * 2");
        assert!((volume(&world) - 1200.0).abs() < 1e-6, "{}", volume(&world));
        assert_eq!(steps(&world), before + 1);

        // Taken, or with a value that doesn't evaluate: nothing changes.
        let e = set_variable(&mut world, &p(json!({ "name": "height", "new_name": "w" })));
        assert!(e.unwrap_err().contains("#w is already a variable"));
        let e = set_variable(
            &mut world,
            &p(json!({ "name": "height", "new_name": "tall", "expr": "" })),
        );
        assert!(e.is_err());
        assert_eq!(depth(&world), "#height * 2");
        assert_eq!(steps(&world), before + 1);

        world.resource_mut::<ActiveDocument>().undo();
        assert_eq!(depth(&world), "#h * 2");

        // A Variable Studio's row: renamed and changed in one step, the Part Studio following.
        add_variable_studio(&mut world, &p(json!({ "name": "Sizes" }))).unwrap();
        set_variable(
            &mut world,
            &p(json!({ "tab": "Sizes", "name": "side", "expr": "10 mm" })),
        )
        .unwrap();
        crate::mcp::edit_feature(
            &mut world,
            &p(json!({ "name": "Extrude 1", "params": { "depth_expr": "#side" } })),
        )
        .unwrap();
        let before = steps(&world);
        let v = set_variable(
            &mut world,
            &p(json!({ "tab": "Sizes", "name": "side", "new_name": "edge", "expr": 3 })),
        )
        .unwrap();
        assert_eq!(v["variables"][0]["name"], "edge");
        assert_eq!(depth(&world), "#edge");
        assert!((volume(&world) - 300.0).abs() < 1e-6, "{}", volume(&world));
        assert_eq!(steps(&world), before + 1);
    }

    /// A Variable Studio: added, a row set (added) and changed, used by a Part Studio, deleted.
    #[test]
    fn a_variable_studios_rows() {
        let mut world = world();
        let s = add_variable_studio(&mut world, &p(json!({ "name": "Sizes" }))).unwrap();
        assert_eq!(
            (&s["tab"], &s["kind"]),
            (&json!("Sizes"), &json!("Variable Studio"))
        );
        // Still on the Part Studio.
        assert_eq!(
            tab(&world, None).unwrap().name,
            world.resource::<ActiveDocument>().doc.elements[0].name
        );
        // No expr: no new row.
        assert!(set_variable(&mut world, &p(json!({ "name": "h", "tab": "Sizes" }))).is_err());
        let s = set_variable(
            &mut world,
            &p(json!({ "name": "h", "expr": "7 mm", "tab": "Sizes" })),
        )
        .unwrap();
        assert_eq!(s["variables"][0]["value"], 7.0);

        block(&mut world, "#h");
        let v = get_variables(&world, &p(json!({}))).unwrap();
        assert_eq!(v["from_variable_studios"][0]["name"], "h");
        assert_eq!(v["from_variable_studios"][0]["studio"], "Sizes");
        assert!((volume(&world) - 700.0).abs() < 1e-6, "{}", volume(&world));

        set_variable(
            &mut world,
            &p(json!({ "name": "h", "expr": 3, "tab": "Sizes" })),
        )
        .unwrap();
        let s = get_variables(&world, &p(json!({ "tab": "Sizes" }))).unwrap();
        assert_eq!(s["variables"][0]["expr"], "3 mm");
        assert!((volume(&world) - 300.0).abs() < 1e-6, "{}", volume(&world));

        let s = delete_variable(&mut world, &p(json!({ "name": "h", "tab": "Sizes" }))).unwrap();
        assert_eq!(s["variables"], json!([]));
        assert!(get_variables(&world, &p(json!({ "tab": "Assembly 1" }))).is_err());
    }

    /// #493: set_threads_cosmetic flips every thread of the studio in one undo step.
    #[test]
    fn all_threads_turn_cosmetic() {
        let mut world = world();
        let threads = |world: &World| -> Vec<bool> {
            world.resource::<ActiveDocument>().doc.elements[0]
                .features()
                .iter()
                .filter_map(|f| match &f.kind {
                    FeatureKind::Thread(x) => Some(x.cosmetic),
                    _ => None,
                })
                .collect()
        };
        let all = |world: &mut World, on: bool| {
            set_threads_cosmetic(world, &p(json!({ "cosmetic": on })))
        };
        assert!(all(&mut world, true).is_err(), "no thread yet");
        {
            let mut d = world.resource_mut::<ActiveDocument>();
            let element = d.doc.elements[0].id;
            for cosmetic in [false, true] {
                d.execute(&cadrs_core::commands::AddFeature {
                    element,
                    feature: cadrs_core::FeatureId::new(),
                    base_name: "Thread".into(),
                    kind: FeatureKind::Thread(cadrs_core::thread::ThreadFeature {
                        cosmetic,
                        ..Default::default()
                    }),
                })
                .unwrap();
            }
        }
        let undo = world.resource::<ActiveDocument>().history.undo_len();
        let r = all(&mut world, true).unwrap();
        assert_eq!(
            (r["threads"].as_u64(), r["cosmetic"].as_u64()),
            (Some(2), Some(2))
        );
        assert_eq!(threads(&world), [true, true]);
        assert_eq!(
            world.resource::<ActiveDocument>().history.undo_len(),
            undo + 1
        );
        // Already so: no step.
        all(&mut world, true).unwrap();
        assert_eq!(
            world.resource::<ActiveDocument>().history.undo_len(),
            undo + 1
        );
        all(&mut world, false).unwrap();
        assert_eq!(threads(&world), [false, false]);
    }
}
