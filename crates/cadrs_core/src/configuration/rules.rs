//! **Rules** of a configuration (#850): an ordered list, each "if a condition holds, an input
//! is restricted", checked with the inputs' own limits wherever a configuration is set (the
//! configuration shown, an instance's, an assembly's column). Written and read as text in the
//! Configuration panel and MCP: `if Material = Aluminium then Thickness: 3 mm; 5 mm`,
//! `if Length > 300 mm then Width: 50 mm .. 100 mm`, `Size: M3; M4` (always).

use serde::{Deserialize, Serialize};

use super::{ConfigInput, ConfigValues, Configuration, InputKind, Resolved, ValueLimits};
use crate::ids::{ConfigInputId, ConfigRowId};

/// One rule: when `when` holds (always, when `None`), `then` restricts an input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigRule {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Condition>,
    pub then: Effect,
}

fn yes() -> bool {
    true
}

fn is_yes(b: &bool) -> bool {
    *b
}

/// An input compared with a value: a List's row by name (= and ≠), a Checkbox's on or off, a
/// Value's number.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Condition {
    pub input: ConfigInputId,
    pub op: CompareOp,
    /// As typed: a row's name, "on"/"off", or a value with its unit.
    pub value: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CompareOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

impl CompareOp {
    /// Longest first, so `<=` is not read as `<`.
    const ALL: [(&'static str, CompareOp); 7] = [
        ("<=", CompareOp::Le),
        (">=", CompareOp::Ge),
        ("!=", CompareOp::Ne),
        ("<", CompareOp::Lt),
        (">", CompareOp::Gt),
        ("=", CompareOp::Eq),
        ("≠", CompareOp::Ne),
    ];

    fn text(self) -> &'static str {
        match self {
            CompareOp::Eq => "=",
            CompareOp::Ne => "!=",
            CompareOp::Lt => "<",
            CompareOp::Le => "<=",
            CompareOp::Gt => ">",
            CompareOp::Ge => ">=",
        }
    }

    fn holds(self, a: f64, b: f64) -> bool {
        let same = (a - b).abs() <= 1e-9 * a.abs().max(1.0);
        match self {
            CompareOp::Eq => same,
            CompareOp::Ne => !same,
            CompareOp::Lt => a < b && !same,
            CompareOp::Le => a < b || same,
            CompareOp::Gt => a > b && !same,
            CompareOp::Ge => a > b || same,
        }
    }
}

/// What a rule does while its condition holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Effect {
    /// A Value input kept within a range and/or to allowed values.
    Limit {
        input: ConfigInputId,
        limits: ValueLimits,
    },
    /// A List input kept to these rows.
    Rows {
        input: ConfigInputId,
        rows: Vec<ConfigRowId>,
    },
}

impl Effect {
    pub fn input(&self) -> ConfigInputId {
        match self {
            Effect::Limit { input, .. } | Effect::Rows { input, .. } => *input,
        }
    }
}

impl Configuration {
    /// Why `values` (completed) break a rule: "Thin aluminium: Thickness: 4 mm is not one of
    /// the allowed values (3 mm, 5 mm)".
    pub fn rule_problem(&self, values: &ConfigValues) -> Option<String> {
        let values = self.complete(values);
        let shown = |r: &ConfigRule| {
            if r.name.is_empty() {
                self.rule_text(r)
            } else {
                r.name.clone()
            }
        };
        for r in self.rules.iter().filter(|r| r.enabled) {
            if !r.when.as_ref().is_none_or(|c| self.holds(c, &values)) {
                continue;
            }
            let Some(input) = self.input(r.then.input()) else {
                continue;
            };
            let at = input.resolve_value(values.get(input.id));
            let why = match (&r.then, &input.kind, at) {
                (
                    Effect::Limit { limits, .. },
                    InputKind::Value { kind, .. },
                    Resolved::Number(x),
                ) => limits.check(x, &|v| kind.plain(v)).err(),
                (
                    Effect::Rows { rows, .. },
                    InputKind::List { rows: all, .. },
                    Resolved::Row(i),
                ) => {
                    let row = &all[i];
                    (!rows.contains(&row.id)).then(|| {
                        let names: Vec<&str> = all
                            .iter()
                            .filter(|x| rows.contains(&x.id))
                            .map(|x| x.name.as_str())
                            .collect();
                        format!("{} is not allowed ({})", row.name, names.join(", "))
                    })
                }
                _ => None,
            };
            if let Some(why) = why {
                return Some(format!("{}: {}: {why}", shown(r), input.name));
            }
        }
        None
    }

    fn holds(&self, c: &Condition, values: &ConfigValues) -> bool {
        let Some(input) = self.input(c.input) else {
            return false;
        };
        match (&input.kind, input.resolve_value(values.get(input.id))) {
            (InputKind::List { rows, .. }, Resolved::Row(i)) => {
                let same = rows[i].name.trim().eq_ignore_ascii_case(c.value.trim());
                match c.op {
                    CompareOp::Eq => same,
                    CompareOp::Ne => !same,
                    _ => false,
                }
            }
            (InputKind::Checkbox { .. }, Resolved::Checked(on)) => {
                let want = matches!(
                    c.value.trim().to_ascii_lowercase().as_str(),
                    "on" | "true" | "yes" | "1" | "checked"
                );
                match c.op {
                    CompareOp::Eq => on == want,
                    CompareOp::Ne => on != want,
                    _ => false,
                }
            }
            (InputKind::Value { kind, .. }, Resolved::Number(x)) => {
                cadrs_sketch::units::eval(&c.value, kind.quantity()).is_ok_and(|b| c.op.holds(x, b))
            }
            _ => false,
        }
    }

    /// Why a rule can't be kept: an input it names is gone, or of the wrong kind.
    pub fn rule_definition_problem(&self, r: &ConfigRule) -> Option<String> {
        let gone = || Some("an input a rule names was removed".to_string());
        if let Some(c) = &r.when {
            let Some(i) = self.input(c.input) else {
                return gone();
            };
            if matches!(i.kind, InputKind::List { .. } | InputKind::Checkbox { .. })
                && !matches!(c.op, CompareOp::Eq | CompareOp::Ne)
            {
                return Some(format!(
                    "{}: compare a list or a checkbox with = or !=",
                    i.name
                ));
            }
        }
        let Some(i) = self.input(r.then.input()) else {
            return gone();
        };
        match (&r.then, &i.kind) {
            (Effect::Limit { limits, .. }, InputKind::Value { kind, .. }) => limits
                .problem(&|v| kind.plain(v))
                .map(|p| format!("{}: {p}", i.name)),
            (Effect::Rows { rows, .. }, InputKind::List { .. }) if rows.is_empty() => {
                Some(format!("{}: a rule needs a row to allow", i.name))
            }
            (Effect::Rows { .. }, InputKind::List { .. }) => None,
            _ => Some(format!("{}: a rule limits a Value or a List", i.name)),
        }
    }

    /// The rule as the panel shows it, the form [`Configuration::parse_rule`] reads.
    pub fn rule_text(&self, r: &ConfigRule) -> String {
        let name = |id: ConfigInputId| self.input(id).map_or("?".into(), |i| i.name.clone());
        let then = match &r.then {
            Effect::Limit { input, limits } => {
                let kind = match self.input(*input).map(|i| &i.kind) {
                    Some(InputKind::Value { kind, .. }) => *kind,
                    _ => Default::default(),
                };
                let mut parts = Vec::new();
                if limits.min.is_some() || limits.max.is_some() {
                    let end = |v: Option<f64>| v.map(|x| kind.plain(x)).unwrap_or_default();
                    parts.push(
                        format!("{} .. {}", end(limits.min), end(limits.max))
                            .trim()
                            .to_string(),
                    );
                }
                if !limits.allowed.is_empty() {
                    let list: Vec<String> = limits.allowed.iter().map(|x| kind.plain(*x)).collect();
                    parts.push(list.join("; "));
                }
                format!("{}: {}", name(*input), parts.join(" & "))
            }
            Effect::Rows { input, rows } => {
                let names: Vec<String> = match self.input(*input).map(|i| &i.kind) {
                    Some(InputKind::List { rows: all, .. }) => all
                        .iter()
                        .filter(|x| rows.contains(&x.id))
                        .map(|x| x.name.clone())
                        .collect(),
                    _ => Vec::new(),
                };
                format!("{}: {}", name(*input), names.join("; "))
            }
        };
        match &r.when {
            Some(c) => format!(
                "if {} {} {} then {then}",
                name(c.input),
                c.op.text(),
                c.value.trim()
            ),
            None => then,
        }
    }

    /// Reads a rule typed as [`Configuration::rule_text`] writes it: `[if <input> <op> <value>
    /// then] <input>: <values>`, the values a range `min .. max` (either end may be left out),
    /// a list split at `;`, or both joined by `&`; a List's are row names.
    pub fn parse_rule(
        &self,
        text: &str,
        units: &cadrs_sketch::units::Units,
    ) -> Result<(Option<Condition>, Effect), String> {
        let text = text.trim();
        let lower = text.to_ascii_lowercase();
        let (when, then) = if lower.starts_with("if ") {
            let at = lower
                .find(" then ")
                .ok_or("a rule reads \"if <input> = <value> then <input>: <values>\"")?;
            (Some(&text[3..at]), &text[at + 6..])
        } else {
            (None, text)
        };
        let input_named = |n: &str| -> Result<&ConfigInput, String> {
            self.inputs
                .iter()
                .find(|i| {
                    i.name
                        .eq_ignore_ascii_case(n.trim().trim_start_matches('#'))
                })
                .ok_or_else(|| format!("no input named {}", n.trim()))
        };
        let when = match when {
            None => None,
            Some(w) => {
                let (at, op) = CompareOp::ALL
                    .iter()
                    .filter_map(|(s, op)| w.find(s).map(|k| (k, s, *op)))
                    .min_by_key(|(k, s, _)| (*k, std::cmp::Reverse(s.len())))
                    .map(|(k, s, op)| ((k, s.len()), op))
                    .ok_or("a condition compares an input: = != < <= > >=")?;
                let input = input_named(&w[..at.0])?;
                let value = w[at.0 + at.1..].trim().to_string();
                if value.is_empty() {
                    return Err(format!("{}: compared with nothing", input.name));
                }
                match &input.kind {
                    InputKind::List { rows, .. } => {
                        if !rows
                            .iter()
                            .any(|r| r.name.trim().eq_ignore_ascii_case(&value))
                        {
                            return Err(format!("{}: no row {value}", input.name));
                        }
                    }
                    InputKind::Value { kind, .. } => {
                        units
                            .eval(&value, kind.quantity())
                            .map_err(|e| format!("{value}: {e}"))?;
                    }
                    InputKind::Checkbox { .. } => {}
                }
                // A bare number takes the workspace's unit, kept in mm.
                let value = match &input.kind {
                    InputKind::Value { kind, .. } => {
                        kind.plain(units.eval(&value, kind.quantity()).unwrap_or_default())
                    }
                    _ => value,
                };
                Some(Condition {
                    input: input.id,
                    op,
                    value,
                })
            }
        };
        let (name, values) = then
            .split_once(':')
            .ok_or("the effect reads \"<input>: <values>\"")?;
        let input = input_named(name)?;
        let then = match &input.kind {
            InputKind::Value { kind, .. } => {
                let eval = |t: &str| -> Result<Option<f64>, String> {
                    let t = t.trim();
                    if t.is_empty() {
                        return Ok(None);
                    }
                    units
                        .eval(t, kind.quantity())
                        .map(Some)
                        .map_err(|e| format!("{t}: {e}"))
                };
                let mut limits = ValueLimits::default();
                for part in values.split('&') {
                    if let Some((lo, hi)) = part.split_once("..") {
                        limits.min = eval(lo)?;
                        limits.max = eval(hi)?;
                    } else {
                        for v in part.split(';') {
                            if let Some(x) = eval(v)? {
                                limits.allowed.push(x);
                            }
                        }
                    }
                }
                if limits.is_none() {
                    return Err(format!("{}: no values to keep it to", input.name));
                }
                Effect::Limit {
                    input: input.id,
                    limits,
                }
            }
            InputKind::List { rows, .. } => {
                let mut keep = Vec::new();
                for n in values.split(';').map(str::trim).filter(|n| !n.is_empty()) {
                    let r = rows
                        .iter()
                        .find(|r| r.name.trim().eq_ignore_ascii_case(n))
                        .ok_or_else(|| format!("{}: no row {n}", input.name))?;
                    keep.push(r.id);
                }
                Effect::Rows {
                    input: input.id,
                    rows: keep,
                }
            }
            InputKind::Checkbox { .. } => {
                return Err(format!("{}: a rule limits a Value or a List", input.name));
            }
        };
        let rule = ConfigRule {
            name: String::new(),
            enabled: true,
            when: when.clone(),
            then: then.clone(),
        };
        if let Some(p) = self.rule_definition_problem(&rule) {
            return Err(p);
        }
        Ok((when, then))
    }
}
