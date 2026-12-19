//! What a studio places, as entries of its feature list: one [`PlacedFeature`] for each instance
//! and each mate, in the order they were added, so the rollback bar, the list's order and its
//! folders treat them as they treat a feature. The instance or mate itself stays in the
//! studio's [`Assembly`](super::Assembly); [`sync`] keeps the entries in step with it after
//! every command, and holds back what the rollback bar is above by suppressing it.

use serde::{Deserialize, Serialize};

use super::mate::{MateFeature, MateId, MateKind};
use super::{Assembly, InstanceId, Pose};
use crate::document::{Document, Element, ElementKind, Feature, FeatureKind, PartProps};
use crate::ids::{ElementId, FeatureId, PartId};

/// An instance or a mate of the studio, by its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Placed {
    Instance(InstanceId),
    Mate(MateId),
}

/// The feature list's entry for an instance or a mate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedFeature {
    pub target: Placed,
    /// While the rollback bar is above the entry: whether its target was suppressed before,
    /// which rolling forward puts back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<bool>,
    /// The entry's name when it was last in step with its target: a different name now is a
    /// rename of the entry, which its target takes.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// Whether the entry was suppressed when it was last in step with its target: which of
    /// the two changed since tells which one the other follows.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub suppressed: bool,
    /// What the rebuild makes of an instance the studio's features take ([`refresh`] keeps it
    /// in step, as a Derived feature's source is); empty for one that is only placed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bodies: Vec<PlacedStudio>,
}

/// The parts an instance places from one studio, with that studio's features, so any rebuild
/// of the host's feature list makes them without looking anything up.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedStudio {
    pub features: Vec<Feature>,
    pub bodies: Vec<PlacedBody>,
}

/// A part of a [`PlacedStudio`] and where its instance puts it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedBody {
    /// Its id in the host: what a pick of the instance's part names ([`InstanceId::part_id`]).
    pub part: PartId,
    /// Its id in its own studio.
    pub source: PartId,
    /// Where the instance's constraints put it.
    pub pose: Pose,
    /// Its rename in its studio.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The `<n>` of its instance.
    pub index: u32,
}

impl PlacedFeature {
    fn new(target: Placed, name: String) -> Self {
        Self {
            target,
            held: None,
            name,
            suppressed: false,
            bodies: Vec::new(),
        }
    }

    /// What its parts' ids name as their feature: the instance.
    pub fn part_feature(&self) -> FeatureId {
        FeatureId(match self.target {
            Placed::Instance(i) => i.0,
            Placed::Mate(m) => m.0,
        })
    }
}

/// The id of the feature list's entry for `instance`.
pub fn entry_id(instance: InstanceId) -> FeatureId {
    FeatureId(uuid::Uuid::from_u128(instance.0.as_u128() ^ ENTRY))
}

/// Where the feature a reference names by `id` is in `features`: the feature itself, or the
/// entry of the instance whose parts go by that id ([`InstanceId::part_id`]).
pub fn feature_at(features: &[Feature], id: FeatureId) -> Option<usize> {
    features.iter().position(|f| f.id == id).or_else(|| {
        features.iter().position(|f| {
            matches!(&f.kind, FeatureKind::Placed(p)
                if matches!(p.target, Placed::Instance(i) if i.0 == id.0))
        })
    })
}

/// What each studio's feature list holds an entry for: taken before a command, it tells
/// [`sync_after`] which entries the command deleted.
pub fn listed(doc: &Document) -> Vec<(crate::ids::ElementId, Vec<Placed>)> {
    doc.elements
        .iter()
        .filter_map(|el| {
            let ElementKind::PartStudio { features, .. } = &el.kind else {
                return None;
            };
            let targets: Vec<Placed> = features
                .iter()
                .filter_map(|f| match &f.kind {
                    FeatureKind::Placed(p) => Some(p.target),
                    _ => None,
                })
                .collect();
            (!targets.is_empty()).then_some((el.id, targets))
        })
        .collect()
}

/// What an entry's id differs from its target's by, and a Fix's from its instance's.
const ENTRY: u128 = 0x706c_6163_6564_0000_0000_0000_0000_0001;
const FIX: u128 = 0x6669_7800_0000_0000_0000_0000_0000_0002;

fn suppressed_mut(asm: &mut Assembly, target: Placed) -> Option<&mut bool> {
    match target {
        Placed::Instance(i) => asm
            .instances
            .iter_mut()
            .find(|x| x.id == i)
            .map(|x| &mut x.suppressed),
        Placed::Mate(m) => asm
            .mates
            .iter_mut()
            .find(|x| x.id == m)
            .map(|x| &mut x.suppressed),
    }
}

/// Brings the Fix constraints in step with the instances' `fixed`, where a command or an
/// earlier document set it on the instance: one fixed with no Fix gets one, one let go loses
/// its Fix.
fn fix_constraints(asm: &mut Assembly) {
    let fixed = |asm: &Assembly, i: InstanceId| asm.placed().find(|x| x.id == i).map(|x| x.fixed);
    let stale: Vec<(MateId, InstanceId, Option<bool>)> = asm
        .mates
        .iter()
        .filter_map(|m| match &m.kind {
            MateKind::Fix { instance, on } => {
                let now = fixed(asm, *instance);
                (now != Some(*on)).then_some((m.id, *instance, now))
            }
            _ => None,
        })
        .collect();
    let gone: Vec<MateId> = stale
        .iter()
        .filter(|(_, _, now)| *now != Some(true))
        .map(|(m, ..)| *m)
        .collect();
    if !gone.is_empty() {
        asm.retain_mates(|m| !gone.contains(&m.id));
    }
    // (Fixed again while its Fix was suppressed: the Fix is back in force.)
    let back: Vec<MateId> = stale
        .iter()
        .filter(|(_, _, now)| *now == Some(true))
        .map(|(m, ..)| *m)
        .collect();
    if !back.is_empty() {
        for m in asm.mates.iter_mut() {
            if back.contains(&m.id) {
                m.suppressed = false;
                if let MateKind::Fix { on, .. } = &mut m.kind {
                    *on = true;
                }
            }
        }
    }
    let new: Vec<InstanceId> = asm
        .placed()
        .filter(|i| i.fixed)
        .map(|i| i.id)
        .filter(|i| {
            !asm.mates
                .iter()
                .any(|m| matches!(&m.kind, MateKind::Fix { instance, .. } if instance == i))
        })
        .collect();
    for instance in new {
        let name = super::mate::next_name(&asm.mates, "Fix");
        asm.mates.push(MateFeature::new(
            MateId(uuid::Uuid::from_u128(instance.0.as_u128() ^ FIX)),
            name,
            MateKind::Fix { instance, on: true },
        ));
    }
}

/// Brings every studio's entries in step with what it places: one for each placed instance and
/// mate (new ones at the rollback bar), none for what is gone, each named as its target, and
/// the targets under the bar suppressed.
pub fn sync(doc: &mut Document) {
    sync_after(doc, &[]);
}

/// [`sync`] after a command, `before` being [`listed`] as it was: an entry the command deleted
/// takes its instance or mate with it, as deleting a feature does.
pub fn sync_after(doc: &mut Document, before: &[(crate::ids::ElementId, Vec<Placed>)]) {
    use crate::command::Command;
    for (element, was) in before {
        let Some(el) = doc.element(*element) else {
            continue;
        };
        let ElementKind::PartStudio { features, .. } = &el.kind else {
            continue;
        };
        let deleted = |t: &Placed| {
            was.contains(t)
                && !features
                    .iter()
                    .any(|f| matches!(&f.kind, FeatureKind::Placed(p) if p.target == *t))
        };
        let instances: Vec<InstanceId> = el
            .assembly
            .placed()
            .map(|i| i.id)
            .filter(|i| deleted(&Placed::Instance(*i)))
            .collect();
        let mates: Vec<MateId> = el
            .assembly
            .mates
            .iter()
            .map(|m| m.id)
            .filter(|m| deleted(&Placed::Mate(*m)))
            .collect();
        if !instances.is_empty() {
            let _ = super::commands::DeleteInstances {
                element: *element,
                instances,
            }
            .apply(doc);
        }
        // (Those the instances didn't take with them.)
        let mates: Vec<MateId> = doc
            .element(*element)
            .map(|el| {
                mates
                    .into_iter()
                    .filter(|m| el.assembly.mates.iter().any(|x| x.id == *m))
                    .collect()
            })
            .unwrap_or_default();
        if !mates.is_empty() {
            let _ = super::commands::DeleteMateFeatures {
                element: *element,
                mates,
            }
            .apply(doc);
        }
    }
    // The studios where the bar let something go: their mates are solved again.
    let mut released = Vec::new();
    for k in 0..doc.elements.len() {
        // An Assembly of an earlier document holds its entries as any studio does.
        if matches!(doc.elements[k].kind, ElementKind::Assembly)
            && doc.elements[k].assembly.places_anything()
        {
            doc.elements[k].hold_features();
        }
        fix_constraints(&mut doc.elements[k].assembly);
        let el = &doc.elements[k];
        let ElementKind::PartStudio { features, .. } = &el.kind else {
            continue;
        };
        if !el.assembly.places_anything()
            && !features
                .iter()
                .any(|f| matches!(f.kind, FeatureKind::Placed(_)))
        {
            continue;
        }
        // Each target with its name, in the assembly's order: the instances, then the mates.
        let targets: Vec<(Placed, String)> = el
            .assembly
            .placed()
            .map(|i| {
                let part = super::source_part_name(doc, &i.source, None);
                (Placed::Instance(i.id), i.name(&part))
            })
            .chain(
                el.assembly
                    .mates
                    .iter()
                    .map(|m| (Placed::Mate(m.id), m.name.clone())),
            )
            .collect();
        let el = &mut doc.elements[k];
        let ElementKind::PartStudio {
            features,
            rollback,
            suppressed,
            ..
        } = &mut el.kind
        else {
            continue;
        };
        // Entries whose target is gone leave; the bar keeps the features above it.
        let mut i = 0;
        while i < features.len() {
            let gone = match &features[i].kind {
                FeatureKind::Placed(p) => !targets.iter().any(|(t, _)| *t == p.target),
                _ => false,
            };
            if gone {
                features.remove(i);
                if let Some(r) = rollback
                    && *r > i
                {
                    *r -= 1;
                }
            } else {
                i += 1;
            }
        }
        for (target, name) in &targets {
            match features
                .iter_mut()
                .find(|f| matches!(&f.kind, FeatureKind::Placed(p) if p.target == *target))
            {
                Some(f) => {
                    let FeatureKind::Placed(p) = &mut f.kind else {
                        continue;
                    };
                    // The entry renamed: a mate takes the name (an instance is named for its
                    // part).
                    let renamed = !p.name.is_empty() && f.name != p.name && f.name != *name;
                    let mate = match target {
                        Placed::Mate(m) if renamed => {
                            el.assembly.mates.iter_mut().find(|x| x.id == *m)
                        }
                        _ => None,
                    };
                    match mate {
                        Some(m) => m.name = f.name.clone(),
                        None => {
                            if f.name != *name {
                                f.name = name.clone();
                            }
                        }
                    }
                    if p.name != f.name {
                        p.name = f.name.clone();
                    }
                }
                None => {
                    // (Its id from its target's: the same document every time it is made.)
                    let of = match target {
                        Placed::Instance(i) => i.0,
                        Placed::Mate(m) => m.0,
                    };
                    let f = Feature::new(
                        FeatureId(uuid::Uuid::from_u128(of.as_u128() ^ ENTRY)),
                        name.clone(),
                        FeatureKind::Placed(PlacedFeature::new(*target, name.clone())),
                    );
                    match rollback {
                        Some(r) => {
                            let at = (*r).min(features.len());
                            features.insert(at, f);
                            *r = at + 1;
                        }
                        None => features.push(f),
                    }
                }
            }
        }
        let bar = rollback.map_or(features.len(), |r| r.min(features.len()));
        for (i, f) in features.iter_mut().enumerate() {
            let FeatureKind::Placed(p) = &mut f.kind else {
                continue;
            };
            let Some(flag) = suppressed_mut(&mut el.assembly, p.target) else {
                continue;
            };
            // Suppressing the entry suppresses its target, and the other way round: whichever
            // changed since they were last in step leads.
            let on_entry = suppressed.contains(&f.id);
            let on_target = p.held.unwrap_or(*flag);
            let want = if on_entry != p.suppressed {
                on_entry
            } else {
                on_target
            };
            if on_entry != want {
                if want {
                    suppressed.push(f.id);
                } else {
                    suppressed.retain(|x| *x != f.id);
                }
            }
            if on_target != want {
                match &mut p.held {
                    Some(held) => *held = want,
                    None => {
                        *flag = want;
                        if !want && !released.contains(&el.id) {
                            released.push(el.id);
                        }
                    }
                }
            }
            p.suppressed = want;
            match (i >= bar, p.held) {
                (true, None) => {
                    p.held = Some(*flag);
                    *flag = true;
                }
                (false, Some(was)) => {
                    *flag = was;
                    p.held = None;
                    if !was && !released.contains(&el.id) {
                        released.push(el.id);
                    }
                }
                _ => {}
            }
        }
        // An instance is fixed while its Fix is in force.
        let fixes: Vec<(usize, InstanceId, bool)> = el
            .assembly
            .mates
            .iter()
            .enumerate()
            .filter_map(|(n, m)| match &m.kind {
                MateKind::Fix { instance, on } if *on == m.suppressed => {
                    Some((n, *instance, !m.suppressed))
                }
                _ => None,
            })
            .collect();
        for (n, _, active) in fixes {
            if let MateKind::Fix { on, .. } = &mut el.assembly.mates[n].kind {
                *on = active;
            }
        }
        let active: Vec<(InstanceId, bool)> = el
            .assembly
            .mates
            .iter()
            .filter_map(|m| match &m.kind {
                MateKind::Fix { instance, on } => Some((*instance, *on)),
                _ => None,
            })
            .collect();
        for i in el.assembly.instances.iter_mut() {
            if let Some((_, on)) = active.iter().find(|(x, _)| *x == i.id)
                && i.fixed != *on
            {
                i.fixed = *on;
            }
        }
    }
    // A mate rolled forward takes its parts back to where it holds them, wherever they were
    // dragged while it was rolled back.
    for element in released {
        super::resolve_after_update(doc, element);
    }
    refresh(doc);
}

/// How many studios deep the parts features work on are followed (a studio placing one whose
/// own features work on parts placed from a third, …), as for the Derived features.
const DEPTH: usize = 8;

/// Brings the instances features take parts of in step with their studios and their
/// constraints: each marked ([`super::Instance::worked`]) and its entry given what the rebuild
/// makes of it ([`PlacedFeature::bodies`]). The constraints place an instance first and the
/// features then work on it there, whatever the order of the list: a Transform moves a fixed
/// part from where its Fix holds it, and the Fix stays true. After every command, undo and redo,
/// and when a document opens.
pub fn refresh(doc: &mut Document) {
    for _ in 0..DEPTH {
        if !refresh_once(doc) {
            return;
        }
        // (What is built from a studio that changed, by a Derived feature or in another
        // configuration, changes with it.)
        crate::derived::refresh(doc);
        crate::configuration::refresh_copies(doc);
    }
}

/// [`refresh`] of every studio and configured copy; whether a tab changed.
fn refresh_once(doc: &mut Document) -> bool {
    let mut tabs = false;
    for _ in 0..DEPTH {
        let mut any = false;
        for k in 0..doc.elements.len() {
            let Some(new) = worked(doc, &doc.elements[k]) else {
                continue;
            };
            new.put(&mut doc.elements[k]);
            // (The sketches on the faces of what it makes follow them.)
            let id = doc.elements[k].id;
            crate::commands::refresh_studio(doc, id);
            (any, tabs) = (true, true);
        }
        for k in 0..doc.configured.len() {
            let Some(new) = worked(doc, &doc.configured[k].element) else {
                continue;
            };
            new.put(&mut doc.configured[k].element);
            any = true;
        }
        if !any {
            break;
        }
    }
    tabs
}

/// [`refresh`] of the studio `element` alone, before its sketches are regenerated: one may sit on
/// a placed part.
pub(crate) fn refresh_studio(doc: &mut Document, element: ElementId) {
    if let Some(new) = doc.element(element).and_then(|el| worked(doc, el))
        && let Some(el) = doc.element_mut(element)
    {
        new.put(el);
    }
}

/// What a studio's entries and instances become.
struct Worked {
    /// The instances its features work on, each with whether its parts are hidden.
    instances: Vec<(InstanceId, bool)>,
    /// Each one's entry: what the rebuild makes of it.
    bodies: Vec<(InstanceId, Vec<PlacedStudio>)>,
    parts: Vec<PartProps>,
}

impl Worked {
    fn put(self, el: &mut Element) {
        let ElementKind::PartStudio {
            features, parts, ..
        } = &mut el.kind
        else {
            for i in el.assembly.instances.iter_mut().filter(|i| i.worked) {
                i.worked = false;
            }
            return;
        };
        for i in el.assembly.instances.iter_mut() {
            let on = self.instances.iter().find(|(x, _)| *x == i.id);
            // (Its eye is its parts' while they are the studio's, and stays as it was after.)
            i.worked = on.is_some();
            i.hidden = on.map_or(i.hidden, |(_, hidden)| *hidden);
        }
        for f in features {
            if let FeatureKind::Placed(p) = &mut f.kind
                && let Placed::Instance(i) = p.target
            {
                let now = (self.bodies.iter().find(|(x, _)| *x == i)).map(|(_, b)| b);
                if now.map_or(!p.bodies.is_empty(), |b| *b != p.bodies) {
                    p.bodies = now.cloned().unwrap_or_default();
                }
            }
        }
        *parts = self.parts;
    }
}

/// What [`refresh`] makes of the studio `el`; `None` when it is so already.
fn worked(doc: &Document, el: &Element) -> Option<Worked> {
    if !el.assembly.instances.iter().any(|i| !i.own) {
        return None;
    }
    let taken = taken(el.features(), &el.assembly);
    if taken.is_empty() && !el.assembly.instances.iter().any(|i| i.worked) {
        return None;
    }
    let mut out = Worked {
        bodies: taken.iter().map(|i| (*i, bodies(doc, el, *i))).collect(),
        instances: Vec::new(),
        parts: settings(doc, el, &taken),
    };
    let hidden = |part: PartId| out.parts.iter().any(|p| p.part == part && p.hidden);
    out.instances = (out.bodies.iter())
        .map(|(i, b)| {
            let mut parts = b.iter().flat_map(|s| &s.bodies).map(|b| b.part).peekable();
            (*i, parts.peek().is_some() && parts.all(hidden))
        })
        .collect();
    let same = el.part_props() == out.parts.as_slice()
        && (el.assembly.instances.iter()).all(|i| {
            let on = out.instances.iter().find(|(x, _)| *x == i.id);
            i.worked == on.is_some() && on.is_none_or(|(_, hidden)| *hidden == i.hidden)
        })
        && el.features().iter().all(|f| match &f.kind {
            FeatureKind::Placed(p) => match p.target {
                Placed::Instance(i) => (out.bodies.iter().find(|(x, _)| *x == i))
                    .map_or(p.bodies.is_empty(), |(_, b)| *b == p.bodies),
                Placed::Mate(_) => true,
            },
            _ => true,
        });
    (!same).then_some(out)
}

/// `features` as they would be in the studio `element` of `doc` (a dialog's edit, not in the
/// document yet): the entries of the instances they take, and those the document's take, hold
/// what the rebuild makes of them.
pub fn with_bodies(doc: &Document, element: ElementId, features: &mut [Feature]) {
    let Some(el) = doc.element(element) else {
        return;
    };
    if !el.assembly.instances.iter().any(|i| !i.own) {
        return;
    }
    for i in taken(features, &el.assembly) {
        fill(doc, el, features, i);
    }
}

/// `features` with what the rebuild makes of the instance `i` of `el` in its entry.
fn fill(doc: &Document, el: &Element, features: &mut [Feature], i: InstanceId) {
    for f in features {
        if let FeatureKind::Placed(p) = &mut f.kind
            && p.target == Placed::Instance(i)
            && p.bodies.is_empty()
        {
            p.bodies = bodies(doc, el, i);
        }
    }
}

/// The plane of the flat face `face` of the instance `i` placed in `el`, for a sketch on it:
/// on the part as `features` leave it.
pub fn face_plane(
    doc: &Document,
    el: &Element,
    features: &[Feature],
    i: InstanceId,
    face: cadrs_kernel::naming::FaceName,
) -> Option<cadrs_sketch::PlaneRef> {
    let mut features = features.to_vec();
    fill(doc, el, &mut features, i);
    crate::parts::face_plane(&features, entry_id(i), face)
}

/// The instances whose parts `features` make: the ones shown as the studio's own parts.
pub fn built(features: &[Feature]) -> impl Iterator<Item = InstanceId> + '_ {
    features.iter().filter_map(|f| match &f.kind {
        FeatureKind::Placed(p) if !p.bodies.is_empty() => match p.target {
            Placed::Instance(i) => Some(i),
            Placed::Mate(_) => None,
        },
        _ => None,
    })
}

/// The placed instances `features` refer to, in the order of the list: by a part's id (a
/// Transform's parts, a fillet's edge, a Boolean's tools, …) or by their entry's (a sketch on
/// one's face).
fn taken(features: &[Feature], asm: &Assembly) -> Vec<InstanceId> {
    use std::fmt::Write;
    let ids = asm
        .placed()
        .flat_map(|i| [(i.id.0, i.id), (entry_id(i.id).0, i.id)])
        .map(|(id, i)| (id.hyphenated().to_string(), i))
        .collect();
    let mut found = Mentions {
        ids,
        found: Vec::new(),
    };
    for f in features {
        match &f.kind {
            FeatureKind::Placed(_) | FeatureKind::Variable(_) | FeatureKind::Import(_) => {}
            // (Not its source's features, which are another studio's.)
            FeatureKind::Derived(d) => {
                let _ = write!(found, "{:?} {:?}", d.locations, d.merge);
            }
            kind => {
                let _ = write!(found, "{kind:?}");
            }
        }
    }
    (asm.placed().map(|i| i.id))
        .filter(|i| found.found.contains(i))
        .collect()
}

/// Finds the ids a feature's parameters name, in their Debug text: every parameter is in it (it
/// is what the rebuild's cache keys a feature by), so a kind of feature that takes parts is
/// seen whatever it keeps them in.
struct Mentions {
    ids: std::collections::HashMap<String, InstanceId>,
    found: Vec<InstanceId>,
}

impl std::fmt::Write for Mentions {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        // (An id is written in one piece.)
        if s.len() == uuid::fmt::Hyphenated::LENGTH
            && let Some(i) = self.ids.get(s)
            && !self.found.contains(i)
        {
            self.found.push(*i);
        }
        Ok(())
    }
}

/// The instance `i` of `el` alone, placed (whatever the rollback bar holds back) and its parts
/// as they are placed at any depth.
fn parts_of(doc: &Document, el: &Element, i: InstanceId) -> Vec<super::structure::Occurrence> {
    let Some(inst) = el.assembly.instance(i) else {
        return Vec::new();
    };
    let one = Assembly {
        instances: vec![super::Instance {
            suppressed: false,
            worked: false,
            ..inst.clone()
        }]
        .into(),
        ..Default::default()
    };
    super::structure::occurrences(doc, &one)
}

/// What the rebuild makes of the instance `i` of `el`.
fn bodies(doc: &Document, el: &Element, i: InstanceId) -> Vec<PlacedStudio> {
    let mut out: Vec<(ElementId, PlacedStudio)> = Vec::new();
    for o in parts_of(doc, el, i) {
        let Some(src) = doc.element(o.element) else {
            continue;
        };
        let body = PlacedBody {
            part: o.view_part,
            source: o.part,
            pose: o.pose,
            name: (src.part_props().iter())
                .find(|p| p.part == o.part)
                .and_then(|p| p.name.clone()),
            index: o.index,
        };
        match out.iter_mut().find(|(e, _)| *e == o.element) {
            Some((_, s)) => s.bodies.push(body),
            None => out.push((
                o.element,
                PlacedStudio {
                    features: {
                        let mut f = src.part_features().into_owned();
                        if takes_from(doc, src.id, el.id) {
                            bare(&mut f);
                        }
                        f
                    },
                    bodies: vec![body],
                },
            )),
        }
    }
    out.into_iter().map(|(_, s)| s).collect()
}

/// Whether what the studio `from` builds is made, at any depth, of what the studio `host` does:
/// by parts placed from it that features work on, or derived from it.
fn takes_from(doc: &Document, from: ElementId, host: ElementId) -> bool {
    // (An instance in a configuration names its studio's configured copy.)
    let studio = |e| crate::configuration::copy_of(doc, e).map_or(e, |(s, _)| s);
    let host = studio(host);
    let mut seen = vec![studio(from)];
    let mut at = 0;
    while at < seen.len() {
        let Some(el) = doc.element(seen[at]) else {
            at += 1;
            continue;
        };
        at += 1;
        let placed = (el.assembly.instances.iter())
            .filter(|i| i.worked)
            .flat_map(|i| parts_of(doc, el, i.id))
            .map(|o| o.element);
        let derived = el.features().iter().filter_map(|f| match &f.kind {
            FeatureKind::Derived(d) => Some(d.source?.element),
            _ => None,
        });
        for e in placed.chain(derived).map(studio) {
            if e == host {
                return true;
            }
            if !seen.contains(&e) {
                seen.push(e);
            }
        }
    }
    false
}

/// Takes what is made of placed parts out of `features`: two studios that work on each other's
/// parts hold each other's own features alone, not each other without end.
fn bare(features: &mut [Feature]) {
    for f in features {
        match &mut f.kind {
            FeatureKind::Placed(p) => p.bodies.clear(),
            FeatureKind::Derived(d) => bare(&mut d.studio),
            _ => {}
        }
    }
}

/// The part settings of `el` with those of the parts its features work on: what each is in its
/// own studio (its appearance, material and properties), under the host's rename and eye.
fn settings(doc: &Document, el: &Element, instances: &[InstanceId]) -> Vec<PartProps> {
    let of_instance = |p: &PartProps| {
        (el.assembly.placed())
            .find(|i| i.id.0 == p.part.feature.0)
            .map(|i| i.id)
    };
    let mut out: Vec<PartProps> = (el.part_props().iter())
        .filter(|p| of_instance(p).is_none())
        .cloned()
        .collect();
    for i in instances {
        let first = (el.assembly.instance(*i)).is_some_and(|x| !x.worked);
        for o in parts_of(doc, el, *i) {
            let was = el.part_props().iter().find(|p| p.part == o.view_part);
            let source = (doc.element(o.element))
                .and_then(|e| e.part_props().iter().find(|p| p.part == o.part));
            let mut p = PartProps::new(o.view_part);
            if let Some(s) = source {
                p.appearance = s.appearance;
                p.faces = (s.faces.iter())
                    .map(|(n, a)| (face_name(entry_id(*i), o.view_part, n), *a))
                    .collect();
                p.material = s.material.clone();
                p.properties = s.properties.clone();
            }
            if let Some(a) = o.appearance {
                p.appearance = Some(a);
                p.faces.clear();
            }
            p.name = was.and_then(|w| w.name.clone());
            p.hidden = if first {
                o.hidden
            } else {
                was.is_some_and(|w| w.hidden)
            };
            if p != PartProps::new(o.view_part) {
                out.push(p);
            }
        }
    }
    out
}

/// The name the rebuild gives the face `n` of the part an instance (its entry `entry`) places
/// as `part`: as a Derived feature's copy, so two instances of one part keep their faces apart.
pub fn face_name(
    entry: FeatureId,
    part: PartId,
    n: &cadrs_kernel::naming::FaceName,
) -> cadrs_kernel::naming::FaceName {
    crate::derived::derived_face(entry, n, part.index as usize)
}

/// Shows or hides the parts of those of `instances` the features of `element` work on.
pub(crate) fn hide_worked(
    doc: &mut Document,
    element: ElementId,
    instances: &[InstanceId],
    hidden: bool,
) {
    let Some(el) = doc.element(element) else {
        return;
    };
    let parts: Vec<PartId> = instances
        .iter()
        .filter(|i| el.assembly.instance(**i).is_some_and(|x| x.worked))
        .flat_map(|i| parts_of(doc, el, *i))
        .map(|o| o.view_part)
        .collect();
    let Some(props) = doc.element_mut(element).and_then(|e| e.part_props_mut()) else {
        return;
    };
    for part in parts {
        match props.iter_mut().find(|p| p.part == part) {
            Some(p) => p.hidden = hidden,
            None => props.push(PartProps {
                hidden,
                ..PartProps::new(part)
            }),
        }
    }
}
