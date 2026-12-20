//! What a configured studio offers those who use it: which inputs they see and may set
//! ([`Access`]), whether they pick from its presets, type their own values or both ([`Offer`]),
//! and the presets ([`Preset`]: a value for every input under one name, "V8 5.0 NA").
//!
//! - **The author** (in the studio's own tab) sets any input to anything its limits allow.
//! - **Those who use it** (an assembly's instance, a drawing view, a Derived feature, a Render
//!   Studio, a CAM setup) change a [`Choice`] through [`Configuration::change`], which holds
//!   them to the access and the offer. A value they can't set comes from the preset picked, or
//!   stays as it was: one chosen before the author closed an input is kept.
//! - **An instance remembers its preset** ([`ChosenPreset`]). Unmodified, it follows the preset
//!   when that changes ([`follow_presets`]); modified, or with the preset deleted, it keeps its
//!   values.
//! - **Own presets** ([`OwnPreset`]) are saved in the document that uses the studio, never in
//!   the studio.
//!
//! Private is not secret: a studio placed from another document is copied whole into it.

use cadrs_sketch::units::Units;
use serde::{Deserialize, Serialize};

use super::{
    CellValue, ConfigInput, ConfigValues, Configuration, ConnectValue, EditConfiguration,
    InputKind, InputValue, InstanceConfiguration, ParamTarget, Resolved, ValueKind, activate,
    set_source_element, show_bom_column, taken_names,
};
use crate::assembly::{Instance, InstanceId};
use crate::command::{Command, CommandError, Scope};
use crate::document::{Document, Element};
use crate::ids::{ConfigInputId, ElementId, PresetId};

/// Who sees and sets an input, as Rust's visibility does for a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Access {
    /// Anyone who uses the studio sets it (`pub`).
    #[default]
    Public,
    /// Set within this document only (`pub(crate)`).
    Document,
    /// Shown, not set: its value is the preset's, or its default.
    ReadOnly,
    /// The studio's own: neither shown nor set.
    Private,
}

impl Access {
    pub const ALL: [Access; 4] = [
        Access::Public,
        Access::Document,
        Access::ReadOnly,
        Access::Private,
    ];

    pub fn is_public(&self) -> bool {
        *self == Access::Public
    }

    /// Whether those who use the studio in its own document set it.
    pub fn settable(self) -> bool {
        matches!(self, Access::Public | Access::Document)
    }

    pub fn visible(self) -> bool {
        self != Access::Private
    }

    /// Its name in the MCP tools.
    pub fn key(self) -> &'static str {
        match self {
            Access::Public => "public",
            Access::Document => "document",
            Access::ReadOnly => "read_only",
            Access::Private => "private",
        }
    }
}

/// What those who use the studio choose from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Offer {
    /// A preset, its values then changed, or values alone.
    #[default]
    PresetsAndValues,
    /// One of the presets as it is.
    PresetsOnly,
    /// Values alone: the presets are the author's.
    ValuesOnly,
}

impl Offer {
    pub const ALL: [Offer; 3] = [
        Offer::PresetsAndValues,
        Offer::PresetsOnly,
        Offer::ValuesOnly,
    ];

    pub fn is_default(&self) -> bool {
        *self == Offer::default()
    }

    /// Its name in the MCP tools.
    pub fn key(self) -> &'static str {
        match self {
            Offer::PresetsAndValues => "presets_and_values",
            Offer::PresetsOnly => "presets_only",
            Offer::ValuesOnly => "values_only",
        }
    }
}

/// A named combination of the inputs' values. An input it has no value for (one added later)
/// takes its default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub id: PresetId,
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub values: ConfigValues,
}

impl Preset {
    pub fn new(name: impl Into<String>, values: ConfigValues) -> Self {
        Self {
            id: PresetId::new(),
            name: name.into(),
            description: String::new(),
            values,
        }
    }
}

/// A preset of `studio`'s saved by someone who uses it, in their document
/// ([`Document::own_presets`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OwnPreset {
    pub studio: ElementId,
    pub preset: Preset,
}

/// The preset a choice started from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChosenPreset {
    pub id: PresetId,
    /// A value was changed since: it no longer follows the preset.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub modified: bool,
}

/// The configuration someone using the studio has chosen.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Choice {
    pub values: ConfigValues,
    pub preset: Option<ChosenPreset>,
}

impl From<ConfigValues> for Choice {
    fn from(values: ConfigValues) -> Self {
        Self {
            values,
            preset: None,
        }
    }
}

/// One change of a [`Choice`].
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigChange {
    Preset(PresetId),
    Input(ConfigInputId, InputValue),
    /// What it starts from ([`Configuration::starting`]).
    Reset,
}

impl Configuration {
    pub fn preset(&self, id: PresetId) -> Option<&Preset> {
        self.presets.iter().find(|p| p.id == id)
    }

    pub fn preset_mut(&mut self, id: PresetId) -> Option<&mut Preset> {
        self.presets.iter_mut().find(|p| p.id == id)
    }

    /// Whether those who use it may save presets of their own.
    pub fn takes_own_presets(&self) -> bool {
        self.offer != Offer::PresetsOnly && !self.no_own_presets
    }

    /// The presets those who use it pick from.
    pub fn offered_presets(&self) -> &[Preset] {
        if self.offer == Offer::ValuesOnly {
            &[]
        } else {
            &self.presets
        }
    }

    /// Whether those who use it set `input` themselves.
    pub fn sets(&self, input: &ConfigInput) -> bool {
        self.offer != Offer::PresetsOnly && input.access.settable()
    }

    /// What a new use of it starts from: the default preset, else the inputs' defaults (the
    /// first preset where only presets are offered).
    pub fn starting(&self) -> Choice {
        let first = (self.offer == Offer::PresetsOnly)
            .then(|| self.presets.first())
            .flatten();
        match self.default_preset.and_then(|id| self.preset(id)).or(first) {
            Some(p) => Choice {
                values: self.complete(&p.values),
                preset: (self.offer != Offer::ValuesOnly).then_some(ChosenPreset {
                    id: p.id,
                    modified: false,
                }),
            },
            None => {
                let mut c = Choice::from(self.defaults());
                c.preset = self.preset_like(&[], &c.values).map(|p| ChosenPreset {
                    id: p.id,
                    modified: false,
                });
                c
            }
        }
    }

    /// The offered or own (`own`) preset with these very values.
    pub fn preset_like<'a>(
        &'a self,
        own: &'a [Preset],
        values: &ConfigValues,
    ) -> Option<&'a Preset> {
        let values = self.complete(values);
        let mut all = self.offered_presets().iter().chain(own);
        all.find(|p| self.complete(&p.values) == values)
    }

    /// The offered or own (`own`) preset `choice` names, and whether it was modified. (One with
    /// the same values that it doesn't name isn't followed: [`Configuration::preset_like`].)
    pub fn preset_of<'a>(
        &'a self,
        own: &'a [Preset],
        choice: &Choice,
    ) -> Option<(&'a Preset, bool)> {
        let c = choice.preset?;
        let p = self
            .offered_presets()
            .iter()
            .chain(own)
            .find(|p| p.id == c.id)?;
        let same = self.complete(&p.values) == self.complete(&choice.values);
        Some((p, c.modified || !same))
    }

    /// The preset the studio's own tab shows, and whether its values were changed since.
    pub fn shown_preset(&self) -> Option<(&Preset, bool)> {
        let active = self.complete(&self.active);
        let same = |p: &Preset| self.complete(&p.values) == active;
        self.active_preset
            .and_then(|id| self.preset(id))
            .map(|p| (p, !same(p)))
            .or_else(|| self.presets.iter().find(|p| same(p)).map(|p| (p, false)))
    }

    /// `choice` with `change` made by someone who uses the studio (`own`: their presets of it),
    /// or why they can't.
    pub fn change(
        &self,
        own: &[Preset],
        choice: &Choice,
        change: &ConfigChange,
        units: &Units,
    ) -> Result<Choice, String> {
        match change {
            ConfigChange::Reset => Ok(self.starting()),
            ConfigChange::Preset(id) => {
                let p = self
                    .offered_presets()
                    .iter()
                    .chain(own.iter().filter(|_| self.takes_own_presets()))
                    .find(|p| p.id == *id)
                    .ok_or("no such preset")?;
                self.check_preset(p, units)?;
                Ok(Choice {
                    values: self.complete(&p.values),
                    preset: Some(ChosenPreset {
                        id: p.id,
                        modified: false,
                    }),
                })
            }
            ConfigChange::Input(id, v) => {
                let input = self.input(*id).ok_or("no such configuration input")?;
                let mut values = self.complete(&choice.values);
                let v = input.admit(v, units)?;
                if values.get(*id) == Some(&v) {
                    return Ok(Choice {
                        values,
                        preset: choice.preset,
                    });
                }
                if self.offer == Offer::PresetsOnly {
                    return Err(format!("{}: only its presets can be picked", input.name));
                }
                if !input.access.settable() {
                    return Err(format!("{} can't be set from outside", input.name));
                }
                values.set(*id, v);
                let preset = self
                    .preset_of(own, choice)
                    .map(|(p, _)| p)
                    .or_else(|| self.preset_like(own, &values))
                    .map(|p| ChosenPreset {
                        id: p.id,
                        modified: self.complete(&p.values) != values,
                    });
                Ok(Choice { values, preset })
            }
        }
    }

    /// `choice` with every input given, for someone using the studio, or why they can't have
    /// it: limits, a closed input at a value neither a preset's, its default nor one in `kept`
    /// (what they had before).
    pub fn check_choice(
        &self,
        own: &[Preset],
        kept: &[&ConfigValues],
        choice: &ConfigValues,
        units: &Units,
    ) -> Result<ConfigValues, String> {
        let mut new = self.complete(choice);
        let kept: Vec<ConfigValues> = kept.iter().map(|v| self.complete(v)).collect();
        if kept.contains(&new) {
            return Ok(new);
        }
        for (id, v) in &choice.0 {
            let input = self.input(*id).ok_or("no such configuration input")?;
            new.set(*id, input.admit(v, units)?);
        }
        if let Some(p) = self.rule_problem(&new) {
            return Err(p);
        }
        let presets: Vec<ConfigValues> = self
            .presets
            .iter()
            .map(|p| self.complete(&p.values))
            .collect();
        if self.offer == Offer::PresetsOnly {
            return if presets.contains(&new) {
                Ok(new)
            } else {
                Err("only its presets can be picked".into())
            };
        }
        let closed = |v: &ConfigValues| -> Vec<Option<InputValue>> {
            self.inputs
                .iter()
                .filter(|i| !i.access.settable())
                .map(|i| v.get(i.id).cloned())
                .collect()
        };
        let want = closed(&new);
        let from = [self.defaults()]
            .into_iter()
            .chain(kept)
            .chain(presets)
            .chain(own.iter().map(|p| self.complete(&p.values)));
        if from.into_iter().any(|v| closed(&v) == want) {
            return Ok(new);
        }
        let name = self
            .inputs
            .iter()
            .find(|i| !i.access.settable() && new.get(i.id) != self.defaults().get(i.id))
            .map_or("", |i| i.name.as_str());
        Err(format!("{name} can't be set from outside"))
    }

    /// Why `p` can't be used: a value its input no longer takes.
    pub fn check_preset(&self, p: &Preset, units: &Units) -> Result<(), String> {
        for (id, v) in &p.values.0 {
            let Some(input) = self.input(*id) else {
                continue;
            };
            input
                .check_value_in(v, Some(units))
                .map_err(|e| format!("preset {}: {e}", p.name))?;
        }
        Ok(())
    }

    /// Why the presets can't be used as they are.
    pub(super) fn presets_problem(&self, units: &Units) -> Option<String> {
        for (k, p) in self.presets.iter().enumerate() {
            if p.name.trim().is_empty() {
                return Some("a preset needs a name".into());
            }
            if same_name(&self.presets[..k], &p.name, None) {
                return Some(format!("two presets are named {}", p.name));
            }
            if let Err(e) = self.check_preset(p, units) {
                return Some(e);
            }
        }
        if self.offer == Offer::PresetsOnly && self.presets.is_empty() {
            return Some("offering presets only needs a preset".into());
        }
        None
    }

    /// Drops what the presets say of inputs that are gone, and a default or shown preset that
    /// is.
    pub(super) fn tidy_presets(&mut self) {
        let inputs: Vec<ConfigInputId> = self.inputs.iter().map(|i| i.id).collect();
        if inputs.is_empty() {
            self.presets.clear();
            self.offer = Offer::default();
            self.no_own_presets = false;
        }
        for p in &mut self.presets {
            p.name = p.name.trim().to_string();
            p.description = p.description.trim().to_string();
            p.values.0.retain(|(i, _)| inputs.contains(i));
        }
        let has = |id: &PresetId| self.presets.iter().any(|p| p.id == *id);
        self.default_preset = self.default_preset.filter(has);
        self.active_preset = self.active_preset.filter(has);
    }

    /// A preset name from `base` that isn't taken ("Preset", "Preset 2").
    pub fn fresh_preset_name(&self, own: &[Preset], base: &str) -> String {
        let taken = |n: &str| same_name(&self.presets, n, None) || same_name(own, n, None);
        if !taken(base) {
            return base.into();
        }
        (2..)
            .map(|k| format!("{base} {k}"))
            .find(|n| !taken(n))
            .unwrap_or_else(|| base.into())
    }
}

/// Whether a preset other than `but` has the name (in any case).
fn same_name(presets: &[Preset], name: &str, but: Option<PresetId>) -> bool {
    let name = name.trim().to_lowercase();
    presets
        .iter()
        .any(|p| Some(p.id) != but && p.name.trim().to_lowercase() == name)
}

impl ConfigInput {
    /// A Value's number as its fields and messages show it: "40 mm" (in `units` when given),
    /// "30 deg", "500 cc".
    pub fn show(&self, x: f64, units: Option<&Units>) -> String {
        let InputKind::Value { kind, .. } = &self.kind else {
            return trimmed(x);
        };
        match (kind, units) {
            (ValueKind::Number, _) if self.unit.is_empty() => trimmed(x),
            (ValueKind::Number, _) => format!("{} {}", trimmed(x), self.unit),
            (k, Some(u)) => u.with_unit(x, k.quantity()),
            (k, None) => k.plain(x),
        }
    }

    /// A Value's number from what was typed: "40", "4 cm", "500 cc".
    pub fn parse(&self, text: &str, units: &Units) -> Result<f64, String> {
        let InputKind::Value { kind, .. } = &self.kind else {
            return Err(format!("{}: not a value", self.name));
        };
        let t = text.trim();
        // (Its unit in any case: "500 CC" for cc.)
        let t = match t
            .len()
            .checked_sub(self.unit.len())
            .and_then(|n| t.split_at_checked(n))
        {
            Some((rest, unit))
                if *kind == ValueKind::Number
                    && !unit.is_empty()
                    && unit.to_lowercase() == self.unit.to_lowercase() =>
            {
                rest.trim_end()
            }
            _ => t,
        };
        units
            .eval(t, kind.quantity())
            .map_err(|e| format!("{}: {e}", self.name))
    }

    /// `value` as it is kept, or why it can't be taken. One typed as a limit is shown ("5.90551
    /// in" for 150 mm) is that limit.
    pub fn admit(&self, value: &InputValue, units: &Units) -> Result<InputValue, String> {
        let value = match (&self.kind, value) {
            (InputKind::Value { limits, .. }, InputValue::Number(x)) if x.is_finite() => {
                let shown = self.show(*x, Some(units));
                let limit = limits
                    .min
                    .iter()
                    .chain(&limits.max)
                    .chain(&limits.allowed)
                    .find(|l| self.show(**l, Some(units)) == shown);
                InputValue::Number(*limit.unwrap_or(x))
            }
            (_, v) => v.clone(),
        };
        self.check_value_in(&value, Some(units))?;
        Ok(value)
    }

    /// Its minimum and maximum as they are shown; `None` with neither.
    pub fn range(&self, units: &Units) -> Option<(Option<String>, Option<String>)> {
        let InputKind::Value { limits, .. } = &self.kind else {
            return None;
        };
        let show = |x: f64| self.show(x, Some(units));
        let r = (limits.min.map(show), limits.max.map(show));
        (r.0.is_some() || r.1.is_some()).then_some(r)
    }
}

/// A number to 6 decimals without trailing zeros, never "-0".
pub(super) fn trimmed(x: f64) -> String {
    let s = format!("{x:.6}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

// ---------------------------------------------------------------------------------------------
// Instances

impl InstanceConfiguration {
    /// `studio` in `values`, from no preset.
    pub fn new(studio: ElementId, values: ConfigValues) -> Self {
        Self::chosen(studio, values.into())
    }

    pub fn chosen(studio: ElementId, choice: Choice) -> Self {
        Self {
            studio,
            values: choice.values,
            preset: choice.preset,
        }
    }

    pub fn choice(&self) -> Choice {
        Choice {
            values: self.values.clone(),
            preset: self.preset,
        }
    }
}

/// `doc`'s own presets of `studio`.
pub fn own_presets(doc: &Document, studio: ElementId) -> Vec<Preset> {
    doc.own_presets
        .iter()
        .filter(|p| p.studio == studio)
        .map(|p| p.preset.clone())
        .collect()
}

/// The studio tab with a configuration, by id.
fn configured_tab(doc: &Document, id: ElementId) -> Option<&Element> {
    doc.elements
        .iter()
        .find(|e| e.id == id && e.is_studio() && !e.configuration.is_empty())
}

/// The inputs of instance `i` that its assembly `el` sets: by an expression or by a column of
/// its configuration.
fn driven_inputs(el: &Element, i: &Instance) -> Vec<ConfigInputId> {
    let columns = el.configuration.inputs.iter().flat_map(|x| &x.params);
    i.configuration_exprs
        .iter()
        .map(|(x, _)| *x)
        .chain(columns.filter_map(|p| match &p.target {
            ParamTarget::InstanceInput {
                instance, input, ..
            } if *instance == i.id => Some(*input),
            _ => None,
        }))
        .collect()
}

/// The inputs `new` closes to those who use the studio, which `old` let them set.
fn newly_closed(old: &Configuration, new: &Configuration) -> Vec<ConfigInputId> {
    new.inputs
        .iter()
        .filter(|i| !new.sets(i) && old.input(i.id).is_some_and(|o| old.sets(o)))
        .map(|i| i.id)
        .collect()
}

/// Why `studio`'s configuration can't become `new`: it closes an input an assembly sets.
pub(super) fn closes_a_driven_input(
    doc: &Document,
    studio: &Element,
    new: &Configuration,
) -> Option<String> {
    let closed = newly_closed(&studio.configuration, new);
    if closed.is_empty() {
        return None;
    }
    doc.elements.iter().find_map(|el| {
        let a = el.assembly_model()?;
        let of_studio = |i: &&Instance| super::assembly_targets::studio_of(i) == studio.id;
        let id = a
            .instances
            .iter()
            .filter(of_studio)
            .flat_map(|i| driven_inputs(el, i))
            .find(|id| closed.contains(id))?;
        let name = &new.input(id)?.name;
        Some(format!(
            "{name} is set by {}, which needs it open to others",
            el.name
        ))
    })
}

/// The assemblies whose instances lose a value of their own when `studio`'s configuration
/// becomes `new` (an input closed to them takes its author's): an undo has to put it back.
pub(super) fn overruled_assemblies(
    doc: &Document,
    studio: ElementId,
    new: &Configuration,
) -> Vec<ElementId> {
    let closes = doc
        .element(studio)
        .is_some_and(|e| !newly_closed(&e.configuration, new).is_empty());
    let has = |e: &&Element| {
        e.assembly_model().is_some_and(|a| {
            a.instances
                .iter()
                .any(|i| i.configuration.as_ref().is_some_and(|c| c.studio == studio))
        })
    };
    let all = doc.elements.iter().filter(|_| closes).filter(has);
    all.map(|e| e.id).collect()
}

/// Gives instances what their studio's author decides now: an unmodified preset's values, and
/// of an input they can't set ([`Access`]) the preset's value, or the one new uses
/// start from. Returns the tabs whose instances changed.
pub(super) fn follow_presets(doc: &mut Document) -> Vec<ElementId> {
    let mut new: Vec<(usize, InstanceId, ConfigValues)> = Vec::new();
    for (k, el) in doc.elements.iter().enumerate() {
        let Some(a) = el.assembly_model() else {
            continue;
        };
        for i in &a.instances {
            let Some(c) = &i.configuration else { continue };
            let Some(cfg) = configured_tab(doc, c.studio).map(|e| &e.configuration) else {
                continue;
            };
            let closed = || cfg.inputs.iter().filter(|x| !x.access.settable());
            if c.preset.is_none() && closed().next().is_none() {
                continue;
            }
            let own = own_presets(doc, c.studio);
            // (One deleted, not offered any more, or an own one the studio's limits have since
            // ruled out is as none: the instance keeps the values it sets itself.)
            let preset = c.preset.and_then(|p| {
                let mut all = cfg.offered_presets().iter().chain(&own);
                let x = all.find(|x| x.id == p.id)?;
                let fits = cfg.check_preset(x, &doc.units).is_ok();
                fits.then_some((x, p.modified))
            });
            let mut values = c.values.clone();
            match preset {
                Some((p, false)) => values = cfg.complete(&p.values),
                _ => {
                    let from = match preset {
                        Some((p, _)) => cfg.complete(&p.values),
                        None => cfg.starting().values,
                    };
                    let driven = driven_inputs(el, i);
                    for x in closed().filter(|x| !driven.contains(&x.id)) {
                        if let Some(v) = from.get(x.id) {
                            values.set(x.id, v.clone());
                        }
                    }
                }
            }
            if values != c.values {
                new.push((k, i.id, values));
            }
        }
    }
    let mut out = Vec::new();
    for (k, id, values) in new {
        let el = &mut doc.elements[k];
        if !out.contains(&el.id) {
            out.push(el.id);
        }
        if let Some(c) = el
            .assembly_model_mut()
            .and_then(|a| a.instance_mut(id))
            .and_then(|i| i.configuration.as_mut())
        {
            c.values = values;
        }
    }
    out
}

/// Changes the configuration of instances of a configured studio as one who uses it may: each
/// instance from what it has now.
#[derive(Debug, Clone)]
pub struct ConfigureInstances {
    pub assembly: ElementId,
    pub instances: Vec<InstanceId>,
    /// In order: a preset, then values over it.
    pub changes: Vec<ConfigChange>,
}

impl ConfigureInstances {
    /// The configuration each instance gets, or why one can't be changed so.
    fn chosen(
        &self,
        doc: &Document,
    ) -> Result<Vec<(InstanceId, InstanceConfiguration)>, CommandError> {
        let units = doc.units;
        let a = doc
            .element(self.assembly)
            .and_then(|e| e.assembly_model())
            .ok_or(CommandError::ElementNotFound(self.assembly))?;
        let mut set = Vec::new();
        for id in &self.instances {
            let i = a
                .instance(*id)
                .filter(|i| !i.own)
                .ok_or_else(|| CommandError::Invalid("no such instance".into()))?;
            let studio = super::assembly_targets::studio_of(i);
            let el = configured_tab(doc, studio).ok_or_else(|| {
                CommandError::Invalid("the instance's studio has no configuration here".into())
            })?;
            let cfg = &el.configuration;
            let own = own_presets(doc, studio);
            let mut choice = i
                .configuration
                .as_ref()
                .map_or_else(|| cfg.active.clone().into(), InstanceConfiguration::choice);
            for c in &self.changes {
                if let ConfigChange::Input(input, _) = c
                    && i.configuration_exprs.iter().any(|(x, _)| x == input)
                {
                    let name = cfg.input(*input).map_or("", |x| x.name.as_str());
                    return Err(CommandError::Invalid(format!(
                        "{name} is set by an expression in this assembly"
                    )));
                }
                choice = cfg
                    .change(&own, &choice, c, &units)
                    .map_err(CommandError::Invalid)?;
            }
            set.push((*id, InstanceConfiguration::chosen(studio, choice)));
        }
        Ok(set)
    }

    /// Whether it changes an instance, or is refused. (One without a configuration of its own,
    /// placed before its studio had one, gets it by any change.)
    pub fn changes(&self, doc: &Document) -> bool {
        let Ok(set) = self.chosen(doc) else {
            return true;
        };
        let a = doc.element(self.assembly).and_then(|e| e.assembly_model());
        set.iter().any(|(id, c)| {
            let now = a.and_then(|a| a.instance(*id)?.configuration.as_ref());
            now != Some(c)
        })
    }
}

impl Command for ConfigureInstances {
    fn label(&self) -> String {
        "Change instance configuration".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.assembly)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let set = self.chosen(doc)?;
        let a = doc
            .element_mut(self.assembly)
            .and_then(|e| e.assembly_model_mut())
            .ok_or(CommandError::ElementNotFound(self.assembly))?;
        let had = a.instances.iter().any(|i| i.configuration.is_some());
        for (id, c) in set {
            if let Some(i) = a.instance_mut(id) {
                set_source_element(&mut i.source, c.copy_id());
                i.configuration = Some(c);
            }
        }
        show_bom_column(a, had);
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// Own presets

/// An edit of the document's own presets of a studio.
#[derive(Debug, Clone)]
pub enum OwnPresetEdit {
    /// Saved, over one with the same id.
    Save(Preset),
    Delete(PresetId),
}

#[derive(Debug, Clone)]
pub struct EditOwnPreset {
    pub studio: ElementId,
    pub edit: OwnPresetEdit,
}

impl Command for EditOwnPreset {
    fn label(&self) -> String {
        match &self.edit {
            OwnPresetEdit::Save(p) => format!("Save preset {}", p.name),
            OwnPresetEdit::Delete(_) => "Delete preset".into(),
        }
    }
    fn scope(&self) -> Scope {
        Scope::Document
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        match &self.edit {
            OwnPresetEdit::Save(p) => {
                let cfg = &configured_tab(doc, self.studio)
                    .ok_or(CommandError::ElementNotFound(self.studio))?
                    .configuration;
                if !cfg.takes_own_presets() {
                    return Err(CommandError::Invalid(
                        "this component takes no presets of your own".into(),
                    ));
                }
                let mut p = p.clone();
                p.name = p.name.trim().to_string();
                if p.name.is_empty() {
                    return Err(CommandError::Invalid("a preset needs a name".into()));
                }
                let own = own_presets(doc, self.studio);
                if same_name(&own, &p.name, Some(p.id)) || same_name(&cfg.presets, &p.name, None) {
                    return Err(CommandError::Invalid(format!(
                        "there is a preset named {}",
                        p.name
                    )));
                }
                cfg.check_preset(&p, &doc.units)
                    .map_err(CommandError::Invalid)?;
                p.values = cfg.complete(&p.values);
                match doc
                    .own_presets
                    .iter_mut()
                    .find(|o| o.studio == self.studio && o.preset.id == p.id)
                {
                    Some(o) => o.preset = p,
                    None => doc.own_presets.push(OwnPreset {
                        studio: self.studio,
                        preset: p,
                    }),
                }
            }
            OwnPresetEdit::Delete(id) => {
                let n = doc.own_presets.len();
                doc.own_presets
                    .retain(|o| !(o.studio == self.studio && o.preset.id == *id));
                if doc.own_presets.len() == n {
                    return Err(CommandError::Invalid("no such preset".into()));
                }
            }
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------
// The author's

/// Shows a preset in the studio's own tab.
#[derive(Debug, Clone)]
pub struct ShowPreset {
    pub element: ElementId,
    pub preset: PresetId,
}

impl Command for ShowPreset {
    fn label(&self) -> String {
        "Change configuration".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let cfg = &mut doc
            .element_mut(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?
            .configuration;
        let values = cfg
            .preset(self.preset)
            .map(|p| cfg.complete(&p.values))
            .ok_or_else(|| CommandError::Invalid("no such preset".into()))?;
        cfg.active_preset = Some(self.preset);
        activate(doc, self.element, &values)
    }
}

/// Makes a Value input of a feature's field, a dimension or a Variable: it starts at the value
/// it has now, which is the input's default, and the parameter reads `#name`.
#[derive(Debug, Clone)]
pub struct ExposeParameter {
    pub element: ElementId,
    pub input: ConfigInputId,
    pub target: ParamTarget,
    pub name: String,
}

impl Command for ExposeParameter {
    fn label(&self) -> String {
        "Expose as configuration input".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let units = doc.units;
        let el = doc
            .element(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        let features = el.features();
        let (q, now) = self
            .target
            .quantity(features)
            .zip(super::current(&self.target, features, &[], &[]))
            .ok_or_else(|| CommandError::Invalid("no such parameter".into()))?;
        let CellValue::Expr(e) = now else {
            return Err(CommandError::Invalid("not a value".into()));
        };
        if el.configuration.param(&self.target).is_some() {
            return Err(CommandError::Invalid("it is configured already".into()));
        }
        let x = units
            .eval(&e, q)
            .map_err(|_| CommandError::Invalid(format!("{e} is not a plain value")))?;
        let mut c = el.configuration.clone();
        let mut input = ConfigInput::value(&self.name, ValueKind::of(q), x);
        input.id = self.input;
        c.inputs.push(input);
        EditConfiguration {
            element: self.element,
            configuration: c,
            label: String::new(),
        }
        .apply(doc)?;
        ConnectValue {
            element: self.element,
            input: self.input,
            target: self.target.clone(),
        }
        .apply(doc)
    }
}

/// Whether [`ExposeParameter`] takes `target`: a plain value, not configured already.
pub fn exposable(el: &Element, target: &ParamTarget, units: &Units) -> bool {
    let features = el.features();
    let Some(q) = target.quantity(features) else {
        return false;
    };
    el.configuration.param(target).is_none()
        && matches!(
            super::current(target, features, &[], &[]),
            Some(CellValue::Expr(e)) if units.eval(&e, q).is_ok()
        )
}

/// A name for the input [`ExposeParameter`] makes of `target`.
pub fn exposed_name(doc: &Document, el: &Element, target: &ParamTarget) -> String {
    let label = match target {
        ParamTarget::Variable { feature } => el
            .feature(*feature)
            .map(|f| f.name.clone())
            .unwrap_or_default(),
        _ => super::label_in(target, doc, el, &|_| String::new()),
    };
    el.configuration.fresh_name(&label, &taken_names(el))
}

/// The values shown as one line for those who use the studio ("M5, 20"): the private ones left
/// out.
pub(super) fn describe_outside(c: &Configuration, values: &ConfigValues) -> String {
    let parts: Vec<String> = c
        .inputs
        .iter()
        .zip(c.resolve(values))
        .filter(|(i, _)| i.access.visible())
        .filter_map(|(i, r)| describe_one(i, r))
        .collect();
    parts.join(", ")
}

pub(super) fn describe_one(input: &ConfigInput, r: Resolved) -> Option<String> {
    Some(match (r, &input.kind) {
        (Resolved::Row(i), InputKind::List { rows, .. }) => rows.get(i)?.name.clone(),
        (Resolved::Checked(true), _) => input.name.clone(),
        (Resolved::Checked(false), _) => format!("No {}", input.name),
        (Resolved::Number(x), InputKind::Value { .. }) => {
            format!("{} {}", input.name, input.show(x, None))
        }
        _ => return None,
    })
}
