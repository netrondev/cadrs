//! Commands of P3.9: feature-list management (PS3, PS13): suppressing features, moving the
//! rollback bar and deleting a folder with its features.

use super::*;

/// Suppresses or unsuppresses features: a suppressed feature stays in the list (greyed, struck
/// through) but is left out of the rebuild ([`Element::active_features`]). With a [`Cascade`]
/// other than [`Cascade::Only`], the features around them follow (#851), in the same undo step.
#[derive(Debug, Clone)]
pub struct SetSuppressed {
    pub element: ElementId,
    pub features: Vec<FeatureId>,
    pub suppressed: bool,
    /// Shown in the undo menu ("Suppress Fillet 1").
    pub label: String,
    /// What happens to the features that depend on them, and that they depend on.
    pub cascade: Cascade,
    /// With a cascade: each feature's parents as the rebuild knows them
    /// ([`crate::feature_list::parent_map_with`]), from the caller's last build, so that an Add
    /// that found its part by itself follows the feature that made that part. `None`: the
    /// references alone ([`crate::feature_list::parent_map`]).
    pub parents: Option<crate::feature_list::ParentMap>,
}

/// What a [`SetSuppressed`] does to the features around the ones it names (#851): the
/// dependencies are [`SetSuppressed::parents`], followed through
/// ([`crate::feature_list::dependents`], [`crate::feature_list::prerequisites`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Cascade {
    /// Exactly the named features, nothing else: what depends on them is rebuilt and reports
    /// an error (Suppress / Unsuppress, importers).
    #[default]
    Only,
    /// Suppressing also suppresses every feature that depends on them, and records the ones
    /// that weren't suppressed already ([`Element::taken_along`]). Unsuppressing also brings
    /// back the suppressed features they depend on, and the dependents their suppression took
    /// along (Restore state): a dependent the user had suppressed by itself stays suppressed.
    RestoreState,
    /// As [`Cascade::RestoreState`], but unsuppressing brings back every suppressed dependent,
    /// also those suppressed by themselves (All features).
    AllFeatures,
}

impl Command for SetSuppressed {
    fn label(&self) -> String {
        self.label.clone()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let el = doc
            .element_mut(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        if self.features.iter().any(|f| el.feature(*f).is_none()) {
            return Err(CommandError::Invalid("feature not found".into()));
        }
        let ElementKind::PartStudio {
            features: list,
            suppressed,
            taken_along,
            ..
        } = &mut el.kind
        else {
            return Err(CommandError::Invalid("features need a Part Studio".into()));
        };
        match (self.cascade, self.suppressed) {
            (Cascade::Only, _) => {
                for f in &self.features {
                    let has = suppressed.contains(f);
                    if self.suppressed && !has {
                        suppressed.push(*f);
                    } else if !self.suppressed && has {
                        suppressed.retain(|x| x != f);
                    }
                }
            }
            (_, true) => suppress_with_dependents(
                list,
                &self.parents_of(list),
                &self.features,
                suppressed,
                taken_along,
            ),
            (cascade, false) => unsuppress_with_dependents(
                list,
                &self.parents_of(list),
                &self.features,
                cascade == Cascade::AllFeatures,
                suppressed,
                taken_along,
            ),
        }
        // In list order, so saved files don't depend on the order of the clicks.
        let order: Vec<FeatureId> = list.iter().map(|f| f.id).collect();
        suppressed.sort_by_key(|x| order.iter().position(|o| o == x));
        tidy_taken_along(suppressed, taken_along);
        taken_along.sort_by_key(|(x, _)| order.iter().position(|o| o == x));
        Ok(())
    }
}

impl SetSuppressed {
    /// [`SetSuppressed::parents`], or the references' when the caller gave none; a feature
    /// missing from the given map (added since that build) has its references'.
    fn parents_of(&self, list: &[Feature]) -> crate::feature_list::ParentMap {
        let mut map = crate::feature_list::parent_map(list);
        for (f, ps) in self.parents.iter().flatten() {
            if map.contains_key(f) {
                map.insert(*f, ps.clone());
            }
        }
        map
    }
}

/// Suppresses `features` and every feature that depends on them; each named feature records
/// the dependents it took along (those that weren't suppressed yet), after what an earlier
/// suppression of it recorded.
fn suppress_with_dependents(
    list: &[Feature],
    parents_of: &crate::feature_list::ParentMap,
    features: &[FeatureId],
    suppressed: &mut Vec<FeatureId>,
    taken_along: &mut Vec<(FeatureId, Vec<FeatureId>)>,
) {
    for f in features {
        if !suppressed.contains(f) {
            suppressed.push(*f);
        }
    }
    for f in features {
        let taken: Vec<FeatureId> = crate::feature_list::dependents(list, parents_of, &[*f])
            .into_iter()
            .filter(|d| !suppressed.contains(d))
            .collect();
        if taken.is_empty() {
            continue;
        }
        suppressed.extend(&taken);
        record(taken_along, *f, taken);
    }
}

/// Unsuppresses `features`, the suppressed features they depend on, and their suppressed
/// dependents: those their suppression took along (and, through those, what theirs took), or
/// with `all` every one. A dependent that still depends on a feature that stays suppressed
/// stays suppressed too, recorded as taken along by that feature, so that it comes back when
/// that one does. A feature that comes back as a prerequisite comes back by itself.
fn unsuppress_with_dependents(
    list: &[Feature],
    parents_of: &crate::feature_list::ParentMap,
    features: &[FeatureId],
    all: bool,
    suppressed: &mut Vec<FeatureId>,
    taken_along: &mut Vec<(FeatureId, Vec<FeatureId>)>,
) {
    let mut back: Vec<FeatureId> = features.to_vec();
    back.extend(crate::feature_list::prerequisites(
        list, parents_of, features,
    ));
    let mut dependents: Vec<FeatureId> = if all {
        crate::feature_list::dependents(list, parents_of, features)
            .into_iter()
            .filter(|d| suppressed.contains(d))
            .collect()
    } else {
        let mut out: Vec<FeatureId> = Vec::new();
        let mut todo: Vec<FeatureId> = features.to_vec();
        while let Some(f) = todo.pop() {
            for t in taken(taken_along, f) {
                if !out.contains(&t) && !features.contains(&t) {
                    out.push(t);
                    todo.push(t);
                }
            }
        }
        out
    };
    dependents.retain(|d| !back.contains(d));
    let mut stays: Vec<FeatureId> = suppressed
        .iter()
        .copied()
        .filter(|s| !back.contains(s) && !dependents.contains(s))
        .collect();
    // Hold back the dependents that need a feature that stays suppressed, until none does.
    loop {
        let held: Vec<(FeatureId, FeatureId)> = dependents
            .iter()
            .filter_map(|d| {
                let p = parents_of
                    .get(d)?
                    .iter()
                    .copied()
                    .find(|p| stays.contains(p))?;
                Some((*d, p))
            })
            .collect();
        if held.is_empty() {
            break;
        }
        for (d, p) in held {
            dependents.retain(|x| *x != d);
            stays.push(d);
            record(taken_along, p, vec![d]);
        }
    }
    for f in back.iter().chain(&dependents) {
        taken_along.retain(|(k, _)| k != f);
    }
    *suppressed = stays;
}

/// What `f`'s suppression took along, as recorded.
fn taken(taken_along: &[(FeatureId, Vec<FeatureId>)], f: FeatureId) -> Vec<FeatureId> {
    taken_along
        .iter()
        .find(|(k, _)| *k == f)
        .map(|(_, t)| t.clone())
        .unwrap_or_default()
}

/// Adds `more` to what `f`'s suppression took along.
fn record(taken_along: &mut Vec<(FeatureId, Vec<FeatureId>)>, f: FeatureId, more: Vec<FeatureId>) {
    match taken_along.iter_mut().find(|(k, _)| *k == f) {
        Some((_, t)) => {
            for m in more {
                if !t.contains(&m) {
                    t.push(m);
                }
            }
        }
        None => taken_along.push((f, more)),
    }
}

/// Keeps [`Element::taken_along`] to suppressed features, keys and values: a feature
/// unsuppressed or deleted since (by Unsuppress alone, a configuration, Delete) is forgotten.
fn tidy_taken_along(suppressed: &[FeatureId], taken_along: &mut Vec<(FeatureId, Vec<FeatureId>)>) {
    taken_along.retain_mut(|(k, t)| {
        t.retain(|x| suppressed.contains(x));
        suppressed.contains(k) && !t.is_empty()
    });
}

/// Sets or removes a feature's suppression variable (IR5.5, Dynamic suppression ▸ Suppress by
/// variable…): with `#withHole`, the feature is suppressed while `#withHole` is 0. One undo step
/// each way; the variables are evaluated again (a Variable it suppresses defines nothing below).
#[derive(Debug, Clone)]
pub struct SetSuppressByVariable {
    pub element: ElementId,
    pub feature: FeatureId,
    /// `None` removes it.
    pub rule: Option<crate::variables::SuppressByVariable>,
}

impl Command for SetSuppressByVariable {
    fn label(&self) -> String {
        match &self.rule {
            Some(r) => format!("Suppress by {}", r.label()),
            None => "Remove suppression variable".into(),
        }
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        if let Some(r) = &self.rule
            && cadrs_sketch::units::variable_names(&r.expr).is_empty()
        {
            return Err(CommandError::Invalid("pick a variable".into()));
        }
        let f = part_studio_features(doc, self.element)?
            .iter_mut()
            .find(|f| f.id == self.feature)
            .ok_or_else(|| CommandError::Invalid("feature not found".into()))?;
        f.suppress_by = self.rule.clone();
        refresh(doc, self.element);
        Ok(())
    }
}

/// Moves the rollback bar (PS13.1): `index` features stay above it (`None`, or the length of
/// the list: at the end).
#[derive(Debug, Clone)]
pub struct SetRollback {
    pub element: ElementId,
    pub index: Option<usize>,
}

impl Command for SetRollback {
    fn label(&self) -> String {
        match self.index {
            None => "Roll to end".into(),
            Some(_) => "Move rollback bar".into(),
        }
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let el = doc
            .element_mut(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        let n = el.features().len();
        let ElementKind::PartStudio { rollback, .. } = &mut el.kind else {
            return Err(CommandError::Invalid("features need a Part Studio".into()));
        };
        *rollback = match self.index {
            Some(i) if i > n => {
                return Err(CommandError::Invalid(
                    "no such place in the feature list".into(),
                ));
            }
            Some(i) if i == n => None,
            other => other,
        };
        Ok(())
    }
}

/// Deletes a folder and the features in it (PS3.3).
#[derive(Debug, Clone)]
pub struct DeleteFolder {
    pub element: ElementId,
    pub folder: FeatureId,
}

impl Command for DeleteFolder {
    fn label(&self) -> String {
        "Delete folder".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let el = doc
            .element_mut(self.element)
            .ok_or(CommandError::ElementNotFound(self.element))?;
        let inside = el
            .folders()
            .iter()
            .find(|f| f.id == self.folder)
            .map(|f| f.features.clone())
            .ok_or_else(|| CommandError::Invalid("folder not found".into()))?;
        let removed: Vec<usize> = el
            .features()
            .iter()
            .enumerate()
            .filter(|(_, f)| inside.contains(&f.id))
            .map(|(i, _)| i)
            .collect();
        if let Some(features) = el.features_mut() {
            features.retain(|f| !inside.contains(&f.id));
        }
        if let Some(folders) = el.folders_mut() {
            folders.retain(|f| f.id != self.folder);
        }
        forget_removed(doc, self.element, &removed);
        refresh(doc, self.element);
        Ok(())
    }
}

/// After features at `removed` (their indices before the removal) left the list: the rollback
/// bar keeps its place among the others, and the suppressed list forgets them.
pub(super) fn forget_removed(doc: &mut Document, element: ElementId, removed: &[usize]) {
    let Some(el) = doc.element_mut(element) else {
        return;
    };
    let ids: Vec<FeatureId> = el.features().iter().map(|f| f.id).collect();
    let n = ids.len();
    let ElementKind::PartStudio {
        rollback,
        suppressed,
        taken_along,
        ..
    } = &mut el.kind
    else {
        return;
    };
    suppressed.retain(|f| ids.contains(f));
    tidy_taken_along(suppressed, taken_along);
    if let Some(r) = rollback {
        let above = removed.iter().filter(|i| **i < *r).count();
        *r -= above;
        if *r >= n {
            *rollback = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BooleanFeature, BooleanKind, History, PartId};

    /// A Part Studio of sketches and unions: `unions` are (name, the features whose parts it
    /// takes); each feature depends on those.
    fn studio(sketches: &[&str], unions: &[(&str, &[&str])]) -> (Document, ElementId, Ids) {
        let mut doc = Document::with_part_studio("Doc");
        let el = doc.elements[0].id;
        let mut ids = Ids(Vec::new());
        let features = doc.elements[0].features_mut().unwrap();
        for n in sketches {
            let id = FeatureId::new();
            ids.0.push((n.to_string(), id));
            features.push(Feature::new(
                id,
                *n,
                FeatureKind::Sketch(Default::default()),
            ));
        }
        for (n, of) in unions {
            let id = FeatureId::new();
            let tools = of.iter().map(|o| PartId::new(ids.get(o), 0)).collect();
            ids.0.push((n.to_string(), id));
            features.push(Feature::new(
                id,
                *n,
                FeatureKind::Boolean(BooleanFeature {
                    op: BooleanKind::Union,
                    tools,
                    ..Default::default()
                }),
            ));
        }
        (doc, el, ids)
    }

    struct Ids(Vec<(String, FeatureId)>);

    impl Ids {
        fn get(&self, name: &str) -> FeatureId {
            self.0.iter().find(|(n, _)| n == name).unwrap().1
        }
        fn names(&self, of: &[FeatureId]) -> Vec<String> {
            of.iter()
                .map(|f| self.0.iter().find(|(_, x)| x == f).unwrap().0.clone())
                .collect()
        }
    }

    fn set(
        h: &mut History,
        doc: &mut Document,
        el: ElementId,
        features: Vec<FeatureId>,
        suppressed: bool,
        cascade: Cascade,
    ) {
        h.execute(
            doc,
            &SetSuppressed {
                element: el,
                features,
                suppressed,
                label: "Suppress".into(),
                cascade,
                parents: None,
            },
        )
        .unwrap();
    }

    fn suppressed(doc: &Document, el: ElementId, ids: &Ids) -> Vec<String> {
        ids.names(doc.element(el).unwrap().suppressed())
    }

    /// A ← B ← C, D ← E: suppressing A with dependents takes B and C, records them, and
    /// unsuppressing it (Restore state) brings back exactly those; undo is one step each way.
    #[test]
    fn suppress_with_dependents_and_restore() {
        let (mut doc, el, ids) =
            studio(&["A", "D"], &[("B", &["A"]), ("C", &["B"]), ("E", &["D"])]);
        let mut h = History::default();
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("A")],
            true,
            Cascade::RestoreState,
        );
        assert_eq!(suppressed(&doc, el, &ids), ["A", "B", "C"]);
        let e = doc.element(el).unwrap();
        assert_eq!(ids.names(e.taken_along(ids.get("A"))), ["B", "C"]);
        // One undo step brings the three back; redo suppresses them again.
        h.undo(&mut doc);
        assert!(suppressed(&doc, el, &ids).is_empty());
        h.redo(&mut doc);
        assert_eq!(suppressed(&doc, el, &ids), ["A", "B", "C"]);
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("A")],
            false,
            Cascade::RestoreState,
        );
        assert!(suppressed(&doc, el, &ids).is_empty());
        assert!(
            doc.element(el)
                .unwrap()
                .taken_along(ids.get("A"))
                .is_empty()
        );
    }

    /// C was suppressed by itself before A's suppression: Restore state leaves it suppressed,
    /// All features brings it back too.
    #[test]
    fn restore_state_leaves_what_was_suppressed_before() {
        let (mut doc, el, ids) = studio(&["A"], &[("B", &["A"]), ("C", &["B"])]);
        let mut h = History::default();
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("C")],
            true,
            Cascade::Only,
        );
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("A")],
            true,
            Cascade::RestoreState,
        );
        assert_eq!(suppressed(&doc, el, &ids), ["A", "B", "C"]);
        assert_eq!(
            ids.names(doc.element(el).unwrap().taken_along(ids.get("A"))),
            ["B"]
        );
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("A")],
            false,
            Cascade::RestoreState,
        );
        assert_eq!(suppressed(&doc, el, &ids), ["C"]);
        h.undo(&mut doc);
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("A")],
            false,
            Cascade::AllFeatures,
        );
        assert!(suppressed(&doc, el, &ids).is_empty());
    }

    /// Unsuppressing a dependent brings back the suppressed features it needs, by themselves:
    /// the other dependents of their suppression stay suppressed.
    #[test]
    fn unsuppress_brings_back_prerequisites() {
        let (mut doc, el, ids) = studio(&["A"], &[("B", &["A"]), ("C", &["B"]), ("F", &["A"])]);
        let mut h = History::default();
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("A")],
            true,
            Cascade::RestoreState,
        );
        assert_eq!(suppressed(&doc, el, &ids), ["A", "B", "C", "F"]);
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("C")],
            false,
            Cascade::RestoreState,
        );
        assert_eq!(suppressed(&doc, el, &ids), ["F"]);
        // A is back, so its record is gone; F stays suppressed by itself.
        assert!(
            doc.element(el)
                .unwrap()
                .taken_along(ids.get("A"))
                .is_empty()
        );
    }

    /// U takes the parts of A and of D. A and D are each suppressed with dependents; bringing A
    /// back leaves U suppressed (it still needs D), now recorded under D, so that it comes back
    /// with D.
    #[test]
    fn a_dependent_waits_for_its_other_parent() {
        let (mut doc, el, ids) = studio(&["A", "D"], &[("U", &["A", "D"])]);
        let mut h = History::default();
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("A")],
            true,
            Cascade::RestoreState,
        );
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("D")],
            true,
            Cascade::RestoreState,
        );
        assert!(
            doc.element(el)
                .unwrap()
                .taken_along(ids.get("D"))
                .is_empty()
        );
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("A")],
            false,
            Cascade::RestoreState,
        );
        assert_eq!(suppressed(&doc, el, &ids), ["D", "U"]);
        assert_eq!(
            ids.names(doc.element(el).unwrap().taken_along(ids.get("D"))),
            ["U"]
        );
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("D")],
            false,
            Cascade::RestoreState,
        );
        assert!(suppressed(&doc, el, &ids).is_empty());
    }

    /// Plain Unsuppress of a taken-along feature forgets it in the record; the record and the
    /// suppression are saved with the document, and a file without a record reads as none.
    #[test]
    fn the_record_follows_plain_changes_and_is_saved() {
        let (mut doc, el, ids) = studio(&["A"], &[("B", &["A"]), ("C", &["B"])]);
        let mut h = History::default();
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("A")],
            true,
            Cascade::RestoreState,
        );
        set(
            &mut h,
            &mut doc,
            el,
            vec![ids.get("C")],
            false,
            Cascade::Only,
        );
        assert_eq!(
            ids.names(doc.element(el).unwrap().taken_along(ids.get("A"))),
            ["B"]
        );
        let text = ron::to_string(&doc).unwrap();
        assert!(text.contains("taken_along"));
        let back: Document = ron::from_str(&text).unwrap();
        assert_eq!(
            ids.names(back.element(el).unwrap().taken_along(ids.get("A"))),
            ["B"]
        );
        // Without the field (a file saved before #851): nothing was taken along.
        let (plain, el2, ids2) = studio(&["A"], &[]);
        let text = ron::to_string(&plain).unwrap();
        assert!(!text.contains("taken_along"));
        let back: Document = ron::from_str(&text).unwrap();
        assert!(
            back.element(el2)
                .unwrap()
                .taken_along(ids2.get("A"))
                .is_empty()
        );
    }
}
