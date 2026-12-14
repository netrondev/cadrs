//! Variables in the app (P3F.4; `intro-to-parametric-cad.md` P5.2, P5.3, X2): the **Variable**
//! feature's dialog and the variables every numeric field reads (`#name`).
//!
//! - **Variable** (the toolbar's Variable button, or Edit on a Variable row): a feature dialog
//!   with the Type (Length, Angle, Number, Any), Name, Value (an expression with units, which
//!   may name the variables above it) and Description, and the value it evaluates to. The
//!   feature is listed as "#name". Names: `variable-dialog`, `variable-type`,
//!   `variable-name`, `variable-value`, `variable-description`, `variable-evaluated`.
//!   A new Name renames the uses below the Variable too ([`RenameVariable`], issue #849; ✕
//!   takes them back with the name); a name the Part Studio already has is refused, shown red
//!   with why.
//! - [`ActiveVariables`]: the active Part Studio's variables and their values, for the value
//!   fields of every dialog (sketch dimensions, depths, counts, hole sizes, offsets…). A field
//!   typed as an expression naming a variable keeps the expression (the feature's `*_expr`, a
//!   sketch's dimension expressions); a variable used above its definition fails that feature
//!   in the rebuild, with why ([`cadrs_core::variables::check`]).
//! - Typing `#` in a dialog's value field lists the variables the feature being edited can use,
//!   then New variable… ([`cadrs_ui::FieldVariables`]; the sketch's dimension editor lists them
//!   too, `crate::sketch_dimension`). New variable… opens the Variable dialog under the field
//!   (issue #608) on the name typed and the field's value, with the keyboard in Value; accepted,
//!   the Variable goes above the feature and its name in the field ([`Draft`]).

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::prelude::*;
use bevy::text::{EditableText, FontWeight};
use cadrs_core::assembly::commands::{AddMateFeature, SetMateFeature};
use cadrs_core::assembly::mate::{MateFeature, MateId, MateKind};
use cadrs_core::commands::{AddFeature, MoveFeature, ReplaceFeature, SetFeature};
use cadrs_core::variable_rename::{RenameVariable, VariableTarget};
use cadrs_core::variables::{self, VariableFeature, VariableType};
use cadrs_core::{ElementId, ElementKind, Feature, FeatureId, FeatureKind};
use cadrs_sketch::units::{Quantity, Units, VarValue};
use cadrs_ui::ShortcutKey;
use cadrs_ui::i18n::tr;
use cadrs_ui::{
    FeatureDialog, FeatureDialogAccept, FeatureDialogCancel, FeatureDialogState, FieldVariables,
    ListedVariable, NewVariable, NumberField, NumberFieldCancel, NumberFieldCommit,
    NumberFieldEdit, NumberFieldState, TabStrip, TabStripSelect, Theme,
};
use std::ops::Range;

use crate::parts::PartCache;
use crate::viewport::ViewportArea;
use crate::{ActiveDocument, AppState};

pub struct VariablesPlugin;

impl Plugin for VariablesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveVariables>()
            .add_systems(
                Update,
                (
                    sync_active_variables,
                    sync_field_variables,
                    variable_keys,
                    sync_variable_dialog,
                )
                    .chain()
                    .run_if(in_state(AppState::Document)),
            )
            .add_systems(OnExit(AppState::Document), |world: &mut World| {
                if world.contains_resource::<VariableSession>() {
                    finish(world);
                }
            })
            .add_observer(on_accept)
            .add_observer(on_cancel)
            .add_observer(on_type)
            .add_observer(on_field)
            .add_observer(on_field_cancel)
            .add_observer(on_field_new_variable)
            .add_observer(on_asm_variable_button);
    }
}

/// The active Part Studio's variables, top to bottom, with their values: what `#name` reads in
/// a value field.
#[derive(Resource, Debug, Clone, Default, PartialEq)]
pub struct ActiveVariables(pub Vec<(String, VarValue)>);

impl ActiveVariables {
    /// Evaluates a field's text: `units`' bare numbers, these variables.
    pub fn eval(
        &self,
        units: &Units,
        text: &str,
        q: Quantity,
    ) -> Result<f64, cadrs_sketch::units::ParseError> {
        units.eval_vars(text, q, &self.0)
    }
}

fn sync_active_variables(
    doc: Option<Res<ActiveDocument>>,
    units: Res<crate::WorkspaceUnits>,
    mut vars: ResMut<ActiveVariables>,
    modelling: Option<Res<crate::assembly::Modelling>>,
) {
    let Some(doc) = doc else {
        if !vars.0.is_empty() {
            vars.0.clear();
        }
        return;
    };
    if !doc.is_changed()
        && !units.is_changed()
        && !modelling.as_ref().is_some_and(|m| m.is_changed())
    {
        return;
    }
    let modelling = modelling.is_some_and(|m| m.0);
    let want = doc
        .active_element()
        .map(|e| match e.assembly_model() {
            // A studio that builds parts too: its Variable features, then its mates' variables.
            Some(asm) if e.has_own_parts() || !e.features().is_empty() => {
                let own =
                    variables::defined_with(&e.variable_base(), &e.active_features(), &units.0);
                // (A feature's field doesn't read a mate's variable: its rebuild has none.)
                if modelling {
                    own
                } else {
                    cadrs_core::assembly::vars::defined(&own, asm, &units.0)
                }
            }
            // P3F.4 (A1.8): an assembly's own variables, for its mate offsets.
            Some(asm) => cadrs_core::assembly::vars::defined(&e.variable_base(), asm, &units.0),
            // The Variable Studios' variables first, all of them (the rebuild's list has only
            // the ones named so far).
            None if matches!(e.kind, ElementKind::PartStudio { .. }) => {
                variables::defined_with(&e.variable_base(), &e.active_features(), &units.0)
            }
            None => Vec::new(),
        })
        .unwrap_or_default();
    if vars.0 != want {
        vars.0 = want;
    }
}

/// The value of `text` for a field of the feature being edited: a length, angle or count read
/// with the workspace units and the Part Studio's variables. (Errors are shown on the field.)
pub fn eval_field(
    world: &World,
    text: &str,
    q: Quantity,
) -> Result<f64, cadrs_sketch::units::ParseError> {
    let units = world.resource::<crate::WorkspaceUnits>().0;
    match world.get_resource::<ActiveVariables>() {
        Some(v) => v.eval(&units, text, q),
        None => units.eval(text, q),
    }
}

/// The variables a feature of a Part Studio sees: the Variable Studios', then the Variables
/// above it (P3F.4; the rebuild gives it no others). A name defined twice is listed once, with
/// the value that wins.
pub fn defined_before(
    world: &World,
    element: ElementId,
    feature: FeatureId,
) -> Vec<(String, VarValue)> {
    let Some(el) = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.doc.element(element))
    else {
        return Vec::new();
    };
    let units = world.resource::<crate::WorkspaceUnits>().0;
    let features = el.active_features();
    let at = features
        .iter()
        .position(|f| f.id == feature)
        .unwrap_or(features.len());
    let mut out: Vec<(String, VarValue)> = Vec::new();
    for (name, v) in variables::defined_with(&el.variable_base(), &features[..at], &units) {
        match out.iter_mut().find(|(n, _)| *n == name) {
            Some(slot) => slot.1 = v,
            None => out.push((name, v)),
        }
    }
    out
}

/// The Part Studio feature whose dialog (or sketch) is open: it can use the variables above it,
/// and a new one for its fields goes there.
pub fn edited_feature(world: &World) -> Option<(ElementId, FeatureId)> {
    if let Some(s) = world.get_resource::<crate::sketch::SketchSession>() {
        return Some((s.element, s.feature));
    }
    if let Some(s) = world.get_resource::<crate::extrude::ExtrudeSession>() {
        return Some((s.element, s.feature));
    }
    if let Some(s) = world.get_resource::<crate::applied::AppliedSession>() {
        return Some((s.element, s.feature));
    }
    if let Some(s) = world.get_resource::<crate::boolean::BooleanSession>() {
        return Some((s.element, s.feature));
    }
    if let Some(s) = world.get_resource::<crate::sheetmetal_joint_ui::ModifyJointSession>() {
        return Some((s.element, s.feature));
    }
    if let Some(s) = world.get_resource::<crate::composite_ui::CompositeSession>() {
        return Some((s.element, s.feature));
    }
    if let Some(s) = world.get_resource::<crate::derived_ui::DerivedSession>() {
        return Some((s.element, s.feature));
    }
    if let Some(s) = world.get_resource::<crate::import_dialog::ImportSession>() {
        return Some((s.element, s.feature));
    }
    if let Some(s) = world.get_resource::<crate::image_dialog::ImageSession>() {
        return Some((s.element, s.feature));
    }
    // An assembly's Variable is a mate feature: not above anything in a feature list.
    if let Some(s) = world.get_resource::<VariableSession>()
        && s.mate.is_none()
    {
        return Some((s.element, s.feature));
    }
    None
}

/// What `#` lists in the dialogs' value fields ([`FieldVariables`]): the variables the feature
/// being edited can use, then New variable…; or, without one (an assembly's mates), the active
/// tab's. Worked out again when the document, the units or the feature edited change.
#[allow(clippy::type_complexity)]
fn sync_field_variables(
    world: &mut World,
    mut seen: Local<
        Option<(
            Option<(ElementId, FeatureId)>,
            Option<bevy::ecs::change_detection::Tick>,
            Option<bevy::ecs::change_detection::Tick>,
        )>,
    >,
) {
    let edited = edited_feature(world);
    let doc = world
        .get_resource_ref::<ActiveDocument>()
        .map(|d| d.last_changed());
    let units = world
        .get_resource_ref::<crate::WorkspaceUnits>()
        .map(|u| u.last_changed());
    let now = (edited, doc, units);
    if seen.as_ref() == Some(&now) {
        return;
    }
    *seen = Some(now);
    let vars = match edited {
        Some((element, feature)) => defined_before(world, element, feature),
        None => world.resource::<ActiveVariables>().0.clone(),
    };
    let want = FieldVariables {
        variables: listed(world, vars),
        // (Not from the dialog of a Variable that is itself being asked for.)
        new_variable: edited.is_some() && draft(world).is_none(),
    };
    let mut have = world.resource_mut::<FieldVariables>();
    if *have != want {
        *have = want;
    }
}

/// `vars` as a `#` list shows them, each with its value.
fn listed(world: &World, vars: Vec<(String, VarValue)>) -> Vec<ListedVariable> {
    let u = world.resource::<crate::WorkspaceUnits>().0;
    vars.into_iter()
        .map(|(name, v)| ListedVariable {
            name,
            value: u.with_unit(v.value, v.quantity),
        })
        .collect()
}

/// New variable… in a dialog's value field: the Variable dialog on a Variable holding the
/// field's value, to go above the feature being edited (so it can use it).
fn on_field_new_variable(
    ev: On<NewVariable>,
    q_edit: Query<&NumberFieldEdit>,
    mut commands: Commands,
) {
    let Ok(&NumberFieldEdit(root)) = q_edit.get(ev.entity) else {
        return;
    };
    let ev = ev.event().clone();
    commands.queue(move |world: &mut World| {
        let Some((element, feature)) = edited_feature(world) else {
            return;
        };
        let text = world
            .get::<NumberFieldState>(root)
            .map(|s| s.text.clone())
            .unwrap_or_default();
        let u = world.resource::<crate::WorkspaceUnits>().0;
        let vars = defined_before(world, element, feature);
        // The value the field holds, as a value of its own kind: "25 mm", "30 deg", "4".
        let v = cadrs_sketch::units::eval_any(&text, u.length.mm(), &vars).unwrap_or(VarValue {
            value: 0.0,
            quantity: Quantity::Length,
        });
        let var_type = match v.quantity {
            Quantity::Length => VariableType::Length,
            Quantity::Angle => VariableType::Angle,
            Quantity::Count => VariableType::Number,
        };
        let expr = u.with_unit(v.value, v.quantity);
        begin_new_variable(world, (element, feature), &ev, var_type, &expr);
    });
}

/// New variable… picked in a value field of `feature`: opens the Variable dialog under the field
/// on `#name = expr` (the name typed, if it is free), which stays out of the document until it
/// is accepted ([`Draft`]).
pub fn begin_new_variable(
    world: &mut World,
    (element, feature): (ElementId, FeatureId),
    ev: &NewVariable,
    var_type: VariableType,
    expr: &str,
) {
    let name = free_name(world, element, &ev.name);
    let var = VariableFeature::typed(var_type, &name, expr);
    // From a Variable's own dialog there is no second one: made as it is.
    if world.contains_resource::<VariableSession>() {
        if insert_variable_above(world, element, feature, var) {
            cadrs_ui::complete_variable(world, ev.entity, &name);
        }
        return;
    }
    // A dialog's field shows its value again, so that leaving it commits no unknown `#name`.
    if let Some(&NumberFieldEdit(root)) = world.get::<NumberFieldEdit>(ev.entity)
        && let Some(shown) = world.get::<NumberFieldState>(root).map(|s| s.text.clone())
        && let Some(mut text) = world.get_mut::<EditableText>(ev.entity)
    {
        text.editor_mut().set_text(&shown);
    }
    let focus = if ev.name == name {
        Field::Value
    } else {
        Field::Name
    };
    world.insert_resource(VariableSession {
        element,
        feature: FeatureId::new(),
        is_new: true,
        mark: 0,
        before: None,
        value_error: None,
        name_error: None,
        mate: None,
        before_mate: None,
        draft: Some(Draft {
            var,
            above: feature,
            field: ev.entity,
            text: ev.text.clone(),
            token: ev.token.clone(),
            focus: Some(focus),
        }),
    });
}

/// The Variable being asked for in a value field, if one is.
fn draft(world: &World) -> Option<&Draft> {
    world.get_resource::<VariableSession>()?.draft.as_ref()
}

/// Ends a [`Draft`]: the keyboard goes back to the field that asked, with the Variable's name in
/// place of the one typed if it was `made`.
fn leave_draft(world: &mut World, element: ElementId, d: &Draft, made: bool) {
    if world.get_entity(d.field).is_err() {
        return;
    }
    if made {
        let before = d.text.get(..d.token.start).unwrap_or(&d.text);
        let after = d.text.get(d.token.end..).unwrap_or_default();
        let hash = if before.ends_with('#') { "" } else { "#" };
        let text = format!("{before}{hash}{}{after}", d.var.name);
        // (The sketch's value box lists what it was opened with.)
        let vars = listed(world, defined_before(world, element, d.above));
        if let Some(mut list) = world.get_mut::<cadrs_ui::VariableList>(d.field) {
            list.variables = vars;
        }
        cadrs_ui::set_variable_text(world, d.field, &text);
        // A dialog's field takes it at once: left as it was focused, it would commit nothing.
        if let Some(&NumberFieldEdit(root)) = world.get::<NumberFieldEdit>(d.field) {
            world.trigger(NumberFieldCommit {
                entity: root,
                text,
                enter: false,
            });
        }
    }
    if let Some(mut focus) = world.get_resource_mut::<InputFocus>() {
        focus.set(d.field, FocusCause::Pressed);
    }
}

/// Whether a Variable of a Part Studio below `feature` defines `name` (so a feature above it
/// can't use it yet).
pub fn defined_below(world: &World, element: ElementId, feature: FeatureId, name: &str) -> bool {
    let Some(el) = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.doc.element(element))
    else {
        return false;
    };
    el.features()
        .iter()
        .skip_while(|f| f.id != feature)
        .any(|f| matches!(&f.kind, FeatureKind::Variable(v) if v.name == name))
}

/// A name for a new Variable of `element`: `wanted` if it is a free variable name, else the
/// first free `var_N`.
pub fn free_name(world: &World, element: ElementId, wanted: &str) -> String {
    let Some(el) = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.doc.element(element))
    else {
        return wanted.to_string();
    };
    let taken = |n: &str| {
        el.variable_base().iter().any(|(k, _)| k == n)
            || el
                .features()
                .iter()
                .any(|f| matches!(&f.kind, FeatureKind::Variable(v) if v.name == n))
    };
    if cadrs_sketch::units::is_variable_name(wanted) && !taken(wanted) {
        return wanted.to_string();
    }
    (1..)
        .map(|i| format!("var_{i}"))
        .find(|n| !taken(n))
        .unwrap_or_default()
}

/// Inserts the Variable `v` just above `feature` (one undo step, "Insert #name"); false if it
/// couldn't be.
pub fn insert_variable_above(
    world: &mut World,
    element: ElementId,
    feature: FeatureId,
    v: VariableFeature,
) -> bool {
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return false;
    };
    let label = format!("Insert #{}", v.name);
    let mark = doc.history.undo_len();
    let id = FeatureId::new();
    if let Err(e) = doc.execute(&AddFeature::variable(element, id, v)) {
        warn!("cannot insert a variable: {e}");
        return false;
    }
    let to = doc
        .doc
        .element(element)
        .and_then(|e| e.features().iter().position(|f| f.id == feature));
    if let Some(to) = to
        && let Err(e) = doc.execute(&MoveFeature {
            element,
            feature: id,
            to,
            label: label.clone(),
        })
    {
        warn!("cannot move the new variable above {feature:?}: {e}");
        // Take the insertion back.
        doc.undo();
        doc.discard_since(mark);
        return false;
    }
    doc.squash_since(mark, label);
    true
}

// ---------------------------------------------------------------------------------------------
// The Variable feature's dialog

/// The Variable whose dialog is open.
#[derive(Resource, Debug, Clone)]
pub struct VariableSession {
    pub element: ElementId,
    pub feature: FeatureId,
    pub is_new: bool,
    pub mark: usize,
    pub before: Option<Feature>,
    /// The value field's text when it doesn't evaluate (shown red with why).
    pub value_error: Option<(String, String)>,
    /// The name field's text when it can't be the name, and why (not a name, or one already
    /// taken: renaming a Variable feature renames its uses too, [`RenameVariable`]).
    pub name_error: Option<(String, String)>,
    /// P3F.4 (A1.8): the Variable is in an assembly's Mate Features list (this mate feature),
    /// not a Part Studio's feature list.
    pub mate: Option<MateId>,
    /// The mate feature as it was (editing an assembly's Variable).
    pub before_mate: Option<MateFeature>,
    /// The Variable is one a value field asked for: not in the document yet.
    pub draft: Option<Draft>,
}

/// A Variable asked for with New variable… in a value field (issue #608): the dialog edits it
/// here, and accepting it puts it in the document, one undo step.
#[derive(Debug, Clone)]
pub struct Draft {
    pub var: VariableFeature,
    /// The feature being edited: the Variable goes just above it.
    pub above: FeatureId,
    /// The field that asked, its text then and the name in it that the Variable's replaces.
    pub field: Entity,
    pub text: String,
    pub token: Range<usize>,
    /// The dialog's field still to be given the keyboard.
    focus: Option<Field>,
}

#[derive(Component)]
struct VariableDialog;

/// The Variable dialog opened under the field that asked for it: the view makes it no room.
#[derive(Component)]
pub struct UnderField;

/// The type the dialog was built for, and the field it was built under (a [`Draft`]'s).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct BuiltFor(VariableType, Option<Entity>);

/// Which field a number field of the dialog is.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Name,
    Value,
    Description,
}

/// The line under the fields: what the value evaluates to, or why it can't.
#[derive(Component)]
struct Evaluated;

/// A new name: `var_1`, `var_2`, … not yet used in the Part Studio.
fn fresh_name(features: &[Feature]) -> String {
    (1..)
        .map(|i| format!("var_{i}"))
        .find(|n| {
            !features
                .iter()
                .any(|f| matches!(&f.kind, FeatureKind::Variable(v) if v.name == *n))
        })
        .unwrap_or_default()
}

/// Starts a new Variable in the active Part Studio (the toolbar's Variable button).
pub fn begin_variable(world: &mut World) {
    if world.contains_resource::<VariableSession>() {
        return;
    }
    close_other_sessions(world);
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    let Some(el) = doc.active_element().filter(|e| e.is_studio()) else {
        return;
    };
    let element = el.id;
    let name = fresh_name(el.features());
    let feature = FeatureId::new();
    let mark = doc.history.undo_len();
    let v = VariableFeature::length(&name, "0 mm");
    if let Err(e) = doc.execute(&AddFeature::variable(element, feature, v)) {
        warn!("cannot insert a variable: {e}");
        return;
    }
    start(world, element, feature, true, mark, None);
}

/// Opens an existing Variable for editing.
pub fn edit_variable(world: &mut World, feature: FeatureId) {
    if world
        .get_resource::<VariableSession>()
        .is_some_and(|s| s.feature == feature)
    {
        return;
    }
    if world.contains_resource::<VariableSession>() {
        finish(world);
    }
    close_other_sessions(world);
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    let Some(el) = doc.active_element() else {
        return;
    };
    let element = el.id;
    let Some(before) = el
        .feature(feature)
        .filter(|f| matches!(f.kind, FeatureKind::Variable(_)))
        .cloned()
    else {
        return;
    };
    let mark = doc.history.undo_len();
    doc.discard_since(mark);
    start(world, element, feature, false, mark, Some(before));
}

/// Accepts (or cancels) the other feature dialogs, as a new feature does.
fn close_other_sessions(world: &mut World) {
    if world.contains_resource::<crate::extrude::ExtrudeSession>() {
        crate::extrude::finish_session(world);
    }
    if world.contains_resource::<crate::sketch::SketchSession>() {
        crate::sketch::finish_session(world);
    }
    if world.contains_resource::<crate::boolean::BooleanSession>() {
        crate::boolean::finish(world);
    }
}

fn start(
    world: &mut World,
    element: ElementId,
    feature: FeatureId,
    is_new: bool,
    mark: usize,
    before: Option<Feature>,
) {
    world.insert_resource(VariableSession {
        element,
        feature,
        is_new,
        mark,
        before,
        value_error: None,
        name_error: None,
        mate: None,
        before_mate: None,
        draft: None,
    });
}

fn current(world: &World, s: &VariableSession) -> Option<Feature> {
    world
        .get_resource::<ActiveDocument>()?
        .doc
        .element(s.element)?
        .feature(s.feature)
        .cloned()
}

/// The edited Variable: its name in the list and its parameters (a Part Studio's feature, or an
/// assembly's mate feature).
fn edited(doc: &ActiveDocument, s: &VariableSession) -> Option<(String, VariableFeature)> {
    if let Some(d) = &s.draft {
        return Some((format!("#{}", d.var.name), d.var.clone()));
    }
    let el = doc.doc.element(s.element)?;
    match s.mate {
        Some(m) => {
            let f = el.assembly_model()?.mate(m)?;
            match &f.kind {
                MateKind::Variable(v) => Some((f.name.clone(), v.clone())),
                _ => None,
            }
        }
        None => {
            let f = el.feature(s.feature)?;
            match &f.kind {
                FeatureKind::Variable(v) => Some((f.name.clone(), v.clone())),
                _ => None,
            }
        }
    }
}

fn params(world: &World) -> Option<VariableFeature> {
    let s = world.get_resource::<VariableSession>()?;
    edited(world.get_resource::<ActiveDocument>()?, s).map(|(_, v)| v)
}

/// The variables above the one being edited.
fn above(world: &World, s: &VariableSession) -> Vec<(String, VarValue)> {
    let Some(el) = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.doc.element(s.element).cloned())
    else {
        return Vec::new();
    };
    let units = world.resource::<crate::WorkspaceUnits>().0;
    if let (Some(m), Some(asm)) = (s.mate, el.assembly_model()) {
        let mut upto = asm.clone();
        let at = upto
            .mates
            .iter()
            .position(|f| f.id == m)
            .unwrap_or(upto.mates.len());
        upto.mates.truncate(at);
        return cadrs_core::assembly::vars::defined(&el.variable_base(), &upto, &units);
    }
    let features = el.active_features();
    let before = s.draft.as_ref().map_or(s.feature, |d| d.above);
    let at = features
        .iter()
        .position(|f| f.id == before)
        .unwrap_or(features.len());
    variables::defined_with(&el.variable_base(), &features[..at], &units)
}

/// P3F.4 (A1.8): replaces an assembly's Variable, the mates whose offsets name it re-solved
/// (one undo step).
pub fn set_asm_variable(
    world: &mut World,
    element: ElementId,
    id: MateId,
    v: VariableFeature,
    _label: &str,
) -> bool {
    let Some(feature) = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.doc.element(element)?.assembly_model()?.mate(id).cloned())
        .map(|f| MateFeature {
            kind: MateKind::Variable(v),
            name: f.name.clone(),
            ..f
        })
    else {
        return false;
    };
    let feature = MateFeature {
        name: match &feature.kind {
            MateKind::Variable(v) => format!("#{}", v.name),
            _ => feature.name.clone(),
        },
        ..feature
    };
    let poses = solved_with(world, &feature);
    crate::assembly::run(
        world,
        &SetMateFeature {
            element,
            feature,
            poses,
        },
    )
}

/// The placements the assembly takes with `feature` in it and its variables refreshed.
fn solved_with(
    world: &mut World,
    feature: &MateFeature,
) -> Vec<(cadrs_core::assembly::InstanceId, cadrs_core::assembly::Pose)> {
    let units = world.resource::<crate::WorkspaceUnits>().0;
    let Some((doc_model, solids)) = crate::assembly::mate_dialog::model_and_solids(world) else {
        return Vec::new();
    };
    let mut model = doc_model.clone();
    match model.mates.iter_mut().find(|f| f.id == feature.id) {
        Some(f) => *f = feature.clone(),
        None => model.mates.push(feature.clone()),
    }
    let base = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.active_element().map(|e| e.variable_base()))
        .unwrap_or_default();
    if !cadrs_core::assembly::vars::refresh(&base, &mut model, &units) {
        return Vec::new();
    }
    let sol = cadrs_core::assembly::solve(
        &model,
        &solids,
        &cadrs_core::assembly::solver::SolveOptions::default(),
    );
    sol.changed(&doc_model)
}

fn set(world: &mut World, v: VariableFeature, label: &str) {
    let Some(mut s) = world.get_resource::<VariableSession>().cloned() else {
        return;
    };
    if let Some(d) = &mut s.draft {
        d.var = v;
        world.insert_resource(s);
        return;
    }
    if let Some(m) = s.mate {
        set_asm_variable(world, s.element, m, v, label);
        return;
    }
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    if let Err(e) = doc.execute(&SetFeature {
        element: s.element,
        feature: s.feature,
        kind: FeatureKind::Variable(v),
        label: label.into(),
    }) {
        warn!("cannot change the variable: {e}");
    }
}

/// P3F.4 (A1.8): a new Variable at the end of the active assembly's Mate Features list (its
/// toolbar's Variable button).
pub fn begin_asm_variable(world: &mut World) {
    if world.contains_resource::<VariableSession>() {
        return;
    }
    let Some(doc) = world.get_resource::<ActiveDocument>() else {
        return;
    };
    let Some(el) = doc.active_element() else {
        return;
    };
    let Some(asm) = el.assembly_model() else {
        return;
    };
    let element = el.id;
    let name = (1..)
        .map(|i| format!("var_{i}"))
        .find(|n| {
            !asm.mates
                .iter()
                .any(|f| matches!(&f.kind, MateKind::Variable(v) if v.name == *n))
        })
        .unwrap_or_default();
    let mark = doc.history.undo_len();
    let id = MateId::new();
    let feature = MateFeature::new(
        id,
        format!("#{name}"),
        MateKind::Variable(VariableFeature::length(&name, "0 mm")),
    );
    if !crate::assembly::run(
        world,
        &AddMateFeature {
            element,
            feature,
            poses: Vec::new(),
        },
    ) {
        return;
    }
    world.insert_resource(VariableSession {
        element,
        feature: FeatureId::new(),
        is_new: true,
        mark,
        before: None,
        value_error: None,
        name_error: None,
        mate: Some(id),
        before_mate: None,
        draft: None,
    });
}

fn on_asm_variable_button(
    a: On<bevy::ui_widgets::Activate>,
    q: Query<&Name>,
    mut commands: Commands,
) {
    if q.get(a.entity).map(|n| n.as_str()) == Ok("asm-variable") {
        commands.queue(begin_asm_variable);
    }
}

/// Opens an assembly's Variable for editing (a double-click on its row).
pub fn edit_asm_variable(world: &mut World, id: MateId) {
    if world.contains_resource::<VariableSession>() {
        finish(world);
    }
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    let Some(el) = doc.active_element() else {
        return;
    };
    let element = el.id;
    let Some(before) = el
        .assembly_model()
        .and_then(|a| a.mate(id))
        .filter(|f| matches!(f.kind, MateKind::Variable(_)))
        .cloned()
    else {
        return;
    };
    let mark = doc.history.undo_len();
    doc.discard_since(mark);
    world.insert_resource(VariableSession {
        element,
        feature: FeatureId::new(),
        is_new: false,
        mark,
        before: None,
        value_error: None,
        name_error: None,
        mate: Some(id),
        before_mate: Some(before),
        draft: None,
    });
}

/// ✓ / Enter: keeps the Variable if it is defined.
pub fn accept(world: &mut World) {
    let Some(s) = world.get_resource::<VariableSession>().cloned() else {
        return;
    };
    let Some((name, v)) = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| edited(d, &s))
    else {
        return;
    };
    if v.problem().is_some() || s.value_error.is_some() || s.name_error.is_some() {
        return;
    }
    if let Some(d) = &s.draft {
        world.remove_resource::<VariableSession>();
        let made = insert_variable_above(world, s.element, d.above, v);
        leave_draft(world, s.element, d, made);
        return;
    }
    let label = if s.is_new {
        format!("Insert {name}")
    } else {
        format!("Edit {name}")
    };
    if let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() {
        doc.squash_element_since(s.mark, s.element, label);
    }
    world.remove_resource::<VariableSession>();
}

/// ✕ / Esc: removes a new Variable or reverts an edit.
pub fn cancel(world: &mut World) {
    let Some(s) = world.get_resource::<VariableSession>().cloned() else {
        return;
    };
    if let Some(d) = &s.draft {
        world.remove_resource::<VariableSession>();
        leave_draft(world, s.element, d, false);
        return;
    }
    let cur = current(world, &s);
    // An assembly's Variable: the edit undone, its mates re-solved.
    if let (Some(_), Some(before)) = (s.mate, s.before_mate.clone()) {
        if let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() {
            doc.squash_element_since(s.mark, s.element, format!("Edit {}", before.name));
        }
        let now = world
            .get_resource::<ActiveDocument>()
            .and_then(|d| edited(d, &s))
            .map(|(_, v)| v);
        if let (MateKind::Variable(v), Some(now)) = (&before.kind, now)
            && *v != now
            && let Some(m) = s.mate
        {
            set_asm_variable(
                world,
                s.element,
                m,
                v.clone(),
                &format!("Cancel {}", before.name),
            );
        }
        world.remove_resource::<VariableSession>();
        return;
    }
    if let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() {
        // A rename took the uses with it: they come back first (into the step squashed below).
        if !s.is_new
            && let (Some(FeatureKind::Variable(was)), Some(FeatureKind::Variable(now))) = (
                s.before.as_ref().map(|f| &f.kind),
                cur.as_ref().map(|f| &f.kind),
            )
            && was.name != now.name
            && let Err(e) = doc.execute(&RenameVariable {
                target: VariableTarget::Feature {
                    element: s.element,
                    feature: s.feature,
                },
                from: now.name.clone(),
                to: was.name.clone(),
            })
        {
            warn!("cannot rename the variable back: {e}");
        }
        let name = cur.as_ref().map(|f| f.name.clone()).unwrap_or_default();
        if s.is_new {
            doc.discard_element_since(s.mark, s.element);
        } else {
            doc.squash_element_since(s.mark, s.element, format!("Edit {name}"));
            if let (Some(before), Some(f)) = (s.before.clone(), cur)
                && f != before
            {
                let _ = doc.execute(&ReplaceFeature {
                    element: s.element,
                    feature: before,
                    label: format!("Cancel {name}"),
                });
            }
        }
    }
    world.remove_resource::<VariableSession>();
}

/// Accepts if valid, otherwise cancels.
pub fn finish(world: &mut World) {
    accept(world);
    if world.contains_resource::<VariableSession>() {
        cancel(world);
    }
}

fn variable_keys(
    mut keys: MessageReader<KeyboardInput>,
    session: Option<Res<VariableSession>>,
    focus: Res<InputFocus>,
    q_fields: Query<(), With<cadrs_ui::KeyboardField>>,
    q_dialogs: Query<(), With<cadrs_ui::DialogRoot>>,
    mut commands: Commands,
) {
    if session.is_none() {
        keys.clear();
        return;
    }
    for k in keys.read() {
        if k.state != ButtonState::Pressed
            || !q_dialogs.is_empty()
            || focus.get().is_some_and(|e| q_fields.contains(e))
        {
            continue;
        }
        match k.shortcut_code() {
            KeyCode::Enter | KeyCode::NumpadEnter => commands.queue(accept),
            KeyCode::Escape => commands.queue(cancel),
            _ => {}
        }
    }
}

fn on_accept(
    ev: On<FeatureDialogAccept>,
    q: Query<(), With<VariableDialog>>,
    mut commands: Commands,
) {
    if q.contains(ev.entity) {
        commands.queue(accept);
    }
}

fn on_cancel(
    ev: On<FeatureDialogCancel>,
    q: Query<(), With<VariableDialog>>,
    mut commands: Commands,
) {
    if q.contains(ev.entity) {
        commands.queue(cancel);
    }
}

/// Esc in a field of a dialog asked for by a value field gives the Variable up (the keyboard
/// back in that field, so the Esc doesn't reach the feature's own dialog).
fn on_field_cancel(
    ev: On<NumberFieldCancel>,
    q: Query<(), With<Field>>,
    session: Option<Res<VariableSession>>,
    mut commands: Commands,
) {
    if q.contains(ev.entity) && session.is_some_and(|s| s.draft.is_some()) {
        commands.queue(cancel);
    }
}

fn on_type(ev: On<TabStripSelect>, q: Query<&Name>, mut commands: Commands) {
    if q.get(ev.entity).map(|n| n.as_str()) != Ok("variable-type") {
        return;
    }
    let Some(t) = VariableType::ALL.get(ev.index).copied() else {
        return;
    };
    commands.queue(move |world: &mut World| {
        let Some(mut v) = params(world) else { return };
        if v.var_type == t {
            return;
        }
        v.var_type = t;
        // A plain value takes the type's unit ("0 mm" → "0 deg").
        let bare = v
            .expr
            .split_whitespace()
            .next()
            .filter(|w| w.parse::<f64>().is_ok())
            .map(str::to_string);
        if let Some(n) = bare
            && !v.expr.contains('#')
        {
            v.expr = match t {
                VariableType::Length => format!(
                    "{n} {}",
                    world.resource::<crate::WorkspaceUnits>().0.length.symbol()
                ),
                VariableType::Angle => format!("{n} deg"),
                VariableType::Number | VariableType::Any => n,
            };
        }
        let s = world.resource::<VariableSession>().clone();
        let vars = above(world, &s);
        let units = world.resource::<crate::WorkspaceUnits>().0;
        let err = v
            .evaluate(&units, &vars)
            .err()
            .map(|e| (v.expr.clone(), e.to_string()));
        world.resource_mut::<VariableSession>().value_error = err;
        set(world, v, "Variable type");
    });
}

fn on_field(ev: On<NumberFieldCommit>, q: Query<&Field>, mut commands: Commands) {
    let Ok(field) = q.get(ev.entity).copied() else {
        return;
    };
    let text = ev.text.trim().to_string();
    let enter = ev.enter;
    commands.queue(move |world: &mut World| {
        let Some(mut v) = params(world) else { return };
        let Some(s) = world.get_resource::<VariableSession>().cloned() else {
            return;
        };
        match field {
            Field::Name => {
                let name = text.trim_start_matches('#').to_string();
                if !cadrs_sketch::units::is_variable_name(&name) {
                    world.resource_mut::<VariableSession>().name_error =
                        Some((text, tr("model-variable-name-rule")));
                    return;
                }
                world.resource_mut::<VariableSession>().name_error = None;
                if v.name == name {
                    return;
                }
                // A Part Studio's Variable: its uses below it follow (issue #849).
                if s.draft.is_none() && s.mate.is_none() {
                    let rename = RenameVariable {
                        target: VariableTarget::Feature {
                            element: s.element,
                            feature: s.feature,
                        },
                        from: v.name.clone(),
                        to: name,
                    };
                    let done = world
                        .get_resource_mut::<ActiveDocument>()
                        .map(|mut d| d.execute(&rename));
                    if let Some(Err(e)) = done {
                        world.resource_mut::<VariableSession>().name_error =
                            Some((text, e.to_string()));
                    }
                    return;
                }
                v.name = name;
                set(world, v, "Variable name");
            }
            Field::Value => {
                let vars = above(world, &s);
                let units = world.resource::<crate::WorkspaceUnits>().0;
                // A bare number gets the type's unit, as the other fields show it.
                let expr = match (text.parse::<f64>().is_ok(), v.var_type) {
                    (true, VariableType::Length) => format!("{text} {}", units.length.symbol()),
                    (true, VariableType::Angle) => format!("{text} deg"),
                    _ => text.clone(),
                };
                let mut next = VariableFeature { expr, ..v.clone() };
                match next.evaluate(&units, &vars) {
                    Ok(()) => {
                        world.resource_mut::<VariableSession>().value_error = None;
                        if next != v {
                            set(world, next, "Variable value");
                        }
                    }
                    Err(e) => {
                        world.resource_mut::<VariableSession>().value_error =
                            Some((text, e.to_string()));
                        return;
                    }
                }
            }
            Field::Description => {
                if v.description != text {
                    v.description = text;
                    set(world, v, "Variable description");
                }
            }
        }
        if enter {
            world.resource_mut::<InputFocus>().clear();
            accept(world);
        }
    });
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn sync_variable_dialog(
    doc: Option<Res<ActiveDocument>>,
    session: Option<Res<VariableSession>>,
    cache: Res<PartCache>,
    theme: Res<Theme>,
    units: Res<crate::WorkspaceUnits>,
    q_area: Query<Entity, With<ViewportArea>>,
    mut q_dialog: Query<(Entity, &BuiltFor, &mut FeatureDialogState), With<VariableDialog>>,
    mut q_fields: Query<(Entity, &Field, &mut NumberFieldState)>,
    mut q_eval: Query<(&mut Text, &mut TextColor), With<Evaluated>>,
    q_rect: Query<(&ComputedNode, &bevy::ui::UiGlobalTransform)>,
    mut commands: Commands,
) {
    let (Some(doc), Some(s)) = (doc, session) else {
        for (e, ..) in &q_dialog {
            commands.entity(e).try_despawn();
        }
        return;
    };
    let Some((title, v)) = edited(&doc, &s) else {
        return;
    };
    let v = &v;
    let asked = s.draft.as_ref().map(|d| d.field);
    // The field that asked went with its dialog: nothing to put the Variable's name in.
    if asked.is_some_and(|f| !q_rect.contains(f)) {
        commands.queue(cancel);
        return;
    }
    let error = match s.mate {
        Some(m) => doc
            .doc
            .element(s.element)
            .and_then(|e| Some((e.variable_base(), e.assembly_model()?)))
            .and_then(|(base, a)| {
                cadrs_core::assembly::vars::check(&base, a, &units.0)
                    .into_iter()
                    .find(|(id, _)| *id == m)
                    .map(|(_, w)| w)
            }),
        None => cache.errors.get(&s.feature).cloned(),
    };
    let valid = v.problem().is_none() && s.value_error.is_none() && s.name_error.is_none();
    let layout = BuiltFor(v.var_type, asked);
    let built = q_dialog.iter().next().map(|(e, k, _)| (e, *k));
    if built.is_none_or(|(_, k)| k != layout) {
        if let Some((e, _)) = built {
            commands.entity(e).try_despawn();
        }
        let Some(area) = q_area.iter().next() else {
            return;
        };
        let t = theme.clone();
        let v = v.clone();
        let at = asked.and_then(|f| under_field(f, area, &q_rect));
        let dialog = commands
            .spawn((
                VariableDialog,
                layout,
                DespawnOnExit(AppState::Document),
                FeatureDialog::new("variable-dialog")
                    .title(title.clone())
                    .valid(valid)
                    .width(232.0)
                    .body_padding(UiRect::ZERO)
                    .body(move |p| {
                        let mut strip = TabStrip::new("variable-type").compact();
                        for k in VariableType::ALL {
                            strip = strip.tab(variable_type_text(k));
                        }
                        let i = VariableType::ALL
                            .iter()
                            .position(|k| *k == v.var_type)
                            .unwrap_or(0);
                        p.spawn(strip.selected(i).build(&t));
                        p.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            padding: UiRect::new(
                                Val::Px(4.0),
                                Val::Px(4.0),
                                Val::Px(6.0),
                                Val::Px(6.0),
                            ),
                            row_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|b| {
                            b.spawn((
                                Field::Name,
                                NumberField::new("variable-name", tr("model-variable-name-field"))
                                    .text(v.name.clone())
                                    .label_width(74.0)
                                    .build(&t),
                            ));
                            b.spawn((
                                Field::Value,
                                NumberField::new("variable-value", tr("common-value"))
                                    .text(v.expr.clone())
                                    .label_width(74.0)
                                    .variables()
                                    .build(&t),
                            ));
                            b.spawn((
                                Evaluated,
                                Name::new("variable-evaluated"),
                                t.text(String::new(), 11.0, FontWeight::NORMAL, t.muted_foreground),
                                Node {
                                    margin: UiRect::new(
                                        Val::Px(78.0),
                                        Val::ZERO,
                                        Val::ZERO,
                                        Val::Px(2.0),
                                    ),
                                    ..default()
                                },
                            ));
                            b.spawn((
                                Field::Description,
                                NumberField::new("variable-description", tr("common-description"))
                                    .text(v.description.clone())
                                    .label_width(74.0)
                                    .build(&t),
                                // Text: the wheel doesn't step it ("3 holes").
                                cadrs_ui::dialog_fields::NoWheelStep,
                            ));
                        });
                    })
                    .build(&theme),
            ))
            .id();
        commands.entity(area).add_child(dialog);
        if let Some(at) = at {
            commands.queue(move |world: &mut World| {
                if let Some(mut node) = world.get_mut::<Node>(dialog) {
                    node.left = Val::Px(at.x);
                    node.top = Val::Px(at.y);
                }
                // Over the sketch's value box and the feature's own dialog.
                if let Ok(mut e) = world.get_entity_mut(dialog) {
                    e.insert((ZIndex(7), UnderField));
                }
            });
        }
        return;
    }
    // A dialog a value field asked for opens with the keyboard in it.
    if let Some(want) = s.draft.as_ref().and_then(|d| d.focus)
        && let Some((root, ..)) = q_fields.iter().find(|(_, f, _)| **f == want)
    {
        commands.queue(move |world: &mut World| {
            cadrs_ui::dialog_fields::focus_number_field(world, root);
            if let Some(mut s) = world.get_resource_mut::<VariableSession>()
                && let Some(d) = &mut s.draft
            {
                d.focus = None;
            }
        });
    }
    for (_, _, mut st) in &mut q_dialog {
        let want = FeatureDialogState {
            title: title.clone(),
            valid,
            error: error.is_some(),
        };
        if *st != want {
            *st = want;
        }
    }
    for (_, field, mut st) in &mut q_fields {
        let want = match field {
            Field::Name => match &s.name_error {
                Some((t, _)) => NumberFieldState {
                    text: t.clone(),
                    error: true,
                },
                None => NumberFieldState {
                    text: v.name.clone(),
                    error: false,
                },
            },
            Field::Value => match &s.value_error {
                Some((t, _)) => NumberFieldState {
                    text: t.clone(),
                    error: true,
                },
                None => NumberFieldState {
                    text: v.expr.clone(),
                    error: error.is_some(),
                },
            },
            Field::Description => NumberFieldState {
                text: v.description.clone(),
                error: false,
            },
        };
        if *st != want {
            *st = want;
        }
    }
    let (line, red) = match (&s.name_error, &s.value_error, &error) {
        (Some((_, why)), ..) => (why.clone(), true),
        (None, Some((_, why)), _) => (why.clone(), true),
        (None, None, Some(why)) => (why.clone(), true),
        _ => (format!("= {}", v.display(&units.0)), false),
    };
    for (mut text, mut color) in &mut q_eval {
        if text.0 != line {
            text.0 = line.clone();
        }
        let c = if red {
            theme.feature_error
        } else {
            theme.muted_foreground
        };
        if color.0 != c {
            color.0 = c;
        }
    }
}

/// Where in `area` a dialog asked for by `field` opens: its left edge under the field's, or
/// above the field where the view ends too soon below.
fn under_field(
    field: Entity,
    area: Entity,
    q_rect: &Query<(&ComputedNode, &bevy::ui::UiGlobalTransform)>,
) -> Option<Vec2> {
    /// The dialog's width and about its height, and its distance from the field.
    const SIZE: Vec2 = Vec2::new(232.0, 190.0);
    const GAP: f32 = 8.0;
    let rect = |e| {
        let (n, t) = q_rect.get(e).ok()?;
        let scale = n.inverse_scale_factor();
        Some(Rect::from_center_size(
            t.translation * scale,
            n.size() * scale,
        ))
    };
    let (f, a) = (rect(field)?, rect(area)?);
    let x = (f.min.x - a.min.x).clamp(0.0, (a.width() - SIZE.x).max(0.0));
    let below = f.max.y - a.min.y + GAP;
    let y = if below + SIZE.y <= a.height() {
        below
    } else {
        f.min.y - a.min.y - GAP - SIZE.y
    };
    Some(Vec2::new(x, y.max(0.0)))
}

/// A variable's type, in the current language (its `label()` is English).
pub fn variable_type_text(t: VariableType) -> String {
    tr(match t {
        VariableType::Length => "model-length",
        VariableType::Angle => "common-angle",
        VariableType::Number => "model-variable-type-number",
        VariableType::Any => "model-variable-type-any",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadrs_core::Document;
    use cadrs_core::document::SketchFeature;

    /// A Part Studio of `#above`, a feature with its dialog open (a Boolean's) and `#below`.
    fn dialog_app() -> (App, ElementId, FeatureId) {
        let var = |name: &str, expr: &str| {
            Feature::new(
                FeatureId::new(),
                format!("#{name}"),
                FeatureKind::Variable(VariableFeature::length(name, expr)),
            )
        };
        let mut doc = Document::new("Variables");
        let element = doc.elements[0].id;
        let feature = FeatureId::new();
        let features = doc.elements[0].features_mut().unwrap();
        features.push(var("above", "10 mm"));
        features.push(Feature::new(
            feature,
            "Sketch 1",
            FeatureKind::Sketch(SketchFeature {
                plane: Some(cadrs_sketch::PlaneRef::Top),
                disable_imprinting: true,
                geometry: cadrs_sketch::Sketch::new(),
            }),
        ));
        features.push(var("below", "4 mm"));
        let mut app = App::new();
        app.insert_resource(ActiveDocument::new(doc))
            .init_resource::<crate::WorkspaceUnits>()
            .init_resource::<ActiveVariables>()
            .init_resource::<FieldVariables>()
            .insert_resource(crate::boolean::BooleanSession {
                element,
                feature,
                is_new: false,
                mark: 0,
                before: None,
                targets_active: false,
                show_final: false,
                offset_faces_active: false,
            })
            .add_observer(on_field_new_variable)
            .add_systems(Update, sync_field_variables);
        (app, element, feature)
    }

    /// A studio's fields read its Variable features once it places an instance too.
    #[test]
    fn a_studio_that_places_an_instance_keeps_its_variables() {
        use cadrs_core::assembly::{Instance, InstanceId, InstanceSource, Pose};
        let (mut app, _, _) = dialog_app();
        app.add_systems(Update, sync_active_variables);
        let mut doc = app.world_mut().resource_mut::<ActiveDocument>();
        let other = cadrs_core::Element::part_studio("Other");
        let source = InstanceSource::Studio {
            element: other.id,
            board: None,
        };
        doc.doc.elements.push(other);
        doc.doc.elements[0].assembly.instances.push(Instance::new(
            InstanceId::new(),
            source,
            Pose::IDENTITY,
        ));
        assert!(doc.doc.elements[0].assembly_model().is_some());
        app.update();
        let vars = app.world().resource::<ActiveVariables>();
        let names: Vec<&str> = vars.0.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["above", "below"]);
    }

    fn names(w: &World, element: ElementId) -> Vec<String> {
        let doc = w.resource::<ActiveDocument>();
        let el = doc.doc.element(element).unwrap();
        el.features().iter().map(|f| f.name.clone()).collect()
    }

    /// A value field of an open dialog, showing `text`.
    fn field(w: &mut World, text: &str) -> Entity {
        let root = w
            .spawn(NumberFieldState {
                text: text.into(),
                error: false,
            })
            .id();
        w.spawn((
            NumberFieldEdit(root),
            bevy::text::EditableText::new("#"),
            cadrs_ui::VariableList::new(Vec::new()),
        ))
        .id()
    }

    #[test]
    fn a_dialog_field_lists_the_variables_above_its_feature() {
        let (mut app, ..) = dialog_app();
        app.update();
        assert_eq!(
            *app.world().resource::<FieldVariables>(),
            FieldVariables {
                variables: vec![ListedVariable {
                    name: "above".into(),
                    value: "10 mm".into(),
                }],
                new_variable: true,
            }
        );
        // No feature being edited: no New variable… (nowhere to put it).
        app.world_mut()
            .remove_resource::<crate::boolean::BooleanSession>();
        app.update();
        assert!(!app.world().resource::<FieldVariables>().new_variable);
    }

    /// Esc (✕) on the dialog a field asked for leaves the document alone.
    #[test]
    fn a_new_variable_given_up_is_not_made() {
        let (mut app, element, _) = dialog_app();
        let w = app.world_mut();
        let steps = w.resource::<ActiveDocument>().history.undo_len();
        let depth = field(w, "25 mm");
        w.trigger(NewVariable {
            entity: depth,
            name: "depth".into(),
            text: "#depth".into(),
            token: 1..6,
        });
        w.flush();
        assert!(draft(w).is_some());
        // The dialog's fields edit the Variable asked for, not the document.
        let mut v = params(w).unwrap();
        v.expr = "30 mm".into();
        set(w, v, "Variable value");
        assert_eq!(draft(w).unwrap().var.expr, "30 mm");
        cancel(w);
        assert!(!w.contains_resource::<VariableSession>());
        assert_eq!(names(w, element), ["#above", "Sketch 1", "#below"]);
        assert_eq!(w.resource::<ActiveDocument>().history.undo_len(), steps);
    }

    #[test]
    fn a_new_variable_from_a_dialog_field_holds_its_value_above_the_feature() {
        let (mut app, element, _) = dialog_app();
        let w = app.world_mut();
        let steps = w.resource::<ActiveDocument>().history.undo_len();
        let depth = field(w, "25 mm");
        w.trigger(NewVariable {
            entity: depth,
            name: "depth".into(),
            text: "#depth".into(),
            token: 1..6,
        });
        w.flush();
        // Asked for, with the field's value, but not made until its dialog is accepted.
        assert_eq!(names(w, element), ["#above", "Sketch 1", "#below"]);
        let asked = draft(w).unwrap();
        assert_eq!(
            (asked.var.name.as_str(), asked.var.expr.as_str()),
            ("depth", "25 mm")
        );
        accept(w);
        assert!(!w.contains_resource::<VariableSession>());
        assert_eq!(
            names(w, element),
            ["#above", "#depth", "Sketch 1", "#below"]
        );
        assert_eq!(w.resource::<ActiveDocument>().history.undo_len(), steps + 1);
        // A count makes a Number; a taken name falls back to var_N.
        let count = field(w, "4");
        w.trigger(NewVariable {
            entity: count,
            name: "below".into(),
            text: "2 * #below".into(),
            token: 5..10,
        });
        w.flush();
        accept(w);
        w.flush();
        // Its name is put where the one typed was.
        let mut text = w.get_mut::<EditableText>(count).unwrap();
        let edits = std::mem::take(&mut text.pending_edits);
        assert!(
            matches!(edits.last(), Some(bevy::text::TextEdit::Insert(t)) if t.as_str() == "2 * #var_1"),
            "{edits:?}"
        );
        let doc = w.resource::<ActiveDocument>();
        let vars: Vec<(String, VariableType, String)> = doc
            .doc
            .element(element)
            .unwrap()
            .features()
            .iter()
            .filter_map(|f| match &f.kind {
                FeatureKind::Variable(v) => Some((v.name.clone(), v.var_type, v.expr.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(
            vars,
            [
                ("above".into(), VariableType::Length, "10 mm".into()),
                ("depth".into(), VariableType::Length, "25 mm".into()),
                ("var_1".into(), VariableType::Number, "4".into()),
                ("below".into(), VariableType::Length, "4 mm".into()),
            ]
        );
    }
}
