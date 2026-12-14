//! Assembly commands (P3B.1). Each edits one Assembly tab ([`Scope::Element`]), so it is one
//! undo step: Undo removes inserted instances one by one, as the Insert dialog's "Undo to
//! remove instances" does.

use crate::command::{Command, CommandError, Scope};
use crate::document::Document;
use crate::ids::ElementId;

use super::mate::{MateFeature, MateId, MateKind};
use super::{Assembly, Instance, InstanceId, Pose};

pub(crate) fn assembly_mut(
    doc: &mut Document,
    element: ElementId,
) -> Result<&mut Assembly, CommandError> {
    doc.element_mut(element)
        .ok_or(CommandError::ElementNotFound(element))?
        .assembly_slot_mut()
        .ok_or_else(|| CommandError::Invalid("not a studio".into()))
}

/// [`check_ids`] of instances a person placed: a part the studio's own features build
/// ([`Instance::own`]) is not deleted, hidden or freed as an instance.
fn check_placed(asm: &Assembly, ids: &[InstanceId]) -> Result<(), CommandError> {
    check_ids(asm, ids)?;
    match ids
        .iter()
        .find(|i| asm.instance(**i).is_some_and(|i| i.own))
    {
        Some(_) => Err(CommandError::Invalid(
            "a part this studio builds is not an instance".into(),
        )),
        None => Ok(()),
    }
}

fn check_ids(asm: &Assembly, ids: &[InstanceId]) -> Result<(), CommandError> {
    if ids.is_empty() {
        return Err(CommandError::Invalid("no instances".into()));
    }
    match ids.iter().find(|i| asm.instance(**i).is_none()) {
        Some(i) => Err(CommandError::Invalid(format!("instance {i} not found"))),
        None => Ok(()),
    }
}

/// Inserts an instance (Insert dialog, A2.3). It gets the next number of its source
/// (`<n>`); its source must be a part of a Part Studio of the document.
#[derive(Debug, Clone)]
pub struct InsertInstance {
    pub element: ElementId,
    pub instance: Instance,
}

impl Command for InsertInstance {
    fn label(&self) -> String {
        "Insert instance".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        // A configured instance: checked against its Part Studio; its source names the
        // configured copy, made after the command ([`crate::configuration::refresh_copies`]).
        let mut completed = None;
        // An instance of a configured Part Studio (a part, or the whole studio) takes the
        // studio's active configuration when it isn't given one: it then keeps it, whatever
        // the studio shows later.
        let mut defaulted = None;
        if self.instance.configuration.is_none()
            && let super::InstanceSource::Part { element, .. }
            | super::InstanceSource::Studio {
                element,
                board: None,
            } = self.instance.source
            && let Some(e) = doc.elements.iter().find(|e| e.id == element)
            && !e.configuration.is_empty()
        {
            defaulted = Some(crate::configuration::InstanceConfiguration {
                studio: element,
                values: e.configuration.active.clone(),
            });
        }
        let given = self.instance.configuration.clone().or(defaulted);
        let src = match &given {
            Some(c) => {
                let studio = doc
                    .elements
                    .iter()
                    .find(|e| e.id == c.studio)
                    .ok_or_else(|| {
                        CommandError::Invalid("the configured Part Studio is not a tab".into())
                    })?;
                for (input, v) in &c.values.0 {
                    studio
                        .configuration
                        .input(*input)
                        .ok_or_else(|| CommandError::Invalid("no such configuration input".into()))?
                        .check_value(v)
                        .map_err(CommandError::Invalid)?;
                }
                completed = Some(studio.configuration.complete(&c.values));
                c.studio
            }
            None => self.instance.source.element(),
        };
        // A studio's own parts are in it already: only as its mates' ground.
        if src == self.element && !self.instance.own {
            return Err(CommandError::Invalid(
                "a studio can't hold an instance of its own".into(),
            ));
        }
        if self.instance.own
            && !matches!(self.instance.source, super::InstanceSource::Part { element, part }
                if element == self.element
                    && self.instance.id == super::structure::own_part_instance(part))
        {
            return Err(CommandError::Invalid("not a part of this studio".into()));
        }
        match self.instance.source {
            super::InstanceSource::Part { .. } => {
                if !doc.element(src).is_some_and(|e| {
                    matches!(e.kind, crate::document::ElementKind::PartStudio { .. })
                }) {
                    return Err(CommandError::Invalid(
                        "the source is not a Part Studio of this document".into(),
                    ));
                }
            }
            // A17.2: another Assembly tab, which must not be (or contain) this one.
            // A2.4: a whole Part Studio as one rigid instance.
            super::InstanceSource::Studio { board: None, .. } => {
                if !doc.element(src).is_some_and(|e| {
                    matches!(e.kind, crate::document::ElementKind::PartStudio { .. })
                }) {
                    return Err(CommandError::Invalid(
                        "the source is not a Part Studio of this document".into(),
                    ));
                }
                if self.instance.parts.is_empty() {
                    return Err(CommandError::Invalid(
                        "a rigid Part Studio instance needs a part".into(),
                    ));
                }
            }
            // A PCB Studio's board designed in cadrs.
            super::InstanceSource::Studio { board: Some(b), .. } => {
                if doc
                    .element(src)
                    .and_then(|e| e.pcb())
                    .and_then(|s| s.board(b))
                    .is_none()
                {
                    return Err(CommandError::Invalid(
                        "the source is not a board of a PCB Studio of this document".into(),
                    ));
                }
                if self.instance.parts.is_empty() {
                    return Err(CommandError::Invalid(
                        "a rigid Part Studio instance needs a part".into(),
                    ));
                }
            }
            super::InstanceSource::Assembly { .. } => {
                if !doc.element(src).is_some_and(|e| e.is_studio()) {
                    return Err(CommandError::Invalid(
                        "the source is not a studio of this document".into(),
                    ));
                }
                if super::structure::contains_assembly(doc, src, self.element) {
                    return Err(CommandError::Invalid(
                        "an assembly can't contain itself".into(),
                    ));
                }
            }
        }
        let doc_id = doc.id;
        let asm = assembly_mut(doc, self.element)?;
        if asm.instance(self.instance.id).is_some() {
            return Err(CommandError::Invalid("instance id already in use".into()));
        }
        let mut inst = self.instance.clone();
        inst.configuration = given;
        if let (Some(c), Some(v)) = (&mut inst.configuration, completed) {
            c.values = v;
        }
        if let Some(c) = &inst.configuration {
            let id = c.copy_id();
            match &mut inst.source {
                super::InstanceSource::Part { element, .. }
                | super::InstanceSource::Studio { element, .. } => *element = id,
                super::InstanceSource::Assembly { .. } => {}
            }
        }
        inst.index = asm.next_index_of(doc_id, &inst);
        let had = asm.instances.iter().any(|i| i.configuration.is_some());
        asm.instances.push(inst);
        crate::configuration::show_bom_column(asm, had);
        Ok(())
    }
}

/// Deletes instances (the instance menu's Delete).
#[derive(Debug, Clone)]
pub struct DeleteInstances {
    pub element: ElementId,
    pub instances: Vec<InstanceId>,
}

impl Command for DeleteInstances {
    fn label(&self) -> String {
        "Delete instances".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        // The parts of deleted subassemblies are gone too.
        let mut gone = self.instances.clone();
        if let Some(asm) = doc.element(self.element).and_then(|e| e.assembly_model()) {
            gone.extend(
                super::structure::occurrences(doc, asm)
                    .into_iter()
                    .filter(|o| self.instances.contains(&o.top))
                    .map(|o| o.id),
            );
        }
        let asm = assembly_mut(doc, self.element)?;
        check_placed(asm, &self.instances)?;
        // P3B.8: a Replicate whose seed (or the seed mate's other instance) goes takes its copies
        // with it; a copy deleted leaves it.
        let mut with: Vec<InstanceId> = Vec::new();
        for f in &asm.mates {
            let MateKind::Replicate(r) = &f.kind else {
                continue;
            };
            let seed_mate_gone = asm
                .mate(r.seed_mate)
                .is_none_or(|m| m.instances().iter().any(|i| gone.contains(i)));
            if gone.contains(&r.seed) || seed_mate_gone {
                with.extend(r.instances.iter().copied());
            }
        }
        // A pattern's copies of a seed that goes go with it.
        for p in asm.mates.iter().filter_map(|f| f.pattern()) {
            with.extend(
                p.copies
                    .iter()
                    .filter(|c| gone.contains(&c.seed))
                    .map(|c| c.instance),
            );
        }
        // A pattern whose direction is on an instance that goes keeps it where it is now.
        let poses: std::collections::HashMap<InstanceId, super::Pose> =
            asm.instances.iter().map(|i| (i.id, i.pose)).collect();
        for f in asm.mates.iter_mut() {
            if let MateKind::Pattern(p) = &mut f.kind
                && !p.direction.is_origin()
                && gone.contains(&p.direction.instance)
            {
                let pose = poses
                    .get(&p.direction.instance)
                    .copied()
                    .unwrap_or_default();
                let frame = p.direction.local_frame(None).moved(&pose);
                p.direction = super::connector::MateConnector::at(InstanceId::ORIGIN, frame);
            }
        }
        gone.extend(with.iter().copied());
        let gone_top: Vec<InstanceId> = self.instances.iter().chain(with.iter()).copied().collect();
        asm.instances.retain(|i| !gone_top.contains(&i.id));
        for v in &mut asm.exploded_views {
            for st in &mut v.steps {
                st.instances.retain(|i| !gone_top.contains(i));
            }
            v.steps.retain(|st| !st.instances.is_empty());
        }
        // Their mates go too; a group loses them (and goes when fewer than two are left).
        let gone = &gone;
        // P3B.7: their explicit connectors go, and the mates on them.
        let lost: Vec<super::connector::LocalConnectorId> = asm
            .connectors
            .iter()
            .filter(|c| gone.contains(&c.connector.instance))
            .map(|c| c.id)
            .collect();
        asm.connectors.retain(|c| !lost.contains(&c.id));
        let on_lost = |c: &super::connector::MateConnector| matches!(c.anchor, super::connector::ConnectorAnchor::Local { id } if lost.contains(&id));
        asm.mates.retain_mut(|f| match &mut f.kind {
            MateKind::Mate(m) => !m
                .connectors
                .iter()
                .any(|c| gone.contains(&c.instance) || on_lost(c)),
            MateKind::Group { instances } => {
                instances.retain(|i| !gone.contains(i));
                instances.len() >= 2
            }
            MateKind::Relation(_) | MateKind::Variable(_) => true,
            MateKind::Fix { instance, .. } => !gone.contains(instance),
            MateKind::Replicate(r) => {
                if gone.contains(&r.seed) {
                    return false;
                }
                let keep: Vec<bool> = r.instances.iter().map(|i| !gone.contains(i)).collect();
                let mut k = keep.iter();
                r.targets.retain(|_| *k.next().unwrap_or(&true));
                let mut k = keep.iter();
                r.instances.retain(|_| *k.next().unwrap_or(&true));
                !r.instances.is_empty()
            }
            MateKind::Pattern(p) => {
                p.seeds.retain(|i| !gone.contains(i));
                p.skipped.retain(|(s, _)| !gone.contains(s));
                // A copy deleted on its own is a skipped place.
                for c in &p.copies {
                    if gone.contains(&c.instance) && !gone.contains(&c.seed) {
                        p.skipped.push((c.seed, c.step));
                    }
                }
                p.copies
                    .retain(|c| !gone.contains(&c.instance) && !gone.contains(&c.seed));
                !p.seeds.is_empty()
            }
        });
        // A Replicate whose seed mate went goes too.
        let mates: Vec<MateId> = asm.mates.iter().map(|m| m.id).collect();
        asm.retain_mates(
            |f| !matches!(&f.kind, MateKind::Replicate(r) if !mates.contains(&r.seed_mate)),
        );
        // P3B.9: a relation goes with its mates.
        asm.drop_orphan_relations();
        super::folders::tidy(asm);
        asm.prune_own();
        // #278: so do the machine's axes, actuators and mounts on them.
        super::machine::commands::prune(doc, self.element);
        prune_node_layout(doc, self.element);
        Ok(())
    }
}

/// Places instances (triad drags, Move to origin, Align / Anti-align with Z, rotate 90° / 180°,
/// the Insert dialog's click placement).
#[derive(Debug, Clone)]
pub struct MoveInstances {
    pub element: ElementId,
    pub poses: Vec<(InstanceId, Pose)>,
    /// "Move to origin", "Anti-align with Z", …
    pub label: String,
}

impl Command for MoveInstances {
    fn label(&self) -> String {
        self.label.clone()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        if self.poses.is_empty() {
            return Err(CommandError::Invalid("no instances".into()));
        }
        // A placement that isn't a number never reaches the document (#191: a diverged drag
        // saved NaN placements).
        if self.poses.iter().any(|(_, p)| !p.is_finite()) {
            return Err(CommandError::Invalid("a placement is not a number".into()));
        }
        // Top-level instances, or parts of subassemblies (the solver's placements).
        super::structure::place(doc, self.element, &self.poses)
    }
}

/// Hides or shows instances (the eye, Hide, Hide other / all instances, Show all, Y, Shift+Y).
#[derive(Debug, Clone)]
pub struct SetInstancesHidden {
    pub element: ElementId,
    pub instances: Vec<InstanceId>,
    pub hidden: bool,
}

impl Command for SetInstancesHidden {
    fn label(&self) -> String {
        if self.hidden {
            "Hide instances".into()
        } else {
            "Show instances".into()
        }
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let asm = assembly_mut(doc, self.element)?;
        check_placed(asm, &self.instances)?;
        for i in &mut asm.instances {
            if self.instances.contains(&i.id) {
                i.hidden = self.hidden;
            }
        }
        Ok(())
    }
}

/// Disables or enables instances (#843: Disable / Enable in the instance menu, the MCP tool
/// `set_instances`): see [`Instance::disabled`](super::Instance::disabled).
#[derive(Debug, Clone)]
pub struct SetInstancesDisabled {
    pub element: ElementId,
    pub instances: Vec<InstanceId>,
    pub disabled: bool,
}

impl Command for SetInstancesDisabled {
    fn label(&self) -> String {
        if self.disabled {
            "Disable instances".into()
        } else {
            "Enable instances".into()
        }
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let asm = assembly_mut(doc, self.element)?;
        check_placed(asm, &self.instances)?;
        for i in &mut asm.instances {
            if self.instances.contains(&i.id) {
                i.disabled = self.disabled;
            }
        }
        Ok(())
    }
}

/// Fixes or unfixes instances (A3.7).
#[derive(Debug, Clone)]
pub struct SetInstancesFixed {
    pub element: ElementId,
    pub instances: Vec<InstanceId>,
    pub fixed: bool,
}

impl Command for SetInstancesFixed {
    fn label(&self) -> String {
        if self.fixed {
            "Fix".into()
        } else {
            "Unfix".into()
        }
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let asm = assembly_mut(doc, self.element)?;
        check_placed(asm, &self.instances)?;
        for i in &mut asm.instances {
            if self.instances.contains(&i.id) {
                i.fixed = self.fixed;
            }
        }
        Ok(())
    }
}

/// Drops the node view's places of instances and mates that are gone.
fn prune_node_layout(doc: &mut Document, element: ElementId) {
    let Some(el) = doc.element_mut(element) else {
        return;
    };
    let asm = el.assembly.clone();
    let layout = match &mut el.kind {
        crate::document::ElementKind::PartStudio { node_layout, .. } => node_layout.as_deref_mut(),
        _ => el.assembly.node_layout.as_deref_mut(),
    };
    if let Some(layout) = layout {
        layout.instances.retain(|i, _| asm.instance(*i).is_some());
        layout.mates.retain(|m, _| asm.mate(*m).is_some());
        layout.expanded.retain(|i| asm.instance(*i).is_some());
    }
}

/// The most bodies one feature is looked through for, when a mate names one ([`ground_named`]).
const OWN_PARTS_MOST: u32 = 4096;

/// Makes ground of the studio's own parts `f` names that aren't yet ([`Instance::own_part`]),
/// whichever tool made the mate.
fn ground_named(doc: &mut Document, element: ElementId, f: &MateFeature) {
    let Some(el) = doc.element(element).filter(|e| e.has_own_parts()) else {
        return;
    };
    let missing: Vec<InstanceId> = f
        .instances()
        .into_iter()
        .filter(|i| el.assembly.instance(*i).is_none())
        .collect();
    if missing.is_empty() {
        return;
    }
    // (By what a part's id can be, not by a rebuild: a command doesn't wait for the kernel.)
    let own: Vec<crate::ids::PartId> = el
        .part_features()
        .iter()
        .flat_map(|f| (0..OWN_PARTS_MOST).map(|k| crate::ids::PartId::new(f.id, k)))
        .filter(|p| missing.contains(&super::structure::own_part_instance(*p)))
        .collect();
    if let Some(asm) = doc.element_mut(element).and_then(|e| e.assembly_slot_mut()) {
        for part in own {
            asm.instances.push(Instance::own_part(element, part));
        }
    }
}

fn check_feature(doc: &Document, element: ElementId, f: &MateFeature) -> Result<(), CommandError> {
    let asm = doc
        .element(element)
        .and_then(|e| e.studio_assembly())
        .ok_or_else(|| CommandError::Invalid("not a studio".into()))?;
    // A mate names occurrences (parts inside subassemblies too); a group, top-level instances.
    match &f.kind {
        MateKind::Mate(m) => {
            let occ: std::collections::HashSet<InstanceId> =
                super::structure::occurrences(doc, asm)
                    .into_iter()
                    .map(|o| o.id)
                    .collect();
            // P3B.7: the Origin (A16.3) is a mate's instance too.
            if let Some(c) = m.all_connectors().find(|c| {
                !c.is_origin() && !occ.contains(&c.instance) && asm.instance(c.instance).is_none()
            }) {
                return Err(CommandError::Invalid(format!(
                    "instance {} not found",
                    c.instance
                )));
            }
        }
        MateKind::Group { .. }
        | MateKind::Replicate(_)
        | MateKind::Pattern(_)
        | MateKind::Fix { .. } => check_ids(asm, &f.instances())?,
        // P3B.9: a relation's mates must be there and fit its type.
        MateKind::Relation(r) => {
            if let Some(why) = super::relation::check(r, &asm.mates) {
                return Err(CommandError::Invalid(why));
            }
        }
        MateKind::Variable(v) => {
            if let Some(why) = v.problem() {
                return Err(CommandError::Invalid(why.into()));
            }
        }
    }
    match &f.kind {
        // A12.1, A12.2: one or two tabs, and no instance both a tab and a width.
        MateKind::Mate(m) if m.mate_type == super::mate::MateType::Width => {
            if m.tabs.is_empty() || m.tabs.len() > 2 {
                Err(CommandError::Invalid(
                    "a Width mate needs one or two tabs".into(),
                ))
            } else if m
                .tabs
                .iter()
                .any(|t| m.connectors.iter().any(|w| w.instance == t.instance))
            {
                Err(CommandError::Invalid(
                    "an instance can't be both a tab and a width".into(),
                ))
            } else {
                Ok(())
            }
        }
        MateKind::Mate(m) if m.connectors[0].instance == m.connectors[1].instance => {
            Err(CommandError::Invalid("a mate needs two instances".into()))
        }
        MateKind::Group { instances } if instances.len() < 2 => {
            Err(CommandError::Invalid("a group needs two instances".into()))
        }
        _ => Ok(()),
    }
}

/// Makes the studio's own parts `parts` ground for mates ([`Instance::own_part`]): run before
/// the command that adds a mate on one. Those no mate names go again with the mate
/// ([`Assembly::prune_own`]).
#[derive(Debug, Clone)]
pub struct GroundOwnParts {
    pub element: ElementId,
    pub parts: Vec<crate::ids::PartId>,
}

impl Command for GroundOwnParts {
    fn label(&self) -> String {
        "Mate to a part of the studio".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let asm = assembly_mut(doc, self.element)?;
        for part in &self.parts {
            let own = Instance::own_part(self.element, *part);
            if asm.instance(own.id).is_none() {
                asm.instances.push(own);
            }
        }
        Ok(())
    }
}

/// Adds a mate or a group (✓ of the mate or Group dialog, A6.3, A13.2) at the end of the Mate
/// Features list, with the placements the solver found for it: one undo step.
#[derive(Debug, Clone)]
pub struct AddMateFeature {
    pub element: ElementId,
    pub feature: MateFeature,
    pub poses: Vec<(InstanceId, Pose)>,
}

impl Command for AddMateFeature {
    fn label(&self) -> String {
        format!("Add {}", self.feature.name)
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        ground_named(doc, self.element, &self.feature);
        check_feature(doc, self.element, &self.feature)?;
        let asm = assembly_mut(doc, self.element)?;
        if asm.mate(self.feature.id).is_some() {
            return Err(CommandError::Invalid("mate id already in use".into()));
        }
        asm.mates.push(self.feature.clone());
        // P3F.4: offsets naming variables follow them.
        let units = doc.units;
        let base = doc
            .element(self.element)
            .map(|e| e.mate_variable_base(&units))
            .unwrap_or_default();
        if let Ok(asm) = assembly_mut(doc, self.element) {
            super::vars::refresh(&base, asm, &units);
        }
        super::structure::place(doc, self.element, &self.poses)
    }
}

/// Replaces a mate or a group (its dialog's ✓ after an edit), with the solved placements.
#[derive(Debug, Clone)]
pub struct SetMateFeature {
    pub element: ElementId,
    pub feature: MateFeature,
    pub poses: Vec<(InstanceId, Pose)>,
}

impl Command for SetMateFeature {
    fn label(&self) -> String {
        format!("Edit {}", self.feature.name)
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        ground_named(doc, self.element, &self.feature);
        check_feature(doc, self.element, &self.feature)?;
        let asm = assembly_mut(doc, self.element)?;
        let Some(slot) = asm.mates.iter_mut().find(|m| m.id == self.feature.id) else {
            return Err(CommandError::Invalid("mate not found".into()));
        };
        *slot = self.feature.clone();
        asm.prune_own();
        // P3F.4: a changed variable reaches the offsets that name it.
        let units = doc.units;
        let base = doc
            .element(self.element)
            .map(|e| e.mate_variable_base(&units))
            .unwrap_or_default();
        if let Ok(asm) = assembly_mut(doc, self.element) {
            super::vars::refresh(&base, asm, &units);
        }
        super::structure::place(doc, self.element, &self.poses)
    }
}

/// Adds or replaces an assembly's own explicit mate connector (P3B.7, A22.2: the Mate connector
/// dialog's ✓ in an assembly): one undo step.
#[derive(Debug, Clone)]
pub struct SetLocalConnector {
    pub element: ElementId,
    pub connector: super::connector::LocalConnector,
}

impl Command for SetLocalConnector {
    fn label(&self) -> String {
        format!("Mate connector: {}", self.connector.name)
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let asm = doc
            .element(self.element)
            .and_then(|e| e.studio_assembly())
            .ok_or_else(|| CommandError::Invalid("not an assembly".into()))?;
        let owner = self.connector.connector.instance;
        let occ: std::collections::HashSet<InstanceId> = super::structure::occurrences(doc, asm)
            .into_iter()
            .map(|o| o.id)
            .collect();
        if !occ.contains(&owner) && asm.instance(owner).is_none() {
            return Err(CommandError::Invalid(format!("instance {owner} not found")));
        }
        let asm = assembly_mut(doc, self.element)?;
        let after = asm.mates.len();
        match asm
            .connectors
            .iter_mut()
            .find(|c| c.id == self.connector.id)
        {
            // An edit keeps its place in the list.
            Some(slot) => {
                *slot = super::connector::LocalConnector {
                    listed_after: self.connector.listed_after.or(slot.listed_after),
                    ..self.connector.clone()
                }
            }
            // A new one comes after the mate features there are.
            None => asm.connectors.push(super::connector::LocalConnector {
                listed_after: self.connector.listed_after.or(Some(after)),
                ..self.connector.clone()
            }),
        }
        Ok(())
    }
}

/// Deletes an assembly's own explicit mate connector, and the mates on it.
#[derive(Debug, Clone)]
pub struct DeleteLocalConnector {
    pub element: ElementId,
    pub id: super::connector::LocalConnectorId,
}

impl Command for DeleteLocalConnector {
    fn label(&self) -> String {
        "Delete mate connector".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let asm = assembly_mut(doc, self.element)?;
        if asm.local_connector(self.id).is_none() {
            return Err(CommandError::Invalid("mate connector not found".into()));
        }
        asm.connectors.retain(|c| c.id != self.id);
        let id = self.id;
        asm.retain_mates(|f| {
            !f.mate().is_some_and(|m| m.all_connectors().any(|c| matches!(c.anchor, super::connector::ConnectorAnchor::Local { id: x } if x == id)))
        });
        super::folders::tidy(asm);
        // #278: a machine's mount on it goes, and the axes of the mates that went.
        super::machine::commands::prune(doc, self.element);
        Ok(())
    }
}

/// Deletes mates and groups (the mate menu's Delete).
#[derive(Debug, Clone)]
pub struct DeleteMateFeatures {
    pub element: ElementId,
    pub mates: Vec<MateId>,
}

impl Command for DeleteMateFeatures {
    fn label(&self) -> String {
        "Delete mates".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let asm = assembly_mut(doc, self.element)?;
        if self.mates.is_empty() || self.mates.iter().any(|m| asm.mate(*m).is_none()) {
            return Err(CommandError::Invalid("mate not found".into()));
        }
        // P3B.8: a Replicate deleted takes its copies; so does deleting its seed mate.
        let mut copies: Vec<InstanceId> = Vec::new();
        for f in &asm.mates {
            if let MateKind::Replicate(r) = &f.kind
                && (self.mates.contains(&f.id) || self.mates.contains(&r.seed_mate))
            {
                copies.extend(r.instances.iter().copied());
            }
            if let MateKind::Pattern(p) = &f.kind
                && self.mates.contains(&f.id)
            {
                copies.extend(p.instances());
            }
        }
        // A Fix deleted lets its instance go.
        let freed: Vec<InstanceId> = asm
            .mates
            .iter()
            .filter(|m| self.mates.contains(&m.id))
            .filter_map(|m| match &m.kind {
                MateKind::Fix { instance, .. } => Some(*instance),
                _ => None,
            })
            .collect();
        for i in asm.instances.iter_mut() {
            if freed.contains(&i.id) {
                i.fixed = false;
            }
        }
        asm.retain_mates(|m| {
            !self.mates.contains(&m.id)
                && !matches!(&m.kind, MateKind::Replicate(r) if self.mates.contains(&r.seed_mate))
        });
        // P3B.9: a relation goes with its mates.
        asm.drop_orphan_relations();
        if !copies.is_empty() {
            asm.instances.retain(|i| !copies.contains(&i.id));
            for v in &mut asm.exploded_views {
                for st in &mut v.steps {
                    st.instances.retain(|i| !copies.contains(i));
                }
                v.steps.retain(|st| !st.instances.is_empty());
            }
        }
        asm.prune_own();
        super::folders::tidy(asm);
        // #278: the machine's axes and actuators on the deleted mates go with them.
        super::machine::commands::prune(doc, self.element);
        prune_node_layout(doc, self.element);
        Ok(())
    }
}

/// Renames a mate or a group (the mate menu's Rename, A6.13).
#[derive(Debug, Clone)]
pub struct RenameMateFeature {
    pub element: ElementId,
    pub mate: MateId,
    pub name: String,
}

impl Command for RenameMateFeature {
    fn label(&self) -> String {
        "Rename mate".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err(CommandError::Invalid("a mate needs a name".into()));
        }
        let asm = assembly_mut(doc, self.element)?;
        let f = asm
            .mates
            .iter_mut()
            .find(|m| m.id == self.mate)
            .ok_or_else(|| CommandError::Invalid("mate not found".into()))?;
        f.name = name.to_string();
        Ok(())
    }
}

/// Suppresses or unsuppresses mates and groups (the mate menu's Suppress, A6.13): a suppressed
/// mate stays in the list and is ignored by the solver.
#[derive(Debug, Clone)]
pub struct SetMatesSuppressed {
    pub element: ElementId,
    pub mates: Vec<MateId>,
    pub suppressed: bool,
}

impl Command for SetMatesSuppressed {
    fn label(&self) -> String {
        if self.suppressed {
            "Suppress mates".into()
        } else {
            "Unsuppress mates".into()
        }
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let asm = assembly_mut(doc, self.element)?;
        if self.mates.is_empty() || self.mates.iter().any(|m| asm.mate(*m).is_none()) {
            return Err(CommandError::Invalid("mate not found".into()));
        }
        if (asm.mates.iter()).any(|f| self.mates.contains(&f.id) && f.suppress_by.is_some()) {
            return Err(CommandError::Invalid(
                "a variable suppresses this mate: change the variable, or unwire it".into(),
            ));
        }
        for f in &mut asm.mates {
            if self.mates.contains(&f.id) {
                f.suppressed = self.suppressed;
            }
        }
        Ok(())
    }
}

/// Sets what an instance reads of its studio's variables (#490): its suppression variable, and
/// inputs of the configuration of the studio it comes from given as expressions (`#size`: the
/// studio's own input passed down). The instance follows them at once.
#[derive(Debug, Clone)]
pub struct SetInstanceExpressions {
    pub element: ElementId,
    pub instance: InstanceId,
    pub suppress_by: Option<crate::variables::SuppressByVariable>,
    pub configuration: Vec<(crate::ids::ConfigInputId, String)>,
}

impl Command for SetInstanceExpressions {
    fn label(&self) -> String {
        "Edit instance inputs".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let studio = doc
            .element(self.element)
            .and_then(|e| e.studio_assembly())
            .and_then(|a| a.instance(self.instance))
            .filter(|i| !i.own)
            .map(crate::configuration::assembly_targets::studio_of)
            .ok_or_else(|| CommandError::Invalid("instance not found".into()))?;
        let inputs = doc
            .elements
            .iter()
            .find(|e| e.id == studio)
            .map(|e| &e.configuration);
        for (k, (input, e)) in self.configuration.iter().enumerate() {
            if e.trim().is_empty() {
                return Err(CommandError::Invalid(
                    "an input's expression is empty".into(),
                ));
            }
            if inputs.is_none_or(|c| c.input(*input).is_none()) {
                return Err(CommandError::Invalid(
                    "the instance's studio has no such configuration input".into(),
                ));
            }
            if self.configuration[..k].iter().any(|(i, _)| i == input) {
                return Err(CommandError::Invalid("an input is given twice".into()));
            }
        }
        let asm = assembly_mut(doc, self.element)?;
        if let Some(i) = asm.instance_mut(self.instance) {
            i.suppress_by = self.suppress_by.clone();
            i.configuration_exprs = self.configuration.clone();
        }
        crate::configuration::refresh_assembly(doc, self.element, false);
        Ok(())
    }
}

/// Sets a mate's suppression variable (#490; `None`: none, the mate stays as it is).
#[derive(Debug, Clone)]
pub struct SetMateSuppressBy {
    pub element: ElementId,
    pub mate: MateId,
    pub by: Option<crate::variables::SuppressByVariable>,
}

impl Command for SetMateSuppressBy {
    fn label(&self) -> String {
        "Suppress mate by variable".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        let asm = assembly_mut(doc, self.element)?;
        let f = asm
            .mates
            .iter_mut()
            .find(|f| f.id == self.mate)
            .filter(|f| !matches!(f.kind, MateKind::Variable(_)))
            .ok_or_else(|| CommandError::Invalid("mate not found".into()))?;
        f.suppress_by = self.by.clone();
        crate::configuration::refresh_assembly(doc, self.element, false);
        Ok(())
    }
}

/// **Edit** a rigid Part Studio instance (A2.4): the parts it holds. Mates on a part taken out
/// go. One undo step.
#[derive(Debug, Clone)]
pub struct SetStudioParts {
    pub element: ElementId,
    pub instance: InstanceId,
    pub parts: Vec<crate::ids::PartId>,
}

impl Command for SetStudioParts {
    fn label(&self) -> String {
        "Edit rigid Part Studio instance".into()
    }
    fn scope(&self) -> Scope {
        Scope::Element(self.element)
    }
    fn apply(&self, doc: &mut Document) -> Result<(), CommandError> {
        if self.parts.is_empty() {
            return Err(CommandError::Invalid(
                "a rigid Part Studio instance needs a part".into(),
            ));
        }
        let asm = assembly_mut(doc, self.element)?;
        let inst = asm.instance_mut(self.instance).ok_or_else(|| {
            CommandError::Invalid(format!("instance {} not found", self.instance))
        })?;
        if !inst.source.is_studio() {
            return Err(CommandError::Invalid(
                "not a rigid Part Studio instance".into(),
            ));
        }
        let removed: Vec<InstanceId> = inst
            .parts
            .iter()
            .filter(|p| !self.parts.contains(p))
            .map(|p| super::structure::derive(self.instance, super::structure::studio_part_key(*p)))
            .collect();
        inst.parts = self.parts.clone();
        asm.retain_mates(|f| {
            !f.mate()
                .is_some_and(|m| m.all_connectors().any(|c| removed.contains(&c.instance)))
        });
        super::folders::tidy(asm);
        Ok(())
    }
}
