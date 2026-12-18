//! Curvature combs in the sketch editor (#856): the sketch dialog's **Show curvature combs**
//! draws a comb on the selected curves of the sketch being edited, or, when no curved curve is
//! selected, on every circle, arc, ellipse, offset ellipse, elliptical arc, Bézier curve and
//! spline that is not construction geometry ([`cadrs_sketch::comb::combed_curves`]; at most
//! 400 curves). A line, or a curve straight all along, has no comb.
//!
//! The curvature is the curve's own, from its derivatives ([`cadrs_sketch::comb`]), so the comb
//! does not change with how finely the curve is drawn; each comb has
//! [`cadrs_sketch::comb::DEFAULT_TEETH`] teeth, evenly spaced along the curve's parameter, and
//! an envelope through the tips of finer samples, smooth where the curvature is. All
//! the combs share one scale ([`cadrs_sketch::comb::auto_scale`]: the longest tooth is a fifth
//! of the combs' size), so tooth lengths compare across curves. The scale is in the sketch's
//! millimetres, not screen pixels as the Part Studio's combs ([`crate::analysis`]) are: the
//! teeth zoom with the curves. They are worked out again whenever the sketch or the selection
//! changes ([`CombCache`]), so a comb (and the shared scale) follows a curve's point or control
//! point while it is dragged.
//!
//! Like the dialog's other display options, it is a view setting: nothing in the document
//! changes, and it is remembered from one sketch to the next.

use bevy::camera::visibility::RenderLayers;
use bevy::gizmos::config::{GizmoConfigGroup, GizmoConfigStore, GizmoLineJoint};
use bevy::prelude::*;
use cadrs_sketch::comb::{Comb, DEFAULT_TEETH, auto_scale, combed_curves, combs};
use cadrs_sketch::{CurveId, PlaneFrame, Sketch, SketchEntity};

use crate::GizmoGroups;
// The Part Studio combs' violet: clear of the sketch's blues, black and orange.
use crate::analysis::{ENVELOPE, TOOTH};
use crate::sketch::{SketchSession, SketchViewSettings};
use crate::sketch_tools::{SVec2, SketchArea, SketchScreen, SketchSelection, session_sketch};
use crate::viewport::OVERLAY_LAYER;
use crate::{ActiveDocument, AppState};

pub struct SketchCombsPlugin;

impl Plugin for SketchCombsPlugin {
    fn build(&self, app: &mut App) {
        app.gizmo_group::<SketchCombGizmos>()
            .add_systems(Startup, configure_gizmos)
            .add_systems(
                Update,
                (sync_layer, draw_combs)
                    .chain()
                    .after(crate::sketch_draw::SketchDrawSet)
                    .run_if(in_state(AppState::Document)),
            );
    }
}

/// The combs' teeth and envelopes: thin, over the sketch's fills like its lines.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct SketchCombGizmos;

fn configure_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<SketchCombGizmos>();
    config.line.width = 1.5;
    // Round joints, as the sketch's lines have: the envelope turns sharply at an ellipse's
    // major ends.
    config.line.joints = GizmoLineJoint::Round(4);
    config.depth_bias = -1.0;
    config.render_layers = RenderLayers::layer(OVERLAY_LAYER);
}

/// The combs draw where the sketch being edited does: the flat view for a sketch on a flat
/// pattern (P3I.6), else over the 3D view.
fn sync_layer(area: Res<SketchArea>, mut store: ResMut<GizmoConfigStore>) {
    let want = match area.flat {
        Some(_) => RenderLayers::layer(crate::sheetmetal_table::FLAT_LAYER),
        None => RenderLayers::layer(OVERLAY_LAYER),
    };
    if store.config::<SketchCombGizmos>().0.render_layers != want {
        store.config_mut::<SketchCombGizmos>().0.render_layers = want;
    }
}

fn draw_combs(
    settings: Res<SketchViewSettings>,
    session: Option<Res<SketchSession>>,
    doc: Option<Res<ActiveDocument>>,
    screen: Res<SketchScreen>,
    selection: Res<SketchSelection>,
    mut cache: Local<CombCache>,
    mut g: Gizmos<SketchCombGizmos>,
) {
    if !settings.show_combs {
        *cache = CombCache::default();
        return;
    }
    let (Some(map), Some(sketch)) = (
        screen.active,
        session_sketch(session.as_deref(), doc.as_deref()),
    ) else {
        return;
    };
    let Some((combs, scale)) = cache.get(sketch, selected_curves(&selection)) else {
        return;
    };
    let scale = *scale;
    let frame = map.plane.frame();
    for comb in combs {
        for t in &comb.teeth {
            g.line(world(&frame, t.at), world(&frame, t.tip(scale)), TOOTH);
        }
        if comb.outline.len() > 1 {
            g.linestrip(
                comb.envelope(scale).into_iter().map(|p| world(&frame, p)),
                ENVELOPE,
            );
        }
    }
}

/// The combs shown last, kept while the sketch and the curves selected in it stay as they were.
#[derive(Default)]
struct CombCache(Option<CachedCombs>);

struct CachedCombs {
    sketch: Sketch,
    selected: Vec<CurveId>,
    /// [`scaled_combs`] of them.
    combs: Option<(Vec<Comb>, f64)>,
}

impl CombCache {
    /// [`scaled_combs`], worked out only if something changed.
    fn get(&mut self, sketch: &Sketch, selected: Vec<CurveId>) -> Option<&(Vec<Comb>, f64)> {
        if !self
            .0
            .as_ref()
            .is_some_and(|c| c.selected == selected && c.sketch == *sketch)
        {
            self.0 = Some(CachedCombs {
                combs: scaled_combs(sketch, &selected),
                sketch: sketch.clone(),
                selected,
            });
        }
        self.0.as_ref()?.combs.as_ref()
    }
}

/// The curves picked in the sketch selection, in the order they were picked.
fn selected_curves(selection: &SketchSelection) -> Vec<CurveId> {
    selection
        .0
        .iter()
        .filter_map(|e| match e {
            SketchEntity::Curve(c) => Some(*c),
            _ => None,
        })
        .collect()
}

/// A cap on the curves combed (a sketch with many arcs, an imported drawing), as the Part
/// Studio's combs have.
const MAX_COMBED_CURVES: usize = 400;

/// The combs drawn for `selected` (see the module docs) and their one scale. `None` when no
/// curve is curved.
fn scaled_combs(sketch: &Sketch, selected: &[CurveId]) -> Option<(Vec<Comb>, f64)> {
    let mut curves = combed_curves(sketch, selected);
    curves.truncate(MAX_COMBED_CURVES);
    let combs = combs(sketch, &curves, DEFAULT_TEETH);
    let scale = auto_scale(&combs)?;
    Some((combs, scale))
}

fn world(frame: &PlaneFrame, p: SVec2) -> Vec3 {
    let w = frame.to_world(p);
    Vec3::new(w[0] as f32, w[1] as f32, w[2] as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arc(s: &mut Sketch, r: f64) -> CurveId {
        let center = s.add_point(SVec2::ZERO);
        let start = s.add_point(SVec2::new(r, 0.0));
        let end = s.add_point(SVec2::new(0.0, r));
        s.curves.insert(cadrs_sketch::Curve {
            kind: cadrs_sketch::CurveKind::Arc { center, start, end },
            construction: false,
        })
    }

    #[test]
    fn one_comb_alone_fits_a_fifth_of_its_size() {
        let mut s = Sketch::new();
        let id = arc(&mut s, 10.0);
        let (combs, scale) = scaled_combs(&s, &[]).unwrap();
        assert_eq!(combs.len(), 1);
        assert_eq!(combs[0].curve, id);
        assert_eq!(combs[0].teeth.len(), DEFAULT_TEETH);
        // Its teeth (all as long, an arc's) are a fifth of the box around it.
        let size = 10.0 * 2f64.sqrt();
        for t in &combs[0].teeth {
            assert!((t.at.distance(t.tip(scale)) - size / 5.0).abs() < 1e-9);
        }
    }

    #[test]
    fn only_the_selected_curves_are_combed() {
        let mut s = Sketch::new();
        let small = arc(&mut s, 5.0);
        let big = arc(&mut s, 20.0);
        let line = s.add_line(SVec2::ZERO, SVec2::new(5.0, 5.0));
        let selection = SketchSelection(vec![
            SketchEntity::Point(s.add_point(SVec2::ZERO)),
            SketchEntity::Curve(line),
            SketchEntity::Curve(small),
        ]);
        let picked = selected_curves(&selection);
        assert_eq!(picked, vec![line, small]);
        // The line has no comb: one comb, the small arc's, its scale fitted to it alone.
        let (combs, scale) = scaled_combs(&s, &picked).unwrap();
        assert_eq!(combs.len(), 1);
        assert_eq!(combs[0].curve, small);
        let tooth = combs[0].teeth[0];
        assert!((tooth.at.distance(tooth.tip(scale)) - 5.0 * 2f64.sqrt() / 5.0).abs() < 1e-9);
        // Only the line selected: every curved curve, as with nothing selected.
        let (combs, _) = scaled_combs(&s, &[line]).unwrap();
        let mut shown: Vec<_> = combs.iter().map(|c| c.curve).collect();
        shown.sort();
        let mut want = vec![small, big];
        want.sort();
        assert_eq!(shown, want);
        // Nothing curved in the sketch: nothing is drawn.
        let mut lines = Sketch::new();
        let only = lines.add_line(SVec2::ZERO, SVec2::new(5.0, 5.0));
        assert!(scaled_combs(&lines, &[only]).is_none());
        assert!(scaled_combs(&Sketch::new(), &[]).is_none());
    }

    /// The combs kept between frames are the ones worked out afresh: while nothing changes,
    /// after a point moves (a drag) and after another curve is selected.
    #[test]
    fn kept_combs_follow_the_sketch_and_the_selection() {
        let mut s = Sketch::new();
        let (small, big) = (arc(&mut s, 5.0), arc(&mut s, 20.0));
        let mut cache = CombCache::default();
        let check = |cache: &mut CombCache, s: &Sketch, selected: &[CurveId]| {
            let want = scaled_combs(s, selected);
            assert_eq!(cache.get(s, selected.to_vec()), want.as_ref());
        };
        check(&mut cache, &s, &[]);
        let kept = cache.get(&s, vec![]).unwrap().0.as_ptr();
        assert_eq!(cache.get(&s, vec![]).unwrap().0.as_ptr(), kept, "kept");
        check(&mut cache, &s, &[big]);
        let cadrs_sketch::CurveKind::Arc { start, end, .. } = s.curves[small].kind else {
            unreachable!()
        };
        s.points[start].pos = SVec2::new(8.0, 0.0);
        s.points[end].pos = SVec2::new(0.0, 8.0);
        check(&mut cache, &s, &[]);
        check(&mut cache, &s, &[small]);
        // Nothing curved left.
        s.curves.clear();
        check(&mut cache, &s, &[]);
    }
}
