//! Curvature combs in the sketch editor (#856): the sketch dialog's **Show curvature combs**
//! draws a comb on the selected curves of the sketch being edited, or, with no curve selected,
//! on every arc, circle, ellipse, Bézier curve and spline that is not construction geometry
//! ([`cadrs_sketch::comb::combed_curves`]; at most 400 curves). A line has no comb.
//!
//! The curvature is the curve's own, from its derivatives ([`cadrs_sketch::comb`]), so the comb
//! does not change with how finely the curve is drawn; each comb has
//! [`cadrs_sketch::comb::DEFAULT_TEETH`] teeth, evenly spaced along the curve's parameter. All
//! the combs share one scale ([`cadrs_sketch::comb::auto_scale`]: the longest tooth is a fifth
//! of the combs' size), so tooth lengths compare across curves. They are drawn from the sketch
//! as it is each frame, so a comb follows a curve's point or control point while it is dragged.
//!
//! Like the dialog's other display options, it is a view setting: nothing in the document
//! changes, and it is remembered from one sketch to the next.

use bevy::camera::visibility::RenderLayers;
use bevy::gizmos::config::{GizmoConfigGroup, GizmoConfigStore};
use bevy::prelude::*;
use cadrs_sketch::comb::{DEFAULT_TEETH, auto_scale, combed_curves, curve_comb};
use cadrs_sketch::{CurveId, PlaneFrame, Sketch, SketchEntity};

use crate::GizmoGroups;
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

/// The teeth, and the line through their tips. The same violet as the Part Studio's combs
/// ([`crate::analysis`]), clear of the sketch's blues, black and orange.
const TOOTH: Color = Color::srgb(0.42, 0.28, 0.82);
const ENVELOPE: Color = Color::srgb(0.30, 0.16, 0.66);

fn draw_combs(
    settings: Res<SketchViewSettings>,
    session: Option<Res<SketchSession>>,
    doc: Option<Res<ActiveDocument>>,
    screen: Res<SketchScreen>,
    selection: Res<SketchSelection>,
    mut g: Gizmos<SketchCombGizmos>,
) {
    if !settings.show_combs {
        return;
    }
    let (Some(map), Some(sketch)) = (
        screen.active,
        session_sketch(session.as_deref(), doc.as_deref()),
    ) else {
        return;
    };
    let frame = map.plane.frame();
    for line in comb_lines(sketch, &selected_curves(&selection)) {
        match line {
            CombLine::Tooth(foot, tip) => g.line(world(&frame, foot), world(&frame, tip), TOOTH),
            CombLine::Envelope(tips) => {
                g.linestrip(tips.into_iter().map(|p| world(&frame, p)), ENVELOPE)
            }
        }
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

/// One line of a comb, in sketch coordinates.
#[derive(Debug, Clone, PartialEq)]
enum CombLine {
    /// A tooth: its foot on the curve and its tip.
    Tooth(SVec2, SVec2),
    /// The line through a comb's tips.
    Envelope(Vec<SVec2>),
}

/// What is drawn for the combs of `selected` (or of every curved curve; see the module docs),
/// all at one scale: each comb's teeth, then its envelope. Nothing when no curve is curved.
fn comb_lines(sketch: &Sketch, selected: &[CurveId]) -> Vec<CombLine> {
    let combs: Vec<_> = combed_curves(sketch, selected)
        .into_iter()
        .take(MAX_COMBED_CURVES)
        .filter_map(|c| curve_comb(sketch, c, DEFAULT_TEETH))
        .collect();
    let Some(scale) = auto_scale(&combs) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for comb in &combs {
        out.extend(
            comb.teeth
                .iter()
                .map(|t| CombLine::Tooth(t.at, t.tip(scale))),
        );
        if comb.teeth.len() > 1 {
            out.push(CombLine::Envelope(comb.envelope(scale)));
        }
    }
    out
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
    fn a_comb_is_its_teeth_and_their_envelope() {
        let mut s = Sketch::new();
        arc(&mut s, 10.0);
        let lines = comb_lines(&s, &[]);
        assert_eq!(lines.len(), DEFAULT_TEETH + 1);
        let Some(CombLine::Envelope(envelope)) = lines.last() else {
            panic!("the envelope comes last");
        };
        assert_eq!(envelope.len(), DEFAULT_TEETH);
        // One comb alone: its teeth (all as long, an arc's) are a fifth of its size, and the
        // envelope runs through their tips.
        let size = 10.0 * 2f64.sqrt();
        for (line, end) in lines[..DEFAULT_TEETH].iter().zip(envelope) {
            let CombLine::Tooth(foot, tip) = line else {
                panic!("teeth first");
            };
            assert!((foot.distance(*tip) - size / 5.0).abs() < 1e-9);
            assert_eq!(tip, end);
        }
    }

    #[test]
    fn only_the_selected_curves_are_combed() {
        let mut s = Sketch::new();
        let small = arc(&mut s, 5.0);
        arc(&mut s, 20.0);
        let line = s.add_line(SVec2::ZERO, SVec2::new(5.0, 5.0));
        let selection = SketchSelection(vec![
            SketchEntity::Point(s.add_point(SVec2::ZERO)),
            SketchEntity::Curve(line),
            SketchEntity::Curve(small),
        ]);
        let picked = selected_curves(&selection);
        assert_eq!(picked, vec![line, small]);
        // The line has no comb: one comb, the small arc's.
        let lines = comb_lines(&s, &picked);
        assert_eq!(lines.len(), DEFAULT_TEETH + 1);
        assert!(lines.iter().all(|l| match l {
            CombLine::Tooth(foot, _) => (foot.length() - 5.0).abs() < 1e-9,
            CombLine::Envelope(_) => true,
        }));
        // Only lines selected, or none in the sketch: nothing is drawn.
        assert!(comb_lines(&s, &[line]).is_empty());
        assert!(comb_lines(&Sketch::new(), &[]).is_empty());
    }
}
