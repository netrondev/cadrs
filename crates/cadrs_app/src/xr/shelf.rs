//! The tool shelf: on the other hand's side, the tools for what is being done now, as large
//! buttons with their names, and above them one line saying what to do next. They are the
//! toolbar's own buttons ([`crate::search_tools`]): the same tools, icons, names and greying,
//! without the menus and small targets of a toolbar made for a mouse. The rest of the tools are
//! on the monitor.

use bevy::input::keyboard::Key;
use bevy::prelude::*;
use cadrs_core::FeatureId;
use cadrs_core::document::{BodyType, BooleanOp, EndType};
use cadrs_harness::keys::KeySpec;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::prelude::*;
use cadrs_ui::{FeatureDialogAccept, FeatureDialogCancel, FeatureDialogState};

use super::keyboard::VrKeys;
use super::{SideInterface, Station, vr_on};
use crate::search_tools::{Launch, ToolEntry, gather, launch_tool, toolbar_tools};
use crate::sketch::{ActiveSketchTool, SketchSession, SketchTool};
use crate::sketch_tools::{DrawState, SketchDraw, SketchSelection};
use crate::viewport::{ActiveKind, Selection};

/// Three columns of buttons, 6 cm by 4 cm each in the room, between the board's edge (30° to
/// the side) and the edge of a headset's view (50°).
pub(super) const SHELF: SideInterface = SideInterface {
    name: "vr-shelf",
    pixels: UVec2::new(470, 1010),
    width: 0.21,
    layer: 16,
    order: super::EYE_ORDER - 4,
    station: Station {
        ahead: 0.48,
        beside: -0.435,
        below: 0.28,
    },
};
const BUTTON: Vec2 = Vec2::new(146.0, 82.0);
const GAP: f32 = 8.0;
const HINT_FONT: f32 = 21.0;
const HINT_HEIGHT: f32 = 84.0;
/// A label may take two lines.
const LABEL_FONT: f32 = 19.0;
const ICON: f32 = 26.0;
const HEADING_FONT: f32 = 16.0;
const HEADING_HEIGHT: f32 = 18.0;

/// What is being done: which tools the shelf holds, and what it says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Doing {
    /// A Part Studio with nothing open.
    Modelling,
    Assembling,
    /// A sketch with no plane yet.
    ChoosingPlane,
    Sketching,
    /// A feature's dialog.
    Dialog(Entity),
}

const MODELLING: &[&str] = &[
    "sketch",
    "extrude",
    "revolve",
    "sweep",
    "fillet",
    "chamfer",
    "hole",
    "shell",
    "draft",
    "rib",
    "linear-pattern",
    "circular-pattern",
    "mirror",
    "boolean",
    "split",
    // (Turn over goes with the last part: after Undo and Redo, which stay where they are when an
    // Undo takes it. Redo came to stand in Undo's place, and the next pull undid the Undo.)
    "transform",
    "plane",
    "move-face",
    "fit",
    "undo",
    "redo",
    "turn-over",
    "delete",
];
const ASSEMBLING: &[&str] = &[
    "insert",
    "mate-fastened",
    "mate-revolute",
    "mate-slider",
    "fit",
    "undo",
    "redo",
    "delete",
];
/// The heading over a sketch tool: the first of its group, each of which fills its rows.
fn heading(id: &str) -> Option<&'static str> {
    Some(match id {
        "sketch-variant-line" => "vr-shelf-group-draw",
        "sketch-dimension" => "vr-shelf-group-change",
        "sketch-constraint-horizontal" => "vr-shelf-group-constrain",
        _ => return None,
    })
}

const SKETCHING: &[&str] = &[
    "sketch-variant-line",
    "sketch-variant-corner-rectangle",
    "sketch-variant-center-rectangle",
    "sketch-variant-center-circle",
    "sketch-variant-3-point-arc",
    "sketch-variant-inscribed-polygon",
    "sketch-variant-slot",
    "sketch-point",
    "sketch-construction",
    "sketch-dimension",
    "sketch-variant-fillet",
    "sketch-variant-trim",
    "sketch-variant-offset",
    "sketch-mirror",
    "delete",
    "sketch-constraint-horizontal",
    "sketch-constraint-vertical",
    "sketch-constraint-coincident",
    "sketch-constraint-parallel",
    "sketch-constraint-perpendicular",
    "sketch-constraint-equal",
    "sketch-constraint-tangent",
    "sketch-constraint-concentric",
    "sketch-constraint-midpoint",
    "stop",
    "fit",
    "undo",
    "redo",
    "finish",
];

/// A button on the shelf.
#[derive(Clone, Debug, PartialEq)]
struct Item {
    id: String,
    label: String,
    icon: String,
    enabled: bool,
    /// The tool in use.
    chosen: bool,
    /// The way on (Finish, OK).
    main: bool,
}

#[derive(Resource)]
struct Shelf {
    ui: Entity,
    panel: Entity,
    /// What it shows: the line, whether that says something is wrong, and the buttons.
    hint: String,
    wrong: bool,
    items: Vec<Item>,
    /// The last button pressed: when (s), where the hand pointed, and which.
    pressed: Option<(f32, Option<Vec2>, String)>,
    /// Finish was pressed with a conflict in the sketch, and it was said: again, and it goes on.
    warned: bool,
    /// The conflict in the sketch when a tool was last chosen: it has been told.
    told: Option<cadrs_sketch::solve::Source>,
    /// The letters' sizes of the labels that didn't fit their button at the usual one.
    fitted: std::collections::HashMap<(String, u32), f32>,
}

/// A button's words: the room they have in it (px), and the size of their letters.
#[derive(Component)]
struct Label {
    room: Vec2,
    font: f32,
}

/// The least a label that doesn't fit is made smaller by at once: it is there in a few steps.
const SHRINK: f32 = 0.95;

/// What the letters of words of this size are made smaller by for them to come within the room.
fn smaller(room: Vec2, size: Vec2) -> Option<f32> {
    // (Smaller letters may need a line less, so the height goes down faster than they do.)
    let by = room / size.max(Vec2::ONE);
    let by = by.x.min(by.y.sqrt());
    (by < 1.0).then(|| by.min(SHRINK))
}

/// Words too long for their button are written smaller. (English ones fit; "Горизонтальность" is
/// one word, and ran over the buttons beside it.)
fn fit_labels(
    mut shelf: ResMut<Shelf>,
    mut labels: Query<
        (
            &mut Label,
            &bevy::text::TextLayoutInfo,
            &Text,
            &mut TextFont,
        ),
        Changed<bevy::text::TextLayoutInfo>,
    >,
) {
    for (mut label, laid, text, mut font) in &mut labels {
        let size = laid.size / laid.scale_factor.max(f32::EPSILON);
        let Some(by) = smaller(label.room, size) else {
            continue;
        };
        label.font *= by;
        font.font_size = TextFont::from_font_size(label.font).font_size;
        shelf
            .fitted
            .insert((text.0.clone(), label.room.x as u32), label.font);
    }
}

/// A second pull on the same spot, too soon after the first to have read what took its button's
/// place ("Sketch", where OK was): it is not for that. Notes the press.
fn doubled(world: &mut World, id: &str) -> bool {
    let now = world.resource::<Time>().elapsed_secs();
    let at = world.resource::<super::input::VrPointer>().on_side();
    let last = world
        .resource_mut::<Shelf>()
        .pressed
        .replace((now, at, id.to_string()));
    last.is_some_and(|(then, spot, was)| {
        was != id
            && now - then <= cadrs_ui::inline_edit::DOUBLE_CLICK_TIME
            && spot
                .zip(at)
                .is_some_and(|(a, b)| a.distance(b) <= crate::sketch_tools::DRAG_THRESHOLD)
    })
}

/// How far (m) the panel's inner edge is to the side of the middle.
#[cfg(test)]
pub(super) fn inner_edge() -> f32 {
    SHELF.inner_edge()
}

pub(super) fn build(app: &mut App) {
    app.add_systems(PostStartup, spawn.run_if(vr_on))
        .add_systems(
            Update,
            show.run_if(resource_exists::<Shelf>)
                .after(super::input::Systems),
        )
        .add_systems(
            Update,
            fit_labels.run_if(resource_exists::<Shelf>).before(show),
        )
        // (A new pull of the trigger asks for something else.)
        .add_systems(
            Update,
            crate::refusal::clear
                .run_if(|hands: Query<&super::input::VrHand>| {
                    hands.iter().any(|h| h.rose(|b| b.select))
                })
                .run_if(resource_exists::<Shelf>)
                .after(super::input::Systems)
                .before(super::input::tell_missed),
        )
        .add_systems(
            Update,
            super::input::tell_missed
                .run_if(resource_exists::<Shelf>)
                .after(super::input::Systems)
                .before(show),
        )
        .add_observer(on_button);
}

fn spawn(world: &mut World) {
    let node = Node {
        width: Val::Percent(100.0),
        height: Val::Percent(100.0),
        flex_wrap: FlexWrap::Wrap,
        align_content: AlignContent::FlexStart,
        padding: UiRect::all(Val::Px(GAP)),
        column_gap: Val::Px(GAP),
        row_gap: Val::Px(GAP),
        ..default()
    };
    if let Some((ui, panel)) = SHELF.spawn(world, node) {
        world.insert_resource(Shelf {
            ui,
            panel,
            hint: String::new(),
            wrong: false,
            items: Vec::new(),
            pressed: None,
            warned: false,
            told: None,
            fitted: default(),
        });
    }
}

/// The feature dialog open over the view, not the sketch's own (the shelf is that).
pub(super) fn dialog(world: &mut World) -> Option<Entity> {
    let mut q =
        world.query_filtered::<(Entity, &Name, &InheritedVisibility), With<FeatureDialogState>>();
    q.iter(world)
        .find(|(_, n, v)| v.get() && n.as_str() != "sketch-dialog")
        .map(|(e, ..)| e)
}

fn doing(world: &mut World) -> Option<Doing> {
    if let Some(d) = dialog(world) {
        return Some(Doing::Dialog(d));
    }
    if let Some(s) = world.get_resource::<SketchSession>() {
        return Some(if s.waiting_for_plane {
            Doing::ChoosingPlane
        } else {
            Doing::Sketching
        });
    }
    match world.get_resource::<ActiveKind>()? {
        ActiveKind::PartStudio => Some(Doing::Modelling),
        ActiveKind::Assembly => Some(Doing::Assembling),
        _ => None,
    }
}

/// What is wrong, if anything: why the last thing asked for wasn't done, or what stops what is
/// open from being finished.
fn trouble(world: &World, doing: Doing) -> Option<String> {
    match doing {
        Doing::Dialog(d) => {
            // (Nothing is wrong with nothing, or with half a name.)
            if super::keypad::waits(world) || super::keypad::names_variable(world) {
                return None;
            }
            if number_refused(world, d) {
                let zero = super::keypad::is_zero(world);
                return Some(tr(match super::keypad::wrong_unit(world) {
                    _ if zero => "vr-why-zero",
                    Some(true) => "vr-why-not-angle",
                    Some(false) => "vr-why-not-length",
                    None => "vr-why-value",
                }));
            }
            if let Some((sketch, _)) = open_outline(world) {
                if no_shapes(world) {
                    return Some(tr("vr-why-empty"));
                }
                let guides = world
                    .get_resource::<crate::ActiveDocument>()
                    .and_then(|d| d.active_element()?.feature(sketch)?.sketch())
                    .is_some_and(|s| s.geometry.curves.values().all(|c| c.construction));
                return Some(tr(if guides {
                    "vr-why-construction"
                } else {
                    "vr-why-open"
                }));
            }
            let (_, feature) = crate::variables_ui::edited_feature(world)?;
            // (Nothing is wrong while it waits for what it is to be made of, or for its size.)
            if awaits_pick(world, feature)
                || super::keypad::unshown(world)
                || super::fits::settling(world)
            {
                return None;
            }
            let why = failed(world, feature).filter(|why| !asks(why))?;
            if let Some((size, fits)) = super::fits::instead(world) {
                // (The size may be wrong only for the rest of the face's edges.)
                let says = if takes_a_face(world) {
                    "vr-why-too-large-face"
                } else {
                    "vr-why-too-large"
                };
                return Some(tr_with(says, &[("size", &size), ("fits", &fits)]));
            }
            // (The kernel's word for it is what the operation found, not what to do.)
            if ["Nothing to remove", "Nothing to intersect", NO_PART].contains(&why.as_str()) {
                return Some(tr("vr-why-misses"));
            }
            // (A pull beside an edge takes the face; the size is not what is wrong then.)
            let face = matches!(
                world.get::<Name>(d).map(Name::as_str),
                Some("fillet-dialog" | "chamfer-dialog")
            ) && takes_a_face(world);
            Some(if face {
                tr("vr-why-face")
            } else {
                tr_with("vr-why-failed", &[("reason", &why)])
            })
        }
        Doing::Sketching => {
            let editor = world.get_resource::<crate::sketch_dimension::DimensionEditor>()?;
            if let Some(why) = editor
                .open
                .and_then(|o| world.get::<cadrs_ui::DimEditBox>(o.entity))
                .and_then(|b| b.error.clone())
            {
                // (Less than 40 mm, and a button that says 30: both are true, so say both.)
                let Some((_, mm)) = corner_fits(world) else {
                    return Some(why);
                };
                let units = world.resource::<crate::WorkspaceUnits>().0;
                let size = units.with_unit(mm, cadrs_sketch::units::Quantity::Length);
                return Some(tr_with(
                    "vr-why-corner-fits",
                    &[("reason", &why), ("fits", &size)],
                ));
            }
            let (source, name) = crate::sketch_release::conflict(world)?;
            // (Told already, and another tool chosen since: what that asks for is said too.)
            if world.resource::<Shelf>().told == Some(source)
                && world.resource::<ActiveSketchTool>().tool != SketchTool::Select
            {
                let why = tr_with("vr-why-conflict-still", &[("name", &name)]);
                return Some(format!("{why} {}", tr(hint(world, doing))));
            }
            Some(tr_with("vr-why-conflict", &[("name", &name)]))
        }
        Doing::Modelling => {
            let (_, name, why) = failing(world)?;
            Some(tr_with(
                "vr-why-feature",
                &[("name", &name), ("reason", &why)],
            ))
        }
        _ => None,
    }
}

/// What a Through all says that meets no part.
const NO_PART: &str = "no part lies in the extrude direction";

/// Why `feature` doesn't build, as the parts shown have it.
fn failed(world: &World, feature: FeatureId) -> Option<String> {
    let cache = world.get_resource::<crate::parts::PartCache>()?;
    cache
        .errors
        .get(&feature)
        .map(|why| in_short(why).to_string())
}

/// Whether what a feature says is no fault but what is still to be picked for it ("Select the
/// faces to remove"): every feature that waits for a pick says it so.
fn asks(why: &str) -> bool {
    why.starts_with("Select ")
}

/// What the open dialog's feature says it still wants picked.
fn asked_for(world: &World, doing: Doing) -> Option<String> {
    let Doing::Dialog(d) = doing else { return None };
    let name = world.get::<Name>(d)?;
    if changes_a_part(world, name) && !has_part(world) || super::keypad::waits(world) {
        return None;
    }
    let (_, feature) = crate::variables_ui::edited_feature(world)?;
    // (Those have words of their own.)
    if awaits_pick(world, feature) {
        return None;
    }
    let what = failed(world, feature).filter(|why| asks(why))?;
    // (Where the points come from is not said, and a pull on the face to drill does nothing.)
    if is_hole(world, feature) {
        return Some(tr("vr-shelf-hint-hole"));
    }
    Some(tr_with(
        "vr-shelf-asks",
        &[("what", what.trim_end_matches('.'))],
    ))
}

fn is_hole(world: &World, feature: FeatureId) -> bool {
    world
        .get_resource::<crate::ActiveDocument>()
        .and_then(|d| Some(&d.active_element()?.feature(feature)?.kind))
        .is_some_and(|k| matches!(k, cadrs_core::FeatureKind::Hole(_)))
}

/// Whether `feature` is not finished yet: something is still to be picked for it.
fn awaits_pick(world: &World, feature: FeatureId) -> bool {
    use cadrs_core::FeatureKind;
    let kind = world
        .get_resource::<crate::ActiveDocument>()
        .and_then(|d| Some(&d.active_element()?.feature(feature)?.kind));
    match kind {
        Some(FeatureKind::Extrude(e)) => e.is_empty(),
        Some(FeatureKind::Revolve(r)) => r.is_empty() || r.axis.is_none(),
        Some(FeatureKind::Fillet(f)) => {
            f.kind != cadrs_core::applied::FilletType::FullRound && f.entities.is_empty()
        }
        Some(FeatureKind::Chamfer(c)) => c.entities.is_empty(),
        _ => false,
    }
}

/// Whether the open dialog's feature still waits for a pick: no number makes it.
pub(super) fn lacks_pick(world: &World) -> bool {
    crate::variables_ui::edited_feature(world).is_some_and(|(_, f)| awaits_pick(world, f))
}

/// Whether the open dialog's feature can be made as it is: its OK is lit.
pub(super) fn acceptable(world: &World, dialog: Entity) -> bool {
    world
        .get::<FeatureDialogState>(dialog)
        .is_some_and(|s| s.valid)
        && !edited_fails(world)
        && !number_refused(world, dialog)
        && !super::keypad::waits(world)
        && !super::keypad::names_variable(world)
}

/// Whether the feature being edited doesn't build as it is.
pub(super) fn edited_fails(world: &World) -> bool {
    crate::variables_ui::edited_feature(world).is_some_and(|(_, f)| failed(world, f).is_some())
}

/// What an error comes to: "Fillet failed: operation failed: the R60 fillet is too large for
/// the face beside edge 2: at the edge's middle ..." without what failed before it, which is
/// known, and the working after it, which the dialog on the monitor has.
fn in_short(why: &str) -> &str {
    let why = why.rsplit_once("failed: ").map_or(why, |(_, w)| w);
    // (An extrude's end by its name, then what is wrong with it.)
    let ends = EndType::ALL.map(|e| e.label());
    let why = why
        .split_once(": ")
        .filter(|(end, _)| ends.contains(end))
        .map_or(why, |(_, w)| w);
    let end = [": ", " (", "; "]
        .iter()
        .filter_map(|m| why.find(m))
        .min()
        .unwrap_or(why.len());
    let why = &why[..end];
    // (Which edge, by a number that is written nowhere.)
    match why.rsplit_once(" beside edge ") {
        Some((what, n)) if n.bytes().all(|b| b.is_ascii_digit()) => what,
        _ => why,
    }
}

/// The first feature of the Part Studio that doesn't build: which, its name and why.
fn failing(world: &World) -> Option<(FeatureId, String, String)> {
    let el = world
        .get_resource::<crate::ActiveDocument>()?
        .active_element()?;
    // (A sketch whose face is gone is why what is made of it fails: it comes first.)
    let lost = world.get_resource::<crate::sketch_constrain::SketchFacesLost>();
    let why = |f: FeatureId| {
        let lost = lost
            .is_some_and(|l| l.0.contains(&f))
            .then(|| tr("vr-why-face-gone"));
        failed(world, f).or(lost)
    };
    el.features()
        .iter()
        .filter(|f| crate::feature_list::editable(el, f.id))
        .find_map(|f| Some((f.id, f.name.clone(), why(f.id)?)))
}

/// A number typed in the dialog is one it can't take (it is shown red there).
fn number_refused(world: &World, dialog: Entity) -> bool {
    let mut stack = vec![dialog];
    while let Some(e) = stack.pop() {
        if world
            .get::<cadrs_ui::NumberFieldState>(e)
            .is_some_and(|s| s.error)
        {
            return true;
        }
        if let Some(c) = world.get::<Children>(e) {
            stack.extend(c.iter());
        }
    }
    false
}

/// The sketch being extruded whose lines close no shape, or that has none, with its name: there
/// is nothing of it to extrude into a solid.
fn open_outline(world: &World) -> Option<(FeatureId, String)> {
    let e = crate::extrude::params(world).filter(|e| e.body == BodyType::Solid)?;
    if !e.regions.is_empty() || !e.faces.is_empty() {
        return None;
    }
    let el = world
        .get_resource::<crate::ActiveDocument>()?
        .active_element()?;
    let sketches = || {
        el.features()
            .iter()
            .filter_map(|f| Some((f, &f.sketch()?.geometry)))
            .filter(|(f, _)| e.sketches.is_empty() || e.sketches.contains(&f.id))
    };
    let closed = |s: &cadrs_sketch::Sketch| !cadrs_sketch::region::regions_shared(s).is_empty();
    if sketches().any(|(_, s)| closed(s)) {
        return None;
    }
    sketches()
        .rfind(|(_, s)| !s.curves.is_empty())
        .or_else(|| sketches().next_back())
        .map(|(f, _)| (f.id, f.name.clone()))
}

/// The sketches being extruded have nothing drawn in them.
fn no_shapes(world: &World) -> bool {
    let empty = |id: FeatureId| {
        world
            .get_resource::<crate::ActiveDocument>()
            .and_then(|d| {
                Some(
                    d.active_element()?
                        .feature(id)?
                        .sketch()?
                        .geometry
                        .curves
                        .is_empty(),
                )
            })
            .unwrap_or(false)
    };
    crate::extrude::params(world).is_some_and(|e| {
        let of = e
            .sketches
            .iter()
            .copied()
            .chain(e.regions.iter().map(|r| r.sketch));
        let mut of = of.peekable();
        e.faces.is_empty() && of.peek().is_some() && of.all(empty)
    })
}

/// Why what is typed on the pad can't be: said there too, where the user looks.
pub(super) fn refused_value(world: &mut World) -> Option<String> {
    let doing = doing(world)?;
    let refused = world.get_resource::<crate::refusal::Refusal>();
    match refused.and_then(|r| Some((r.why.clone()?, r.note))) {
        Some((why, false)) => Some(why),
        _ => trouble(world, doing),
    }
}

/// The size open is one the sketch had already: it can be left as it is.
fn opened_again(world: &World) -> bool {
    world
        .get_resource::<crate::sketch_dimension::DimensionEditor>()
        .is_some_and(|e| {
            e.open.is_some() && e.placed.is_none() && e.next.is_empty() && e.first.is_none()
        })
}

/// A curved face is what is selected: Sketch, which would be on a flat one, asks for another.
fn curved_picked(world: &World) -> bool {
    let picked = world
        .get_resource::<Selection>()
        .and_then(|s| s.0.last().copied());
    let (Some(crate::viewport::Pick::Face(part, face)), Some(cache)) =
        (picked, world.get_resource::<crate::parts::PartCache>())
    else {
        return false;
    };
    !crate::parts::is_flat(cache, part, &face)
}

/// The size being typed is the sketch's first: all of it is scaled to match.
pub(super) fn scales_all(world: &World) -> bool {
    world
        .get_resource::<crate::sketch_dimension::DimensionEditor>()
        .is_some_and(|e| e.first.is_some() && e.first == e.open.map(|o| o.id))
}

/// The constraint whose mark is all that is selected.
fn mark_picked(world: &World) -> Option<String> {
    let [cadrs_sketch::SketchEntity::Constraint(id)] = world.resource::<SketchSelection>().0[..]
    else {
        return None;
    };
    crate::sketch_release::constraint_name(crate::sketch_tools::world_sketch(world)?, id)
}

/// How many things are selected (in the sketch, or of the model) with nothing yet done with
/// them, and the words for it.
fn picked(world: &World, doing: Doing) -> Option<String> {
    if doing == Doing::Sketching && crate::sketch_release::held_point(world).is_some() {
        return Some(tr("vr-shelf-hint-held"));
    }
    let (count, words) = match doing {
        Doing::Sketching if world.resource::<ActiveSketchTool>().tool == SketchTool::Select => {
            let n = world.resource::<SketchSelection>().0.len();
            (n, "vr-shelf-hint-picked")
        }
        Doing::Modelling => {
            let n = world.resource::<Selection>().0.len();
            (n, "vr-shelf-hint-picked-model")
        }
        _ => return None,
    };
    if count == 1
        && doing == Doing::Sketching
        && let Some(name) = mark_picked(world)
    {
        return Some(tr_with(
            "vr-shelf-hint-picked-mark",
            &[("constraint", &name)],
        ));
    }
    let least = if doing == Doing::Sketching { 1 } else { 2 };
    (count >= least && !edits_dimension(world))
        .then(|| tr_with(words, &[("count", &count.to_string())]))
}

fn has_part(world: &World) -> bool {
    world
        .get_resource::<crate::parts::PartCache>()
        .is_some_and(|c| c.shown_bounds().is_some())
}

/// Something was extruded or turned into a part, and what came after took all of it away.
fn nothing_left(world: &World) -> bool {
    let (Some(cache), Some(el)) = (
        world.get_resource::<crate::parts::PartCache>(),
        world
            .get_resource::<crate::ActiveDocument>()
            .and_then(|d| d.active_element()),
    ) else {
        return false;
    };
    !cache.rebuilding
        && cache.parts.is_empty()
        && el.active_features().iter().any(|f| {
            let solid = match &f.kind {
                cadrs_core::FeatureKind::Extrude(e) => {
                    e.body == BodyType::Solid && e.op != cadrs_core::BooleanOp::Remove
                }
                cadrs_core::FeatureKind::Revolve(r) => {
                    r.body == BodyType::Solid && r.op != cadrs_core::BooleanOp::Remove
                }
                _ => false,
            };
            solid && f.is_valid() && !cache.errors.contains_key(&f.id)
        })
}

/// The default plane pointed at.
fn plane_pointed_at(world: &World) -> Option<crate::viewport::PlaneKind> {
    match world.get_resource::<crate::viewport::HoverOverride>()?.0? {
        crate::viewport::Pick::Plane(k) => Some(k),
        _ => None,
    }
}

/// A default plane's button: what follows `vr-shelf-` in its name, and its words.
fn plane_button(k: crate::viewport::PlaneKind) -> (&'static str, &'static str) {
    use crate::viewport::PlaneKind;
    match k {
        PlaneKind::Top => ("plane-top", "vr-shelf-plane-top"),
        PlaneKind::Front => ("plane-front", "vr-shelf-plane-front"),
        PlaneKind::Right => ("plane-right", "vr-shelf-plane-right"),
    }
}

/// The open dialog's feature is made on a part there already is.
fn changes_a_part(world: &World, dialog: &str) -> bool {
    use crate::applied::{AppliedKind as K, AppliedSession};
    dialog == "boolean-dialog"
        || world.get_resource::<AppliedSession>().is_some_and(|s| {
            matches!(
                s.kind,
                K::Fillet
                    | K::Chamfer
                    | K::Shell
                    | K::Hole
                    | K::Split
                    | K::Pattern(_)
                    | K::Mirror
                    | K::Draft
                    | K::Transform
                    | K::Rib
                    | K::Thread
                    | K::Dome
                    | K::DirectEdit(_)
            )
        })
}

/// A hand points at a face that is not flat.
fn on_curved(world: &World) -> bool {
    on_face(world) == Some(false)
}

/// A flat face is pointed at.
fn on_flat(world: &World) -> bool {
    on_face(world) == Some(true)
}

/// Whether the face pointed at, if there is one, is flat.
fn on_face(world: &World) -> Option<bool> {
    /// It is noted each frame while a hand points at it.
    const NOW: f64 = 0.1;
    let (Some(at), Some(cache)) = (
        world.get_resource::<super::input::PointedAt>(),
        world.get_resource::<crate::parts::PartCache>(),
    ) else {
        return None;
    };
    let now = world.resource::<Time>().elapsed_secs_f64();
    at.hit
        .as_ref()
        .filter(|_| now - at.secs < NOW)
        .map(|(part, face, _)| crate::parts::is_flat(cache, *part, face))
}

/// What to pick for a constraint: the first thing, or the other once that is `picked`.
fn constraint_hint(kind: cadrs_sketch::ConstraintKind, picked: bool) -> &'static str {
    use cadrs_sketch::ConstraintKind as K;
    match (kind, picked) {
        (K::Horizontal, false) => "vr-shelf-hint-horizontal",
        (K::Vertical, false) => "vr-shelf-hint-vertical",
        (K::Horizontal | K::Vertical, true) => "vr-shelf-hint-in-line-2",
        (K::Coincident, false) => "vr-shelf-hint-coincident",
        (K::Coincident, true) => "vr-shelf-hint-coincident-2",
        (K::Parallel, false) => "vr-shelf-hint-parallel",
        (K::Perpendicular, false) => "vr-shelf-hint-perpendicular",
        (K::Parallel | K::Perpendicular, true) => "vr-shelf-hint-line-2",
        (K::Equal, false) => "vr-shelf-hint-equal",
        (K::Equal, true) => "vr-shelf-hint-equal-2",
        (K::Tangent, false) => "vr-shelf-hint-tangent",
        (K::Tangent, true) => "vr-shelf-hint-tangent-2",
        (K::Concentric, false) => "vr-shelf-hint-concentric",
        (K::Concentric, true) => "vr-shelf-hint-concentric-2",
        (K::Midpoint, false) => "vr-shelf-hint-midpoint",
        (K::Midpoint, true) => "vr-shelf-hint-midpoint-2",
        _ => "vr-shelf-hint-constrain",
    }
}

/// The slot just made waits for its width.
pub(super) fn asks_slot_width(world: &World) -> bool {
    world
        .get_resource::<crate::sketch_entity_tools::EntityTools>()
        .is_some_and(|t| t.width_open(world.get_resource()))
}

/// The sketch selected last, if it has a closed shape and nothing is made of it yet: what it is
/// for comes next.
fn sketch_to_use(world: &World) -> bool {
    let Some(&crate::viewport::Pick::Feature(id)) = world.resource::<Selection>().0.last() else {
        return false;
    };
    world
        .get_resource::<crate::ActiveDocument>()
        .and_then(|d| d.active_element())
        .is_some_and(|el| {
            let shape = el.feature(id).and_then(|f| f.sketch());
            shape.is_some_and(|s| !cadrs_sketch::region::regions_shared(&s.geometry).is_empty())
                && !el.features().iter().any(|f| f.parents().contains(&id))
        })
}

/// The sketch selected last has sizes and constraints that can't all hold.
fn in_conflict(world: &World) -> bool {
    let Some(&crate::viewport::Pick::Feature(id)) = world.resource::<Selection>().0.last() else {
        return false;
    };
    world
        .get_resource::<crate::sketch_constrain::SketchErrors>()
        .is_some_and(|e| e.0.contains(&id))
}

/// The fillet or chamfer being made has a whole face among what it rounds.
fn takes_a_face(world: &World) -> bool {
    use cadrs_core::FeatureKind;
    let entities = crate::variables_ui::edited_feature(world)
        .and_then(|(_, f)| {
            world
                .get_resource::<crate::ActiveDocument>()?
                .active_element()?
                .feature(f)
        })
        .and_then(|f| match &f.kind {
            FeatureKind::Fillet(f) => Some(&f.entities),
            FeatureKind::Chamfer(c) => Some(&c.entities),
            _ => None,
        });
    entities.is_some_and(|e| {
        e.iter()
            .any(|e| matches!(e, cadrs_core::applied::EdgeOrFace::Face(_)))
    })
}

/// Shapes are drawn in the sketch, and none has a size yet.
fn unsized_shapes(world: &World) -> bool {
    crate::sketch_tools::world_sketch(world)
        .is_some_and(|s| !s.curves.is_empty() && s.dimensions.is_empty())
}

/// The plane being chosen is for a sketch drawn before, whose own is gone.
fn replaces_plane(world: &World) -> bool {
    world
        .get_resource::<SketchSession>()
        .is_some_and(|s| s.waiting_for_plane && !s.is_new)
}

/// The extrude being edited goes through all: there is no depth to type.
fn goes_through(world: &World) -> bool {
    crate::variables_ui::edited_feature(world)
        .and_then(|(_, f)| {
            world
                .get_resource::<crate::ActiveDocument>()?
                .active_element()?
                .feature(f)
        })
        .and_then(|f| f.extrude())
        .is_some_and(|e| e.end == EndType::ThroughAll)
}

/// What to do next.
fn hint(world: &World, doing: Doing) -> &'static str {
    match doing {
        Doing::Modelling if sketch_to_use(world) && in_conflict(world) => {
            "vr-shelf-hint-sketch-conflict"
        }
        Doing::Modelling if sketch_to_use(world) => "vr-shelf-hint-sketch-done",
        Doing::Modelling if !made_by(world).is_empty() => "vr-shelf-hint-selected",
        Doing::Modelling if nothing_left(world) => "vr-shelf-hint-nothing-left",
        Doing::Modelling => "vr-shelf-hint-model",
        Doing::Assembling => "vr-shelf-hint-assembly",
        Doing::ChoosingPlane if on_curved(world) => "vr-shelf-hint-plane-curved",
        Doing::ChoosingPlane
            if crate::document::can_undo_redo(world).1 && !replaces_plane(world) =>
        {
            "vr-shelf-hint-plane-undone"
        }
        Doing::ChoosingPlane if on_flat(world) => "vr-shelf-hint-plane-face",
        Doing::ChoosingPlane if replaces_plane(world) => "vr-shelf-hint-plane-again",
        Doing::ChoosingPlane => "vr-shelf-hint-plane",
        Doing::Dialog(d) => match world.get::<Name>(d).map(Name::as_str) {
            _ if super::keypad::waits(world) => "vr-shelf-hint-value",
            _ if super::keypad::names_variable(world) => "vr-shelf-hint-variable",
            Some("extrude-dialog" | "revolve-dialog") if nothing_left(world) => {
                "vr-shelf-hint-takes-all"
            }
            Some("extrude-dialog") => {
                let shown = world
                    .get_resource::<crate::extrude::ArrowState>()
                    .is_some_and(|a| a.handle().is_some());
                let shapes = world
                    .get_resource::<crate::parts::PartCache>()
                    .map_or(0, |c| c.regions.iter().map(|r| r.regions.len()).sum());
                let end_on = world
                    .get_resource::<super::arrow::Held>()
                    .is_some_and(|a| a.end_on);
                match (shown, shapes) {
                    (true, _) if end_on => "vr-shelf-hint-extrude-end-on",
                    (true, _) if crate::extrude::adds_inside(world) => "vr-shelf-hint-adds-inside",
                    (true, _) if crate::extrude::adds_apart(world) => "vr-shelf-hint-adds-apart",
                    (true, _) if goes_through(world) => "vr-shelf-hint-extrude-through",
                    (true, 0 | 1) => "vr-shelf-hint-extrude",
                    (true, _) => "vr-shelf-hint-extrude-more",
                    (false, 0) if !has_part(world) => "vr-shelf-hint-extrude-none",
                    (false, 0) => "vr-shelf-hint-extrude-face",
                    (false, _) => "vr-shelf-hint-extrude-regions",
                }
            }
            Some(d) if changes_a_part(world, d) && !has_part(world) => "vr-shelf-hint-no-part",
            Some("fillet-dialog" | "chamfer-dialog") if takes_a_face(world) => {
                "vr-shelf-hint-edges-face"
            }
            Some("fillet-dialog" | "chamfer-dialog") => "vr-shelf-hint-edges",
            Some("revolve-dialog") => {
                let shape = crate::variables_ui::edited_feature(world)
                    .and_then(|(_, f)| {
                        world
                            .get_resource::<crate::ActiveDocument>()?
                            .active_element()?
                            .feature(f)
                    })
                    .is_some_and(|f| match &f.kind {
                        cadrs_core::FeatureKind::Revolve(r) => !r.is_empty(),
                        _ => false,
                    });
                if shape {
                    "vr-shelf-hint-revolve-axis"
                } else {
                    "vr-shelf-hint-revolve"
                }
            }
            _ => "vr-shelf-hint-dialog",
        },
        Doing::Sketching => {
            let editing = world
                .get_resource::<crate::sketch_dimension::DimensionEditor>()
                .is_some_and(|e| e.open.is_some())
                || world
                    .get_resource::<crate::sketch_tools::QuickDimFlow>()
                    .is_some_and(|f| f.open.is_some());
            if asks_slot_width(world) {
                return "vr-shelf-hint-slot-width";
            }
            if editing && opened_again(world) {
                return "vr-shelf-hint-value-again";
            }
            if editing {
                return if scales_all(world) {
                    "vr-shelf-hint-value-first"
                } else {
                    "vr-shelf-hint-value"
                };
            }
            let state = world.get_resource::<SketchDraw>().map(|d| d.state);
            let drawing = state.is_some_and(|s| s != DrawState::Idle);
            let typing = world
                .get_resource::<crate::sketch_typed::TypedBox>()
                .is_some_and(|b| b.open.is_some());
            let tool = world.resource::<ActiveSketchTool>().tool;
            let on_value = world
                .get_resource::<crate::sketch_dimension::DimensionTool>()
                .is_some_and(|d| d.pointed.is_some())
                && world.get_resource::<SketchDraw>().is_some_and(|d| !d.away);
            // (A line that lights up is what a pull takes, however near a size it is.)
            let lit = world
                .get_resource::<crate::sketch_tools::SketchHover>()
                .and_then(|h| h.0);
            let on_size = world
                .get_resource::<SketchDraw>()
                .is_some_and(|d| d.on_size.is_some() && !d.away);
            match tool {
                SketchTool::Select if world.resource::<ActiveSketchTool>().construction => {
                    "vr-shelf-hint-construction"
                }
                SketchTool::Select
                    if world
                        .get_resource::<crate::region_select::SketchRegionSelection>()
                        .is_some_and(|r| !r.0.is_empty()) =>
                {
                    "vr-shelf-hint-inside"
                }
                SketchTool::Select if shows_loose(world) => "vr-shelf-hint-loose",
                SketchTool::Select => "vr-shelf-hint-sketch",
                t if world.resource::<ActiveSketchTool>().construction
                    && !drawing
                    && !on_value
                    && t != SketchTool::Point
                    && crate::sketch_tools::places_points(t) =>
                {
                    "vr-shelf-hint-draw-guide"
                }
                _ if on_size => "vr-shelf-hint-size-change",
                t if on_value
                    && !drawing
                    && t != SketchTool::Dimension
                    && lit.is_none()
                    && !matches!(t, SketchTool::Constrain(_))
                    && !crate::sketch_tools::places_points(t) =>
                {
                    "vr-shelf-hint-size-later"
                }
                SketchTool::Dimension
                    if world
                        .get_resource::<crate::sketch_dimension::DimensionTool>()
                        .is_some_and(|d| d.picks.len() == 1) =>
                {
                    "vr-shelf-hint-dimension-place"
                }
                SketchTool::Dimension
                    if world
                        .get_resource::<crate::sketch_dimension::DimensionTool>()
                        .is_some_and(|d| d.picks.len() == 2) =>
                {
                    "vr-shelf-hint-dimension-between"
                }
                SketchTool::Dimension => "vr-shelf-hint-dimension",
                SketchTool::Constrain(kind) => {
                    let picked = world.resource::<SketchSelection>().0.len();
                    constraint_hint(kind, picked > 0)
                }
                SketchTool::Fillet | SketchTool::Chamfer
                    if world
                        .get_resource::<crate::sketch_entity_tools::EntityTools>()
                        .is_some_and(|t| t.has_first()) =>
                {
                    "vr-shelf-hint-corner-more"
                }
                SketchTool::Fillet | SketchTool::Chamfer
                    if world
                        .get_resource::<crate::sketch_entity_tools::EntityTools>()
                        .is_some_and(|t| t.has_line()) =>
                {
                    "vr-shelf-hint-corner-line"
                }
                SketchTool::Fillet | SketchTool::Chamfer => "vr-shelf-hint-corner",
                SketchTool::Slot if !drawing => "vr-shelf-hint-slot",
                SketchTool::Trim => "vr-shelf-hint-trim",
                SketchTool::Extend | SketchTool::Split => "vr-shelf-hint-change",
                SketchTool::Offset => {
                    let picked = world
                        .get_resource::<crate::sketch_edit_tools::OffsetTool>()
                        .is_some_and(|o| !o.chain.is_empty());
                    if picked {
                        "vr-shelf-hint-offset-side"
                    } else {
                        "vr-shelf-hint-offset"
                    }
                }
                SketchTool::Mirror => {
                    let line = crate::sketch_tools::world_sketch(world)
                        .zip(world.get_resource::<SketchSelection>())
                        .and_then(|(s, sel)| crate::sketch_edit_tools::mirror_axis(s, sel));
                    if line.is_some() {
                        "vr-shelf-hint-mirror-shapes"
                    } else {
                        "vr-shelf-hint-mirror"
                    }
                }
                _ if matches!(state, Some(DrawState::Arc { end: None, .. })) => {
                    "vr-shelf-hint-arc-end"
                }
                _ if matches!(state, Some(DrawState::Arc { .. })) => "vr-shelf-hint-arc-through",
                _ if matches!(state, Some(DrawState::Polygon { size: Some(_), .. })) => {
                    "vr-shelf-hint-sides"
                }
                _ if drawing && world.resource::<SketchDraw>().unaimed => "vr-shelf-hint-aim",
                _ if matches!(state, Some(DrawState::Line { from: Some(_), .. })) => {
                    "vr-shelf-hint-line-on"
                }
                _ if drawing && typing => "vr-shelf-hint-size",
                _ if drawing => "vr-shelf-hint-end",
                SketchTool::CenterRectangle
                | SketchTool::Circle
                | SketchTool::CenterArc
                | SketchTool::Ellipse
                | SketchTool::EllipseAxes
                | SketchTool::Polygon
                | SketchTool::CircumscribedPolygon
                    if unsized_shapes(world) =>
                {
                    "vr-shelf-hint-draw-next"
                }
                SketchTool::CenterRectangle
                | SketchTool::Circle
                | SketchTool::CenterArc
                | SketchTool::Ellipse
                | SketchTool::EllipseAxes
                | SketchTool::Polygon
                | SketchTool::CircumscribedPolygon => "vr-shelf-hint-draw-centre",
                SketchTool::Point => "vr-shelf-hint-draw-point",
                _ if unsized_shapes(world) => "vr-shelf-hint-draw-next",
                _ => "vr-shelf-hint-draw",
            }
        }
    }
}

/// The toolbar's tools and the document's.
fn tools(world: &mut World) -> Vec<ToolEntry> {
    let mut t = gather(world);
    toolbar_tools(world, "toolbar-lead-tools", &mut t);
    t
}

fn items(world: &mut World, doing: Doing) -> Vec<Item> {
    let ids = match doing {
        Doing::Modelling => MODELLING,
        Doing::Assembling => ASSEMBLING,
        Doing::Sketching => SKETCHING,
        Doing::ChoosingPlane => {
            use crate::viewport::PlaneKind;
            let at = plane_pointed_at(world);
            let (undo, redo) = crate::document::can_undo_redo(world);
            let plane = |k| {
                let (id, label) = plane_button(k);
                Item {
                    chosen: at == Some(k),
                    ..plain(id, label, "plane", true, false)
                }
            };
            let mut out = vec![
                plane(PlaneKind::Top),
                plane(PlaneKind::Front),
                plane(PlaneKind::Right),
                plain("leave-sketch", "common-cancel", "x-bold", true, false),
                // (An undo too many takes back the plane and all that was drawn on it.)
                plain("undo", "common-undo", "undo", undo, false),
                plain("redo", "common-redo", "redo", redo, redo),
            ];
            // (A face underneath is as good as one on top.)
            if has_part(world) {
                out.push(turn_over());
            }
            return out;
        }
        Doing::Dialog(d) => {
            let valid = acceptable(world, d);
            let (undo, redo) = crate::document::can_undo_redo(world);
            let mut out = vec![
                plain("accept", "common-ok", "check-bold", valid, true),
                plain("cancel", "common-cancel", "x-bold", true, false),
                plain("undo", "common-undo", "undo", undo, false),
                plain("redo", "common-redo", "redo", redo, false),
                plain("fit", "vr-shelf-fit", "zoom-fit", true, false),
            ];
            if has_part(world) {
                out.push(turn_over());
            }
            if !valid
                && trouble(world, doing).is_some()
                && let Some((_, fits)) = super::fits::instead(world)
            {
                out.push(Item {
                    id: "use-fits".into(),
                    label: tr_with("vr-shelf-use", &[("size", &fits.replace(' ', "\u{a0}"))]),
                    icon: String::new(),
                    enabled: true,
                    chosen: false,
                    main: true,
                });
            }
            if let Some((_, name)) = open_outline(world) {
                out.push(Item {
                    id: "edit-outline".into(),
                    label: tr_with("common-edit-named", &[("name", &name)]),
                    icon: "edit".into(),
                    enabled: true,
                    chosen: false,
                    main: true,
                });
            }
            // An extrude makes a part, adds to one or cuts it: the choice asked most.
            if let Some(e) = crate::extrude::params(world)
                && e.body != BodyType::Surface
            {
                for (i, op) in BooleanOp::ALL.into_iter().enumerate() {
                    out.push(Item {
                        id: format!("op-{i}"),
                        label: crate::extrude_dialog::boolean_op_text(op),
                        icon: String::new(),
                        enabled: true,
                        chosen: e.op == op,
                        main: false,
                    });
                }
                // How far, when it isn't a depth, and which way.
                let end = |id: &str, label: &str, chosen: bool| Item {
                    chosen,
                    ..plain(id, label, "", true, false)
                };
                out.extend([
                    // (There has to be a part to go through.)
                    Item {
                        enabled: has_part(world) || e.end == EndType::ThroughAll,
                        ..end("through", "model-through-all", e.end == EndType::ThroughAll)
                    },
                    end("symmetric", "common-symmetric", e.symmetric),
                    end("flip", "vr-shelf-flip", false),
                ]);
            }
            return out;
        }
    };
    let made = if doing == Doing::Modelling {
        made_by(world)
    } else {
        Vec::new()
    };
    let failing = (doing == Doing::Modelling)
        .then(|| failing(world))
        .flatten();
    let tools = tools(world);
    let active = world.resource::<ActiveSketchTool>();
    let drawing = world
        .get_resource::<SketchDraw>()
        .is_some_and(|d| d.state != DrawState::Idle);
    let to_use = doing == Doing::Modelling && sketch_to_use(world);
    let deletes = (doing == Doing::Modelling)
        .then(|| deleted(world))
        .flatten();
    let selected = match doing {
        // (The origin and the axes are there for good.)
        Doing::Sketching => world.resource::<SketchSelection>().0.iter().any(|e| {
            use cadrs_sketch::SketchEntity as E;
            !matches!(e, E::Origin | E::XAxis | E::YAxis)
        }),
        Doing::Modelling => deletes.is_some(),
        _ => !world.resource::<Selection>().0.is_empty(),
    };
    let mut out = Vec::new();
    for id in ids {
        let item = match *id {
            "delete" => match &deletes {
                Some((_, name)) => Item {
                    // ("Fillet" and its number stay on one line.)
                    label: tr_with(
                        "vr-shelf-delete-named",
                        &[("name", &name.replace(' ', "\u{a0}"))],
                    ),
                    ..plain(id, "common-delete", "delete", true, false)
                },
                // (Whole in each language: German writes the noun with its capital.)
                None if doing == Doing::Sketching && edits_dimension(world) => {
                    plain(id, "vr-shelf-delete-dimension", "delete", true, false)
                }
                None if doing == Doing::Sketching && mark_picked(world).is_some() => Item {
                    label: tr_with(
                        "vr-shelf-delete-named",
                        &[("name", &mark_picked(world).unwrap_or_default())],
                    ),
                    ..plain(id, "common-delete", "delete", true, false)
                },
                None if doing == Doing::Sketching
                    && world.resource::<SketchSelection>().0.len() > 1 =>
                {
                    let count = world.resource::<SketchSelection>().0.len();
                    Item {
                        label: tr_with("vr-shelf-delete-named", &[("name", &count.to_string())]),
                        ..plain(id, "common-delete", "delete", true, false)
                    }
                }
                None => plain(id, "common-delete", "delete", selected, false),
            },
            "fit" => plain(id, "vr-shelf-fit", "zoom-fit", true, false),
            "turn-over" if has_part(world) => turn_over(),
            "turn-over" => continue,
            "stop" => {
                let on = drawing || active.tool != SketchTool::Select;
                plain(id, "vr-shelf-stop", "x-bold", on, false)
            }
            "finish" => plain(id, "vr-shelf-finish", "check-bold", true, true),
            _ => {
                let Some(t) = tools.iter().find(|t| t.id == *id) else {
                    continue;
                };
                Item {
                    id: t.id.clone(),
                    label: match *id {
                        // (Its button is a menu of tools, and named for all of them.)
                        "move-face" => tr("shell-tool-move-face"),
                        // (Inscribed is the circle, in the polygon: drawn, it reads the other
                        // way round.)
                        "sketch-variant-inscribed-polygon" => tr("sketch-label-polygon"),
                        _ => named(t),
                    },
                    icon: t.icon.clone(),
                    enabled: t.enabled,
                    chosen: doing == Doing::Sketching
                        && match t.launch {
                            Launch::SketchVariant(_, tool) => tool == active.tool,
                            Launch::Button(b) => world
                                .get::<crate::sketch::SketchToolButton>(b)
                                .is_some_and(|b| match b {
                                    crate::sketch::SketchToolButton::Tool(tool) => {
                                        *tool == active.tool
                                    }
                                    crate::sketch::SketchToolButton::Construction => {
                                        active.construction
                                    }
                                    _ => false,
                                }),
                            _ => false,
                        },
                    main: to_use && *id == "extrude",
                }
            }
        };
        out.push(item);
    }
    // What doesn't build comes first: it is what the line above is about.
    let gone = failing.clone();
    if let Some((_, name, _)) = failing {
        out.push(Item {
            id: "edit-failing".into(),
            label: tr_with("common-edit-named", &[("name", &name)]),
            icon: "edit".into(),
            enabled: true,
            chosen: false,
            main: true,
        });
    }
    if let Some((_, name, _)) = gone {
        out.push(Item {
            label: tr_with(
                "vr-shelf-delete-named",
                &[("name", &name.replace(' ', "\u{a0}"))],
            ),
            ..plain("delete-failing", "common-delete", "delete", true, false)
        });
    }
    // What is selected can be changed: the feature that made it, and the sketch that is of.
    for (i, (_, name)) in made.into_iter().enumerate() {
        out.push(Item {
            id: format!("edit-{i}"),
            label: tr_with("common-edit-named", &[("name", &name)]),
            icon: "edit".into(),
            enabled: true,
            chosen: false,
            main: true,
        });
    }
    // A sketch goes on to an extrude more often than not: one button does both.
    if doing == Doing::Sketching
        && let Some((_, name)) = crate::sketch_release::conflict(world)
    {
        out.push(Item {
            label: tr_with("vr-shelf-settle", &[("name", &name)]),
            ..plain("settle", "common-delete", "delete", true, true)
        });
    } else if doing == Doing::Sketching
        && let Some((_, mm)) = corner_fits(world)
    {
        let units = world.resource::<crate::WorkspaceUnits>().0;
        let size = units.with_unit(mm, cadrs_sketch::units::Quantity::Length);
        out.push(Item {
            label: tr_with("vr-shelf-use", &[("size", &size.replace(' ', "\u{a0}"))]),
            ..plain("use-fits", "common-ok", "", true, true)
        });
    } else if doing == Doing::Sketching && crate::sketch_release::offered(world) {
        // (A point that looks free is held by what it lies on. In Extrude's place: there is no
        // room for a row more.)
        out.push(plain(
            "let-go",
            "vr-shelf-let-go",
            "constraint-coincident",
            true,
            true,
        ));
    } else if doing == Doing::Sketching {
        // (Not for one that is something already: opened to be changed, it is finished.)
        out.push(plain(
            "extrude",
            "common-extrude",
            "extrude",
            true,
            !in_use(world),
        ));
    }
    out
}

/// The radius typed for a sketch's corner is too large: its dimension, and one that fits (mm).
fn corner_fits(world: &World) -> Option<(cadrs_sketch::DimensionId, f64)> {
    let (id, limit) = crate::sketch_dimension::past_limit(world)?;
    let units = world.resource::<crate::WorkspaceUnits>().0;
    Some((id, super::fits::round_under(limit, units)?))
}

/// Whatever is typed is kept, as another tool is chosen: a shape that is drawn for that is told
/// of. (Half a number made a speck of it, and the board went close up to that.)
fn keep_shape(world: &mut World) -> bool {
    let open = |world: &World| {
        let editor = world.get_resource::<crate::sketch_dimension::DimensionEditor>();
        editor.and_then(|e| Some((e.open?.id, e.first.is_some())))
    };
    let size = |world: &World, id| {
        let sketch = crate::sketch_tools::world_sketch(world)?;
        let d = sketch.dimensions.get(id)?;
        let units = world.resource::<crate::WorkspaceUnits>().0;
        Some((d.value, crate::sketch_dimension::dimension_text(d, &units)))
    };
    let was = open(world).and_then(|(id, first)| Some((id, first, size(world, id)?.0)));
    let typed = world
        .get_resource::<SketchDraw>()
        .is_some_and(|d| d.state.is_drawing() && !matches!(d.state, DrawState::Line { .. }));
    let shapes = crate::sketch_tools::shape_count(world);
    let kept = crate::sketch::keep_typed(world);
    if typed && kept && crate::sketch_tools::shape_count(world) > shapes {
        crate::refusal::note(world, tr("vr-shelf-drawn-as-typed"));
    } else if kept
        && let Some((id, first, before)) = was
        && let Some((now, text)) = size(world, id)
        && now != before
    {
        // (It was typed and not said to be done: the first size changes all that is drawn.)
        let says = if first {
            "vr-shelf-size-kept-first"
        } else {
            "vr-shelf-size-kept"
        };
        crate::refusal::note_and_go_on(world, tr_with(says, &[("size", &text)]));
    }
    kept
}

/// There is nothing in the model that could light up for what is asked.
pub(super) fn nothing_to_pick(world: &mut World) -> bool {
    doing(world).is_some_and(|d| hint(world, d) == "vr-shelf-hint-extrude-none")
}

/// A button: its id, the words and the icon for it, whether it can be pulled, and whether it is
/// the way on.
fn plain(id: &str, label: &str, icon: &str, enabled: bool, main: bool) -> Item {
    Item {
        id: id.into(),
        label: tr(label),
        icon: icon.into(),
        enabled,
        chosen: false,
        main,
    }
}

/// What is underneath the part is seen, drawn on and picked with it turned over.
fn turn_over() -> Item {
    plain(
        "turn-over",
        "vr-shelf-turn-over",
        "flip-direction-up",
        true,
        false,
    )
}

/// The upper button's Undo, as the shelf's; false when there is nothing the shelf is for.
pub(super) fn undo(world: &mut World) -> bool {
    let doing = doing(world);
    if doing.is_some() {
        press(world, "undo");
    }
    doing.is_some()
}

/// The sketch being edited is what a feature is made from.
fn in_use(world: &World) -> bool {
    let Some(sketch) = world.get_resource::<SketchSession>().map(|s| s.feature) else {
        return false;
    };
    world
        .get_resource::<crate::ActiveDocument>()
        .and_then(|d| d.active_element())
        .is_some_and(|el| el.features().iter().any(|f| f.parents().contains(&sketch)))
}

/// What a constraint or corner tool was given and is still waiting on is not for the next tool.
fn let_go(world: &mut World) {
    let waiting = matches!(
        world.get_resource::<ActiveSketchTool>().map(|t| t.tool),
        Some(
            SketchTool::Constrain(_)
                | SketchTool::Fillet
                | SketchTool::Chamfer
                | SketchTool::CurvatureFillet
        )
    );
    if waiting {
        world.resource_mut::<SketchSelection>().0.clear();
    }
}

/// What Delete deletes in a Part Studio, by name: the feature that made the thing selected last
/// (a fillet by its round, a hole by its wall).
fn deleted(world: &World) -> Option<(FeatureId, String)> {
    let &pick = world.resource::<Selection>().0.last()?;
    let el = world
        .get_resource::<crate::ActiveDocument>()?
        .active_element()?;
    let f = el.feature(crate::viewport::feature_of(el.features(), pick)?)?;
    Some((f.id, f.name.clone()))
}

/// The sketch being drawn, with its name.
fn sketch_drawn(world: &World) -> Option<(&str, &cadrs_sketch::Sketch)> {
    let s = world.get_resource::<SketchSession>()?;
    let doc = world.get_resource::<crate::ActiveDocument>()?;
    let f = doc.doc.element(s.element)?.feature(s.feature)?;
    Some((&f.name, &f.sketch()?.geometry))
}

/// The sketch being drawn, by name, if it has lines and no closed shape.
fn open_drawing(world: &World) -> Option<String> {
    let (name, g) = sketch_drawn(world)?;
    (g.curves.values().any(|c| !c.construction)
        && cadrs_core::rebuild::whole_sketch_regions(g).is_empty())
    .then(|| name.to_owned())
}

/// The ends that keep the sketch's outline open are ringed.
fn shows_loose(world: &World) -> bool {
    world
        .get_resource::<SketchDraw>()
        .is_some_and(|d| d.show_loose)
        && sketch_drawn(world).is_some_and(|(_, g)| !cadrs_sketch::infer::loose_ends(g).is_empty())
}

/// The sketch being drawn, by name, if nothing is in it.
fn drawn_nothing(world: &World) -> Option<String> {
    let (name, g) = sketch_drawn(world)?;
    (g.curves.is_empty() && g.points.is_empty()).then(|| name.to_owned())
}

/// What an Undo that left the sketch `after` of `before` did, in a sentence; none when it took
/// back only the start of a shape, which is no step.
fn undone(
    world: &World,
    before: &cadrs_sketch::Sketch,
    after: &cadrs_sketch::Sketch,
) -> Option<String> {
    use crate::sketch_dimension::dimension_text;
    if before == after {
        return None;
    }
    let units = world.resource::<crate::WorkspaceUnits>().0;
    let drawn = |a: &cadrs_sketch::Sketch, b: &cadrs_sketch::Sketch| {
        a.curves.keys().any(|k| !b.curves.contains_key(k))
            || a.points.keys().any(|k| !b.points.contains_key(k))
    };
    if drawn(before, after) {
        return Some(tr("vr-undone-shape"));
    }
    if drawn(after, before) {
        return Some(tr("vr-undone-delete"));
    }
    if let Some((_, d)) = before
        .dimensions
        .iter()
        .find(|(k, _)| !after.dimensions.contains_key(*k))
    {
        return Some(tr_with(
            "vr-undone-named",
            &[("name", &dimension_text(d, &units))],
        ));
    }
    let again = after.dimensions.iter().find(|(k, d)| {
        before
            .dimensions
            .get(*k)
            .is_some_and(|b| b.value != d.value && !d.driven)
    });
    if let Some((_, d)) = again {
        return Some(tr_with(
            "vr-undone-value",
            &[("size", &dimension_text(d, &units))],
        ));
    }
    let gone = before
        .constraints
        .keys()
        .find(|k| !after.constraints.contains_key(*k));
    let name = gone.and_then(|k| crate::sketch_release::constraint_name(before, k));
    let back = after
        .constraints
        .keys()
        .any(|k| !before.constraints.contains_key(k))
        || after
            .dimensions
            .keys()
            .any(|k| !before.dimensions.contains_key(k));
    Some(match name {
        Some(name) => tr_with("vr-undone-named", &[("name", &name)]),
        None if back => tr("vr-undone-delete"),
        None => tr("vr-undone-other"),
    })
}

/// The features of the Part Studio, by name.
fn feature_names(world: &World) -> Vec<(FeatureId, String)> {
    world
        .get_resource::<crate::ActiveDocument>()
        .and_then(|d| d.active_element())
        .map(|el| {
            el.features()
                .iter()
                .map(|f| (f.id, f.name.clone()))
                .collect()
        })
        .unwrap_or_default()
}

/// A dimension's value is open to be typed: Delete is for the dimension, not for the digits.
fn edits_dimension(world: &World) -> bool {
    world
        .get_resource::<crate::sketch_dimension::DimensionEditor>()
        .is_some_and(|e| e.open.is_some())
}

/// The feature that made the thing selected last, and the sketches it was made from, by name.
fn made_by(world: &World) -> Vec<(FeatureId, String)> {
    let Some(&pick) = world.resource::<Selection>().0.last() else {
        return Vec::new();
    };
    let Some(el) = world
        .get_resource::<crate::ActiveDocument>()
        .and_then(|d| d.active_element())
    else {
        return Vec::new();
    };
    let Some(f) = crate::viewport::feature_of(el.features(), pick).and_then(|id| el.feature(id))
    else {
        return Vec::new();
    };
    let sketches = f.parents().into_iter().filter_map(|id| {
        el.feature(id)
            .filter(|f| matches!(f.kind, cadrs_core::FeatureKind::Sketch(_)))
    });
    let mut out: Vec<(FeatureId, String)> = Vec::new();
    for f in std::iter::once(f).chain(sketches) {
        if !out.iter().any(|(id, _)| *id == f.id) && crate::feature_list::editable(el, f.id) {
            out.push((f.id, f.name.clone()));
        }
    }
    out
}

/// A tooltip's name without the shortcut after it: "Extrude (Shift+E)".
fn short(label: &str) -> String {
    label.split(" (").next().unwrap_or(label).to_string()
}

/// A tool's name in the language of now. (The top bar's own are of when it was made, and the line
/// above said to choose "Skizze" where the button said "Sketch".)
fn named(t: &ToolEntry) -> String {
    let made = ["shell-tool", "common"]
        .map(|of| format!("{of}-{}", t.id))
        .into_iter()
        .map(|key| (tr(&key), key))
        .find(|(name, key)| name != key);
    short(&made.map_or_else(|| t.label.clone(), |(name, _)| name))
}

fn show(world: &mut World) {
    let doing = doing(world);
    let (ui, panel) = {
        let s = world.resource::<Shelf>();
        (s.ui, s.panel)
    };
    let want = if doing.is_some() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    if let Some(mut v) = world.get_mut::<Visibility>(panel) {
        v.set_if_neq(want);
    }
    let Some(doing) = doing else { return };
    let said = world
        .get_resource::<crate::refusal::Refusal>()
        .and_then(|r| Some((r.why.clone()?, !r.note)));
    // (Its depth typed and OK pressed, it is made: there is no arrow any more.)
    let cuts = tr("vr-shelf-cuts-now");
    let made = !world.contains_resource::<crate::extrude::ExtrudeSession>();
    let said = said.map(|(what, wrong)| match made && what == cuts {
        true => (tr("vr-shelf-cut-made"), wrong),
        false => (what, wrong),
    });
    let goes_on = world
        .get_resource::<crate::refusal::Refusal>()
        .is_some_and(|r| r.goes_on)
        && match doing {
            Doing::Sketching => world.resource::<ActiveSketchTool>().tool != SketchTool::Select,
            Doing::Dialog(_) => true,
            _ => false,
        };
    // (What is wrong comes before a note of what was done.)
    let (hint, wrong) = if let Some(said) = said.clone().filter(|(_, wrong)| *wrong) {
        said
    } else if let Some(why) = trouble(world, doing) {
        (why, true)
    } else if let Some((what, _)) = said.clone().filter(|_| goes_on) {
        let next = asked_for(world, doing).unwrap_or_else(|| tr(hint(world, doing)));
        (format!("{what} {next}"), false)
    } else if let Some(said) = said {
        said
    } else if let (Doing::ChoosingPlane, Some(k)) = (doing, plane_pointed_at(world)) {
        let name = tr(plane_button(k).1);
        (
            tr_with("vr-shelf-hint-plane-named", &[("name", &name)]),
            false,
        )
    } else {
        let says = asked_for(world, doing).or_else(|| picked(world, doing));
        (says.unwrap_or_else(|| tr(hint(world, doing))), false)
    };
    let mut items = items(world, doing);
    // (A number half typed is something to take back, whatever else there is.)
    if super::keypad::can_take_back(world)
        && let Some(undo) = items.iter_mut().find(|i| i.id == "undo")
    {
        undo.enabled = true;
    }
    let mut shelf = world.resource_mut::<Shelf>();
    if shelf.hint == hint && shelf.wrong == wrong && shelf.items == items {
        return;
    }
    shelf.hint.clone_from(&hint);
    shelf.wrong = wrong;
    shelf.items.clone_from(&items);
    let theme = world.resource::<Theme>().clone();
    world.entity_mut(ui).despawn_related::<Children>();
    // (It may take another line, and the buttons make room. The least height is its parent's: a
    // text that has one itself is not measured.)
    let line = Node {
        width: Val::Percent(100.0),
        min_height: Val::Px(HINT_HEIGHT),
        ..default()
    };
    let line = world.spawn((line, ChildOf(ui))).id();
    world.spawn((
        Name::new("vr-shelf-hint"),
        Text::new(hint),
        TextFont::from_font_size(HINT_FONT),
        TextColor(if wrong {
            theme.danger
        } else {
            theme.foreground
        }),
        Node {
            width: Val::Percent(100.0),
            ..default()
        },
        ChildOf(line),
    ));
    let wide = matches!(doing, Doing::Dialog(_) | Doing::ChoosingPlane);
    let grouped = doing == Doing::Sketching;
    for i in items {
        if let Some(words) = heading(&i.id).filter(|_| grouped) {
            world.spawn((
                Name::new("vr-shelf-heading"),
                Text::new(tr(words)),
                TextFont::from_font_size(HEADING_FONT),
                TextColor(theme.muted_foreground),
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(HEADING_HEIGHT),
                    ..default()
                },
                ChildOf(ui),
            ));
        }
        let mut b = Button::new(format!("vr-shelf-{}", i.id))
            .label(i.label.clone())
            .icon_size(ICON)
            .disabled(!i.enabled)
            .selected(i.chosen);
        if i.main {
            b = b.primary();
        }
        let icon = if i.icon.is_empty() { 0.0 } else { ICON };
        if !i.icon.is_empty() {
            b = b.icon(i.icon);
        }
        let e = world.spawn((b.build(&theme), ChildOf(ui))).id();
        // (A few buttons are larger, two to a row.)
        let size = if wide {
            Vec2::new(BUTTON.x * 1.5 + GAP / 2.0, BUTTON.y * 1.4)
        } else if grouped {
            // (The headings take their room from the rows.)
            BUTTON - Vec2::Y * HEADING_HEIGHT / 2.0
        } else {
            BUTTON
        };
        if let Some(mut n) = world.get_mut::<Node>(e) {
            n.flex_direction = FlexDirection::Column;
            n.justify_content = JustifyContent::Center;
            n.align_items = AlignItems::Center;
            n.row_gap = Val::Px(GAP / 2.0);
            n.padding = UiRect::all(Val::Px(GAP / 2.0));
            n.width = Val::Px(size.x);
            n.height = Val::Px(size.y);
        }
        let room = size - Vec2::new(GAP, icon);
        let font = world
            .resource::<Shelf>()
            .fitted
            .get(&(i.label, room.x as u32))
            .copied();
        let font = font.unwrap_or(if wide { HINT_FONT } else { LABEL_FONT });
        super::label_size(world, e, font);
        // A long name goes on a second line.
        let parts: Vec<Entity> = world
            .get::<Children>(e)
            .map_or(Vec::new(), |c| c.iter().collect());
        for c in parts {
            if let Some(mut l) = world.get_mut::<TextLayout>(c) {
                *l = TextLayout::new(Justify::Center, LineBreak::WordBoundary);
                world.entity_mut(c).insert(Label { room, font });
            }
        }
    }
}

fn on_button(a: On<Activate>, names: Query<&Name>, mut commands: Commands) {
    if let Some(id) = names
        .get(a.entity)
        .ok()
        .and_then(|n| n.as_str().strip_prefix("vr-shelf-"))
    {
        let id = id.to_owned();
        commands.queue(move |world: &mut World| press(world, &id));
    }
}

/// Changes the open extrude as one step.
fn change_extrude(
    world: &mut World,
    label: &str,
    f: impl FnOnce(&mut cadrs_core::document::ExtrudeFeature),
) {
    if let Some(mut e) = crate::extrude::params(world) {
        f(&mut e);
        crate::extrude::set_params(world, e, label);
    }
}

fn press(world: &mut World, id: &str) {
    if doubled(world, id) {
        return;
    }
    crate::refusal::clear(world);
    super::intro::close(world);
    let warned = std::mem::take(&mut world.resource_mut::<Shelf>().warned);
    let key = |code: KeyCode, logical: Key| KeySpec {
        code,
        logical,
        text: None,
    };
    let doing = doing(world);
    match (id, doing) {
        ("accept", Some(Doing::Dialog(_))) if super::keypad::ok_to_half_a_number(world) => {}
        ("accept", Some(Doing::Dialog(entity))) => world.trigger(FeatureDialogAccept { entity }),
        ("cancel", Some(Doing::Dialog(entity))) => world.trigger(FeatureDialogCancel { entity }),
        (_, Some(Doing::Dialog(_))) if id.starts_with("op-") => {
            // As a click on the dialog's own tab.
            let strip = world
                .query::<(Entity, &Name)>()
                .iter(world)
                .find(|(_, n)| n.as_str() == "extrude-operation")
                .map(|(e, _)| e);
            if let (Some(entity), Ok(index)) = (strip, id["op-".len()..].parse()) {
                world.trigger(cadrs_ui::TabStripSelect { entity, index });
            }
        }
        ("through", Some(Doing::Dialog(_))) => crate::extrude::toggle_through(world),
        ("symmetric", Some(Doing::Dialog(_))) => change_extrude(world, "Symmetric", |e| {
            e.symmetric = !e.symmetric;
            // Only a depth or all of the way is split in two.
            if e.symmetric {
                e.second = None;
                if e.end != EndType::ThroughAll {
                    e.end = EndType::Blind;
                    e.up_to = None;
                    e.offset = None;
                }
            }
        }),
        ("flip", Some(Doing::Dialog(_))) => {
            crate::extrude_dialog::turned_by_hand(world);
            change_extrude(world, "Flip direction", |e| e.flip = !e.flip)
        }
        ("edit-outline", Some(Doing::Dialog(_))) => {
            if let Some((sketch, _)) = open_outline(world) {
                crate::extrude::cancel_extrude(world);
                world.resource_mut::<Selection>().0.clear();
                crate::document::edit_feature(world, sketch);
                world.resource_mut::<SketchDraw>().show_loose = true;
            }
        }
        ("edit-failing", Some(Doing::Modelling)) => {
            if let Some((f, ..)) = failing(world) {
                world.resource_mut::<Selection>().0.clear();
                let lost = world
                    .get_resource::<crate::sketch_constrain::SketchFacesLost>()
                    .is_some_and(|l| l.0.contains(&f));
                crate::document::edit_feature(world, f);
                // (Nothing drawn in it is wrong: another plane is what it needs.)
                if lost {
                    crate::sketch::let_go_of_plane(world);
                }
            }
        }
        ("delete-failing", Some(Doing::Modelling)) => {
            if let Some((f, ..)) = failing(world) {
                world.resource_mut::<Selection>().0.clear();
                crate::sketch::delete_features(world, &[f]);
            }
        }
        ("settle", Some(Doing::Sketching)) => crate::sketch_release::settle(world),
        ("let-go", Some(Doing::Sketching)) => crate::sketch_release::let_go(world),
        (_, Some(Doing::Modelling)) if id.starts_with("edit-") => {
            let nth = id["edit-".len()..].parse::<usize>().ok();
            if let Some((f, _)) = nth.and_then(|i| made_by(world).into_iter().nth(i)) {
                world.resource_mut::<Selection>().0.clear();
                crate::document::edit_feature(world, f);
            }
        }
        ("use-fits", Some(Doing::Dialog(_))) => super::fits::take(world),
        ("use-fits", Some(Doing::Sketching)) => {
            if let Some((id, mm)) = corner_fits(world) {
                crate::sketch_dimension::set_to(world, id, mm);
            }
        }
        ("undo", _) if super::keypad::take_back(world) => {}
        ("undo", Some(Doing::Modelling)) => {
            let before = feature_names(world);
            crate::document::undo_step(world);
            // (A sketch goes whole, with all that was drawn in it.)
            let after = feature_names(world);
            let gone = before.iter().find(|f| !after.contains(f));
            let says = gone.map_or_else(
                || tr("vr-shelf-undone"),
                |(_, name)| tr_with("vr-shelf-taken-back", &[("name", name)]),
            );
            crate::refusal::note(world, says);
        }
        ("undo", _) => {
            let before = crate::sketch_tools::world_sketch(world).cloned();
            crate::document::undo_step(world);
            let after = crate::sketch_tools::world_sketch(world);
            let says = before.zip(after).and_then(|(b, a)| undone(world, &b, a));
            if let Some(says) = says {
                crate::refusal::note_and_go_on(world, says);
            }
        }
        ("redo", _) => crate::document::redo_step(world),
        ("delete", Some(Doing::Modelling)) => {
            if let Some((f, _)) = deleted(world) {
                world.resource_mut::<Selection>().0.clear();
                crate::sketch::delete_features(world, &[f]);
            }
        }
        ("delete", Some(Doing::Sketching)) if edits_dimension(world) => {
            crate::sketch_dimension::delete_edited(world)
        }
        ("delete", _) => world
            .resource_mut::<VrKeys>()
            .tap(key(KeyCode::Delete, Key::Delete)),
        ("stop", _) => {
            // (Told what is wrong with a size that can't be, and out of the tool all the same.)
            crate::sketch::keep_typed(world);
            let_go(world);
            crate::sketch_tools::stop_tool(world);
            // (What the shape waited for goes with it.)
            let asked = [tr("sketch-typed-unfinished"), tr("sketch-typed-aim")];
            let of_shape = |why: &String| asked.contains(why);
            let said = world
                .get_resource::<crate::refusal::Refusal>()
                .and_then(|r| r.why.as_ref());
            if said.is_some_and(of_shape) {
                crate::refusal::clear(world);
            }
        }
        ("turn-over", _) => super::turn_over(world),
        ("fit", _) => {
            if doing == Some(Doing::Sketching) {
                super::board::fit(world);
            } else {
                super::fit_on_table(world);
            }
        }
        // (A shape that isn't what its sizes say went on to a part without a word.)
        ("finish", _) if !warned && crate::sketch_release::conflict(world).is_some() => {
            let name = crate::sketch_release::conflict(world)
                .map(|c| c.1)
                .unwrap_or_default();
            world.resource_mut::<Shelf>().warned = true;
            crate::refusal::refuse(world, tr_with("vr-why-conflict-finish", &[("name", &name)]));
        }
        ("finish", _) => {
            let open = open_drawing(world);
            let empty = drawn_nothing(world);
            crate::sketch::accept_sketch(world);
            if let Some(name) = open
                && !world.contains_resource::<SketchSession>()
            {
                crate::refusal::note(world, tr_with("vr-shelf-finished-open", &[("name", &name)]));
            } else if let Some(name) = empty
                && !world.contains_resource::<SketchSession>()
            {
                crate::refusal::note(
                    world,
                    tr_with("vr-shelf-finished-empty", &[("name", &name)]),
                );
            }
        }
        ("leave-sketch", _) => crate::sketch::cancel_sketch(world),
        ("extrude", Some(Doing::Sketching)) => {
            // (Of an outline left open beside a closed one nothing would be said.)
            let left_open = sketch_drawn(world).is_some_and(|(_, g)| {
                !cadrs_sketch::infer::loose_ends(g).is_empty()
                    && !cadrs_sketch::region::regions_shared(g).is_empty()
            });
            crate::sketch::accept_and_extrude(world);
            if left_open && !world.contains_resource::<SketchSession>() {
                crate::refusal::note_and_go_on(world, tr("vr-shelf-open-left-out"));
            }
        }
        ("plane-top" | "plane-front" | "plane-right", _) => {
            use crate::viewport::{Pick, PickRequest, PlaneKind};
            let plane = match id {
                "plane-top" => PlaneKind::Top,
                "plane-front" => PlaneKind::Front,
                _ => PlaneKind::Right,
            };
            world.write_message(PickRequest(Some(Pick::Plane(plane))));
        }
        _ => {
            let tool = tools(world).into_iter().find(|t| t.id == id && t.enabled);
            if let Some(t) = tool
                && keep_shape(world)
            {
                let told = crate::sketch_release::conflict(world).map(|(s, _)| s);
                world.resource_mut::<Shelf>().told = told;
                let curved =
                    doing == Some(Doing::Modelling) && id == "sketch" && curved_picked(world);
                let_go(world);
                launch_tool(world, t.launch);
                if curved {
                    crate::refusal::note(world, tr("vr-shelf-hint-plane-curved"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Words that fit are left alone. Others come within the room in a few steps, one long word
    /// at once, and never go on getting smaller.
    #[test]
    fn long_words_come_within_their_button() {
        let room = Vec2::new(138.0, 47.0);
        assert_eq!(smaller(room, room), None);
        assert_eq!(smaller(room, Vec2::new(60.0, 23.0)), None);
        // Laid out as a line of letters as wide as they are high, broken where the room ends.
        let laid = |letters: f32, font: f32| {
            let across = (room.x / font).floor().min(letters);
            Vec2::new(across, (letters / across).ceil()) * font
        };
        for letters in [1.0, 7.0, 15.0, 30.0, 60.0] {
            let mut font = 19.0;
            let mut steps = 0;
            while let Some(by) = smaller(room, laid(letters, font)) {
                (font, steps) = (font * by, steps + 1);
                assert!(steps < 10, "{letters} letters: {font}");
            }
            assert!(laid(letters, font).cmple(room).all());
        }
        let word = Vec2::new(200.0, 23.0);
        let by = smaller(room, word).unwrap();
        assert_eq!(smaller(room, word * by * 0.999), None);
    }

    #[test]
    fn an_error_is_told_in_short() {
        let long = "Fillet failed: operation failed: the R60 fillet is too large for the face \
                    beside edge 2: at the edge's middle the round reaches past its far side (a wall)";
        assert_eq!(in_short(long), "the R60 fillet is too large for the face");
        assert_eq!(in_short("nothing to cut"), "nothing to cut");
        assert!(asks(in_short("Shell 1 failed: Select the faces to remove")));
        assert!(!asks(in_short(long)));
        assert_eq!(
            in_short("Through all: no part lies in the extrude direction"),
            "no part lies in the extrude direction"
        );
        // (What to do about it comes first.)
        assert_eq!(
            in_short(
                "the size is too large for the face between two of the edges: their blends overlap"
            ),
            "the size is too large for the face between two of the edges"
        );
        // (Only a number of an edge is left out.)
        assert_eq!(
            in_short("no room beside edge loop"),
            "no room beside edge loop"
        );
    }
}
