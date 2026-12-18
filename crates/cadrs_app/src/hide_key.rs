//! **H** in a Part Studio: hides what is selected (parts, sketches, Plane features, Mate
//! connectors, default planes), or shows it again when all of it is hidden already, as one undo step (the default
//! planes' visibility is view state, not the document's). With the feature list's **Select all
//! of this type** (every sketch, say), H then hides or shows them all.

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::prelude::*;
use cadrs_core::{FeatureId, FeatureKind, PartId};
use cadrs_ui::ShortcutKey;

use crate::ActiveDocument;
use crate::parts::PartCache;
use crate::viewport::{Pick, PlaneKind, PlanesVisible, Selection};

pub struct HideKeyPlugin;

impl Plugin for HideKeyPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, hide_key);
    }
}

/// H (no modifiers, no field typed in, no dialog, not while sketching) in a Part Studio.
#[allow(clippy::too_many_arguments)]
fn hide_key(
    mut keys: MessageReader<KeyboardInput>,
    focus: Res<bevy::input_focus::InputFocus>,
    q_fields: Query<(), With<cadrs_ui::KeyboardField>>,
    q_dialogs: Query<(), With<cadrs_ui::DialogRoot>>,
    kind: Res<crate::viewport::ActiveKind>,
    sketch: Option<Res<crate::sketch::SketchSession>>,
    buttons: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
) {
    for k in keys.read() {
        if k.state != ButtonState::Pressed || k.shortcut_code() != KeyCode::KeyH {
            continue;
        }
        let modified = buttons.any_pressed([
            KeyCode::ShiftLeft,
            KeyCode::ShiftRight,
            KeyCode::AltLeft,
            KeyCode::AltRight,
            KeyCode::ControlLeft,
            KeyCode::ControlRight,
        ]);
        if modified
            || focus.get().is_some_and(|e| q_fields.contains(e))
            || !q_dialogs.is_empty()
            || sketch.is_some()
            || *kind != crate::viewport::ActiveKind::PartStudio
        {
            continue;
        }
        commands.queue(toggle_selected);
    }
}

/// What a selection's visibility is made of.
#[derive(Debug, Default, PartialEq)]
struct Targets {
    parts: Vec<PartId>,
    /// Sketches, Plane features, curve features and Mate connectors (each has its own setting).
    sketches: Vec<FeatureId>,
    planes: Vec<PlaneKind>,
}

/// The parts, sketches and planes `picks` stand for: a part's faces, edges and vertices its
/// part; a sketch's regions, curves and points the sketch; another feature's row its parts.
fn targets(picks: &[Pick], el: &cadrs_core::Element, cache: &PartCache) -> Targets {
    let mut t = Targets::default();
    let part = |p: PartId, t: &mut Targets| {
        if !t.parts.contains(&p) {
            t.parts.push(p);
        }
    };
    let sketch = |f: FeatureId, t: &mut Targets| {
        if !t.sketches.contains(&f) {
            t.sketches.push(f);
        }
    };
    for p in picks {
        match *p {
            Pick::Part(x) | Pick::Face(x, _) | Pick::Edge(x, _) | Pick::Vertex(x, _) => {
                part(x, &mut t)
            }
            Pick::Region(f, _) | Pick::SketchCurve(f, _) | Pick::SketchPoint(f, _) => {
                sketch(f, &mut t)
            }
            Pick::Plane(k) => {
                if !t.planes.contains(&k) {
                    t.planes.push(k);
                }
            }
            Pick::Feature(f) => match el.feature(f).map(|x| &x.kind) {
                Some(
                    FeatureKind::Sketch(_) | FeatureKind::Plane(_) | FeatureKind::MateConnector(_),
                ) => sketch(f, &mut t),
                Some(k) if crate::plane_display::is_curve(k) => sketch(f, &mut t),
                Some(_) => {
                    for p in cache.parts.iter().filter(|p| p.feature == f) {
                        part(p.id, &mut t);
                    }
                }
                None => {}
            },
            _ => {}
        }
    }
    t
}

/// Hides what is selected, or shows it when all of it is hidden (one undo step).
pub fn toggle_selected(world: &mut World) {
    let mut picks = world.resource::<Selection>().0.clone();
    // Nothing selected: the row under the pointer.
    if picks.is_empty() {
        picks.extend(world.resource::<crate::viewport::PlaneHighlight>().list);
    }
    let Some(el) = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.active_element().cloned())
    else {
        return;
    };
    let t = targets(&picks, &el, world.resource::<PartCache>());
    if t == Targets::default() {
        return;
    }
    let planes = *world.resource::<PlanesVisible>();
    let cache = world.resource::<PartCache>();
    let any_shown = t.parts.iter().any(|p| !cache.row_hidden(*p))
        || t.sketches
            .iter()
            .any(|f| crate::feature_menu::sketch_shown(world, *f))
        || t.planes.iter().any(|k| planes.shows(*k));
    let hide = any_shown;
    // A placed part is hidden as its instance, a part the studio builds as itself.
    let placed = |p: &PartId| {
        let id = cadrs_core::assembly::InstanceId::of_part(*p);
        el.studio_assembly()
            .is_some_and(|a| a.instances.iter().any(|i| i.id == id && !i.own))
            .then_some(id)
    };
    let mut instances: Vec<cadrs_core::assembly::InstanceId> =
        t.parts.iter().filter_map(placed).collect();
    instances.dedup();
    let own: Vec<PartId> = t
        .parts
        .iter()
        .filter(|p| placed(p).is_none())
        .copied()
        .collect();
    let parts = world.resource::<PartCache>().visibility_targets(&own);
    let element = el.id;
    let mut commands: Vec<Box<dyn cadrs_core::Command>> = Vec::new();
    if !instances.is_empty() {
        commands.push(Box::new(
            cadrs_core::assembly::commands::SetInstancesHidden {
                element,
                instances,
                hidden: hide,
            },
        ));
    }
    if !parts.is_empty() {
        commands.push(Box::new(cadrs_core::commands::SetPartsHidden {
            element,
            parts,
            hidden: hide,
        }));
    }
    for sketch in &t.sketches {
        commands.push(Box::new(cadrs_core::commands::SetSketchVisibility {
            element,
            sketch: *sketch,
            visible: Some(!hide),
        }));
    }
    // The planes with them, in the same step (#204: the Part Studio keeps which are hidden).
    let mut shown = planes;
    for k in &t.planes {
        shown.set(*k, !hide);
    }
    if shown != planes {
        commands.push(Box::new(cadrs_core::commands::SetPlanesHidden {
            element,
            hidden: shown.0.map(|v| !v),
        }));
    }
    if !commands.is_empty()
        && let Some(mut doc) = world.get_resource_mut::<ActiveDocument>()
    {
        let _ = doc.execute(&cadrs_core::command::Batch {
            label: if hide { "Hide" } else { "Show" }.into(),
            scope: cadrs_core::Scope::Element(element),
            commands,
        });
    }
    // Shown at once (and, where the document can't be edited, as a view setting).
    world.resource_mut::<PlanesVisible>().set_if_neq(shown);
}

/// The feature list's **Select all of this type**: every feature of `feature`'s type (every
/// sketch, every fillet…) selected, the default planes too for a Plane feature.
pub fn select_same_type(world: &mut World, feature: FeatureId) {
    let Some(el) = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.active_element().cloned())
    else {
        return;
    };
    let Some(f) = el.feature(feature) else { return };
    let ty = cadrs_core::feature_list::type_label(&f.kind);
    let mut picks: Vec<Pick> = el
        .features()
        .iter()
        .filter(|g| cadrs_core::feature_list::type_label(&g.kind) == ty)
        .map(|g| Pick::Feature(g.id))
        .collect();
    if matches!(f.kind, FeatureKind::Plane(_)) {
        picks.extend(PlaneKind::ALL.iter().map(|k| Pick::Plane(*k)));
    }
    world.resource_mut::<Selection>().0 = picks;
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadrs_core::{Element, Feature};

    #[test]
    fn a_selection_stands_for_parts_sketches_and_planes() {
        let mut el = Element::part_studio("Part Studio 1");
        let (sk, pl) = (FeatureId::new(), FeatureId::new());
        let fs = el.features_mut().unwrap();
        fs.push(Feature::new(
            sk,
            "Sketch 1",
            FeatureKind::Sketch(Default::default()),
        ));
        fs.push(Feature::new(
            pl,
            "Plane 1",
            FeatureKind::Plane(cadrs_core::plane::PlaneFeature::default()),
        ));
        let part = PartId::new(FeatureId::new(), 0);
        let picks = [
            Pick::Feature(sk),
            Pick::Feature(pl),
            Pick::Plane(PlaneKind::Top),
            Pick::Part(part),
            Pick::Part(part),
        ];
        let t = targets(&picks, &el, &PartCache::default());
        assert_eq!(t.sketches, vec![sk, pl]);
        assert_eq!(t.parts, vec![part]);
        assert_eq!(t.planes, vec![PlaneKind::Top]);
    }

    /// #939: H hides a selected Mate connector and shows it again, as its row's Hide does:
    /// hidden, it is not picked in the view.
    #[test]
    fn h_hides_and_shows_a_mate_connector() {
        let mut doc = cadrs_core::Document::empty("Connector");
        doc.elements.push(Element::part_studio("A"));
        let a = doc.elements[0].id;
        let mc = FeatureId::new();
        doc.elements[0].features_mut().unwrap().push(Feature::new(
            mc,
            "Mate connector 1",
            FeatureKind::MateConnector(Default::default()),
        ));
        let mut active = ActiveDocument::new(doc);
        active.active = Some(a);
        let mut cache = PartCache::default();
        cache.connectors.insert(
            mc,
            cadrs_sketch::PlaneFrame {
                origin: [0.0; 3],
                u: [1.0, 0.0, 0.0],
                v: [0.0, 1.0, 0.0],
            },
        );
        cache.connectors_shown = true;
        let mut app = App::new();
        app.insert_resource(active)
            .insert_resource(cache)
            .insert_resource(crate::pattern::MateConnectorsShown(true))
            .init_resource::<PlanesVisible>()
            .init_resource::<crate::viewport::PlaneHighlight>()
            .insert_resource(Selection(vec![Pick::Feature(mc)]))
            .add_systems(Update, crate::pattern::sync_connectors_shown);
        app.update();
        let picked = |app: &App| {
            let view = crate::camera::ViewState::default();
            let at = view.project(Vec3::ZERO);
            crate::pattern::pick_connector(app.world().resource::<PartCache>(), &view, at)
        };
        assert_eq!(picked(&app), Some(Pick::Feature(mc)));
        toggle_selected(app.world_mut());
        app.update();
        assert!(!crate::feature_menu::sketch_shown(app.world(), mc));
        assert_eq!(picked(&app), None);
        toggle_selected(app.world_mut());
        app.update();
        assert!(crate::feature_menu::sketch_shown(app.world(), mc));
        assert_eq!(picked(&app), Some(Pick::Feature(mc)));
    }
}
