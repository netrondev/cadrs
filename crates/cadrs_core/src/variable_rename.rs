//! Renaming a variable (issue #849): a Part Studio's Variable feature or a Variable Studio's
//! row gets a new name, and every expression that named it is rewritten to the new one in the
//! same undo step ([`RenameVariable`]), so nothing that used `#wall` fails as "not defined"
//! after it becomes `#wall_thickness`.
//!
//! - **What is rewritten.** Only the uses that read *this* variable. For a Variable feature:
//!   the features below it (fields, sketch dimensions and patterns, Variables, suppression
//!   variables) down to the next Variable of the same name, whose own expression still reads it
//!   and is rewritten too, and the configuration cells of the parameters of those features. For
//!   a Variable Studio row: the studio's own rows; the studios that insert it live (their rows,
//!   and the picked names of the tables that bring it in); and every Part Studio and Assembly
//!   that sees it ([`crate::document::Element::studio_variables`]), down to the first Variable
//!   of the list of the same name, with their configuration cells. A tab whose configuration or
//!   assembly Variables define the old name reads its own, and is left alone.
//! - **Refused names.** Not a variable name; the same name; a name the scope already defines
//!   (another Variable of the list, a configuration input or column, a Variable Studio's
//!   variable, an assembly Variable); and, for a studio row, a name that a tab reached by the
//!   rename already defines or names (the rewritten uses would read that one instead). Nothing
//!   changes then.

use cadrs_sketch::units::{is_variable_name, variable_names};
use uuid::Uuid;

use crate::command::{Command, CommandError, Scope};
use crate::configuration::{self as cfg, Configuration, ConfiguredParam};
use crate::document::{Document, ElementKind, Feature, FeatureKind};
use crate::ids::{ElementId, FeatureId};
use crate::variable_studio::{self as vs, studio_of};

/// The variable a [`RenameVariable`] renames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VariableTarget {
    /// A Variable feature of a Part Studio's list.
    Feature {
        element: ElementId,
        feature: FeatureId,
    },
    /// One of a Variable Studio's own rows.
    StudioRow { element: ElementId, row: Uuid },
}

impl VariableTarget {
    pub fn element(&self) -> ElementId {
        match self {
            VariableTarget::Feature { element, .. } | VariableTarget::StudioRow { element, .. } => {
                *element
            }
        }
    }
}

/// Renames a variable from `#from` to `#to` and rewrites every expression that reads it (see
/// the module docs): one undo step, "Rename #from to #to". `from` is the name it has now; a
/// target that no longer has it is refused (the table or dialog was stale).
#[derive(Debug, Clone)]
pub struct RenameVariable {
    pub target: VariableTarget,
    pub from: String,
    pub to: String,
}

impl Command for RenameVariable {
    fn label(&self) -> String {
        format!("Rename #{} to #{}", self.from, self.to)
    }
    // A studio row's uses are in other tabs.
    fn scope(&self) -> Scope {
        match self.target {
            VariableTarget::Feature { element, .. } => Scope::Element(element),
            VariableTarget::StudioRow { .. } => Scope::Whole,
        }
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        if !is_variable_name(&self.to) {
            return Err(CommandError::Invalid(format!(
                "#{}: a name is letters, digits and _ (starting with a letter)",
                self.to
            )));
        }
        if self.to == self.from {
            return Err(CommandError::Invalid(format!(
                "#{} already has that name",
                self.from
            )));
        }
        match self.target {
            VariableTarget::Feature { element, feature } => {
                self.rename_feature(doc, element, feature)
            }
            VariableTarget::StudioRow { element, row } => self.rename_row(doc, element, row),
        }
    }
}

impl RenameVariable {
    fn rename_feature(
        &self,
        doc: &mut Document,
        element: ElementId,
        feature: FeatureId,
    ) -> Result<(), CommandError> {
        let el = doc
            .element(element)
            .ok_or(CommandError::ElementNotFound(element))?;
        let features = el.features();
        let at = features
            .iter()
            .position(|f| f.id == feature)
            .ok_or_else(|| CommandError::Invalid("feature not found".into()))?;
        self.check_is_from(&features[at].kind)?;
        // Another Variable, a column, a Variable Studio's: refused as a column's name is.
        let taken = cfg::taken_names(el);
        if let Some(p) = el.configuration.name_problem(&self.to, None, &taken) {
            return Err(CommandError::Invalid(p));
        }
        let el = doc
            .element_mut(element)
            .ok_or(CommandError::ElementNotFound(element))?;
        let Some(fs) = el.features_mut() else {
            return Err(CommandError::Invalid("not a Part Studio".into()));
        };
        let f = &mut fs[at];
        if let FeatureKind::Variable(v) = &mut f.kind {
            v.name = self.to.clone();
        }
        // Listed by its name: the list follows (as SetFeature's rename).
        if f.name.starts_with('#') || f.name.starts_with("Variable ") {
            f.name = format!("#{}", self.to);
        }
        let end = shadowed_at(&fs[at + 1..], &self.from).map_or(fs.len(), |k| at + 1 + k + 1);
        let reached: Vec<FeatureId> = fs[at + 1..end].iter().map(|f| f.id).collect();
        cfg::rewrite_expressions(&mut fs[at + 1..end], &|e| {
            cfg::rename_in(e, &self.from, &self.to)
        });
        rewrite_cells(
            &mut el.configuration,
            &|p| p.target.feature().is_some_and(|f| reached.contains(&f)),
            &self.from,
            &self.to,
        );
        crate::commands::refresh_studio(doc, element);
        Ok(())
    }

    fn rename_row(
        &self,
        doc: &mut Document,
        element: ElementId,
        row: Uuid,
    ) -> Result<(), CommandError> {
        let el = doc
            .element(element)
            .ok_or(CommandError::ElementNotFound(element))?;
        let studio =
            studio_of(el).ok_or_else(|| CommandError::Invalid("not a Variable Studio".into()))?;
        let r = studio
            .row(row)
            .ok_or_else(|| CommandError::Invalid("no such variable".into()))?;
        self.check_is_from_name(&r.var.name)?;
        // The studio's own variables and those it inserts.
        let own = vs::evaluate(doc, element)
            .map(|e| e.exported)
            .unwrap_or_default();
        if own.iter().any(|e| e.var.name == self.to) {
            return Err(CommandError::Invalid(format!(
                "#{} is already a variable in {}",
                self.to, el.name
            )));
        }
        // Another studio's, which the tabs see too.
        if let Some(v) = vs::document_variables(doc)
            .into_iter()
            .find(|v| v.name == self.to)
        {
            let by = doc.element(v.studio).map_or("", |e| e.name.as_str());
            return Err(CommandError::Invalid(format!(
                "#{} is already a variable in {by}",
                self.to
            )));
        }
        let plan = self.plan_row(doc, element)?;
        for (id, tables, rows) in plan.studios {
            let Some(ElementKind::VariableStudio(s)) = doc.element_mut(id).map(|e| &mut e.kind)
            else {
                continue;
            };
            if id == element
                && let Some(r) = s.row_mut(row)
            {
                r.var.name = self.to.clone();
            }
            for t in s.inserted.iter_mut().filter(|t| tables.contains(&t.id)) {
                for n in t.only.iter_mut().filter(|n| **n == self.from) {
                    *n = self.to.clone();
                }
            }
            if rows {
                for r in &mut s.variables {
                    r.var.expr = cfg::rename_in(&r.var.expr, &self.from, &self.to);
                }
            }
        }
        let rename = |e: &str| cfg::rename_in(e, &self.from, &self.to);
        for (id, end) in plan.tabs {
            let Some(el) = doc.element_mut(id) else {
                continue;
            };
            let mut reached: Vec<FeatureId> = Vec::new();
            if let Some(fs) = el.features_mut() {
                let end = end.min(fs.len());
                reached = fs[..end].iter().map(|f| f.id).collect();
                cfg::rewrite_expressions(&mut fs[..end], &rename);
            }
            cfg::assembly_targets::rewrite_expressions(&mut el.assembly, &rename);
            rewrite_cells(
                &mut el.configuration,
                &|p| p.target.feature().is_none_or(|f| reached.contains(&f)),
                &self.from,
                &self.to,
            );
        }
        // The tabs take the new name (and refresh what reads it).
        vs::propagate(doc, None);
        Ok(())
    }

    /// What renaming a studio row changes, worked out before anything does: the studios its
    /// variable reaches the tabs through (each with the live tables that bring it in, and
    /// whether its rows read it), and the Part Studios and Assemblies that read it (each with
    /// how far down its list).
    fn plan_row(&self, doc: &Document, element: ElementId) -> Result<RowPlan, CommandError> {
        let mut studios = Vec::new();
        let mut carriers = Vec::new();
        for e in &doc.elements {
            let Some(s) = studio_of(e) else { continue };
            // Itself, and the studios that insert it, at any depth.
            if !vs::would_cycle(doc, element, e.id) {
                continue;
            }
            let tables: Vec<Uuid> = s
                .inserted
                .iter()
                .filter(|t| t.is_live() && vs::would_cycle(doc, element, t.source.element))
                .map(|t| t.id)
                .collect();
            // A studio with a row of the old name of its own reads that one.
            let rows = e.id == element || !s.variables.iter().any(|r| r.var.name == self.from);
            studios.push((e.id, tables, rows));
            carriers.push(e.id);
        }
        let mut tabs = Vec::new();
        for el in &doc.elements {
            if !matches!(
                el.kind,
                ElementKind::PartStudio { .. } | ElementKind::Assembly
            ) || !el
                .studio_variables
                .iter()
                .any(|v| v.name == self.from && carriers.contains(&v.studio))
            {
                continue;
            }
            let mates_define = |name: &str| {
                el.assembly.mates.iter().any(|m| {
                    matches!(&m.kind, crate::assembly::mate::MateKind::Variable(v) if v.name == name)
                })
            };
            // Its configuration or assembly Variables define the old name: it reads its own.
            if el.configuration.names().contains(&self.from) || mates_define(&self.from) {
                continue;
            }
            let features = el.features();
            let end = shadowed_at(features, &self.from).map_or(features.len(), |k| k + 1);
            let names_to = |e: &str| variable_names(e).iter().any(|n| *n == self.to);
            let uses_to = crate::variables::names_used(features).contains(&self.to)
                || el.assembly.mates.iter().any(|m| {
                    m.exprs.iter().any(|(_, e)| names_to(e))
                        || m.suppress_by.as_ref().is_some_and(|r| names_to(&r.expr))
                        || matches!(&m.kind, crate::assembly::mate::MateKind::Variable(v) if names_to(&v.expr))
                });
            let defines_to = el.configuration.names().contains(&self.to)
                || mates_define(&self.to)
                || features
                    .iter()
                    .any(|f| matches!(&f.kind, FeatureKind::Variable(v) if v.name == self.to));
            if uses_to || defines_to {
                return Err(CommandError::Invalid(format!(
                    "#{} is already used in {}",
                    self.to, el.name
                )));
            }
            tabs.push((el.id, end));
        }
        Ok(RowPlan { studios, tabs })
    }

    fn check_is_from(&self, kind: &FeatureKind) -> Result<(), CommandError> {
        match kind {
            FeatureKind::Variable(v) => self.check_is_from_name(&v.name),
            _ => Err(CommandError::Invalid("not a Variable".into())),
        }
    }

    fn check_is_from_name(&self, name: &str) -> Result<(), CommandError> {
        if name == self.from {
            Ok(())
        } else {
            Err(CommandError::Invalid(format!(
                "the variable is #{name}, not #{}",
                self.from
            )))
        }
    }
}

/// See [`RenameVariable::plan_row`].
struct RowPlan {
    studios: Vec<(ElementId, Vec<Uuid>, bool)>,
    /// Each tab, and the end of the part of its list that reads the variable.
    tabs: Vec<(ElementId, usize)>,
}

/// Where a list defines `name` again (a Variable of that name): the features below it read
/// that one. Its own expression still reads the one before.
fn shadowed_at(features: &[Feature], name: &str) -> Option<usize> {
    features
        .iter()
        .position(|f| matches!(&f.kind, FeatureKind::Variable(v) if v.name == name))
}

/// Rewrites `#from` as `#to` in the configuration cells of the parameters `keep` picks (a
/// parameter's cell is written into its field, where it is evaluated with the variables).
fn rewrite_cells(
    c: &mut Configuration,
    keep: &dyn Fn(&ConfiguredParam) -> bool,
    from: &str,
    to: &str,
) {
    for p in c.inputs.iter_mut().flat_map(|i| i.params.iter_mut()) {
        if p.target.is_text() || !keep(p) {
            continue;
        }
        for v in &mut p.values {
            if let cfg::CellValue::Expr(e) = v
                && e.contains('#')
            {
                *e = cfg::rename_in(e, from, to);
            }
        }
    }
}

#[cfg(test)]
mod tests;
