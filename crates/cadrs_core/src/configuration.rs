//! **Configurations**: one Part Studio that builds as several variants, picked in the Part
//! Studio, per assembly instance, per drawing view and per Render Studio. Two views edit the
//! one model: the Configuration panel's table (as Onshape's) and the node view's Configuration
//! node, whose wires are the expressions below. (The model, the panel and the copies come from
//! Zach Strout's configurations, RTnhN's fork; the engine, inputs as variables wired by
//! expressions, from the node view's.)
//!
//! - **Inputs** ([`ConfigInput`]), in order: a **List** (a table of named rows, each a
//!   configuration: M3, M4, M5, …), a **Checkbox** (`#name` is 1 or 0) and a **Value** (`#name`
//!   a length, an angle or a number, typed per configuration: an instance's own length).
//! - **Columns** ([`ConfiguredParam`]): a List's or Checkbox's table has a column per configured
//!   parameter, with a value for each row (a Checkbox's two: unchecked, checked). **Each column
//!   is a variable, `#name`**: the parameter it was configured for (a feature field, a sketch
//!   dimension, a Variable's value, whether a feature is suppressed) reads `#name`, and any other
//!   field may too (the node view wires them). A part property's column is text, written into
//!   the part's settings instead.
//! - **The features never change with the configuration.** The active configuration's values
//!   are variables ahead of the whole list ([`input_variables`], through
//!   [`crate::document::Element::variable_base`]), so switching configurations changes those
//!   alone and the rebuild cache keeps its entries for each. A rebuild sees them as Variable
//!   features ([`input_features`]) with ids derived from their inputs'.
//! - **Editing a configured field edits the configuration shown**: after every command, a
//!   configured parameter whose expression was changed (a new depth typed into the Extrude
//!   dialog) has the new value put into the active row's cell and reads `#name` again
//!   ([`after_command`]), as in Onshape. Unconfiguring it leaves it the value it shows.
//! - **Copies.** An assembly instance, a drawing view or a Render Studio's model in a
//!   configuration other than the studio's names a **configured copy** ([`ConfiguredStudio`] in
//!   [`Document::configured`], found by [`Document::element`] like standard content): the studio
//!   in those values, under an id derived from the studio and the values ([`copy_id`]), so two
//!   instances in the same configuration share it. Copies are regenerated when their studio's
//!   model changes (not when it shows another configuration or its nodes move) and dropped when
//!   nothing names them ([`refresh_copies`]). The features keep their ids, so mates survive a
//!   change of configuration.
//! - **Part properties** can be configured ([`ParamTarget::Property`]): Name, Part number,
//!   Description, …, Material and Appearance (not Mass), text cells written into the part's
//!   [`PartProps`] for the configuration shown ([`apply_properties`]) and read back
//!   ([`after_command`]).
//! - **Limits and rules** (#850): a Value input's range and allowed values ([`ValueLimits`]) and
//!   the configuration's [`rules`] are checked wherever values are set: the configuration
//!   shown, an instance's, an assembly's column, a field typed over ([`follow_value_edits`]).
//! - **Documents from the fork** (their columns without names, the values written into the
//!   features) are read as they are and converted on load ([`migrate`]): each column named
//!   after its parameter, the parameter reading `#name`.

pub mod assembly_targets;
pub mod interface;

pub use interface::{
    Access, Choice, ChosenPreset, ConfigChange, ConfigureInstances, EditOwnPreset, ExposeParameter,
    Offer, OwnPreset, OwnPresetEdit, Preset, ShowPreset, exposable, exposed_name, own_presets,
};
pub mod rules;

pub use rules::{CompareOp, Condition, ConfigRule, Effect};

use std::collections::{BTreeMap, BTreeSet};

use cadrs_sketch::units::{Quantity, Units, VarValue};
use cadrs_vars::{VariableFeature, VariableKind};
use serde::{Deserialize, Serialize};

use crate::assembly::InstanceId;
use crate::command::{Command, CommandError, Scope};
use crate::document::{Document, Element, ElementKind, Feature, FeatureKind, PartProps};
use crate::ids::{ConfigInputId, ConfigRowId, ElementId, FeatureId, PartId, PresetId};
use crate::properties::{PropertyKey, PropertySettings};

// ---------------------------------------------------------------------------------------------
// The model

/// A Part Studio's configuration: its inputs and the values it shows now.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Configuration {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<ConfigInput>,
    /// The configuration the Part Studio shows.
    #[serde(default, skip_serializing_if = "ConfigValues::is_empty")]
    pub active: ConfigValues,
    /// Parts' names and properties set for one configuration (a configured instance's
    /// Properties, a BOM row's cells): its copies take them ([`generate`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub part_properties: Vec<ConfiguredPartProps>,
    /// Named combinations of the inputs' values ([`interface`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<Preset>,
    /// The preset a new use of the studio starts from (`None`: the inputs' defaults).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_preset: Option<PresetId>,
    /// What those who use the studio choose from.
    #[serde(default, skip_serializing_if = "Offer::is_default")]
    pub offer: Offer,
    /// Those who use it save no presets of their own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_own_presets: bool,
    /// The preset the studio's own tab was last set to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_preset: Option<PresetId>,
    /// Conditions on the inputs, in order ([`rules`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<ConfigRule>,
    /// The materials a Material column names that aren't the bundled library's (a document
    /// library's), kept so a configured copy finds them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub materials: Vec<crate::material::Material>,
}

/// A part's own name and properties in one configuration (Part number, Description, …; its
/// material and appearance follow a Material or Appearance column, else are the studio's).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfiguredPartProps {
    /// The configuration ([`Configuration::complete`]).
    pub values: ConfigValues,
    pub part: PartId,
    /// Its name in this configuration (else the studio's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(
        default,
        skip_serializing_if = "crate::properties::Properties::is_empty"
    )]
    pub properties: crate::properties::Properties,
}

impl Configuration {
    pub fn is_empty(&self) -> bool {
        self.inputs.is_empty()
    }

    pub fn input(&self, id: ConfigInputId) -> Option<&ConfigInput> {
        self.inputs.iter().find(|i| i.id == id)
    }

    pub fn input_mut(&mut self, id: ConfigInputId) -> Option<&mut ConfigInput> {
        self.inputs.iter_mut().find(|i| i.id == id)
    }

    /// The name and properties set for `part` in the configuration `values`.
    pub fn part_props(&self, values: &ConfigValues, part: PartId) -> Option<&ConfiguredPartProps> {
        let values = self.complete(values);
        self.part_properties
            .iter()
            .find(|p| p.part == part && p.values == values)
    }

    /// [`Configuration::part_props`] for writing, made from `now` (the part's name and
    /// properties in that configuration) if missing.
    pub fn part_props_mut(
        &mut self,
        values: &ConfigValues,
        part: PartId,
        now: (Option<String>, crate::properties::Properties),
    ) -> &mut ConfiguredPartProps {
        let values = self.complete(values);
        let i = match self
            .part_properties
            .iter()
            .position(|p| p.part == part && p.values == values)
        {
            Some(i) => i,
            None => {
                self.part_properties.push(ConfiguredPartProps {
                    values,
                    part,
                    name: now.0,
                    properties: now.1,
                });
                self.part_properties.len() - 1
            }
        };
        &mut self.part_properties[i]
    }

    /// The input named `name` (a Checkbox's or Value's `#name`, a List's title).
    pub fn input_named(&self, name: &str) -> Option<&ConfigInput> {
        self.inputs.iter().find(|i| i.name == name)
    }

    /// The column whose variable is `#name`, with its input.
    pub fn column_named(&self, name: &str) -> Option<(&ConfigInput, &ConfiguredParam)> {
        self.inputs.iter().find_map(|i| {
            i.params
                .iter()
                .find(|p| !p.name.is_empty() && p.name == name)
                .map(|p| (i, p))
        })
    }

    /// Every `#name` the configuration defines: its Checkboxes' and Values', its columns'.
    pub fn names(&self) -> Vec<String> {
        let mut out = Vec::new();
        for i in &self.inputs {
            if i.defines_variable() {
                out.push(i.name.clone());
            }
            out.extend(
                i.params
                    .iter()
                    .filter(|p| p.binds())
                    .map(|p| p.name.clone()),
            );
        }
        out
    }

    /// Every input's value in `values`, or its default where `values` has none (or one that no
    /// longer fits: a deleted row).
    pub fn resolve(&self, values: &ConfigValues) -> Vec<Resolved> {
        self.inputs
            .iter()
            .map(|input| input.resolve_value(values.get(input.id)))
            .collect()
    }

    /// The default values: each List's default row, each Checkbox's state, each Value's.
    pub fn defaults(&self) -> ConfigValues {
        let mut out = ConfigValues::default();
        for i in &self.inputs {
            out.set(i.id, i.default_value());
        }
        out
    }

    /// `values` with every input given (defaults filling in) and nothing else: what an
    /// instance or the active configuration keeps.
    pub fn complete(&self, values: &ConfigValues) -> ConfigValues {
        let mut out = ConfigValues::default();
        for (input, r) in self.inputs.iter().zip(self.resolve(values)) {
            let v = match (r, &input.kind) {
                (Resolved::Row(i), InputKind::List { rows, .. }) => InputValue::Row(rows[i].id),
                (Resolved::Checked(c), _) => InputValue::Checked(c),
                (Resolved::Number(x), _) => InputValue::Number(x),
                _ => continue,
            };
            out.set(input.id, v);
        }
        out
    }

    /// How the values read, for lists and labels: "M5, Chamfered, No thread, length 20".
    pub fn describe(&self, values: &ConfigValues) -> String {
        let parts: Vec<String> = self
            .inputs
            .iter()
            .zip(self.resolve(values))
            .filter_map(|(input, r)| interface::describe_one(input, r))
            .collect();
        parts.join(", ")
    }

    /// Why the configuration can't be used as it is (the first problem found): a bad or
    /// repeated name, a List without rows, a column whose values don't match its input's rows.
    pub fn problem(&self) -> Option<String> {
        self.problem_in(&Units::default())
    }

    /// [`Configuration::problem`] with values named in `units`.
    pub fn problem_in(&self, units: &Units) -> Option<String> {
        for (k, input) in self.inputs.iter().enumerate() {
            if input.name.is_empty() {
                return Some("An input needs a name".into());
            }
            if !cadrs_sketch::units::is_variable_name(&input.name) {
                return Some(format!(
                    "{}: a name is letters, digits and _ (starting with a letter)",
                    input.name
                ));
            }
            if self.inputs[..k].iter().any(|i| i.name == input.name) {
                return Some(format!("Two inputs are named {}", input.name));
            }
            match &input.kind {
                InputKind::List { rows, default } => {
                    if rows.is_empty() {
                        return Some(format!("{}: a list needs a configuration", input.name));
                    }
                    if *default >= rows.len() {
                        return Some(format!("{}: the default is not a row", input.name));
                    }
                    for (j, r) in rows.iter().enumerate() {
                        if r.name.trim().is_empty() {
                            return Some(format!("{}: a configuration needs a name", input.name));
                        }
                        if rows[..j].iter().any(|x| x.name == r.name) {
                            return Some(format!(
                                "{}: two configurations are named {}",
                                input.name, r.name
                            ));
                        }
                    }
                }
                InputKind::Checkbox { .. } => {}
                InputKind::Value {
                    default, limits, ..
                } => {
                    if !input.params.is_empty() {
                        return Some(format!("{}: a value has no table", input.name));
                    }
                    let show = |x: f64| input.show(x, Some(units));
                    if let Some(p) = limits.problem(&show) {
                        return Some(format!("{}: {p}", input.name));
                    }
                    if let Err(e) = limits.check(*default, &show) {
                        return Some(format!("{}: the default {e}", input.name));
                    }
                }
            }
            let n = input.row_count();
            for p in &input.params {
                if p.values.len() != n {
                    return Some(format!(
                        "{}: a configured parameter has {} values for {n} configurations",
                        input.name,
                        p.values.len()
                    ));
                }
                let boolean = p.kind_hint() == Some(ColumnKind::Boolean);
                if p.values.iter().any(|v| v.as_bool().is_some() != boolean) {
                    return Some(format!(
                        "{}: a configured parameter has a value of the wrong kind",
                        input.name
                    ));
                }
                if p.binds() && !cadrs_sketch::units::is_variable_name(&p.name) {
                    return Some(format!(
                        "#{}: a name is letters, digits and _ (starting with a letter)",
                        p.name
                    ));
                }
            }
        }
        let names = self.names();
        if let Some(n) = names
            .iter()
            .enumerate()
            .find(|(k, n)| names[..*k].contains(n))
            .map(|(_, n)| n)
        {
            return Some(format!("#{n} is defined twice"));
        }
        let targets: Vec<&ParamTarget> = self
            .inputs
            .iter()
            .flat_map(|i| i.params.iter().map(|p| &p.target))
            .filter(|t| !matches!(t, ParamTarget::Free { .. }))
            .collect();
        if targets
            .iter()
            .enumerate()
            .any(|(k, t)| targets[..k].contains(t))
        {
            return Some("A parameter is configured twice".into());
        }
        if let Some(p) = self
            .rules
            .iter()
            .find_map(|r| self.rule_definition_problem(r))
        {
            return Some(p);
        }
        self.presets_problem(units)
    }

    /// The parameter `target` and the input that configures it.
    pub fn param(&self, target: &ParamTarget) -> Option<(&ConfigInput, &ConfiguredParam)> {
        self.inputs.iter().find_map(|i| {
            i.params
                .iter()
                .find(|p| p.target == *target)
                .map(|p| (i, p))
        })
    }

    /// Whether the feature has a configured parameter.
    pub fn configures(&self, feature: FeatureId) -> bool {
        self.inputs
            .iter()
            .any(|i| i.params.iter().any(|p| p.target.feature() == Some(feature)))
    }

    /// The input and row whose cell gives `part`'s property `key` in the configuration
    /// `values`, when the property is configured.
    pub fn property_cell(
        &self,
        values: &ConfigValues,
        part: PartId,
        key: PropertyKey,
    ) -> Option<(ConfigInputId, usize)> {
        let (input, _) = self.param(&ParamTarget::Property { part, key })?;
        Some((input.id, input.row_of(values.get(input.id))))
    }

    /// [`Configuration::property_cell`] of the studio's own property as an assembly.
    pub fn assembly_property_cell(
        &self,
        values: &ConfigValues,
        key: PropertyKey,
    ) -> Option<(ConfigInputId, usize)> {
        let (input, _) = self.param(&ParamTarget::AssemblyProperty { key })?;
        Some((input.id, input.row_of(values.get(input.id))))
    }

    /// Why `name` can't name a new input or column (or `own`, renamed), if it can't: `taken`
    /// are the other names in scope (the studio's Variables, its Variable Studios').
    pub fn name_problem(&self, name: &str, own: Option<&str>, taken: &[String]) -> Option<String> {
        if name.is_empty() {
            return Some("Enter a name".into());
        }
        if !cadrs_sketch::units::is_variable_name(name) {
            return Some("A name is letters, digits and _ (starting with a letter)".into());
        }
        if Some(name) != own
            && (self.names().iter().any(|n| n == name)
                || self.inputs.iter().any(|i| i.name == name))
        {
            return Some(format!("#{name} is already in the configuration"));
        }
        if taken.iter().any(|t| t == name) {
            return Some(format!("#{name} is already a variable"));
        }
        None
    }

    /// A name for a new column or input from `label` ("Extrude 1 · Depth" → `Extrude_1_Depth`),
    /// made unique among the configuration's names and `taken`.
    pub fn fresh_name(&self, label: &str, taken: &[String]) -> String {
        let mut base: String = label
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect();
        while base.contains("__") {
            base = base.replace("__", "_");
        }
        let base = base.trim_matches('_').to_string();
        let base = match base.chars().next() {
            Some(c) if c.is_alphabetic() => base,
            Some(_) => format!("c_{base}"),
            None => "value".into(),
        };
        let used = |n: &str| {
            self.names().iter().any(|x| x == n)
                || self.inputs.iter().any(|i| i.name == n)
                || taken.iter().any(|t| t == n)
        };
        if !used(&base) {
            return base;
        }
        (2..)
            .map(|k| format!("{base}_{k}"))
            .find(|n| !used(n))
            .unwrap_or(base)
    }
}

/// One input of a configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfigInput {
    pub id: ConfigInputId,
    /// Its name: `#name` in expressions (a Checkbox's, a Value's), and its title in the
    /// Configuration panel and node.
    pub name: String,
    pub kind: InputKind,
    /// Its configured parameters: the configuration table's columns (a List's, a Checkbox's).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<ConfiguredParam>,
    /// A Checkbox whose own `#name` was removed: it sets its columns only, as Onshape's do.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_variable: bool,
    /// What it is for, shown to those who set it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// A Number's unit, for show ("cc").
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub unit: String,
    /// Who sees and sets it.
    #[serde(default, skip_serializing_if = "Access::is_public")]
    pub access: Access,
}

impl ConfigInput {
    /// A List input with `rows` (the first the default).
    pub fn list(name: &str, rows: &[&str]) -> Self {
        Self {
            id: ConfigInputId::new(),
            name: name.into(),
            kind: InputKind::List {
                rows: rows
                    .iter()
                    .map(|r| ListRow {
                        id: ConfigRowId::new(),
                        name: (*r).into(),
                    })
                    .collect(),
                default: 0,
            },
            params: Vec::new(),
            no_variable: false,
            description: String::new(),
            unit: String::new(),
            access: Access::Public,
        }
    }

    /// A Checkbox input.
    pub fn checkbox(name: &str, default: bool) -> Self {
        Self {
            id: ConfigInputId::new(),
            name: name.into(),
            kind: InputKind::Checkbox { default },
            params: Vec::new(),
            no_variable: false,
            description: String::new(),
            unit: String::new(),
            access: Access::Public,
        }
    }

    /// A Value input: `#name`, a length, an angle or a number, `default` (mm, degrees).
    pub fn value(name: &str, kind: ValueKind, default: f64) -> Self {
        Self {
            id: ConfigInputId::new(),
            name: name.into(),
            kind: InputKind::Value {
                kind,
                default,
                limits: ValueLimits::default(),
            },
            params: Vec::new(),
            no_variable: false,
            description: String::new(),
            unit: String::new(),
            access: Access::Public,
        }
    }

    /// Whether `#name` is a variable (a Checkbox's 1 or 0 unless removed, a Value's value; a
    /// List's name is its title, its columns the variables).
    pub fn defines_variable(&self) -> bool {
        match self.kind {
            InputKind::List { .. } => false,
            InputKind::Checkbox { .. } => !self.no_variable,
            InputKind::Value { .. } => true,
        }
    }

    /// The id of the Variable feature a rebuild sees for its `#name` ([`input_features`]):
    /// derived from the input's, so it is the same in every configuration and rebuild.
    pub fn feature_id(&self) -> FeatureId {
        FeatureId::from_u128(fnv(b"cadrs configuration input\0", self.id.0.as_bytes()))
    }

    /// How many values each of its configured parameters has: a List's rows, a Checkbox's
    /// two (unchecked, checked), a Value's none.
    pub fn row_count(&self) -> usize {
        match &self.kind {
            InputKind::List { rows, .. } => rows.len(),
            InputKind::Checkbox { .. } => 2,
            InputKind::Value { .. } => 0,
        }
    }

    /// The labels of its rows, as the table heads them.
    pub fn row_names(&self) -> Vec<String> {
        match &self.kind {
            InputKind::List { rows, .. } => rows.iter().map(|r| r.name.clone()).collect(),
            InputKind::Checkbox { .. } => vec!["Unchecked".into(), "Checked".into()],
            InputKind::Value { .. } => Vec::new(),
        }
    }

    pub fn default_value(&self) -> InputValue {
        match &self.kind {
            InputKind::List { rows, default } => InputValue::Row(
                rows.get(*default)
                    .or(rows.first())
                    .map(|r| r.id)
                    .unwrap_or_default(),
            ),
            InputKind::Checkbox { default } => InputValue::Checked(*default),
            InputKind::Value { default, .. } => InputValue::Number(*default),
        }
    }

    /// Whether `value` is one it can take (why not: a deleted row, the wrong kind of value, a
    /// Value outside its limits).
    pub fn check_value(&self, value: &InputValue) -> Result<(), String> {
        self.check_value_in(value, None)
    }

    /// [`ConfigInput::check_value`] with the limits named in `units` (else mm and degrees).
    pub fn check_value_in(&self, value: &InputValue, units: Option<&Units>) -> Result<(), String> {
        self.check_kind(value)?;
        match (&self.kind, value) {
            (InputKind::Value { limits, .. }, InputValue::Number(x)) => limits
                .check(*x, &|v| self.show(v, units))
                .map_err(|e| format!("{}: {e}", self.name)),
            _ => Ok(()),
        }
    }

    /// Whether `value` is of its kind and names a row it has, limits aside.
    fn check_kind(&self, value: &InputValue) -> Result<(), String> {
        match (&self.kind, value) {
            (InputKind::List { rows, .. }, InputValue::Row(r)) => rows
                .iter()
                .any(|x| x.id == *r)
                .then_some(())
                .ok_or_else(|| format!("{}: no such configuration", self.name)),
            (InputKind::Checkbox { .. }, InputValue::Checked(_)) => Ok(()),
            (InputKind::Value { .. }, InputValue::Number(x)) if x.is_finite() => Ok(()),
            _ => Err(format!("{}: the wrong kind of value", self.name)),
        }
    }

    /// Its value as the features see it: `value`, or its default where `value` is missing or
    /// doesn't fit.
    pub fn resolve_value(&self, value: Option<&InputValue>) -> Resolved {
        // A value saved before its limits were set still builds as it was.
        let value = value
            .filter(|v| self.check_kind(v).is_ok())
            .cloned()
            .unwrap_or_else(|| self.default_value());
        match (&self.kind, value) {
            (InputKind::List { rows, default }, InputValue::Row(r)) => Resolved::Row(
                rows.iter()
                    .position(|x| x.id == r)
                    .unwrap_or((*default).min(rows.len().saturating_sub(1))),
            ),
            (InputKind::Checkbox { .. }, InputValue::Checked(c)) => Resolved::Checked(c),
            (InputKind::Value { .. }, InputValue::Number(x)) => Resolved::Number(x),
            (_, _) => Resolved::Checked(false),
        }
    }

    /// The row its value picks: a List's, a Checkbox's 0 (unchecked) or 1 (checked).
    pub fn row_of(&self, value: Option<&InputValue>) -> usize {
        match self.resolve_value(value) {
            Resolved::Row(i) => i,
            Resolved::Checked(c) => usize::from(c),
            Resolved::Number(_) => 0,
        }
    }
}

/// What kind of input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum InputKind {
    /// A table of named configurations.
    List {
        rows: Vec<ListRow>,
        /// The default row's index.
        #[serde(default)]
        default: usize,
    },
    /// On or off: `#name` is 1 or 0.
    Checkbox {
        #[serde(default)]
        default: bool,
    },
    /// A value typed per configuration: `#name`.
    Value {
        kind: ValueKind,
        /// mm, degrees or a number.
        #[serde(default)]
        default: f64,
        #[serde(default, skip_serializing_if = "ValueLimits::is_none")]
        limits: ValueLimits,
    },
}

/// What a Value input may be set to: a range (ends included) and a list of allowed values, in
/// mm, degrees or a number. A value set outside them is refused (the Configuration panel, an
/// instance's configuration, MCP).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ValueLimits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    /// Empty: any value in the range.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub allowed: Vec<f64>,
    /// Whole numbers only (a Number's: a count of cylinders).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub whole: bool,
}

impl ValueLimits {
    pub fn is_none(&self) -> bool {
        self.min.is_none() && self.max.is_none() && self.allowed.is_empty() && !self.whole
    }

    /// Why `x` breaks them ("450 mm is above the maximum, 400 mm"), values named by `show`.
    pub fn check(&self, x: f64, show: &dyn Fn(f64) -> String) -> Result<(), String> {
        if self.whole && !same_number(x.round(), x) {
            return Err(format!("{} is not a whole number", show(x)));
        }
        if let Some(min) = self.min
            && x < min - same_tolerance(min)
        {
            return Err(format!("{} is below the minimum, {}", show(x), show(min)));
        }
        if let Some(max) = self.max
            && x > max + same_tolerance(max)
        {
            return Err(format!("{} is above the maximum, {}", show(x), show(max)));
        }
        if !self.allowed.is_empty() && !self.allowed.iter().any(|a| same_number(*a, x)) {
            let list: Vec<String> = self.allowed.iter().map(|a| show(*a)).collect();
            return Err(format!(
                "{} is not one of the allowed values ({})",
                show(x),
                list.join(", ")
            ));
        }
        Ok(())
    }

    /// Why they can't be used (a minimum above the maximum, an allowed value outside them).
    pub fn problem(&self, show: &dyn Fn(f64) -> String) -> Option<String> {
        let all = self.min.iter().chain(&self.max).chain(&self.allowed);
        if all.clone().any(|x| !x.is_finite()) {
            return Some("a limit is not a number".into());
        }
        if let (Some(min), Some(max)) = (self.min, self.max)
            && min > max
        {
            return Some(format!(
                "the minimum, {}, is above the maximum, {}",
                show(min),
                show(max)
            ));
        }
        let range = ValueLimits {
            allowed: Vec::new(),
            ..self.clone()
        };
        if let Some(e) = self
            .allowed
            .iter()
            .find_map(|a| range.check(*a, show).err())
        {
            return Some(format!("an allowed value: {e}"));
        }
        self.allowed
            .iter()
            .enumerate()
            .find(|(k, a)| self.allowed[..*k].iter().any(|b| same_number(**a, *b)))
            .map(|(_, a)| format!("{} is allowed twice", show(*a)))
    }

    /// `x`, or the nearest value they allow.
    pub fn nearest(&self, x: f64) -> f64 {
        let x = self.min.map_or(x, |lo| x.max(lo));
        let x = self.max.map_or(x, |hi| x.min(hi));
        if let Some(a) = self
            .allowed
            .iter()
            .copied()
            .min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
        {
            return a;
        }
        if !self.whole || same_number(x.round(), x) {
            return x;
        }
        // (Rounded to a whole number still inside the range, when it has one.)
        let inside =
            |n: f64| self.min.is_none_or(|lo| n >= lo) && self.max.is_none_or(|hi| n <= hi);
        [x.round(), x.floor(), x.ceil()]
            .into_iter()
            .find(|n| inside(*n))
            .unwrap_or(x)
    }
}

/// Equal up to rounding: 1 cm and 10 mm, both stored in mm, are one value.
fn same_number(a: f64, b: f64) -> bool {
    (a - b).abs() <= same_tolerance(a)
}

fn same_tolerance(x: f64) -> f64 {
    1e-9 * x.abs().max(1.0)
}

impl InputKind {
    pub fn label(&self) -> &'static str {
        match self {
            InputKind::List { .. } => "List",
            InputKind::Checkbox { .. } => "Checkbox",
            InputKind::Value { kind, .. } => kind.label(),
        }
    }
}

/// What a Value input measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ValueKind {
    /// Millimetres.
    #[default]
    Length,
    /// Degrees.
    Angle,
    /// A plain number (a count, a ratio).
    Number,
}

impl ValueKind {
    pub const ALL: [ValueKind; 3] = [ValueKind::Length, ValueKind::Angle, ValueKind::Number];

    pub fn label(self) -> &'static str {
        match self {
            ValueKind::Length => "Length",
            ValueKind::Angle => "Angle",
            ValueKind::Number => "Number",
        }
    }

    /// The kind of variable expressions see.
    pub fn variable_kind(self) -> VariableKind {
        match self {
            ValueKind::Length => VariableKind::Length,
            ValueKind::Angle => VariableKind::Angle,
            ValueKind::Number => VariableKind::Number,
        }
    }

    pub fn quantity(self) -> Quantity {
        self.variable_kind().quantity()
    }

    /// The kind for a field of quantity `q`.
    pub fn of(q: Quantity) -> Self {
        match q {
            Quantity::Length => ValueKind::Length,
            Quantity::Angle => ValueKind::Angle,
            Quantity::Count => ValueKind::Number,
        }
    }

    /// Whether a field of quantity `q` can read it.
    pub fn fits(self, q: Quantity) -> bool {
        match self {
            ValueKind::Number => q == Quantity::Count,
            k => k.quantity() == q,
        }
    }

    /// `value` as it would be typed ("16 mm", "30 deg", "3").
    pub fn plain(self, value: f64) -> String {
        plain(value, self.quantity())
    }
}

/// One row of a List: a configuration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListRow {
    pub id: ConfigRowId,
    pub name: String,
}

/// An input's value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum InputValue {
    /// A List's row.
    Row(ConfigRowId),
    /// A Checkbox's state.
    Checked(bool),
    /// A Value's value (mm, degrees or a number).
    Number(f64),
}

/// An input's value as the features see it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Resolved {
    /// The index of a List's row.
    Row(usize),
    Checked(bool),
    Number(f64),
}

/// The values of a configuration's inputs, by input (in input-id order, so equal values
/// compare and hash alike).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ConfigValues(pub Vec<(ConfigInputId, InputValue)>);

impl ConfigValues {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, input: ConfigInputId) -> Option<&InputValue> {
        self.0.iter().find(|(i, _)| *i == input).map(|(_, v)| v)
    }

    pub fn set(&mut self, input: ConfigInputId, value: InputValue) {
        match self.0.binary_search_by(|(i, _)| i.cmp(&input)) {
            Ok(k) => self.0[k].1 = value,
            Err(k) => self.0.insert(k, (input, value)),
        }
    }
}

/// A configured parameter: a column of the configuration table, the variable `#name` with a
/// value for each of its input's rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfiguredParam {
    /// What it was configured for (its label, and where an edit is put back into the table); a
    /// property's column sets the property.
    pub target: ParamTarget,
    /// Its value for each of its input's rows.
    pub values: Vec<CellValue>,
    /// The variable it defines: `#name` (empty in documents from before columns were
    /// variables, named on load by [`migrate`]; a property's column has none).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
}

impl ConfiguredParam {
    /// Whether it defines a variable (every column but a property's, once named).
    pub fn binds(&self) -> bool {
        !self.name.is_empty() && !self.target.is_text()
    }

    /// What its values are, where it says without the features: a Free column's kind, a
    /// suppression's Boolean, a property's text.
    pub fn kind_hint(&self) -> Option<ColumnKind> {
        match &self.target {
            ParamTarget::Free { kind } => Some(*kind),
            ParamTarget::Suppressed { .. }
            | ParamTarget::FolderSuppressed { .. }
            | ParamTarget::InstanceSuppressed { .. }
            | ParamTarget::MateSuppressed { .. } => Some(ColumnKind::Boolean),
            ParamTarget::Property { .. } | ParamTarget::AssemblyProperty { .. } => {
                Some(ColumnKind::Text)
            }
            ParamTarget::InstanceInput { kind, .. } => Some(*kind),
            _ => None,
        }
    }

    /// What its values are: [`ConfiguredParam::kind_hint`], else its target's quantity.
    pub fn kind(&self, features: &[Feature]) -> ColumnKind {
        self.kind_hint().unwrap_or_else(|| {
            self.target
                .quantity(features)
                .map_or(ColumnKind::Number, ColumnKind::of)
        })
    }
}

/// What a column's values are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColumnKind {
    Length,
    Angle,
    Number,
    /// 1 or 0 (a feature suppressed or not).
    Boolean,
    /// A part property's text.
    Text,
}

impl ColumnKind {
    pub fn of(q: Quantity) -> Self {
        match q {
            Quantity::Length => ColumnKind::Length,
            Quantity::Angle => ColumnKind::Angle,
            Quantity::Count => ColumnKind::Number,
        }
    }

    /// What expressions see (a Boolean is a number, 1 or 0).
    pub fn quantity(self) -> Quantity {
        match self {
            ColumnKind::Length => Quantity::Length,
            ColumnKind::Angle => Quantity::Angle,
            _ => Quantity::Count,
        }
    }

    pub fn variable_kind(self) -> VariableKind {
        match self {
            ColumnKind::Length => VariableKind::Length,
            ColumnKind::Angle => VariableKind::Angle,
            _ => VariableKind::Number,
        }
    }
}

/// What a configured parameter sets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ParamTarget {
    /// A numeric field of a feature: the `occurrence`th field labelled `label` of
    /// [`crate::variables::slots`] ("Depth", "Radius", the second "Vertex radius").
    Field {
        feature: FeatureId,
        label: String,
        #[serde(default)]
        occurrence: u32,
    },
    /// A dimension of a sketch.
    Dimension {
        feature: FeatureId,
        dimension: cadrs_sketch::DimensionId,
    },
    /// A Variable feature's value.
    Variable { feature: FeatureId },
    /// Whether a feature is suppressed.
    Suppressed { feature: FeatureId },
    /// Whether every feature of a feature-list folder is suppressed (#850): `features` are its
    /// members, kept up to date from the folder ([`folder_members`]).
    FolderSuppressed {
        folder: FeatureId,
        #[serde(default)]
        features: Vec<FeatureId>,
    },
    /// A part's property ([`PropertyKey::is_configurable`]): its text, empty for not set.
    Property { part: PartId, key: PropertyKey },
    /// No parameter: a variable of its own, read wherever an expression names it (a column
    /// added in the node view and wired to fields there).
    Free { kind: ColumnKind },
    /// Whether an instance is suppressed ([`assembly_targets`]).
    InstanceSuppressed { instance: InstanceId },
    /// Whether a mate feature is suppressed.
    MateSuppressed { mate: crate::assembly::mate::MateId },
    /// A field of a mate's offset.
    MateValue {
        mate: crate::assembly::mate::MateId,
        slot: crate::assembly::mate::OffsetSlot,
    },
    /// An input of the configuration of the studio an instance comes from; `kind` is what the
    /// input takes (text for a List: its rows' names).
    InstanceInput {
        instance: InstanceId,
        input: ConfigInputId,
        kind: ColumnKind,
    },
    /// A property of the studio as an assembly (its row in a parent's BOM): its text, empty
    /// for not set. Not its Name, which is the tab's.
    AssemblyProperty { key: PropertyKey },
}

impl ParamTarget {
    /// The feature it is a parameter of.
    pub fn feature(&self) -> Option<FeatureId> {
        match self {
            ParamTarget::Field { feature, .. }
            | ParamTarget::Dimension { feature, .. }
            | ParamTarget::Variable { feature }
            | ParamTarget::Suppressed { feature } => Some(*feature),
            _ => None,
        }
    }

    /// How the configuration table heads its column: "Extrude 1 · Depth", "Sketch 1 · D2",
    /// "Part 1 · Part number".
    pub fn label(
        &self,
        features: &[Feature],
        settings: &PropertySettings,
        part_name: &dyn Fn(PartId) -> String,
    ) -> String {
        if let ParamTarget::Property { part, key } = self {
            return format!("{} · {}", part_name(*part), key.label(settings));
        }
        if let ParamTarget::Free { kind } = self {
            return format!("{kind:?}");
        }
        if let ParamTarget::FolderSuppressed { .. } = self {
            return "Folder · Suppressed".into();
        }
        // (An instance's or a mate's is named with its studio: [`label_in`].)
        if let ParamTarget::AssemblyProperty { key } = self {
            return key.label(settings);
        }
        if self.of_assembly() {
            return match self {
                ParamTarget::MateValue { .. } => "Offset",
                ParamTarget::InstanceInput { .. } => "Configuration",
                _ => "Suppressed",
            }
            .into();
        }
        let f = features.iter().find(|f| Some(f.id) == self.feature());
        let name = f.map_or("(deleted)", |f| f.name.as_str());
        match self {
            ParamTarget::Field {
                label, occurrence, ..
            } => {
                if *occurrence > 0 {
                    format!("{name} · {label} {}", occurrence + 1)
                } else {
                    format!("{name} · {label}")
                }
            }
            ParamTarget::Dimension { dimension, .. } => {
                let n = f
                    .and_then(|f| f.sketch())
                    .and_then(|s| {
                        s.geometry
                            .dimensions
                            .iter()
                            .position(|(id, _)| id == *dimension)
                    })
                    .map_or("Dimension".to_string(), |k| format!("D{}", k + 1));
                format!("{name} · {n}")
            }
            ParamTarget::Variable { .. } => format!("{name} · Value"),
            ParamTarget::Suppressed { .. } => format!("{name} · Suppressed"),
            _ => unreachable!(),
        }
    }

    /// What its values measure (none for suppression, a property or a Free column).
    pub fn quantity(&self, features: &[Feature]) -> Option<Quantity> {
        if self.of_assembly() {
            return assembly_targets::quantity(self);
        }
        let f = features.iter().find(|f| Some(f.id) == self.feature())?;
        match self {
            ParamTarget::Field {
                label, occurrence, ..
            } => {
                let mut k = f.kind.clone();
                with_slot(&mut k, label, *occurrence, |s| s.quantity)
            }
            ParamTarget::Dimension { dimension, .. } => f
                .sketch()?
                .geometry
                .dimensions
                .get(*dimension)
                .map(|d| d.kind.quantity()),
            ParamTarget::Variable { .. } => match &f.kind {
                FeatureKind::Variable(v) => Some(v.kind.quantity()),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether its cells are text (a property's).
    pub fn is_text(&self) -> bool {
        matches!(
            self,
            ParamTarget::Property { .. }
                | ParamTarget::AssemblyProperty { .. }
                | ParamTarget::InstanceInput {
                    kind: ColumnKind::Text,
                    ..
                }
        )
    }
}

/// A cell of the configuration table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CellValue {
    /// Whether the feature is suppressed (a Boolean column's 1 or 0).
    Bool(bool),
    /// A value or an expression ("12 mm", "#Length - 2 mm"), a property's text.
    Expr(String),
}

impl CellValue {
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            CellValue::Bool(b) => Some(*b),
            CellValue::Expr(_) => None,
        }
    }

    pub fn as_expr(&self) -> Option<&str> {
        match self {
            CellValue::Expr(e) => Some(e),
            CellValue::Bool(_) => None,
        }
    }
}

/// Calls `f` on the `occurrence`th slot labelled `label` of `kind` ([`ParamTarget::Field`]).
pub fn with_slot<R>(
    kind: &mut FeatureKind,
    label: &str,
    occurrence: u32,
    f: impl FnOnce(crate::variables::Slot<'_>) -> R,
) -> Option<R> {
    let mut f = Some(f);
    let mut out = None;
    let mut seen = 0;
    crate::variables::slots(kind, &mut |s| {
        if s.label == label {
            if seen == occurrence
                && let Some(f) = f.take()
            {
                out = Some(f(s));
            }
            seen += 1;
        }
    });
    out
}

/// The parameters of a feature that can be configured: its numeric fields (with their labels
/// and occurrences), a sketch's dimensions, a Variable's value, and its suppression.
pub fn configurable(feature: &Feature) -> Vec<ParamTarget> {
    let id = feature.id;
    let mut out = Vec::new();
    match &feature.kind {
        FeatureKind::Sketch(sk) => {
            for (d, _) in sk.geometry.dimensions.iter() {
                if !sk.geometry.dimensions.get(d).is_some_and(|x| x.driven) {
                    out.push(ParamTarget::Dimension {
                        feature: id,
                        dimension: d,
                    });
                }
            }
        }
        FeatureKind::Variable(_) => out.push(ParamTarget::Variable { feature: id }),
        k => {
            let mut k = k.clone();
            let mut seen: Vec<(&'static str, u32)> = Vec::new();
            crate::variables::slots(&mut k, &mut |s| {
                let n = match seen.iter_mut().find(|(l, _)| *l == s.label) {
                    Some((_, n)) => {
                        *n += 1;
                        *n
                    }
                    None => {
                        seen.push((s.label, 0));
                        0
                    }
                };
                out.push(ParamTarget::Field {
                    feature: id,
                    label: s.label.into(),
                    occurrence: n,
                });
            });
        }
    }
    out.push(ParamTarget::Suppressed { feature: id });
    out
}

/// The properties of `part` that can be configured: Name, Part number, Description, Revision,
/// Vendor, Category and the document's custom properties ([`PropertyKey::is_configurable`]).
pub fn configurable_properties(part: PartId, settings: &PropertySettings) -> Vec<ParamTarget> {
    settings
        .all_keys()
        .into_iter()
        .filter(PropertyKey::is_part_configurable)
        .map(|key| ParamTarget::Property { part, key })
        .collect()
}

/// The value a parameter has in the features (or a property in the parts' settings) now, as a
/// cell: a field's or dimension's expression (or its value as typed), whether a feature is
/// suppressed. `None` when the target is gone (its feature deleted, a field the feature no
/// longer has), or a Free column's.
pub fn current(
    target: &ParamTarget,
    features: &[Feature],
    suppressed: &[FeatureId],
    parts: &[PartProps],
) -> Option<CellValue> {
    if let ParamTarget::Property { part, key } = target {
        return Some(CellValue::Expr(crate::properties::part_text(
            parts, *part, *key,
        )));
    }
    if let ParamTarget::FolderSuppressed { features: of, .. } = target {
        return (!of.is_empty())
            .then(|| CellValue::Bool(of.iter().all(|f| suppressed.contains(f))));
    }
    let f = features.iter().find(|f| Some(f.id) == target.feature())?;
    Some(match target {
        ParamTarget::Field {
            label, occurrence, ..
        } => {
            let mut k = f.kind.clone();
            with_slot(&mut k, label, *occurrence, |s| {
                let e = s.expr.trim();
                CellValue::Expr(if e.is_empty() {
                    plain(*s.value, s.quantity)
                } else {
                    e.to_string()
                })
            })?
        }
        ParamTarget::Dimension { dimension, .. } => {
            let g = &f.sketch()?.geometry;
            let d = g.dimensions.get(*dimension)?;
            let e = g
                .expressions
                .iter()
                .find(|(id, _)| id == dimension)
                .map(|(_, e)| e.clone());
            CellValue::Expr(e.unwrap_or_else(|| plain(d.value, d.kind.quantity())))
        }
        ParamTarget::Variable { .. } => match &f.kind {
            FeatureKind::Variable(v) => CellValue::Expr(v.expr.clone()),
            _ => return None,
        },
        ParamTarget::Suppressed { feature } => CellValue::Bool(suppressed.contains(feature)),
        _ => return None,
    })
}

/// [`current`] of any parameter of the studio `el`: a feature's, a part's property, an
/// instance's or a mate's.
pub fn current_in(target: &ParamTarget, doc: &Document, el: &Element) -> Option<CellValue> {
    if target.of_assembly() {
        return assembly_targets::current(
            target,
            &assembly_targets::configurations(doc),
            &el.assembly,
        );
    }
    current(target, el.features(), el.suppressed(), el.part_props())
}

/// [`ParamTarget::label`] of any parameter of the studio `el`.
pub fn label_in(
    target: &ParamTarget,
    doc: &Document,
    el: &Element,
    part_name: &dyn Fn(PartId) -> String,
) -> String {
    if let ParamTarget::FolderSuppressed { folder, .. } = target {
        let name = el
            .folders()
            .iter()
            .find(|f| f.id == *folder)
            .map_or("(deleted)", |f| f.name.as_str());
        return format!("{name} · Suppressed");
    }
    assembly_targets::label(target, doc, el)
        .unwrap_or_else(|| target.label(el.features(), &doc.properties, part_name))
}

/// The features of the feature-list folder `folder`, those of folders inside it included.
pub fn folder_members(
    folders: &[crate::document::FeatureFolder],
    folder: FeatureId,
) -> Vec<FeatureId> {
    let mut out = Vec::new();
    let mut todo = vec![folder];
    while let Some(id) = todo.pop() {
        let Some(f) = folders.iter().find(|f| f.id == id) else {
            continue;
        };
        for m in &f.features {
            if folders.iter().any(|g| g.id == *m) {
                if !todo.contains(m) && *m != folder {
                    todo.push(*m);
                }
            } else if !out.contains(m) {
                out.push(*m);
            }
        }
    }
    out
}

/// A value as a cell's text, as it would be typed: "16 mm", "4.618802153517006 mm", "30 deg",
/// "3" (whatever the workspace units, so it reads back exactly).
pub fn plain(value: f64, q: Quantity) -> String {
    match q {
        Quantity::Length => format!("{value} mm"),
        Quantity::Angle => format!("{value} deg"),
        Quantity::Count => format!("{value}"),
    }
}

// ---------------------------------------------------------------------------------------------
// The engine: inputs and columns as variables, parameters reading them

/// The text a parameter configured by the column `#name` holds.
fn reference(name: &str) -> String {
    format!("#{name}")
}

/// The suppression rule of a feature whose suppression a Boolean column `#name` configures:
/// suppressed while the column's value is 1.
fn suppression(name: &str) -> crate::variables::SuppressByVariable {
    crate::variables::SuppressByVariable {
        expr: reference(name),
        invert: true,
    }
}

/// Whether the parameter `target` reads `#name` (as [`bind`] makes it).
fn is_bound(target: &ParamTarget, name: &str, features: &[Feature]) -> bool {
    if let ParamTarget::FolderSuppressed { features: of, .. } = target {
        let rule = suppression(name);
        return !of.is_empty()
            && of.iter().all(|id| {
                features
                    .iter()
                    .any(|f| f.id == *id && f.suppress_by.as_ref() == Some(&rule))
            });
    }
    let Some(f) = features.iter().find(|f| Some(f.id) == target.feature()) else {
        return false;
    };
    let r = reference(name);
    match target {
        ParamTarget::Field {
            label, occurrence, ..
        } => {
            let mut k = f.kind.clone();
            with_slot(&mut k, label, *occurrence, |s| s.expr.trim() == r).unwrap_or(false)
        }
        ParamTarget::Dimension { dimension, .. } => f.sketch().is_some_and(|s| {
            s.geometry
                .expressions
                .iter()
                .any(|(d, e)| d == dimension && e.trim() == r)
        }),
        ParamTarget::Variable { .. } => {
            matches!(&f.kind, FeatureKind::Variable(v) if v.expr.trim() == r)
        }
        ParamTarget::Suppressed { .. } => f.suppress_by.as_ref() == Some(&suppression(name)),
        _ => true,
    }
}

/// Makes the parameter `target` read `#name` (a feature's field, a sketch dimension, a
/// Variable's value; a feature's suppression by it). The values themselves follow from the
/// variables' refresh.
fn bind(
    target: &ParamTarget,
    name: &str,
    features: &mut [Feature],
    suppressed: &mut Vec<FeatureId>,
) {
    if let ParamTarget::FolderSuppressed { features: of, .. } = target {
        for f in features.iter_mut().filter(|f| of.contains(&f.id)) {
            f.suppress_by = Some(suppression(name));
        }
        suppressed.retain(|x| !of.contains(x));
        return;
    }
    let Some(f) = features.iter_mut().find(|f| Some(f.id) == target.feature()) else {
        return;
    };
    let r = reference(name);
    match target {
        ParamTarget::Field {
            label, occurrence, ..
        } => {
            with_slot(&mut f.kind, label, *occurrence, |s| *s.expr = r.clone());
        }
        ParamTarget::Dimension { dimension, .. } => {
            if let Some(sk) = f.sketch_mut() {
                let g = &mut sk.geometry;
                g.expressions.retain(|(d, _)| d != dimension);
                g.expressions.push((*dimension, r));
            }
        }
        ParamTarget::Variable { .. } => {
            if let FeatureKind::Variable(v) = &mut f.kind {
                v.expr = r;
            }
        }
        ParamTarget::Suppressed { feature } => {
            f.suppress_by = Some(suppression(name));
            suppressed.retain(|x| x != feature);
        }
        _ => {}
    }
}

/// Makes the parameter `target` hold `value` itself (it is no longer configured): a field's or
/// dimension's value, a Variable's expression, a feature suppressed or not.
fn unbind(
    target: &ParamTarget,
    value: &CellValue,
    features: &mut [Feature],
    suppressed: &mut Vec<FeatureId>,
    units: &Units,
) {
    if let (ParamTarget::FolderSuppressed { features: of, .. }, CellValue::Bool(_)) =
        (target, value)
    {
        for id in of {
            unbind(
                &ParamTarget::Suppressed { feature: *id },
                value,
                features,
                suppressed,
                units,
            );
        }
        return;
    }
    let Some(f) = features.iter_mut().find(|f| Some(f.id) == target.feature()) else {
        return;
    };
    match (target, value) {
        (
            ParamTarget::Field {
                label, occurrence, ..
            },
            CellValue::Expr(e),
        ) => {
            with_slot(&mut f.kind, label, *occurrence, |s| {
                // A plain value, as the field shows it (an expression naming other variables
                // stays, for the refresh to evaluate).
                if e.contains('#') {
                    *s.expr = e.clone();
                } else if let Ok(v) = units.eval(e, s.quantity) {
                    *s.value = v;
                    *s.expr = VariableKind::of(s.quantity).literal(v);
                }
            });
        }
        (ParamTarget::Dimension { dimension, .. }, CellValue::Expr(e)) => {
            if let Some(sk) = f.sketch_mut() {
                let g = &mut sk.geometry;
                g.expressions.retain(|(id, _)| id != dimension);
                if e.contains('#') {
                    g.expressions.push((*dimension, e.clone()));
                } else if let Some(q) = g.dimensions.get(*dimension).map(|d| d.kind.quantity())
                    && let Ok(value) = units.eval(e, q)
                {
                    let before = g.clone();
                    let op = cadrs_sketch::SketchOp::SetDimensionValue {
                        id: *dimension,
                        value,
                    };
                    if op.apply(g).is_err() {
                        *g = before;
                    }
                }
            }
        }
        (ParamTarget::Variable { .. }, CellValue::Expr(e)) => {
            if let FeatureKind::Variable(v) = &mut f.kind {
                v.expr = e.clone();
            }
        }
        (ParamTarget::Suppressed { feature }, CellValue::Bool(b)) => {
            f.suppress_by = None;
            let has = suppressed.contains(feature);
            if *b && !has {
                suppressed.push(*feature);
            } else if !*b && has {
                suppressed.retain(|x| x != feature);
            }
        }
        _ => {}
    }
}

/// The Variable features the inputs give the list (ahead of it, after the Variable Studios'),
/// in the configuration `values`: each Checkbox's and Value's `#name`, then each column's
/// `#name` with its row's value (a length, an angle or a number as its parameter in
/// `features` measures). Their ids are derived from the inputs' and the names, so a rebuild
/// sees the same features in every configuration.
pub fn input_features(
    cfg: &Configuration,
    values: &ConfigValues,
    features: &[Feature],
) -> Vec<Feature> {
    let units = Units::default();
    let mut env: Vec<(String, VarValue)> = Vec::new();
    let mut out = Vec::new();
    let mut push = |name: &str, kind: VariableKind, value: f64, id: FeatureId, env: &mut Vec<_>| {
        let var = VariableFeature {
            name: name.to_string(),
            var_type: kind.var_type(),
            expr: kind.literal(value),
            value,
            kind,
            description: String::new(),
        };
        env.push((name.to_string(), var.var_value()));
        out.push(Feature::new(
            id,
            format!("{INPUT_FEATURE}{name}"),
            FeatureKind::Variable(var),
        ));
    };
    for (input, r) in cfg.inputs.iter().zip(cfg.resolve(values)) {
        match (&input.kind, r) {
            (InputKind::Checkbox { .. }, Resolved::Checked(c)) if input.defines_variable() => push(
                &input.name,
                VariableKind::Number,
                if c { 1.0 } else { 0.0 },
                input.feature_id(),
                &mut env,
            ),
            (InputKind::Value { kind, .. }, Resolved::Number(x)) => push(
                &input.name,
                kind.variable_kind(),
                x,
                input.feature_id(),
                &mut env,
            ),
            _ => {}
        }
        let row = match r {
            Resolved::Row(i) => i,
            Resolved::Checked(c) => usize::from(c),
            Resolved::Number(_) => continue,
        };
        for p in input.params.iter().filter(|p| p.binds()) {
            let Some(cell) = p.values.get(row) else {
                continue;
            };
            let kind = p.kind(features);
            let (value, vk) = match cell {
                CellValue::Bool(b) => (if *b { 1.0 } else { 0.0 }, VariableKind::Number),
                CellValue::Expr(e) => match units.eval_vars(e, kind.quantity(), &env) {
                    Ok(v) => (v, kind.variable_kind()),
                    Err(_) => continue,
                },
            };
            push(
                &p.name,
                vk,
                value,
                column_feature_id(input.id, &p.name),
                &mut env,
            );
        }
    }
    out
}

/// The id of the Variable feature a rebuild sees for a column ([`input_features`]).
fn column_feature_id(input: ConfigInputId, name: &str) -> FeatureId {
    let mut data = input.0.as_bytes().to_vec();
    data.extend_from_slice(name.as_bytes());
    FeatureId::from_u128(fnv(b"cadrs configuration column\0", &data))
}

/// The inputs' variables, as expressions see them ([`input_features`]'s values).
pub fn input_variables(
    cfg: &Configuration,
    values: &ConfigValues,
    features: &[Feature],
) -> Vec<(String, VarValue)> {
    input_features(cfg, values, features)
        .into_iter()
        .filter_map(|f| match f.kind {
            FeatureKind::Variable(v) => Some((v.name.clone(), v.var_value())),
            _ => None,
        })
        .collect()
}

/// The name the Variable feature a rebuild sees for an input or a column has, before its name:
/// how [`crate::variables::check`] tells an input from a Variable (a Variable may not redefine
/// one: the configurations would stop reaching the features below it).
pub const INPUT_FEATURE: &str = "configuration #";

/// Writes the configured properties' cells for `values` into the parts' settings (the
/// configuration shown, or a copy's).
pub fn apply_properties(cfg: &Configuration, values: &ConfigValues, parts: &mut Vec<PartProps>) {
    for input in &cfg.inputs {
        let row = input.row_of(values.get(input.id));
        for p in &input.params {
            let (ParamTarget::Property { part, key }, Some(CellValue::Expr(t))) =
                (&p.target, p.values.get(row))
            else {
                continue;
            };
            match key {
                PropertyKey::Material | PropertyKey::Appearance => {
                    let i = match parts.iter().position(|x| x.part == *part) {
                        Some(i) => i,
                        None => {
                            parts.push(PartProps::new(*part));
                            parts.len() - 1
                        }
                    };
                    if *key == PropertyKey::Material {
                        parts[i].material = cfg.material(t);
                    } else {
                        parts[i].appearance = crate::appearance::Appearance::from_text(t);
                    }
                }
                _ => crate::properties::set_part_text(parts, *part, *key, t),
            }
        }
    }
}

/// Keeps in `cfg.materials` the materials its Material cells name that aren't the bundled
/// library's, found in `libraries` or as `parts` have them; why not, a name found nowhere.
pub fn keep_materials(
    cfg: &mut Configuration,
    libraries: &[crate::material::MaterialLibrary],
    parts: &[PartProps],
) -> Result<(), String> {
    let names: Vec<String> = cfg
        .inputs
        .iter()
        .flat_map(|i| &i.params)
        .filter(|p| {
            matches!(
                p.target,
                ParamTarget::Property {
                    key: PropertyKey::Material,
                    ..
                }
            )
        })
        .flat_map(|p| &p.values)
        .filter_map(|v| v.as_expr())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    let mut keep = Vec::new();
    for n in names {
        if crate::material::library(&n).is_some()
            || keep.iter().any(|m: &crate::material::Material| m.name == n)
        {
            continue;
        }
        let found = cfg
            .materials
            .iter()
            .find(|m| m.name == n)
            .cloned()
            .or_else(|| libraries.iter().find_map(|l| l.material(&n)))
            .or_else(|| {
                parts
                    .iter()
                    .filter_map(|p| p.material.as_ref())
                    .find(|m| m.name == n)
                    .cloned()
            })
            .ok_or_else(|| format!("no material named {n}"))?;
        keep.push(found);
    }
    cfg.materials = keep;
    Ok(())
}

impl Configuration {
    /// The material named `name` (empty: none): one kept for it, or the bundled library's.
    pub fn material(&self, name: &str) -> Option<crate::material::Material> {
        let name = name.trim();
        if name.is_empty() {
            return None;
        }
        self.materials
            .iter()
            .find(|m| m.name == name)
            .cloned()
            .or_else(|| crate::material::library(name))
    }
}

/// Makes a Part Studio show `values`: its configuration's active values, its properties, and
/// the features' values through the refresh.
pub fn activate(
    doc: &mut Document,
    element: ElementId,
    values: &ConfigValues,
) -> Result<(), CommandError> {
    let el = doc
        .element_mut(element)
        .ok_or(CommandError::ElementNotFound(element))?;
    if !el.is_studio() {
        return Err(CommandError::Invalid("configurations need a studio".into()));
    }
    let values = el.configuration.complete(values);
    el.configuration.active = values.clone();
    let cfg = el.configuration.clone();
    if let ElementKind::PartStudio { parts, .. } = &mut el.kind {
        apply_properties(&cfg, &values, parts);
        parts.retain(|p| !p.is_default());
    }
    crate::commands::refresh_studio(doc, element);
    refresh_assembly(doc, element, true);
    Ok(())
}

thread_local! {
    /// Values an assembly gave an instance's input that the input's limits refused, since
    /// [`take_breaches`] last ran.
    static BREACHES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Records a value an instance's input refused (kept: the first few).
pub(crate) fn note_breach(why: String) {
    BREACHES.with(|b| {
        let mut b = b.borrow_mut();
        if b.len() < 8 {
            b.push(why);
        }
    });
}

/// The values refused since the last call ([`note_breach`]), cleared.
pub fn take_breaches() -> Vec<String> {
    BREACHES.with(|b| std::mem::take(&mut *b.borrow_mut()))
}

/// The parameters that read a Value input's `#name` as a whole (a field typed `#Length`):
/// (studio, parameter, input).
pub fn value_readers(doc: &Document) -> Vec<(ElementId, ParamTarget, ConfigInputId)> {
    let mut out = Vec::new();
    for el in &doc.elements {
        let values: Vec<&ConfigInput> = el
            .configuration
            .inputs
            .iter()
            .filter(|i| matches!(i.kind, InputKind::Value { .. }))
            .collect();
        if values.is_empty() {
            continue;
        }
        let features = el.features();
        for f in features {
            for t in configurable(f) {
                if matches!(t, ParamTarget::Suppressed { .. }) {
                    continue;
                }
                if let Some(i) = values.iter().find(|i| is_bound(&t, &i.name, features)) {
                    out.push((el.id, t, i.id));
                }
            }
        }
    }
    out
}

/// The parameters of `features` that read `#name` as a whole.
pub fn readers_of(features: &[Feature], name: &str) -> Vec<ParamTarget> {
    features
        .iter()
        .flat_map(configurable)
        .filter(|t| !matches!(t, ParamTarget::Suppressed { .. }) && is_bound(t, name, features))
        .collect()
}

/// Whether the parameter `target` of `el` reads the input `input`'s `#name`.
pub fn reads_input(el: &Element, target: &ParamTarget, input: ConfigInputId) -> bool {
    el.configuration
        .input(input)
        .is_some_and(|i| is_bound(target, &i.name, el.features()))
}

/// After a command: a parameter that read a Value input (`readers`, from before it) and was
/// typed over with a plain value gives that value to the input in the configuration shown and
/// reads `#name` again, as a List's column does. A value outside the input's limits refuses the
/// command.
pub fn follow_value_edits(
    doc: &mut Document,
    readers: &[(ElementId, ParamTarget, ConfigInputId)],
) -> Result<(), CommandError> {
    let mut shown: Vec<(ElementId, ConfigValues)> = Vec::new();
    for (element, target, input) in readers {
        let Some(el) = doc.element(*element) else {
            continue;
        };
        let Some(i) = el.configuration.input(*input) else {
            continue;
        };
        let InputKind::Value { kind, .. } = i.kind else {
            continue;
        };
        let features = el.features();
        if is_bound(target, &i.name, features) {
            continue;
        }
        let Some(CellValue::Expr(e)) = current(target, features, &[], &[]) else {
            continue;
        };
        let Some(q) = target.quantity(features).filter(|q| kind.fits(*q)) else {
            continue;
        };
        // Wired to something else (`#Length * 2`, another variable): left as typed.
        if e.contains('#') {
            continue;
        }
        let Ok(x) = doc.units.eval(&e, q) else {
            continue;
        };
        // The value it shows: disconnected ([`ConnectValue`]), not edited.
        if matches!(i.resolve_value(el.configuration.active.get(*input)),
            Resolved::Number(v) if same_number(v, x))
        {
            continue;
        }
        let value = i
            .admit(&InputValue::Number(x), &doc.units)
            .map_err(CommandError::Invalid)?;
        let name = i.name.clone();
        let k = match shown.iter().position(|(e, _)| e == element) {
            Some(k) => k,
            None => {
                shown.push((*element, el.configuration.active.clone()));
                shown.len() - 1
            }
        };
        shown[k].1.set(*input, value);
        if let Some(el) = doc.element_mut(*element)
            && let ElementKind::PartStudio {
                features,
                suppressed,
                ..
            } = &mut el.kind
        {
            bind(target, &name, features, suppressed);
        }
    }
    for (element, values) in shown {
        if let Some(p) = doc
            .element(element)
            .and_then(|e| e.configuration.rule_problem(&values))
        {
            return Err(CommandError::Invalid(p));
        }
        activate(doc, element, &values)?;
    }
    Ok(())
}

/// Makes the parameter `target` read the Value input `input` (`#name`), the input taking the
/// value it has now in the configuration shown (refused outside the input's limits); when it
/// reads it already, it keeps the value it shows and no longer does.
#[derive(Debug, Clone)]
pub struct ConnectValue {
    pub element: ElementId,
    pub input: ConfigInputId,
    pub target: ParamTarget,
}

impl Command for ConnectValue {
    fn label(&self) -> String {
        "Configure parameter".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let units = doc.units;
        let el = doc
            .element(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        let i = el
            .configuration
            .input(self.input)
            .ok_or_else(|| CommandError::Invalid("no such configuration input".into()))?;
        let InputKind::Value { kind, .. } = i.kind else {
            return Err(CommandError::Invalid(format!("{} is not a Value", i.name)));
        };
        let name = i.name.clone();
        let features = el.features();
        let q = self
            .target
            .quantity(features)
            .ok_or_else(|| CommandError::Invalid("no such parameter".into()))?;
        if !kind.fits(q) {
            return Err(CommandError::Invalid(format!(
                "{name} is a {}; the parameter isn't",
                kind.label()
            )));
        }
        if is_bound(&self.target, &name, features) {
            let x = match i.resolve_value(el.configuration.active.get(self.input)) {
                Resolved::Number(x) => x,
                _ => 0.0,
            };
            let value = CellValue::Expr(plain(x, q));
            if let Some(el) = doc.element_mut(self.element)
                && let ElementKind::PartStudio {
                    features,
                    suppressed,
                    ..
                } = &mut el.kind
            {
                unbind(&self.target, &value, features, suppressed, &units);
            }
            crate::commands::refresh_studio(doc, self.element);
            return Ok(());
        }
        let mut values = el.configuration.active.clone();
        // The first to read it gives it its value; the next take the one it has, so what reads
        // it already stays as it is.
        if readers_of(features, &name).is_empty() {
            let Some(CellValue::Expr(e)) = current(&self.target, features, &[], &[]) else {
                return Err(CommandError::Invalid("no such parameter".into()));
            };
            let x = units
                .eval(&e, q)
                .map_err(|_| CommandError::Invalid(format!("{e} is not a plain value")))?;
            let value = i
                .admit(&InputValue::Number(x), &units)
                .map_err(CommandError::Invalid)?;
            values.set(self.input, value);
        }
        if let Some(p) = el.configuration.rule_problem(&values) {
            return Err(CommandError::Invalid(p));
        }
        if let Some(el) = doc.element_mut(self.element)
            && let ElementKind::PartStudio {
                features,
                suppressed,
                ..
            } = &mut el.kind
        {
            bind(&self.target, &name, features, suppressed);
        }
        activate(doc, self.element, &values)
    }
}

/// Brings a studio's instances and mates up to its variables ([`assembly_targets::refresh`];
/// `text`: its text columns' cells too, for the configuration it shows), and solves its mates
/// again when something changed.
pub fn refresh_assembly(doc: &mut Document, element: ElementId, text: bool) -> bool {
    let Some(el) = doc.element(element) else {
        return false;
    };
    if el.assembly.is_empty() || !el.is_studio() {
        return false;
    }
    let units = doc.units;
    let base = el.mate_variable_base(&units);
    let (cfg, active) = (el.configuration.clone(), el.configuration.active.clone());
    let mut asm = el.assembly.clone();
    let mut changed = false;
    {
        let child_of = assembly_targets::configurations(doc);
        if text {
            changed |= assembly_targets::apply_text(&cfg, &active, &child_of, &mut asm, &units);
        }
        changed |= assembly_targets::refresh(&base, &child_of, &mut asm, &units);
    }
    if !changed {
        return false;
    }
    if let Some(el) = doc.element_mut(element) {
        el.assembly = asm;
    }
    // The instances name their copies before the mates are solved on them.
    refresh_copies(doc);
    crate::assembly::resolve_after_update(doc, element);
    true
}

/// After a command ([`crate::command::History::execute`]), in every configured Part Studio: a
/// configured parameter edited in place (a depth typed into its dialog, a dimension edited in
/// its sketch, a configured feature suppressed from the list) has the new value put into the
/// active configuration's cell and reads `#name` again; a parameter that is gone (its feature
/// deleted) takes its column with it; a property edited goes into its cell. Returns whether
/// anything changed (the studios refreshed then).
pub fn after_command(doc: &mut Document) -> bool {
    migrate(doc);
    for el in &mut doc.elements {
        el.settle();
    }
    let units = doc.units;
    let mut refresh = Vec::new();
    // The configurations the instances' inputs are of (only where one is configured).
    let children: Vec<(ElementId, Configuration)> = if doc.elements.iter().any(|e| {
        e.configuration.inputs.iter().any(|i| {
            i.params
                .iter()
                .any(|p| matches!(p.target, ParamTarget::InstanceInput { .. }))
        })
    }) {
        doc.elements
            .iter()
            .filter(|e| !e.configuration.is_empty())
            .map(|e| (e.id, e.configuration.clone()))
            .collect()
    } else {
        Vec::new()
    };
    let child_of = |id: ElementId| {
        children
            .iter()
            .find(|(e, _)| *e == id)
            .map(|(_, c)| c.clone())
    };
    for el in &mut doc.elements {
        if el.configuration.is_empty() {
            continue;
        }
        let active = el.configuration.active.clone();
        let mut cfg = std::mem::take(&mut el.configuration);
        let mut changed = false;
        let mut materials = false;
        // Its instances' and mates' parameters: as the features' below.
        if cfg
            .inputs
            .iter()
            .any(|i| i.params.iter().any(|p| p.target.of_assembly()))
        {
            let asm = &mut el.assembly;
            for input in &mut cfg.inputs {
                let row = input.row_of(active.get(input.id));
                let before = input.params.len();
                input
                    .params
                    .retain(|p| assembly_targets::exists(&p.target, asm));
                changed |= input.params.len() != before;
                for p in input.params.iter_mut().filter(|p| p.target.of_assembly()) {
                    let now = assembly_targets::current(&p.target, &child_of, asm);
                    if p.target.is_text() {
                        if let Some(now) = now
                            && let Some(cell) = p.values.get_mut(row)
                            && *cell != now
                        {
                            *cell = now;
                            changed = true;
                        }
                        continue;
                    }
                    if !p.binds() || assembly_targets::is_bound(&p.target, &p.name, asm) {
                        continue;
                    }
                    if let Some(now) = now
                        && let Some(cell) = p.values.get_mut(row)
                    {
                        let q = p.target.quantity(&[]);
                        let now = normalize(&now, q, &units);
                        if !same_value(cell, &now, q, &units) {
                            *cell = now;
                        }
                    }
                    assembly_targets::bind(&p.target, &p.name, asm);
                    changed = true;
                }
            }
        }
        if let ElementKind::PartStudio {
            features,
            suppressed,
            parts,
            folders,
            ..
        } = &mut el.kind
        {
            for input in &mut cfg.inputs {
                let row = input.row_of(active.get(input.id));
                let before = input.params.len();
                // A folder gone (unpacked, deleted): its features keep the row's suppression.
                for p in &input.params {
                    if let ParamTarget::FolderSuppressed {
                        folder,
                        features: of,
                    } = &p.target
                        && folder_members(folders, *folder).is_empty()
                    {
                        let rule = suppression(&p.name);
                        let on = p.values.get(row) == Some(&CellValue::Bool(true));
                        for f in features
                            .iter_mut()
                            .filter(|f| of.contains(&f.id) && f.suppress_by.as_ref() == Some(&rule))
                        {
                            f.suppress_by = None;
                            if on && !suppressed.contains(&f.id) {
                                suppressed.push(f.id);
                            }
                        }
                    }
                }
                input.params.retain(|p| match &p.target {
                    ParamTarget::FolderSuppressed { folder, .. } => {
                        !folder_members(folders, *folder).is_empty()
                    }
                    t => match t.feature() {
                        Some(id) => features.iter().any(|f| f.id == id),
                        None => true,
                    },
                });
                changed |= input.params.len() != before;
                for p in &mut input.params {
                    if p.target.of_assembly() {
                        continue;
                    }
                    // A folder's members follow the folder: one taken out reads the column no
                    // more, one put in reads it.
                    if let ParamTarget::FolderSuppressed {
                        folder,
                        features: of,
                    } = &mut p.target
                    {
                        let now = folder_members(folders, *folder);
                        if now != *of {
                            let rule = suppression(&p.name);
                            for f in features.iter_mut().filter(|f| {
                                of.contains(&f.id)
                                    && !now.contains(&f.id)
                                    && f.suppress_by.as_ref() == Some(&rule)
                            }) {
                                f.suppress_by = None;
                            }
                            *of = now;
                            changed = true;
                        }
                        if p.binds() && !is_bound(&p.target, &p.name, features) {
                            bind(&p.target, &p.name, features, suppressed);
                            changed = true;
                        }
                        continue;
                    }
                    if let ParamTarget::Property { key, .. } = p.target {
                        if let Some(now) = current(&p.target, features, suppressed, parts)
                            && let Some(cell) = p.values.get_mut(row)
                            && *cell != now
                        {
                            *cell = now;
                            changed = true;
                            materials |= key == PropertyKey::Material;
                        }
                        continue;
                    }
                    if !p.binds() || p.target.feature().is_none() {
                        continue;
                    }
                    if is_bound(&p.target, &p.name, features)
                        && !suppressed_now(&p.target, suppressed)
                    {
                        continue;
                    }
                    // Edited in place: the new value is this configuration's. (A configured
                    // feature suppressed from the list is suppressed in it; its suppression
                    // rule removed, it is not.)
                    let now = match &p.target {
                        ParamTarget::Suppressed { feature } => {
                            Some(CellValue::Bool(suppressed.contains(feature)))
                        }
                        t => current(t, features, suppressed, parts),
                    };
                    if let Some(now) = now
                        && let Some(cell) = p.values.get_mut(row)
                    {
                        let now = normalize(&now, p.target.quantity(features), &units);
                        if !same_value(cell, &now, p.target.quantity(features), &units) {
                            *cell = now;
                        }
                    }
                    bind(&p.target, &p.name, features, suppressed);
                    changed = true;
                }
            }
        }
        // A material assigned in place that isn't the bundled library's: kept for the copies.
        if materials {
            let _ = keep_materials(&mut cfg, &[], el.part_props());
        }
        el.configuration = cfg;
        if changed {
            refresh.push(el.id);
        }
    }
    for id in &refresh {
        crate::commands::refresh_studio(doc, *id);
    }
    let read = refresh_reading(doc, &refresh);
    !refresh.is_empty() || read
}

/// Makes the instances and mates that read variables follow whatever changed them (a Variable
/// feature, a Variable Studio, the configuration; an undo or a redo of one), in the studios
/// `also` and every studio with such a reader. True if one changed.
pub fn refresh_reading(doc: &mut Document, also: &[ElementId]) -> bool {
    let reading: Vec<ElementId> = doc
        .elements
        .iter()
        .filter(|e| {
            e.is_studio()
                && (also.contains(&e.id)
                    || e.assembly
                        .instances
                        .iter()
                        .any(|i| i.suppress_by.is_some() || !i.configuration_exprs.is_empty())
                    || e.assembly.mates.iter().any(|m| m.suppress_by.is_some())
                    // (A Variable feature can be named by a mate's offset.)
                    || (!e.features().is_empty()
                        && e.assembly.mates.iter().any(|m| !m.exprs.is_empty())))
        })
        .map(|e| e.id)
        .collect();
    let mut changed = false;
    for id in reading {
        changed |= refresh_assembly(doc, id, false);
    }
    changed
}

/// Whether the feature a Suppressed column configures was suppressed from the list (in the
/// studio's suppressed list again).
fn suppressed_now(target: &ParamTarget, suppressed: &[FeatureId]) -> bool {
    matches!(target, ParamTarget::Suppressed { feature } if suppressed.contains(feature))
}

/// A cell's text as kept: a bare number, typed in the workspace's units, written with its
/// unit ("16" in inches → "406.4 mm"), so it reads the same whatever the units; anything else
/// ("16 mm", "10 mm / cos(60 deg)", "#d / 2") stays as typed.
fn normalize(cell: &CellValue, q: Option<Quantity>, units: &Units) -> CellValue {
    match (cell, q) {
        (CellValue::Expr(e), Some(q)) if e.trim().parse::<f64>().is_ok() => {
            match units.eval(e, q) {
                Ok(v) => CellValue::Expr(plain(v, q)),
                Err(_) => cell.clone(),
            }
        }
        _ => cell.clone(),
    }
}

/// Whether two cells give the same value: plain expressions (no `#`) that evaluate alike.
fn same_value(a: &CellValue, b: &CellValue, q: Option<Quantity>, units: &Units) -> bool {
    if a == b {
        return true;
    }
    let (CellValue::Expr(a), CellValue::Expr(b), Some(q)) = (a, b, q) else {
        return false;
    };
    if a.contains('#') || b.contains('#') {
        return false;
    }
    match (units.eval(a, q), units.eval(b, q)) {
        (Ok(x), Ok(y)) => (x - y).abs() <= 1e-9 * x.abs().max(1.0),
        _ => false,
    }
}

/// Documents from before columns were variables (RTnhN's fork: a column's values were written
/// into its parameter): each such column named after its parameter, the parameter reading
/// `#name` (it had the active configuration's value, which `#name` gives it again). Run on load
/// and after every command; a configuration without such columns is left alone.
pub fn migrate(doc: &mut Document) {
    for el in &mut doc.elements {
        if !el.configuration.inputs.iter().any(|i| {
            i.params
                .iter()
                .any(|p| p.name.is_empty() && !p.target.is_text())
        }) {
            continue;
        }
        let taken = taken_names(el);
        let settings = doc.properties.clone();
        let mut cfg = std::mem::take(&mut el.configuration);
        if let ElementKind::PartStudio {
            features,
            suppressed,
            ..
        } = &mut el.kind
        {
            for k in 0..cfg.inputs.len() {
                for j in 0..cfg.inputs[k].params.len() {
                    let p = &cfg.inputs[k].params[j];
                    if !p.name.is_empty() || p.target.is_text() {
                        continue;
                    }
                    let label = p.target.label(features, &settings, &|_| String::new());
                    let name = cfg.fresh_name(&label, &taken);
                    cfg.inputs[k].params[j].name = name.clone();
                    let target = cfg.inputs[k].params[j].target.clone();
                    bind(&target, &name, features, suppressed);
                }
            }
        }
        el.configuration = cfg;
    }
}

// ---------------------------------------------------------------------------------------------
// The node view's layout

/// Where the node view puts a Part Studio's nodes (graph coordinates, px at zoom 1), and which
/// are collapsed. Features without a position are laid out by the app.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NodeLayout {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub positions: BTreeMap<FeatureId, [f32; 2]>,
    /// Where the single Configuration node of earlier versions was: the first input node's
    /// place until it is moved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inputs_node: Option<[f32; 2]>,
    /// Each input node's position (one per configuration input).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<ConfigInputId, [f32; 2]>,
    /// The Parts node's position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts_node: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub collapsed: BTreeSet<FeatureId>,
    /// Each instance's node's position.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub instances: BTreeMap<InstanceId, [f32; 2]>,
    /// Each mate's node's position.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub mates: BTreeMap<crate::assembly::mate::MateId, [f32; 2]>,
    /// The instances whose nodes are open: the box of the nodes of the studio they come from.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub expanded: BTreeSet<InstanceId>,
}

impl NodeLayout {
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
            && self.inputs_node.is_none()
            && self.inputs.is_empty()
            && self.parts_node.is_none()
            && self.collapsed.is_empty()
            && self.instances.is_empty()
            && self.mates.is_empty()
            && self.expanded.is_empty()
    }
}

/// The names a Part Studio's features define as Variables, and its Variable Studios'
/// variables: what an input or column can't be called.
pub fn taken_names(el: &Element) -> Vec<String> {
    let mut out: Vec<String> = el
        .features()
        .iter()
        .filter_map(|f| match &f.kind {
            FeatureKind::Variable(v) => Some(v.name.clone()),
            _ => None,
        })
        .collect();
    out.extend(el.studio_variables.iter().map(|v| v.name.clone()));
    out.extend(el.assembly.mates.iter().filter_map(|f| match &f.kind {
        crate::assembly::mate::MateKind::Variable(v) => Some(v.name.clone()),
        _ => None,
    }));
    out
}

fn fnv(tag: &[u8], data: &[u8]) -> u128 {
    // FNV-1a, 128 bit (as standard content's ids).
    let mut h: u128 = 0x6c62272e07bb014262b821756295c58d;
    for b in tag.iter().chain(data) {
        h ^= *b as u128;
        h = h.wrapping_mul(0x0000000001000000000000000000013B);
    }
    h
}

// ---------------------------------------------------------------------------------------------
// Copies: assembly instances, drawing views, Render Studios

/// An assembly instance's configuration (or a drawing view's, a Render Studio's model's): the
/// Part Studio it comes from and its values. The reference names the configured copy
/// ([`copy_id`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InstanceConfiguration {
    pub studio: ElementId,
    pub values: ConfigValues,
    /// The preset they are from (an assembly's instance: it follows the preset while they are
    /// its values).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<ChosenPreset>,
}

impl InstanceConfiguration {
    /// The configured copy's id.
    pub fn copy_id(&self) -> ElementId {
        copy_id(self.studio, &self.values)
    }
}

/// A Part Studio built in a configuration other than its own (not a tab;
/// [`Document::element`] finds it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConfiguredStudio {
    pub studio: ElementId,
    pub values: ConfigValues,
    /// The studio in the values, under [`copy_id`].
    pub element: Element,
    /// A hash of what it was generated from (the studio's model and the values): regenerated
    /// when that changes.
    #[serde(default)]
    pub stamp: u64,
}

/// The id of `studio`'s copy in the configuration `values` (the same for the same values, so
/// instances share it, and undo and redo find it again).
pub fn copy_id(studio: ElementId, values: &ConfigValues) -> ElementId {
    let mut h = blake3::Hasher::new();
    h.update(b"cadrs configured studio");
    h.update(studio.0.as_bytes());
    h.update(ron::to_string(values).unwrap_or_default().as_bytes());
    let b = h.finalize();
    let mut x = [0u8; 16];
    x.copy_from_slice(&b.as_bytes()[..16]);
    // A version 4 UUID's bits, as ids are.
    ElementId(uuid::Builder::from_random_bytes(x).into_uuid())
}

/// The studio's model as its copies are built from it: without the configuration it shows or
/// where its nodes are (neither changes a copy, so neither regenerates them).
fn model_text(source: &Element) -> String {
    let mut el = source.clone();
    let c = &mut el.configuration;
    c.active = ConfigValues::default();
    // (What it offers changes no copy either.)
    c.presets = Vec::new();
    c.default_preset = None;
    c.offer = Offer::default();
    c.no_own_presets = false;
    c.active_preset = None;
    for i in &mut c.inputs {
        i.description = String::new();
        i.unit = String::new();
        i.access = Access::default();
    }
    if let ElementKind::PartStudio { node_layout, .. } = &mut el.kind {
        *node_layout = None;
    }
    ron::to_string(&el).unwrap_or_default()
}

fn stamp(model: &str, values: &ConfigValues, units: &Units) -> u64 {
    let mut h = blake3::Hasher::new();
    h.update(model.as_bytes());
    h.update(ron::to_string(values).unwrap_or_default().as_bytes());
    h.update(ron::to_string(units).unwrap_or_default().as_bytes());
    let b = h.finalize();
    u64::from_le_bytes(b.as_bytes()[..8].try_into().unwrap_or_default())
}

/// `source` built in the configuration `values`, under `id`.
pub fn generate(source: &Element, values: &ConfigValues, id: ElementId, units: &Units) -> Element {
    generate_in(source, values, id, units, &|_| None)
}

/// [`generate`] with the configurations of the studios `source`'s instances come from
/// (`child_of`), which its instances' inputs are set in.
pub fn generate_in(
    source: &Element,
    values: &ConfigValues,
    id: ElementId,
    units: &Units,
    child_of: &dyn Fn(ElementId) -> Option<Configuration>,
) -> Element {
    let mut el = source.clone();
    el.id = id;
    el.contexts.clear();
    el.open_context = None;
    el.configuration.active = el.configuration.complete(values);
    let cfg = el.configuration.clone();
    // The parts' names and properties set for this configuration (a configured instance's),
    // then the configured properties' cells over them.
    let own: Vec<ConfiguredPartProps> = cfg
        .part_properties
        .iter()
        .filter(|p| p.values == cfg.active)
        .cloned()
        .collect();
    if let Some(props) = el.part_props_mut() {
        for o in own {
            let i = match props.iter().position(|p| p.part == o.part) {
                Some(i) => i,
                None => {
                    props.push(crate::document::PartProps::new(o.part));
                    props.len() - 1
                }
            };
            if o.name.is_some() {
                props[i].name = o.name;
            }
            props[i].properties = o.properties;
        }
    }
    let base = el.variable_base();
    let studio = el.studio_features();
    if let ElementKind::PartStudio {
        features,
        suppressed,
        rollback,
        parts,
        node_layout,
        ..
    } = &mut el.kind
    {
        *rollback = None;
        *node_layout = None;
        apply_properties(&cfg, &cfg.active, parts);
        parts.retain(|p| !p.is_default());
        crate::variables::refresh(&base, features, suppressed, units);
        crate::parts::regenerate_now(&studio, features);
    }
    if !el.assembly.is_empty() {
        let base = el.mate_variable_base(units);
        assembly_targets::apply_text(&cfg, &cfg.active, child_of, &mut el.assembly, units);
        assembly_targets::refresh(&base, child_of, &mut el.assembly, units);
        for i in el.assembly.instances.iter_mut() {
            if i.own {
                set_source_element(&mut i.source, id);
            } else if let Some(c) = &i.configuration {
                let copy = c.copy_id();
                set_source_element(&mut i.source, copy);
            }
        }
    }
    el
}

/// What a copy of `source` is generated from besides its values: its model, and the
/// configurations its instances' inputs are set in.
fn model_text_in(doc: &Document, source: &Element) -> String {
    let mut text = model_text(source);
    let reads_children = source
        .assembly
        .instances
        .iter()
        .any(|i| !i.configuration_exprs.is_empty())
        || source.configuration.inputs.iter().any(|i| {
            i.params
                .iter()
                .any(|p| matches!(p.target, ParamTarget::InstanceInput { .. }))
        });
    if reads_children {
        let mut seen: Vec<ElementId> = Vec::new();
        for i in source.assembly.instances.iter() {
            let studio = assembly_targets::studio_of(i);
            if seen.contains(&studio) {
                continue;
            }
            seen.push(studio);
            if let Some(e) = doc.elements.iter().find(|e| e.id == studio) {
                text.push_str(&ron::to_string(&e.configuration.inputs).unwrap_or_default());
            }
        }
    }
    text
}

/// Solves the mates of the configured copy `id` where its configuration puts them.
fn solve_copy(doc: &mut Document, id: ElementId) {
    let Some(k) = doc.configured.iter().position(|c| c.element.id == id) else {
        return;
    };
    if !doc.configured[k]
        .element
        .assembly
        .mates
        .iter()
        .any(|f| f.mate().is_some() && !f.suppressed)
    {
        return;
    }
    // The solve writes placements to a tab: the copy stands in as one meanwhile.
    let copy = doc.configured.remove(k);
    doc.elements.push(copy.element.clone());
    crate::assembly::resolve_after_update(doc, id);
    let element = doc.elements.pop().unwrap_or_else(|| copy.element.clone());
    doc.configured
        .insert(k, ConfiguredStudio { element, ..copy });
}

/// The configured copy `element` is, if it is one: its studio and values.
pub fn copy_of(doc: &Document, element: ElementId) -> Option<(ElementId, ConfigValues)> {
    doc.configured
        .iter()
        .find(|c| c.element.id == element)
        .map(|c| (c.studio, c.values.clone()))
}

/// The value of configuration input `name` (any case) for `element` as a property shows it
/// (#494: `{Size}` in a Description): a List's row name, a checked Checkbox's name (nothing unchecked), a Value's
/// number without its unit, a length in the document's units (`40`, so `M{Size}x{Length}`
/// reads `M8x40`). A configured copy's
/// values, else the studio's active ones; `None` without such an input.
pub fn input_text(doc: &Document, element: ElementId, name: &str) -> Option<String> {
    let (studio, values) = match copy_of(doc, element) {
        Some(x) => x,
        None => {
            let e = doc.element(element)?;
            (e.id, e.configuration.active.clone())
        }
    };
    let c = &doc.elements.iter().find(|e| e.id == studio)?.configuration;
    let k = c
        .inputs
        .iter()
        .position(|i| i.name.eq_ignore_ascii_case(name))?;
    let input = &c.inputs[k];
    Some(
        match (input.resolve_value(values.get(input.id)), &input.kind) {
            (Resolved::Row(i), InputKind::List { rows, .. }) => rows.get(i)?.name.clone(),
            // A checked box reads as its name ("{Chamfered}" → "Chamfered"), an unchecked one as
            // nothing, so a combined value needs no word in any one language.
            (Resolved::Checked(b), _) => {
                if b {
                    input.name.clone()
                } else {
                    String::new()
                }
            }
            (Resolved::Number(x), kind) => {
                // A length in the document's units (2 in reads "2", not "50.8").
                let x = match kind {
                    InputKind::Value {
                        kind: ValueKind::Length,
                        ..
                    } => x / doc.units.length.mm(),
                    _ => x,
                };
                let s = format!("{x:.6}");
                let s = s.trim_end_matches('0').trim_end_matches('.');
                // (A tiny negative rounds to "-0".)
                if s == "-0" { "0".into() } else { s.to_string() }
            }
            _ => return None,
        },
    )
}

/// How a part's configuration reads (the BOM's Configuration column): a configured copy's
/// values, a configured studio's active ones ("M5, 20, Hole"); empty for a studio without one.
pub fn describe_element(doc: &Document, element: ElementId) -> String {
    let (studio, values) = match copy_of(doc, element) {
        Some(x) => x,
        None => match doc.element(element) {
            Some(e) => (e.id, e.configuration.active.clone()),
            None => return String::new(),
        },
    };
    doc.elements
        .iter()
        .find(|e| e.id == studio)
        .map(|e| interface::describe_outside(&e.configuration, &values))
        .unwrap_or_default()
}

/// Every configured copy made and up to date (an assembly instance's, a drawing view's, a
/// Render Studio's), each instance's source naming its copy, and the copies nothing names
/// dropped (after every command, undo and redo, and when a document opens).
pub fn refresh_copies(doc: &mut Document) {
    migrate(doc);
    if doc.configured.is_empty()
        && !doc.elements.iter().any(|e| {
            !e.configured_sources.is_empty()
                || e.assembly_model()
                    .is_some_and(|a| a.instances.iter().any(|i| i.configuration.is_some()))
        })
    {
        return;
    }
    let units = doc.units;
    let followed = interface::follow_presets(doc);
    let mut wanted: Vec<(ElementId, ConfigValues)> = Vec::new();
    for el in &mut doc.elements {
        // A drawing's or a Render Studio's configured references (the ones still named).
        if !el.configured_sources.is_empty() {
            let named = references(el);
            el.configured_sources
                .retain(|c| named.contains(&c.copy_id()));
            for c in &el.configured_sources {
                if !wanted.iter().any(|(s, v)| *s == c.studio && *v == c.values) {
                    wanted.push((c.studio, c.values.clone()));
                }
            }
        }
        let Some(a) = el.assembly_model_mut() else {
            continue;
        };
        if a.instances.iter().all(|i| i.configuration.is_none()) {
            continue;
        }
        for i in a.instances.iter_mut() {
            let Some(c) = &i.configuration else {
                continue;
            };
            let id = c.copy_id();
            set_source_element(&mut i.source, id);
            if !wanted.iter().any(|(s, v)| *s == c.studio && *v == c.values) {
                wanted.push((c.studio, c.values.clone()));
            }
        }
    }
    let mut copies = std::mem::take(&mut doc.configured);
    // Each studio's model once, however many configurations of it are used.
    let mut texts: Vec<(ElementId, String)> = Vec::new();
    let mut solve: Vec<ElementId> = Vec::new();
    let child_of = assembly_targets::configurations(doc);
    // (A copy's own instances want copies in turn, so the list grows as it is walked.)
    let mut k = 0;
    while k < wanted.len() {
        let (studio, values) = wanted[k].clone();
        k += 1;
        let Some(source) = doc.elements.iter().find(|e| e.id == studio) else {
            continue;
        };
        if !source.is_studio() {
            continue;
        }
        if !texts.iter().any(|(s, _)| *s == studio) {
            texts.push((studio, model_text_in(doc, source)));
        }
        let text = texts
            .iter()
            .find(|(s, _)| *s == studio)
            .map_or("", |(_, t)| t.as_str());
        let st = stamp(text, &values, &units);
        let at = match copies
            .iter()
            .position(|c| c.studio == studio && c.values == values)
        {
            Some(at) if copies[at].stamp == st => at,
            Some(at) => {
                let id = copies[at].element.id;
                copies[at].element = generate_in(source, &values, id, &units, &child_of);
                copies[at].stamp = st;
                solve.push(id);
                at
            }
            None => {
                let id = copy_id(studio, &values);
                copies.push(ConfiguredStudio {
                    studio,
                    element: generate_in(source, &values, id, &units, &child_of),
                    values,
                    stamp: st,
                });
                solve.push(id);
                copies.len() - 1
            }
        };
        for i in copies[at].element.assembly.instances.iter() {
            if let Some(c) = &i.configuration
                && !wanted.iter().any(|(s, v)| *s == c.studio && *v == c.values)
            {
                wanted.push((c.studio, c.values.clone()));
            }
        }
    }
    drop(child_of);
    copies.retain(|c| wanted.iter().any(|(s, v)| *s == c.studio && *v == c.values));
    doc.configured = copies;
    // Innermost first, as a copy's mates sit on its instances' copies.
    for id in solve.into_iter().rev() {
        solve_copy(doc, id);
    }
    for id in followed {
        crate::assembly::resolve_after_update(doc, id);
    }
}

/// The elements `el` references that can be configured copies: a drawing's views and sheets,
/// a Render Studio's model.
pub fn references(el: &Element) -> Vec<ElementId> {
    match &el.kind {
        ElementKind::Drawing(d) => {
            let mut out: Vec<ElementId> = Vec::new();
            let mut add = |id: uuid::Uuid| {
                if !out.contains(&ElementId(id)) {
                    out.push(ElementId(id));
                }
            };
            for s in &d.sheets {
                if let Some(r) = &s.reference {
                    add(r.element);
                }
                for v in &s.views {
                    add(v.reference.element);
                }
            }
            // (Not its recorded sources: a source no view shows any more is never read.)
            out
        }
        ElementKind::Render(r) => r.source.into_iter().collect(),
        _ => Vec::new(),
    }
}

/// The configuration `element` names when it is a configured copy (of an assembly instance, a
/// drawing view, a Render Studio's model): its studio and values.
pub fn configuration_of(doc: &Document, element: ElementId) -> Option<InstanceConfiguration> {
    copy_of(doc, element).map(|(studio, values)| InstanceConfiguration::new(studio, values))
}

/// The configuration a reference to `studio` takes: `values` completed, when the studio is a
/// configured Part Studio tab (`None` otherwise, or when `studio` is itself a copy).
pub fn for_studio(
    doc: &Document,
    studio: ElementId,
    values: &ConfigValues,
) -> Option<InstanceConfiguration> {
    let el = doc.elements.iter().find(|e| e.id == studio)?;
    if el.configuration.is_empty() || !el.is_studio() {
        return None;
    }
    Some(InstanceConfiguration::new(
        studio,
        el.configuration.complete(values),
    ))
}

/// Makes `c`'s configured copy now (if missing), so a command can look at it before
/// [`refresh_copies`] runs.
pub fn ensure_copy(doc: &mut Document, c: &InstanceConfiguration) -> Result<(), CommandError> {
    let id = c.copy_id();
    if doc.configured.iter().any(|x| x.element.id == id) {
        return Ok(());
    }
    let source = doc
        .elements
        .iter()
        .find(|e| e.id == c.studio && e.is_studio())
        .ok_or_else(|| CommandError::Invalid("no such studio".into()))?;
    if source.configuration.is_empty() {
        return Err(CommandError::Invalid(format!(
            "{} has no configuration",
            source.name
        )));
    }
    let units = doc.units;
    let text = model_text_in(doc, source);
    let element = generate_in(
        source,
        &c.values,
        id,
        &units,
        &assembly_targets::configurations(doc),
    );
    doc.configured.push(ConfiguredStudio {
        studio: c.studio,
        values: c.values.clone(),
        element,
        stamp: stamp(&text, &c.values, &units),
    });
    Ok(())
}

/// `doc` with `c`'s configured copy, for a preview of a reference not made yet (a drawing
/// view's ghost); `None` when `doc` has it already.
pub fn with_copy(doc: &Document, c: &InstanceConfiguration) -> Option<Document> {
    if doc.element(c.copy_id()).is_some() {
        return None;
    }
    let mut d = doc.clone();
    ensure_copy(&mut d, c).ok()?;
    Some(d)
}

/// Another command whose references name `configuration`'s copy (a drawing view placed in a
/// configuration, a Render Studio's model): `element` keeps the configuration
/// ([`Element::configured_sources`]) and the copy is made before the command runs, in one undo
/// step. The command's scope must be `element`'s.
#[derive(Debug, Clone)]
pub struct WithConfiguration<C: Command> {
    pub element: ElementId,
    pub configuration: InstanceConfiguration,
    pub command: C,
}

impl<C: Command> Command for WithConfiguration<C> {
    fn label(&self) -> String {
        self.command.label()
    }
    fn scope(&self) -> Scope {
        self.command.scope()
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        ensure_copy(doc, &self.configuration)?;
        let el = doc
            .element_mut(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        if !el.configured_sources.contains(&self.configuration) {
            el.configured_sources.push(self.configuration.clone());
        }
        self.command.apply(doc)
    }
}

fn set_source_element(source: &mut crate::assembly::InstanceSource, id: ElementId) {
    use crate::assembly::InstanceSource as S;
    match source {
        S::Part { element, .. } | S::Studio { element, .. } | S::Assembly { element } => {
            *element = id
        }
    }
}

/// The assemblies with instances whose configuration is of `studio` (and, given, that row of
/// `input`), by name, once each.
pub fn instances_using(
    doc: &Document,
    studio: ElementId,
    row: Option<(ConfigInputId, ConfigRowId)>,
) -> Vec<String> {
    let mut out = Vec::new();
    for el in &doc.elements {
        let Some(a) = el.assembly_model() else {
            continue;
        };
        for i in &a.instances {
            if let Some(c) = &i.configuration
                && c.studio == studio
                && row.is_none_or(|(input, r)| c.values.get(input) == Some(&InputValue::Row(r)))
                && !out.contains(&el.name)
            {
                out.push(el.name.clone());
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------
// Commands

/// Rewrites `#from` as `#to` in an expression (whole names only).
pub fn rename_in(expr: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(expr.len());
    let mut rest = expr;
    while let Some(i) = rest.find('#') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let end = after
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        if &after[..end] == from {
            out.push('#');
            out.push_str(to);
        } else {
            out.push('#');
            out.push_str(&after[..end]);
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// Every expression of a feature list (feature fields, sketch dimensions, Variables and
/// suppression variables), rewritten by `f`.
fn rewrite_expressions(features: &mut [Feature], f: &dyn Fn(&str) -> String) {
    for feat in features.iter_mut() {
        if let Some(r) = &mut feat.suppress_by {
            r.expr = f(&r.expr);
        }
        match &mut feat.kind {
            FeatureKind::Sketch(sk) => {
                let g = &mut sk.geometry;
                let patterns = g.patterns.values_mut().flat_map(|p| &mut p.expressions);
                let dimensions = g.expressions.iter_mut().map(|(_, e)| e);
                for e in dimensions.chain(patterns.map(|(_, e)| e)) {
                    if e.contains('#') {
                        *e = f(e);
                    }
                }
            }
            FeatureKind::Variable(v) => v.expr = f(&v.expr),
            k => crate::variables::slots(k, &mut |s| {
                if s.expr.contains('#') {
                    *s.expr = f(s.expr);
                }
            }),
        }
    }
}

/// Writes the value of every expression that names `name` in its place (`name` is going
/// away): fields keep their values as numbers, suppression by it is removed, dimensions keep
/// their values. A Variable of that name in the list still defines it for the features below
/// it, so those keep their expressions (only the ones above it, which it can't reach, are
/// baked).
fn bake_name(features: &mut [Feature], name: &str) {
    for feat in features.iter_mut() {
        if matches!(&feat.kind, FeatureKind::Variable(v) if v.name == name) {
            break;
        }
        if feat.suppress_by.as_ref().is_some_and(|r| {
            cadrs_sketch::units::variable_names(&r.expr)
                .iter()
                .any(|n| n == name)
        }) {
            feat.suppress_by = None;
        }
        match &mut feat.kind {
            FeatureKind::Sketch(sk) => {
                let names = |e: &str| {
                    cadrs_sketch::units::variable_names(e)
                        .iter()
                        .any(|n| n == name)
                };
                sk.geometry.expressions.retain(|(_, e)| !names(e));
                for p in sk.geometry.patterns.values_mut() {
                    p.expressions.retain(|(_, e)| !names(e));
                }
            }
            FeatureKind::Variable(v) => {
                if cadrs_sketch::units::variable_names(&v.expr)
                    .iter()
                    .any(|n| n == name)
                {
                    v.expr = v.kind.literal(v.value);
                }
            }
            k => crate::variables::slots(k, &mut |s| {
                if cadrs_sketch::units::variable_names(s.expr)
                    .iter()
                    .any(|n| n == name)
                {
                    *s.expr = VariableKind::of(s.quantity).literal(*s.value);
                }
            }),
        }
    }
}

/// Replaces a Part Studio's configuration (its inputs, rows and table: the Configuration
/// panel's and the node's edits), then shows its active configuration (kept where it still
/// exists). The expressions follow: a parameter configured anew reads its column's `#name`
/// (a column without a name is given one), a column or input renamed is renamed wherever it is
/// read, and one removed leaves what read it the value it shows.
#[derive(Debug, Clone)]
pub struct EditConfiguration {
    pub element: ElementId,
    pub configuration: Configuration,
    /// The undo label ("Add configuration input", "Edit configuration table").
    pub label: String,
}

impl Command for EditConfiguration {
    fn label(&self) -> String {
        self.label.clone()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn also(&self, doc: &Document) -> Vec<ElementId> {
        interface::overruled_assemblies(doc, self.element, &self.configuration)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let el = doc
            .element(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        if !el.is_studio() {
            return Err(CommandError::Invalid("configurations need a studio".into()));
        }
        let taken = taken_names(el);
        let old = el.configuration.clone();
        let mut configuration = self.configuration.clone();
        configuration.tidy_presets();
        // Columns without a name: named after their parameter.
        for k in 0..configuration.inputs.len() {
            for j in 0..configuration.inputs[k].params.len() {
                let p = &configuration.inputs[k].params[j];
                if p.name.is_empty() && !p.target.is_text() {
                    let label = label_in(&p.target, doc, el, &|_| String::new());
                    let name = configuration.fresh_name(&label, &taken);
                    configuration.inputs[k].params[j].name = name;
                }
            }
        }
        forget_removed(&mut configuration);
        if let Some(p) = configuration.problem_in(&doc.units) {
            return Err(CommandError::Invalid(p));
        }
        if let Some(p) = limits_broken(doc, self.element, &configuration)
            .or_else(|| interface::closes_a_driven_input(doc, el, &configuration))
        {
            return Err(CommandError::Invalid(p));
        }
        if let Some(n) = configuration.names().iter().find(|n| taken.contains(n)) {
            return Err(CommandError::Invalid(format!("#{n} is already a variable")));
        }
        check_properties(&mut configuration, &doc.properties)?;
        keep_materials(&mut configuration, &doc.material_libraries, el.part_props())
            .map_err(CommandError::Invalid)?;
        for input in &configuration.inputs {
            for p in &input.params {
                if let Some(id) = p.target.feature()
                    && !el.features().iter().any(|f| f.id == id)
                {
                    return Err(CommandError::Invalid(format!(
                        "{}: a configured feature is not in the Part Studio",
                        input.name
                    )));
                }
                if !assembly_targets::exists(&p.target, &el.assembly) {
                    return Err(CommandError::Invalid(format!(
                        "{}: a configured instance or mate is not in the studio",
                        input.name
                    )));
                }
            }
        }
        let child = |target: &ParamTarget| match target {
            ParamTarget::InstanceInput { instance, .. } => el
                .assembly
                .instance(*instance)
                .and_then(|i| assembly_targets::source_configuration(doc, i))
                .cloned(),
            _ => None,
        };
        // The instances' studios' configurations, for a removed column's value.
        let children: Vec<(ParamTarget, Configuration)> = old
            .inputs
            .iter()
            .flat_map(|i| i.params.iter())
            .filter_map(|p| Some((p.target.clone(), child(&p.target)?)))
            .collect();
        // Cells typed in the workspace's units, kept with their units.
        let units = doc.units;
        let features = el.features().to_vec();
        for input in &mut configuration.inputs {
            for p in &mut input.params {
                let q = p.target.quantity(&features).or(match p.target {
                    ParamTarget::Free { kind } if kind != ColumnKind::Boolean => {
                        Some(kind.quantity())
                    }
                    _ => None,
                });
                for v in &mut p.values {
                    *v = normalize(v, q, &units);
                }
            }
        }
        let el = doc
            .element_mut(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        let (mut no_features, mut no_suppressed) = (Vec::new(), Vec::new());
        let Element { kind, assembly, .. } = el;
        let (features, suppressed) = match kind {
            ElementKind::PartStudio {
                features,
                suppressed,
                ..
            } => (features, suppressed),
            _ => (&mut no_features, &mut no_suppressed),
        };
        // Renamed: inputs by id, columns by target (a Free column keeps its name; renaming one
        // is [`RenameConfigName`]).
        let mut renames: Vec<(String, String)> = Vec::new();
        for i in &configuration.inputs {
            if let Some(o) = old.input(i.id)
                && o.defines_variable()
                && i.defines_variable()
                && o.name != i.name
            {
                renames.push((o.name.clone(), i.name.clone()));
            }
            for p in i.params.iter().filter(|p| p.binds()) {
                if let Some((_, op)) = old.param(&p.target)
                    && op.binds()
                    && op.name != p.name
                    && !matches!(p.target, ParamTarget::Free { .. })
                {
                    renames.push((op.name.clone(), p.name.clone()));
                }
            }
        }
        for (from, to) in &renames {
            rewrite_expressions(features, &|e| rename_in(e, from, to));
            assembly_targets::rewrite_expressions(assembly, &|e| rename_in(e, from, to));
        }
        // Gone: what read them keeps the value it shows.
        let now_names = configuration.names();
        for i in &old.inputs {
            let row = i.row_of(old.active.get(i.id));
            if i.defines_variable()
                && !now_names.contains(&i.name)
                && !renames.iter().any(|(f, _)| *f == i.name)
            {
                bake_name(features, &i.name);
                assembly_targets::bake_name(assembly, &i.name);
            }
            for p in i.params.iter().filter(|p| p.binds()) {
                let kept = configuration.param(&p.target).is_some()
                    && !matches!(p.target, ParamTarget::Free { .. })
                    || now_names.contains(&p.name);
                if kept {
                    continue;
                }
                if let Some(v) = p.values.get(row) {
                    if p.target.of_assembly() {
                        let child = children
                            .iter()
                            .find(|(t, _)| *t == p.target)
                            .map(|(_, c)| c);
                        assembly_targets::unbind(&p.target, v, child, assembly, &units);
                    } else if p.target.feature().is_some() {
                        unbind(&p.target, v, features, suppressed, &units);
                    }
                }
                bake_name(features, &p.name);
                assembly_targets::bake_name(assembly, &p.name);
            }
        }
        // New: the parameters read their columns.
        for i in &configuration.inputs {
            for p in i.params.iter().filter(|p| p.binds()) {
                if p.target.of_assembly() {
                    if !assembly_targets::is_bound(&p.target, &p.name, assembly) {
                        assembly_targets::bind(&p.target, &p.name, assembly);
                    }
                } else if !is_bound(&p.target, &p.name, features) {
                    bind(&p.target, &p.name, features, suppressed);
                }
            }
        }
        let active = configuration.active.clone();
        el.configuration = configuration;
        activate(doc, self.element, &active)
    }
}

/// Checks the configured properties' cells and writes them as they are kept: a property that
/// can be configured, a custom one defined in the document with values of its kind (a
/// Boolean's "yes" kept as "true"), text trimmed.
fn check_properties(
    cfg: &mut Configuration,
    settings: &PropertySettings,
) -> Result<(), CommandError> {
    for input in &mut cfg.inputs {
        for p in &mut input.params {
            let (key, own) = match p.target {
                ParamTarget::Property { key, .. } => (key, false),
                ParamTarget::AssemblyProperty { key } => (key, true),
                _ => continue,
            };
            let can = if own {
                key.is_configurable() && key != PropertyKey::Name
            } else {
                key.is_part_configurable()
            };
            if !can {
                return Err(CommandError::Invalid(format!(
                    "{}: {} can't be configured",
                    input.name,
                    key.label(settings)
                )));
            }
            for v in &mut p.values {
                let CellValue::Expr(t) = v else {
                    return Err(CommandError::Invalid(format!(
                        "{}: a property's value is text",
                        input.name
                    )));
                };
                *t = match key {
                    PropertyKey::Custom(id) => settings
                        .definition(id)
                        .ok_or_else(|| CommandError::Invalid("no such property".into()))?
                        .kind
                        .check(t)
                        .map_err(|e| {
                            CommandError::Invalid(format!("{}: {e}", key.label(settings)))
                        })?,
                    PropertyKey::Appearance if !t.trim().is_empty() => {
                        crate::appearance::Appearance::from_text(t)
                            .map(|a| a.text())
                            .ok_or_else(|| {
                                CommandError::Invalid(format!(
                                    "{}: {t} is not a colour (#RRGGBB, optionally its opacity: #RRGGBB 50%)",
                                    input.name
                                ))
                            })?
                    }
                    _ => t.trim().to_string(),
                };
            }
        }
    }
    Ok(())
}

/// Renames an input's or a column's `#name` (whatever its target), wherever it is read.
#[derive(Debug, Clone)]
pub struct RenameConfigName {
    pub element: ElementId,
    pub from: String,
    pub to: String,
}

impl Command for RenameConfigName {
    fn label(&self) -> String {
        format!("Rename #{} to #{}", self.from, self.to)
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let el = doc
            .element_mut(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        let taken = taken_names(el);
        if let Some(p) = el
            .configuration
            .name_problem(&self.to, Some(&self.from), &taken)
        {
            return Err(CommandError::Invalid(p));
        }
        let mut found = false;
        for i in &mut el.configuration.inputs {
            if i.defines_variable() && i.name == self.from {
                i.name = self.to.clone();
                found = true;
            }
            for p in &mut i.params {
                if p.binds() && p.name == self.from {
                    p.name = self.to.clone();
                    found = true;
                }
            }
        }
        if !found {
            return Err(CommandError::Invalid(format!(
                "no #{} in the configuration",
                self.from
            )));
        }
        if let Some(fs) = el.features_mut() {
            rewrite_expressions(fs, &|e| rename_in(e, &self.from, &self.to));
        }
        assembly_targets::rewrite_expressions(&mut el.assembly, &|e| {
            rename_in(e, &self.from, &self.to)
        });
        crate::commands::refresh_studio(doc, self.element);
        refresh_assembly(doc, self.element, false);
        Ok(())
    }
}

/// Drops the rules that name a removed input, and removed rows from the rules that keep a
/// List to some.
fn forget_removed(c: &mut Configuration) {
    let inputs = c.inputs.clone();
    let has = |id: ConfigInputId| inputs.iter().any(|i| i.id == id);
    c.rules.retain_mut(|r| {
        if r.when.as_ref().is_some_and(|w| !has(w.input)) || !has(r.then.input()) {
            return false;
        }
        if let Effect::Rows { input, rows } = &mut r.then
            && let Some(InputKind::List { rows: all, .. }) =
                inputs.iter().find(|i| i.id == *input).map(|i| &i.kind)
        {
            rows.retain(|x| all.iter().any(|a| a.id == *x));
            return !rows.is_empty();
        }
        true
    });
}

/// Why new limits can't be set: the configuration shown, or an assembly instance's, has a
/// value they refuse.
fn limits_broken(doc: &Document, studio: ElementId, c: &Configuration) -> Option<String> {
    let instances = doc
        .elements
        .iter()
        .filter_map(|e| Some((e, e.assembly_model()?)))
        .flat_map(|(e, a)| a.instances.iter().map(move |i| (e, i)))
        .filter_map(|(e, i)| {
            let ic = i.configuration.as_ref()?;
            // (One that follows a preset takes its new values.)
            let values = ic
                .preset
                .filter(|p| !p.modified)
                .and_then(|p| c.preset(p.id))
                .map_or(&ic.values, |p| &p.values);
            (ic.studio == studio).then_some((Some(e.name.as_str()), values))
        });
    for (place, values) in std::iter::once((None, &c.active)).chain(instances) {
        if let Some(e) = c.rule_problem(values) {
            return Some(match place {
                None => format!("{e} in the configuration shown"),
                Some(a) => format!("{e} in an instance in {a}"),
            });
        }
        for input in &c.inputs {
            let Some(v) = values.get(input.id) else {
                continue;
            };
            if let Err(e) = input.check_value_in(v, Some(&doc.units)) {
                return Some(match place {
                    None => format!("{e} in the configuration shown"),
                    Some(a) => format!("{e} in an instance in {a}"),
                });
            }
        }
    }
    None
}

/// Picks the configuration a Part Studio shows.
#[derive(Debug, Clone)]
pub struct SetActiveConfiguration {
    pub element: ElementId,
    pub values: ConfigValues,
}

impl Command for SetActiveConfiguration {
    fn label(&self) -> String {
        "Change configuration".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let el = doc
            .element(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        let mut values = el.configuration.active.clone();
        for (id, v) in &self.values.0 {
            let input = el
                .configuration
                .input(*id)
                .ok_or_else(|| CommandError::Invalid("no such configuration input".into()))?;
            let v = input.admit(v, &doc.units).map_err(CommandError::Invalid)?;
            values.set(*id, v);
        }
        if let Some(p) = el.configuration.rule_problem(&values) {
            return Err(CommandError::Invalid(p));
        }
        activate(doc, self.element, &values)
    }
}

/// Adds a configured parameter to an input (a column of its table), each row starting with
/// the parameter's value now; the parameter then reads the column's `#name` (`name`, or one made
/// from the parameter's label).
#[derive(Debug, Clone)]
pub struct ConfigureParameter {
    pub element: ElementId,
    pub input: ConfigInputId,
    pub target: ParamTarget,
    pub name: Option<String>,
}

impl Command for ConfigureParameter {
    fn label(&self) -> String {
        "Configure parameter".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let el = doc
            .element(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        if !el.is_studio() {
            return Err(CommandError::Invalid("configurations need a studio".into()));
        }
        let target = match &self.target {
            ParamTarget::FolderSuppressed { folder, .. } => {
                let features = folder_members(el.folders(), *folder);
                if features.is_empty() {
                    return Err(CommandError::Invalid("the folder has no features".into()));
                }
                ParamTarget::FolderSuppressed {
                    folder: *folder,
                    features,
                }
            }
            t => t.clone(),
        };
        let this = ConfigureParameter {
            target,
            ..self.clone()
        };
        this.apply_normalized(doc)
    }
}

impl ConfigureParameter {
    fn apply_normalized(&self, doc: &mut Document) -> Result<(), CommandError> {
        let el = doc
            .element(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        let folder = |t: &ParamTarget| match t {
            ParamTarget::FolderSuppressed { folder, .. } => Some(*folder),
            _ => None,
        };
        // (A plain output is a variable of its own: there are as many as are added.)
        if !matches!(self.target, ParamTarget::Free { .. })
            && (el.configuration.param(&self.target).is_some()
                || folder(&self.target).is_some_and(|id| {
                    el.configuration
                        .inputs
                        .iter()
                        .flat_map(|i| &i.params)
                        .any(|p| folder(&p.target) == Some(id))
                }))
        {
            return Err(CommandError::Invalid(
                "the parameter is already configured".into(),
            ));
        }
        if match self.target {
            ParamTarget::Property { key, .. } => !key.is_part_configurable(),
            ParamTarget::AssemblyProperty { key } => {
                !key.is_configurable() || key == PropertyKey::Name
            }
            _ => false,
        } {
            return Err(CommandError::Invalid(
                "the property can't be configured".into(),
            ));
        }
        let now = match &self.target {
            ParamTarget::Free {
                kind: ColumnKind::Boolean,
            } => CellValue::Bool(false),
            ParamTarget::Free { kind } => CellValue::Expr(plain(0.0, kind.quantity())),
            t => current_in(t, doc, el)
                .ok_or_else(|| CommandError::Invalid("no such parameter".into()))?,
        };
        let taken = taken_names(el);
        let name = if self.target.is_text() {
            String::new()
        } else {
            match &self.name {
                Some(n) => {
                    if let Some(p) = el.configuration.name_problem(n, None, &taken) {
                        return Err(CommandError::Invalid(p));
                    }
                    n.clone()
                }
                None => {
                    let label = label_in(&self.target, doc, el, &|_| String::new());
                    el.configuration.fresh_name(&label, &taken)
                }
            }
        };
        let el = doc
            .element_mut(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        let input = el
            .configuration
            .input_mut(self.input)
            .ok_or_else(|| CommandError::Invalid("no such configuration input".into()))?;
        if matches!(input.kind, InputKind::Value { .. }) {
            return Err(CommandError::Invalid(format!(
                "{}: a value has no table; configure with a List or a Checkbox",
                input.name
            )));
        }
        let n = input.row_count();
        input.params.push(ConfiguredParam {
            target: self.target.clone(),
            values: vec![now; n],
            name: name.clone(),
        });
        let parts = el.part_props().to_vec();
        keep_materials(&mut el.configuration, &[], &parts).map_err(CommandError::Invalid)?;
        if !name.is_empty() && self.target.of_assembly() {
            assembly_targets::bind(&self.target, &name, &mut el.assembly);
        } else if !name.is_empty()
            && let ElementKind::PartStudio {
                features,
                suppressed,
                ..
            } = &mut el.kind
        {
            bind(&self.target, &name, features, suppressed);
        }
        crate::commands::refresh_studio(doc, self.element);
        refresh_assembly(doc, self.element, false);
        Ok(())
    }
}

/// Removes a configured parameter (the feature keeps the value it has now; other expressions
/// that read the column keep theirs as numbers).
#[derive(Debug, Clone)]
pub struct UnconfigureParameter {
    pub element: ElementId,
    pub target: ParamTarget,
}

impl Command for UnconfigureParameter {
    fn label(&self) -> String {
        "Remove configured parameter".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let units = doc.units;
        let child = match &self.target {
            ParamTarget::InstanceInput { instance, .. } => doc
                .element(self.element)
                .and_then(|e| e.assembly.instance(*instance))
                .and_then(|i| assembly_targets::source_configuration(doc, i))
                .cloned(),
            _ => None,
        };
        let el = doc
            .element_mut(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        let active = el.configuration.active.clone();
        let mut gone: Vec<(ConfiguredParam, usize)> = Vec::new();
        for i in &mut el.configuration.inputs {
            let row = i.row_of(active.get(i.id));
            let (out, keep): (Vec<_>, Vec<_>) =
                i.params.drain(..).partition(|p| p.target == self.target);
            i.params = keep;
            gone.extend(out.into_iter().map(|p| (p, row)));
        }
        if gone.is_empty() {
            return Err(CommandError::Invalid(
                "the parameter is not configured".into(),
            ));
        }
        let (mut no_features, mut no_suppressed) = (Vec::new(), Vec::new());
        let Element { kind, assembly, .. } = el;
        let (features, suppressed) = match kind {
            ElementKind::PartStudio {
                features,
                suppressed,
                ..
            } => (features, suppressed),
            _ => (&mut no_features, &mut no_suppressed),
        };
        for (p, row) in gone {
            if let Some(v) = p.values.get(row) {
                if p.target.of_assembly() {
                    assembly_targets::unbind(&p.target, v, child.as_ref(), assembly, &units);
                } else {
                    unbind(&p.target, v, features, suppressed, &units);
                }
            }
            if p.binds() {
                bake_name(features, &p.name);
                assembly_targets::bake_name(assembly, &p.name);
            }
        }
        crate::commands::refresh_studio(doc, self.element);
        refresh_assembly(doc, self.element, false);
        Ok(())
    }
}

/// Sets the configuration of assembly instances of a configured Part Studio (`None`: the
/// studio's own active configuration as it is, unconfigured).
#[derive(Debug, Clone)]
pub struct SetInstanceConfiguration {
    pub assembly: ElementId,
    pub instances: Vec<InstanceId>,
    pub values: Option<ConfigValues>,
}

impl Command for SetInstanceConfiguration {
    fn label(&self) -> String {
        "Change instance configuration".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.assembly)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let studios: Vec<(InstanceId, ElementId)> = {
            let a = doc
                .element(self.assembly)
                .and_then(|e| e.assembly_model())
                .ok_or(CommandError::ElementNotFound(self.assembly))?;
            self.instances
                .iter()
                .map(|id| {
                    let i = a
                        .instance(*id)
                        .filter(|i| !i.own)
                        .ok_or_else(|| CommandError::Invalid("no such instance".into()))?;
                    let studio = i
                        .configuration
                        .as_ref()
                        .map(|c| c.studio)
                        .unwrap_or_else(|| i.source.element());
                    Ok((*id, studio))
                })
                .collect::<Result<_, CommandError>>()?
        };
        let mut set: Vec<(InstanceId, Option<InstanceConfiguration>, ElementId)> = Vec::new();
        for (id, studio) in studios {
            let el = doc
                .elements
                .iter()
                .find(|e| e.id == studio)
                .ok_or_else(|| {
                    CommandError::Invalid("the instance's Part Studio is not a tab here".into())
                })?;
            if el.configuration.is_empty() {
                return Err(CommandError::Invalid(format!(
                    "{} has no configuration",
                    el.name
                )));
            }
            let c = match &self.values {
                Some(v) => {
                    let now = doc
                        .element(self.assembly)
                        .and_then(|e| e.assembly_model()?.instance(id)?.configuration.as_ref())
                        .map_or(&el.configuration.active, |c| &c.values);
                    let values = el
                        .configuration
                        .check_choice(&own_presets(doc, studio), &[now], v, &doc.units)
                        .map_err(CommandError::Invalid)?;
                    Some(InstanceConfiguration::new(studio, values))
                }
                None if el.configuration.offer == Offer::PresetsOnly => {
                    return Err(CommandError::Invalid(format!(
                        "{}: only its presets can be picked",
                        el.name
                    )));
                }
                None => None,
            };
            set.push((id, c, studio));
        }
        let a = doc
            .element_mut(self.assembly)
            .and_then(|e| e.assembly_model_mut())
            .ok_or(CommandError::ElementNotFound(self.assembly))?;
        let had = a.instances.iter().any(|i| i.configuration.is_some());
        for (id, c, studio) in set {
            if let Some(i) = a.instance_mut(id) {
                set_source_element(
                    &mut i.source,
                    c.as_ref().map_or(studio, InstanceConfiguration::copy_id),
                );
                i.configuration = c;
            }
        }
        show_bom_column(a, had);
        Ok(())
    }
}

/// Shows the BOM's Configuration column (after Name) when an assembly gets its first
/// configured instance (`had`: it had one before); a column removed afterwards stays removed.
pub fn show_bom_column(asm: &mut crate::assembly::Assembly, had: bool) {
    use crate::assembly::bom::BomColumn;
    let col = BomColumn::Property(PropertyKey::Configuration);
    if had
        || !asm.instances.iter().any(|i| i.configuration.is_some())
        || asm.bom.columns.contains(&col)
    {
        return;
    }
    let at = asm
        .bom
        .columns
        .iter()
        .position(|c| *c == BomColumn::Property(PropertyKey::Name))
        .map_or(asm.bom.columns.len(), |i| i + 1);
    asm.bom.columns.insert(at, col);
}

/// The Part Studio tab an element is (itself), or is a configured copy of.
pub fn tab_of(doc: &Document, element: ElementId) -> ElementId {
    doc.configured
        .iter()
        .find(|c| c.element.id == element)
        .map_or(element, |c| c.studio)
}

// ---------------------------------------------------------------------------------------------
// The node view's wires: any field, dimension or suppression reading an expression

/// A feature's fields the node view can wire: (label, quantity, expression). None for a
/// sketch (its dimensions: [`dimension_slots`]) or a Variable.
pub fn parameter_slots(f: &Feature) -> Vec<(&'static str, Quantity, String)> {
    let mut out = Vec::new();
    if matches!(f.kind, FeatureKind::Sketch(_) | FeatureKind::Variable(_)) {
        return out;
    }
    let mut k = f.kind.clone();
    crate::variables::slots(&mut k, &mut |s| {
        out.push((s.label, s.quantity, s.expr.clone()));
    });
    out
}

/// Wires a feature's field to an expression (the node view's wire from an input or column:
/// `#length`).
#[derive(Debug, Clone)]
pub struct ConnectParameter {
    pub element: ElementId,
    pub feature: FeatureId,
    /// The field's label, as [`crate::variables::slots`] names it ("Depth").
    pub slot: String,
    pub expr: String,
}

impl Command for ConnectParameter {
    fn label(&self) -> String {
        format!("Set {} to {}", self.slot, self.expr)
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        set_slot(doc, self.element, self.feature, &self.slot, |s| {
            *s.expr = self.expr.clone();
        })
    }
}

/// A sketch dimension the node view can drive (a driving one, not a reference): `D1`, `D2`, …
/// in the sketch's order (as the configuration table names them), what it measures, its value
/// and the expression it holds, if any (`#input1`).
#[derive(Debug, Clone, PartialEq)]
pub struct DimensionSlot {
    pub id: cadrs_sketch::DimensionId,
    pub label: String,
    pub quantity: Quantity,
    pub value: f64,
    pub expr: Option<String>,
}

impl DimensionSlot {
    /// Whether an expression naming a variable drives it.
    pub fn is_driven(&self) -> bool {
        self.expr.as_deref().is_some_and(|e| e.contains('#'))
    }
}

/// A sketch's driving dimensions ([`DimensionSlot`]); none for another feature.
pub fn dimension_slots(f: &Feature) -> Vec<DimensionSlot> {
    let Some(sk) = f.sketch() else {
        return Vec::new();
    };
    let g = &sk.geometry;
    g.dimensions
        .iter()
        .enumerate()
        .filter(|(_, (_, d))| !d.driven)
        .map(|(k, (id, d))| DimensionSlot {
            id,
            label: format!("D{}", k + 1),
            quantity: d.kind.quantity(),
            value: d.value,
            expr: g
                .expressions
                .iter()
                .find(|(e, _)| *e == id)
                .map(|(_, x)| x.clone()),
        })
        .collect()
}

/// Drives a sketch dimension with an expression (the node view's wire from an input into the
/// sketch: `#input1`); the variables' refresh sets its value and solves the sketch.
#[derive(Debug, Clone)]
pub struct ConnectDimension {
    pub element: ElementId,
    pub feature: FeatureId,
    pub dimension: cadrs_sketch::DimensionId,
    pub expr: String,
}

impl Command for ConnectDimension {
    fn label(&self) -> String {
        format!("Drive a dimension with {}", self.expr)
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        crate::commands::EditSketch {
            element: self.element,
            feature: self.feature,
            op: cadrs_sketch::SketchOp::SetDimensionExpr {
                id: self.dimension,
                expr: Some(self.expr.clone()),
            },
        }
        .apply(doc)
    }
}

/// Stops driving a sketch dimension: it keeps the value it has (a configured one is
/// unconfigured, [`UnconfigureParameter`]).
#[derive(Debug, Clone)]
pub struct DisconnectDimension {
    pub element: ElementId,
    pub feature: FeatureId,
    pub dimension: cadrs_sketch::DimensionId,
}

impl Command for DisconnectDimension {
    fn label(&self) -> String {
        "Stop driving a dimension".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let target = ParamTarget::Dimension {
            feature: self.feature,
            dimension: self.dimension,
        };
        if doc
            .element(self.element)
            .is_some_and(|e| e.configuration.param(&target).is_some())
        {
            return UnconfigureParameter {
                element: self.element,
                target,
            }
            .apply(doc);
        }
        crate::commands::EditSketch {
            element: self.element,
            feature: self.feature,
            op: cadrs_sketch::SketchOp::SetDimensionExpr {
                id: self.dimension,
                expr: None,
            },
        }
        .apply(doc)
    }
}

/// Unwires a feature's field: its expression becomes its current value (a configured field is
/// unconfigured, [`UnconfigureParameter`]).
#[derive(Debug, Clone)]
pub struct DisconnectParameter {
    pub element: ElementId,
    pub feature: FeatureId,
    pub slot: String,
}

impl Command for DisconnectParameter {
    fn label(&self) -> String {
        format!("Disconnect {}", self.slot)
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let target = ParamTarget::Field {
            feature: self.feature,
            label: self.slot.clone(),
            occurrence: 0,
        };
        if doc
            .element(self.element)
            .is_some_and(|e| e.configuration.param(&target).is_some())
        {
            return UnconfigureParameter {
                element: self.element,
                target,
            }
            .apply(doc);
        }
        set_slot(doc, self.element, self.feature, &self.slot, |s| {
            *s.expr = VariableKind::of(s.quantity).literal(*s.value);
        })
    }
}

fn set_slot(
    doc: &mut Document,
    element: ElementId,
    feature: FeatureId,
    slot: &str,
    f: impl FnOnce(crate::variables::Slot<'_>),
) -> Result<(), CommandError> {
    let el = doc
        .element_mut(element)
        .ok_or(CommandError::ElementNotFound(element))?;
    let feat = el
        .features_mut()
        .and_then(|fs| fs.iter_mut().find(|x| x.id == feature))
        .ok_or_else(|| CommandError::Invalid("no such feature".into()))?;
    with_slot(&mut feat.kind, slot, 0, f)
        .ok_or_else(|| CommandError::Invalid(format!("no field {slot}")))?;
    crate::commands::refresh_studio(doc, element);
    Ok(())
}

/// Moves nodes of the node view (and the Configuration and Parts nodes).
#[derive(Debug, Clone)]
pub struct MoveGraphNodes {
    pub element: ElementId,
    pub positions: Vec<(FeatureId, [f32; 2])>,
    /// Input nodes moved.
    pub inputs: Vec<(ConfigInputId, [f32; 2])>,
    pub parts_node: Option<[f32; 2]>,
    /// Instances' and mates' nodes moved.
    pub instances: Vec<(InstanceId, [f32; 2])>,
    pub mates: Vec<(crate::assembly::mate::MateId, [f32; 2])>,
}

impl Command for MoveGraphNodes {
    fn label(&self) -> String {
        "Move nodes".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let layout = doc
            .element_mut(self.element)
            .and_then(|e| e.node_layout_mut())
            .ok_or(CommandError::ElementNotFound(self.element))?;
        for (f, p) in &self.positions {
            layout.positions.insert(*f, *p);
        }
        for (i, p) in &self.inputs {
            layout.inputs.insert(*i, *p);
        }
        if let Some(p) = self.parts_node {
            layout.parts_node = Some(p);
        }
        for (i, p) in &self.instances {
            layout.instances.insert(*i, *p);
        }
        for (m, p) in &self.mates {
            layout.mates.insert(*m, *p);
        }
        Ok(())
    }
}

/// Forgets where the nodes were put (Auto arrange lays them out again).
#[derive(Debug, Clone)]
pub struct ResetNodeLayout {
    pub element: ElementId,
}

impl Command for ResetNodeLayout {
    fn label(&self) -> String {
        "Arrange nodes".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let layout = doc
            .element_mut(self.element)
            .and_then(|e| e.node_layout_mut())
            .ok_or(CommandError::ElementNotFound(self.element))?;
        layout.positions.clear();
        layout.inputs_node = None;
        layout.inputs.clear();
        layout.parts_node = None;
        layout.instances.clear();
        layout.mates.clear();
        Ok(())
    }
}

/// Collapses or expands a node.
#[derive(Debug, Clone)]
pub struct SetNodeCollapsed {
    pub element: ElementId,
    pub feature: FeatureId,
    pub collapsed: bool,
}

impl Command for SetNodeCollapsed {
    fn label(&self) -> String {
        if self.collapsed {
            "Collapse node".into()
        } else {
            "Expand node".into()
        }
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let layout = doc
            .element_mut(self.element)
            .and_then(|e| e.node_layout_mut())
            .ok_or(CommandError::ElementNotFound(self.element))?;
        if self.collapsed {
            layout.collapsed.insert(self.feature);
        } else {
            layout.collapsed.remove(&self.feature);
        }
        Ok(())
    }
}

/// Opens or closes an instance's node: open, it is the box of the nodes of the studio the
/// instance comes from.
#[derive(Debug, Clone)]
pub struct SetStudioNodeExpanded {
    pub element: ElementId,
    pub instance: InstanceId,
    pub expanded: bool,
}

impl Command for SetStudioNodeExpanded {
    fn label(&self) -> String {
        if self.expanded {
            "Expand node".into()
        } else {
            "Collapse node".into()
        }
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let layout = doc
            .element_mut(self.element)
            .and_then(|e| e.node_layout_mut())
            .ok_or(CommandError::ElementNotFound(self.element))?;
        if self.expanded {
            layout.expanded.insert(self.instance);
        } else {
            layout.expanded.remove(&self.instance);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
