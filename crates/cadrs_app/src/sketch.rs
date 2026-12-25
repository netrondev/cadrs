//! The sketch feature lifecycle, like Onshape's (`reference/onshape/screens/07`–`09`, `20` and
//! `NOTES.md` "Sketch lifecycle"):
//!
//! 1. **Sketch** (or Shift+S) inserts "Sketch N" into the feature list (selected, red while it
//!    has no plane), opens the feature dialog at the top left of the viewport with the "Sketch
//!    plane" field waiting, shows the toast "Select a sketch plane" and switches the toolbar to
//!    the sketch toolbar, greyed out. [`PartStudioMode`] becomes `Sketching`. A plane that was
//!    already selected becomes the sketch plane right away.
//! 2. Clicking a plane in the viewport or its row in the feature list fills the field ("Top
//!    plane ✕"). A larger rectangle labelled with the sketch's name marks the sketch plane and
//!    the sketch toolbar becomes active. The view turns normal to the sketch plane, the
//!    sketch's axes along the screen's ([`turn_to_sketch_plane`], issues #265, #673), here and
//!    when a sketch is opened for editing, as `N` does; Preferences › Navigation › *View
//!    normal to the sketch plane* off leaves it where it is, as Onshape does.
//! 3. ✓ or Enter accepts: everything done in the dialog becomes one undo step ("Insert Sketch
//!    1" or "Edit Sketch 1"). Only ✕ cancels (Esc never leaves the sketch: one press too many
//!    would throw it away): a new sketch is removed and an edit is reverted, as an undoable step;
//!    the toast "Sketch 1 has been cancelled. Restore" offers to bring it back.
//! 4. Double-click a sketch in the feature list (or right-click → Edit) to edit it again.
//!
//! Every change goes through the command layer ([`ActiveDocument::execute`]). Tools (M4 on)
//! plug into [`ActiveSketchTool`]; Esc first leaves the active tool, then clears the selection.

use crate::GizmoGroups;
use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::text::FontWeight;
use bevy::ui::{InteractionDisabled, UiTransform};
use cadrs_core::command::Command as _;
use cadrs_core::commands::{
    AddSketch, DeleteFeature, ReplaceFeature, SetSketchImprinting, SetSketchPlane,
};
use cadrs_core::{ElementId, Feature, FeatureId};
use cadrs_sketch::{ConstraintKind, PlaneRef};
use cadrs_ui::ShortcutKey;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::prelude::*;
use cadrs_ui::{
    CheckboxChange, CheckboxState, FeatureDialogAccept, FeatureDialogCancel, FeatureDialogState,
    Notification, SelectionFieldClear, SelectionFieldState, StateColors, Visuals,
    show_notification, toast_action,
};

use crate::viewport::{
    Pick, PickRequest, PlaneKind, Selection, ViewportArea, ViewportRect, ViewportView,
};
use crate::{ActiveDocument, AppState};

pub struct SketchPlugin;

impl Plugin for SketchPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveSketchTool>()
            .init_resource::<SketchViewSettings>()
            .gizmo_group::<SketchPlaneGizmos>()
            .gizmo_group::<FacePlaneGizmos>()
            .add_systems(Startup, configure_gizmos)
            .add_systems(
                Update,
                (
                    (modeling_keys, repeat_sketch, extrude_accepted)
                        .run_if(in_state(PartStudioMode::Modeling)),
                    (sketch_keys, sketch_picks, end_session_on_tab_change)
                        .run_if(in_state(PartStudioMode::Sketching)),
                    sync_session,
                    fit_sketch_plane,
                    follow_sketch,
                    sync_sketch_dialog.after(crate::sketch_constrain::update_analysis),
                    sync_connector_button,
                    sync_sketch_status,
                    (sync_sketch_toolbar, name_held_tools).chain(),
                    sync_sketch_final,
                    draw_sketch_plane.after(crate::viewport::apply_view_to_camera),
                )
                    .chain()
                    .run_if(in_state(AppState::Document)),
            )
            .add_systems(
                PostUpdate,
                place_sketch_plane_label
                    .before(bevy::ui::UiSystems::Layout)
                    .run_if(in_state(AppState::Document)),
            )
            .add_systems(
                OnExit(AppState::Document),
                finish_on_exit.before(crate::document::save_on_exit),
            )
            .add_observer(on_accept)
            .add_observer(on_cancel)
            .add_observer(on_plane_clear)
            .add_observer(on_connector_button)
            .add_observer(on_checkbox)
            .add_observer(on_tool_button)
            .add_observer(on_tool_button_hover)
            .add_observer(on_tool_menu);
    }
}

/// What the Part Studio is doing: modeling (the feature toolbar) or editing a sketch (the
/// sketch dialog is open and the sketch toolbar shows).
#[derive(SubStates, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[source(AppState = AppState::Document)]
pub enum PartStudioMode {
    #[default]
    Modeling,
    Sketching,
}

/// The sketch being edited while [`PartStudioMode::Sketching`].
#[derive(Resource, Debug, Clone)]
pub struct SketchSession {
    pub element: ElementId,
    pub feature: FeatureId,
    /// True for a sketch inserted by this session (cancel removes it); false when editing.
    pub is_new: bool,
    /// The undo stack's length before the session; accept merges the steps above it.
    pub mark: usize,
    /// The feature as it was before an edit (cancel puts it back).
    pub before: Option<Feature>,
    /// No plane yet: plane clicks go to the "Sketch plane" field.
    pub waiting_for_plane: bool,
    /// Half-extents (mm) of the sketch-plane rectangle ([`fit_sketch_plane`]).
    pub plane_extent: Vec2,
    /// The sketch-plane rectangle's centre, in the sketch's coordinates (mm).
    pub plane_center: Vec2,
    /// The "Select a sketch plane" prompt was shown for the current wait (so closing it keeps
    /// it closed).
    pub prompted: bool,
    /// P3D.1: the dialog's Final is on: the Part Studio isn't rolled back to the sketch.
    pub show_final: bool,
    /// The dialog's mate connector button is on (#616): the plane field takes a mate connector,
    /// one in the list or the implicit one of what is clicked.
    pub connector_pick: bool,
    /// The Mate connector features this session's implicit picks made (one nothing uses goes
    /// with a cancel, or with the next pick).
    pub made_connectors: Vec<FeatureId>,
    /// The plane the mate connector button took off the sketch: back on it if the button is
    /// turned off with nothing picked.
    pub replaced_plane: Option<PlaneRef>,
}

impl SketchSession {
    /// Undo may not go below this: the sketch's own insertion stays while its dialog is open.
    pub fn undo_floor(&self) -> usize {
        self.mark + usize::from(self.is_new)
    }
}

/// The drawing tools of the sketch toolbar. M3 only switches between them; M4 gives them
/// behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SketchTool {
    /// No tool: clicks select.
    #[default]
    Select,
    Use,
    /// A plane picked makes the line where it cuts the sketch plane, held on it with its ends
    /// free ([`cadrs_sketch::Sketch::carriers`]).
    Intersection,
    Line,
    MidpointLine,
    CornerRectangle,
    CenterRectangle,
    AlignedRectangle,
    Circle,
    ThreePointCircle,
    Ellipse,
    /// The Ellipse with its major and minor axes as construction lines held to it (Circle ▾,
    /// #791; [`cadrs_sketch::entity::ellipse_axes`]): drawn with the same three clicks.
    EllipseAxes,
    Arc,
    TangentArc,
    CenterArc,
    /// Onshape's "Inscribed polygon": the circle inscribed in the polygon (touching its sides).
    Polygon,
    /// "Circumscribed polygon": the circle round the polygon (through its corners).
    CircumscribedPolygon,
    /// Onshape's fit-point Spline (not built: the Spline ▾ menu shows it disabled).
    Spline,
    /// A cubic Bézier curve (Spline ▾, Final re-audit S12.14): four clicks, its start, two
    /// control points and its end.
    Bezier,
    Point,
    Text,
    Fillet,
    Chamfer,
    /// The curvature-continuous fillet (Fillet ▾, #578): a corner with no jump in curvature
    /// where it leaves its lines.
    CurvatureFillet,
    Trim,
    /// Extend (X, Trim ▾): a line's or arc's end grows to the next curve (S17.3).
    Extend,
    /// Split (Trim ▾): a curve is cut in two at a point (S18.1).
    Split,
    Offset,
    Slot,
    Mirror,
    /// The sketch Linear pattern (Pattern ▾, #346): copies of the picked entities in a row (and
    /// a second direction's columns), tied to them ([`crate::sketch_pattern`]).
    Pattern,
    /// The sketch Circular pattern (Pattern ▾, #346): copies turned round a centre point.
    CircularPattern,
    Dimension,
    /// A constraint tool (Constraints ▾): applies to the selection, or, with nothing selected,
    /// stays active and constrains each set of entities picked.
    Constrain(ConstraintKind),
}

impl SketchTool {
    /// The tool's name in the current language.
    pub fn label(self) -> String {
        tr(self.label_key())
    }

    /// The catalog key of the tool's name.
    pub fn label_key(self) -> &'static str {
        match self {
            SketchTool::Select => "common-select",
            SketchTool::Use => "sketch-tool-use",
            SketchTool::Intersection => "sketch-tool-intersection",
            SketchTool::Line => "sketch-tool-line",
            SketchTool::MidpointLine => "sketch-tool-midpoint-line",
            SketchTool::CornerRectangle => "sketch-tool-corner-rectangle",
            SketchTool::CenterRectangle => "sketch-tool-center-rectangle",
            SketchTool::AlignedRectangle => "sketch-tool-aligned-rectangle",
            SketchTool::Circle => "sketch-tool-center-circle",
            SketchTool::ThreePointCircle => "sketch-tool-3-point-circle",
            SketchTool::Ellipse => "sketch-tool-ellipse",
            SketchTool::EllipseAxes => "sketch-tool-ellipse-axes",
            SketchTool::Arc => "sketch-tool-3-point-arc",
            SketchTool::TangentArc => "sketch-tool-tangent-arc",
            SketchTool::CenterArc => "sketch-tool-center-arc",
            SketchTool::Polygon => "sketch-tool-inscribed-polygon",
            SketchTool::CircumscribedPolygon => "sketch-tool-circumscribed-polygon",
            SketchTool::Spline => "sketch-tool-spline",
            SketchTool::Bezier => "sketch-tool-bezier",
            SketchTool::Point => "sketch-tool-point",
            SketchTool::Text => "common-text",
            SketchTool::Fillet => "sketch-tool-fillet",
            SketchTool::Chamfer => "sketch-tool-chamfer",
            SketchTool::CurvatureFillet => "sketch-tool-curvature-fillet",
            SketchTool::Trim => "sketch-tool-trim",
            SketchTool::Extend => "sketch-tool-extend",
            SketchTool::Split => "sketch-tool-split",
            SketchTool::Offset => "common-offset",
            SketchTool::Slot => "sketch-tool-slot",
            SketchTool::Mirror => "sketch-tool-mirror",
            SketchTool::Pattern => "sketch-tool-linear-pattern",
            SketchTool::CircularPattern => "sketch-tool-circular-pattern",
            SketchTool::Dimension => "common-dimension",
            SketchTool::Constrain(k) => constraint_label_key(k),
        }
    }

    /// The tool's icon: its toolbar button's, or its entry's in the button's ▾ menu.
    pub fn icon(self) -> &'static str {
        match self {
            SketchTool::Select => "cursor",
            SketchTool::Use => "use",
            SketchTool::Intersection => "intersection",
            SketchTool::Point => "point",
            SketchTool::Text => "text",
            SketchTool::Mirror => "mirror",
            SketchTool::Dimension => "dimension",
            SketchTool::Spline => "spline",
            SketchTool::Constrain(k) => constraint_icon(k),
            t => tool_variants(t.family())
                .iter()
                .find(|v| v.1 == Some(t))
                .map_or("sketch", |v| v.3),
        }
    }

    /// True for the tools cadrs has. The others' buttons stay disabled and their shortcuts do
    /// nothing (`intro-to-sketching-gaps.md`: a tool that is not there must not look like one).
    pub fn implemented(self) -> bool {
        // Every tool is built now (Pattern, the last, by #346); a new tool can still land
        // disabled first.
        let _ = self;
        true
    }

    /// True for the tools that pick entities as Select does (the Pattern tools take the
    /// entities to pattern from the selection, #346).
    pub fn selects(self) -> bool {
        matches!(
            self,
            SketchTool::Select | SketchTool::Pattern | SketchTool::CircularPattern
        )
    }

    /// The toolbar button a tool belongs to (variants share their group's button).
    pub fn family(self) -> Self {
        match self {
            SketchTool::MidpointLine
            | SketchTool::Arc
            | SketchTool::TangentArc
            | SketchTool::CenterArc => SketchTool::Line,
            SketchTool::CenterRectangle | SketchTool::AlignedRectangle => {
                SketchTool::CornerRectangle
            }
            SketchTool::ThreePointCircle | SketchTool::Ellipse | SketchTool::EllipseAxes => {
                SketchTool::Circle
            }
            SketchTool::CircumscribedPolygon => SketchTool::Polygon,
            SketchTool::Bezier => SketchTool::Spline,
            SketchTool::Chamfer | SketchTool::CurvatureFillet => SketchTool::Fillet,
            SketchTool::Slot => SketchTool::Offset,
            SketchTool::Extend | SketchTool::Split => SketchTool::Trim,
            SketchTool::CircularPattern => SketchTool::Pattern,
            SketchTool::Constrain(_) => SketchTool::Constrain(ConstraintKind::Coincident),
            t => t,
        }
    }

    /// The tool a sketch shortcut key selects (`reference/onshape/shortcuts.md`, Sketch), if
    /// cadrs has it (see [`SketchTool::implemented`]). Mirror has no key in Onshape; M is Trim
    /// and X is Extend.
    pub fn from_key(key: KeyCode, shift: bool) -> Option<Self> {
        Self::from_key_any(key, shift).filter(|t| t.implemented())
    }

    /// Onshape's key for a tool, whether or not cadrs has the tool.
    pub fn from_key_any(key: KeyCode, shift: bool) -> Option<Self> {
        Some(match (key, shift) {
            (KeyCode::KeyL, false) => SketchTool::Line,
            (KeyCode::KeyG, false) => SketchTool::CornerRectangle,
            (KeyCode::KeyR, false) => SketchTool::CenterRectangle,
            (KeyCode::KeyC, false) => SketchTool::Circle,
            (KeyCode::KeyA, false) => SketchTool::Arc,
            (KeyCode::KeyS, true) => SketchTool::Point,
            (KeyCode::KeyD, false) => SketchTool::Dimension,
            (KeyCode::KeyU, false) => SketchTool::Use,
            (KeyCode::KeyO, false) => SketchTool::Offset,
            (KeyCode::KeyM, false) => SketchTool::Trim,
            (KeyCode::KeyX, false) => SketchTool::Extend,
            (KeyCode::KeyF, true) => SketchTool::Fillet,
            // Constraints (`reference/onshape/constraints.md`).
            (KeyCode::KeyI, false) => SketchTool::Constrain(ConstraintKind::Coincident),
            (KeyCode::KeyO, true) => SketchTool::Constrain(ConstraintKind::Concentric),
            (KeyCode::KeyB, false) => SketchTool::Constrain(ConstraintKind::Parallel),
            (KeyCode::KeyT, false) => SketchTool::Constrain(ConstraintKind::Tangent),
            (KeyCode::KeyH, false) => SketchTool::Constrain(ConstraintKind::Horizontal),
            (KeyCode::KeyV, false) => SketchTool::Constrain(ConstraintKind::Vertical),
            (KeyCode::KeyL, true) => SketchTool::Constrain(ConstraintKind::Perpendicular),
            (KeyCode::KeyE, false) => SketchTool::Constrain(ConstraintKind::Equal),
            (KeyCode::KeyM, true) => SketchTool::Constrain(ConstraintKind::Midpoint),
            (KeyCode::KeyK, true) => SketchTool::Constrain(ConstraintKind::Normal),
            (KeyCode::KeyQ, true) => SketchTool::Constrain(ConstraintKind::Symmetric),
            (KeyCode::KeyJ, true) => SketchTool::Constrain(ConstraintKind::Fix),
            (KeyCode::KeyG, true) => SketchTool::Constrain(ConstraintKind::Pierce),
            (KeyCode::KeyU, true) => SketchTool::Constrain(ConstraintKind::Curvature),
            _ => return None,
        })
    }
}

/// The active sketch tool and the construction toggle (Q).
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ActiveSketchTool {
    pub tool: SketchTool,
    pub construction: bool,
}

/// The sketch dialog's display options. Like Onshape, they are remembered between dialogs
/// (not saved with the feature); "Show expressions" resets whenever a dialog opens.
///
/// They only change what the edited sketch shows: nothing is solved again, and what they hide
/// still does its job (a hidden point still holds its constraints, a hidden region can still
/// be extruded).
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SketchViewSettings {
    pub show_constraints: bool,
    pub show_expressions: bool,
    /// Each dimension led by its name ("D2: 40"), as Configure ▸ lists it.
    pub show_names: bool,
    pub show_errors: bool,
    /// The point markers (#797). Off, a point still shows while it is hovered, selected or
    /// picked by a tool, so it can still be found and picked; so do the points of what is
    /// selected (a curve, text, dimension, constraint or pattern), and a Bézier curve's control
    /// points (with its handles).
    pub show_points: bool,
    /// The grey shading of the closed regions (#797). Off, a dimension value knocks out the
    /// plane under it instead of the shading.
    pub show_regions: bool,
    /// Curvature combs on the sketch's curves ([`crate::sketch_combs`]).
    pub show_combs: bool,
}

impl Default for SketchViewSettings {
    fn default() -> Self {
        Self {
            show_constraints: true,
            show_expressions: false,
            show_names: false,
            show_errors: true,
            show_points: true,
            show_regions: true,
            show_combs: false,
        }
    }
}

impl SketchViewSettings {
    /// After a drawing is inserted into the edited sketch: the constraint glyphs and the point
    /// markers off, since every shared corner of an imported drawing has one of each.
    pub fn declutter_for_drawing(&mut self) {
        self.show_constraints = false;
        self.show_points = false;
    }
}

/// Thin lines for the sketch-plane rectangle.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct SketchPlaneGizmos;

/// The rectangle around a part's face used as the sketch plane: it lies on the part, so it is
/// pulled toward the camera like the part edges.
#[derive(Default, Reflect, GizmoConfigGroup)]
pub struct FacePlaneGizmos;

fn configure_gizmos(mut store: ResMut<GizmoConfigStore>) {
    let (config, _) = store.config_mut::<SketchPlaneGizmos>();
    config.line.width = 1.2;
    let (config, _) = store.config_mut::<FacePlaneGizmos>();
    config.line.width = 1.2;
    config.depth_bias = -4e-5;
}

/// The sketch dialog.
#[derive(Component)]
struct SketchDialog;

/// The "Sketch plane" selection field.
#[derive(Component)]
struct PlaneField;

/// The plane field's mate connector button.
#[derive(Component)]
struct ConnectorButton;

/// The "Select a sketch plane" toast.
#[derive(Component)]
struct PlanePrompt;

/// The label on the sketch-plane rectangle ("Sketch 1").
#[derive(Component)]
struct SketchPlaneLabel;

#[derive(Component)]
struct SketchPlaneLabelInner;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum SketchOption {
    DisableImprinting,
    ShowConstraints,
    ShowExpressions,
    ShowNames,
    ShowErrors,
    ShowPoints,
    ShowRegions,
    ShowCombs,
}

/// A button of the sketch toolbar: disabled until the sketch has a plane (and always, for a
/// tool cadrs does not have yet).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SketchToolButton {
    Tool(SketchTool),
    Construction,
    /// Shown for parity; not available yet (always disabled).
    Other(&'static str),
    /// P3I.6: Insert DXF or DWG (`crate::sketch_dxf`).
    InsertDxf,
}

impl SketchToolButton {
    /// True if the button does something (once the sketch has a plane).
    pub fn implemented(self) -> bool {
        match self {
            SketchToolButton::Tool(t) => t.implemented(),
            SketchToolButton::Construction => true,
            SketchToolButton::Other(_) => false,
            SketchToolButton::InsertDxf => true,
        }
    }
}

/// The half-extents of a new sketch's plane rectangle: the default planes' square
/// ([`fit_sketch_plane`] then follows what is drawn).
fn plane_extent(_world: &World) -> Vec2 {
    Vec2::splat(crate::viewport::PLANE_HALF)
}

/// How much larger than what is drawn the sketch plane's rectangle is, once it outgrows its
/// default.
const PLANE_MARGIN: f32 = 1.25;

/// The sketch plane's rectangle (centre, half-extents) from its default (the default planes'
/// 100 mm square about the sketch origin, or a face's outline) and the bounds of what is drawn
/// (min, max): the default while what is drawn fits in it; else centred on what is drawn and
/// [`PLANE_MARGIN`] times its size, never smaller than the default planes' square.
pub fn plane_rect(default: (Vec2, Vec2), contents: Option<(Vec2, Vec2)>) -> (Vec2, Vec2) {
    let (c, h) = default;
    match contents {
        Some((lo, hi)) if lo.cmplt(c - h).any() || hi.cmpgt(c + h).any() => (
            (lo + hi) * 0.5,
            ((hi - lo) * 0.5 * PLANE_MARGIN).max(Vec2::splat(crate::viewport::PLANE_HALF)),
        ),
        _ => default,
    }
}

/// The bounds (min, max) of a sketch's geometry, in its coordinates: its points (ends,
/// centres, control points) and the reach of its circles, arcs and ellipses.
pub fn contents_bounds(g: &cadrs_sketch::Sketch) -> Option<(Vec2, Vec2)> {
    use cadrs_sketch::CurveKind as K;
    let v = |p: cadrs_sketch::Vec2| Vec2::new(p.x as f32, p.y as f32);
    let mut b: Option<(Vec2, Vec2)> = None;
    let mut add = |lo: Vec2, hi: Vec2| {
        b = Some(b.map_or((lo, hi), |(a, z)| (a.min(lo), z.max(hi))));
    };
    for p in g.points.values() {
        add(v(p.pos), v(p.pos));
    }
    for c in g.curves.values() {
        let (center, r) = match c.kind {
            K::Circle { center, radius } => (center, radius),
            K::Arc { center, start, .. } => (center, (g.pos(start) - g.pos(center)).length()),
            K::Ellipse { center, major, .. } | K::EllipseArc { center, major, .. } => {
                (center, (g.pos(major) - g.pos(center)).length())
            }
            K::EllipseOffset {
                center,
                major,
                distance,
                ..
            } => (
                center,
                (g.pos(major) - g.pos(center)).length() + distance.max(0.0),
            ),
            _ => continue,
        };
        let c = v(g.pos(center));
        let r = Vec2::splat(r as f32);
        add(c - r, c + r);
    }
    b
}

// ---------------------------------------------------------------------------------------------
// Lifecycle

/// Starts a new sketch in the active Part Studio (the Sketch button and Shift+S).
pub fn begin_sketch(world: &mut World) {
    if world.contains_resource::<SketchSession>()
        || world.contains_resource::<crate::extrude::ExtrudeSession>()
    {
        return;
    }
    // A selected plane, or a selected planar face (sketch on face), becomes the sketch plane.
    let mut selection = world.resource::<Selection>().clone();
    // (In VR each pull adds to what is selected: the last one is what is meant, as it is for
    // the shelf's Edit and Delete.)
    if crate::in_vr(world) {
        selection.0 = selection.0.last().copied().into_iter().collect();
    }
    let face_plane = selection.face().and_then(|(f, tag)| {
        let doc = world.get_resource::<ActiveDocument>()?;
        let el = doc.active_element()?;
        crate::parts::face_plane_of(&doc.doc, el, f.feature, tag)
    });
    // Or a selected Plane feature (P3.7).
    let feature_plane = selection.feature().and_then(|f| {
        let el = world.get_resource::<ActiveDocument>()?.active_element()?;
        cadrs_core::parts::plane_feature_ref(&el.active_part_features(), f)
    });
    let plane = selection
        .plane()
        .map(PlaneKind::plane_ref)
        .or(face_plane)
        .or(feature_plane);
    begin_sketch_on(world, plane);
}

/// Starts a new sketch on `plane` (P3I.6: also the flat pattern's New sketch).
pub fn begin_sketch_on(world: &mut World, plane: Option<PlaneRef>) {
    if world.contains_resource::<SketchSession>()
        || world.contains_resource::<crate::extrude::ExtrudeSession>()
    {
        return;
    }
    let extent = plane_extent(world);
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    let Some(element) = doc.active_element().filter(|e| e.is_studio()).map(|e| e.id) else {
        return;
    };
    let feature = FeatureId::new();
    let mark = doc.history.undo_len();
    if let Err(e) = doc.execute(&AddSketch {
        element,
        feature,
        plane,
    }) {
        warn!("cannot insert a sketch: {e}");
        return;
    }
    start_session(
        world,
        element,
        feature,
        true,
        mark,
        None,
        plane.is_none(),
        extent,
    );
}

/// Opens an existing sketch for editing (double-click in the feature list, or Edit).
pub fn edit_sketch(world: &mut World, feature: FeatureId) {
    if let Some(s) = world.get_resource::<SketchSession>() {
        if s.feature == feature {
            return;
        }
        finish_session(world);
    }
    let extent = plane_extent(world);
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    let Some(el) = doc.active_element() else {
        return;
    };
    let element = el.id;
    let Some(before) = el
        .feature(feature)
        .filter(|f| f.sketch().is_some())
        .cloned()
    else {
        return;
    };
    let waiting = before.sketch().is_some_and(|s| s.plane.is_none());
    // Steps undone before the edit cannot be redone inside it.
    let mark = doc.history.undo_len();
    doc.discard_since(mark);
    start_session(
        world,
        element,
        feature,
        false,
        mark,
        Some(before),
        waiting,
        extent,
    );
}

#[allow(clippy::too_many_arguments)]
fn start_session(
    world: &mut World,
    element: ElementId,
    feature: FeatureId,
    is_new: bool,
    mark: usize,
    before: Option<Feature>,
    waiting: bool,
    extent: Vec2,
) {
    world.resource_mut::<Selection>().0.clear();
    world.insert_resource(SketchSession {
        element,
        feature,
        is_new,
        mark,
        before,
        waiting_for_plane: waiting,
        plane_extent: extent,
        plane_center: Vec2::ZERO,
        prompted: false,
        show_final: false,
        connector_pick: false,
        made_connectors: Vec::new(),
        replaced_plane: None,
    });
    *world.resource_mut::<ActiveSketchTool>() = ActiveSketchTool::default();
    world.resource_mut::<SketchViewSettings>().show_expressions = false;
    world
        .resource_mut::<NextState<PartStudioMode>>()
        .set(PartStudioMode::Sketching);
    cadrs_ui::close_toasts(world);
    if !waiting {
        turn_to_sketch_plane(world);
    }
}

/// Unless *View normal to the sketch plane* is off (`Preferences::sketch_view_normal`, issues
/// #265, #673): the view turns normal to the sketch plane, as `N` does. Called once a sketch has
/// its plane: a new sketch started on one or given one, and a sketch opened for editing.
fn turn_to_sketch_plane(world: &mut World) {
    let on = world
        .get_resource::<crate::preferences_ui::LocalPreferences>()
        .is_some_and(|p| p.0.sketch_view_normal);
    if on && world.contains_resource::<ViewportView>() {
        crate::viewport::normal_to_sketch(world);
    }
}

fn feature_name(world: &World, s: &SketchSession) -> String {
    world
        .get_resource::<ActiveDocument>()
        .and_then(|d| {
            d.doc
                .element(s.element)?
                .feature(s.feature)
                .map(|f| f.name.clone())
        })
        .unwrap_or_else(|| "Sketch".into())
}

/// ✓ / Enter: keeps the sketch. Does nothing while it has no plane.
pub fn accept_sketch(world: &mut World) {
    if !keep_typed(world) {
        return;
    }
    let Some(s) = world.get_resource::<SketchSession>().cloned() else {
        return;
    };
    let name = feature_name(world, &s);
    let valid = world.get_resource::<ActiveDocument>().is_some_and(|doc| {
        doc.doc
            .element(s.element)
            .and_then(|e| e.feature(s.feature))
            .is_some_and(|f| f.is_valid())
    });
    if !valid {
        return;
    }
    // A sketch pattern dialog left open: the part edges it used go first, while they are
    // still the last undo steps.
    crate::sketch_pattern::abandon(world);
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    let label = if s.is_new {
        format!("Insert {name}")
    } else {
        format!("Edit {name}")
    };
    doc.squash_element_since(s.mark, s.element, label);
    end_session(world);
    // The closed sketch stays selected, so Extrude, Revolve and the other part tools take it.
    // (In VR not one a feature is made of already: there is nothing to do with it next, and its
    // plane's outline would stand over the part.)
    let used = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.doc.element(s.element))
        .is_some_and(|el| {
            el.features()
                .iter()
                .any(|f| f.parents().contains(&s.feature))
        });
    if used && crate::in_vr(world) {
        return;
    }
    if let Some(mut selection) = world.get_resource_mut::<Selection>() {
        selection.0 = vec![Pick::Feature(s.feature)];
    }
}

/// Whatever is typed in the sketch and not taken yet is taken: a dimension's open value and the
/// sizes of the shape being drawn. False when one can't be: it has been said why, and the user
/// stays with it.
pub(crate) fn keep_typed(world: &mut World) -> bool {
    use crate::sketch_typed::{Ended, end_shape};
    !world.contains_resource::<SketchSession>()
        || (crate::sketch_dimension::keep_open_value(world) && end_shape(world) != Ended::Refused)
}

/// ✕ / Esc: removes a new sketch or reverts an edit, as an undoable step.
pub fn cancel_sketch(world: &mut World) {
    // A sketch pattern dialog left open: the part edges it used go first, while they are
    // still the last undo steps.
    crate::sketch_pattern::abandon(world);
    let Some(s) = world.get_resource::<SketchSession>().cloned() else {
        return;
    };
    let name = feature_name(world, &s);
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    let current = doc
        .doc
        .element(s.element)
        .and_then(|e| e.feature(s.feature))
        .cloned();
    let label = format!("Cancel {name}");
    let mut restorable = false;
    match (&current, s.is_new) {
        (Some(f), true)
            if f.sketch()
                .is_some_and(|k| k.plane.is_none() && k.geometry.is_empty()) =>
        {
            // Nothing worth keeping: forget the sketch entirely (only its own steps: a
            // rename made while the dialog was open stays).
            doc.discard_element_since(s.mark, s.element);
        }
        (Some(_), true) => {
            doc.squash_element_since(s.mark, s.element, format!("Insert {name}"));
            restorable = doc
                .execute(&DeleteFeature {
                    element: s.element,
                    feature: s.feature,
                    label,
                })
                .is_ok();
        }
        (Some(f), false) => {
            doc.squash_element_since(s.mark, s.element, format!("Edit {name}"));
            if let Some(before) = s.before.clone()
                && *f != before
            {
                restorable = doc
                    .execute(&ReplaceFeature {
                        element: s.element,
                        feature: before,
                        label,
                    })
                    .is_ok();
            }
        }
        (None, _) => {
            doc.squash_element_since(s.mark, s.element, format!("Edit {name}"));
        }
    }
    // The mate connectors its picks made go with it (#616), in the cancel's own undo step.
    let cancelled = doc.history.undo_len();
    drop_unused_connectors(world);
    if restorable
        && let Some(mut doc) = world.get_resource_mut::<ActiveDocument>()
        && doc.history.undo_len() > cancelled
    {
        doc.squash_element_since(cancelled - 1, s.element, format!("Cancel {name}"));
    }
    end_session(world);
    if restorable {
        cancelled_toast(world, name, s.feature);
    }
}

/// Accepts the sketch if it is valid, otherwise cancels it (switching tabs, leaving the
/// document, editing another sketch).
pub fn finish_session(world: &mut World) {
    // (What can't be kept doesn't hold the sketch: it was left by going elsewhere.)
    if !keep_typed(world) {
        crate::sketch_tools::drop_shape(world);
        crate::sketch_dimension::drop_open_value(world);
    }
    accept_sketch(world);
    if world.contains_resource::<SketchSession>() {
        cancel_sketch(world);
    }
    // Only an accept the user asked for leaves the sketch selected.
    if let Some(mut selection) = world.get_resource_mut::<Selection>() {
        selection.0.clear();
    }
}

fn end_session(world: &mut World) {
    world.remove_resource::<SketchSession>();
    *world.resource_mut::<ActiveSketchTool>() = ActiveSketchTool::default();
    if let Some(mut next) = world.get_resource_mut::<NextState<PartStudioMode>>() {
        next.set(PartStudioMode::Modeling);
    }
    close_prompt(world);
}

fn close_prompt(world: &mut World) {
    let mut q = world.query_filtered::<Entity, With<PlanePrompt>>();
    let prompts: Vec<Entity> = q.iter(world).collect();
    for e in prompts {
        world.entity_mut(e).despawn();
    }
}

/// How long the "… has been cancelled. Restore" toast stays: Onshape offers Restore for about
/// 10–15 seconds (S2.2).
pub const RESTORE_TOAST_SECONDS: f32 = 12.0;

/// "Sketch 1 has been cancelled. Restore": Restore undoes the cancel and reopens the sketch.
fn cancelled_toast(world: &mut World, name: String, feature: FeatureId) {
    let theme = world.resource::<Theme>().clone();
    let mut commands = world.commands();
    let toast = cadrs_ui::show_toast_for(
        &mut commands,
        &theme,
        tr_with("sketch-cancelled", &[("name", &name)]),
        RESTORE_TOAST_SECONDS,
    );
    let restore = toast_action(
        &mut commands,
        &theme,
        toast,
        "toast-restore",
        tr("common-restore"),
    );
    commands
        .entity(restore)
        .insert(observe(move |_: On<Activate>, mut commands: Commands| {
            commands.queue(move |world: &mut World| {
                cadrs_ui::close_toasts(world);
                if let Some(mut d) = world.get_resource_mut::<ActiveDocument>() {
                    d.undo();
                }
                edit_sketch(world, feature);
            });
        }));
    world.flush();
}

/// The sketch plane's rectangle follows what is drawn ([`plane_rect`]): 100 mm square about the
/// sketch origin (as the default planes), or a face's outline 10% larger; once what is drawn
/// reaches past that, centred on it and a quarter larger.
fn fit_sketch_plane(
    doc: Option<Res<ActiveDocument>>,
    session: Option<ResMut<SketchSession>>,
    parts: Option<Res<crate::parts::PartCache>>,
) {
    let Some(mut s) = session else { return };
    let Some(plane) = doc.as_deref().and_then(|d| {
        d.doc
            .element(s.element)?
            .feature(s.feature)?
            .sketch()?
            .plane
    }) else {
        return;
    };
    let default = match plane.face() {
        Some(face) => {
            let f = plane.frame();
            let (u, v, o) = (to_vec3(f.u), to_vec3(f.v), to_vec3(f.origin));
            match parts.as_deref().and_then(|p| face_bounds(p, face, u, v, o)) {
                Some(r) => (r.center(), r.half_size() * 1.1),
                None => (Vec2::ZERO, Vec2::splat(crate::viewport::PLANE_HALF)),
            }
        }
        None => (Vec2::ZERO, Vec2::splat(crate::viewport::PLANE_HALF)),
    };
    let contents =
        crate::sketch_tools::session_sketch(Some(&s), doc.as_deref()).and_then(contents_bounds);
    let (c, h) = plane_rect(default, contents);
    if s.plane_center != c || s.plane_extent != h {
        s.plane_center = c;
        s.plane_extent = h;
    }
}

/// How much of the viewport [`follow_sketch`] fills with a sketch that shrank: less than zoom to
/// fit, for room to go on drawing and for the dimensions beside it.
const FOLLOW_FILL: f32 = 0.6;

/// A sketch drawn smaller than this (px, its longer side) is too small to work on.
const FOLLOW_MIN_PX: f32 = 24.0;

/// What [`follow_sketch`] last saw of the sketch being edited.
#[derive(Default)]
struct Followed {
    feature: Option<FeatureId>,
    bounds: Option<(Vec2, Vec2)>,
    /// How many points and curves it had.
    count: usize,
    /// All of it was in the viewport.
    inside: bool,
    /// It was at least [`FOLLOW_MIN_PX`] across.
    large: bool,
}

/// Whether the points are all drawn in a viewport of half-size `half`, and whether they span
/// [`FOLLOW_MIN_PX`].
fn sketch_in_view(view: &crate::camera::ViewState, corners: &[Vec3], half: Vec2) -> (bool, bool) {
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in corners {
        let q = view.project(*p);
        lo = lo.min(q);
        hi = hi.max(q);
    }
    (
        lo.cmpge(-half).all() && hi.cmple(half).all(),
        (hi - lo).max_element() >= FOLLOW_MIN_PX,
    )
}

/// Issue #557: a change to the sketch that takes it out of the view zooms to fit, as F does, and
/// one that shrinks it to a speck (a typed dimension, mostly) zooms in on the sketch. A sketch
/// that was already out of view or that small is left alone (someone chose that view), and so
/// is one that only lost geometry (an undo, a delete).
fn follow_sketch(
    mut commands: Commands,
    doc: Option<Res<ActiveDocument>>,
    session: Option<Res<SketchSession>>,
    rect: Res<ViewportRect>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    mut view: ResMut<ViewportView>,
    mut seen: Local<Followed>,
    #[cfg(not(target_arch = "wasm32"))] board: Option<Res<crate::xr::board::Board>>,
) {
    // (VR's drafting board fits what is on it itself.)
    #[cfg(not(target_arch = "wasm32"))]
    if board.is_some_and(|b| b.shown()) {
        *seen = Followed::default();
        return;
    }
    // A drag is judged when it ends, so the view never moves under a held pointer.
    if mouse.is_some_and(|m| m.get_pressed().len() > 0) {
        return;
    }
    let sketch = session.as_deref().and_then(|s| {
        let g = doc.as_deref()?.doc.element(s.element)?.feature(s.feature)?;
        Some((s.feature, g.sketch()?))
    });
    let Some((feature, sketch, plane)) = sketch.and_then(|(f, s)| Some((f, s, s.plane?))) else {
        *seen = Followed::default();
        return;
    };
    let f = plane.frame();
    let (u, v, o) = (to_vec3(f.u), to_vec3(f.v), to_vec3(f.origin));
    let bounds = contents_bounds(&sketch.geometry);
    let corners: Vec<Vec3> = bounds.map_or(Vec::new(), |(lo, hi)| {
        [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)]
            .map(|p| o + u * p.x + v * p.y)
            .to_vec()
    });
    let size = rect.0.size();
    let (mut inside, mut large) = match bounds {
        Some(_) => sketch_in_view(&view.target(), &corners, size / 2.0),
        None => (true, false),
    };
    let count = sketch.geometry.points.len() + sketch.geometry.curves.len();
    let changed = seen.feature == Some(feature) && seen.bounds != bounds && count >= seen.count;
    // (A lone point has no size to fit.)
    let sized = bounds.is_some_and(|(lo, hi)| (hi - lo).max_element() > 1e-6);
    if changed && sized && seen.inside && !inside {
        commands.queue(crate::viewport::zoom_to_fit);
        (inside, large) = (true, true);
    } else if changed && sized && seen.large && !large {
        let to = view.target().fitted(&corners, size, FOLLOW_FILL);
        view.animate_to(to);
        (inside, large) = (true, true);
    }
    *seen = Followed {
        feature: Some(feature),
        bounds,
        count,
        inside,
        large,
    };
}

fn set_plane(world: &mut World, plane: Option<PlaneRef>) {
    let Some(s) = world.get_resource::<SketchSession>().cloned() else {
        return;
    };
    let extent = plane_extent(world);
    let step = SetSketchPlane {
        element: s.element,
        feature: s.feature,
        plane,
    };
    let mut mark = 0;
    if let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() {
        mark = doc.history.undo_len();
        let _ = doc.execute(&step);
        // Choosing the plane is an undo step of its own (undo is enabled right after it, as in
        // Onshape's `screens/08`); undoing it waits for a plane again.
    }
    let mut session = world.resource_mut::<SketchSession>();
    session.waiting_for_plane = plane.is_none();
    session.prompted = false;
    if plane.is_some() {
        session.connector_pick = false;
        session.replaced_plane = None;
        session.plane_extent = extent;
        session.plane_center = Vec2::ZERO;
        drop_replaced_connectors(world, mark, step.label());
        close_prompt(world);
        turn_to_sketch_plane(world);
    }
}

// ---------------------------------------------------------------------------------------------
// Input

/// Set by Shift+Enter: start a new sketch as soon as the accepted one has closed.
#[derive(Resource)]
struct RepeatSketch;

fn repeat_sketch(repeat: Option<Res<RepeatSketch>>, mut commands: Commands) {
    if repeat.is_some() {
        commands.remove_resource::<RepeatSketch>();
        commands.queue(begin_sketch);
    }
}

/// Set by Shift+E in a sketch: what the extrude that follows the accepted sketch takes.
#[derive(Resource)]
struct ExtrudeAccepted {
    element: ElementId,
    pre: Option<crate::extrude::Preselected>,
}

/// Shift+E while sketching (#663): accepts the sketch and starts an extrude of its selected
/// regions, or of the whole sketch with none selected.
pub fn accept_and_extrude(world: &mut World) {
    let Some(s) = world.get_resource::<SketchSession>().cloned() else {
        return;
    };
    let shapes = crate::sketch_tools::shape_count(world);
    if !keep_typed(world) {
        return;
    }
    // (The regions selected are those of the sketch before the shape just placed.)
    let added = crate::sketch_tools::shape_count(world) != shapes;
    let mut picks: Vec<Pick> = world
        .get_resource::<crate::region_select::SelectedRegions>()
        .map(|r| {
            r.0.iter()
                .filter(|(f, _)| *f == s.feature)
                .map(|(f, i)| Pick::Region(*f, *i as u32))
                .collect()
        })
        .unwrap_or_default();
    if added {
        picks.clear();
    }
    if picks.is_empty() {
        picks.push(Pick::Feature(s.feature));
    }
    let pre = crate::extrude::preselected(world, &picks);
    accept_sketch(world);
    if !world.contains_resource::<SketchSession>() {
        // The mode change lands next frame; begin once it has.
        world.insert_resource(ExtrudeAccepted {
            element: s.element,
            pre,
        });
    }
}

fn extrude_accepted(pending: Option<Res<ExtrudeAccepted>>, mut commands: Commands) {
    if pending.is_some() {
        commands.queue(|world: &mut World| {
            if let Some(a) = world.remove_resource::<ExtrudeAccepted>()
                && !world.contains_resource::<crate::extrude::ExtrudeSession>()
            {
                crate::extrude::begin_extrude_of(world, a.element, a.pre);
            }
        });
    }
}

/// Modeling mode: Shift+S starts a sketch; Esc clears the selection; Delete / Backspace delete
/// the selected features (sketches), as one undo step, or else the selected parts.
#[allow(clippy::too_many_arguments)]
fn modeling_keys(
    mut keys_in: MessageReader<KeyboardInput>,
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    q_fields: Query<(), With<cadrs_ui::KeyboardField>>,
    q_dialogs: Query<(), With<cadrs_ui::DialogRoot>>,
    q_menus: Query<(), With<cadrs_ui::menu::MenuDismissLayer>>,
    kind: Res<crate::viewport::ActiveKind>,
    mut selection: ResMut<Selection>,
    extrude: Option<Res<crate::extrude::ExtrudeSession>>,
    mut commands: Commands,
) {
    let typing = focus.get().is_some_and(|e| q_fields.contains(e));
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    for k in keys_in.read() {
        if k.state != ButtonState::Pressed
            || typing
            || ctrl
            || !q_dialogs.is_empty()
            || !q_menus.is_empty()
            // The Extrude dialog owns Enter and Esc (see `crate::extrude`).
            || extrude.is_some()
        {
            continue;
        }
        let part_studio = *kind == crate::viewport::ActiveKind::PartStudio;
        match k.shortcut_code() {
            KeyCode::KeyS if shift && kind.is_studio() => commands.queue(begin_sketch),
            KeyCode::Escape if !selection.0.is_empty() => selection.0.clear(),
            KeyCode::Delete | KeyCode::Backspace if part_studio => {
                let features: Vec<FeatureId> = selection
                    .0
                    .iter()
                    .filter_map(|p| match p {
                        Pick::Feature(f) => Some(*f),
                        _ => None,
                    })
                    .collect();
                if !features.is_empty() {
                    selection.0.retain(|p| !matches!(p, Pick::Feature(_)));
                    commands.queue(move |world: &mut World| delete_features(world, &features));
                } else {
                    // Selected parts (the Parts list, or the view): a Delete part feature, as
                    // their menu's Delete… makes.
                    let parts: Vec<_> = selection
                        .0
                        .iter()
                        .filter_map(|p| match p {
                            Pick::Part(id) => Some(*id),
                            _ => None,
                        })
                        .collect();
                    if !parts.is_empty() {
                        commands.queue(move |world: &mut World| {
                            crate::parts_list::delete_parts(world, parts)
                        });
                    }
                }
            }
            _ => {}
        }
    }
}

/// Deletes features of the active Part Studio as one undo step ("Delete Sketch 1", or
/// "Delete 2 features").
pub fn delete_features(world: &mut World, features: &[FeatureId]) {
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return;
    };
    let Some(el) = doc.active_element() else {
        return;
    };
    let element = el.id;
    let names: Vec<String> = features
        .iter()
        .filter_map(|f| el.feature(*f).map(|f| f.name.clone()))
        .collect();
    let label = match names.as_slice() {
        [one] => format!("Delete {one}"),
        many => format!("Delete {} features", many.len()),
    };
    let mark = doc.history.undo_len();
    for f in features {
        let _ = doc.execute(&DeleteFeature {
            element,
            feature: *f,
            label: label.clone(),
        });
    }
    doc.squash_since(mark, label);
}

/// Sketching: Enter accepts; Shift+E accepts and extrudes; Esc leaves the active tool, then clears the selection (it never
/// cancels the sketch); tool shortcuts.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn sketch_keys(
    mut keys_in: MessageReader<KeyboardInput>,
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    q_fields: Query<(), With<cadrs_ui::KeyboardField>>,
    q_dialogs: Query<(), With<cadrs_ui::DialogRoot>>,
    q_menus: Query<(), With<cadrs_ui::menu::MenuDismissLayer>>,
    session: Option<Res<SketchSession>>,
    mut tool: ResMut<ActiveSketchTool>,
    mut draw: ResMut<crate::sketch_tools::SketchDraw>,
    mut selection: ResMut<crate::sketch_tools::SketchSelection>,
    flow: Res<crate::sketch_tools::QuickDimFlow>,
    frame: Res<bevy::diagnostic::FrameCount>,
    mut dim: ResMut<crate::sketch_dimension::DimensionTool>,
    mut regions: ResMut<crate::region_select::SketchRegionSelection>,
    (text, search, mut commands): (
        Res<crate::sketch_text::TextEditing>,
        Res<crate::search_tools::SearchClosedFrame>,
        Commands,
    ),
) {
    use crate::sketch_tools::DrawState;
    // The key that closed Search tools (this frame or the last: its launch is queued) isn't
    // the sketch's (P3.11).
    if flow.consumed(&frame) || search.0.is_some_and(|f| frame.0.saturating_sub(f) <= 1) {
        keys_in.clear();
        return;
    }
    let typing = focus.get().is_some_and(|e| q_fields.contains(e));
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    // Alt+C is Search tools (P3.9), not the Circle tool.
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let has_plane = session.as_ref().is_some_and(|s| !s.waiting_for_plane);
    for k in keys_in.read() {
        if k.state != ButtonState::Pressed
            || typing
            || ctrl
            || alt
            || !q_dialogs.is_empty()
            || !q_menus.is_empty()
        {
            continue;
        }
        // The Text dialog takes Enter and Esc while it is open (S16.1), and the one that closed
        // it.
        if text.closed_frame == Some(frame.0) {
            continue;
        }
        if text.open.is_some() {
            match k.shortcut_code() {
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    commands.queue(crate::sketch_text::accept_open)
                }
                KeyCode::Escape => commands.queue(crate::sketch_text::close_dialog),
                _ => {}
            }
            continue;
        }
        match k.shortcut_code() {
            // Shift+Enter accepts and starts the next sketch ("accept and repeat").
            KeyCode::Enter | KeyCode::NumpadEnter if shift => {
                commands.queue(|world: &mut World| {
                    accept_sketch(world);
                    if !world.contains_resource::<SketchSession>() {
                        // A selected sketch would be taken as the next sketch's plane.
                        world.resource_mut::<Selection>().0.clear();
                        // The mode change lands next frame; begin once it has.
                        world.insert_resource(RepeatSketch);
                    }
                })
            }
            KeyCode::KeyE if shift => commands.queue(accept_and_extrude),
            // Enter or Esc ends a spline being drawn (it keeps its points).
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape
                if matches!(draw.state, DrawState::Spline { .. }) =>
            {
                commands.queue(crate::sketch_tools::finish_spline_world)
            }
            // Enter places a Bézier curve's end at its last point (Esc drops it, as Onshape's
            // "Escape bezier" does).
            KeyCode::Enter | KeyCode::NumpadEnter
                if matches!(draw.state, DrawState::Bezier { .. }) =>
            {
                commands.queue(crate::sketch_tools::finish_spline_world)
            }
            // Enter ends the Mirror tool rather than the sketch.
            KeyCode::Enter | KeyCode::NumpadEnter if tool.tool == SketchTool::Mirror => {
                tool.tool = SketchTool::Select
            }
            KeyCode::Enter | KeyCode::NumpadEnter => commands.queue(accept_sketch),
            KeyCode::Escape => {
                // Esc ends what the tool is drawing (a line chain), then leaves the tool, then
                // clears the selection. A drag in progress is undone. It never leaves the
                // sketch: Esc pressed once too often would throw the sketch away, so only the
                // dialog's ✕ cancels it (and ✓ or Enter accepts it).
                if let Some(d) = draw.drag.take() {
                    let base = d.base;
                    commands.queue(move |world: &mut World| {
                        crate::sketch_constrain::drag_cancel(world, base)
                    });
                } else if draw.state != DrawState::Idle {
                    draw.state = DrawState::Idle;
                    // The chain's length box goes with it.
                    commands.queue(crate::sketch_tools::close_passive_quick_dim);
                } else if !dim.picks.is_empty() {
                    // The Dimension tool drops its picks first.
                    dim.picks.clear();
                    dim.preview = None;
                } else if tool.tool != SketchTool::Select {
                    tool.tool = SketchTool::Select;
                } else if !selection.0.is_empty() || !regions.0.is_empty() {
                    selection.0.clear();
                    regions.0.clear();
                }
            }
            code if has_plane => {
                if let Some(t) = SketchTool::from_key(code, shift) {
                    tool.tool = if tool.tool == t {
                        SketchTool::Select
                    } else {
                        t
                    };
                }
            }
            _ => {}
        }
    }
}

/// Sketching: a picked plane (viewport or feature list) goes into the waiting plane field.
fn sketch_picks(
    mut picks: MessageReader<PickRequest>,
    session: Option<Res<SketchSession>>,
    mut commands: Commands,
) {
    let waiting = session.as_ref().is_some_and(|s| s.waiting_for_plane);
    for p in picks.read() {
        if let (true, Some(pick)) = (waiting, p.0) {
            commands.queue(move |world: &mut World| pick_plane(world, pick));
        }
    }
}

/// Puts the waiting sketch on what `pick` stands for: with the mate connector button on a
/// connector (#616), else (or when the pick has none) the plane itself.
fn pick_plane(world: &mut World, pick: Pick) {
    let connector = world
        .get_resource::<SketchSession>()
        .is_some_and(|s| s.waiting_for_plane && s.connector_pick);
    if connector && set_connector_plane(world, pick) {
        return;
    }
    if let Some(plane) = plane_of_pick(world, pick) {
        set_plane(world, Some(plane));
    }
}

/// The plane `pick` is: a default plane, a Plane feature (P3.7, PS12.3), a Mate connector
/// feature's XY plane (#616) or a part's flat face.
fn plane_of_pick(world: &mut World, pick: Pick) -> Option<PlaneRef> {
    let doc = world.get_resource::<ActiveDocument>()?;
    let el = doc.active_element()?;
    match pick {
        Pick::Plane(k) => Some(k.plane_ref()),
        Pick::Feature(f) => {
            let features = el.active_part_features();
            if crate::pattern::is_connector(&features, f) {
                connector_plane(world, f)
            } else {
                cadrs_core::parts::plane_feature_ref(&features, f)
            }
        }
        Pick::Face(f, tag) => crate::parts::face_plane_of(&doc.doc, el, f.feature, tag),
        _ => None,
    }
}

/// The sketch plane on the Mate connector feature `connector`, with the frame the last rebuild
/// gave it (no rebuild is waited for); a toast instead for one that isn't above the sketch.
fn connector_plane(world: &mut World, connector: FeatureId) -> Option<PlaneRef> {
    let s = world.get_resource::<SketchSession>()?;
    let features = world
        .get_resource::<ActiveDocument>()?
        .doc
        .element(s.element)?
        .features();
    let at = |id: FeatureId| features.iter().position(|f| f.id == id);
    if at(connector)? > at(s.feature)? {
        connector_below_toast(world);
        return None;
    }
    let frame = *world
        .resource::<crate::parts::PartCache>()
        .connectors
        .get(&connector)?;
    Some(PlaneRef::Feature(cadrs_sketch::FeaturePlane::new(
        connector.0,
        frame,
    )))
}

/// Switching tabs finishes the sketch (accept if it can be, otherwise cancel).
fn end_session_on_tab_change(
    doc: Option<Res<ActiveDocument>>,
    session: Option<Res<SketchSession>>,
    mut commands: Commands,
) {
    let (Some(doc), Some(s)) = (doc, session) else {
        return;
    };
    if doc.active_element().map(|e| e.id) != Some(s.element) {
        commands.queue(finish_session);
    }
}

fn finish_on_exit(world: &mut World) {
    if world.contains_resource::<SketchSession>() {
        finish_session(world);
    }
    world.remove_resource::<SketchSession>();
}

fn on_accept(
    ev: On<FeatureDialogAccept>,
    q: Query<(), With<SketchDialog>>,
    mut commands: Commands,
) {
    if q.contains(ev.entity) {
        commands.queue(accept_sketch);
    }
}

fn on_cancel(
    ev: On<FeatureDialogCancel>,
    q: Query<(), With<SketchDialog>>,
    mut commands: Commands,
) {
    if q.contains(ev.entity) {
        commands.queue(cancel_sketch);
    }
}

fn on_plane_clear(
    ev: On<SelectionFieldClear>,
    q: Query<(), With<PlaneField>>,
    mut commands: Commands,
) {
    if q.contains(ev.entity) {
        commands.queue(|world: &mut World| set_plane(world, None));
    }
}

fn on_connector_button(
    ev: On<bevy::ui_widgets::Activate>,
    q: Query<(), With<ConnectorButton>>,
    mut commands: Commands,
) {
    if q.contains(ev.entity) {
        commands.queue(toggle_connector_pick);
    }
}

/// The sketch being edited lets go of its plane, to be given another.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub(crate) fn let_go_of_plane(world: &mut World) {
    set_plane(world, None);
}

/// Turns the mate connector button on or off. On, a sketch that has a plane lets go of it for the
/// connector picked next; off with nothing picked, it goes back on that plane.
pub fn toggle_connector_pick(world: &mut World) {
    let Some(s) = world.get_resource::<SketchSession>().cloned() else {
        return;
    };
    let on = !s.connector_pick;
    let mut replaced = None;
    if on && !s.waiting_for_plane {
        replaced = session_plane(Some(&s), world.get_resource::<ActiveDocument>()).map(|p| p.1);
        set_plane(world, None);
    } else if !on
        && s.waiting_for_plane
        && let Some(plane) = s.replaced_plane
    {
        set_plane(world, Some(plane));
    }
    if let Some(mut s) = world.get_resource_mut::<SketchSession>() {
        s.connector_pick = on;
        s.replaced_plane = replaced;
    }
}

/// The mate connector button shows pressed while the plane field takes a connector.
fn sync_connector_button(
    session: Option<Res<SketchSession>>,
    q: Query<(Entity, Has<cadrs_ui::Selected>), With<ConnectorButton>>,
    mut commands: Commands,
) {
    let on = session.is_some_and(|s| s.connector_pick && s.waiting_for_plane);
    for (e, selected) in &q {
        if on && !selected {
            commands.entity(e).try_insert(cadrs_ui::Selected);
        } else if !on && selected {
            commands.entity(e).try_remove::<cadrs_ui::Selected>();
        }
    }
}

/// Says that a connector for the sketch plane has to come above the sketch.
fn connector_below_toast(world: &mut World) {
    let theme = world.resource::<Theme>().clone();
    cadrs_ui::show_toast_for(
        &mut world.commands(),
        &theme,
        tr("sketch-connector-below"),
        RESTORE_TOAST_SECONDS,
    );
}

/// Puts the sketch on the mate connector `pick` stands for (#616): a Mate connector feature
/// clicked, else a new one above the sketch at the implicit connector of what was clicked.
/// False when the pick stands for no connector.
fn set_connector_plane(world: &mut World, pick: Pick) -> bool {
    let Some(s) = world.get_resource::<SketchSession>().cloned() else {
        return false;
    };
    let Some(features) = world
        .get_resource::<ActiveDocument>()
        .and_then(|d| d.doc.element(s.element))
        .map(|el| el.features().to_vec())
    else {
        return false;
    };
    let cache = world.resource::<crate::parts::PartCache>();
    let Some(connector) = crate::pattern::connector_of(&features, cache, pick) else {
        return false;
    };
    let extent = plane_extent(world);
    let mark = world.resource::<ActiveDocument>().history.undo_len();
    let (made, label) = match connector {
        cadrs_core::mate::ConnectorRef::Feature(f) => {
            let Some(plane) = connector_plane(world, f) else {
                return true;
            };
            let step = SetSketchPlane {
                element: s.element,
                feature: s.feature,
                plane: Some(plane),
            };
            if world
                .resource_mut::<ActiveDocument>()
                .execute(&step)
                .is_err()
            {
                return true;
            }
            (None, step.label())
        }
        cadrs_core::mate::ConnectorRef::Implicit(origin) => {
            // (Not the sketch's own points, nor a part made below it.)
            let at = features.iter().position(|f| f.id == s.feature);
            if connector
                .parent()
                .is_some_and(|f| features.iter().position(|x| x.id == f) >= at)
            {
                connector_below_toast(world);
                return true;
            }
            let cache = world.resource::<crate::parts::PartCache>();
            let Ok(frame) =
                cadrs_core::mate::origin_frame(&origin, &features, cache.parts.as_slice())
            else {
                return true;
            };
            let step = cadrs_core::commands::SketchOnConnector {
                element: s.element,
                sketch: s.feature,
                connector: FeatureId::new(),
                origin,
                frame,
            };
            if world
                .resource_mut::<ActiveDocument>()
                .execute(&step)
                .is_err()
            {
                return true;
            }
            (Some(step.connector), step.label())
        }
    };
    let mut session = world.resource_mut::<SketchSession>();
    session.made_connectors.extend(made);
    session.connector_pick = false;
    session.replaced_plane = None;
    session.waiting_for_plane = false;
    session.prompted = false;
    session.plane_extent = extent;
    session.plane_center = Vec2::ZERO;
    drop_replaced_connectors(world, mark, label);
    close_prompt(world);
    turn_to_sketch_plane(world);
    true
}

/// [`drop_unused_connectors`] after a change of plane, in that change's undo step (the steps
/// since `mark`): undoing it brings the connector and the sketch on it back together.
fn drop_replaced_connectors(world: &mut World, mark: usize, label: String) {
    let Some(element) = world.get_resource::<SketchSession>().map(|s| s.element) else {
        return;
    };
    if drop_unused_connectors(world)
        && let Some(mut doc) = world.get_resource_mut::<ActiveDocument>()
    {
        doc.squash_element_since(mark, element, label);
    }
}

/// Deletes the Mate connector features the session's picks made that nothing uses any more (the
/// sketch went to another connector or plane, or was cancelled); true if any went. Their ids
/// are kept: an undo brings one back.
fn drop_unused_connectors(world: &mut World) -> bool {
    let Some(s) = world.get_resource::<SketchSession>().cloned() else {
        return false;
    };
    let mut dropped = false;
    for c in s.made_connectors {
        let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
            break;
        };
        let Some(features) = doc.doc.element(s.element).map(|el| el.features()) else {
            break;
        };
        if features.iter().all(|f| f.id != c)
            || !cadrs_core::feature_list::children(features, c).is_empty()
        {
            continue;
        }
        dropped |= doc
            .execute(&DeleteFeature {
                element: s.element,
                feature: c,
                label: "Remove mate connector".into(),
            })
            .is_ok();
    }
    dropped
}

fn on_checkbox(
    ev: On<CheckboxChange>,
    q: Query<&SketchOption>,
    session: Option<Res<SketchSession>>,
    mut settings: ResMut<SketchViewSettings>,
    doc: Option<ResMut<ActiveDocument>>,
) {
    let Ok(option) = q.get(ev.entity) else {
        return;
    };
    match option {
        SketchOption::DisableImprinting => {
            if let (Some(s), Some(mut doc)) = (session, doc) {
                let _ = doc.execute(&SetSketchImprinting {
                    element: s.element,
                    feature: s.feature,
                    disable_imprinting: ev.checked,
                });
            }
        }
        SketchOption::ShowConstraints => settings.show_constraints = ev.checked,
        SketchOption::ShowExpressions => settings.show_expressions = ev.checked,
        SketchOption::ShowNames => settings.show_names = ev.checked,
        SketchOption::ShowErrors => settings.show_errors = ev.checked,
        SketchOption::ShowPoints => settings.show_points = ev.checked,
        SketchOption::ShowRegions => settings.show_regions = ev.checked,
        SketchOption::ShowCombs => settings.show_combs = ev.checked,
    }
}

/// The variants in a tool button's ▾ menu: (menu item name, tool, label, icon, shortcut).
/// `None` tools are shown disabled (not available yet).
type Variant = (
    &'static str,
    Option<SketchTool>,
    &'static str,
    &'static str,
    &'static str,
);

fn tool_variants(family: SketchTool) -> &'static [Variant] {
    match family {
        SketchTool::Line => &[
            (
                "sketch-variant-line",
                Some(SketchTool::Line),
                "sketch-tool-line",
                "line",
                "L",
            ),
            (
                "sketch-variant-midpoint-line",
                Some(SketchTool::MidpointLine),
                "sketch-tool-midpoint-line",
                "midpoint-line",
                "",
            ),
            (
                "sketch-variant-3-point-arc",
                Some(SketchTool::Arc),
                "sketch-tool-3-point-arc",
                "three-point-arc",
                "A",
            ),
            (
                "sketch-variant-tangent-arc",
                Some(SketchTool::TangentArc),
                "sketch-tool-tangent-arc",
                "tangent-arc",
                "",
            ),
            (
                "sketch-variant-center-arc",
                Some(SketchTool::CenterArc),
                "sketch-tool-center-arc",
                "center-arc",
                "",
            ),
        ],
        SketchTool::CornerRectangle => &[
            (
                "sketch-variant-corner-rectangle",
                Some(SketchTool::CornerRectangle),
                "sketch-tool-corner-rectangle",
                "corner-rectangle",
                "G",
            ),
            (
                "sketch-variant-center-rectangle",
                Some(SketchTool::CenterRectangle),
                "sketch-tool-center-rectangle",
                "center-rectangle",
                "R",
            ),
            (
                "sketch-variant-aligned-rectangle",
                Some(SketchTool::AlignedRectangle),
                "sketch-tool-aligned-rectangle",
                "aligned-rectangle",
                "",
            ),
        ],
        SketchTool::Circle => &[
            (
                "sketch-variant-center-circle",
                Some(SketchTool::Circle),
                "sketch-tool-center-circle",
                "center-circle",
                "C",
            ),
            (
                "sketch-variant-3-point-circle",
                Some(SketchTool::ThreePointCircle),
                "sketch-tool-3-point-circle",
                "three-point-circle",
                "",
            ),
            (
                "sketch-variant-ellipse",
                Some(SketchTool::Ellipse),
                "sketch-tool-ellipse",
                "ellipse",
                "",
            ),
            (
                "sketch-variant-ellipse-axes",
                Some(SketchTool::EllipseAxes),
                "sketch-tool-ellipse-axes",
                "ellipse-axes",
                "",
            ),
        ],
        SketchTool::Polygon => &[
            (
                "sketch-variant-inscribed-polygon",
                Some(SketchTool::Polygon),
                "sketch-tool-inscribed-polygon",
                "inscribed-polygon",
                "",
            ),
            (
                "sketch-variant-circumscribed-polygon",
                Some(SketchTool::CircumscribedPolygon),
                "sketch-tool-circumscribed-polygon",
                "circumscribed-polygon",
                "",
            ),
        ],
        SketchTool::Fillet => &[
            (
                "sketch-variant-fillet",
                Some(SketchTool::Fillet),
                "sketch-tool-fillet",
                "sketch-fillet",
                "Shift+F",
            ),
            (
                "sketch-variant-chamfer",
                Some(SketchTool::Chamfer),
                "sketch-tool-chamfer",
                "sketch-chamfer",
                "",
            ),
            (
                "sketch-variant-curvature-fillet",
                Some(SketchTool::CurvatureFillet),
                "sketch-tool-curvature-fillet",
                "sketch-curvature-fillet",
                "",
            ),
        ],
        // Onshape groups Extend with Trim (`edit_tools/sketch-toolbar`: Trim ▾); Split is not
        // placed by its help page, so it joins them.
        SketchTool::Trim => &[
            (
                "sketch-variant-trim",
                Some(SketchTool::Trim),
                "sketch-tool-trim",
                "trim",
                "M",
            ),
            (
                "sketch-variant-extend",
                Some(SketchTool::Extend),
                "sketch-tool-extend",
                "extend",
                "X",
            ),
            (
                "sketch-variant-split",
                Some(SketchTool::Split),
                "sketch-tool-split",
                "sketch-split",
                "",
            ),
        ],
        // Onshape's Spline ▾: the fit-point Spline (not built) and the Bézier curve.
        SketchTool::Spline => &[
            (
                "sketch-variant-spline",
                None,
                "sketch-tool-spline",
                "spline",
                "",
            ),
            (
                "sketch-variant-bezier",
                Some(SketchTool::Bezier),
                "sketch-tool-bezier",
                "spline",
                "",
            ),
        ],
        SketchTool::Offset => &[
            (
                "sketch-variant-offset",
                Some(SketchTool::Offset),
                "common-offset",
                "offset",
                "O",
            ),
            (
                "sketch-variant-slot",
                Some(SketchTool::Slot),
                "sketch-tool-slot",
                "slot",
                "",
            ),
        ],
        // #346: the sketch's own patterns, Linear and Circular.
        SketchTool::Pattern => &[
            (
                "sketch-variant-linear-pattern",
                Some(SketchTool::Pattern),
                "sketch-tool-linear-pattern",
                "sketch-linear-pattern",
                "",
            ),
            (
                "sketch-variant-circular-pattern",
                Some(SketchTool::CircularPattern),
                "sketch-tool-circular-pattern",
                "sketch-circular-pattern",
                "",
            ),
        ],
        SketchTool::Constrain(_) => CONSTRAINT_VARIANTS,
        _ => &[],
    }
}

/// The Constraints ▾ menu, in Onshape's order (`constraints/constraints-01.png`). Curvature
/// joins Bézier curves (Final re-audit, S12.14).
const CONSTRAINT_VARIANTS: &[Variant] = {
    use ConstraintKind as K;
    use SketchTool::Constrain as C;
    &[
        (
            "sketch-constraint-coincident",
            Some(C(K::Coincident)),
            "sketch-constraint-coincident",
            "constraint-coincident",
            "I",
        ),
        (
            "sketch-constraint-concentric",
            Some(C(K::Concentric)),
            "sketch-constraint-concentric",
            "constraint-concentric",
            "Shift+O",
        ),
        (
            "sketch-constraint-parallel",
            Some(C(K::Parallel)),
            "sketch-constraint-parallel",
            "constraint-parallel",
            "B",
        ),
        (
            "sketch-constraint-tangent",
            Some(C(K::Tangent)),
            "sketch-constraint-tangent",
            "constraint-tangent",
            "T",
        ),
        (
            "sketch-constraint-horizontal",
            Some(C(K::Horizontal)),
            "sketch-constraint-horizontal",
            "constraint-horizontal",
            "H",
        ),
        (
            "sketch-constraint-vertical",
            Some(C(K::Vertical)),
            "sketch-constraint-vertical",
            "constraint-vertical",
            "V",
        ),
        (
            "sketch-constraint-perpendicular",
            Some(C(K::Perpendicular)),
            "sketch-constraint-perpendicular",
            "constraint-perpendicular",
            "Shift+L",
        ),
        (
            "sketch-constraint-equal",
            Some(C(K::Equal)),
            "sketch-constraint-equal",
            "constraint-equal",
            "E",
        ),
        (
            "sketch-constraint-midpoint",
            Some(C(K::Midpoint)),
            "sketch-constraint-midpoint",
            "constraint-midpoint",
            "Shift+M",
        ),
        (
            "sketch-constraint-normal",
            Some(C(K::Normal)),
            "sketch-constraint-normal",
            "constraint-normal",
            "Shift+K",
        ),
        (
            "sketch-constraint-pierce",
            Some(C(K::Pierce)),
            "sketch-constraint-pierce",
            "constraint-pierce",
            "Shift+G",
        ),
        (
            "sketch-constraint-symmetric",
            Some(C(K::Symmetric)),
            "sketch-constraint-symmetric",
            "constraint-symmetric",
            "Shift+Q",
        ),
        (
            "sketch-constraint-fix",
            Some(C(K::Fix)),
            "sketch-constraint-fix",
            "constraint-fix",
            "Shift+J",
        ),
        (
            "sketch-constraint-curvature",
            Some(C(K::Curvature)),
            "sketch-constraint-curvature",
            "constraint-curvature",
            "Shift+U",
        ),
    ]
};

/// The catalog key of a constraint's name ("Coincident").
pub fn constraint_label_key(k: ConstraintKind) -> &'static str {
    match k {
        ConstraintKind::Coincident => "sketch-constraint-coincident",
        ConstraintKind::Concentric => "sketch-constraint-concentric",
        ConstraintKind::Parallel => "sketch-constraint-parallel",
        ConstraintKind::Tangent => "sketch-constraint-tangent",
        ConstraintKind::Horizontal => "sketch-constraint-horizontal",
        ConstraintKind::Vertical => "sketch-constraint-vertical",
        ConstraintKind::Perpendicular => "sketch-constraint-perpendicular",
        ConstraintKind::Equal => "sketch-constraint-equal",
        ConstraintKind::Midpoint => "sketch-constraint-midpoint",
        ConstraintKind::Normal => "sketch-constraint-normal",
        ConstraintKind::Symmetric => "sketch-constraint-symmetric",
        ConstraintKind::Fix => "sketch-constraint-fix",
        ConstraintKind::Pierce => "sketch-constraint-pierce",
        ConstraintKind::Curvature => "sketch-constraint-curvature",
    }
}

/// A constraint's name in the current language.
pub fn constraint_label(k: ConstraintKind) -> String {
    tr(constraint_label_key(k))
}

/// The icon of a constraint tool (the Constraints button shows the last one used).
pub fn constraint_icon(k: ConstraintKind) -> &'static str {
    CONSTRAINT_VARIANTS
        .iter()
        .find(|v| v.1 == Some(SketchTool::Constrain(k)))
        .map_or("constraint-coincident", |v| v.3)
}

/// A sketch toolbar button's ▾ variants as tools of their own, for Search tools (P3.11, P3.9
/// judge): (id, label, icon, shortcut, tool; `None` not available yet).
pub(crate) type ToolVariant = (String, String, String, Option<String>, Option<SketchTool>);

pub(crate) fn button_variants(button: SketchToolButton) -> Vec<ToolVariant> {
    let SketchToolButton::Tool(t) = button else {
        return Vec::new();
    };
    tool_variants(t.family())
        .iter()
        .map(|(name, tool, label, icon, key)| {
            (
                name.to_string(),
                tr(label),
                icon.to_string(),
                (!key.is_empty()).then(|| key.to_string()),
                *tool,
            )
        })
        .collect()
}

/// Makes `tool` (one of the button's variants) the active tool and the button's, as choosing
/// it from the button's ▾ menu does.
pub(crate) fn choose_variant(world: &mut World, button: Entity, tool: SketchTool) {
    let Some(icon_name) = tool_variants(tool.family())
        .iter()
        .find(|v| v.1 == Some(tool))
        .map(|v| v.3)
    else {
        return;
    };
    if let Some(mut b) = world.get_mut::<SketchToolButton>(button) {
        *b = SketchToolButton::Tool(tool);
    }
    world.resource_mut::<ActiveSketchTool>().tool = tool;
    let first = world
        .get::<Children>(button)
        .and_then(|c| c.first().copied());
    if let Some(first) = first
        && let Some(mut icon) = world.get_mut::<cadrs_ui::Icon>(first)
        && icon.name != icon_name
    {
        icon.name = icon_name.into();
    }
}

/// A tool button's click: the tool it shows becomes the active one (again: back to Select).
fn on_tool_button(
    a: On<Activate>,
    q: Query<&SketchToolButton>,
    mut tool: ResMut<ActiveSketchTool>,
    mut commands: Commands,
) {
    let Ok(b) = q.get(a.entity) else {
        return;
    };
    match *b {
        SketchToolButton::Tool(t) => {
            tool.tool = if tool.tool == t {
                SketchTool::Select
            } else {
                t
            };
        }
        SketchToolButton::Construction => commands.queue(crate::sketch_tools::toggle_construction),
        // Disabled: not available yet.
        SketchToolButton::Other(_) => {}
        SketchToolButton::InsertDxf => commands.queue(crate::sketch_dxf::open),
    }
}

/// The pointer came over a tool button with variants: its menu opens, to choose one.
fn on_tool_button_hover(
    ev: On<cadrs_ui::HoverMenuRequested>,
    q: Query<(
        &SketchToolButton,
        &ComputedNode,
        &bevy::ui::UiGlobalTransform,
    )>,
    theme: Res<Theme>,
    mut commands: Commands,
) {
    let Ok((SketchToolButton::Tool(t), node, transform)) = q.get(ev.entity) else {
        return;
    };
    let Some(menu) = variant_menu(t.family()) else {
        return;
    };
    // Opened at the window root: the toolbar row clips its children.
    let s = node.inverse_scale_factor();
    let left = (transform.translation.x - node.size().x / 2.0) * s;
    let bottom = (transform.translation.y + node.size().y / 2.0) * s;
    let anchor = cadrs_ui::open_hover_menu(
        &mut commands,
        ev.entity,
        Vec2::new(left, bottom + 2.0),
        menu.build(&theme),
    );
    commands
        .entity(anchor)
        .insert((ToolMenuFor(ev.entity), DespawnOnExit(AppState::Document)));
}

/// A tool button's ▾ menu of its family's variants; `None` for a tool without variants.
fn variant_menu(family: SketchTool) -> Option<Menu> {
    let variants = tool_variants(family);
    if variants.is_empty() {
        return None;
    }
    let constraints = matches!(family, SketchTool::Constrain(_));
    let width = if constraints { 225.0 } else { 190.0 };
    // Shortcuts as keycaps, like Onshape's tool menus.
    let mut menu = Menu::new("sketch-tool-menu")
        .min_width(width)
        .keycap_shortcuts();
    if constraints {
        // Dark 18 px icons, 35 px rows and keycap shortcuts
        // (`constraints/constraints-01.png`).
        menu = menu
            .item_height(35.0)
            .icon_size(18.0)
            .strong_icons()
            .keycap_shortcuts();
    }
    for (name, variant, label, icon_name, key) in variants {
        let mut item = MenuItem::new(*name, tr(label))
            .icon(*icon_name)
            .disabled(variant.is_none());
        if !key.is_empty() {
            item = item.shortcut(*key);
        }
        menu = menu.item(item);
    }
    Some(menu)
}

/// The variants of a grouped button's family, for its group's menu to list in the button's
/// place (#911): that menu showed only the variant the button was on.
fn group_submenu(family: SketchTool) -> Option<cadrs_ui::ToolSubmenu> {
    fn of(family: SketchTool) -> Menu {
        variant_menu(family).unwrap_or_else(|| Menu::new("sketch-tool-menu"))
    }
    let menu: fn() -> Menu = match family {
        SketchTool::Line => || of(SketchTool::Line),
        SketchTool::CornerRectangle => || of(SketchTool::CornerRectangle),
        SketchTool::Circle => || of(SketchTool::Circle),
        SketchTool::Polygon => || of(SketchTool::Polygon),
        SketchTool::Spline => || of(SketchTool::Spline),
        SketchTool::Fillet => || of(SketchTool::Fillet),
        SketchTool::Trim => || of(SketchTool::Trim),
        SketchTool::Offset => || of(SketchTool::Offset),
        SketchTool::Pattern => || of(SketchTool::Pattern),
        _ => return None,
    };
    Some(cadrs_ui::ToolSubmenu(menu))
}

/// A variant picked in the group's menu ([`group_submenu`]): as from the button's own ▾ menu.
fn on_group_menu_pick(ev: On<cadrs_ui::ToolMenuPick>, mut commands: Commands) {
    let (button, item) = (ev.entity, ev.item.clone());
    commands.queue(move |world: &mut World| {
        let Some(SketchToolButton::Tool(current)) = world.get::<SketchToolButton>(button).copied()
        else {
            return;
        };
        if let Some((_, Some(tool), ..)) =
            tool_variants(current.family()).iter().find(|v| v.0 == item)
        {
            choose_variant(world, button, *tool);
        }
    });
}

// ---------------------------------------------------------------------------------------------
// Tool menus

/// The anchor of a tool button's ▾ menu.
#[derive(Component)]
struct ToolMenuFor(Entity);

/// A variant chosen from a tool button's ▾ menu becomes the active tool and the button's tool.
fn on_tool_menu(
    ev: On<MenuAction>,
    q_anchor: Query<&ToolMenuFor>,
    mut q: Query<(&mut SketchToolButton, &Children)>,
    mut q_icon: Query<&mut cadrs_ui::Icon>,
    mut tool: ResMut<ActiveSketchTool>,
) {
    let Ok(button) = q_anchor.get(ev.entity).map(|a| a.0) else {
        return;
    };
    let Ok((mut b, children)) = q.get_mut(button) else {
        return;
    };
    let SketchToolButton::Tool(current) = *b else {
        return;
    };
    let Some((_, Some(variant), _, icon_name, _)) = tool_variants(current.family())
        .iter()
        .find(|v| v.0 == ev.item)
    else {
        return;
    };
    *b = SketchToolButton::Tool(*variant);
    tool.tool = *variant;
    if let Some(first) = children.first()
        && let Ok(mut icon) = q_icon.get_mut(*first)
        && icon.name != *icon_name
    {
        icon.name = (*icon_name).into();
    }
}

// ---------------------------------------------------------------------------------------------
// UI

/// Keeps the session's plane state in sync with the document (undo can change it).
fn sync_session(doc: Option<Res<ActiveDocument>>, session: Option<ResMut<SketchSession>>) {
    let (Some(doc), Some(mut s)) = (doc, session) else {
        return;
    };
    let waiting = doc
        .doc
        .element(s.element)
        .and_then(|e| e.feature(s.feature))
        .and_then(|f| f.sketch())
        .is_none_or(|k| k.plane.is_none());
    if s.waiting_for_plane != waiting {
        s.waiting_for_plane = waiting;
        s.prompted = false;
    }
    // (An undo gave the plane back: the mate connector button is off again, #616.)
    if !waiting && (s.connector_pick || s.replaced_plane.is_some()) {
        s.connector_pick = false;
        s.replaced_plane = None;
    }
}

/// Spawns, updates and removes the sketch dialog and the plane prompt.
#[allow(clippy::too_many_arguments)]
fn sync_sketch_dialog(
    doc: Option<Res<ActiveDocument>>,
    session: Option<ResMut<SketchSession>>,
    settings: Res<SketchViewSettings>,
    theme: Res<Theme>,
    q_area: Query<Entity, With<ViewportArea>>,
    q_dialog: Query<Entity, With<SketchDialog>>,
    mut q_state: Query<&mut FeatureDialogState, With<SketchDialog>>,
    mut q_field: Query<
        &mut SelectionFieldState,
        (With<PlaneField>, Without<cadrs_ui::node_graph::StaticCopy>),
    >,
    mut q_options: Query<
        (&SketchOption, &mut CheckboxState),
        Without<cadrs_ui::node_graph::StaticCopy>,
    >,
    q_prompt: Query<Entity, With<PlanePrompt>>,
    errors: Res<crate::sketch_constrain::SketchErrors>,
    parts: Res<crate::parts::PartCache>,
    mut commands: Commands,
) {
    let (Some(doc), Some(mut s)) = (doc, session) else {
        for e in &q_dialog {
            commands.entity(e).try_despawn();
        }
        return;
    };
    let Some(feature) = doc
        .doc
        .element(s.element)
        .and_then(|e| e.feature(s.feature))
    else {
        return;
    };
    let Some(sketch) = feature.sketch() else {
        return;
    };
    let valid = feature.is_valid();
    let plane = sketch.plane;
    // A face that is gone (its extrude deleted, or a lost reference): "Missing face" in red
    // (S20.2).
    let face_lost = doc.doc.element(s.element).is_some_and(|el| {
        let fs = el.features();
        fs.iter()
            .position(|f| f.id == s.feature)
            .is_some_and(|i| cadrs_core::parts::sketch_face_lost_in(fs, i, &parts.parts))
    });
    let features = doc
        .doc
        .element(s.element)
        .map(|el| el.features().to_vec())
        .unwrap_or_default();
    let plane_label = plane.map(|p| {
        if face_lost {
            tr("sketch-missing-face")
        } else {
            plane_label(p, &features, &parts)
        }
    });
    if q_dialog.is_empty() {
        let Some(area) = q_area.iter().next() else {
            return;
        };
        let dialog = commands
            .spawn(sketch_dialog(
                &theme,
                &feature.name,
                valid,
                plane_label,
                sketch.disable_imprinting,
                *settings,
            ))
            .id();
        commands.entity(area).add_child(dialog);
    } else {
        for mut st in &mut q_state {
            let want = FeatureDialogState {
                title: feature.name.clone(),
                valid,
                error: errors.0.contains(&s.feature),
            };
            if *st != want {
                *st = want;
            }
        }
        for mut f in &mut q_field {
            let want = SelectionFieldState {
                value: plane_label.clone(),
                active: plane.is_none(),
                error: face_lost,
            };
            if *f != want {
                *f = want;
            }
        }
        for (o, mut c) in &mut q_options {
            let checked = match o {
                SketchOption::DisableImprinting => sketch.disable_imprinting,
                SketchOption::ShowConstraints => settings.show_constraints,
                SketchOption::ShowExpressions => settings.show_expressions,
                SketchOption::ShowNames => settings.show_names,
                SketchOption::ShowErrors => settings.show_errors,
                SketchOption::ShowPoints => settings.show_points,
                SketchOption::ShowRegions => settings.show_regions,
                SketchOption::ShowCombs => settings.show_combs,
            };
            if c.checked != checked {
                c.checked = checked;
            }
        }
    }
    // The prompt: shown once per wait for a plane.
    if s.waiting_for_plane && !s.prompted {
        s.prompted = true;
        let toast = show_notification(
            &mut commands,
            &theme,
            Notification::info(tr("sketch-select-plane"))
                .name("sketch-plane-toast")
                .autohide(false),
        );
        commands.entity(toast).insert(PlanePrompt);
    } else if !s.waiting_for_plane {
        for e in &q_prompt {
            commands.entity(e).try_despawn();
        }
    }
}

/// How the "Sketch plane" field shows a plane: "Top plane", or "Face of Extrude 1" (the
/// feature that made the face, as Onshape names it).
pub fn plane_label(
    p: PlaneRef,
    features: &[cadrs_core::Feature],
    parts: &crate::parts::PartCache,
) -> String {
    match p {
        PlaneRef::Face(f) => crate::parts::pick_label(
            features,
            parts,
            crate::viewport::Pick::Face(cadrs_core::PartId::new(FeatureId(f.feature), 0), f.face),
        )
        .unwrap_or_else(|| crate::extrude::face_label(parts, FeatureId(f.feature))),
        p => crate::viewport::plane_label(features, p),
    }
}

fn sketch_dialog(
    theme: &Theme,
    title: &str,
    valid: bool,
    plane: Option<String>,
    disable_imprinting: bool,
    settings: SketchViewSettings,
) -> impl Bundle {
    (
        SketchDialog,
        DespawnOnExit(AppState::Document),
        sketch_card(
            theme,
            title,
            valid,
            plane,
            disable_imprinting,
            settings,
            None,
        )
        .build(theme),
    )
}

/// A copy of a sketch's dialog with its settings and a thumbnail of its curves (`thumbnail`, a
/// square image), shown for looks: the node view's node of a sketch not being edited
/// ([`crate::node_view`]).
pub(crate) fn static_card(
    theme: &Theme,
    el: &cadrs_core::Element,
    cache: &crate::parts::PartCache,
    f: &cadrs_core::Feature,
    settings: SketchViewSettings,
    thumbnail: Option<Handle<Image>>,
) -> Option<FeatureDialog> {
    let sk = f.sketch()?;
    let plane = sk.plane.map(|p| plane_label(p, el.features(), cache));
    let valid = f.is_valid() && !cache.errors.contains_key(&f.id);
    Some(sketch_card(
        theme,
        &f.name,
        valid,
        plane,
        sk.disable_imprinting,
        settings,
        thumbnail,
    ))
}

/// The sketch dialog's card: its plane, options and footer (and, for the node view's copy, a
/// thumbnail of the curves under them).
fn sketch_card(
    theme: &Theme,
    title: &str,
    valid: bool,
    plane: Option<String>,
    disable_imprinting: bool,
    settings: SketchViewSettings,
    thumbnail: Option<Handle<Image>>,
) -> FeatureDialog {
    let tb = theme.clone();
    let tf = theme.clone();
    {
        FeatureDialog::new("sketch-dialog")
            .title(title)
            .valid(valid)
            .body(move |b| {
                let t = &tb;
                b.spawn(Node {
                    column_gap: Val::Px(2.0),
                    align_items: AlignItems::FlexStart,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        PlaneField,
                        SelectionField::new("sketch-plane-field")
                            .placeholder(tr("sketch-plane"))
                            .value(plane.clone())
                            .active(plane.is_none())
                            .build(t),
                    ));
                    row.spawn((
                        ConnectorButton,
                        IconButton::new("sketch-mate-connector", "mate-connector")
                            .icon_size(20.0)
                            .tooltip(tr("sketch-implicit-mate-connector"))
                            .build(t),
                    ))
                    .entry::<Node>()
                    .and_modify(|mut n| {
                        n.width = Val::Px(20.0);
                        n.height = Val::Px(24.0);
                        n.flex_shrink = 0.0;
                    });
                });
                b.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::new(Val::Px(2.0), Val::ZERO, Val::Px(5.0), Val::ZERO),
                    ..default()
                })
                .with_children(|c| {
                    for (name, label, option, checked) in [
                        (
                            "sketch-disable-imprinting",
                            "sketch-disable-imprinting",
                            SketchOption::DisableImprinting,
                            disable_imprinting,
                        ),
                        (
                            "sketch-show-constraints",
                            "sketch-show-constraints",
                            SketchOption::ShowConstraints,
                            settings.show_constraints,
                        ),
                        (
                            "sketch-show-expressions",
                            "sketch-show-expressions",
                            SketchOption::ShowExpressions,
                            settings.show_expressions,
                        ),
                        (
                            "sketch-show-names",
                            "sketch-show-names",
                            SketchOption::ShowNames,
                            settings.show_names,
                        ),
                        (
                            "sketch-show-errors",
                            "sketch-show-errors",
                            SketchOption::ShowErrors,
                            settings.show_errors,
                        ),
                        (
                            "sketch-show-points",
                            "sketch-show-points",
                            SketchOption::ShowPoints,
                            settings.show_points,
                        ),
                        (
                            "sketch-show-regions",
                            "sketch-show-regions",
                            SketchOption::ShowRegions,
                            settings.show_regions,
                        ),
                        (
                            "sketch-show-curvature-combs",
                            "sketch-show-curvature-combs",
                            SketchOption::ShowCombs,
                            settings.show_combs,
                        ),
                    ] {
                        c.spawn((
                            option,
                            // (The checkbox's name and its text's catalog key are the same.)
                            Checkbox::new(name)
                                .label(tr(label))
                                .checked(checked)
                                .build(t),
                        ));
                    }
                });
                // #538: filled in by `sync_sketch_status`, which shows it once there is geometry.
                b.spawn((
                    Name::new("sketch-status"),
                    SketchStatus::default(),
                    Node {
                        display: Display::None,
                        align_self: AlignSelf::Stretch,
                        align_items: AlignItems::FlexStart,
                        column_gap: Val::Px(6.0),
                        padding: UiRect::new(Val::Px(6.0), Val::ZERO, Val::Px(7.0), Val::Px(2.0)),
                        ..default()
                    },
                ))
                .with_children(|row| {
                    row.spawn((
                        SketchStatusDot,
                        Node {
                            width: Val::Px(8.0),
                            height: Val::Px(8.0),
                            margin: UiRect::top(Val::Px(4.0)),
                            flex_shrink: 0.0,
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(t.link),
                    ));
                    // A long one ("Under defined: 12 degrees of freedom" in French) wraps.
                    row.spawn((
                        Name::new("sketch-status-text"),
                        SketchStatusText,
                        t.text("", t.font_sm, FontWeight::MEDIUM, t.foreground),
                        Node {
                            flex_grow: 1.0,
                            flex_basis: Val::Px(0.0),
                            min_width: Val::Px(0.0),
                            ..default()
                        },
                    ))
                    .insert(TextLayout::default());
                });
                if let Some(img) = thumbnail {
                    b.spawn((
                        Name::new("sketch-thumbnail"),
                        Node {
                            width: Val::Px(140.0),
                            height: Val::Px(140.0),
                            align_self: AlignSelf::Center,
                            margin: UiRect::vertical(Val::Px(6.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(3.0)),
                            ..default()
                        },
                        BorderColor::all(t.separator),
                        ImageNode::new(img),
                    ));
                }
            })
            .footer(move |f| {
                let t = &tf;
                let mut boxed = cadrs_ui::button::visuals_for(t, cadrs_ui::ButtonVariant::Ghost);
                boxed.border = StateColors::all(Color::srgb_u8(0xb5, 0xb5, 0xb5));
                f.spawn(
                    IconButton::new("sketch-diagnostics", "diagnostics")
                        .icon_size(16.0)
                        .tooltip(tr("sketch-diagnostics-tooltip"))
                        .build(t),
                )
                .insert((boxed, crate::sketch_diagnostics::DiagnosticsButton))
                .entry::<Node>()
                .and_modify(|mut n| {
                    n.width = Val::Px(19.0);
                    n.height = Val::Px(19.0);
                    n.border = UiRect::all(Val::Px(1.0));
                    n.border_radius = BorderRadius::all(Val::Px(2.0));
                });
                // P3D.1: Final, while the sketch isn't the last built feature (`ex1-step3.png`).
                f.spawn((
                    SketchFinal,
                    cadrs_ui::Button::new("sketch-final")
                        .label(tr("sketch-final"))
                        .small()
                        .outline()
                        .tooltip(tr("sketch-final-tooltip"))
                        .build(t),
                    observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(|world: &mut World| {
                            if let Some(mut s) = world.get_resource_mut::<SketchSession>() {
                                s.show_final = !s.show_final;
                            }
                        });
                    }),
                ));
                f.spawn(crate::help::help_icon("sketch-help", "sketch"));
            })
    }
}

/// The sketch dialog's status line (#538) and what it says, in which language.
#[derive(Component, Default)]
struct SketchStatus(Option<(crate::sketch_constrain::Definition, &'static str)>);

#[derive(Component)]
struct SketchStatusDot;

#[derive(Component)]
struct SketchStatusText;

/// Keeps the sketch dialog's status line in step with the solver's analysis: "Fully defined",
/// "Under defined: 3 degrees of freedom" or "Over defined", after a green, blue or red dot.
/// Hidden for an empty sketch.
fn sync_sketch_status(
    analysis: Res<crate::sketch_constrain::SketchAnalysis>,
    theme: Res<Theme>,
    mut q_row: Query<
        (&mut SketchStatus, &mut Node, &Children),
        Without<cadrs_ui::node_graph::StaticCopy>,
    >,
    mut q_dot: Query<&mut BackgroundColor, With<SketchStatusDot>>,
    mut q_text: Query<(&mut Text, &mut TextColor), With<SketchStatusText>>,
) {
    use crate::sketch_constrain::Definition;
    let want = analysis
        .definition()
        .map(|d| (d, cadrs_ui::i18n::language()));
    for (mut status, mut node, children) in &mut q_row {
        if status.0 == want {
            continue;
        }
        status.0 = want;
        node.display = if want.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        let Some((definition, _)) = want else {
            continue;
        };
        let (dot, ink) = match definition {
            Definition::Over => (theme.feature_error, theme.feature_error),
            Definition::Under(_) => (theme.link, theme.foreground),
            Definition::Full => (theme.success, theme.foreground),
        };
        for &child in children {
            if let Ok(mut bg) = q_dot.get_mut(child) {
                bg.0 = dot;
            }
            if let Ok((mut text, mut color)) = q_text.get_mut(child) {
                text.0 = definition.label();
                color.0 = ink;
            }
        }
    }
}

/// The sketch dialog's Final button (P3D.1).
#[derive(Component, Debug, Clone, Copy)]
pub struct SketchFinal;

/// The Final buttons (not the node graph's static copies), with whether each is pressed.
type FinalButtons<'w, 's> = Query<
    'w,
    's,
    (Entity, &'static mut Node, Has<cadrs_ui::style::Selected>),
    (With<SketchFinal>, Without<cadrs_ui::node_graph::StaticCopy>),
>;

/// Final shows while the edited sketch isn't the last built feature, pressed while it is on.
fn sync_sketch_final(
    session: Option<Res<SketchSession>>,
    doc: Option<Res<ActiveDocument>>,
    mut q: FinalButtons,
    mut commands: Commands,
) {
    let Some(s) = session else { return };
    let last = doc
        .as_ref()
        .and_then(|d| d.doc.element(s.element))
        .is_none_or(|el| crate::feature_list::last_built(el) == Some(s.feature));
    let display = if last { Display::None } else { Display::Flex };
    for (e, mut n, sel) in &mut q {
        if n.display != display {
            n.display = display;
        }
        if s.show_final && !sel {
            commands.entity(e).insert(cadrs_ui::style::Selected);
        } else if !s.show_final && sel {
            commands.entity(e).remove::<cadrs_ui::style::Selected>();
        }
    }
}

/// A button of the sketch toolbar: (name, icon, whether it has a menu, tooltip's catalog key,
/// what it does).
type ToolSpec = (
    &'static str,
    &'static str,
    bool,
    &'static str,
    SketchToolButton,
);

/// The sketch toolbar's groups, from left to right, all in its one tab, **Draw**: a group's name
/// (`toolbar-group-<name>`; empty: it stands without one), how many of its tools show, the
/// others being in its menu, and its tools.
const TOOL_GROUPS: &[(&str, usize, &[ToolSpec])] = {
    use SketchTool as T;
    use SketchToolButton as B;
    &[
        (
            "draw",
            3,
            &[
                // (The arcs are in its menu.)
                (
                    "sketch-line",
                    "line",
                    true,
                    "sketch-toolbar-line",
                    B::Tool(T::Line),
                ),
                (
                    "sketch-rectangle",
                    "corner-rectangle",
                    true,
                    "sketch-toolbar-rectangle",
                    B::Tool(T::CornerRectangle),
                ),
                (
                    "sketch-circle",
                    "center-circle",
                    true,
                    "sketch-toolbar-circle",
                    B::Tool(T::Circle),
                ),
                (
                    "sketch-polygon",
                    "inscribed-polygon",
                    true,
                    "sketch-tool-inscribed-polygon",
                    B::Tool(T::Polygon),
                ),
                (
                    "sketch-spline",
                    "spline",
                    true,
                    "sketch-tool-bezier",
                    B::Tool(T::Bezier),
                ),
                (
                    "sketch-point",
                    "point",
                    false,
                    "sketch-toolbar-point",
                    B::Tool(T::Point),
                ),
                (
                    "sketch-text",
                    "text",
                    false,
                    "common-text",
                    B::Tool(T::Text),
                ),
                (
                    "sketch-construction",
                    "construction",
                    // A ▾ like Onshape's (`screens/08a`).
                    true,
                    "sketch-toolbar-construction",
                    B::Construction,
                ),
                (
                    "sketch-image",
                    "image",
                    false,
                    "sketch-toolbar-insert-image",
                    B::Other("Inserting images"),
                ),
            ],
        ),
        (
            "modify",
            4,
            &[
                (
                    "sketch-fillet",
                    "sketch-fillet",
                    true,
                    "sketch-toolbar-fillet",
                    B::Tool(T::Fillet),
                ),
                (
                    "sketch-trim",
                    "trim",
                    true,
                    "sketch-toolbar-trim",
                    B::Tool(T::Trim),
                ),
                (
                    "sketch-offset",
                    "offset",
                    true,
                    "sketch-toolbar-offset",
                    B::Tool(T::Offset),
                ),
                (
                    "sketch-mirror",
                    "mirror",
                    false,
                    "sketch-tool-mirror",
                    B::Tool(T::Mirror),
                ),
                (
                    "sketch-pattern",
                    "sketch-pattern",
                    true,
                    "sketch-toolbar-linear-pattern",
                    B::Tool(T::Pattern),
                ),
                (
                    "sketch-dxf",
                    "dxf-import",
                    true,
                    "sketch-toolbar-insert-dxf",
                    B::InsertDxf,
                ),
            ],
        ),
        (
            "project",
            2,
            &[
                (
                    "sketch-use",
                    "use",
                    false,
                    "sketch-toolbar-use",
                    B::Tool(T::Use),
                ),
                (
                    "sketch-intersection",
                    "intersection",
                    false,
                    "sketch-toolbar-intersection",
                    B::Tool(T::Intersection),
                ),
            ],
        ),
        // (Dimension and the constraints stand alone, without a group's name.)
        (
            "",
            2,
            &[
                (
                    "sketch-dimension",
                    "dimension",
                    false,
                    "sketch-toolbar-dimension",
                    B::Tool(T::Dimension),
                ),
                (
                    "sketch-constraints",
                    "constraint-coincident",
                    true,
                    "sketch-toolbar-constraints",
                    B::Tool(T::Constrain(ConstraintKind::Coincident)),
                ),
            ],
        ),
    ]
};

/// The catalog key of a sketch button's name under its icon: one short word. A button with
/// variants is named after the kind it holds (Line's says Arc while it holds one of the arcs),
/// and its tooltip and its menu say which of them exactly.
fn button_label(button: SketchToolButton) -> &'static str {
    use SketchTool as T;
    match button {
        SketchToolButton::Tool(t) => match t {
            T::MidpointLine => T::Line.label_key(),
            T::Arc | T::TangentArc | T::CenterArc => "sketch-label-arc",
            T::CornerRectangle | T::CenterRectangle | T::AlignedRectangle => {
                "sketch-label-rectangle"
            }
            T::Circle | T::ThreePointCircle => "sketch-label-circle",
            T::EllipseAxes => T::Ellipse.label_key(),
            T::Polygon | T::CircumscribedPolygon => "sketch-label-polygon",
            T::Bezier => "sketch-label-bezier",
            T::CurvatureFillet => T::Fillet.label_key(),
            T::Pattern | T::CircularPattern => "sketch-tool-pattern",
            T::Constrain(_) => "sketch-label-constraints",
            t => t.label_key(),
        },
        SketchToolButton::Construction => "sketch-construction",
        SketchToolButton::Other(_) => "sketch-label-image",
        SketchToolButton::InsertDxf => "sketch-label-dxf",
    }
}

/// The sketch toolbar ([`TOOL_GROUPS`]): greyed out until the sketch has a plane.
pub fn sketch_toolbar(tb: &mut ChildSpawnerCommands, t: &Theme) {
    for (i, (group, featured, tools)) in TOOL_GROUPS.iter().enumerate() {
        if i == 0 {
            tb.spawn(cadrs_ui::toolbar_section(0, t));
        } else {
            tb.spawn(toolbar_separator(t));
        }
        if !group.is_empty() {
            crate::document::tool_group(tb, t, group, *featured);
        }
        for (name, icon_name, dropdown, tip, button) in tools.iter() {
            spawn_sketch_tool(tb, t, name, icon_name, *dropdown, tip, *button);
        }
    }
}

fn spawn_sketch_tool(
    tb: &mut ChildSpawnerCommands,
    t: &Theme,
    name: &'static str,
    icon_name: &'static str,
    dropdown: bool,
    tip: &str,
    button: SketchToolButton,
) {
    // The corner is marked only where there is a menu of variants to open.
    let dropdown = dropdown
        && matches!(button, SketchToolButton::Tool(tool) if !tool_variants(tool.family()).is_empty());
    let mut visuals = tool_visuals(t);
    // Greyed out while the sketch waits for its plane (`screens/07`); `sync_sketch_toolbar`
    // switches unavailable tools to the toolbar's disabled grey once it has one.
    visuals.foreground.disabled = waiting_grey();
    let mut spawned = tb.spawn((
        ToolButton::new(name, icon_name)
            .dropdown(dropdown)
            .disabled(true)
            .tooltip(tr(tip))
            .caption(tr(button_label(button)))
            .build(t),
        button,
    ));
    spawned.insert(visuals);
    if dropdown {
        // Its menu opens as the pointer comes over it ([`on_tool_button_hover`]).
        spawned.insert(cadrs_ui::HoverMenu);
    }
    if dropdown
        && let SketchToolButton::Tool(tool) = button
        && let Some(submenu) = group_submenu(tool.family())
    {
        spawned.insert(submenu).observe(on_group_menu_pick);
    }
}

/// Names a button after the variant it now holds, as its icon shows it: its name
/// ([`button_label`]) and the variant's own key.
fn name_held_tools(
    mut q: Query<(&SketchToolButton, &mut cadrs_ui::ToolFace), Changed<SketchToolButton>>,
) {
    for (b, mut face) in &mut q {
        let SketchToolButton::Tool(tool) = *b else {
            continue;
        };
        // (A tool without variants keeps its name and key.)
        let Some((.., key)) = tool_variants(tool.family())
            .iter()
            .find(|v| v.1 == Some(tool))
        else {
            continue;
        };
        face.label = tr(button_label(*b));
        face.shortcut = (!key.is_empty()).then(|| key.to_string());
    }
}

/// The sketch toolbar while the sketch waits for its plane: much lighter than a disabled tool
/// (`screens/07`, about `#d7d7d7`).
fn waiting_grey() -> Color {
    Color::srgb_u8(0xd7, 0xd7, 0xd7)
}

fn tool_visuals(t: &Theme) -> Visuals {
    Visuals {
        // The active tool: a grey band, icon unchanged (`screens/11`, `12`, `14`).
        background: StateColors::new(Color::NONE, t.ghost_hover, t.ghost_active, Color::NONE)
            .with_selected(Color::srgb_u8(0xe6, 0xe6, 0xe6)),
        border: StateColors::all(Color::NONE),
        foreground: StateColors::new(
            t.tool_foreground,
            t.foreground,
            t.foreground,
            t.tool_disabled_foreground,
        )
        .with_selected(Color::srgb_u8(0x42, 0x42, 0x42)),
        focus_ring: t.focus_ring,
    }
}

/// Whether the Construction button is lit: in the Offset tool for its own Construction option
/// (#802; its selection is the chain it copies, see
/// [`crate::sketch_tools::toggle_construction`]), else for a selection (`curves`) that is all
/// construction geometry, else for the mode new geometry is drawn in.
pub(crate) fn construction_lit(
    tool: &ActiveSketchTool,
    offset: Option<&crate::sketch_edit_tools::OffsetTool>,
    sketch: Option<&cadrs_sketch::Sketch>,
    curves: &[cadrs_sketch::CurveId],
) -> bool {
    if tool.tool == SketchTool::Offset {
        return offset.is_some_and(|o| o.construction);
    }
    crate::sketch_tools::all_construction(sketch, curves).unwrap_or(tool.construction)
}

/// Enables the sketch tools once the sketch has a plane and marks the active tool. Like
/// Onshape, the Construction button is lit for a selection that is all construction geometry,
/// else for the mode new geometry is drawn in ([`construction_lit`]).
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub(crate) fn sync_sketch_toolbar(
    session: Option<Res<SketchSession>>,
    doc: Option<Res<ActiveDocument>>,
    selection: Option<Res<crate::sketch_tools::SketchSelection>>,
    tool: Res<ActiveSketchTool>,
    offset: Option<Res<crate::sketch_edit_tools::OffsetTool>>,
    mut q: Query<(
        Entity,
        &mut SketchToolButton,
        Has<InteractionDisabled>,
        Has<Selected>,
        &Children,
        Option<&mut Visuals>,
    )>,
    mut q_icon: Query<&mut cadrs_ui::Icon>,
    theme: Res<Theme>,
    mut commands: Commands,
) {
    let enabled = session.as_ref().is_some_and(|s| !s.waiting_for_plane);
    let construction = {
        let sketch = crate::sketch_tools::session_sketch(session.as_deref(), doc.as_deref());
        let curves = selection
            .as_deref()
            .map_or_else(Vec::new, |s| crate::sketch_tools::curve_ids(&s.0));
        construction_lit(&tool, offset.as_deref(), sketch, &curves)
    };
    // One disabled grey for unavailable tools in both toolbars (`screens/05a`, `08a`: #999);
    // the whole toolbar is lighter only while the sketch waits for its plane.
    let grey = if session.is_some() && !enabled {
        waiting_grey()
    } else {
        theme.tool_disabled_foreground
    };
    for (e, mut b, disabled, selected, children, visuals) in &mut q {
        if let Some(mut v) = visuals
            && v.foreground.disabled != grey
        {
            v.foreground.disabled = grey;
        }
        // A dropdown button shows the tool of its group used last (from a key or the menu).
        if let SketchToolButton::Tool(have) = *b
            && have != tool.tool
            && have.family() == tool.tool.family()
            && tool.tool != SketchTool::Select
        {
            let want = tool.tool;
            let icon_name = match want {
                SketchTool::Constrain(k) => Some(constraint_icon(k)),
                t => tool_variants(t.family())
                    .iter()
                    .find(|v| v.1 == Some(t))
                    .map(|v| v.3),
            };
            if let Some(name) = icon_name {
                *b = SketchToolButton::Tool(want);
                if let Some(first) = children.first()
                    && let Ok(mut icon) = q_icon.get_mut(*first)
                {
                    icon.name = name.into();
                }
            }
        }
        let b = *b;
        let enabled = enabled && b.implemented();
        if enabled && disabled {
            commands.entity(e).try_remove::<InteractionDisabled>();
        } else if !enabled && !disabled {
            commands.entity(e).try_insert(InteractionDisabled);
        }
        let want = match b {
            SketchToolButton::Tool(t) => tool.tool.family() == t.family(),
            SketchToolButton::Construction => construction,
            SketchToolButton::Other(_) | SketchToolButton::InsertDxf => false,
        };
        if want && !selected {
            commands.entity(e).try_insert(Selected);
        } else if !want && selected {
            commands.entity(e).try_remove::<Selected>();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Viewport

/// The sketch plane: a rectangle in pale cyan, like Onshape's, as large as [`fit_sketch_plane`]
/// makes it.
fn draw_sketch_plane(
    session: Option<Res<SketchSession>>,
    doc: Option<Res<ActiveDocument>>,
    mut gizmos: Gizmos<SketchPlaneGizmos>,
    mut face_gizmos: Gizmos<FacePlaneGizmos>,
) {
    let Some((s, plane)) = session_plane(session.as_deref(), doc.as_deref()) else {
        return;
    };
    let f = plane.frame();
    let (u, v, o) = (to_vec3(f.u), to_vec3(f.v), to_vec3(f.origin));
    if plane.face().is_some() {
        // A part's face: the sketch plane's pale-cyan rectangle, about the face (T2 judge: a
        // face's sketch plane was only a faint outline; `screens/08`). P3.8: only that one (the
        // face's own 10% larger outline beside it doubled it, P3.7 judge).
        let (c, e) = (s.plane_center, s.plane_extent);
        let big = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(a, b)| o + u * (c.x + a * e.x) + v * (c.y + b * e.y));
        for i in 0..4 {
            face_gizmos.line(big[i], big[(i + 1) % 4], sketch_plane_color());
        }
        return;
    }
    // A Plane feature (P3.7): its own square is the outline (P3.8: a second rectangle 10%
    // larger doubled it, P3.7 judge).
    if has_own_square(doc.as_deref(), s, plane) {
        return;
    }
    let (c, e) = (s.plane_center, s.plane_extent);
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .map(|(a, b)| o + u * (c.x + a * e.x) + v * (c.y + b * e.y));
    for i in 0..4 {
        gizmos.line(corners[i], corners[(i + 1) % 4], sketch_plane_color());
    }
}

/// Whether the sketch plane is a Plane feature's, which draws its own square (a Mate connector's
/// has none, #616).
fn has_own_square(doc: Option<&ActiveDocument>, s: &SketchSession, plane: PlaneRef) -> bool {
    let PlaneRef::Feature(fp) = plane else {
        return false;
    };
    !doc.and_then(|d| d.doc.element(s.element))
        .is_some_and(|el| crate::pattern::is_connector(el.features(), FeatureId(fp.feature)))
}

/// The bounds of a part's face in its sketch plane's coordinates (`u`, `v` from `o`).
fn face_bounds(
    parts: &crate::parts::PartCache,
    face: cadrs_sketch::FacePlane,
    u: Vec3,
    v: Vec3,
    o: Vec3,
) -> Option<Rect> {
    let solid_face = parts
        .part_with_face(FeatureId(face.feature), &face.face)?
        .solid
        .face(&face.face)?;
    let mut pts = solid_face.loops.iter().flatten().map(|p| {
        let d = to_vec3(*p) - o;
        Vec2::new(d.dot(u), d.dot(v))
    });
    let first = pts.next()?;
    Some(pts.fold(Rect::from_corners(first, first), |r, p| r.union_point(p)))
}

fn session_plane<'a>(
    session: Option<&'a SketchSession>,
    doc: Option<&ActiveDocument>,
) -> Option<(&'a SketchSession, PlaneRef)> {
    let s = session?;
    let plane = doc?
        .doc
        .element(s.element)?
        .feature(s.feature)?
        .sketch()?
        .plane?;
    Some((s, plane))
}

fn to_vec3(v: [f64; 3]) -> Vec3 {
    Vec3::new(v[0] as f32, v[1] as f32, v[2] as f32)
}

/// The sketch plane's outline and label color (measured `#cfe3e3` on the 1 px anti-aliased
/// line in `screens/08`).
fn sketch_plane_color() -> Color {
    Color::srgb_u8(0xa9, 0xd6, 0xe0)
}

/// The sketch-plane label ("Sketch 1"): a little darker than the outline so it reads.
fn sketch_plane_label_color() -> Color {
    Color::srgb_u8(0x9a, 0xb8, 0xc8)
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn place_sketch_plane_label(
    session: Option<Res<SketchSession>>,
    doc: Option<Res<ActiveDocument>>,
    view: Res<ViewportView>,
    rect: Res<ViewportRect>,
    theme: Res<Theme>,
    q_area: Query<Entity, With<ViewportArea>>,
    mut q: Query<
        (
            Entity,
            &Children,
            &mut Node,
            &mut UiTransform,
            &mut Visibility,
        ),
        (With<SketchPlaneLabel>, Without<SketchPlaneLabelInner>),
    >,
    mut q_inner: Query<
        (&ComputedNode, &mut UiTransform, &mut Text, &mut TextColor),
        With<SketchPlaneLabelInner>,
    >,
    mut commands: Commands,
) {
    // Not for a sketch on a flat pattern: it is edited in the flat view (P3I.6).
    let current = session_plane(session.as_deref(), doc.as_deref())
        .filter(|(_, p)| p.face().is_none())
        .filter(|(s, _)| {
            doc.as_ref()
                .and_then(|d| d.active_element())
                .is_none_or(|el| {
                    cadrs_core::sheetmetal_flat::sketch_target(el.features(), s.feature).is_none()
                })
        });
    let Some((s, plane)) = current else {
        for (e, ..) in &q {
            commands.entity(e).try_despawn();
        }
        return;
    };
    let name = doc
        .as_ref()
        .and_then(|d| d.doc.element(s.element)?.feature(s.feature))
        .map(|f| f.name.clone())
        .unwrap_or_default();
    let Some((_, children, mut node, mut transform, mut vis)) = q.iter_mut().next() else {
        if let Some(area) = q_area.iter().next() {
            let label = commands
                .spawn((
                    Name::new("sketch-plane-label"),
                    SketchPlaneLabel,
                    Node {
                        position_type: PositionType::Absolute,
                        ..default()
                    },
                    Visibility::Hidden,
                    Pickable::IGNORE,
                    DespawnOnExit(AppState::Document),
                ))
                .with_child((
                    SketchPlaneLabelInner,
                    theme.text(name, 11.0, FontWeight::NORMAL, sketch_plane_label_color()),
                    Pickable::IGNORE,
                ))
                .id();
            commands.entity(area).add_child(label);
        }
        return;
    };
    let Some(&child) = children.first() else {
        return;
    };
    let Ok((inner_node, mut inner_t, mut text, mut color)) = q_inner.get_mut(child) else {
        return;
    };
    if text.0 != name {
        text.0 = name;
    }
    let v = view.view;
    let alpha = crate::viewport::label_alpha(to_vec3(plane.frame().normal()).dot(v.back()));
    vis.set_if_neq(if alpha > 0.0 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    let c = sketch_plane_label_color().with_alpha(alpha);
    if color.0 != c {
        color.0 = c;
    }
    let f = plane.frame();
    let own_square = has_own_square(doc.as_deref(), s, plane);
    let (u, w) = crate::viewport::readable_axes(&v, to_vec3(f.u), to_vec3(f.v));
    // `readable_axes` may turn the axes, so pick the matching extent for each.
    let ext = |d: Vec3| {
        // On a Plane feature the rectangle is its square's size (see `draw_sketch_plane`).
        if own_square {
            crate::viewport::PLANE_HALF * 1.1
        } else if d.dot(to_vec3(f.u)).abs() > 0.5 {
            s.plane_extent.x
        } else {
            s.plane_extent.y
        }
    };
    // About the rectangle's centre (a Plane feature's square is about the plane's origin).
    let center = if own_square {
        Vec3::ZERO
    } else {
        to_vec3(f.u) * s.plane_center.x + to_vec3(f.v) * s.plane_center.y
    };
    let corner_world = to_vec3(f.origin) + center + w * ext(w) - u * ext(u);
    let corner = rect.to_screen(v.project(corner_world)) - rect.0.min;
    let size = inner_node.size() * inner_node.inverse_scale_factor();
    // Clip to the viewport: hide the label once its corner leaves it (it would otherwise draw
    // over the toolbar).
    let screen_corner = corner + rect.0.min;
    let far = screen_corner
        + v.project_vector(u) * v.scale * (size.x + 4.0)
        + v.project_vector(-w) * v.scale * (size.y + 2.0);
    if !(rect.0.contains(screen_corner) && rect.0.contains(far)) {
        vis.set_if_neq(Visibility::Hidden);
    }
    crate::viewport::place_affine(
        &mut node,
        &mut transform,
        &mut inner_t,
        size,
        corner,
        v.project_vector(u) * v.scale,
        v.project_vector(-w) * v.scale,
        Vec2::new(4.0, 2.0),
    );
}

#[cfg(test)]
mod tests {
    //! The sketch lifecycle through the command layer: each session is one undo step, and
    //! undo/redo move between the states exactly.
    use super::*;

    /// The sketch plane is the default planes' 100 mm square until what is drawn reaches past
    /// it; then it's centred on what is drawn, a quarter larger, and never under 100 mm.
    #[test]
    fn the_sketch_plane_follows_what_is_drawn() {
        let h = crate::viewport::PLANE_HALF;
        let square = (Vec2::ZERO, Vec2::splat(h));
        assert_eq!(plane_rect(square, None), square);
        // Inside: the square.
        let small = (Vec2::new(-10.0, -5.0), Vec2::new(40.0, 20.0));
        assert_eq!(plane_rect(square, Some(small)), square);
        // Past it: centred on it, 25% larger.
        let (c, e) = plane_rect(
            square,
            Some((Vec2::new(0.0, -100.0), Vec2::new(200.0, 100.0))),
        );
        assert_eq!(c, Vec2::new(100.0, 0.0));
        assert_eq!(e, Vec2::new(125.0, 125.0));
        // A long thin line: still 100 mm across.
        let (_, e) = plane_rect(square, Some((Vec2::new(0.0, 0.0), Vec2::new(300.0, 0.0))));
        assert_eq!(e, Vec2::new(187.5, h));

        // A circle reaches its radius beyond its centre; an arc its radius.
        let mut g = cadrs_sketch::Sketch::default();
        let c = g.add_point(cadrs_sketch::Vec2::new(60.0, 0.0));
        g.curves.insert(cadrs_sketch::Curve {
            kind: cadrs_sketch::CurveKind::Circle {
                center: c,
                radius: 20.0,
            },
            construction: false,
        });
        assert_eq!(
            contents_bounds(&g),
            Some((Vec2::new(40.0, -20.0), Vec2::new(80.0, 20.0)))
        );
    }
    use cadrs_core::Document;
    use cadrs_core::commands::EditSketch;
    use cadrs_sketch::{SketchOp, Vec2 as SVec2};

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, bevy::state::app::StatesPlugin));
        app.init_state::<AppState>()
            .add_sub_state::<PartStudioMode>()
            .init_resource::<Selection>()
            .init_resource::<ViewportView>()
            .init_resource::<ViewportRect>()
            .init_resource::<ActiveSketchTool>()
            .init_resource::<SketchViewSettings>()
            .insert_resource(Theme::default())
            .insert_resource(ActiveDocument::new(Document::new("Doc")));
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(AppState::Document);
        app.update();
        app
    }

    /// #797: an inserted drawing turns off the constraint glyphs and the point markers, and
    /// nothing else.
    #[test]
    fn an_inserted_drawing_turns_off_glyphs_and_points() {
        let mut s = SketchViewSettings::default();
        s.declutter_for_drawing();
        assert_eq!(
            s,
            SketchViewSettings {
                show_constraints: false,
                show_points: false,
                ..SketchViewSettings::default()
            }
        );
    }

    /// #797: the Show points and Show regions rows set their switches, on by default, and
    /// leave the others as they were.
    #[test]
    fn show_points_and_regions_rows_set_their_switches() {
        let mut app = app();
        app.add_observer(on_checkbox);
        assert!(app.world().resource::<SketchViewSettings>().show_points);
        assert!(app.world().resource::<SketchViewSettings>().show_regions);
        let points = app.world_mut().spawn(SketchOption::ShowPoints).id();
        let regions = app.world_mut().spawn(SketchOption::ShowRegions).id();
        for (entity, checked) in [(points, false), (regions, false)] {
            app.world_mut().trigger(CheckboxChange { entity, checked });
        }
        let s = *app.world().resource::<SketchViewSettings>();
        assert_eq!(
            s,
            SketchViewSettings {
                show_points: false,
                show_regions: false,
                ..SketchViewSettings::default()
            }
        );
        app.world_mut().trigger(CheckboxChange {
            entity: regions,
            checked: true,
        });
        let s = *app.world().resource::<SketchViewSettings>();
        assert!(!s.show_points && s.show_regions);
    }

    fn draw_line(world: &mut World) {
        let s = world.resource::<SketchSession>().clone();
        world
            .resource_mut::<ActiveDocument>()
            .execute(&EditSketch {
                element: s.element,
                feature: s.feature,
                op: SketchOp::AddPolyline {
                    points: vec![SVec2::new(0.0, 0.0), SVec2::new(20.0, 5.0)],
                    closed: false,
                    construction: false,
                    label: "Add line",
                },
            })
            .unwrap();
    }

    fn edit(world: &mut World, op: SketchOp) {
        let s = world.resource::<SketchSession>().clone();
        world
            .resource_mut::<ActiveDocument>()
            .execute(&EditSketch {
                element: s.element,
                feature: s.feature,
                op,
            })
            .unwrap();
    }

    /// Whether the sketch's line (drawn by `draw_line`, scaled by `k`) is in the view the app
    /// is going to, and how long it is drawn there (px).
    fn line_seen(world: &World, k: f32) -> (bool, f32) {
        let view = world.resource::<ViewportView>().target();
        let half = world.resource::<ViewportRect>().0.size() / 2.0;
        let f = PlaneRef::Top.frame();
        let end = (to_vec3(f.u) * 20.0 + to_vec3(f.v) * 5.0) * k;
        let (a, b) = (view.project(Vec3::ZERO), view.project(end));
        let inside = |p: Vec2| p.abs().cmple(half).all();
        (inside(a) && inside(b), a.distance(b))
    }

    /// Issue #557: a sketch that a change takes out of the view, or shrinks to a speck, is
    /// zoomed to fit; one that someone moved out of view themselves is left where it is.
    #[test]
    fn the_view_follows_a_sketch_that_outgrows_it() {
        let mut app = app();
        app.add_systems(Update, follow_sketch);
        app.init_resource::<crate::viewport::ActiveKind>()
            .insert_resource(crate::viewport::PlanesVisible([false; 3]))
            .init_resource::<crate::viewport::DialogInset>();
        let w = app.world_mut();
        begin_sketch(w);
        set_plane(w, Some(PlaneRef::Top));
        draw_line(w);
        app.update();
        let start = app.world().resource::<ViewportView>().target();
        assert!(line_seen(app.world(), 1.0).0, "the line starts in view");

        // Grown a thousand times (as a typed dimension does): out of the view, so fitted.
        let scale = |app: &mut App, factor: f64| {
            edit(
                app.world_mut(),
                SketchOp::Scale {
                    center: SVec2::new(0.0, 0.0),
                    factor,
                },
            );
            app.update();
        };
        scale(&mut app, 1000.0);
        let (inside, px) = line_seen(app.world(), 1000.0);
        assert!(inside && px > 200.0, "fitted: {inside}, {px} px");
        let grown = app.world().resource::<ViewportView>().target();
        assert!(grown.scale > start.scale * 10.0);

        // Shrunk to a speck: fitted again.
        scale(&mut app, 1e-5);
        let (inside, px) = line_seen(app.world(), 0.01);
        assert!(inside && px > 200.0, "fitted: {inside}, {px} px");

        // A change that keeps it in view leaves the view alone.
        let before = app.world().resource::<ViewportView>().target();
        scale(&mut app, 1.2);
        assert_eq!(app.world().resource::<ViewportView>().target(), before);

        // Panned out of view by hand: a change doesn't bring the view back.
        let mut away = before;
        away.focus += away.right() * 1e4;
        *app.world_mut().resource_mut::<ViewportView>() = ViewportView {
            view: away,
            ..default()
        };
        app.update();
        scale(&mut app, 1.0 / 1.2);
        assert_eq!(app.world().resource::<ViewportView>().target(), away);

        // Nor does a change made while a button is held (a drag); it is judged on release.
        *app.world_mut().resource_mut::<ViewportView>() = ViewportView {
            view: before,
            ..default()
        };
        app.update();
        app.init_resource::<ButtonInput<MouseButton>>();
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        scale(&mut app, 1000.0);
        assert_eq!(app.world().resource::<ViewportView>().target(), before);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .release(MouseButton::Left);
        app.update();
        assert_ne!(app.world().resource::<ViewportView>().target(), before);

        // Geometry taken away (an undo) leaves the view too, however small what is left.
        scale(&mut app, 1e-4);
        edit(
            app.world_mut(),
            SketchOp::AddPolyline {
                points: vec![SVec2::new(0.0, 0.0), SVec2::new(300.0, 100.0)],
                closed: false,
                construction: false,
                label: "Add line",
            },
        );
        app.update();
        let wide = app.world().resource::<ViewportView>().target();
        app.world_mut().resource_mut::<ActiveDocument>().undo();
        app.update();
        assert!(
            line_seen(app.world(), 1e-3).1 < 1.0,
            "the line left is a speck"
        );
        assert_eq!(app.world().resource::<ViewportView>().target(), wide);
    }

    fn curves(world: &World) -> Vec<usize> {
        let d = world.resource::<ActiveDocument>();
        d.doc.elements[0]
            .features()
            .iter()
            .filter_map(|f| f.sketch().map(|s| s.geometry.curves.len()))
            .collect()
    }

    #[test]
    fn an_accepted_sketch_stays_selected_for_the_part_tools() {
        let mut app = app();
        let w = app.world_mut();
        begin_sketch(w);
        set_plane(w, Some(PlaneRef::Top));
        draw_line(w);
        let feature = w.resource::<SketchSession>().feature;
        accept_sketch(w);
        assert_eq!(w.resource::<Selection>().0, vec![Pick::Feature(feature)]);
        // Extrude and Revolve take it as their profile.
        w.init_resource::<crate::parts::PartCache>();
        let picks = w.resource::<Selection>().0.clone();
        let pre = crate::extrude::preselected(w, &picks).expect("the sketch is preselected");
        assert_eq!(pre.sketches, vec![feature]);

        // Closing it by leaving (another tool, another tab) does not select it.
        edit_sketch(w, feature);
        finish_session(w);
        assert!(w.resource::<Selection>().0.is_empty());
    }

    #[test]
    fn a_sketch_session_is_one_undo_step() {
        let mut app = app();
        let w = app.world_mut();
        begin_sketch(w);
        // The insertion cannot be undone while the dialog is open.
        assert_eq!(w.resource::<SketchSession>().undo_floor(), 1);
        set_plane(w, Some(PlaneRef::Top));
        draw_line(w);
        draw_line(w);
        assert_eq!(curves(w), [2]);
        accept_sketch(w);
        let d = w.resource::<ActiveDocument>();
        assert_eq!(d.history.undo_len(), 1);
        assert_eq!(d.history.undo_label(), Some("Insert Sketch 1"));
        let after = d.doc.clone();
        w.resource_mut::<ActiveDocument>().undo();
        assert_eq!(curves(w), Vec::<usize>::new());
        w.resource_mut::<ActiveDocument>().redo();
        assert_eq!(w.resource::<ActiveDocument>().doc, after);

        // Editing it again is one "Edit Sketch 1" step.
        let feature = after.elements[0].features()[0].id;
        edit_sketch(w, feature);
        draw_line(w);
        accept_sketch(w);
        let d = w.resource::<ActiveDocument>();
        assert_eq!(d.history.undo_label(), Some("Edit Sketch 1"));
        assert_eq!(curves(w), [3]);
        w.resource_mut::<ActiveDocument>().undo();
        assert_eq!(w.resource::<ActiveDocument>().doc, after);
    }

    /// Issue #265: with *View normal to the sketch plane* on, the view turns normal to the sketch
    /// plane once a sketch has one, picked after it started or opened for editing; off (the
    /// default, as in Onshape), the view stays where it is.
    #[test]
    fn the_view_turns_to_the_sketch_plane_only_when_preferred() {
        use crate::preferences_ui::LocalPreferences;
        let facing = |w: &World| w.resource::<ViewportView>().target().back();
        let square_to = |w: &World, n: Vec3| facing(w).distance(n) < 1e-4;
        for on in [false, true] {
            let mut app = app();
            let w = app.world_mut();
            let prefs = cadrs_core::preferences::Preferences {
                sketch_view_normal: on,
                ..Default::default()
            };
            w.insert_resource(LocalPreferences(prefs));
            let start = facing(w);
            assert!(!square_to(w, Vec3::Z) && !square_to(w, -Vec3::Y));

            begin_sketch(w);
            assert_eq!(facing(w), start, "no plane yet: nothing to turn to");
            set_plane(w, Some(PlaneRef::Top));
            assert_eq!(square_to(w, Vec3::Z), on);
            accept_sketch(w);

            // Opened for editing, from another view (Front's).
            let feature = w.resource::<ActiveDocument>().doc.elements[0].features()[0].id;
            let front = w.resource::<ViewportView>().view.normal_to(-Vec3::Y);
            let mut v = w.resource_mut::<ViewportView>();
            v.view = front;
            v.animation = None;
            edit_sketch(w, feature);
            assert_eq!(square_to(w, Vec3::Z), on);
            assert_eq!(square_to(w, -Vec3::Y), !on);
        }
    }

    /// #673, #646: by default a sketch started on a plane turned in itself (a rotated mate
    /// connector's) is looked at with its own axes along the screen's, new or opened again.
    #[test]
    fn the_view_turns_square_to_a_turned_sketch_plane() {
        use crate::preferences_ui::LocalPreferences;
        let mut app = app();
        let w = app.world_mut();
        w.init_resource::<LocalPreferences>();
        let (s, c) = 30f64.to_radians().sin_cos();
        let frame = cadrs_sketch::PlaneFrame {
            origin: [5.0, 0.0, 10.0],
            u: [c, s, 0.0],
            v: [-s, c, 0.0],
        };
        let plane = PlaneRef::Feature(cadrs_sketch::FeaturePlane::new(uuid::Uuid::new_v4(), frame));
        let (u, v) = (to_vec3(frame.u), to_vec3(frame.v));
        let square = |w: &World| {
            let view = w.resource::<ViewportView>().target();
            view.back().distance(Vec3::Z) < 1e-4
                && view.right().distance(u) < 1e-4
                && view.up().distance(v) < 1e-4
        };
        assert!(!square(w));
        begin_sketch_on(w, Some(plane));
        assert!(square(w), "a new sketch on a plane");
        accept_sketch(w);

        let feature = w.resource::<ActiveDocument>().doc.elements[0].features()[0].id;
        let mut view = w.resource_mut::<ViewportView>();
        view.view = crate::camera::ViewState::standard(crate::camera::StandardView::Isometric);
        view.animation = None;
        edit_sketch(w, feature);
        assert!(square(w), "a sketch opened for editing");
        // N from a view turned a little: back to the same.
        let mut view = w.resource_mut::<ViewportView>();
        view.view.rotate_screen(20.0, -15.0);
        view.animation = None;
        crate::viewport::normal_to_sketch(w);
        assert!(square(w), "N");
    }

    /// The Construction button and Q (issue #45, like Onshape): with a curve selected they make
    /// it construction geometry as one undoable command, leaving the mode alone; with nothing
    /// selected they flip the mode for new geometry.
    #[test]
    fn construction_toggles_the_selection_or_the_mode() {
        use crate::sketch_tools::{SketchSelection, toggle_construction, world_sketch};
        use cadrs_sketch::SketchEntity;
        let mut app = app();
        app.init_resource::<SketchSelection>();
        let w = app.world_mut();
        begin_sketch(w);
        set_plane(w, Some(PlaneRef::Top));
        draw_line(w);
        let curve = world_sketch(w).unwrap().curves.keys().next().unwrap();
        let is_construction = |w: &World| world_sketch(w).unwrap().curves[curve].construction;

        toggle_construction(w);
        assert!(w.resource::<ActiveSketchTool>().construction);
        assert!(!is_construction(w));

        w.resource_mut::<SketchSelection>().0 = vec![SketchEntity::Curve(curve)];
        toggle_construction(w);
        assert!(is_construction(w));
        assert!(
            w.resource::<ActiveSketchTool>().construction,
            "the mode is left alone"
        );
        w.resource_mut::<ActiveDocument>().undo();
        assert!(!is_construction(w));
        w.resource_mut::<ActiveDocument>().redo();
        assert!(is_construction(w));
        // All construction already: back to regular geometry.
        toggle_construction(w);
        assert!(!is_construction(w));
    }

    /// #802: the Construction button is lit for the Offset tool's own Construction option
    /// there, whatever the selection (its picked chain) or the drawing mode is; elsewhere for an
    /// all-construction selection, else the mode.
    #[test]
    fn the_construction_button_follows_the_offset_tools_option() {
        use crate::sketch_edit_tools::OffsetTool;
        let mut sketch = cadrs_sketch::Sketch::new();
        cadrs_sketch::SketchOp::AddCircle {
            center: cadrs_sketch::Vec2::new(0.0, 0.0),
            radius: 5.0,
            construction: true,
        }
        .apply(&mut sketch)
        .unwrap();
        let curves: Vec<_> = sketch.curves.keys().collect();
        let tool = |tool, construction| ActiveSketchTool { tool, construction };
        let off = |construction| {
            let mut off = OffsetTool::default();
            off.construction = construction;
            off
        };
        let lit = |t: &ActiveSketchTool, o: &OffsetTool, c: &[_]| {
            construction_lit(t, Some(o), Some(&sketch), c)
        };
        let offset = tool(SketchTool::Offset, true);
        assert!(
            !lit(&offset, &off(false), &curves),
            "the mode and selection don't count"
        );
        assert!(lit(&tool(SketchTool::Offset, false), &off(true), &[]));
        let line = tool(SketchTool::Line, false);
        assert!(
            lit(&line, &off(false), &curves),
            "an all-construction selection"
        );
        assert!(
            !lit(&line, &off(true), &[]),
            "the Offset option only counts in Offset"
        );
    }

    #[test]
    fn cancel_is_undoable() {
        let mut app = app();
        let w = app.world_mut();
        begin_sketch(w);
        set_plane(w, Some(PlaneRef::Front));
        draw_line(w);
        cancel_sketch(w);
        assert_eq!(curves(w), Vec::<usize>::new());
        assert_eq!(
            w.resource::<ActiveDocument>().history.undo_label(),
            Some("Cancel Sketch 1")
        );
        // Undo (the toast's Restore) brings the sketch back.
        w.resource_mut::<ActiveDocument>().undo();
        assert_eq!(curves(w), [1]);
        // An empty sketch with no plane leaves no trace.
        let mut app = self::app();
        let w = app.world_mut();
        begin_sketch(w);
        cancel_sketch(w);
        assert_eq!(w.resource::<ActiveDocument>().history.undo_len(), 0);
    }

    #[test]
    fn the_restore_toast_stays_about_twelve_seconds() {
        use bevy::time::TimeUpdateStrategy;
        use std::time::Duration;
        let mut app = app();
        app.add_plugins(cadrs_ui::toast::ToastPlugin)
            .add_message::<bevy::picking::pointer::PointerInput>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                200,
            )));
        let toasts = |app: &mut App| {
            let mut q = app.world_mut().query::<&cadrs_ui::toast::Toast>();
            q.iter(app.world()).count()
        };
        let w = app.world_mut();
        begin_sketch(w);
        set_plane(w, Some(PlaneRef::Top));
        draw_line(w);
        cancel_sketch(w);
        app.update();
        assert_eq!(toasts(&mut app), 1);
        // Still offered after 10 s (virtual time steps of 0.2 s) ...
        for _ in 0..50 {
            app.update();
        }
        assert_eq!(toasts(&mut app), 1);
        // ... gone by 16 s.
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(toasts(&mut app), 0);
        assert!((10.0..=15.0).contains(&RESTORE_TOAST_SECONDS));
    }

    #[test]
    fn leaving_a_sketch_keeps_renames_made_while_it_was_open() {
        use cadrs_core::commands::{RenameDocument, RenameElement};
        for with_geometry in [false, true] {
            let mut app = app();
            let w = app.world_mut();
            begin_sketch(w);
            if with_geometry {
                set_plane(w, Some(PlaneRef::Top));
                draw_line(w);
            }
            let ps = w.resource::<SketchSession>().element;
            {
                let mut d = w.resource_mut::<ActiveDocument>();
                d.execute(&RenameDocument {
                    name: "Bracket v2".into(),
                })
                .unwrap();
                d.execute(&RenameElement {
                    id: ps,
                    name: "Plate".into(),
                })
                .unwrap();
            }
            // Going back to the documents page finishes the session (accept, else cancel).
            finish_session(w);
            let d = w.resource::<ActiveDocument>();
            assert_eq!(d.doc.name, "Bracket v2", "with geometry: {with_geometry}");
            assert_eq!(d.doc.elements[0].name, "Plate");
            assert_eq!(curves(w), if with_geometry { vec![1] } else { vec![] });
            // Undo takes the sketch back first, then the renames, one at a time.
            let mut d = w.resource_mut::<ActiveDocument>();
            if with_geometry {
                d.undo();
                assert_eq!(d.doc.name, "Bracket v2");
                assert!(d.doc.elements[0].features().is_empty());
            }
            d.undo();
            assert_eq!(d.doc.elements[0].name, "CAD Studio 1");
            d.undo();
            assert_eq!(d.doc.name, "Doc");
        }
    }

    #[test]
    fn picking_the_plane_is_an_undo_step() {
        let mut app = app();
        let w = app.world_mut();
        begin_sketch(w);
        set_plane(w, Some(PlaneRef::Top));
        let s = w.resource::<SketchSession>().clone();
        let d = w.resource::<ActiveDocument>();
        assert!(d.history.undo_len() > s.undo_floor(), "undo is enabled");
        w.resource_mut::<ActiveDocument>().undo();
        let d = w.resource::<ActiveDocument>();
        let plane = d.doc.elements[0].features()[0].sketch().unwrap().plane;
        assert_eq!(plane, None);
    }

    #[test]
    fn deleting_selected_features_is_one_step() {
        let mut app = app();
        let w = app.world_mut();
        for _ in 0..2 {
            begin_sketch(w);
            set_plane(w, Some(PlaneRef::Top));
            draw_line(w);
            accept_sketch(w);
        }
        let ids: Vec<FeatureId> = w.resource::<ActiveDocument>().doc.elements[0]
            .features()
            .iter()
            .map(|f| f.id)
            .collect();
        let before = w.resource::<ActiveDocument>().doc.clone();
        delete_features(w, &ids);
        let d = w.resource::<ActiveDocument>();
        assert!(d.doc.elements[0].features().is_empty());
        assert_eq!(d.history.undo_label(), Some("Delete 2 features"));
        w.resource_mut::<ActiveDocument>().undo();
        assert_eq!(w.resource::<ActiveDocument>().doc, before);
    }

    /// Delete with a part selected (and no feature) adds a Delete part feature, as the Parts
    /// list's Delete… does, in one undo step.
    #[test]
    fn delete_key_deletes_the_selected_parts() {
        use bevy::input::keyboard::{Key, KeyboardInput};
        use cadrs_core::samples::step_stool as ss;
        let mut active = ActiveDocument::new(ss::document().unwrap());
        active.active = Some(ss::LARGE_STUDIO);
        let count = active.active_element().unwrap().features().len();
        let mut app = App::new();
        app.add_message::<KeyboardInput>()
            .insert_resource(active)
            .insert_resource(Selection(vec![Pick::Part(ss::LARGE_FRAME_BAR)]))
            .insert_resource(crate::viewport::ActiveKind::PartStudio)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<InputFocus>()
            .add_systems(Update, modeling_keys);
        app.world_mut().write_message(KeyboardInput {
            key_code: KeyCode::Delete,
            logical_key: Key::Delete,
            state: ButtonState::Pressed,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        });
        app.update();
        let d = app.world().resource::<ActiveDocument>();
        let features = d.active_element().unwrap().features();
        assert_eq!(features.len(), count + 1);
        assert_eq!(d.history.undo_len(), 1);
        assert!(app.world().resource::<Selection>().0.is_empty());
    }
}

#[cfg(test)]
mod toolbar_tests {
    //! T1: a toolbar button or shortcut whose tool cadrs does not have is disabled, not a
    //! silent no-op (`intro-to-sketching-gaps.md`).
    use super::*;

    #[test]
    fn unimplemented_tools_are_disabled_and_their_keys_do_nothing() {
        use SketchTool as T;
        // #346: Pattern is built (Linear and Circular).
        assert!(T::Pattern.implemented());
        assert!(SketchToolButton::Tool(T::Pattern).implemented());
        assert!(T::Spline.implemented());
        for t in [
            T::Line,
            T::CornerRectangle,
            T::CenterRectangle,
            T::Circle,
            T::Arc,
            T::TangentArc,
            T::CenterArc,
            T::Offset,
            T::Mirror,
            T::Pattern,
            T::CircularPattern,
            T::Dimension,
            T::Constrain(ConstraintKind::Symmetric),
            // T3.
            T::MidpointLine,
            T::AlignedRectangle,
            T::ThreePointCircle,
            T::Ellipse,
            T::EllipseAxes,
            T::Polygon,
            T::CircumscribedPolygon,
            T::Slot,
            T::Point,
            T::Fillet,
            T::Chamfer,
            T::CurvatureFillet,
            // T4.
            T::Trim,
            T::Extend,
            T::Split,
            T::Constrain(ConstraintKind::Normal),
            // T5.
            T::Use,
            T::Intersection,
            T::Text,
            T::Constrain(ConstraintKind::Pierce),
            // #346.
            T::Pattern,
            T::CircularPattern,
        ] {
            assert!(t.implemented(), "{t:?}");
        }
        // Every variant a dropdown lists works (no enabled item that does nothing).
        for family in [
            T::Line,
            T::CornerRectangle,
            T::Circle,
            T::Polygon,
            T::Fillet,
            T::Trim,
            T::Offset,
            T::Pattern,
        ] {
            for v in tool_variants(family) {
                let tool = v.1.expect("every variant is a tool");
                assert!(tool.implemented(), "{tool:?}");
                assert_eq!(tool.family(), family, "{tool:?}");
            }
        }
        // T3: Shift+F is the sketch fillet, Shift+S the point.
        assert_eq!(SketchTool::from_key(KeyCode::KeyF, true), Some(T::Fillet));
        assert_eq!(SketchTool::from_key(KeyCode::KeyS, true), Some(T::Point));
        assert!(SketchToolButton::Construction.implemented());
        // T4: M is Trim, X Extend, Shift+K Normal.
        assert_eq!(SketchTool::from_key(KeyCode::KeyM, false), Some(T::Trim));
        assert_eq!(SketchTool::from_key(KeyCode::KeyX, false), Some(T::Extend));
        assert_eq!(
            SketchTool::from_key(KeyCode::KeyK, true),
            Some(T::Constrain(ConstraintKind::Normal))
        );
        // T5: U is Use, Shift+G Pierce; Shift+U (Curvature) does nothing.
        assert_eq!(SketchTool::from_key(KeyCode::KeyU, false), Some(T::Use));
        assert_eq!(
            SketchTool::from_key(KeyCode::KeyG, true),
            Some(T::Constrain(ConstraintKind::Pierce))
        );
        assert_eq!(
            SketchTool::from_key(KeyCode::KeyU, true),
            Some(T::Constrain(ConstraintKind::Curvature))
        );
        assert_eq!(SketchTool::from_key(KeyCode::KeyO, false), Some(T::Offset));
        assert_eq!(
            SketchTool::from_key(KeyCode::KeyQ, true),
            Some(T::Constrain(ConstraintKind::Symmetric))
        );
        // The Constraints menu: every row works (Curvature since the Final re-audit).
        assert!(CONSTRAINT_VARIANTS.iter().all(|v| v.1.is_some()));
        for v in CONSTRAINT_VARIANTS.iter().filter_map(|v| v.1) {
            assert!(v.implemented());
        }
    }

    #[test]
    fn the_sketch_toolbar_disables_unimplemented_buttons() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Theme::default())
            .init_resource::<ActiveSketchTool>()
            .insert_resource(SketchSession {
                element: ElementId::new(),
                feature: FeatureId::new(),
                is_new: true,
                mark: 0,
                before: None,
                waiting_for_plane: false,
                plane_extent: Vec2::ONE,
                plane_center: Vec2::ZERO,
                prompted: false,
                show_final: false,
                connector_pick: false,
                made_connectors: Vec::new(),
                replaced_plane: None,
            })
            .add_systems(Update, sync_sketch_toolbar);
        let theme = Theme::default();
        app.world_mut()
            .commands()
            .spawn(Node::default())
            .with_children(|tb| sketch_toolbar(tb, &theme));
        app.world_mut().flush();
        app.update();
        app.update();
        let mut q = app
            .world_mut()
            .query::<(&SketchToolButton, Has<InteractionDisabled>)>();
        let buttons: Vec<(SketchToolButton, bool)> =
            q.iter(app.world()).map(|(b, d)| (*b, d)).collect();
        assert!(buttons.len() >= 18, "{}", buttons.len());
        for (b, disabled) in buttons {
            assert_eq!(disabled, !b.implemented(), "{b:?}");
        }
    }

    /// The one Draw tab's groups and tools, from left to right, and which of them show.
    #[test]
    fn the_draw_tab_is_in_order() {
        let shown: Vec<(&str, Vec<&str>)> = TOOL_GROUPS
            .iter()
            .map(|(group, featured, tools)| {
                (*group, tools.iter().take(*featured).map(|t| t.0).collect())
            })
            .collect();
        assert_eq!(
            shown,
            [
                (
                    "draw",
                    vec!["sketch-line", "sketch-rectangle", "sketch-circle"]
                ),
                (
                    "modify",
                    vec![
                        "sketch-fillet",
                        "sketch-trim",
                        "sketch-offset",
                        "sketch-mirror"
                    ]
                ),
                ("project", vec!["sketch-use", "sketch-intersection"]),
                ("", vec!["sketch-dimension", "sketch-constraints"]),
            ]
        );
        // The arcs are in Line's menu, and every other tool is in a group with a menu.
        let line: Vec<_> = tool_variants(SketchTool::Line)
            .iter()
            .filter_map(|v| v.1)
            .collect();
        for arc in [
            SketchTool::Arc,
            SketchTool::TangentArc,
            SketchTool::CenterArc,
        ] {
            assert!(line.contains(&arc), "{arc:?}");
        }
        for (group, featured, tools) in TOOL_GROUPS {
            assert!(!group.is_empty() || tools.len() <= *featured);
        }
    }

    /// Every button's name is one word, whichever of its variants it holds.
    #[test]
    fn the_sketch_buttons_names_are_one_word() {
        for (name, _, _, _, button) in TOOL_GROUPS.iter().flat_map(|g| g.2) {
            let held = match button {
                SketchToolButton::Tool(t) => tool_variants(t.family())
                    .iter()
                    .filter_map(|v| v.1)
                    .chain([*t])
                    .map(SketchToolButton::Tool)
                    .collect(),
                b => vec![*b],
            };
            for b in held {
                let label = tr(button_label(b));
                assert!(!label.contains([' ', '-']), "{name}: {label:?}");
            }
        }
    }

    /// A button is named after the variant it holds, with that one's key: Line's says Arc once
    /// an arc was drawn.
    #[test]
    fn a_button_is_named_after_the_tool_it_holds() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Theme::default())
            .init_resource::<ActiveSketchTool>()
            .add_systems(Update, (sync_sketch_toolbar, name_held_tools).chain());
        let theme = Theme::default();
        app.world_mut()
            .commands()
            .spawn(Node::default())
            .with_children(|tb| sketch_toolbar(tb, &theme));
        app.world_mut().flush();
        let mut face = |tool: SketchTool, button: &str| {
            app.world_mut().resource_mut::<ActiveSketchTool>().tool = tool;
            app.update();
            let mut q = app.world_mut().query::<(&Name, &cadrs_ui::ToolFace)>();
            let (_, f) = q
                .iter(app.world())
                .find(|(n, _)| n.as_str() == button)
                .expect("the button");
            (f.label.clone(), f.shortcut.clone())
        };
        let named = |label: &str, key: &str| {
            let key = (!key.is_empty()).then(|| key.to_string());
            (label.to_string(), key)
        };
        assert_eq!(face(SketchTool::Select, "sketch-line"), named("Line", "L"));
        assert_eq!(face(SketchTool::Arc, "sketch-line"), named("Arc", "A"));
        assert_eq!(
            face(SketchTool::TangentArc, "sketch-line"),
            named("Arc", "")
        );
        assert_eq!(face(SketchTool::Line, "sketch-line"), named("Line", "L"));
        assert_eq!(
            face(SketchTool::Chamfer, "sketch-fillet"),
            named("Chamfer", "")
        );
        assert_eq!(
            face(
                SketchTool::Constrain(ConstraintKind::Equal),
                "sketch-constraints"
            ),
            named("Constraints", "E")
        );
        assert_eq!(
            face(SketchTool::Select, "sketch-point"),
            named("Point", "Shift+S")
        );
    }

    /// #911: a group's menu lists a button's variants (the button's [`cadrs_ui::ToolSubmenu`]),
    /// and one picked there becomes the tool.
    #[test]
    fn a_groups_menu_reaches_every_variant() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .insert_resource(Theme::default())
            .init_resource::<ActiveSketchTool>();
        let theme = Theme::default();
        app.world_mut()
            .commands()
            .spawn(Node::default())
            .with_children(|tb| sketch_toolbar(tb, &theme));
        app.world_mut().flush();
        let mut q = app
            .world_mut()
            .query::<(Entity, &SketchToolButton, Option<&cadrs_ui::ToolSubmenu>)>();
        let buttons: Vec<_> = q
            .iter(app.world())
            .map(|(e, b, m)| (e, *b, m.copied()))
            .collect();
        let mut pattern = None;
        let mut grouped = 0;
        for (e, b, submenu) in buttons {
            let SketchToolButton::Tool(t) = b else {
                continue;
            };
            let variants = tool_variants(t.family());
            if variants.is_empty() || matches!(t, SketchTool::Constrain(_)) {
                assert!(submenu.is_none(), "{t:?}");
                continue;
            }
            let listed: Vec<String> = (submenu.expect("its variants").0)()
                .into_entries()
                .into_iter()
                .filter_map(|entry| match entry {
                    cadrs_ui::MenuEntry::Item(item) => Some(item.name().to_string()),
                    _ => None,
                })
                .collect();
            let want: Vec<&str> = variants.iter().map(|v| v.0).collect();
            assert_eq!(listed, want, "{t:?}");
            grouped += 1;
            if t == SketchTool::Pattern {
                pattern = Some(e);
            }
        }
        assert_eq!(grouped, 9);
        let pattern = pattern.expect("the Pattern button");
        app.world_mut().trigger(cadrs_ui::ToolMenuPick {
            entity: pattern,
            item: "sketch-variant-circular-pattern".into(),
        });
        app.world_mut().flush();
        assert_eq!(
            app.world().resource::<ActiveSketchTool>().tool,
            SketchTool::CircularPattern
        );
        assert_eq!(
            app.world().get::<SketchToolButton>(pattern),
            Some(&SketchToolButton::Tool(SketchTool::CircularPattern))
        );
    }
}
