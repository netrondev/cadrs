//! A configuration's parameters of a studio's instances and mates (#490): whether an instance or
//! a mate is suppressed, a mate's offsets, and the configuration of an instance of a configured
//! studio, input by input. They are columns like a feature's ([`super::ParamTarget`]): the
//! instance or mate reads `#name` (a suppression variable, an offset's expression, an input's
//! expression), so a parent's input reaches the studios placed in it. An instance's List input
//! is a text column instead, each cell a row's name, written when the configuration is shown.
//! So is a property of the studio as an assembly ([`ParamTarget::AssemblyProperty`]: the Part
//! number its row has in a parent's BOM), written into the assembly's properties.

use cadrs_sketch::units::{Quantity, Units, VarValue};

use super::{
    CellValue, ColumnKind, ConfigValues, Configuration, InputKind, InputValue, ParamTarget, plain,
    reference, suppression,
};
use crate::assembly::mate::{MateKind, OffsetSlot};
use crate::assembly::{Assembly, Instance};
use crate::document::{Document, Element};
use crate::ids::ElementId;

impl ParamTarget {
    /// Whether it is a parameter of an instance or a mate.
    pub fn of_assembly(&self) -> bool {
        matches!(
            self,
            ParamTarget::InstanceSuppressed { .. }
                | ParamTarget::MateSuppressed { .. }
                | ParamTarget::MateValue { .. }
                | ParamTarget::InstanceInput { .. }
                | ParamTarget::AssemblyProperty { .. }
        )
    }
}

fn slot_quantity(slot: OffsetSlot) -> Quantity {
    if slot == OffsetSlot::Angle {
        Quantity::Angle
    } else {
        Quantity::Length
    }
}

fn slot_label(slot: OffsetSlot) -> &'static str {
    match slot {
        OffsetSlot::X => "Offset X",
        OffsetSlot::Y => "Offset Y",
        OffsetSlot::Z => "Offset Z",
        OffsetSlot::Angle => "Angle",
    }
}

/// What an assembly target's values measure.
pub(super) fn quantity(target: &ParamTarget) -> Option<Quantity> {
    match target {
        ParamTarget::MateValue { slot, .. } => Some(slot_quantity(*slot)),
        ParamTarget::InstanceInput { kind, .. }
            if !matches!(kind, ColumnKind::Boolean | ColumnKind::Text) =>
        {
            Some(kind.quantity())
        }
        _ => None,
    }
}

/// Whether the instance or mate an assembly target is of is still there.
pub(super) fn exists(target: &ParamTarget, asm: &Assembly) -> bool {
    match target {
        ParamTarget::InstanceSuppressed { instance }
        | ParamTarget::InstanceInput { instance, .. } => asm.instance(*instance).is_some(),
        ParamTarget::MateSuppressed { mate } | ParamTarget::MateValue { mate, .. } => {
            asm.mate(*mate).is_some()
        }
        _ => true,
    }
}

/// How the configuration table heads an assembly target's column: "Bolt <1> · Suppressed",
/// "Slider 1 · Offset Z", "Bolt <1> · Size".
pub fn label(target: &ParamTarget, doc: &Document, el: &Element) -> Option<String> {
    let asm = &el.assembly;
    let instance = |id| {
        asm.instance(id)
            .map_or("(deleted)".to_string(), |i| instance_name(doc, i))
    };
    let mate = |id| {
        asm.mate(id)
            .map_or("(deleted)".to_string(), |m| m.name.clone())
    };
    Some(match target {
        ParamTarget::InstanceSuppressed { instance: i } => {
            format!("{} · Suppressed", instance(*i))
        }
        ParamTarget::MateSuppressed { mate: m } => format!("{} · Suppressed", mate(*m)),
        ParamTarget::MateValue { mate: m, slot } => {
            format!("{} · {}", mate(*m), slot_label(*slot))
        }
        ParamTarget::InstanceInput {
            instance: i, input, ..
        } => {
            let name = asm
                .instance(*i)
                .and_then(|i| source_configuration(doc, i))
                .and_then(|c| c.input(*input).map(|x| x.name.clone()))
                .unwrap_or_else(|| "Configuration".into());
            format!("{} · {name}", instance(*i))
        }
        ParamTarget::AssemblyProperty { key } => {
            format!("{} · {}", el.name, key.label(&doc.properties))
        }
        _ => return None,
    })
}

/// An instance's name as the list shows it: "Bolt <1>".
pub fn instance_name(doc: &Document, i: &Instance) -> String {
    i.name(&crate::assembly::source_part_name(doc, &i.source, None))
}

/// The studio tab an instance comes from, whatever copy it names.
pub fn studio_of(i: &Instance) -> ElementId {
    i.configuration
        .as_ref()
        .map_or(i.source.element(), |c| c.studio)
}

/// The studios' configurations by tab, for [`refresh`] and the cells' values: each cloned when
/// first asked for.
pub fn configurations(doc: &Document) -> impl Fn(ElementId) -> Option<Configuration> + '_ {
    |id| {
        doc.elements
            .iter()
            .find(|e| e.id == id)
            .map(|e| e.configuration.clone())
            .filter(|c| !c.is_empty())
    }
}

/// The configuration of the studio an instance comes from (the tab's, whatever copy the
/// instance names).
pub fn source_configuration<'a>(doc: &'a Document, i: &Instance) -> Option<&'a Configuration> {
    let studio = studio_of(i);
    doc.elements
        .iter()
        .find(|e| e.id == studio)
        .map(|e| &e.configuration)
        .filter(|c| !c.is_empty())
}

/// The parameters of an instance that can be configured: its suppression, and each input of
/// its studio's configuration.
pub fn configurable_instance(doc: &Document, i: &Instance) -> Vec<ParamTarget> {
    let mut out = vec![ParamTarget::InstanceSuppressed { instance: i.id }];
    if let Some(c) = source_configuration(doc, i) {
        for input in c.inputs.iter().filter(|x| c.sets(x)) {
            out.push(ParamTarget::InstanceInput {
                instance: i.id,
                input: input.id,
                kind: match &input.kind {
                    InputKind::List { .. } => ColumnKind::Text,
                    InputKind::Checkbox { .. } => ColumnKind::Boolean,
                    InputKind::Value { kind, .. } => {
                        ColumnKind::of(kind.variable_kind().quantity())
                    }
                },
            });
        }
    }
    out
}

/// The properties of the studio as an assembly that can be configured: Part number,
/// Description, Revision, Vendor, Category and the document's custom properties. None for a
/// studio that places nothing (it is no row of a BOM).
pub fn configurable_own(
    el: &Element,
    settings: &crate::properties::PropertySettings,
) -> Vec<ParamTarget> {
    if el.assembly_model().is_none() {
        return Vec::new();
    }
    settings
        .all_keys()
        .into_iter()
        .filter(|k| k.is_configurable() && *k != crate::properties::PropertyKey::Name)
        .map(|key| ParamTarget::AssemblyProperty { key })
        .collect()
}

/// The parameters of a mate feature that can be configured: its suppression and, for a mate
/// with an offset, the offset's fields.
pub fn configurable_mate(f: &crate::assembly::mate::MateFeature) -> Vec<ParamTarget> {
    let mut out = Vec::new();
    if let MateKind::Mate(m) = &f.kind
        && m.offset.is_some()
    {
        for slot in [
            OffsetSlot::X,
            OffsetSlot::Y,
            OffsetSlot::Z,
            OffsetSlot::Angle,
        ] {
            out.push(ParamTarget::MateValue { mate: f.id, slot });
        }
    }
    if !matches!(f.kind, MateKind::Variable(_)) {
        out.push(ParamTarget::MateSuppressed { mate: f.id });
    }
    out
}

fn offset_value(asm: &Assembly, target: &ParamTarget) -> Option<f64> {
    let ParamTarget::MateValue { mate, slot } = target else {
        return None;
    };
    let o = asm.mate(*mate)?.mate()?.offset.as_ref()?;
    Some(match slot {
        OffsetSlot::X => o.translation[0],
        OffsetSlot::Y => o.translation[1],
        OffsetSlot::Z => o.translation[2],
        OffsetSlot::Angle => o.angle.to_degrees(),
    })
}

/// The value an assembly target has now, as a cell.
pub(super) fn current(
    target: &ParamTarget,
    child_of: &dyn Fn(ElementId) -> Option<Configuration>,
    asm: &Assembly,
) -> Option<CellValue> {
    Some(match target {
        ParamTarget::InstanceSuppressed { instance } => {
            CellValue::Bool(asm.instance(*instance)?.suppressed)
        }
        ParamTarget::MateSuppressed { mate } => CellValue::Bool(asm.mate(*mate)?.suppressed),
        ParamTarget::MateValue { mate, slot } => {
            let f = asm.mate(*mate)?;
            match f.exprs.iter().find(|(s, _)| s == slot) {
                Some((_, e)) => CellValue::Expr(e.trim().to_string()),
                None => CellValue::Expr(plain(offset_value(asm, target)?, slot_quantity(*slot))),
            }
        }
        ParamTarget::InstanceInput {
            instance,
            input,
            kind,
        } => {
            let i = asm.instance(*instance)?;
            if let Some((_, e)) = i.configuration_exprs.iter().find(|(x, _)| x == input) {
                return Some(CellValue::Expr(e.trim().to_string()));
            }
            let c = child_of(studio_of(i))?;
            let child = c.input(*input)?;
            let value = i.configuration.as_ref().and_then(|c| c.values.get(*input));
            match child.resolve_value(value) {
                super::Resolved::Row(r) => match &child.kind {
                    InputKind::List { rows, .. } => CellValue::Expr(rows.get(r)?.name.clone()),
                    _ => return None,
                },
                super::Resolved::Checked(b) => CellValue::Bool(b),
                super::Resolved::Number(x) => CellValue::Expr(plain(x, kind.quantity())),
            }
        }
        ParamTarget::AssemblyProperty { key } => {
            CellValue::Expr(asm.properties.text(*key).unwrap_or_default().to_string())
        }
        _ => return None,
    })
}

/// Whether the assembly target reads `#name` (as [`bind`] makes it). A text column binds
/// nothing, so it always does.
pub(super) fn is_bound(target: &ParamTarget, name: &str, asm: &Assembly) -> bool {
    let r = reference(name);
    match target {
        ParamTarget::InstanceSuppressed { instance } => asm
            .instance(*instance)
            .is_some_and(|i| i.suppress_by.as_ref() == Some(&suppression(name))),
        ParamTarget::MateSuppressed { mate } => asm
            .mate(*mate)
            .is_some_and(|f| f.suppress_by.as_ref() == Some(&suppression(name))),
        ParamTarget::MateValue { mate, slot } => asm.mate(*mate).is_some_and(|f| {
            f.exprs
                .iter()
                .any(|(s, e)| s == slot && e.trim() == r.as_str())
        }),
        ParamTarget::InstanceInput {
            instance, input, ..
        } => asm.instance(*instance).is_some_and(|i| {
            i.configuration_exprs
                .iter()
                .any(|(x, e)| x == input && e.trim() == r.as_str())
        }),
        _ => true,
    }
}

/// Makes the assembly target read `#name`.
pub(super) fn bind(target: &ParamTarget, name: &str, asm: &mut Assembly) {
    let r = reference(name);
    match target {
        ParamTarget::InstanceSuppressed { instance } => {
            if let Some(i) = asm.instance_mut(*instance) {
                i.suppress_by = Some(suppression(name));
            }
        }
        ParamTarget::MateSuppressed { mate } => {
            if let Some(f) = asm.mates.iter_mut().find(|f| f.id == *mate) {
                f.suppress_by = Some(suppression(name));
            }
        }
        ParamTarget::MateValue { mate, slot } => {
            if let Some(f) = asm.mates.iter_mut().find(|f| f.id == *mate) {
                f.exprs.retain(|(s, _)| s != slot);
                f.exprs.push((*slot, r));
            }
        }
        ParamTarget::InstanceInput {
            instance, input, ..
        } => {
            if let Some(i) = asm.instance_mut(*instance) {
                i.configuration_exprs.retain(|(x, _)| x != input);
                i.configuration_exprs.push((*input, r));
            }
        }
        _ => {}
    }
}

/// Makes the assembly target hold `value` itself (it is no longer configured).
pub(super) fn unbind(
    target: &ParamTarget,
    value: &CellValue,
    doc_configuration: Option<&Configuration>,
    asm: &mut Assembly,
    units: &Units,
) {
    match (target, value) {
        (ParamTarget::InstanceSuppressed { instance }, CellValue::Bool(b)) => {
            if let Some(i) = asm.instance_mut(*instance) {
                i.suppress_by = None;
                i.suppressed = *b;
            }
        }
        (ParamTarget::MateSuppressed { mate }, CellValue::Bool(b)) => {
            if let Some(f) = asm.mates.iter_mut().find(|f| f.id == *mate) {
                f.suppress_by = None;
                f.suppressed = *b;
            }
        }
        (ParamTarget::MateValue { mate, slot }, CellValue::Expr(e)) => {
            let Some(f) = asm.mates.iter_mut().find(|f| f.id == *mate) else {
                return;
            };
            f.exprs.retain(|(s, _)| s != slot);
            if e.contains('#') {
                f.exprs.push((*slot, e.clone()));
            } else if let Ok(v) = units.eval(e, slot_quantity(*slot))
                && let MateKind::Mate(m) = &mut f.kind
                && let Some(o) = &mut m.offset
            {
                match slot {
                    OffsetSlot::X => o.translation[0] = v,
                    OffsetSlot::Y => o.translation[1] = v,
                    OffsetSlot::Z => o.translation[2] = v,
                    OffsetSlot::Angle => o.angle = v.to_radians(),
                }
            }
        }
        (
            ParamTarget::InstanceInput {
                instance,
                input,
                kind,
            },
            value,
        ) => {
            let Some(i) = asm.instance_mut(*instance) else {
                return;
            };
            i.configuration_exprs.retain(|(x, _)| x != input);
            match value {
                CellValue::Expr(e) if e.contains('#') && *kind != ColumnKind::Text => {
                    i.configuration_exprs.push((*input, e.clone()));
                }
                _ => {
                    if let Some(c) = doc_configuration {
                        set_input(i, c, *input, value, &[], units);
                    }
                }
            }
        }
        _ => {}
    }
}

/// Gives the instance's configuration the cell `value` for its studio's `input`: a row by its
/// name (or its number), a checkbox, a number evaluated with `env`. Returns whether it changed.
fn set_input(
    i: &mut Instance,
    child: &Configuration,
    input: crate::ids::ConfigInputId,
    value: &CellValue,
    env: &[(String, VarValue)],
    units: &Units,
) -> bool {
    let Some(x) = child.input(input) else {
        return false;
    };
    let v = match (&x.kind, value) {
        (InputKind::List { rows, .. }, CellValue::Expr(t)) => {
            let t = t.trim();
            let by_name = rows.iter().find(|r| r.name.trim().eq_ignore_ascii_case(t));
            let by_number = || {
                let n = units.eval_vars(t, Quantity::Count, &env).ok()?;
                rows.get((n.round() as usize).checked_sub(1)?)
            };
            match by_name.or_else(by_number) {
                Some(r) => InputValue::Row(r.id),
                None => return false,
            }
        }
        (InputKind::Checkbox { .. }, CellValue::Bool(b)) => InputValue::Checked(*b),
        (InputKind::Checkbox { .. }, CellValue::Expr(e)) => {
            match cadrs_sketch::units::eval_any(e, 1.0, &env) {
                Ok(v) => InputValue::Checked(v.value.abs() > 1e-9),
                Err(_) => return false,
            }
        }
        (InputKind::Value { kind, .. }, CellValue::Expr(e)) => {
            match units.eval_vars(e, kind.variable_kind().quantity(), &env) {
                Ok(v) if v.is_finite() => InputValue::Number(v),
                _ => return false,
            }
        }
        _ => return false,
    };
    let v = match x.admit(&v, units) {
        Ok(v) => v,
        Err(e) => {
            super::note_breach(format!("an assembly instance's {e}"));
            return false;
        }
    };
    let studio = studio_of(i);
    let mut values = i
        .configuration
        .as_ref()
        .map_or_else(ConfigValues::default, |c| c.values.clone());
    values.set(input, v);
    let values = child.complete(&values);
    if let Some(p) = child.rule_problem(&values) {
        super::note_breach(format!("an assembly instance's {p}"));
        return false;
    }
    if i.configuration.as_ref().is_some_and(|c| c.values == values) {
        return false;
    }
    // (Closed since the parent was set up to drive it: what it has stays.)
    if !child.sets(x) {
        super::note_breach(format!("{} can't be set from outside", x.name));
        return false;
    }
    let preset = i
        .configuration
        .as_ref()
        .and_then(|c| c.preset)
        .map(|p| super::ChosenPreset {
            id: p.id,
            modified: child
                .preset(p.id)
                .is_none_or(|p| child.complete(&p.values) != values),
        });
    i.configuration = Some(super::InstanceConfiguration::chosen(
        studio,
        super::Choice { values, preset },
    ));
    true
}

/// Writes the text columns' cells for `values` into the instances (an instance's List input,
/// by its row's name) and the assembly's properties: the configuration shown, or a copy's.
pub(super) fn apply_text(
    cfg: &Configuration,
    values: &ConfigValues,
    child_of: &dyn Fn(ElementId) -> Option<Configuration>,
    asm: &mut Assembly,
    units: &Units,
) -> bool {
    let mut changed = false;
    for input in &cfg.inputs {
        let row = input.row_of(values.get(input.id));
        for p in &input.params {
            let Some(cell) = p.values.get(row) else {
                continue;
            };
            if let (ParamTarget::AssemblyProperty { key }, CellValue::Expr(t)) = (&p.target, cell) {
                changed |= asm.properties.set_text(*key, t);
                continue;
            }
            let ParamTarget::InstanceInput {
                instance,
                input: of,
                kind: ColumnKind::Text,
            } = &p.target
            else {
                continue;
            };
            let Some(k) = asm.instances.iter().position(|i| i.id == *instance) else {
                continue;
            };
            let i = &asm.instances[k];
            let Some(child) = child_of(studio_of(i)) else {
                continue;
            };
            let mut i = i.clone();
            if set_input(&mut i, &child, *of, cell, &[], units) {
                asm.instances[k] = i;
                changed = true;
            }
        }
    }
    changed
}

/// Evaluates what a studio's instances and mates read of its variables (`base`: its
/// configuration's and the Variable Studios'): the mates' offsets and suppression and the
/// instances' suppression ([`crate::assembly::vars::refresh`]), then each instance's inputs
/// typed as expressions, which name the configured copy the instance shows. Returns whether
/// anything changed.
pub fn refresh(
    base: &[(String, VarValue)],
    child_of: &dyn Fn(ElementId) -> Option<Configuration>,
    asm: &mut Assembly,
    units: &Units,
) -> bool {
    let mut changed = crate::assembly::vars::refresh(base, asm, units);
    if asm
        .instances
        .iter()
        .all(|i| i.configuration_exprs.is_empty())
    {
        return changed;
    }
    let env = crate::assembly::vars::defined(base, asm, units);
    for k in 0..asm.instances.len() {
        let i = &asm.instances[k];
        if i.configuration_exprs.is_empty() {
            continue;
        }
        let Some(child) = child_of(studio_of(i)) else {
            continue;
        };
        let mut i = i.clone();
        let mut any = false;
        for (input, e) in i.configuration_exprs.clone() {
            any |= set_input(&mut i, &child, input, &CellValue::Expr(e), &env, units);
        }
        if any {
            asm.instances[k] = i;
            changed = true;
        }
    }
    changed
}

/// Every expression of a studio's instances and mates (the assembly Variables', the offsets',
/// the suppression variables', the instances' inputs'), rewritten by `f`.
pub(super) fn rewrite_expressions(asm: &mut Assembly, f: &dyn Fn(&str) -> String) {
    if asm.mates.iter().any(|m| {
        m.suppress_by.is_some() || !m.exprs.is_empty() || matches!(m.kind, MateKind::Variable(_))
    }) {
        for m in asm.mates.iter_mut() {
            if let Some(r) = &mut m.suppress_by {
                r.expr = f(&r.expr);
            }
            for (_, e) in &mut m.exprs {
                *e = f(e);
            }
            if let MateKind::Variable(v) = &mut m.kind {
                v.expr = f(&v.expr);
            }
        }
    }
    for k in 0..asm.instances.len() {
        let i = &asm.instances[k];
        if i.suppress_by.is_none() && i.configuration_exprs.is_empty() {
            continue;
        }
        let mut i = i.clone();
        if let Some(r) = &mut i.suppress_by {
            r.expr = f(&r.expr);
        }
        for (_, e) in &mut i.configuration_exprs {
            *e = f(e);
        }
        asm.instances[k] = i;
    }
}

/// Writes the value of every expression of the instances and mates that names `name` in its
/// place (`name` is going away): offsets and inputs keep their values, suppression by it is
/// removed (the instance or mate stays as it is).
pub(super) fn bake_name(asm: &mut Assembly, name: &str) {
    let names = |e: &str| {
        cadrs_sketch::units::variable_names(e)
            .iter()
            .any(|n| n == name)
    };
    if asm.mates.iter().any(|m| {
        m.suppress_by.as_ref().is_some_and(|r| names(&r.expr))
            || m.exprs.iter().any(|(_, e)| names(e))
            || matches!(&m.kind, MateKind::Variable(v) if names(&v.expr))
    }) {
        for m in asm.mates.iter_mut() {
            if m.suppress_by.as_ref().is_some_and(|r| names(&r.expr)) {
                m.suppress_by = None;
            }
            m.exprs.retain(|(_, e)| !names(e));
            if let MateKind::Variable(v) = &mut m.kind
                && names(&v.expr)
            {
                v.expr = v.kind.literal(v.value);
            }
        }
    }
    for k in 0..asm.instances.len() {
        let i = &asm.instances[k];
        if !(i.suppress_by.as_ref().is_some_and(|r| names(&r.expr))
            || i.configuration_exprs.iter().any(|(_, e)| names(e)))
        {
            continue;
        }
        let mut i = i.clone();
        if i.suppress_by.as_ref().is_some_and(|r| names(&r.expr)) {
            i.suppress_by = None;
        }
        i.configuration_exprs.retain(|(_, e)| !names(e));
        asm.instances[k] = i;
    }
}

/// The names a studio's instances and mates read in their expressions.
pub fn names_used(asm: &Assembly) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |e: &str| {
        for n in cadrs_sketch::units::variable_names(e) {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    };
    for m in asm.mates.iter() {
        if let Some(r) = &m.suppress_by {
            add(&r.expr);
        }
        for (_, e) in &m.exprs {
            add(e);
        }
        if let MateKind::Variable(v) = &m.kind {
            add(&v.expr);
        }
    }
    for i in asm.instances.iter() {
        if let Some(r) = &i.suppress_by {
            add(&r.expr);
        }
        for (_, e) in &i.configuration_exprs {
            add(e);
        }
    }
    out
}
