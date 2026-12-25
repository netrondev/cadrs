//! [`SketchOp`]: the edits drawing tools make. `cadrs_core` wraps each one in a command, so
//! every sketch edit is undoable.
//!
//! Every edit ends by solving the sketch ([`crate::solve::solve`]), so geometry always satisfies
//! its constraints and dimensions (conflicting ones are left unsolved, and drawn red).

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::constraint::{Constraint, ConstraintOf, CurveRef, PointRef};
use crate::solve::{self, Source};
use crate::{
    ConstraintId, ConstraintSpec, Curve, CurveId, CurveKind, Dimension, DimensionId, PointId,
    PointSpec, Sketch, Vec2,
};

/// The undo-menu label of an edit that came in as data (JSON), which has none.
fn default_label() -> &'static str {
    "Sketch edit"
}

/// A curve reference given as one (`{"Curve": id}`, `"XAxis"`) or, as before plane axes could
/// be mirror lines (#31), as a bare curve id.
fn curve_or_ref<'de, D: serde::Deserializer<'de>>(d: D) -> Result<CurveRef, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        Id(CurveId),
        Ref(CurveRef),
    }
    Ok(match Either::deserialize(d)? {
        Either::Id(k) => CurveRef::Curve(k),
        Either::Ref(r) => r,
    })
}

/// One edit of a sketch's geometry. Serialized as data (`{"type": "add_circle", …}`), so an
/// assistant can make any edit the sketch engine makes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SketchOp {
    /// Lines through `points` in order (closing back to the first if `closed`). A point placed
    /// where one already exists shares it, so chained lines and rectangle corners connect.
    AddPolyline {
        points: Vec<Vec2>,
        closed: bool,
        construction: bool,
        /// Shown in the undo menu ("Add line", "Add rectangle").
        #[serde(skip_deserializing, default = "default_label")]
        label: &'static str,
    },
    AddCircle {
        center: Vec2,
        radius: f64,
        construction: bool,
    },
    /// A center-point rectangle: four corner lines and the center point, held midway between
    /// opposite corners by a hidden constraint (as the course's `ex2-step13.png` shows it: a
    /// hollow center point, no diagonals), so placing the center places the rectangle.
    AddCenterRectangle {
        center: Vec2,
        corners: [Vec2; 4],
        construction: bool,
    },
    /// An arc counter-clockwise from `start` to `end` around `center`. `end` is projected onto
    /// the circle through `start`.
    AddArc {
        center: Vec2,
        start: Vec2,
        end: Vec2,
        construction: bool,
    },
    /// Deletes curves (and the points only they used), points (and the curves using them),
    /// dimensions and constraints.
    Delete {
        curves: Vec<CurveId>,
        points: Vec<PointId>,
        dimensions: Vec<DimensionId>,
        constraints: Vec<ConstraintId>,
    },
    /// Makes curves construction geometry, or regular geometry.
    SetConstruction {
        curves: Vec<CurveId>,
        construction: bool,
    },
    /// Moves points.
    MovePoints { moves: Vec<(PointId, Vec2)> },
    /// Sets point positions and circle radii (the end of a drag, already solved).
    SetGeometry {
        points: Vec<(PointId, Vec2)>,
        radii: Vec<(CurveId, f64)>,
    },
    /// Adds constraints between existing entities (the constraint tools). Two points made
    /// coincident become one point once solved, like curves drawn from a shared end.
    AddConstraint {
        constraints: Vec<Constraint>,
        /// Shown in the undo menu ("Add horizontal").
        #[serde(skip_deserializing, default = "default_label")]
        label: &'static str,
    },
    /// Records a driving dimension (replacing one of the same kind on the same geometry). The
    /// tool's moves and radii are a good first guess; the solve that ends every edit makes the
    /// dimension (and every constraint) hold.
    SetDimension {
        dimension: Dimension,
        moves: Vec<(PointId, Vec2)>,
        radii: Vec<(CurveId, f64)>,
    },
    /// Gives an existing dimension a new value (the Dimension tool's edit box).
    SetDimensionValue { id: DimensionId, value: f64 },
    /// Makes a dimension driving (solved, with its current measured value) or driven.
    SetDimensionDriven { id: DimensionId, driven: bool },
    /// Keeps (or with `None` drops) the expression a dimension's value was typed as (P3F.4,
    /// `#piston_d + #clearance`); the value itself is set by [`SketchOp::SetDimensionValue`].
    SetDimensionExpr {
        id: DimensionId,
        expr: Option<String>,
    },
    /// Moves a dimension's label (see [`Dimension::offset`] and [`Dimension::along`]).
    MoveDimensionLabel {
        id: DimensionId,
        offset: f64,
        along: f64,
    },
    /// Measures an angle dimension round the outside of its angle (`outside`: more than half a
    /// turn) or between its rays, as its label was dragged (#96): the other way round, 360°
    /// less. The geometry stays as it is.
    SetAngleOutside { id: DimensionId, outside: bool },
    /// Adds constraints described by positions (see [`ConstraintSpec`]). Specs that do not
    /// resolve (the geometry is not there) and duplicates are skipped.
    AddConstraints(Vec<ConstraintSpec>),
    /// Mirrors curves in a line or a sketch axis (the Mirror tool), linking each copy to its
    /// source with a Symmetric constraint (see [`crate::edit::mirror`]).
    Mirror {
        #[serde(deserialize_with = "curve_or_ref")]
        axis: CurveRef,
        curves: Vec<CurveId>,
    },
    /// Patterns curves and lone points (the sketch Pattern tool, #346): copies in rows or round
    /// a centre, each tied to the seed so editing the seed moves them (see
    /// [`crate::pattern::add`]).
    AddPattern {
        kind: crate::pattern::PatternKind,
        curves: Vec<CurveId>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        points: Vec<PointId>,
        /// The formulas its numbers were typed as (#643).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        expressions: Vec<(crate::pattern::PatternField, String)>,
    },
    /// Changes a sketch pattern's count, spacing, direction or angle: its copies are made
    /// again from the seed ([`crate::pattern::edit`]).
    EditPattern {
        id: crate::PatternId,
        kind: crate::pattern::PatternKind,
    },
    /// Keeps (or with `None` drops) the formula one of a pattern's numbers was typed as
    /// (#643), as [`SketchOp::SetDimensionExpr`] does a dimension's.
    SetPatternExpr {
        id: crate::PatternId,
        field: crate::pattern::PatternField,
        expr: Option<String>,
    },
    /// Deletes a sketch pattern and its copies, keeping the seed ([`crate::pattern::delete`]).
    DeletePattern { id: crate::PatternId },
    /// Offsets a chain of curves (from [`crate::edit::chain_of`]) by `distance`, to the left of
    /// its direction of travel or the right, with a driving offset dimension whose label sits
    /// at `label` (its `offset`, `along`). See [`crate::edit::offset`].
    Offset {
        chain: Vec<(CurveId, bool)>,
        distance: f64,
        left: bool,
        label: (f64, f64),
        /// Both sides at the one distance ([`crate::edit::OffsetOptions::symmetric`]); edits
        /// recorded before it load as one-sided.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        symmetric: bool,
        /// The copies are construction geometry
        /// ([`crate::edit::OffsetOptions::construction`]).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        construction: bool,
    },
    /// Scales the whole sketch about `center` (the first dimension, S13.3; see
    /// [`crate::edit::scale`]).
    Scale { center: Vec2, factor: f64 },
    /// A sketch point on its own (S10.1). Refused where a point already is.
    AddPoint { pos: Vec2 },
    /// Deletes the coincidence at a point (its context menu): its coincident constraints go,
    /// and the curves that share it each get a point of their own there, free to come apart
    /// (see [`Sketch::split_point`]).
    SplitPoint { point: PointId },
    /// Gives one curve a point of its own where it shares `point` with others
    /// ([`Sketch::detach`]): what else is there stays joined.
    Detach { curve: CurveId, point: PointId },
    /// An ellipse (S8): its center, the end of its major axis and its minor radius. With
    /// `axes` (#791), its major and minor axes too, as construction lines held to it (see
    /// [`crate::entity::ellipse_axes`]); off when not given, so edits recorded before it load.
    AddEllipse {
        center: Vec2,
        major: Vec2,
        minor: f64,
        construction: bool,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        axes: bool,
    },
    /// Part of an ellipse: its center, the end of its major axis, its minor radius, and the
    /// arc from `start` counter-clockwise to `end` (both on the ellipse; ends placed on existing
    /// points share them). What other programs' elliptical arcs come in as (FreeCAD's
    /// `ArcOfEllipse`).
    AddEllipseArc {
        center: Vec2,
        major: Vec2,
        minor: f64,
        start: Vec2,
        end: Vec2,
        construction: bool,
    },
    /// A Bézier curve (S12.14, Final; Onshape's, of degree 2 to 15): its control points, from
    /// its start `points[0]` to its end, the last (three to sixteen; four make a cubic). An end
    /// placed on an existing point shares it (so a curve drawn from another's end joins it).
    AddBezier {
        #[serde(with = "crate::geom::bezier_points")]
        points: Vec<Vec2>,
        construction: bool,
    },
    /// A polygon on a construction circle (S7, see [`crate::entity::add_polygon`]).
    AddPolygon {
        center: Vec2,
        radius: f64,
        angle: f64,
        sides: u32,
        inscribed: bool,
        construction: bool,
    },
    /// A slot round a line or arc (S6, see [`crate::entity::slot`]).
    Slot {
        source: CurveId,
        width: f64,
        equal_to: Option<CurveId>,
        construction: bool,
    },
    /// A sketch fillet at a corner (S9.1, see [`crate::entity::fillet`]).
    Fillet {
        corner: PointId,
        radius: f64,
        equal_to: Option<CurveId>,
    },
    /// A curvature-continuous corner (issue #578, see [`crate::entity::fillet_curvature`]): it
    /// leaves the corner's first line `d1` from the corner and the second `d2` from it.
    /// Without a `d2` both are `d1`, and one dimension drives them.
    FilletCurvature {
        corner: PointId,
        d1: f64,
        #[serde(default)]
        d2: Option<f64>,
    },
    /// A sketch chamfer at a corner (S9.2, see [`crate::entity::chamfer`]).
    Chamfer {
        corner: PointId,
        d1: f64,
        d2: f64,
        /// The extensions of a chamfer made earlier in the same use: linked to it.
        equal_to: Option<[CurveId; 2]>,
    },
    /// A sketch fillet given by its two sides (#801): two lines that need not share an end are
    /// first brought to where they meet (see [`crate::modify::meet_lines`]), then filleted
    /// there as [`SketchOp::Fillet`] does, in one step.
    FilletLines {
        /// The two lines (in either order).
        lines: [CurveId; 2],
        radius: f64,
        /// The arc of a fillet made earlier in the same use: equal to it, with no radius
        /// dimension of its own.
        equal_to: Option<CurveId>,
    },
    /// A sketch chamfer given by its two sides (#801), brought to where they meet as for
    /// [`SketchOp::FilletLines`], then chamfered as [`SketchOp::Chamfer`] does.
    ChamferLines {
        /// The two lines: `d1` runs along the first from where they meet, `d2` along the
        /// second. Linked to an earlier chamfer (`equal_to`), each distance goes along the edge
        /// running the same way as that chamfer's instead, as for [`SketchOp::Chamfer`].
        lines: [CurveId; 2],
        d1: f64,
        d2: f64,
        /// The extensions of a chamfer made earlier in the same use: linked to it.
        equal_to: Option<[CurveId; 2]>,
    },
    /// Trims curves at points on them (S17.1: one pick, or every curve a drag crossed, as one
    /// step) and deletes standalone points (see [`crate::modify::trim_all`]).
    Trim {
        picks: Vec<(CurveId, Vec2)>,
        points: Vec<PointId>,
    },
    /// Extends a line's or arc's free end to `to`, on curve `by` (S17.3, see
    /// [`crate::modify::extend`]).
    Extend {
        curve: CurveId,
        end: PointId,
        to: Vec2,
        by: Option<CurveId>,
    },
    /// Splits a line or arc at points on it, or a circle at two or more (S18.1, see
    /// [`crate::modify::split`]).
    Split { curve: CurveId, at: Vec<Vec2> },
    /// A text entity (S16.1): its box from the lower-left corner `origin` along `dir` (unit),
    /// `height` from the baseline to the capitals' top; the width follows from the text.
    AddText {
        origin: Vec2,
        dir: Vec2,
        height: f64,
        style: crate::text::TextStyle,
    },
    /// New text or style for a text entity (S16.3, Edit text): its box keeps its lower-left
    /// corner, direction and height.
    EditText {
        id: crate::TextId,
        style: crate::text::TextStyle,
    },
    /// Makes `line` normal to a plane (S12.10, Final re-audit): the plane's trace in the sketch
    /// (`trace`, from `link`) is used as a construction line, and the line is held square to
    /// it by a Normal constraint.
    NormalToPlane {
        line: CurveId,
        trace: (Vec2, Vec2),
        link: crate::Link,
    },
    /// Projects shapes into the sketch, each linked to its source (S20, Use).
    Use {
        items: Vec<(crate::projection::Projected, crate::Link)>,
    },
    /// [`SketchOp::Use`] as construction geometry, skipping what is used already: the part
    /// edges a sketch tool snapped to ([`crate::external`]).
    UseConstruction {
        items: Vec<(crate::projection::Projected, crate::Link)>,
    },
    /// [`SketchOp::UseConstruction`] as [`crate::Sketch::references`]: outside geometry a
    /// constraint or dimension refers to, not drawn, but for its points at `shown` (sketch
    /// points placed on them).
    UseReference {
        items: Vec<(crate::projection::Projected, crate::Link)>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        shown: Vec<Vec2>,
    },
    /// Pastes a copied sketch's geometry, constraints and dimensions (P3D.1, the feature
    /// menu's Copy sketch), moved by `offset` (see [`crate::edit::paste`]). Pasting part of a
    /// sketch back into it, `equal_to` has the copied curves to keep Equal to one that stayed
    /// behind, by their ids there ([`crate::edit::left_behind_equals`], #804).
    Paste {
        sketch: Box<Sketch>,
        offset: Vec2,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        equal_to: Vec<(CurveId, CurveId)>,
    },
    /// P3D.4 (IR6.10): offsets a part face's outer loop (see [`crate::face_offset`]): the
    /// loop is used as construction geometry and offset like [`SketchOp::Offset`].
    OffsetLoop {
        items: Vec<(crate::projection::Projected, crate::Link)>,
        distance: f64,
        left: bool,
        label: (f64, f64),
    },
    /// Several edits as one command (a tool adding geometry together with its automatic
    /// constraints). The label is the first edit's.
    Batch(Vec<SketchOp>),
    /// A spline through `points` ([`crate::spline`]): closed (periodic) or open, with optional
    /// end derivatives. A point placed where one already exists shares it.
    AddSpline {
        points: Vec<Vec2>,
        periodic: bool,
        start_tangent: Option<Vec2>,
        end_tangent: Option<Vec2>,
        construction: bool,
    },
    /// Sets (or clears) an open spline's end derivatives: its handles.
    SetSplineTangents {
        curve: CurveId,
        start: Option<Vec2>,
        end: Option<Vec2>,
    },
}

impl SketchOp {
    /// Shown in the undo menu.
    pub fn label(&self) -> String {
        match self {
            SketchOp::AddPolyline { label, .. } => (*label).into(),
            SketchOp::AddCircle { .. } => "Add circle".into(),
            SketchOp::AddCenterRectangle { .. } => "Add rectangle".into(),
            SketchOp::AddArc { .. } => "Add arc".into(),
            SketchOp::Delete { .. } => "Delete".into(),
            SketchOp::SetConstruction {
                construction: true, ..
            } => "Make construction".into(),
            SketchOp::SetConstruction { .. } => "Make regular geometry".into(),
            SketchOp::MovePoints { .. } => "Move".into(),
            SketchOp::SetGeometry { .. } => "Drag".into(),
            SketchOp::AddConstraint { label, .. } => (*label).into(),
            SketchOp::SetDimension { .. } => "Dimension".into(),
            SketchOp::SetDimensionValue { .. } => "Edit dimension".into(),
            SketchOp::MoveDimensionLabel { .. } | SketchOp::SetAngleOutside { .. } => {
                "Move dimension".into()
            }
            SketchOp::SetDimensionDriven { driven: false, .. } => {
                "Change to driving dimension".into()
            }
            SketchOp::SetDimensionDriven { .. } => "Change to driven dimension".into(),
            SketchOp::SetDimensionExpr { .. } => "Edit dimension".into(),
            SketchOp::AddConstraints(_) => "Add constraints".into(),
            SketchOp::Mirror { .. } => "Mirror".into(),
            SketchOp::AddPattern {
                kind: crate::pattern::PatternKind::Linear { .. },
                ..
            } => "Linear pattern".into(),
            SketchOp::AddPattern { .. } => "Circular pattern".into(),
            SketchOp::EditPattern { .. } | SketchOp::SetPatternExpr { .. } => "Edit pattern".into(),
            SketchOp::DeletePattern { .. } => "Delete pattern".into(),
            SketchOp::Offset { .. } => "Offset".into(),
            SketchOp::Scale { .. } => "Scale sketch".into(),
            SketchOp::AddPoint { .. } => "Add point".into(),
            SketchOp::SplitPoint { .. } | SketchOp::Detach { .. } => {
                "Delete coincident constraint".into()
            }
            SketchOp::AddEllipse { .. } => "Add ellipse".into(),
            SketchOp::AddEllipseArc { .. } => "Add elliptical arc".into(),
            SketchOp::AddBezier { .. } => "Add Bézier curve".into(),
            SketchOp::AddPolygon { .. } => "Add polygon".into(),
            SketchOp::Slot { .. } => "Slot".into(),
            SketchOp::Fillet { .. } | SketchOp::FilletLines { .. } => "Fillet".into(),
            SketchOp::FilletCurvature { .. } => "Fillet".into(),
            SketchOp::Chamfer { .. } | SketchOp::ChamferLines { .. } => "Chamfer".into(),
            SketchOp::Trim { .. } => "Trim".into(),
            SketchOp::Extend { .. } => "Extend".into(),
            SketchOp::Split { .. } => "Split".into(),
            SketchOp::AddText { .. } => "Add text".into(),
            SketchOp::EditText { .. } => "Edit text".into(),
            SketchOp::Use { .. }
            | SketchOp::UseConstruction { .. }
            | SketchOp::UseReference { .. } => "Use".into(),
            SketchOp::NormalToPlane { .. } => "Add normal".into(),
            SketchOp::Paste { .. } => "Paste sketch".into(),
            SketchOp::OffsetLoop { .. } => "Offset".into(),
            // The edit itself, not the part edges it uses on the way.
            SketchOp::Batch(ops) => ops
                .iter()
                .find(|o| {
                    !matches!(
                        o,
                        SketchOp::UseConstruction { .. } | SketchOp::UseReference { .. }
                    )
                })
                .or(ops.first())
                .map_or_else(|| "Edit".into(), |o| o.label()),
            SketchOp::AddSpline { .. } => "Add spline".into(),
            SketchOp::SetSplineTangents { .. } => "Spline handle".into(),
        }
    }

    /// Applies the edit and solves the sketch. Errors leave the sketch half-edited; the command
    /// layer restores it.
    pub fn apply(&self, s: &mut Sketch) -> Result<(), String> {
        self.pre_move(s);
        // Which way each angle turns, as the geometry is before the edit (and a new one's, as it
        // is before the solve).
        s.fix_angle_turns();
        let old: Vec<(DimensionId, Dimension)> =
            s.dimensions.iter().map(|(k, d)| (k, *d)).collect();
        self.apply_raw(s)?;
        if self.removes() {
            s.prune_references();
        }
        s.fix_angle_turns();
        let changed: Vec<(DimensionId, f64, f64)> = old
            .into_iter()
            .filter_map(|(k, was)| {
                let d = s.dimensions.get(k)?;
                let v = value_as_now(&was, d);
                (d.value != v && d.kind.quantity() != crate::units::Quantity::Count)
                    .then_some((k, v, d.value))
            })
            .collect();
        let edited = (!changed.is_empty()).then(|| s.clone());
        swing_angles(s, &changed);
        // An angle turned far goes round in steps, as a hinge would, what hangs on it following;
        // so does an arc's angle (#799).
        let far = changed.iter().any(|(k, old, new)| {
            matches!(
                s.dimensions[*k].kind,
                crate::DimensionKind::Angle { .. } | crate::DimensionKind::ArcAngle { .. }
            ) && (new - old).abs() > FAR_TURN
        });
        let mut report = self.solve(s);
        if let Some(edited) = edited
            && (far || misses(&report, &changed))
            && let Some((t, r)) = self.solve_in_steps(&edited, &changed)
        {
            *s = t;
            report = r;
        }
        self.merge_coincident(s, &report.conflicting);
        s.prune_derived();
        Ok(())
    }

    /// Solves the sketch after the edit, first keeping still what the edit holds or moving
    /// what it moves first.
    fn solve(&self, s: &mut Sketch) -> solve::SolveReport {
        let mut held = Vec::new();
        self.held(s, &mut held);
        if !held.is_empty() {
            solve_holding(s, &held);
        } else if let Some(w) = self.weights(s) {
            solve_moving_first(s, &w);
        }
        solve::solve(s)
    }

    /// Solves new dimension values (`changed`: each dimension's old and new value) the solve
    /// could not reach in one go in equal steps from the old values, each solve starting where
    /// the last ended: halves, then quarters, up to [`MAX_DIMENSION_STEPS`]. A mirror axis
    /// turned 35° swings what it mirrors 70°, too far from where the solve starts (#93).
    /// `edited` is the sketch with the edit applied, before solving.
    fn solve_in_steps(
        &self,
        edited: &Sketch,
        changed: &[(DimensionId, f64, f64)],
    ) -> Option<(Sketch, solve::SolveReport)> {
        let mut n = 2;
        while n <= MAX_DIMENSION_STEPS {
            let mut s = edited.clone();
            let mut report = None;
            for k in 1..=n {
                let (t0, t) = ((k - 1) as f64 / n as f64, k as f64 / n as f64);
                let mut swung = Vec::new();
                for (id, old, new) in changed {
                    let kind = s.dimensions[*id].kind;
                    let v = step_value(kind, *old, *new, t);
                    s.dimensions[*id].value = v;
                    swung.push((*id, step_value(kind, *old, *new, t0), v));
                }
                swing_angles(&mut s, &swung);
                let r = self.solve(&mut s);
                if misses(&r, changed) {
                    report = None;
                    break;
                }
                report = Some(r);
            }
            if let Some(r) = report {
                return Some((s, r));
            }
            n *= 2;
        }
        None
    }

    /// A first guess before solving: a new Normal turns a free line about its middle to point
    /// at the circle's center, keeping its length (instead of the solve stretching it).
    fn pre_move(&self, s: &mut Sketch) {
        match self {
            SketchOp::AddConstraint { constraints, .. } => {
                for c in constraints {
                    pre_place(s, c);
                    let ConstraintOf::Normal(CurveRef::Curve(l), CurveRef::Curve(k)) = *c else {
                        continue;
                    };
                    let (Some(CurveKind::Line { a, b }), Some(center)) = (
                        s.curves.get(l).map(|c| c.kind),
                        match s.curves.get(k).map(|c| c.kind) {
                            Some(
                                CurveKind::Circle { center, .. } | CurveKind::Arc { center, .. },
                            ) => Some(s.pos(center)),
                            _ => None,
                        },
                    ) else {
                        continue;
                    };
                    // Only a line whose ends are its own and free.
                    let free = |p: PointId| {
                        s.curves_at(p).count() == 1
                            && !s.constraints.values().any(|x| x.uses_point(p))
                            && !s.dimensions.values().any(|d| d.kind.uses_point(p))
                    };
                    let busy = s
                        .constraints
                        .values()
                        .any(|x| x.uses_curve(l) && !matches!(x, ConstraintOf::Normal(..)));
                    if !free(a) || !free(b) || busy {
                        continue;
                    }
                    let (pa, pb) = (s.pos(a), s.pos(b));
                    let mid = pa.midpoint(pb);
                    let half = pa.distance(pb) / 2.0;
                    let to = center - mid;
                    if to.length() < 1e-9 || half < 1e-9 {
                        continue;
                    }
                    let mut dir = to.normalize();
                    if dir.dot(pb - pa) < 0.0 {
                        dir = -dir;
                    }
                    move_points(s, &[(a, mid - dir * half), (b, mid + dir * half)]);
                }
            }
            SketchOp::Batch(ops) => {
                for op in ops {
                    op.pre_move(s);
                }
            }
            _ => {}
        }
    }

    /// How much each point resists moving in this edit's solve: a dimension's new value moves
    /// its first point first, then its second, and other geometry as little as it can.
    fn weights(&self, s: &Sketch) -> Option<Vec<(PointId, f64)>> {
        match self {
            SketchOp::SetDimensionValue { id, .. } => {
                let pts = s.dimensions.get(*id)?.kind.points();
                if pts.is_empty() {
                    return None;
                }
                Some(
                    pts.iter()
                        .enumerate()
                        .map(|(i, p)| (*p, if i == 0 { 1.0 } else { 4.0 }))
                        .collect(),
                )
            }
            _ => None,
        }
    }

    /// What the edit's solve keeps still when it can: a new Symmetric constraint moves only
    /// the second entity onto the mirror image of the first (neither the first nor the axis
    /// move); a new Normal moves the line, not the curve; a new offset distance moves only the
    /// offset copies, not their sources.
    fn held(&self, s: &Sketch, out: &mut Vec<Constraint>) {
        match self {
            SketchOp::AddConstraint { constraints, .. } => {
                for c in constraints {
                    match *c {
                        ConstraintOf::SymmetricCurves(a, _, l) => {
                            out.push(ConstraintOf::FixCurve(a));
                            out.push(ConstraintOf::FixCurve(l));
                        }
                        ConstraintOf::SymmetricPoints(p, _, l) => {
                            out.push(ConstraintOf::FixPoint(p));
                            out.push(ConstraintOf::FixCurve(l));
                        }
                        // A new Normal turns the line, not the curve.
                        ConstraintOf::Normal(_, c) => out.push(ConstraintOf::FixCurve(c)),
                        _ => {}
                    }
                }
            }
            // A copy takes the size of the original it is Equal to, not the other way round.
            SketchOp::Paste { equal_to, .. } => out.extend(
                equal_to
                    .iter()
                    .filter(|(_, c)| s.curves.contains_key(*c))
                    .map(|(_, c)| ConstraintOf::FixCurve(CurveRef::Curve(*c))),
            ),
            // Two lines crossing at their middles: the second moves to the first.
            SketchOp::AddConstraints(specs) => {
                for c in specs {
                    if let ConstraintOf::Midpoint(PointSpec::Midpoint(l), _) = *c {
                        out.push(ConstraintOf::FixCurve(CurveRef::Curve(l)));
                    }
                }
            }
            SketchOp::SetDimensionValue { id, .. } => {
                if let Some(crate::Dimension {
                    kind: crate::DimensionKind::Offset { source, .. },
                    ..
                }) = s.dimensions.get(*id)
                {
                    let source = CurveRef::Curve(*source);
                    out.push(ConstraintOf::FixCurve(source));
                    // The other pieces of the chain offset with it.
                    for c in s.constraints.values() {
                        if let ConstraintOf::EqualOffset(a, _, c, _) = *c
                            && a == source
                        {
                            out.push(ConstraintOf::FixCurve(c));
                        }
                    }
                }
                // A fillet's radius, a chamfer's distance or a slot's width changes the fillet,
                // chamfer or slot, not what it was made on: the corners (virtual sharps) and a
                // slot's spine stay.
                let entity_dim = match s.dimensions.get(*id).map(|d| d.kind) {
                    Some(
                        crate::DimensionKind::Radius { curve }
                        | crate::DimensionKind::Diameter { curve },
                    ) => {
                        let mut arcs = vec![curve];
                        for c in s.constraints.values() {
                            if let ConstraintOf::Equal(CurveRef::Curve(a), CurveRef::Curve(b)) = *c
                            {
                                if a == curve {
                                    arcs.push(b);
                                } else if b == curve {
                                    arcs.push(a);
                                }
                            }
                        }
                        for k in arcs {
                            if let Some(CurveKind::Arc { center, .. }) =
                                s.curves.get(k).map(|c| c.kind)
                                && s.curves_at(center).count() > 1
                            {
                                out.push(ConstraintOf::FixPoint(PointRef::Point(center)));
                            }
                        }
                        matches!(
                            s.curves.get(curve).map(|c| c.kind),
                            Some(CurveKind::Arc { .. })
                        )
                    }
                    Some(crate::DimensionKind::Aligned { a, b }) => {
                        s.virtual_sharp(a) || s.virtual_sharp(b)
                    }
                    _ => false,
                };
                if entity_dim {
                    for p in s.points.keys().filter(|p| s.virtual_sharp(*p)) {
                        out.push(ConstraintOf::FixPoint(PointRef::Point(p)));
                    }
                }
            }
            SketchOp::Batch(ops) => {
                for op in ops {
                    op.held(s, out);
                }
            }
            _ => {}
        }
    }

    /// Merges the points of solved point–point coincident constraints this edit added.
    fn merge_coincident(&self, s: &mut Sketch, conflicting: &[Source]) {
        match self {
            SketchOp::AddConstraint { constraints, .. } => {
                for c in constraints {
                    let ConstraintOf::Coincident(PointRef::Point(a), PointRef::Point(b)) = *c
                    else {
                        continue;
                    };
                    let Some(id) = s
                        .constraints
                        .iter()
                        .find(|(_, x)| **x == *c)
                        .map(|(k, _)| k)
                    else {
                        continue;
                    };
                    if conflicting.contains(&Source::Constraint(id))
                        || !s.points.contains_key(a)
                        || !s.points.contains_key(b)
                        || s.pos(a).distance(s.pos(b)) > 1e-6
                        || s.curves_at(a).any(|k| s.curve_points(k).contains(&b))
                        // A used part vertex stays its own point, coincident (as in Onshape).
                        || s.is_used_vertex(a)
                        || s.is_used_vertex(b)
                    {
                        continue;
                    }
                    s.constraints.remove(id);
                    s.merge_points(a, b);
                }
            }
            SketchOp::Batch(ops) => {
                for op in ops {
                    op.merge_coincident(s, conflicting);
                }
            }
            _ => {}
        }
    }

    /// Applies the edit without solving.
    pub(crate) fn apply_raw(&self, s: &mut Sketch) -> Result<(), String> {
        match self {
            SketchOp::AddSpline {
                points,
                periodic,
                start_tangent,
                end_tangent,
                construction,
            } => {
                let mut pts: Vec<Vec2> = Vec::with_capacity(points.len());
                for p in points {
                    if pts
                        .last()
                        .is_none_or(|q: &Vec2| q.distance(*p) > crate::MERGE_EPS)
                    {
                        pts.push(*p);
                    }
                }
                if *periodic
                    && pts.len() > 1
                    && pts[0].distance(pts[pts.len() - 1]) <= crate::MERGE_EPS
                {
                    pts.pop();
                }
                s.add_spline(&pts, *periodic, *start_tangent, *end_tangent, *construction)
                    .map(|_| ())
                    .ok_or_else(|| {
                        if *periodic {
                            "a closed spline needs three points".into()
                        } else {
                            "a spline needs two points".into()
                        }
                    })
            }
            SketchOp::SetSplineTangents { curve, start, end } => {
                let d = s.splines.get_mut(*curve).ok_or("not a spline")?;
                if d.periodic {
                    return Err("a closed spline has no end handles".into());
                }
                d.start_tangent = *start;
                d.end_tangent = *end;
                Ok(())
            }
            SketchOp::AddPolyline {
                points,
                closed,
                construction,
                ..
            } => {
                if points.len() < 2 {
                    return Err("a line needs two points".into());
                }
                let ids: Vec<PointId> = points.iter().map(|p| s.ensure_point(*p)).collect();
                let n = ids.len();
                let segments = if *closed { n } else { n - 1 };
                for i in 0..segments {
                    let (a, b) = (ids[i], ids[(i + 1) % n]);
                    if a == b {
                        continue;
                    }
                    s.curves.insert(Curve {
                        kind: CurveKind::Line { a, b },
                        construction: *construction,
                    });
                }
                // Points left unused by a degenerate polyline.
                for id in ids {
                    if !s.point_in_use(id) {
                        s.points.remove(id);
                    }
                }
                Ok(())
            }
            SketchOp::AddCircle {
                center,
                radius,
                construction,
            } => {
                if !radius.is_finite() || *radius <= 0.0 {
                    return Err("a circle needs a positive radius".into());
                }
                let center = s.ensure_point(*center);
                s.curves.insert(Curve {
                    kind: CurveKind::Circle {
                        center,
                        radius: *radius,
                    },
                    construction: *construction,
                });
                Ok(())
            }
            SketchOp::AddCenterRectangle {
                center,
                corners,
                construction,
            } => {
                SketchOp::AddPolyline {
                    points: corners.to_vec(),
                    closed: true,
                    construction: *construction,
                    label: "",
                }
                .apply_raw(s)?;
                let c = s.ensure_point(*center);
                let (a, b) = (
                    s.point_at(corners[0], crate::MERGE_EPS),
                    s.point_at(corners[2], crate::MERGE_EPS),
                );
                if let (Some(a), Some(b)) = (a, b) {
                    s.add_constraint(ConstraintOf::Center(
                        PointRef::Point(c),
                        PointRef::Point(a),
                        PointRef::Point(b),
                    ));
                }
                Ok(())
            }
            SketchOp::AddArc {
                center,
                start,
                end,
                construction,
            } => {
                let r = center.distance(*start);
                if r <= 0.0 || center.distance(*end) <= 0.0 || start.distance(*end) < 1e-9 {
                    return Err("degenerate arc".into());
                }
                let end = *center + (*end - *center).normalize() * r;
                let c = s.ensure_point(*center);
                let a = s.ensure_point(*start);
                let b = s.ensure_point(end);
                s.curves.insert(Curve {
                    kind: CurveKind::Arc {
                        center: c,
                        start: a,
                        end: b,
                    },
                    construction: *construction,
                });
                Ok(())
            }
            SketchOp::Delete {
                curves,
                points,
                dimensions,
                constraints,
            } => {
                for d in dimensions {
                    s.dimensions.remove(*d);
                }
                for c in constraints {
                    s.constraints.remove(*c);
                }
                for c in curves {
                    s.remove_curve(*c);
                }
                for p in points {
                    if s.points.contains_key(*p) {
                        s.remove_point(*p);
                    }
                }
                Ok(())
            }
            SketchOp::SetConstruction {
                curves,
                construction,
            } => {
                for c in curves {
                    if let Some(c) = s.curves.get_mut(*c) {
                        c.construction = *construction;
                    }
                }
                Ok(())
            }
            SketchOp::MovePoints { moves } => {
                move_points(s, moves);
                Ok(())
            }
            SketchOp::SetGeometry { points, radii } => {
                move_points(s, points);
                set_radii(s, radii);
                Ok(())
            }
            SketchOp::AddConstraint { constraints, .. } => {
                let mut added = false;
                for c in constraints {
                    added |= s.add_constraint(*c);
                }
                if added {
                    Ok(())
                } else {
                    Err("the constraint is already there".into())
                }
            }
            SketchOp::SetDimension {
                dimension,
                moves,
                radii,
            } => {
                check_value(dimension, dimension.value)?;
                if let crate::DimensionKind::ArcLength { curve }
                | crate::DimensionKind::ArcAngle { curve } = dimension.kind
                    && !matches!(
                        s.curves.get(curve).map(|c| c.kind),
                        Some(CurveKind::Arc { .. })
                    )
                {
                    return Err("an arc's length or angle needs an arc".into());
                }
                move_points(s, moves);
                set_radii(s, radii);
                let existing = s
                    .dimensions
                    .iter()
                    .find(|(_, d)| d.kind.same(&dimension.kind))
                    .map(|(k, _)| k);
                // (A new one measures the side the geometry is on: positive.)
                let before = existing.map_or(1.0, |k| s.dimensions[k].value);
                match existing {
                    Some(k) => s.dimensions[k] = *dimension,
                    None => {
                        s.dimensions.insert(*dimension);
                    }
                }
                // A negative distance (or one positive again) puts its point on the other side.
                if dimension.kind.signed() && (before < 0.0) != (dimension.value < 0.0) {
                    flip_side(s, dimension.kind);
                }
                Ok(())
            }
            SketchOp::SetDimensionValue { id, value } => {
                let d = s.dimensions.get_mut(*id).ok_or("the dimension is gone")?;
                if d.driven {
                    return Err("a driven dimension cannot be edited".into());
                }
                check_value(d, *value)?;
                if let crate::DimensionKind::Sides { circle, .. } = d.kind {
                    // A polygon's side count rebuilds it (S7.4).
                    crate::entity::set_polygon_sides(s, circle, value.round() as u32)?;
                    s.drop_constant_formula(*id);
                    return Ok(());
                }
                let (kind, before) = (d.kind, d.value);
                d.value = *value;
                // A formula naming no variable (#205: "100/2") is only what was typed for the
                // old value: a new value drops it. One naming a variable stays, to be
                // re-evaluated.
                s.drop_constant_formula(*id);
                // A distance turning negative (or back) puts its point on the other side.
                if kind.signed() && (before < 0.0) != (*value < 0.0) {
                    flip_side(s, kind);
                }
                Ok(())
            }
            SketchOp::SetDimensionExpr { id, expr } => {
                s.expressions.retain(|(d, _)| d != id);
                if let Some(e) = expr {
                    s.dimensions.get(*id).ok_or("the dimension is gone")?;
                    s.expressions.push((*id, e.clone()));
                }
                Ok(())
            }
            SketchOp::SetDimensionDriven { id, driven } => {
                let d = *s.dimensions.get(*id).ok_or("the dimension is gone")?;
                // (On the side it was: a negative distance stays negative, an angle measured
                // outside stays outside.)
                let measured = crate::dimension::measured_value(s, &d);
                let d = &mut s.dimensions[*id];
                if !*driven && let Some(v) = measured {
                    d.value = v;
                }
                d.driven = *driven;
                // (A driven dimension measures, and one driving again starts from what it
                // measured: neither is the value a formula of constants was typed for.)
                s.drop_constant_formula(*id);
                Ok(())
            }
            SketchOp::SetAngleOutside { id, outside } => {
                // (Its expression would set it back to the variable's value. A formula of
                // constants only goes with the value it was typed for.)
                if s.variable_expression(*id).is_some() {
                    return Err("an angle set by an expression keeps its value".into());
                }
                let d = *s.dimensions.get(*id).ok_or("the dimension is gone")?;
                if !matches!(d.kind, crate::DimensionKind::Angle { .. }) {
                    return Err("only an angle is measured outside".into());
                }
                if outside_angle(d.value) == *outside {
                    return Ok(());
                }
                // The same rays measured round the other way, 360° less: 90° one way is 270°
                // the other (turning the other way when it was drawn its own way).
                let sweep = crate::dimension::angle_sweep(s, &d).ok_or("the lines are gone")?;
                let d = &mut s.dimensions[*id];
                if let crate::DimensionKind::Angle { ccw, .. } = &mut d.kind
                    && sweep >= 0.0
                {
                    *ccw = ccw.map(|c| !c);
                }
                d.value = 360.0 - sweep.abs();
                s.drop_constant_formula(*id);
                Ok(())
            }
            SketchOp::MoveDimensionLabel { id, offset, along } => {
                let d = s.dimensions.get_mut(*id).ok_or("the dimension is gone")?;
                d.offset = *offset;
                d.along = *along;
                Ok(())
            }
            SketchOp::AddConstraints(specs) => {
                for spec in specs {
                    // A midpoint a spec refers to gets a point held there.
                    let mut mids = Vec::new();
                    spec.map(
                        |p| {
                            if let PointSpec::Midpoint(c) = p {
                                mids.push(c);
                            }
                            Some(p)
                        },
                        Some,
                    );
                    for c in mids {
                        s.hold_midpoint(c);
                    }
                    if let Some(c) = spec.resolve(s) {
                        s.add_constraint(c);
                    }
                }
                Ok(())
            }
            SketchOp::Mirror { axis, curves } => crate::edit::mirror(s, *axis, curves).map(|_| ()),
            SketchOp::AddPattern {
                kind,
                curves,
                points,
                expressions,
            } => crate::pattern::add(s, *kind, curves, points).map(|id| {
                let kept = expressions.iter().filter(|(f, _)| kind.value(*f).is_some());
                s.patterns[id].expressions = kept.cloned().collect();
            }),
            SketchOp::EditPattern { id, kind } => crate::pattern::edit(s, *id, *kind),
            SketchOp::SetPatternExpr { id, field, expr } => {
                crate::pattern::set_expression(s, *id, *field, expr.as_deref())
            }
            SketchOp::DeletePattern { id } => crate::pattern::delete(s, *id),
            SketchOp::Offset {
                chain,
                distance,
                left,
                label,
                symmetric,
                construction,
            } => {
                let options = crate::edit::OffsetOptions {
                    symmetric: *symmetric,
                    construction: *construction,
                };
                crate::edit::offset(s, chain, *distance, *left, *label, options).map(|_| ())
            }
            SketchOp::Scale { center, factor } => crate::edit::scale(s, *center, *factor),
            SketchOp::AddPoint { pos } => {
                if s.point_at(*pos, crate::MERGE_EPS).is_some() {
                    return Err("a point is there already".into());
                }
                s.add_point(*pos);
                Ok(())
            }
            SketchOp::SplitPoint { point } => {
                if s.split_point(*point) {
                    Ok(())
                } else {
                    Err("the point is not coincident with anything".into())
                }
            }
            SketchOp::Detach { curve, point } => s
                .detach(*curve, *point)
                .map(|_| ())
                .ok_or_else(|| "the curve has no point there".into()),
            SketchOp::AddEllipseArc {
                center,
                major,
                minor,
                start,
                end,
                construction,
            } => {
                if center.distance(*major) <= 1e-9 || !minor.is_finite() || *minor <= 1e-9 {
                    return Err("an elliptical arc needs two radii".into());
                }
                if start.distance(*end) <= crate::MERGE_EPS {
                    return Err("an elliptical arc needs two ends".into());
                }
                let c = s.ensure_point(*center);
                let m = s.add_point(*major);
                let a = s.ensure_point(*start);
                let b = s.ensure_point(*end);
                s.curves.insert(Curve {
                    kind: CurveKind::EllipseArc {
                        center: c,
                        major: m,
                        minor: *minor,
                        start: a,
                        end: b,
                    },
                    construction: *construction,
                });
                Ok(())
            }
            SketchOp::AddEllipse {
                center,
                major,
                minor,
                construction,
                axes,
            } => {
                if center.distance(*major) <= 1e-9 || !minor.is_finite() || *minor <= 1e-9 {
                    return Err("an ellipse needs two radii".into());
                }
                let c = s.ensure_point(*center);
                // A hidden handle on its own, but with axes the end of a drawn line: then it
                // joins a point already there, as the center does (not another ellipse's
                // hidden handle, which is not shown to snap to).
                let m = match s.point_at(*major, crate::MERGE_EPS) {
                    Some(p) if *axes && !s.hidden_point(p) => p,
                    _ => s.add_point(*major),
                };
                let e = s.curves.insert(Curve {
                    kind: CurveKind::Ellipse {
                        center: c,
                        major: m,
                        minor: *minor,
                    },
                    construction: *construction,
                });
                if *axes {
                    crate::entity::ellipse_axes(s, e)?;
                }
                Ok(())
            }
            SketchOp::AddBezier {
                points,
                construction,
            } => {
                if !(3..=crate::geom::BEZIER_MAX_POLES).contains(&points.len()) {
                    return Err(format!(
                        "a Bézier curve has 3 to {} control points",
                        crate::geom::BEZIER_MAX_POLES
                    ));
                }
                s.add_bezier(points, *construction)
                    .map(|_| ())
                    .ok_or_else(|| "a Bézier curve needs two different ends".into())
            }
            SketchOp::AddPolygon {
                center,
                radius,
                angle,
                sides,
                inscribed,
                construction,
            } => crate::entity::add_polygon(
                s,
                *center,
                *radius,
                *angle,
                *sides,
                *inscribed,
                *construction,
            )
            .map(|_| ()),
            SketchOp::Slot {
                source,
                width,
                equal_to,
                construction,
            } => crate::entity::slot(s, *source, *width, *equal_to, *construction).map(|_| ()),
            SketchOp::Fillet {
                corner,
                radius,
                equal_to,
            } => crate::entity::fillet(s, *corner, *radius, *equal_to).map(|_| ()),
            SketchOp::FilletCurvature { corner, d1, d2 } => {
                crate::entity::fillet_curvature(s, *corner, *d1, *d2).map(|_| ())
            }
            SketchOp::Chamfer {
                corner,
                d1,
                d2,
                equal_to,
            } => crate::entity::chamfer(s, *corner, *d1, *d2, *equal_to).map(|_| ()),
            SketchOp::FilletLines {
                lines: [l1, l2],
                radius,
                equal_to,
            } => {
                let corner = crate::modify::meet_lines(s, *l1, *l2)?;
                crate::entity::fillet(s, corner, *radius, *equal_to).map(|_| ())
            }
            SketchOp::ChamferLines {
                lines: [l1, l2],
                d1,
                d2,
                equal_to,
            } => {
                let corner = crate::modify::meet_lines(s, *l1, *l2)?;
                // The chamfer takes its distances in its own order of the corner's lines (a
                // linked one pairs them with the first chamfer's edges itself).
                let linked = crate::entity::chamfer_link(s, *equal_to).is_some();
                let swapped = !linked
                    && crate::entity::corner_lines(s, corner)
                        .is_some_and(|[(first, _), _]| first == *l2);
                let (d1, d2) = if swapped { (*d2, *d1) } else { (*d1, *d2) };
                crate::entity::chamfer(s, corner, d1, d2, *equal_to).map(|_| ())
            }
            SketchOp::Trim { picks, points } => crate::modify::trim_all(s, picks, points),
            SketchOp::AddText {
                origin,
                dir,
                height,
                style,
            } => {
                if !height.is_finite() || *height <= 1e-6 || dir.length() < 1e-9 {
                    return Err("a text box needs a height".into());
                }
                if style.text.chars().count() > crate::text::MAX_CHARS {
                    return Err("text is limited to 250 characters".into());
                }
                let dir = dir.normalize();
                let c = crate::text::box_corners(style, *origin, dir, *height);
                let p = c.map(|q| s.ensure_point(q));
                let line = |s: &mut Sketch, a: PointId, b: PointId| {
                    s.curves.insert(Curve {
                        kind: CurveKind::Line { a, b },
                        construction: true,
                    })
                };
                let lines = [
                    line(s, p[0], p[1]),
                    line(s, p[1], p[2]),
                    line(s, p[2], p[3]),
                    line(s, p[3], p[0]),
                ];
                let id = s.texts.insert(crate::text::SketchText {
                    style: style.clone(),
                    corners: p,
                    lines,
                });
                let cr = |k: usize| CurveRef::Curve(lines[k]);
                // The lower edge is Horizontal (S16.2: deleting it lets the text rotate).
                if dir.y.abs() < 1e-9 {
                    s.add_constraint(ConstraintOf::Horizontal(crate::Orient::Line(cr(0))));
                }
                s.add_quiet_constraint(ConstraintOf::Perpendicular(cr(0), cr(3)));
                s.add_quiet_constraint(ConstraintOf::Parallel(cr(0), cr(2)));
                s.add_quiet_constraint(ConstraintOf::Parallel(cr(3), cr(1)));
                s.add_quiet_constraint(ConstraintOf::TextAspect(id));
                for q in p {
                    s.quiet.points.insert(q);
                }
                Ok(())
            }
            SketchOp::EditText { id, style } => {
                if style.text.chars().count() > crate::text::MAX_CHARS {
                    return Err("text is limited to 250 characters".into());
                }
                let t = s.texts.get_mut(*id).ok_or("no such text")?;
                t.style = style.clone();
                let [a, b, c, d] = t.corners;
                let (pa, pb, pd) = (s.pos(a), s.pos(b), s.pos(d));
                let height = pa.distance(pd);
                let dir = (pb - pa).normalize();
                let corners = crate::text::box_corners(style, pa, dir, height);
                move_points(s, &[(b, corners[1]), (c, corners[2]), (d, corners[3])]);
                Ok(())
            }
            SketchOp::NormalToPlane { line, trace, link } => {
                if !matches!(
                    s.curves.get(*line).map(|c| c.kind),
                    Some(CurveKind::Line { .. })
                ) {
                    return Err("Normal to a plane takes a line".into());
                }
                let t = match s
                    .add_projected(crate::projection::Projected::Line(trace.0, trace.1), *link)
                {
                    Some(t) => t,
                    // Used already: that line.
                    None => s
                        .constraints
                        .values()
                        .find_map(|c| match *c {
                            ConstraintOf::Use(CurveRef::Curve(k), l) if l == *link => Some(k),
                            _ => None,
                        })
                        .ok_or("the plane can't be used")?,
                };
                if let Some(c) = s.curves.get_mut(t) {
                    c.construction = true;
                }
                let c = ConstraintOf::Normal(CurveRef::Curve(*line), CurveRef::Curve(t));
                if !s.add_constraint(c) {
                    return Err("the line is normal to that plane already".into());
                }
                Ok(())
            }
            SketchOp::Use { items } => {
                let mut added = 0;
                for (shape, link) in items {
                    // A hidden reference to it already: shown, as regular geometry.
                    if s.show_reference(*link) {
                        if let Some(c) = s.linked_curve(*link)
                            && let Some(c) = s.curves.get_mut(c)
                        {
                            c.construction = false;
                        }
                        added += 1;
                        continue;
                    }
                    // A part vertex is a point; anything else a curve.
                    let new = match shape {
                        crate::projection::Projected::Point(p) => {
                            s.add_projected_point(*p, *link).is_some()
                        }
                        _ => s.add_projected(shape.clone(), *link).is_some(),
                    };
                    added += new as usize;
                }
                if added == 0 {
                    return Err("nothing new to use".into());
                }
                Ok(())
            }
            SketchOp::UseConstruction { items } => {
                for (shape, link) in items {
                    // A hidden reference to it already: shown.
                    s.show_reference(*link);
                    use_construction(s, shape, *link);
                }
                Ok(())
            }
            SketchOp::UseReference { items, shown } => {
                for (shape, link) in items {
                    match use_construction(s, shape, *link) {
                        Some(crate::SketchEntity::Curve(c)) => {
                            s.references.curves.insert(c);
                            for p in s.curve_points(c) {
                                s.references.points.insert(p);
                            }
                        }
                        Some(crate::SketchEntity::Point(p)) => {
                            s.references.points.insert(p);
                        }
                        _ => {}
                    }
                }
                for at in shown {
                    if let Some(p) = s.point_at(*at, crate::MERGE_EPS) {
                        s.references.points.remove(&p);
                    }
                }
                Ok(())
            }
            SketchOp::Extend { curve, end, to, by } => {
                crate::modify::extend(s, *curve, *end, *to, *by)
            }
            SketchOp::Split { curve, at } => crate::modify::split(s, *curve, at).map(|_| ()),
            SketchOp::Paste {
                sketch,
                offset,
                equal_to,
            } => {
                if sketch.curves.is_empty() && sketch.points.is_empty() {
                    return Err("nothing to paste".into());
                }
                crate::edit::paste(s, sketch, *offset, equal_to);
                Ok(())
            }
            SketchOp::OffsetLoop {
                items,
                distance,
                left,
                label,
            } => crate::face_offset::offset_loop(s, items, *distance, *left, *label).map(|_| ()),
            SketchOp::Batch(ops) => {
                for op in ops {
                    op.apply_raw(s)?;
                }
                Ok(())
            }
        }
    }
}

/// Uses `shape` as construction (a point alone for a point), unless `link` is used already:
/// the new curve or point.
fn use_construction(
    s: &mut Sketch,
    shape: &crate::projection::Projected,
    link: crate::Link,
) -> Option<crate::SketchEntity> {
    if let crate::projection::Projected::Point(p) = shape {
        return s
            .add_projected_point(*p, link)
            .map(crate::SketchEntity::Point);
    }
    let c = s.add_projected(shape.clone(), link)?;
    if let Some(curve) = s.curves.get_mut(c) {
        curve.construction = true;
    }
    Some(crate::SketchEntity::Curve(c))
}

impl SketchOp {
    /// Whether the edit deletes anything a reference could have been kept for
    /// ([`Sketch::prune_references`]).
    fn removes(&self) -> bool {
        match self {
            SketchOp::Delete { .. }
            | SketchOp::SplitPoint { .. }
            | SketchOp::Detach { .. }
            | SketchOp::Trim { .. }
            | SketchOp::FilletLines { .. }
            | SketchOp::ChamferLines { .. }
            | SketchOp::DeletePattern { .. } => true,
            SketchOp::Batch(ops) => ops.iter().any(SketchOp::removes),
            _ => false,
        }
    }
}

/// Whether nothing but curve `c` holds its point `p`: no other curve, no constraint, and no
/// dimension but the length between its own ends.
fn loose(s: &Sketch, c: CurveId, p: PointId) -> bool {
    let own = |k: &crate::DimensionKind| {
        matches!((*k, s.curve_ends(c)), (crate::DimensionKind::Aligned { a, b }, Some((x, y)))
            if (a, b) == (x, y) || (a, b) == (y, x))
    };
    s.curves_at(p).all(|o| o == c)
        && !s.constraints.values().any(|x| x.uses_point(p))
        && !s
            .dimensions
            .values()
            .any(|d| d.kind.uses_point(p) && !own(&d.kind))
}

/// Whether anything fixes how curve `c` lies: a constraint on it other than of its size.
fn held(s: &Sketch, c: CurveId) -> bool {
    s.constraints
        .values()
        .any(|x| x.uses_curve(c) && !matches!(x, ConstraintOf::Equal(..)))
        || s.dimensions.values().any(|d| {
            d.kind.uses_curve(c)
                && !matches!(
                    d.kind,
                    crate::DimensionKind::Diameter { .. } | crate::DimensionKind::Radius { .. }
                )
        })
}

/// Puts a loose line or circle where the new constraint `c` holds, at the size it has: turned
/// about its middle (or the end that is held), or moved the short way. The solver's own first step
/// is along the constraint's slope, which for two lines far from square is a long one: it made
/// both more than twice as long.
fn pre_place(s: &mut Sketch, c: &Constraint) {
    let curve = |c: CurveRef| match c {
        CurveRef::Curve(k) => s.curves.get(k).map(|x| (k, x.kind)),
        _ => None,
    };
    let along = |c: CurveRef| match c {
        CurveRef::XAxis => Some(Vec2::new(1.0, 0.0)),
        CurveRef::YAxis => Some(Vec2::new(0.0, 1.0)),
        CurveRef::Curve(k) => {
            let (a, b) = s.curve_ends(k)?;
            matches!(s.curves[k].kind, CurveKind::Line { .. })
                .then(|| (s.pos(b) - s.pos(a)).normalize())
        }
    };
    let moves = match *c {
        ConstraintOf::Perpendicular(a, b) | ConstraintOf::Parallel(a, b) => {
            let square = matches!(c, ConstraintOf::Perpendicular(..));
            // The line picked second turns to the first, or the first to it.
            [(b, a), (a, b)].into_iter().find_map(|(line, to)| {
                let (k, CurveKind::Line { a, b }) = curve(line)? else {
                    return None;
                };
                let dir = along(to).filter(|d| d.length() > 0.0)?;
                let dir = if square { dir.perp() } else { dir };
                if held(s, k) {
                    return None;
                }
                let (pa, pb) = (s.pos(a), s.pos(b));
                let dir = if dir.dot(pb - pa) < 0.0 { -dir } else { dir };
                let long = pa.distance(pb);
                match (loose(s, k, a), loose(s, k, b)) {
                    (true, true) => {
                        let mid = pa.midpoint(pb);
                        Some(vec![
                            (a, mid - dir * (long / 2.0)),
                            (b, mid + dir * (long / 2.0)),
                        ])
                    }
                    (false, true) => Some(vec![(b, pa + dir * long)]),
                    (true, false) => Some(vec![(a, pb - dir * long)]),
                    (false, false) => None,
                }
            })
        }
        ConstraintOf::Tangent(a, b) => {
            // The circle picked second moves to the first shape, or the first to it.
            let circle = [(b, a), (a, b)].into_iter().find_map(|(round, to)| {
                let (k, CurveKind::Circle { center, radius }) = curve(round)? else {
                    return None;
                };
                if held(s, k) || !loose(s, k, center) {
                    return None;
                }
                let at = s.pos(center);
                // From what it is to touch: the way to its centre, how far that is and is to be.
                let (from, far) = match curve(to)? {
                    (
                        _,
                        CurveKind::Circle {
                            center: o,
                            radius: r,
                        },
                    ) => {
                        let o = s.pos(o);
                        let (outside, inside) = (r + radius, (r - radius).abs());
                        let d = at.distance(o);
                        let near = (d - outside).abs() <= (d - inside).abs();
                        (o, if near { outside } else { inside })
                    }
                    (l, CurveKind::Line { .. }) => {
                        let (p, _) = s.curve_ends(l)?;
                        let dir = along(to)?;
                        (s.pos(p) + dir * dir.dot(at - s.pos(p)), radius)
                    }
                    _ => return None,
                };
                let way = at - from;
                (way.length() > crate::MERGE_EPS)
                    .then(|| vec![(center, from + way.normalize() * far)])
            });
            // A circle that is held stays: a loose line moves up to it, as it lies. (Left to
            // the solve, the circle grew to meet it, and with it those of its size.)
            circle.or_else(|| {
                [(b, a), (a, b)].into_iter().find_map(|(line, round)| {
                    let (k, CurveKind::Line { a, b }) = curve(line)? else {
                        return None;
                    };
                    let (center, radius) = match curve(round)?.1 {
                        CurveKind::Circle { center, radius } => (center, radius),
                        CurveKind::Arc { center, start, .. } => {
                            (center, s.pos(center).distance(s.pos(start)))
                        }
                        _ => return None,
                    };
                    if held(s, k) || !loose(s, k, a) || !loose(s, k, b) {
                        return None;
                    }
                    let dir = along(line)?;
                    let (pa, pb, at) = (s.pos(a), s.pos(b), s.pos(center));
                    let way = pa + dir * dir.dot(at - pa) - at;
                    (way.length() > crate::MERGE_EPS).then(|| {
                        let by = way.normalize() * (radius - way.length());
                        vec![(a, pa + by), (b, pb + by)]
                    })
                })
            })
        }
        _ => None,
    };
    if let Some(m) = moves {
        move_points(s, &m);
    }
}

/// The most steps [`SketchOp::solve_in_steps`] splits a dimension change into.
const MAX_DIMENSION_STEPS: usize = 8;

/// An angle changed by more than this (degrees) is solved in steps, whether or not one solve
/// gets there: going round as a hinge does, not jumping across (#96).
const FAR_TURN: f64 = 90.0;

/// Whether the solve left any of the `changed` dimensions unsolved.
fn misses(report: &solve::SolveReport, changed: &[(DimensionId, f64, f64)]) -> bool {
    changed
        .iter()
        .any(|(id, ..)| report.conflicting.contains(&Source::Dimension(*id)))
}

/// Solves with the `held` fixes added, if that can be satisfied without conflicts; otherwise
/// leaves the sketch for the normal solve.
fn solve_holding(s: &mut Sketch, held: &[Constraint]) {
    let mut trial = s.clone();
    for c in held {
        if !c.is_trivial() {
            trial.constraints.insert(*c);
        }
    }
    if solve::solve(&mut trial).conflicting.is_empty() {
        take_places(s, &trial);
    }
}

/// Solves moving only the first of `order`'s points if that is enough, else the first two,
/// else what must with the drawing's beginning in its place ([`solve_from_beginning`]), else
/// everything with `order`'s weights (the rest heavier), else leaves it to the normal solve.
///
/// One that lays a corner of the drawing flat, or turns it inside out, gives way to everything
/// moving evenly, if that keeps them all; so does the weighted one if it all but does: a triangle's side made as short as its corner is far from
/// the base's end would put the corner on the base.
fn solve_moving_first(s: &mut Sketch, order: &[(PointId, f64)]) {
    let corners = corners(s);
    let mut flat: Option<Sketch> = None;
    for n in 1..=order.len().min(2) {
        let free: Vec<PointId> = order[..n].iter().map(|(p, _)| *p).collect();
        let held: Vec<Constraint> = s
            .points
            .keys()
            .filter(|p| !free.contains(p))
            .map(|p| ConstraintOf::FixPoint(PointRef::Point(p)))
            .collect();
        let mut trial = s.clone();
        for c in &held {
            trial.constraints.insert(*c);
        }
        if solve::solve(&mut trial).conflicting.is_empty() {
            if keeps_corners(&trial, &corners) {
                take_places(s, &trial);
                return;
            }
            flat.get_or_insert(trial);
        }
    }
    if flat.is_none()
        && let [(a, _), (b, _)] = *order
        && let Some(there) = solve_from_beginning(s, a, b, &corners)
    {
        take_places(s, &there);
        return;
    }
    let reached = flat.is_some();
    let first = flat.unwrap_or_else(|| {
        let mut all = s.clone();
        solve::solve_weighted(&mut all, order, 25.0);
        all
    });
    let mut even = s.clone();
    if solve::solve(&mut even).conflicting.is_empty()
        && keeps_corners(&even, &corners)
        && (!keeps_corners(&first, &corners) || (!reached && squeezes(&first, &even, &corners)))
    {
        take_places(s, &even);
    } else {
        take_places(s, &first);
    }
}

/// Solves the new distance of `a` and `b` with the point its drawing was begun from left where it
/// was put, and of the two the one drawn before the other, as far as both can: a rectangle grows
/// from its first corner, or about its middle if it was drawn from there. (With nothing held each
/// side takes a share: a width of 800 put right to 80 left the rectangle 380 off.)
fn solve_from_beginning(s: &Sketch, a: PointId, b: PointId, corners: &[Corner]) -> Option<Sketch> {
    let linked = linked(s, a);
    let begun = s.points.keys().find(|p| linked.contains(p))?;
    let (older, newer) = match s.points.keys().find(|p| *p == a || *p == b)? {
        p if p == a => (a, b),
        _ => (b, a),
    };
    [
        vec![begun, older],
        vec![begun, newer],
        vec![begun],
        vec![older],
        vec![newer],
    ]
    .into_iter()
    .find_map(|held| {
        let mut trial = s.clone();
        for p in held {
            trial
                .constraints
                .insert(ConstraintOf::FixPoint(PointRef::Point(p)));
        }
        let done = solve::solve(&mut trial).conflicting.is_empty();
        (done && keeps_corners(&trial, corners)).then_some(trial)
    })
}

/// The points that hang together with `from`, by curves, constraints or dimensions.
fn linked(s: &Sketch, from: PointId) -> HashSet<PointId> {
    let mut sets: Vec<Vec<PointId>> = Vec::new();
    let of = |c: CurveRef| match c {
        CurveRef::Curve(k) => s.curves.get(k).map(|c| s.kind_points(k, &c.kind)),
        _ => None,
    };
    let points = |p: PointRef| match p {
        PointRef::Point(p) => Some(p),
        _ => None,
    };
    sets.extend(s.curves.iter().map(|(k, c)| s.kind_points(k, &c.kind)));
    for c in s.constraints.values() {
        let mut set: Vec<PointId> = c.points().into_iter().filter_map(points).collect();
        set.extend(c.curves().into_iter().filter_map(of).flatten());
        sets.push(set);
    }
    for d in s.dimensions.values().filter(|d| !d.driven) {
        let mut set = d.kind.points();
        set.extend(
            s.curves
                .iter()
                .filter(|(k, _)| d.kind.uses_curve(*k))
                .flat_map(|(k, c)| s.kind_points(k, &c.kind)),
        );
        sets.push(set);
    }
    let mut out = HashSet::from([from]);
    loop {
        let before = out.len();
        for set in &sets {
            if set.iter().any(|p| out.contains(p)) {
                out.extend(set);
            }
        }
        if out.len() == before {
            return out;
        }
    }
}

/// Whether `first` closes a corner to less than half of what `even` leaves of it.
fn squeezes(first: &Sketch, even: &Sketch, corners: &[Corner]) -> bool {
    corners.iter().any(|c| {
        let open = |s| corner_sine(s, c).map_or(0.0, f64::abs);
        open(first) < open(even) / 2.0
    })
}

/// The angle (degrees) below which two lines read as one: over a hundred pixels they part by less
/// than two, about as wide as a line is drawn.
const FLAT: f64 = 1.0;

/// Two lines `a` and `b` from one point, and the way it turns from the one to the other there.
struct Corner {
    a: CurveId,
    b: CurveId,
    at: PointId,
    turn: f64,
}

/// The corners of `s`. One that is flat already is none.
fn corners(s: &Sketch) -> Vec<Corner> {
    let mut at: HashMap<PointId, Vec<CurveId>> = HashMap::new();
    for (k, c) in &s.curves {
        if let CurveKind::Line { a, b } = c.kind {
            at.entry(a).or_default().push(k);
            at.entry(b).or_default().push(k);
        }
    }
    let mut out = Vec::new();
    for (p, lines) in at {
        for (i, &x) in lines.iter().enumerate() {
            for &y in &lines[i + 1..] {
                let mut c = Corner {
                    a: x,
                    b: y,
                    at: p,
                    turn: 0.0,
                };
                if let Some(turn) = corner_turn(s, &c) {
                    c.turn = turn;
                    out.push(c);
                }
            }
        }
    }
    out
}

/// The sine of the angle at `c`, by the way it turns.
fn corner_sine(s: &Sketch, c: &Corner) -> Option<f64> {
    Some(
        s.direction_from(c.a, c.at)?
            .cross(s.direction_from(c.b, c.at)?),
    )
}

/// Which way `c` turns (±1), or `None` if it is [`FLAT`].
fn corner_turn(s: &Sketch, c: &Corner) -> Option<f64> {
    corner_sine(s, c)
        .filter(|x| x.abs() > FLAT.to_radians().sin())
        .map(f64::signum)
}

fn keeps_corners(s: &Sketch, corners: &[Corner]) -> bool {
    corners.iter().all(|c| corner_turn(s, c) == Some(c.turn))
}

/// Puts the points and curves of `s` where they are in `from`, a copy of it solved.
fn take_places(s: &mut Sketch, from: &Sketch) {
    for (k, p) in &from.points {
        if let Some(q) = s.points.get_mut(k) {
            q.pos = p.pos;
        }
    }
    for (k, c) in &from.curves {
        if let Some(d) = s.curves.get_mut(k) {
            d.kind = c.kind;
        }
    }
}

/// Whether `v` is a value dimension `d` can take: an angle any (a hinge's turn, #96), a
/// distance between points or from a point to a line anything but 0 (negative: the other
/// side), an arc's angle above 0 and below 360° (#799), any other dimension positive.
pub fn check_value(d: &Dimension, v: f64) -> Result<(), String> {
    if !v.is_finite() {
        return Err("a dimension must be a number".into());
    }
    if d.kind.signed() {
        if v == 0.0 {
            return Err("a distance cannot be 0".into());
        }
    } else if v <= 0.0 && !matches!(d.kind, crate::DimensionKind::Angle { .. }) {
        return Err("a dimension must be positive".into());
    }
    if matches!(d.kind, crate::DimensionKind::ArcAngle { .. }) && v >= 360.0 {
        return Err("an arc's angle must be less than 360°".into());
    }
    if matches!(d.kind, crate::DimensionKind::Sides { .. }) {
        let n = v.round();
        if (v - n).abs() > 1e-6
            || n < crate::entity::MIN_SIDES as f64
            || n > crate::entity::MAX_SIDES as f64
        {
            return Err("a polygon has 3 to 50 sides".into());
        }
    }
    Ok(())
}

/// The value a fraction `t` of the way from `old` to `new`, stepped as the solver holds the
/// geometry ([`crate::DimensionKind::solved_value`]): from a distance's size to the other
/// side's without passing through 0; an angle turning on round.
fn step_value(kind: crate::DimensionKind, old: f64, new: f64, t: f64) -> f64 {
    let (a, b) = (kind.solved_value(old), kind.solved_value(new));
    let x = a + (b - a) * t;
    if kind.signed() && new < 0.0 { -x } else { x }
}

/// Swings each angle in `changed` (its value before and now) round as a hinge before the solve
/// (#96): from where the geometry has it to its value now ([`swing`]), keeping its line's
/// length (the solve alone stretches a line it swings far).
fn swing_angles(s: &mut Sketch, changed: &[(DimensionId, f64, f64)]) {
    for (id, before, now) in changed {
        let Some(d) = s.dimensions.get(*id).copied() else {
            continue;
        };
        if !matches!(d.kind, crate::DimensionKind::Angle { .. }) {
            continue;
        }
        // Where the geometry has it: the turn nearest its value before.
        let before = Dimension {
            value: *before,
            ..d
        };
        if let Some(at) = crate::dimension::measured_value(s, &before) {
            swing(s, d.kind, now - at, true);
        }
    }
}

/// Turns angle dimension `kind`'s second line `by` degrees its way round about where the lines
/// meet, or (`first_too`) its first line back as far when the second is a plane axis. Only a
/// free arm turns: a line with nothing else on its ends but at the corner (a mirror axis the
/// arcs end on is left to the solve, which swings them along, #93). Whether it turned.
fn swing(s: &mut Sketch, kind: crate::DimensionKind, by: f64, first_too: bool) -> bool {
    let crate::DimensionKind::Angle {
        a,
        b,
        flip_a,
        flip_b,
        ..
    } = kind
    else {
        return false;
    };
    let ccw = crate::dimension::angle_ccw(s, kind);
    let rays = crate::dimension::angle_rays(s, a, b, flip_a, flip_b);
    let (Some(ccw), Some((x, _, _))) = (ccw, rays) else {
        return false;
    };
    let (line, by) = match (b, a) {
        (CurveRef::Curve(l), _) => (l, by),
        (_, CurveRef::Curve(l)) if first_too => (l, -by),
        _ => return false,
    };
    let Some((p, q)) = s.curve_ends(line) else {
        return false;
    };
    let free = |k: PointId| s.pos(k).distance(x) < 1e-6 || s.curves_at(k).all(|c| c == line);
    if !(free(p) && free(q)) {
        return false;
    }
    let (sin, cos) = (if ccw { by } else { -by }).to_radians().sin_cos();
    let turn = |v: Vec2| x + (v - x) * cos + (v - x).perp() * sin;
    let moves = [(p, turn(s.pos(p))), (q, turn(s.pos(q)))];
    move_points(s, &moves);
    true
}

/// The angle dimensions on `line` (#96: hinges), with whether it is their first line and how far
/// they turn now, for [`keep_hinges`] once the line is turned round.
fn hinges_on(s: &Sketch, line: CurveId) -> Vec<(DimensionId, bool, f64)> {
    s.dimensions
        .iter()
        .filter_map(|(k, d)| {
            let crate::DimensionKind::Angle { a, b, .. } = d.kind else {
                return None;
            };
            let first = a == CurveRef::Curve(line);
            (first || b == CurveRef::Curve(line))
                .then(|| Some((k, first, crate::dimension::angle_turn(s, d.kind)?)))
                .flatten()
        })
        .collect()
}

/// Keeps each of `hinges` ([`hinges_on`]) as it turned once their line is turned round (a
/// negative length): on its first line, the second swings round with it; otherwise (or where it
/// can't swing) the turned line's ray is taken the line's other way, so the angle still holds and
/// the solve doesn't turn the line back.
fn keep_hinges(s: &mut Sketch, hinges: &[(DimensionId, bool, f64)]) {
    for &(k, first, was) in hinges {
        let Some(d) = s.dimensions.get(k).copied() else {
            continue;
        };
        let Some(now) = crate::dimension::angle_turn(s, d.kind) else {
            continue;
        };
        let by = was - now;
        if first && swing(s, d.kind, by, false) {
            continue;
        }
        if (by.rem_euclid(360.0) - 180.0).abs() < 1e-6
            && let crate::DimensionKind::Angle { flip_a, flip_b, .. } = &mut s.dimensions[k].kind
        {
            let flip = if first { flip_a } else { flip_b };
            *flip = !*flip;
        }
    }
}

/// Dimension `was`'s value measured as `now` measures it: an angle measured the other way
/// round since (its label dragged outside, #96) the same turn the other way, the one nearest
/// its value now (270° anticlockwise is 90° clockwise: nothing turned).
fn value_as_now(was: &Dimension, now: &Dimension) -> f64 {
    match (was.kind, now.kind) {
        (
            crate::DimensionKind::Angle { ccw: Some(a), .. },
            crate::DimensionKind::Angle { ccw: Some(b), .. },
        ) if a != b => {
            let t = -was.value;
            t + 360.0 * ((now.value - t) / 360.0).round()
        }
        _ => was.value,
    }
}

/// Whether an angle of `v` degrees is measured round the outside of its rays: more than half
/// a turn either way, whole turns left out (#96).
pub fn outside_angle(v: f64) -> bool {
    v.abs() % 360.0 > 180.0
}

/// An angle of `v` degrees measured round the other way, as its label dragged across shows it:
/// 360° less, whole turns left out.
pub fn other_way(v: f64) -> f64 {
    360.0 - v.abs() % 360.0
}

/// Puts the point a signed distance measures on the other side (#96): mirrored through the
/// first point (horizontally, vertically, or straight), through the origin, or across the
/// line (the line moved across a point that can't move). The solve then sets the size.
fn flip_side(s: &mut Sketch, kind: crate::DimensionKind) {
    use crate::DimensionKind as K;
    let pos = |s: &Sketch, p: PointId| s.points.get(p).map(|q| q.pos);
    match kind {
        K::Horizontal { a, b } | K::Vertical { a, b } | K::Aligned { a, b } => {
            let (Some(pa), Some(pb)) = (pos(s, a), pos(s, b)) else {
                return;
            };
            let to = match kind {
                K::Horizontal { .. } => Vec2::new(2.0 * pa.x - pb.x, pb.y),
                K::Vertical { .. } => Vec2::new(pb.x, 2.0 * pa.y - pb.y),
                _ => pa * 2.0 - pb,
            };
            // A line's own length turns the line round: the angles hinged on it follow.
            let line = s
                .curves
                .iter()
                .find(|(_, c)| {
                    matches!(c.kind, CurveKind::Line { a: p, b: q } if (p, q) == (a, b) || (p, q) == (b, a))
                })
                .map(|(k, _)| k);
            let hinges = line.map_or_else(Vec::new, |l| hinges_on(s, l));
            move_points(s, &[(b, to)]);
            keep_hinges(s, &hinges);
        }
        K::OriginAligned { p } => {
            if let Some(q) = pos(s, p) {
                move_points(s, &[(p, -q)]);
            }
        }
        // Across a plane axis: the point mirrored (the origin, the axes' own point, stays).
        K::PointLine {
            p: PointRef::Point(k),
            line: line @ (CurveRef::XAxis | CurveRef::YAxis),
        } => {
            if let Some(q) = pos(s, k) {
                let to = if line == CurveRef::XAxis {
                    Vec2::new(q.x, -q.y)
                } else {
                    Vec2::new(-q.x, q.y)
                };
                move_points(s, &[(k, to)]);
            }
        }
        K::PointLine { p, line } => {
            let CurveRef::Curve(l) = line else { return };
            let Some((la, lb)) = s.curve_ends(l) else {
                return;
            };
            let (Some(a), Some(b)) = (pos(s, la), pos(s, lb)) else {
                return;
            };
            let d = b - a;
            if d.length() < 1e-12 {
                return;
            }
            let here = match p {
                PointRef::Point(k) => pos(s, k),
                PointRef::Origin => Some(Vec2::ZERO),
            };
            let Some(q) = here else { return };
            let foot = a + d * ((q - a).dot(d) / d.dot(d));
            match p {
                PointRef::Point(k) => move_points(s, &[(k, foot * 2.0 - q)]),
                // The origin stays: the line goes across it.
                PointRef::Origin => {
                    let shift = (q - foot) * 2.0;
                    move_points(s, &[(la, a + shift), (lb, b + shift)]);
                }
            }
        }
        _ => {}
    }
}

fn set_radii(s: &mut Sketch, radii: &[(CurveId, f64)]) {
    for (c, r) in radii {
        if let Some(c) = s.curves.get_mut(*c) {
            c.kind.set_scalar(*r);
        }
    }
}

fn move_points(s: &mut Sketch, moves: &[(PointId, Vec2)]) {
    for (p, pos) in moves {
        if let Some(p) = s.points.get_mut(*p) {
            p.pos = *pos;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DimensionKind;

    #[test]
    fn an_arc_angle_is_between_0_and_360() {
        let c = crate::CurveId::default();
        let angle = Dimension::new(DimensionKind::ArcAngle { curve: c }, 90.0, 0.0);
        assert!(check_value(&angle, 359.9).is_ok());
        assert!(check_value(&angle, 360.0).is_err());
        assert!(check_value(&angle, 0.0).is_err());
        let length = Dimension::new(DimensionKind::ArcLength { curve: c }, 10.0, 0.0);
        assert!(check_value(&length, 1000.0).is_ok());
        assert!(check_value(&length, -1.0).is_err());
        // Only an arc has them (MCP's set_dimension could name a circle).
        let mut s = Sketch::new();
        SketchOp::AddCircle {
            center: Vec2::ZERO,
            radius: 5.0,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let circle = s.curves.keys().next().unwrap();
        let err = SketchOp::SetDimension {
            dimension: Dimension::new(DimensionKind::ArcLength { curve: circle }, 10.0, 0.0),
            moves: vec![],
            radii: vec![],
        }
        .apply(&mut s);
        assert!(err.is_err());
    }

    #[test]
    fn an_arc_angle_set_far_is_held() {
        // #799: a quarter arc of R10 round the origin, its start held at (10, 0) and a line
        // hanging off its end, set to 300° (solved in steps, as a far angle is): the end is at
        // 300° and the line still hangs off it.
        let mut s = Sketch::new();
        SketchOp::AddArc {
            center: Vec2::ZERO,
            start: Vec2::new(10.0, 0.0),
            end: Vec2::new(0.0, 10.0),
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let (arc, CurveKind::Arc { center, start, end }) =
            s.curves.iter().map(|(k, c)| (k, c.kind)).next().unwrap()
        else {
            unreachable!()
        };
        let free = s.add_point(Vec2::new(0.0, 25.0));
        s.curves.insert(Curve {
            kind: CurveKind::Line { a: end, b: free },
            construction: false,
        });
        for c in [
            ConstraintOf::Coincident(PointRef::Point(center), PointRef::Origin),
            ConstraintOf::FixPoint(PointRef::Point(start)),
        ] {
            s.constraints.insert(c);
        }
        let set = |s: &mut Sketch, kind, value| {
            SketchOp::SetDimension {
                dimension: Dimension::new(kind, value, 20.0),
                moves: vec![],
                radii: vec![],
            }
            .apply(s)
            .unwrap();
        };
        set(&mut s, DimensionKind::Radius { curve: arc }, 10.0);
        set(&mut s, DimensionKind::ArcAngle { curve: arc }, 90.0);
        let id = s
            .dimensions
            .iter()
            .find(|(_, d)| matches!(d.kind, DimensionKind::ArcAngle { .. }))
            .unwrap()
            .0;
        SketchOp::SetDimensionValue { id, value: 300.0 }
            .apply(&mut s)
            .unwrap();
        let g = s.arc_geom(arc).unwrap();
        assert!((g.sweep.to_degrees() - 300.0).abs() < 1e-6, "{g:?}");
        assert!(
            s.pos(end)
                .distance(Vec2::from_angle(300f64.to_radians()) * 10.0)
                < 1e-6
        );
        assert!(crate::solve::conflicts(&s).is_empty());
    }

    #[test]
    fn a_new_normal_turns_the_line_about_its_middle() {
        let mut s = Sketch::new();
        SketchOp::AddCircle {
            center: Vec2::new(-35.0, 15.0),
            radius: 7.5,
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let l = s.add_line(Vec2::new(-12.0, -38.0), Vec2::new(8.0, -12.0));
        let before = s.line_length(l).unwrap();
        let (a, b) = s.curve_ends(l).unwrap();
        let mid = s.pos(a).midpoint(s.pos(b));
        let c = s.curves.keys().find(|k| *k != l).unwrap();
        SketchOp::AddConstraint {
            constraints: vec![ConstraintOf::Normal(CurveRef::Curve(l), CurveRef::Curve(c))],
            label: "Add normal",
        }
        .apply(&mut s)
        .unwrap();
        assert!((s.line_length(l).unwrap() - before).abs() < 1e-9);
        assert!(s.pos(a).midpoint(s.pos(b)).distance(mid) < 1e-9);
    }

    /// A side made just as short as the corner's way straight to the base still leaves a triangle
    /// with that side, one shorter too, and its corner is where it is held.
    #[test]
    fn a_shorter_side_leaves_a_triangle() {
        for (first, value) in [(true, 20.0), (false, 20.0), (true, 15.0), (false, 15.0)] {
            let mut s = Sketch::new();
            let at = [(-30.0, -20.0), (20.0, -20.0), (0.0, 20.0)].map(|(x, y)| Vec2::new(x, y));
            SketchOp::AddPolyline {
                points: at.to_vec(),
                closed: true,
                construction: false,
                label: "",
            }
            .apply(&mut s)
            .unwrap();
            let [a, b, top] = at.map(|p| s.point_at(p, 1e-6).unwrap());
            let base = s
                .curves_at(a)
                .find(|c| s.curves_at(b).any(|k| k == *c))
                .unwrap();
            s.add_constraint(ConstraintOf::Horizontal(crate::Orient::Line(
                CurveRef::Curve(base),
            )));
            s.add_constraint(ConstraintOf::PointOnCurve(
                PointRef::Point(top),
                CurveRef::YAxis,
            ));
            s.dimensions
                .insert(Dimension::new(DimensionKind::Aligned { a, b }, 50.0, -10.0));
            let (p, q) = if first { (top, b) } else { (b, top) };
            let side = s.pos(top).distance(s.pos(b));
            let id = s.dimensions.insert(Dimension::new(
                DimensionKind::Aligned { a: p, b: q },
                side,
                10.0,
            ));
            SketchOp::SetDimensionValue { id, value }
                .apply(&mut s)
                .unwrap();
            assert!(crate::solve::conflicts(&s).is_empty());
            let [pa, pb, pt] = [a, b, top].map(|k| s.pos(k));
            assert!(
                (pb.distance(pt) - value).abs() < 1e-6 && (pa.distance(pb) - 50.0).abs() < 1e-6
            );
            assert!(pt.x.abs() < 1e-6);
            // Its height is what the side and the way left to the corner's line leave of it.
            let height = (pb - pa).cross(pt - pa) / 50.0;
            // (No side of it lies along another.)
            assert!(
                height > value / 4.0,
                "{value} {first}: a height of {height}"
            );
            assert!((height * height + pb.x * pb.x - value * value).abs() < 1e-6);
        }
    }

    /// A rectangle's size changed by any factor leaves the corner it was drawn from where it is,
    /// and its other size.
    #[test]
    fn a_rectangle_made_much_smaller_stays_put() {
        use crate::constraint::rectangle_constraints;
        for (wide, now) in [(800.0, 80.0), (8000.0, 80.0), (60.0, 100.0), (80.0, 8000.0)] {
            for flip in [false, true] {
                let c = [
                    (-30.0, -20.0),
                    (wide - 30.0, -20.0),
                    (wide - 30.0, 30.0),
                    (-30.0, 30.0),
                ]
                .map(|(x, y)| Vec2::new(x, y));
                let mut s = Sketch::new();
                SketchOp::Batch(vec![
                    SketchOp::AddPolyline {
                        points: c.to_vec(),
                        closed: true,
                        construction: false,
                        label: "",
                    },
                    SketchOp::AddConstraints(rectangle_constraints(c)),
                ])
                .apply(&mut s)
                .unwrap();
                let [p, q, _, r] = c.map(|p| s.point_at(p, 1e-6).unwrap());
                let (a, b) = if flip { (q, p) } else { (p, q) };
                let id = s.dimensions.insert(Dimension::new(
                    DimensionKind::Aligned { a, b },
                    wide,
                    -10.0,
                ));
                s.dimensions.insert(Dimension::new(
                    DimensionKind::Aligned { a: r, b: p },
                    50.0,
                    -10.0,
                ));
                SketchOp::SetDimensionValue { id, value: now }
                    .apply(&mut s)
                    .unwrap();
                assert!(crate::solve::conflicts(&s).is_empty());
                let to = |p, x: f64, y: f64| s.pos(p).distance(Vec2::new(x, y)) < 1e-6;
                assert!(
                    to(p, -30.0, -20.0) && to(q, now - 30.0, -20.0),
                    "{wide} to {now}"
                );
                assert!(to(r, -30.0, 30.0), "{wide} to {now}: {:?}", s.pos(r));
            }
        }
    }

    /// A loose line comes to a circle that is held where it is, as it lies: neither the circle nor
    /// the ones of its size change.
    #[test]
    fn a_loose_line_comes_to_a_held_circle() {
        for first in [true, false] {
            let mut s = Sketch::new();
            let circle = |s: &mut Sketch, x: f64, y: f64, r: f64| {
                let center = s.add_point(Vec2::new(x, y));
                let kind = CurveKind::Circle { center, radius: r };
                (
                    center,
                    s.curves.insert(crate::Curve {
                        kind,
                        construction: false,
                    }),
                )
            };
            let (c1, k1) = circle(&mut s, -20.0, 0.0, 8.0);
            let (_, k2) = circle(&mut s, 18.0, 10.0, 8.0);
            let (k1, k2) = (CurveRef::Curve(k1), CurveRef::Curve(k2));
            s.add_constraint(ConstraintOf::PointOnCurve(
                PointRef::Point(c1),
                CurveRef::XAxis,
            ));
            s.add_constraint(ConstraintOf::Equal(k1, k2));
            let line = s.add_line(Vec2::new(-30.0, -25.0), Vec2::new(30.0, -22.0));
            let l = CurveRef::Curve(line);
            let (p, q) = s.curve_ends(line).unwrap();
            let was = s.pos(q) - s.pos(p);
            let c = if first {
                ConstraintOf::Tangent(l, k1)
            } else {
                ConstraintOf::Tangent(k1, l)
            };
            SketchOp::AddConstraint {
                constraints: vec![c],
                label: "",
            }
            .apply(&mut s)
            .unwrap();
            assert!(crate::solve::conflicts(&s).is_empty());
            for (_, k) in &s.curves {
                if let CurveKind::Circle { radius, .. } = k.kind {
                    assert!((radius - 8.0).abs() < 1e-9, "{radius}");
                }
            }
            assert!(s.pos(c1).distance(Vec2::new(-20.0, 0.0)) < 1e-9);
            assert!((s.pos(q) - s.pos(p)).distance(was) < 1e-9);
            let off = (s.pos(q) - s.pos(p))
                .normalize()
                .cross(s.pos(c1) - s.pos(p))
                .abs();
            assert!((off - 8.0).abs() < 1e-9, "{off}");
        }
    }

    #[test]
    fn a_new_dimension_moves_its_first_point() {
        let mut s = Sketch::new();
        let l = s.add_line(Vec2::new(-50.0, -20.0), Vec2::new(40.0, -20.0));
        s.add_constraint(ConstraintOf::Horizontal(crate::Orient::Line(
            CurveRef::Curve(l),
        )));
        let (left, right) = s.curve_ends(l).unwrap();
        crate::modify::split(&mut s, l, &[Vec2::new(5.0, -20.0)]).unwrap();
        crate::solve::solve(&mut s);
        let mid = s.point_at(Vec2::new(5.0, -20.0), 1e-6).unwrap();
        let d = s.dimensions.insert(Dimension::new(
            DimensionKind::Horizontal { a: mid, b: left },
            55.0,
            -10.0,
        ));
        SketchOp::SetDimensionValue { id: d, value: 30.0 }
            .apply(&mut s)
            .unwrap();
        // The split point slid; the ends stayed.
        assert!(
            s.pos(left).distance(Vec2::new(-50.0, -20.0)) < 1e-6,
            "{:?}",
            s.pos(left)
        );
        assert!(s.pos(right).distance(Vec2::new(40.0, -20.0)) < 1e-6);
        assert!(
            s.pos(mid).distance(Vec2::new(-20.0, -20.0)) < 1e-6,
            "{:?}",
            s.pos(mid)
        );
    }

    /// Issue #93's sketch: a vertical line from the origin, a quarter arc split where a
    /// construction line from its center meets it, and a line from the arc's top. The line and
    /// the arc's two halves mirror each other in that construction line, whose angle to the
    /// horizontal is dimensioned. Returns the sketch and the angle dimension.
    fn split_quarter_arc() -> (Sketch, DimensionId) {
        let mut s = Sketch::new();
        let center = Vec2::new(65.0, 32.0);
        let split = center + Vec2::new(-1.0, 1.0) * (65.0 / 2f64.sqrt());
        let p = [
            Vec2::ZERO,
            Vec2::new(0.0, 32.0),
            center,
            split,
            Vec2::new(65.0, 97.0),
            Vec2::new(97.0, 97.0),
        ]
        .map(|v| s.add_point(v));
        let mut curve = |kind, construction| s.curves.insert(Curve { kind, construction });
        let side = curve(CurveKind::Line { a: p[0], b: p[1] }, false);
        let horizontal = curve(CurveKind::Line { a: p[1], b: p[2] }, true);
        let lower = curve(
            CurveKind::Arc {
                center: p[2],
                start: p[3],
                end: p[1],
            },
            false,
        );
        let axis = curve(CurveKind::Line { a: p[2], b: p[3] }, true);
        let upper = curve(
            CurveKind::Arc {
                center: p[2],
                start: p[4],
                end: p[3],
            },
            false,
        );
        let top = curve(CurveKind::Line { a: p[5], b: p[4] }, false);
        let c = CurveRef::Curve;
        for k in [
            ConstraintOf::Coincident(PointRef::Point(p[0]), PointRef::Origin),
            ConstraintOf::Vertical(crate::Orient::Line(c(side))),
            ConstraintOf::Horizontal(crate::Orient::Line(c(horizontal))),
            ConstraintOf::SymmetricCurves(c(side), c(top), c(axis)),
            ConstraintOf::SymmetricCurves(c(lower), c(upper), c(axis)),
        ] {
            s.add_constraint(k);
        }
        s.dimensions.insert(Dimension::new(
            DimensionKind::Aligned { a: p[0], b: p[1] },
            32.0,
            -1.75,
        ));
        s.dimensions.insert(Dimension::new(
            DimensionKind::Radius { curve: lower },
            65.0,
            2.7,
        ));
        let angle = s.dimensions.insert(Dimension::new(
            DimensionKind::Angle {
                a: c(horizontal),
                b: c(axis),
                flip_a: true,
                flip_b: false,
                ccw: None,
            },
            45.0,
            53.0,
        ));
        assert!(solve::solve(&mut s).conflicting.is_empty());
        (s, angle)
    }

    /// #205: "90/2" is only what was typed for 45°, so the angle can still be measured round
    /// the outside (and the formula goes with the old value); a variable's angle keeps its
    /// value.
    #[test]
    fn an_angle_of_a_constant_formula_is_measured_outside() {
        let (mut s, id) = split_quarter_arc();
        let expr = |e: &str| SketchOp::SetDimensionExpr {
            id,
            expr: Some(e.into()),
        };
        expr("90/2").apply(&mut s).unwrap();
        SketchOp::SetAngleOutside { id, outside: true }
            .apply(&mut s)
            .unwrap();
        assert!(outside_angle(s.dimensions[id].value));
        assert_eq!(s.expression(id), None);
        expr("#a").apply(&mut s).unwrap();
        assert!(
            SketchOp::SetAngleOutside { id, outside: false }
                .apply(&mut s)
                .is_err()
        );
        assert_eq!(s.expression(id), Some("#a"));
    }

    #[test]
    fn a_large_angle_change_solves_in_one_edit() {
        // #93: 45° to 10° failed (the dimension turned red) although 45° to 30° to 10° solved.
        // 150° needs the change split into steps.
        for value in [10.0, 150.0] {
            let (mut s, angle) = split_quarter_arc();
            SketchOp::SetDimensionValue { id: angle, value }
                .apply(&mut s)
                .unwrap();
            assert!(solve::solve(&mut s.clone()).conflicting.is_empty());
            let measured = crate::dimension::measure(&s, s.dimensions[angle].kind).unwrap();
            assert!((measured - value).abs() < 1e-6, "{value}: {measured}");
        }
    }

    fn rect(s: &mut Sketch, w: f64, h: f64) {
        SketchOp::AddPolyline {
            points: vec![
                Vec2::ZERO,
                Vec2::new(w, 0.0),
                Vec2::new(w, h),
                Vec2::new(0.0, h),
            ],
            closed: true,
            construction: false,
            label: "Add rectangle",
        }
        .apply(s)
        .unwrap();
    }

    #[test]
    fn rectangle_shares_its_corners() {
        let mut s = Sketch::new();
        rect(&mut s, 10.0, 5.0);
        assert_eq!(s.curves.len(), 4);
        assert_eq!(s.points.len(), 4);
    }

    #[test]
    fn center_rectangle_has_construction_diagonals() {
        let mut s = Sketch::new();
        SketchOp::AddCenterRectangle {
            center: Vec2::new(5.0, 5.0),
            corners: [
                Vec2::ZERO,
                Vec2::new(10.0, 0.0),
                Vec2::new(10.0, 10.0),
                Vec2::new(0.0, 10.0),
            ],
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.points.len(), 5);
        assert_eq!(s.curves.len(), 4);
        assert_eq!(s.curves.values().filter(|c| c.construction).count(), 0);
        let center = s.point_at(Vec2::new(5.0, 5.0), 1e-9).unwrap();
        // The center is held midway between opposite corners.
        assert!(s.constraints.values().any(|c| matches!(
            c,
            ConstraintOf::Center(PointRef::Point(p), ..) if *p == center
        )));
        assert_eq!(crate::region::regions(&s).len(), 1);
    }

    /// Two lines far from square, made square or parallel, keep their lengths, and a circle made
    /// tangent its size: the second one picked goes to the first.
    #[test]
    fn a_new_constraint_turns_and_moves_what_is_loose() {
        let line = |s: &mut Sketch, a: Vec2, b: Vec2| {
            let (a, b) = (s.add_point(a), s.add_point(b));
            let kind = CurveKind::Line { a, b };
            CurveRef::Curve(s.curves.insert(Curve {
                kind,
                construction: false,
            }))
        };
        let along = |s: &Sketch, l: CurveRef| {
            let CurveRef::Curve(l) = l else {
                unreachable!()
            };
            let (a, b) = s.curve_ends(l).unwrap();
            s.pos(b) - s.pos(a)
        };
        let add = |s: &mut Sketch, c: Constraint| {
            SketchOp::AddConstraint {
                constraints: vec![c],
                label: "Add",
            }
            .apply(s)
            .unwrap();
        };
        for square in [true, false] {
            let mut s = Sketch::new();
            let a = line(&mut s, Vec2::new(-40.0, 20.0), Vec2::new(-5.0, 27.0));
            let b = line(&mut s, Vec2::new(5.0, -20.0), Vec2::new(35.0, -5.0));
            let (was_a, was_b) = (along(&s, a), along(&s, b));
            add(
                &mut s,
                if square {
                    Constraint::Perpendicular(a, b)
                } else {
                    Constraint::Parallel(a, b)
                },
            );
            let (now_a, now_b) = (along(&s, a), along(&s, b));
            assert!((now_a - was_a).length() < 1e-9, "the first stays");
            assert!((now_b.length() - was_b.length()).abs() < 1e-9, "{now_b:?}");
            let off = if square {
                now_a.dot(now_b)
            } else {
                now_a.perp().dot(now_b)
            };
            assert!(off.abs() < 1e-6, "{off}");
        }
        // A corner's second line turns about the corner, its typed length kept.
        let mut s = Sketch::new();
        let a = line(&mut s, Vec2::ZERO, Vec2::new(40.0, 0.0));
        let b = line(&mut s, Vec2::new(40.0, 0.0), Vec2::new(70.0, 10.0));
        let ends = |s: &Sketch, c: CurveRef| match c {
            CurveRef::Curve(k) => s.curve_ends(k).unwrap(),
            _ => unreachable!(),
        };
        let (corner, gone) = (ends(&s, a).1, ends(&s, b).0);
        s.merge_points(corner, gone);
        let (p, q) = ends(&s, b);
        let long = along(&s, b).length();
        let kind = crate::DimensionKind::Aligned { a: p, b: q };
        s.dimensions.insert(crate::Dimension::new(kind, long, 5.0));
        add(&mut s, Constraint::Perpendicular(a, b));
        assert!(s.pos(corner).distance(Vec2::new(40.0, 0.0)) < 1e-9);
        assert!(
            s.pos(q).distance(Vec2::new(40.0, long)) < 1e-6,
            "{:?}",
            s.pos(q)
        );
        // Two circles, and a circle and a line.
        let circle = |s: &mut Sketch, at: Vec2, radius: f64| {
            let center = s.add_point(at);
            let kind = CurveKind::Circle { center, radius };
            (
                center,
                CurveRef::Curve(s.curves.insert(Curve {
                    kind,
                    construction: false,
                })),
            )
        };
        let mut s = Sketch::new();
        let (_, a) = circle(&mut s, Vec2::ZERO, 10.0);
        let (p, b) = circle(&mut s, Vec2::new(30.0, 40.0), 10.0);
        add(&mut s, Constraint::Tangent(a, b));
        assert!(
            s.pos(p).distance(Vec2::new(12.0, 16.0)) < 1e-6,
            "{:?}",
            s.pos(p)
        );
        let l = line(&mut s, Vec2::new(-50.0, -40.0), Vec2::new(50.0, -40.0));
        let (p, c) = circle(&mut s, Vec2::new(5.0, -60.0), 8.0);
        add(&mut s, Constraint::Tangent(l, c));
        assert!(
            s.pos(p).distance(Vec2::new(5.0, -48.0)) < 1e-6,
            "{:?}",
            s.pos(p)
        );
        for c in s.curves.values() {
            if let CurveKind::Circle { radius, .. } = c.kind {
                assert!(
                    (radius - 10.0).abs() < 1e-6 || (radius - 8.0).abs() < 1e-6,
                    "{radius}"
                );
            }
        }
    }

    #[test]
    fn chained_lines_share_endpoints() {
        let mut s = Sketch::new();
        let add = |s: &mut Sketch, a: Vec2, b: Vec2| {
            SketchOp::AddPolyline {
                points: vec![a, b],
                closed: false,
                construction: false,
                label: "Add line",
            }
            .apply(s)
            .unwrap()
        };
        add(&mut s, Vec2::ZERO, Vec2::new(10.0, 0.0));
        add(&mut s, Vec2::new(10.0, 0.0), Vec2::new(10.0, 10.0));
        assert_eq!(s.curves.len(), 2);
        assert_eq!(s.points.len(), 3);
    }

    #[test]
    fn splitting_a_corner_frees_its_lines() {
        let mut s = Sketch::new();
        rect(&mut s, 10.0, 5.0);
        let corner = s.point_at(Vec2::ZERO, 1e-9).unwrap();
        SketchOp::AddConstraint {
            constraints: vec![Constraint::Coincident(
                PointRef::Point(corner),
                PointRef::Origin,
            )],
            label: "Add coincident",
        }
        .apply(&mut s)
        .unwrap();
        let constraints = s.constraints.len();
        SketchOp::SplitPoint { point: corner }
            .apply(&mut s)
            .unwrap();
        // The corner's lines have a point each, and the origin coincidence is gone.
        assert_eq!(s.points.len(), 5);
        assert_eq!(s.constraints.len(), constraints - 1);
        let ends: Vec<PointId> = s
            .curves
            .keys()
            .flat_map(|k| s.curve_points(k))
            .filter(|p| s.pos(*p) == Vec2::ZERO)
            .collect();
        assert_eq!(ends.len(), 2);
        assert_ne!(ends[0], ends[1]);
        assert!(!s.shared_points().contains(&corner));
        // Nothing left to undo there.
        assert!(
            SketchOp::SplitPoint { point: corner }
                .apply(&mut s)
                .is_err()
        );
    }

    #[test]
    fn deleting_a_line_keeps_shared_points() {
        let mut s = Sketch::new();
        rect(&mut s, 10.0, 5.0);
        let corner = s.point_at(Vec2::ZERO, 1e-9).unwrap();
        let lines: Vec<CurveId> = s.curves_at(corner).collect();
        SketchOp::Delete {
            curves: vec![lines[0]],
            points: vec![],
            dimensions: vec![],
            constraints: vec![],
        }
        .apply(&mut s)
        .unwrap();
        // Every corner is still used by another line.
        assert_eq!(s.curves.len(), 3);
        assert_eq!(s.points.len(), 4);
        // Delete the other line at that corner: the corner is left unused and goes.
        SketchOp::Delete {
            curves: vec![lines[1]],
            points: vec![],
            dimensions: vec![],
            constraints: vec![],
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.curves.len(), 2);
        assert_eq!(s.points.len(), 3);
        assert!(!s.points.contains_key(corner));
    }

    #[test]
    fn deleting_a_point_removes_its_curves() {
        let mut s = Sketch::new();
        rect(&mut s, 10.0, 5.0);
        let p = s.point_at(Vec2::ZERO, 1e-9).unwrap();
        SketchOp::Delete {
            curves: vec![],
            points: vec![p],
            dimensions: vec![],
            constraints: vec![],
        }
        .apply(&mut s)
        .unwrap();
        assert_eq!(s.curves.len(), 2);
        assert_eq!(s.points.len(), 3);
    }

    #[test]
    fn construction_toggle() {
        let mut s = Sketch::new();
        SketchOp::AddCircle {
            center: Vec2::ZERO,
            radius: 5.0,
            construction: true,
        }
        .apply(&mut s)
        .unwrap();
        let c = s.curves.keys().next().unwrap();
        assert!(s.curves[c].construction);
        SketchOp::SetConstruction {
            curves: vec![c],
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        assert!(!s.curves[c].construction);
    }

    #[test]
    fn arcs_project_their_end() {
        let mut s = Sketch::new();
        SketchOp::AddArc {
            center: Vec2::ZERO,
            start: Vec2::new(2.0, 0.0),
            end: Vec2::new(0.0, 5.0),
            construction: false,
        }
        .apply(&mut s)
        .unwrap();
        let c = s.curves.keys().next().unwrap();
        let g = s.arc_geom(c).unwrap();
        assert!((g.radius - 2.0).abs() < 1e-12);
        assert!(g.end().distance(Vec2::new(0.0, 2.0)) < 1e-12);
    }

    #[test]
    fn dimensions_replace_and_follow_deletes() {
        let mut s = Sketch::new();
        rect(&mut s, 10.0, 5.0);
        let a = s.point_at(Vec2::ZERO, 1e-9).unwrap();
        let b = s.point_at(Vec2::new(10.0, 0.0), 1e-9).unwrap();
        let c = s.point_at(Vec2::new(10.0, 5.0), 1e-9).unwrap();
        let dim = |v| Dimension {
            kind: DimensionKind::Horizontal { a, b },
            value: v,
            offset: -3.0,
            along: 0.0,
            driven: false,
        };
        for v in [50.0, 40.0] {
            SketchOp::SetDimension {
                dimension: dim(v),
                moves: vec![(b, Vec2::new(v, 0.0)), (c, Vec2::new(v, 5.0))],
                radii: vec![],
            }
            .apply(&mut s)
            .unwrap();
        }
        assert_eq!(s.dimensions.len(), 1);
        assert_eq!(s.dimensions.values().next().unwrap().value, 40.0);
        assert_eq!(s.pos(c), Vec2::new(40.0, 5.0));
        s.remove_point(b);
        assert!(s.dimensions.is_empty());
    }

    #[test]
    fn dimensions_toggle_between_driving_and_driven() {
        // S13.7: a driving dimension changed to driven stops holding the geometry; changed
        // back, it drives again from the measured value.
        let mut s = Sketch::new();
        SketchOp::AddPolyline {
            points: vec![Vec2::ZERO, Vec2::new(10.0, 0.0)],
            closed: false,
            construction: false,
            label: "Add line",
        }
        .apply(&mut s)
        .unwrap();
        let a = s.point_at(Vec2::ZERO, 1e-9).unwrap();
        let b = s.point_at(Vec2::new(10.0, 0.0), 1e-9).unwrap();
        SketchOp::SetDimension {
            dimension: Dimension {
                kind: DimensionKind::Aligned { a, b },
                value: 30.0,
                offset: 3.0,
                along: 0.0,
                driven: false,
            },
            moves: vec![],
            radii: vec![],
        }
        .apply(&mut s)
        .unwrap();
        assert!((s.pos(a).distance(s.pos(b)) - 30.0).abs() < 1e-6);
        let id = s.dimensions.keys().next().unwrap();
        let driven = SketchOp::SetDimensionDriven { id, driven: true };
        assert_eq!(driven.label(), "Change to driven dimension");
        driven.apply(&mut s).unwrap();
        assert!(s.dimensions[id].driven);
        // Driven: moving the end is no longer held at 30.
        let far = s.pos(a) + (s.pos(b) - s.pos(a)).normalize() * 45.0;
        SketchOp::SetGeometry {
            points: vec![(b, far)],
            radii: vec![],
        }
        .apply(&mut s)
        .unwrap();
        assert!((s.pos(a).distance(s.pos(b)) - 45.0).abs() < 1e-6);
        // A driven dimension cannot be edited.
        assert!(
            SketchOp::SetDimensionValue { id, value: 5.0 }
                .apply(&mut s.clone())
                .is_err()
        );
        // Back to driving: it takes the measured 45 and holds it.
        SketchOp::SetDimensionDriven { id, driven: false }
            .apply(&mut s)
            .unwrap();
        assert!(!s.dimensions[id].driven);
        assert!((s.dimensions[id].value - 45.0).abs() < 1e-6);
    }
}
