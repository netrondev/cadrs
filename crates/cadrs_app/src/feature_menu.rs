//! The feature context menu's P3D.1 items (IR5.5, `ex1-step2.png`), besides the ones the feature
//! list had (Edit, Rename, Suppress, folders, dependencies, the rollback bar, appearances):
//!
//! - **Copy sketch**: the sketch's geometry, constraints and dimensions go to the sketch
//!   clipboard; **Ctrl+V** while editing a sketch pastes them (one undo step), centred on the
//!   pointer when it is over the sketch plane. **Ctrl+C** and **Ctrl+X** while editing a
//!   sketch (or the sketch menu's Copy and Cut) put the selected curves and points there
//!   instead ([`copy_selection`], #804).
//! - **Show dimensions** / **Hide dimensions**: a sketch that isn't being edited shows its
//!   dimensions in the view.
//! - **Show** / **Hide** a sketch (a Plane or Form too), **Show all sketches** and **Hide all
//!   sketches**, and on a Plane **Show all planes** and **Hide all planes** (one undo step each).
//! - **Zoom to selection**: fits the view to what the feature made (its faces), or to the
//!   sketch.
//! - **Dynamic suppression ▸**: suppression driven by a variable (`crate::suppress_variable`)
//!   or a configuration (`crate::configuration_ui`); **Configure ▸** configures the feature's
//!   fields.
//! - **Edit healthy moment of …**: shown disabled until Repair (P3D.4).

use cadrs_ui::ShortcutKey;
use std::collections::HashSet;

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use cadrs_core::commands::{EditSketch, SetSketchVisibility};
use cadrs_core::{ElementId, FeatureId};
use cadrs_sketch::{Sketch, SketchOp, Vec2 as SVec2};
use cadrs_ui::{Notification, Theme, show_notification};

use crate::sketch::SketchSession;
use crate::{ActiveDocument, AppState};

pub struct FeatureMenuPlugin;

impl Plugin for FeatureMenuPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShownDimensions>()
            .init_resource::<SketchClipboard>()
            .add_systems(
                Update,
                paste_shortcut
                    .after(crate::tab_clipboard::TabPaste)
                    .run_if(in_state(AppState::Document)),
            );
    }
}

/// Sketches whose dimensions show while they aren't edited (Show dimensions).
#[derive(Resource, Debug, Default, Clone, PartialEq)]
pub struct ShownDimensions(pub HashSet<FeatureId>);

/// What Copy sketch, or Ctrl+C on a selection in a sketch, took.
#[derive(Resource, Debug, Default, Clone)]
pub struct SketchClipboard(pub Option<CopiedSketch>);

/// A sketch on the clipboard.
#[derive(Debug, Clone)]
pub struct CopiedSketch {
    /// The sketch's name (a copied selection goes by the name of the sketch it is from).
    pub name: String,
    /// The sketch's geometry, or the selection's part of it.
    pub sketch: Sketch,
    /// Where a copied selection came from. `None` for a whole sketch, which leaves nothing
    /// behind to stay tied to.
    pub source: Option<CopySource>,
}

/// The sketch a selection was copied from, and what ties it to the curves left behind there.
#[derive(Debug, Clone)]
pub struct CopySource {
    pub element: ElementId,
    pub feature: FeatureId,
    /// Copied curves Equal to one left behind ([`cadrs_sketch::edit::left_behind_equals`]).
    pub equal_to: Vec<(cadrs_sketch::CurveId, cadrs_sketch::CurveId)>,
}

impl CopiedSketch {
    /// A whole sketch.
    pub fn whole(name: String, sketch: Sketch) -> Self {
        Self {
            name,
            sketch,
            source: None,
        }
    }

    /// The edit that pastes it into the sketch `feature` of `element`, moved by `offset`. Into
    /// the sketch it came from, the copies stay Equal to the curves there its originals are
    /// Equal to; into any other, that tie is left behind.
    pub fn paste_op(&self, element: ElementId, feature: FeatureId, offset: SVec2) -> SketchOp {
        SketchOp::Paste {
            sketch: Box::new(self.sketch.clone()),
            offset,
            equal_to: match &self.source {
                Some(s) if (s.element, s.feature) == (element, feature) => s.equal_to.clone(),
                _ => Vec::new(),
            },
        }
    }
}

/// Copy sketch: the sketch goes to the clipboard.
pub fn copy_sketch(world: &mut World, id: FeatureId) {
    let found = world.get_resource::<ActiveDocument>().and_then(|d| {
        d.active_element()?
            .feature(id)
            .and_then(|f| Some((f.name.clone(), f.sketch()?.geometry.clone())))
    });
    let Some((name, sketch)) = found else { return };
    world.resource_mut::<SketchClipboard>().0 = Some(CopiedSketch::whole(name.clone(), sketch));
    if let Some(mut tabs) = world.get_resource_mut::<crate::tab_clipboard::TabClipboard>() {
        tabs.local_copy = true;
    }
    let theme = world.resource::<Theme>().clone();
    let mut commands = world.commands();
    show_notification(
        &mut commands,
        &theme,
        Notification::info(cadrs_ui::i18n::tr_with(
            "model-sketch-copied",
            &[("name", &name)],
        ))
        .name("sketch-copied-toast"),
    );
    world.flush();
}

/// What Ctrl+C and Ctrl+X take of the selection in sketch `s` (#804): its curves and points,
/// as far as they can be copied ([`cadrs_sketch::edit::copyable`]).
pub fn copyable_selection(
    s: &Sketch,
    selection: &[cadrs_sketch::SketchEntity],
) -> (Vec<cadrs_sketch::CurveId>, Vec<cadrs_sketch::PointId>) {
    use cadrs_sketch::SketchEntity as E;
    let curves: Vec<_> = selection
        .iter()
        .filter_map(|e| match *e {
            E::Curve(c) => Some(c),
            _ => None,
        })
        .collect();
    let points: Vec<_> = selection
        .iter()
        .filter_map(|e| match *e {
            E::Point(p) => Some(p),
            _ => None,
        })
        .collect();
    cadrs_sketch::edit::copyable(s, &curves, &points)
}

/// Ctrl+C (or with `cut` Ctrl+X) while a sketch is edited, and the sketch menu's Copy and
/// Cut (#804): the selected curves and points, with the constraints and dimensions among them
/// ([`cadrs_sketch::edit::extract`]), go to the sketch clipboard for Ctrl+V. Cut then deletes
/// those curves and points, as one undo step (the clipboard is only set once it has); selected
/// dimensions and constraints go only with their geometry, and points that hold curves left
/// behind stay. Texts and sketch patterns in the selection are left out; with no curve or point
/// to copy, nothing happens.
pub fn copy_selection(world: &mut World, cut: bool) {
    let Some(session) = world.get_resource::<SketchSession>() else {
        return;
    };
    if session.waiting_for_plane {
        return;
    }
    let (element, feature) = (session.element, session.feature);
    let Some(sketch) = crate::sketch_tools::world_sketch(world) else {
        return;
    };
    let selection = &world.resource::<crate::sketch_tools::SketchSelection>().0;
    let (curves, points) = copyable_selection(sketch, selection);
    if curves.is_empty() && points.is_empty() {
        return;
    }
    let copy = cadrs_sketch::edit::extract(sketch, &curves, &points);
    let source = CopySource {
        element,
        feature,
        equal_to: cadrs_sketch::edit::left_behind_equals(sketch, &curves),
    };
    if cut {
        let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
            return;
        };
        let mark = doc.history.undo_len();
        if let Err(e) = doc.execute(&EditSketch {
            element,
            feature,
            op: SketchOp::Delete {
                curves,
                points,
                dimensions: vec![],
                constraints: vec![],
            },
        }) {
            warn!("cannot cut the selection: {e}");
            return;
        }
        // Already one step: this names it "Cut" in the undo history, not "Delete".
        doc.squash_since(mark, "Cut");
        world
            .resource_mut::<crate::sketch_tools::SketchSelection>()
            .0
            .clear();
    }
    let name = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| Some(d.doc.element(element)?.feature(feature)?.name.clone()))
        .unwrap_or_default();
    world.resource_mut::<SketchClipboard>().0 = Some(CopiedSketch {
        name,
        sketch: copy,
        source: Some(source),
    });
    if let Some(mut tabs) = world.get_resource_mut::<crate::tab_clipboard::TabClipboard>() {
        tabs.local_copy = true;
    }
    let theme = world.resource::<Theme>().clone();
    let key = if cut {
        "model-sketch-selection-cut"
    } else {
        "model-sketch-selection-copied"
    };
    let mut commands = world.commands();
    show_notification(
        &mut commands,
        &theme,
        Notification::info(cadrs_ui::i18n::tr(key)).name("sketch-copied-toast"),
    );
    world.flush();
}

/// Ctrl+V while a sketch is edited: pastes the copied sketch.
#[allow(
    clippy::too_many_arguments,
    reason = "a Bevy system takes what it reads as parameters"
)]
fn paste_shortcut(
    mut keys_in: MessageReader<KeyboardInput>,
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    q_fields: Query<(), With<cadrs_ui::KeyboardField>>,
    session: Option<Res<SketchSession>>,
    clipboard: Res<SketchClipboard>,
    tabs: Option<Res<crate::tab_clipboard::TabClipboard>>,
    mut commands: Commands,
) {
    // A tab on the clipboard, copied last: this Ctrl+V pasted it.
    if tabs.is_some_and(|t| t.claimed) {
        keys_in.clear();
        return;
    }
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let typing = focus.get().is_some_and(|e| q_fields.contains(e));
    for k in keys_in.read() {
        if k.state != ButtonState::Pressed || !ctrl || typing || k.shortcut_code() != KeyCode::KeyV
        {
            continue;
        }
        let (Some(s), Some(copied)) = (session.as_ref(), clipboard.0.as_ref()) else {
            continue;
        };
        if s.waiting_for_plane {
            continue;
        }
        let copied = copied.clone();
        let (element, feature) = (s.element, s.feature);
        commands.queue(move |world: &mut World| {
            // Centred on the pointer when it is over the plane; else where it was.
            let cursor = world.resource::<crate::sketch_tools::SketchDraw>().cursor;
            let offset = cursor
                .and_then(|c| bounds_center(&copied.sketch).map(|m| c - m))
                .unwrap_or(SVec2::ZERO);
            let (before, before_points): (Vec<cadrs_sketch::CurveId>, Vec<cadrs_sketch::PointId>) =
                crate::sketch_tools::world_sketch(world)
                    .map(|g| (g.curves.keys().collect(), g.points.keys().collect()))
                    .unwrap_or_default();
            let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
                return;
            };
            let op = copied.paste_op(element, feature, offset);
            if let Err(e) = doc.execute(&EditSketch {
                element,
                feature,
                op,
            }) {
                warn!("cannot paste the sketch: {e}");
                return;
            }
            // The pasted curves are selected, and pasted points of no curve (#804: a copied
            // selection may have lone points).
            let pasted: Vec<cadrs_sketch::SketchEntity> = crate::sketch_tools::world_sketch(world)
                .map(|g| {
                    let curves = g.curves.keys().filter(|k| !before.contains(k));
                    let points = g
                        .points
                        .keys()
                        .filter(|p| !before_points.contains(p) && g.curves_at(*p).next().is_none());
                    curves
                        .map(cadrs_sketch::SketchEntity::Curve)
                        .chain(points.map(cadrs_sketch::SketchEntity::Point))
                        .collect()
                })
                .unwrap_or_default();
            world
                .resource_mut::<crate::sketch_tools::SketchSelection>()
                .0 = pasted;
        });
    }
}

fn bounds_center(s: &Sketch) -> Option<SVec2> {
    let mut pts = s.points.values().map(|p| p.pos);
    let first = pts.next()?;
    let (lo, hi) = pts.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p)));
    Some(lo.midpoint(hi))
}

/// Show dimensions / Hide dimensions.
pub fn toggle_dimensions(world: &mut World, id: FeatureId) {
    let mut shown = world.resource_mut::<ShownDimensions>();
    if !shown.0.remove(&id) {
        shown.0.insert(id);
    }
}

/// Show or hide a sketch, a Plane, a Form or a curve feature (one undo step).
pub fn set_sketch_visible(world: &mut World, id: FeatureId, visible: bool) {
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    let Some(element) = doc.active_element().map(|e| e.id) else {
        return;
    };
    let _ = doc.execute(&SetSketchVisibility {
        element,
        sketch: id,
        visible: Some(visible),
    });
}

/// Show all sketches / Hide all sketches: every sketch of the Part Studio above the rollback
/// bar shown or hidden, as one undo step.
pub fn set_all_sketches_visible(world: &mut World, visible: bool) {
    let hidden = world
        .resource::<crate::parts::PartCache>()
        .hidden_sketches
        .clone();
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    let Some(el) = doc.active_element() else {
        return;
    };
    let element = el.id;
    // Only sketches hidden by the user or by a feature using them (not rolled back ones).
    let bar = el.rollback_index();
    let off = el.all_suppressed();
    let ids: Vec<FeatureId> = el
        .features()
        .iter()
        .enumerate()
        .filter(|(i, f)| {
            f.sketch().is_some()
                && *i < bar
                && hidden.contains(&f.id) == visible
                && !off.contains(&f.id)
        })
        .map(|(_, f)| f.id)
        .collect();
    if ids.is_empty() {
        return;
    }
    let mark = doc.history.undo_len();
    for sketch in ids {
        let _ = doc.execute(&SetSketchVisibility {
            element,
            sketch,
            visible: Some(visible),
        });
    }
    let label = if visible {
        "Show all sketches"
    } else {
        "Hide all sketches"
    };
    doc.squash_element_since(mark, element, label);
}

/// The Plane features of a Part Studio above the rollback bar and the planes its Derived
/// features brought in (`cache`, drawn as they are: `plane_display`), each with whether it is
/// shown.
pub fn plane_features(
    el: &cadrs_core::Element,
    cache: &crate::parts::PartCache,
) -> Vec<(FeatureId, bool)> {
    let bar = el.rollback_index();
    let off = el.all_suppressed();
    let live = |i: usize, f: &cadrs_core::Feature| i < bar && !off.contains(&f.id);
    let own = el
        .features()
        .iter()
        .enumerate()
        .filter(|(i, f)| matches!(f.kind, cadrs_core::FeatureKind::Plane(_)) && live(*i, f))
        .map(|(_, f)| f.id);
    let derived = el
        .features()
        .iter()
        .enumerate()
        .filter(|(i, f)| live(*i, f))
        .filter_map(|(_, f)| cache.derived.get(&f.id))
        .flat_map(|d| d.planes.iter().map(|(id, _)| *id));
    own.chain(derived)
        .map(|id| (id, el.sketch_visibility(id) != Some(false)))
        .collect()
}

/// Whether any plane of a Part Studio is shown, and whether any is hidden: its default planes
/// and its Plane features, Derived ones too (#216).
pub fn planes_shown_hidden(
    el: &cadrs_core::Element,
    cache: &crate::parts::PartCache,
) -> (bool, bool) {
    let shown: Vec<bool> = el
        .hidden_planes()
        .iter()
        .map(|h| !h)
        .chain(plane_features(el, cache).iter().map(|f| f.1))
        .collect();
    (shown.iter().any(|v| *v), shown.iter().any(|v| !v))
}

/// Show all planes / Hide all planes (#216): the default planes and every Plane feature of the
/// Part Studio, as one undo step.
pub fn set_all_planes_visible(world: &mut World, visible: bool) {
    let features = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.active_element())
        .map(|el| plane_features(el, world.resource::<crate::parts::PartCache>()))
        .unwrap_or_default();
    let shown = crate::viewport::PlanesVisible([visible; 3]);
    let defaults_change = *world.resource::<crate::viewport::PlanesVisible>() != shown;
    if let Some(mut doc) = world.get_resource_mut::<ActiveDocument>()
        && let Some(element) = doc.active_element().map(|e| e.id)
    {
        let mut commands: Vec<Box<dyn cadrs_core::Command>> = features
            .iter()
            .filter(|(_, v)| *v != visible)
            .map(|(sketch, _)| {
                Box::new(SetSketchVisibility {
                    element,
                    sketch: *sketch,
                    visible: Some(visible),
                }) as Box<dyn cadrs_core::Command>
            })
            .collect();
        if defaults_change {
            commands.push(Box::new(cadrs_core::commands::SetPlanesHidden {
                element,
                hidden: [!visible; 3],
            }));
        }
        if !commands.is_empty() {
            let label = if visible {
                "Show all planes"
            } else {
                "Hide all planes"
            };
            let _ = doc.execute(&cadrs_core::command::Batch {
                label: label.into(),
                scope: cadrs_core::Scope::Element(element),
                commands,
            });
        }
    }
    // Shown at once (and, where the document can't be edited, as a view setting).
    world
        .resource_mut::<crate::viewport::PlanesVisible>()
        .set_if_neq(shown);
}

/// P (#926): hides every plane of the Part Studio when any is shown, its Plane features too, else
/// shows them all.
pub fn toggle_all_planes(world: &mut World) {
    let defaults = world.resource::<crate::viewport::PlanesVisible>().any();
    let doc = world.get_resource::<ActiveDocument>();
    // A document that can't be edited keeps its Plane features as they are.
    if doc.is_none_or(|d| d.read_only.is_some()) {
        world
            .resource_mut::<crate::viewport::PlanesVisible>()
            .toggle_all();
        return;
    }
    let features = doc.and_then(|d| d.active_element()).is_some_and(|el| {
        plane_features(el, world.resource::<crate::parts::PartCache>())
            .iter()
            .any(|f| f.1)
    });
    set_all_planes_visible(world, !(defaults || features));
}

/// Whether a sketch is shown in the view, or a Plane, a curve feature or a Mate connector (by
/// its own setting alone, #66, #634, #939).
pub fn sketch_shown(world: &World, id: FeatureId) -> bool {
    let el = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.active_element());
    if let Some(el) = el
        && el.feature(id).is_some_and(|f| {
            matches!(
                f.kind,
                cadrs_core::FeatureKind::Plane(_) | cadrs_core::FeatureKind::MateConnector(_)
            ) || crate::plane_display::is_curve(&f.kind)
        })
    {
        return el.sketch_visibility(id) != Some(false);
    }
    !world
        .resource::<crate::parts::PartCache>()
        .hidden_sketches
        .contains(&id)
}

/// Zoom to selection: the view fitted to the faces the feature made (or, for a sketch, its
/// curves), right of the feature panel.
pub fn zoom_to_feature(world: &mut World, id: FeatureId) {
    let mut pts: Vec<Vec3> = Vec::new();
    let sketch = world.get_resource::<ActiveDocument>().and_then(|d| {
        d.active_element()?
            .feature(id)
            .and_then(|f| f.sketch().cloned())
    });
    if let Some(sk) = sketch {
        if let Some(plane) = sk.plane {
            let frame = plane.frame();
            for c in sk.geometry.curves.keys() {
                for p in cadrs_sketch::hit::curve_polyline(&sk.geometry, c) {
                    let w = frame.to_world(p);
                    pts.push(Vec3::new(w[0] as f32, w[1] as f32, w[2] as f32));
                }
            }
        }
    } else {
        let cache = world.resource::<crate::parts::PartCache>();
        for part in &cache.parts {
            let s = &part.solid;
            for f in s.faces.iter().filter(|f| f.name.op == id.0) {
                for t in f.first_triangle..f.first_triangle + f.triangle_count {
                    for k in 0..3 {
                        if let Some(p) = s
                            .indices
                            .get(3 * t + k)
                            .and_then(|i| s.positions.get(*i as usize))
                        {
                            pts.push(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32));
                        }
                    }
                }
            }
        }
        if pts.is_empty() {
            // Nothing of its own left (a boolean, a deleted face): its parts.
            for part in cache
                .parts
                .iter()
                .filter(|p| p.feature == id || p.features.contains(&id))
            {
                pts.extend(
                    part.solid
                        .positions
                        .iter()
                        .map(|q| Vec3::new(q[0] as f32, q[1] as f32, q[2] as f32)),
                );
            }
        }
    }
    if pts.is_empty() {
        return;
    }
    let size = world.resource::<crate::viewport::ViewportRect>().0.size();
    let inset = world.resource::<crate::viewport::DialogInset>().0;
    let mut view = world.resource_mut::<crate::viewport::ViewportView>();
    let to = view.target().fitted_beside(&pts, size, 0.6, inset);
    view.animate_to(to);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #804: the clipboard remembers the sketch a selection came from: only a paste into that
    /// one ties the copies to the curves left behind. A whole sketch has no such ties.
    #[test]
    fn only_a_paste_into_the_source_sketch_keeps_its_equals() {
        let mut s = Sketch::new();
        let holes = [0.0, 30.0].map(|x| {
            let center = s.add_point(SVec2::new(x, 0.0));
            s.curves.insert(cadrs_sketch::Curve {
                kind: cadrs_sketch::CurveKind::Circle {
                    center,
                    radius: 5.0,
                },
                construction: false,
            })
        });
        s.add_constraint(cadrs_sketch::ConstraintOf::Equal(
            cadrs_sketch::CurveRef::Curve(holes[0]),
            cadrs_sketch::CurveRef::Curve(holes[1]),
        ));
        let (element, feature) = (ElementId::new(), FeatureId::new());
        let copied = CopiedSketch {
            name: "Sketch 1".into(),
            sketch: cadrs_sketch::edit::extract(&s, &[holes[1]], &[]),
            source: Some(CopySource {
                element,
                feature,
                equal_to: cadrs_sketch::edit::left_behind_equals(&s, &[holes[1]]),
            }),
        };
        let constraints = |copied: &CopiedSketch, element, feature| {
            let mut t = s.clone();
            copied
                .paste_op(element, feature, SVec2::new(0.0, 40.0))
                .apply(&mut t)
                .unwrap();
            t.constraints.len()
        };
        assert_eq!(constraints(&copied, element, feature), 2);
        assert_eq!(constraints(&copied, element, FeatureId::new()), 1);
        assert_eq!(constraints(&copied, ElementId::new(), feature), 1);
        // A whole sketch's own Equal comes along, tied to nothing here.
        let whole = CopiedSketch::whole("Sketch 1".into(), s.clone());
        assert_eq!(constraints(&whole, element, feature), 2);
    }
}
