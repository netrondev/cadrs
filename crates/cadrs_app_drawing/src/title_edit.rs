//! **Edit sheet** (the sheet's right-click menu): the title block's lines and texts become the
//! drawing's own and editable, so a drawing (and a template saved from it) can have a block of
//! its own (`cadrs_drawing::title_layout`).
//!
//! - A bar at the top of the sheet has the tools: **Select**, **Line**, **Circle**,
//!   **Construction line**, **Text**, **Reset** (the built-in block again) and **Done** (or Esc).
//! - While it is open the block's texts show as written, properties in braces, and nothing
//!   else on the sheet takes the pointer.
//! - **Line**: click the start, then each end; the lines chain until Esc or a double-click.
//!   Ends snap to the block's line ends and circles' centres and quadrants, and horizontal or
//!   vertical within 3°.
//! - **Circle**: click the centre, then a point on the circle; snaps like a line's ends.
//! - **Construction line**: drawn like a line; it shows, prints and exports as a thin dash-dot line.
//! - **Text**: a click places a text and opens its dialog: its text, **Insert property**, height,
//!   bold and alignment. A double-click on a text opens it again.
//! - **Select**: a click selects an item (Ctrl adds), dragging moves the selection, a selected
//!   line's ends (a circle's centre and radius point) drag on their own; Delete removes the
//!   selection.
//!
//! The first change turns the built-in block into the drawing's own. Every change is one
//! undoable drawing edit, refused while the drawing properties are locked.

use bevy::input::keyboard::KeyboardInput;
use bevy::input_focus::InputFocus;
use bevy::picking::hover::HoverMap;
use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
use bevy::prelude::*;
use bevy::text::{EditableText, TextEdit};
use bevy::ui_widgets::{Activate, observe};
use cadrs_drawing::DrawingOp;
use cadrs_drawing::graphics::Align;
use cadrs_drawing::sheet_sketch::{ItemId, P2};
use cadrs_drawing::title_layout::{self as tl, BlockItem, BlockKind, BlockText, LineWeight};
use cadrs_ui::i18n::tr;
use cadrs_ui::prelude::*;
use cadrs_ui::{Button, CheckboxState, DialogClose, Select, SelectState, ShortcutKey, form_row};

use super::annotations::{AnnTool, AnnotationUi, blue, orange};
use super::note_bar::card_bundle;
use super::view_tools::{ViewTool, edit_drawing, pointer_over_sheet};
use super::{DrawingUi, SheetThin, active_drawing, current_view, screen_to_sheet, sheet_area};
use cadrs_app::viewport::{ActiveKind, ViewportArea, ViewportRect};
use cadrs_app::{ActiveDocument, AppState};

pub struct TitleEditPlugin;

impl Plugin for TitleEditPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SheetEdit>()
            .add_observer(on_insert_property)
            .add_systems(
                Update,
                (
                    end_when_left,
                    edit_pointer,
                    edit_keys,
                    sync_bar,
                    draw_overlay,
                )
                    .chain()
                    .run_if(in_state(AppState::Document)),
            )
            .add_systems(
                OnExit(AppState::Document),
                |mut e: ResMut<SheetEdit>, mut ui: ResMut<DrawingUi>| {
                    *e = SheetEdit::default();
                    ui.editing_sheet = false;
                },
            );
    }
}

/// The tool of the edit bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditTool {
    #[default]
    Select,
    Line,
    Circle,
    Construction,
    Text,
}

/// An item (or a line's end) being dragged; points in layout coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
struct EditDrag {
    id: ItemId,
    grip: Option<usize>,
    start: P2,
    at: P2,
    moving: bool,
}

/// Edit sheet's state (not saved).
#[derive(Resource, Debug, Default)]
pub struct SheetEdit {
    pub tool: EditTool,
    pub selected: Vec<ItemId>,
    pub hovered: Option<ItemId>,
    drag: Option<EditDrag>,
    /// Line tools: where the next line starts; circle tool: its centre (layout coordinates).
    chain: Option<P2>,
    /// The pointer in layout coordinates, as the line tool would place it.
    pointer: Option<P2>,
    last_click: Option<(f64, P2)>,
    /// The bar's tool when it was built.
    bar: Option<EditTool>,
}

/// A menu or dialog is open: the sheet takes no input.
type Blockers = Or<(
    With<cadrs_ui::menu::MenuDismissLayer>,
    With<cadrs_ui::DialogRoot>,
)>;

/// The edit bar.
#[derive(Component)]
struct EditBar;

/// The text dialog, for that text.
#[derive(Component, Clone, Copy)]
struct TextDialog(ItemId);

/// The active sheet's block: where its origin is on the sheet and its items (the built-in
/// block's until the drawing has its own).
fn block(doc: &ActiveDocument, ui: &DrawingUi) -> Option<(P2, Vec<BlockItem>)> {
    let (id, d) = active_drawing(doc)?;
    let sheet = d.sheets.get(ui.sheet_index(id, d))?;
    let inner = cadrs_drawing::standard::frame(sheet.format).inner;
    let items = cadrs_drawing::title_block::layout(&d.title, inner, sheet.format.size, d.units);
    Some(([inner.max[0], inner.min[1]], items))
}

fn f2(p: Vec2) -> P2 {
    [p.x as f64, p.y as f64]
}

fn v2(p: P2) -> Vec2 {
    Vec2::new(p[0] as f32, p[1] as f32)
}

fn sub(a: P2, b: P2) -> P2 {
    [a[0] - b[0], a[1] - b[1]]
}

/// Opens Edit sheet on the active sheet.
pub fn start(world: &mut World) {
    let locked = world
        .get_resource::<ActiveDocument>()
        .and_then(active_drawing)
        .map(|(_, d)| d.locked);
    let Some(locked) = locked else {
        return;
    };
    if locked {
        let theme = world.resource::<Theme>().clone();
        let mut commands = world.commands();
        cadrs_ui::show_toast(&mut commands, &theme, tr("drawing-edit-sheet-locked"));
        world.flush();
        return;
    }
    {
        let mut ann = world.resource_mut::<AnnotationUi>();
        ann.tool = AnnTool::None;
        ann.reset_picks();
        ann.selected.clear();
    }
    world
        .resource_mut::<super::sheet_items::SheetItemsUi>()
        .selected
        .clear();
    let mut ui = world.resource_mut::<DrawingUi>();
    ui.tool = ViewTool::None;
    ui.selected.clear();
    ui.editing_sheet = true;
    *world.resource_mut::<SheetEdit>() = SheetEdit::default();
}

/// Closes Edit sheet.
pub fn finish(world: &mut World) {
    world.resource_mut::<DrawingUi>().editing_sheet = false;
    *world.resource_mut::<SheetEdit>() = SheetEdit::default();
    let dialogs: Vec<Entity> = world
        .query_filtered::<Entity, With<TextDialog>>()
        .iter(world)
        .collect();
    for entity in dialogs {
        world.trigger(DialogClose { entity });
    }
}

fn set_tool(world: &mut World, tool: EditTool) {
    let mut e = world.resource_mut::<SheetEdit>();
    e.tool = tool;
    e.chain = None;
    e.drag = None;
    if tool != EditTool::Select {
        e.selected.clear();
    }
}

/// Writes the block's new items as one undoable step.
fn commit(w: &mut World, items: Vec<BlockItem>, label: &str) -> bool {
    edit_drawing(
        w,
        DrawingOp::SetTitleLayout {
            layout: Some(items),
            label: label.to_string(),
        },
    )
}

/// Ends Edit sheet when the tab or the tool changes.
fn end_when_left(
    kind: Res<ActiveKind>,
    doc: Option<Res<ActiveDocument>>,
    ann: Res<AnnotationUi>,
    ui: Res<DrawingUi>,
    mut commands: Commands,
) {
    if !ui.editing_sheet {
        return;
    }
    let drawing = doc.as_deref().and_then(active_drawing);
    if *kind != ActiveKind::Drawing
        || drawing.is_none_or(|(_, d)| d.locked)
        || ann.tool != AnnTool::None
        || ui.tool != ViewTool::None
    {
        commands.queue(finish);
    }
}

/// Where a line tool point lands: a line end within 6 px, else horizontal or vertical from the
/// chain's start within 3° or 8 px, else the pointer.
fn line_point(items: &[BlockItem], chain: Option<P2>, q: P2, px: f64) -> P2 {
    if let Some(s) = tl::snap_points(items)
        .into_iter()
        .map(|s| (s, (s[0] - q[0]).hypot(s[1] - q[1])))
        .filter(|(_, d)| *d <= 6.0 * px)
        .min_by(|a, b| a.1.total_cmp(&b.1))
    {
        return s.0;
    }
    if let Some(a) = chain {
        let (dx, dy) = (q[0] - a[0], q[1] - a[1]);
        let ang = dy.atan2(dx).to_degrees().rem_euclid(180.0);
        let near = |off: f64, a: f64| off.abs() <= 8.0 * px || a < 3.0;
        if near(dy, ang.min(180.0 - ang)) && dx.abs() > dy.abs() {
            return [q[0], a[1]];
        }
        if near(dx, (ang - 90.0).abs()) && dy.abs() > dx.abs() {
            return [a[0], q[1]];
        }
    }
    q
}

/// The items a drag would leave (every selected one when the selection is moved).
fn dragged(items: &[BlockItem], selected: &[ItemId], d: &EditDrag) -> Vec<BlockItem> {
    let by = sub(d.at, d.start);
    items
        .iter()
        .map(|i| match d.grip {
            Some(g) if i.id == d.id => tl::drag_grip(i, g, d.at),
            None if i.id == d.id || (selected.contains(&d.id) && selected.contains(&i.id)) => {
                tl::moved(i, by)
            }
            _ => i.clone(),
        })
        .collect()
}

const DOUBLE_TIME: f64 = 0.45;

#[allow(clippy::too_many_arguments)]
fn edit_pointer(
    mut inputs: MessageReader<PointerInput>,
    doc: Option<Res<ActiveDocument>>,
    rect: Res<ViewportRect>,
    hover_map: Res<HoverMap>,
    q_area: Query<Entity, With<ViewportArea>>,
    q_blockers: Query<(), Blockers>,
    (keys, time): (Res<ButtonInput<KeyCode>>, Res<Time<Real>>),
    mut dui: ResMut<DrawingUi>,
    mut e: ResMut<SheetEdit>,
    mut commands: Commands,
) {
    if !dui.editing_sheet {
        inputs.clear();
        return;
    }
    let Some(doc) = doc else {
        inputs.clear();
        return;
    };
    let (Some((_, view)), Some((origin, items))) = (current_view(&doc, &dui), block(&doc, &dui))
    else {
        inputs.clear();
        return;
    };
    let area = sheet_area(&rect, &dui);
    let over = pointer_over_sheet(&hover_map, &q_area) && q_blockers.is_empty();
    let px = 1.0 / view.ppm as f64;
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let hit = |q: P2, tol: f64| {
        items
            .iter()
            .map(|i| (i.id, tl::item_distance(i, q)))
            .filter(|(_, d)| *d <= tol)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(id, _)| id)
    };
    for input in inputs.read() {
        if input.pointer_id != PointerId::Mouse {
            continue;
        }
        let p = screen_to_sheet(view, area, input.location.position);
        let q = sub(f2(p), origin);
        match input.action {
            PointerAction::Move { .. } => {
                dui.pointer = Some(p);
                if let Some(mut d) = e.drag {
                    d.at = q;
                    if d.grip.is_some() {
                        let others: Vec<BlockItem> =
                            items.iter().filter(|i| i.id != d.id).cloned().collect();
                        d.at = line_point(&others, None, q, px);
                    }
                    if !d.moving && (q[0] - d.start[0]).hypot(q[1] - d.start[1]) > 3.0 * px {
                        d.moving = true;
                    }
                    e.drag = Some(d);
                }
            }
            PointerAction::Press(PointerButton::Primary) if over => {
                let now = time.elapsed_secs_f64();
                let double = e.last_click.is_some_and(|(t, at)| {
                    now - t < DOUBLE_TIME && (at[0] - q[0]).hypot(at[1] - q[1]) <= 5.0 * px
                });
                e.last_click = Some((now, q));
                match e.tool {
                    EditTool::Line | EditTool::Construction => {
                        let b = line_point(&items, e.chain, q, px);
                        let construction = e.tool == EditTool::Construction;
                        match e.chain {
                            Some(a) if (a[0] - b[0]).hypot(a[1] - b[1]) > 1e-6 => {
                                let mut next = items.clone();
                                let (item, label) = if construction {
                                    (
                                        BlockItem::construction_line(a, b),
                                        "Draw title block construction line",
                                    )
                                } else {
                                    (
                                        BlockItem::line(a, b, LineWeight::Thin),
                                        "Draw title block line",
                                    )
                                };
                                next.push(item);
                                e.chain = Some(b);
                                commands.queue(move |w: &mut World| {
                                    if !commit(w, next, label) {
                                        w.resource_mut::<SheetEdit>().chain = None;
                                    }
                                });
                            }
                            Some(_) if double => e.chain = None,
                            Some(_) => {}
                            None => e.chain = Some(b),
                        }
                    }
                    EditTool::Circle => {
                        let b = line_point(&items, e.chain, q, px);
                        match e.chain {
                            Some(c) => {
                                let radius = (b[0] - c[0]).hypot(b[1] - c[1]);
                                if radius > 1e-6 {
                                    let mut next = items.clone();
                                    next.push(BlockItem::circle(c, radius, LineWeight::Thin));
                                    e.chain = None;
                                    commands.queue(move |w: &mut World| {
                                        commit(w, next, "Draw title block circle");
                                    });
                                }
                            }
                            None => e.chain = Some(b),
                        }
                    }
                    EditTool::Text => {
                        let item = BlockItem::text(BlockText {
                            align: Align::CenterLeft,
                            ..BlockText::new(q, 2.5, tr("drawing-edit-sheet-new-text"))
                        });
                        let id = item.id;
                        let mut next = items.clone();
                        next.push(item);
                        e.tool = EditTool::Select;
                        e.selected = vec![id];
                        commands.queue(move |w: &mut World| {
                            if commit(w, next, "Add title block text") {
                                open_text_dialog(w, id);
                            }
                        });
                    }
                    EditTool::Select => {
                        // A selected line's end first.
                        let grip = items
                            .iter()
                            .filter(|i| e.selected.contains(&i.id))
                            .find_map(|i| {
                                tl::item_grips(i)
                                    .into_iter()
                                    .find(|(g, _)| (g[0] - q[0]).hypot(g[1] - q[1]) <= 6.0 * px)
                                    .map(|(_, k)| (i.id, k))
                            });
                        if let Some((id, k)) = grip {
                            e.drag = Some(EditDrag {
                                id,
                                grip: Some(k),
                                start: q,
                                at: q,
                                moving: false,
                            });
                            continue;
                        }
                        match hit(q, 4.0 * px) {
                            Some(id) => {
                                if ctrl {
                                    if let Some(i) = e.selected.iter().position(|s| *s == id) {
                                        e.selected.remove(i);
                                    } else {
                                        e.selected.push(id);
                                    }
                                } else if !e.selected.contains(&id) {
                                    e.selected = vec![id];
                                }
                                let is_text = items
                                    .iter()
                                    .any(|i| i.id == id && matches!(i.kind, BlockKind::Text(_)));
                                if double && is_text {
                                    commands.queue(move |w: &mut World| open_text_dialog(w, id));
                                    continue;
                                }
                                e.drag = Some(EditDrag {
                                    id,
                                    grip: None,
                                    start: q,
                                    at: q,
                                    moving: false,
                                });
                            }
                            None if !ctrl => e.selected.clear(),
                            None => {}
                        }
                    }
                }
            }
            PointerAction::Release(PointerButton::Primary) => {
                if let Some(d) = e.drag.take()
                    && d.moving
                {
                    let next = dragged(&items, &e.selected, &d);
                    let label = match d.grip {
                        Some(_) => "Drag title block grip",
                        None => "Move title block items",
                    };
                    if next != items {
                        commands.queue(move |w: &mut World| {
                            commit(w, next, label);
                        });
                    }
                }
            }
            PointerAction::Cancel => e.drag = None,
            _ => {}
        }
    }
    let pointer = dui.pointer.filter(|_| over).map(|p| sub(f2(p), origin));
    let shown = match (e.tool, pointer) {
        (EditTool::Line | EditTool::Circle | EditTool::Construction, Some(q)) => {
            Some(line_point(&items, e.chain, q, px))
        }
        (_, q) => q,
    };
    if e.pointer != shown {
        e.pointer = shown;
    }
    let hovered = match (e.tool, pointer, e.drag) {
        (EditTool::Select, Some(q), None) => hit(q, 4.0 * px),
        _ => None,
    };
    if e.hovered != hovered {
        e.hovered = hovered;
    }
}

/// Delete removes the selection; Esc ends a line chain, then the tool, then the selection,
/// then Edit sheet.
#[allow(clippy::too_many_arguments)]
fn edit_keys(
    mut keys_in: MessageReader<KeyboardInput>,
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<InputFocus>,
    q_fields: Query<(), With<cadrs_ui::KeyboardField>>,
    q_blockers: Query<(), Blockers>,
    dui: Res<DrawingUi>,
    mut e: ResMut<SheetEdit>,
    mut commands: Commands,
) {
    if !dui.editing_sheet {
        keys_in.clear();
        return;
    }
    let typing = focus.get().is_some_and(|f| q_fields.contains(f));
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    for k in keys_in.read() {
        if k.state != bevy::input::ButtonState::Pressed || typing || !q_blockers.is_empty() || ctrl
        {
            continue;
        }
        match k.shortcut_code() {
            KeyCode::Escape if e.chain.is_some() => e.chain = None,
            KeyCode::Escape if e.tool != EditTool::Select => e.tool = EditTool::Select,
            KeyCode::Escape if !e.selected.is_empty() => e.selected.clear(),
            KeyCode::Escape => commands.queue(finish),
            KeyCode::Delete | KeyCode::Backspace if !e.selected.is_empty() => {
                let ids = std::mem::take(&mut e.selected);
                commands.queue(move |w: &mut World| {
                    let Some((_, items)) = w
                        .get_resource::<ActiveDocument>()
                        .and_then(|doc| block(doc, w.resource::<DrawingUi>()))
                    else {
                        return;
                    };
                    let next: Vec<BlockItem> =
                        items.into_iter().filter(|i| !ids.contains(&i.id)).collect();
                    commit(w, next, "Delete title block items");
                });
            }
            _ => {}
        }
    }
}

/// The edit bar, rebuilt when the tool changes; gone when Edit sheet ends.
fn sync_bar(
    dui: Res<DrawingUi>,
    rect: Res<ViewportRect>,
    theme: Res<Theme>,
    mut e: ResMut<SheetEdit>,
    q: Query<Entity, With<EditBar>>,
    mut commands: Commands,
) {
    let want = dui.editing_sheet.then_some(e.tool);
    if e.bar == want && q.is_empty() == want.is_none() {
        return;
    }
    e.bar = want;
    for b in &q {
        commands.entity(b).despawn();
    }
    let Some(tool) = want else {
        return;
    };
    let t = &*theme;
    let area = sheet_area(&rect, &dui);
    let at = Vec2::new(area.center().x - 330.0, area.min.y + 10.0);
    commands
        .spawn((card_bundle(t, "sheet-edit-bar", at), EditBar))
        .with_children(|c| {
            c.spawn(Node {
                padding: UiRect::all(Val::Px(6.0)),
                column_gap: Val::Px(6.0),
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|r| {
                r.spawn((
                    t.text(
                        tr("drawing-edit-sheet"),
                        t.font_base,
                        bevy::text::FontWeight::BOLD,
                        t.foreground,
                    ),
                    Node {
                        margin: UiRect::horizontal(Val::Px(6.0)),
                        ..default()
                    },
                ));
                let tools = [
                    (
                        EditTool::Select,
                        "select",
                        "cursor",
                        "drawing-edit-sheet-select",
                    ),
                    (EditTool::Line, "line", "line", "drawing-edit-sheet-line"),
                    (
                        EditTool::Circle,
                        "circle",
                        "center-circle",
                        "drawing-edit-sheet-circle",
                    ),
                    (
                        EditTool::Construction,
                        "construction",
                        "construction-line",
                        "drawing-edit-sheet-construction",
                    ),
                    (EditTool::Text, "text", "text", "drawing-edit-sheet-text"),
                ];
                for (k, name, icon, key) in tools {
                    let mut b = Button::new(format!("sheet-edit-{name}"))
                        .label(tr(key))
                        .icon(icon);
                    if k == tool {
                        b = b.primary();
                    }
                    r.spawn((
                        b.build(t),
                        observe(move |_: On<Activate>, mut commands: Commands| {
                            commands.queue(move |w: &mut World| set_tool(w, k));
                        }),
                    ));
                }
                r.spawn((
                    Button::new("sheet-edit-reset")
                        .label(tr("drawing-edit-sheet-reset"))
                        .build(t),
                    observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(|w: &mut World| {
                            w.resource_mut::<SheetEdit>().selected.clear();
                            edit_drawing(
                                w,
                                DrawingOp::SetTitleLayout {
                                    layout: None,
                                    label: "Reset title block".into(),
                                },
                            );
                        });
                    }),
                ));
                r.spawn((
                    Button::new("sheet-edit-done")
                        .label(tr("drawing-edit-sheet-done"))
                        .icon("check")
                        .build(t),
                    observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(finish);
                    }),
                ));
            });
        });
}

/// The selection, the item under the pointer, a drag and the line being drawn.
fn draw_overlay(
    doc: Option<Res<ActiveDocument>>,
    kind: Res<ActiveKind>,
    dui: Res<DrawingUi>,
    e: Res<SheetEdit>,
    mut g: Gizmos<SheetThin>,
) {
    if !dui.editing_sheet || *kind != ActiveKind::Drawing {
        return;
    }
    let Some(doc) = doc else {
        return;
    };
    let (Some((_, view)), Some((origin, items))) = (current_view(&doc, &dui), block(&doc, &dui))
    else {
        return;
    };
    let px = 1.0 / view.ppm;
    let at = |p: P2| v2(p) + v2(origin);
    let outline = |g: &mut Gizmos<SheetThin>, it: &BlockItem, c: Color| {
        g.linestrip_2d(tl::item_outline(it).into_iter().map(at), c);
    };
    // The block's extent, faint, so an empty one can still be found.
    if let Some((lo, hi)) = tl::layout_bounds(&items) {
        g.rect_2d(
            Isometry2d::from_translation((at(lo) + at(hi)) / 2.0),
            at(hi) - at(lo) + Vec2::splat(4.0 * px),
            Color::srgba(0.12, 0.48, 0.88, 0.35),
        );
    }
    let shown = match e.drag.filter(|d| d.moving) {
        Some(d) => dragged(&items, &e.selected, &d),
        None => items.clone(),
    };
    for it in &shown {
        let selected = e.selected.contains(&it.id);
        if selected {
            outline(&mut g, it, orange());
            for (q, _) in tl::item_grips(it) {
                g.rect_2d(
                    Isometry2d::from_translation(at(q)),
                    Vec2::splat(5.0 * px),
                    blue(),
                );
            }
        } else if e.hovered == Some(it.id) {
            outline(&mut g, it, blue());
        } else if !matches!(it.kind, BlockKind::Line { .. } | BlockKind::Circle { .. }) {
            // Texts and symbols show their boxes, to be found and picked.
            outline(&mut g, it, Color::srgba(0.12, 0.48, 0.88, 0.25));
        }
    }
    if let Some(q) = e.pointer
        && e.tool != EditTool::Select
        && e.tool != EditTool::Text
    {
        if let Some(a) = e.chain {
            match e.tool {
                EditTool::Circle => {
                    let r = (q[0] - a[0]).hypot(q[1] - a[1]) as f32;
                    g.circle_2d(Isometry2d::from_translation(at(a)), r, orange());
                    dashed(&mut g, at(a), at(q), px, orange());
                }
                EditTool::Construction => dashed(&mut g, at(a), at(q), px, orange()),
                _ => {
                    g.line_2d(at(a), at(q), orange());
                }
            }
        }
        g.circle_2d(Isometry2d::from_translation(at(q)), 2.5 * px, orange());
    }
}

/// A dashed line from `a` to `b`: 6 px dashes, 4 px gaps (`px` is a pixel in sheet mm).
fn dashed(g: &mut Gizmos<SheetThin>, a: Vec2, b: Vec2, px: f32, c: Color) {
    let len = a.distance(b);
    if len <= 0.0 {
        return;
    }
    let dir = (b - a) / len;
    let mut t = 0.0;
    while t < len {
        g.line_2d(a + dir * t, a + dir * (t + 6.0 * px).min(len), c);
        t += 10.0 * px;
    }
}

// ---------------------------------------------------------------------------------------------
// The text dialog

/// The alignments the dialog offers: (alignment, its label's catalog key).
const ALIGNS: [(Align, &str); 4] = [
    (Align::CenterLeft, "drawing-edit-sheet-align-left"),
    (Align::Center, "drawing-edit-sheet-align-center"),
    (Align::TopLeft, "drawing-edit-sheet-align-top-left"),
    (Align::BottomRight, "drawing-edit-sheet-align-bottom-right"),
];

/// Every property a text can read: the block's own, the document's custom properties and the
/// drawing's.
fn property_list(doc: &ActiveDocument) -> Vec<String> {
    let mut out: Vec<String> = cadrs_drawing::title_block::property_names()
        .into_iter()
        .map(str::to_string)
        .collect();
    let mut add = |n: &str| {
        if !n.trim().is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(n.trim())) {
            out.push(n.trim().to_string());
        }
    };
    for d in &doc.doc.properties.definitions {
        add(&d.name);
    }
    if let Some((_, d)) = active_drawing(doc) {
        for c in &d.title.custom {
            add(&c.name);
        }
    }
    out
}

/// Opens the dialog of text `id`.
fn open_text_dialog(world: &mut World, id: ItemId) {
    let Some((t, props)) = world.get_resource::<ActiveDocument>().and_then(|doc| {
        let (_, items) = block(doc, world.resource::<DrawingUi>())?;
        let t = items.into_iter().find_map(|i| match i.kind {
            BlockKind::Text(t) if i.id == id => Some(t),
            _ => None,
        })?;
        Some((t, property_list(doc)))
    }) else {
        return;
    };
    let theme = world.resource::<Theme>().clone();
    let (tf, tb) = (theme.clone(), theme.clone());
    let align = ALIGNS.iter().position(|(a, _)| *a == t.align).unwrap_or(1);
    let mut commands = world.commands();
    commands.spawn((
        Dialog::new("title-text-dialog")
            .title(tr("drawing-edit-sheet-text-title"))
            .width(420.0)
            .body(move |b| {
                let th = &theme;
                let lw = 110.0;
                b.spawn(form_row(
                    th,
                    "title-text-text-row",
                    tr("drawing-edit-sheet-text"),
                    lw,
                ))
                .with_child(
                    TextInput::new("title-text-text")
                        .value(t.text.clone())
                        .width(Val::Px(250.0))
                        .build(th),
                );
                let mut s = Select::new("title-text-property")
                    .width(Val::Px(250.0))
                    .option(tr("drawing-edit-sheet-insert-property"), true);
                for p in &props {
                    s = s.option(p.clone(), true);
                }
                b.spawn(form_row(th, "title-text-property-row", "", lw))
                    .with_child(s.selected(0).build(th));
                b.spawn(form_row(
                    th,
                    "title-text-height-row",
                    tr("drawing-edit-sheet-height"),
                    lw,
                ))
                .with_child(
                    TextInput::new("title-text-height")
                        .value(format!("{}", (t.height * 100.0).round() / 100.0))
                        .width(Val::Px(80.0))
                        .select_all_on_focus()
                        .build(th),
                );
                let mut a = Select::new("title-text-align").width(Val::Px(180.0));
                for (_, key) in ALIGNS {
                    a = a.option(tr(key), true);
                }
                b.spawn(form_row(
                    th,
                    "title-text-align-row",
                    tr("drawing-edit-sheet-align"),
                    lw,
                ))
                .with_child(a.selected(align).build(th));
                b.spawn(
                    Checkbox::new("title-text-bold")
                        .label(tr("drawing-edit-sheet-bold"))
                        .checked(t.bold)
                        .build(th),
                );
            })
            .footer(move |f| {
                let th = &tf;
                f.spawn((
                    Button::new("title-text-ok")
                        .label(tr("common-ok"))
                        .primary()
                        .build(th),
                    observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(apply_text_dialog);
                    }),
                ));
                f.spawn((
                    Button::new("title-text-cancel")
                        .label(tr("common-cancel"))
                        .build(th),
                    observe(
                        |_: On<Activate>,
                         q: Query<Entity, With<TextDialog>>,
                         mut commands: Commands| {
                            for e in &q {
                                commands.trigger(DialogClose { entity: e });
                            }
                        },
                    ),
                ));
            })
            .build(&tb),
        TextDialog(id),
        DespawnOnExit(AppState::Document),
    ));
    world.flush();
}

/// **Insert property**: `{Name}` goes into the text where its cursor is.
fn on_insert_property(
    ev: On<cadrs_ui::SelectChange>,
    q: Query<&Name>,
    mut q_sel: Query<(&Name, &mut SelectState)>,
    mut q_text: Query<(&Name, &mut EditableText)>,
) {
    if ev.index == 0
        || !q
            .get(ev.entity)
            .is_ok_and(|n| n.as_str() == "title-text-property")
    {
        return;
    }
    let mut name = None;
    for (n, mut s) in &mut q_sel {
        if n.as_str() == "title-text-property" {
            name = s.options.get(ev.index).map(|o| o.0.clone());
            s.selected = 0;
        }
    }
    let Some(name) = name else {
        return;
    };
    if let Some((_, mut t)) = q_text
        .iter_mut()
        .find(|(n, _)| n.as_str() == "title-text-text-field")
    {
        t.queue_edit(TextEdit::Insert(format!("{{{name}}}").into()));
    }
}

/// OK: the text as the dialog has it.
fn apply_text_dialog(world: &mut World) {
    let mut q = world.query::<(Entity, &TextDialog)>();
    let Some((entity, TextDialog(id))) = q.iter(world).next().map(|(e, d)| (e, *d)) else {
        return;
    };
    let mut qt = world.query::<(&Name, &EditableText)>();
    let mut typed = |name: &str| {
        qt.iter(world)
            .find(|(n, _)| n.as_str() == name)
            .map(|(_, t)| t.value().to_string())
    };
    let (text, height) = (
        typed("title-text-text-field"),
        typed("title-text-height-field"),
    );
    let align = world
        .query::<(&Name, &SelectState)>()
        .iter(world)
        .find(|(n, _)| n.as_str() == "title-text-align")
        .and_then(|(_, s)| ALIGNS.get(s.selected))
        .map(|(a, _)| *a);
    let bold = world
        .query::<(&Name, &CheckboxState)>()
        .iter(world)
        .find(|(n, _)| n.as_str() == "title-text-bold")
        .map(|(_, c)| c.checked);
    world.trigger(DialogClose { entity });
    let Some((_, items)) = world
        .get_resource::<ActiveDocument>()
        .and_then(|doc| block(doc, world.resource::<DrawingUi>()))
    else {
        return;
    };
    let mut next = items.clone();
    let Some(BlockKind::Text(t)) = next.iter_mut().find(|i| i.id == id).map(|i| &mut i.kind) else {
        return;
    };
    if let Some(s) = text.filter(|s| !s.trim().is_empty()) {
        t.text = s;
    }
    if let Some(h) = height
        .and_then(|h| h.trim().replace(',', ".").parse::<f64>().ok())
        .filter(|h| *h > 0.0 && *h < 100.0)
    {
        t.height = h;
    }
    if let Some(a) = align {
        t.align = a;
    }
    if let Some(b) = bold {
        t.bold = b;
    }
    if next != items {
        commit(world, next, "Edit title block text");
    }
}
