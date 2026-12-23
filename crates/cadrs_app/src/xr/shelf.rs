//! The tool shelf: on the other hand's side, the tools for what is being done now, as large
//! buttons with their names, and above them one line saying what to do next. They are the
//! toolbar's own buttons ([`crate::search_tools`]): the same tools, icons, names and greying,
//! without the menus and small targets of a toolbar made for a mouse. The rest of the tools are
//! on the monitor.

use bevy::input::keyboard::Key;
use bevy::prelude::*;
use cadrs_core::document::{BodyType, BooleanOp};
use cadrs_core::FeatureId;
use cadrs_harness::keys::KeySpec;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::prelude::*;
use cadrs_ui::{FeatureDialogAccept, FeatureDialogCancel, FeatureDialogState};

use super::keyboard::VrKeys;
use super::{vr_on, SideInterface, Station};
use crate::search_tools::{gather, launch_tool, toolbar_tools, Launch, ToolEntry};
use crate::sketch::{ActiveSketchTool, SketchSession, SketchTool};
use crate::sketch_tools::{DrawState, SketchDraw, SketchSelection};
use crate::viewport::{ActiveKind, Selection};

/// Three columns of buttons, 6 cm by 4 cm each in the room, between the board's edge (30° to
/// the side) and the edge of a headset's view (50°).
const SHELF: SideInterface = SideInterface {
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
    "sketch", "extrude", "revolve", "sweep", "fillet", "chamfer", "hole", "shell",
    "draft", "rib", "linear-pattern", "circular-pattern", "mirror", "boolean", "split",
    "transform", "plane", "move-face", "undo", "redo", "delete",
];
const ASSEMBLING: &[&str] = &[
    "insert", "mate-fastened", "mate-revolute", "mate-slider", "undo", "redo", "delete",
];
const SKETCHING: &[&str] = &[
    "sketch-variant-line",
    "sketch-variant-corner-rectangle",
    "sketch-variant-center-rectangle",
    "sketch-variant-center-circle",
    "sketch-variant-3-point-arc",
    "sketch-variant-inscribed-polygon",
    "sketch-variant-slot",
    "sketch-point",
    "sketch-variant-fillet",
    "sketch-variant-trim",
    "sketch-variant-offset",
    "sketch-mirror",
    "sketch-dimension",
    "sketch-constraint-horizontal",
    "sketch-constraint-vertical",
    "sketch-constraint-coincident",
    "sketch-constraint-parallel",
    "sketch-constraint-perpendicular",
    "sketch-constraint-equal",
    "sketch-constraint-tangent",
    "sketch-constraint-concentric",
    "sketch-constraint-midpoint",
    "sketch-construction",
    "stop",
    "undo",
    "redo",
    "delete",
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
    /// What it shows.
    hint: String,
    items: Vec<Item>,
}

pub(super) fn build(app: &mut App) {
    app.add_systems(PostStartup, spawn.run_if(vr_on))
        .add_systems(
            Update,
            show.run_if(resource_exists::<Shelf>)
                .after(super::input::Systems),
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
            items: Vec::new(),
        });
    }
}

/// The feature dialog open over the view, not the sketch's own (the shelf is that).
pub(super) fn dialog(world: &mut World) -> Option<Entity> {
    let mut q = world
        .query_filtered::<(Entity, &Name, &InheritedVisibility), With<FeatureDialogState>>();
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

/// What to do next.
fn hint(world: &World, doing: Doing) -> &'static str {
    match doing {
        Doing::Modelling => "vr-shelf-hint-model",
        Doing::Assembling => "vr-shelf-hint-assembly",
        Doing::ChoosingPlane => "vr-shelf-hint-plane",
        Doing::Dialog(d) => match world.get::<Name>(d).map(Name::as_str) {
            Some("extrude-dialog") => {
                let shown = world
                    .get_resource::<crate::extrude::ArrowState>()
                    .is_some_and(|a| a.handle().is_some());
                if shown {
                    "vr-shelf-hint-extrude"
                } else {
                    "vr-shelf-hint-extrude-regions"
                }
            }
            Some("fillet-dialog" | "chamfer-dialog") => "vr-shelf-hint-edges",
            _ => "vr-shelf-hint-dialog",
        },
        Doing::Sketching => {
            let editing = world
                .get_resource::<crate::sketch_dimension::DimensionEditor>()
                .is_some_and(|e| e.open.is_some());
            if editing {
                return "vr-shelf-hint-value";
            }
            let drawing = world
                .get_resource::<SketchDraw>()
                .is_some_and(|d| d.state != DrawState::Idle);
            match world.resource::<ActiveSketchTool>().tool {
                SketchTool::Select => "vr-shelf-hint-sketch",
                SketchTool::Dimension => "vr-shelf-hint-dimension",
                SketchTool::Constrain(_) => "vr-shelf-hint-constrain",
                SketchTool::Fillet | SketchTool::Chamfer => "vr-shelf-hint-corner",
                SketchTool::Trim | SketchTool::Extend | SketchTool::Split => "vr-shelf-hint-trim",
                SketchTool::Offset | SketchTool::Slot | SketchTool::Mirror => "vr-shelf-hint-curves",
                _ if drawing => "vr-shelf-hint-size",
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
    let plain = |id: &str, label: &str, icon: &str, enabled: bool, main: bool| Item {
        id: id.into(),
        label: tr(label),
        icon: icon.into(),
        enabled,
        chosen: false,
        main,
    };
    let ids = match doing {
        Doing::Modelling => MODELLING,
        Doing::Assembling => ASSEMBLING,
        Doing::Sketching => SKETCHING,
        Doing::ChoosingPlane => {
            return vec![
                plain("plane-top", "vr-shelf-plane-top", "plane", true, false),
                plain("plane-front", "vr-shelf-plane-front", "plane", true, false),
                plain("plane-right", "vr-shelf-plane-right", "plane", true, false),
                plain("leave-sketch", "common-cancel", "x-bold", true, false),
            ];
        }
        Doing::Dialog(d) => {
            let valid = world.get::<FeatureDialogState>(d).is_some_and(|s| s.valid);
            let mut out = vec![
                plain("accept", "common-ok", "check-bold", valid, true),
                plain("cancel", "common-cancel", "x-bold", true, false),
                plain("undo", "common-undo", "undo", true, false),
                plain("redo", "common-redo", "redo", true, false),
            ];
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
            }
            return out;
        }
    };
    let made = if doing == Doing::Modelling {
        made_by(world)
    } else {
        Vec::new()
    };
    let tools = tools(world);
    let active = world.resource::<ActiveSketchTool>();
    let drawing = world
        .get_resource::<SketchDraw>()
        .is_some_and(|d| d.state != DrawState::Idle);
    let selected = if doing == Doing::Sketching {
        !world.resource::<SketchSelection>().0.is_empty()
    } else {
        !world.resource::<Selection>().0.is_empty()
    };
    let mut out = Vec::new();
    for id in ids {
        let item = match *id {
            "delete" => plain(id, "common-delete", "delete", selected, false),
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
                        _ => short(&t.label),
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
                    main: false,
                }
            }
        };
        out.push(item);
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
    if doing == Doing::Sketching {
        out.push(plain("extrude", "common-extrude", "extrude", true, true));
    }
    out
}

/// The feature that made the one thing selected, and the sketches it was made from, by name.
fn made_by(world: &World) -> Vec<(FeatureId, String)> {
    let [pick] = world.resource::<Selection>().0[..] else {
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
    let hint = tr(hint(world, doing));
    let items = items(world, doing);
    let mut shelf = world.resource_mut::<Shelf>();
    if shelf.hint == hint && shelf.items == items {
        return;
    }
    shelf.hint.clone_from(&hint);
    shelf.items.clone_from(&items);
    let theme = world.resource::<Theme>().clone();
    world.entity_mut(ui).despawn_related::<Children>();
    world.spawn((
        Name::new("vr-shelf-hint"),
        Text::new(hint),
        TextFont::from_font_size(HINT_FONT),
        TextColor(theme.foreground),
        Node {
            width: Val::Percent(100.0),
            height: Val::Px(HINT_HEIGHT),
            ..default()
        },
        ChildOf(ui),
    ));
    let wide = matches!(doing, Doing::Dialog(_) | Doing::ChoosingPlane);
    for i in items {
        let mut b = Button::new(format!("vr-shelf-{}", i.id))
            .label(i.label)
            .icon_size(ICON)
            .disabled(!i.enabled)
            .selected(i.chosen);
        if i.main {
            b = b.primary();
        }
        if !i.icon.is_empty() {
            b = b.icon(i.icon);
        }
        let e = world.spawn((b.build(&theme), ChildOf(ui))).id();
        if let Some(mut n) = world.get_mut::<Node>(e) {
            n.flex_direction = FlexDirection::Column;
            n.justify_content = JustifyContent::Center;
            n.align_items = AlignItems::Center;
            n.row_gap = Val::Px(GAP / 2.0);
            n.padding = UiRect::all(Val::Px(GAP / 2.0));
            // (A few buttons are larger, two to a row.)
            let size = if wide {
                Vec2::new(BUTTON.x * 1.5 + GAP / 2.0, BUTTON.y * 1.4)
            } else {
                BUTTON
            };
            n.width = Val::Px(size.x);
            n.height = Val::Px(size.y);
        }
        super::label_size(world, e, if wide { HINT_FONT } else { LABEL_FONT });
        // A long name goes on a second line.
        let parts: Vec<Entity> = world
            .get::<Children>(e)
            .map_or(Vec::new(), |c| c.iter().collect());
        for c in parts {
            if let Some(mut l) = world.get_mut::<TextLayout>(c) {
                *l = TextLayout::new(Justify::Center, LineBreak::WordBoundary);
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

fn press(world: &mut World, id: &str) {
    let key = |code: KeyCode, logical: Key| KeySpec {
        code,
        logical,
        text: None,
    };
    let doing = doing(world);
    match (id, doing) {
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
        (_, Some(Doing::Modelling)) if id.starts_with("edit-") => {
            let nth = id["edit-".len()..].parse::<usize>().ok();
            if let Some((f, _)) = nth.and_then(|i| made_by(world).into_iter().nth(i)) {
                world.resource_mut::<Selection>().0.clear();
                crate::document::edit_feature(world, f);
            }
        }
        ("undo", _) => crate::document::undo_step(world),
        ("redo", _) => crate::document::redo_step(world),
        ("delete", _) => world
            .resource_mut::<VrKeys>()
            .tap(key(KeyCode::Delete, Key::Delete)),
        ("stop", _) => world
            .resource_mut::<VrKeys>()
            .tap(key(KeyCode::Escape, Key::Escape)),
        ("finish", _) => crate::sketch::accept_sketch(world),
        ("leave-sketch", _) => crate::sketch::cancel_sketch(world),
        ("extrude", Some(Doing::Sketching)) => crate::sketch::accept_and_extrude(world),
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
            if let Some(t) = tool {
                launch_tool(world, t.launch);
            }
        }
    }
}
