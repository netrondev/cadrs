//! The pop-up toolbar: Tab (outside text fields and dialogs) opens the tools of the mode the
//! toolbar is in (a sketch's, a Part Studio's, an Assembly's, a drawing's, …) beside the
//! pointer; a click starts one as its toolbar button would, and Tab, Esc or a click elsewhere
//! closes it. Its ✎ button lets the tools be dragged into another order, or out of the
//! pop-up into the "not shown" area under it (and back); the toolbar itself is unchanged.
//! Each mode's arrangement is saved beside the preferences
//! ([`cadrs_core::popup_toolbars`]).

use bevy::input::ButtonState;
use bevy::input::keyboard::KeyboardInput;
use bevy::picking::events::{PointerDrag, PointerDragEnd, PointerDragStart, PointerPress};
use bevy::prelude::*;
use bevy::ui::{UiGlobalTransform, UiTransform, Val2};
use cadrs_core::popup_toolbars::PopupToolbars;
use cadrs_ui::i18n::tr;
use cadrs_ui::prelude::*;
use cadrs_ui::tab_shortcut::{TabShortcut, TabShortcutPressed};
use cadrs_ui::{IconButton, ShortcutKey};

use crate::search_tools::{ToolEntry, launch_tool, toolbar_tools};
use crate::{AppState, DocumentStore};

pub struct PopupToolbarPlugin;

impl Plugin for PopupToolbarPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PopupState>()
            .init_resource::<PopupArrangement>()
            .init_resource::<TabKeyTaken>()
            .add_systems(OnEnter(AppState::Document), load_arrangement)
            .add_systems(OnExit(AppState::Document), |world: &mut World| {
                close(world);
                world
                    .resource_mut::<TabShortcut>()
                    .set_if_neq(TabShortcut(false));
            })
            .add_systems(
                Update,
                (claim_tab, close_on_key, close_on_mode_change)
                    .run_if(in_state(AppState::Document)),
            )
            .add_observer(|_: On<TabShortcutPressed>, mut commands: Commands| {
                commands.queue(toggle);
            })
            .add_observer(on_tool)
            .add_observer(on_drag_start)
            .add_observer(on_drag)
            .add_observer(on_drag_end);
    }
}

/// Set by a part of the app that has its own use for Tab at the moment (a drawing's note
/// editor, a table's cells), so Tab doesn't open the pop-up.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TabKeyTaken(pub bool);

/// Every mode's arrangement, as saved.
#[derive(Resource, Debug, Default, Clone)]
struct PopupArrangement(PopupToolbars);

/// The open pop-up.
#[derive(Resource, Debug, Default)]
struct PopupState {
    root: Option<Entity>,
    mode: Option<&'static str>,
    /// Its top-left corner (UI px).
    at: Vec2,
    editing: bool,
    /// The mode's tools in their default order.
    tools: Vec<ToolEntry>,
}

/// A tool's button in the pop-up: its place in [`PopupState::tools`].
#[derive(Component, Debug, Clone, Copy)]
struct PopupTool(usize);

/// The grid of the tools shown (true) or of those not shown (false), while editing.
#[derive(Component, Debug, Clone, Copy)]
struct PopupGrid(bool);

/// The Toolbar tab that holds the assembly tools (`crate::document`'s `ASSEMBLY_TAB`).
const ASSEMBLY_SECTION: usize = 5;
/// Tools per row.
const COLUMNS: usize = 8;
/// A tool button's size and the gap between buttons.
const CELL: f32 = 32.0;
const GAP: f32 = 2.0;
const PAD: f32 = 6.0;

fn load_arrangement(store: Option<Res<DocumentStore>>, mut arranged: ResMut<PopupArrangement>) {
    if let Some(store) = store {
        arranged.0 = PopupToolbars::load(store.0.root());
    }
}

/// Tab is the pop-up's where the toolbar has a mode and nothing else takes it.
fn claim_tab(world: &mut World) {
    let on = crate::document::popup_mode(world).is_some() && !world.resource::<TabKeyTaken>().0;
    world
        .resource_mut::<TabShortcut>()
        .set_if_neq(TabShortcut(on));
}

fn toggle(world: &mut World) {
    if world.resource::<PopupState>().root.is_some() {
        close(world);
    } else {
        open(world);
    }
}

pub fn close(world: &mut World) {
    let root = world.resource_mut::<PopupState>().root.take();
    if let Some(root) = root
        && let Ok(e) = world.get_entity_mut(root)
    {
        e.despawn();
    }
    let mut s = world.resource_mut::<PopupState>();
    s.editing = false;
    s.mode = None;
    s.tools.clear();
}

/// The mode's tools: Sketch (before the toolbar), then the toolbar's, without repeats; an
/// Assembly's own tools first.
fn gather(world: &mut World, mode: &str) -> Vec<ToolEntry> {
    let mut tools = Vec::new();
    toolbar_tools(world, "toolbar-lead-tools", &mut tools);
    toolbar_tools(world, "toolbar", &mut tools);
    let mut seen = std::collections::HashSet::new();
    tools.retain(|t| seen.insert(t.id.clone()));
    if mode == "assembly" {
        tools.sort_by_key(|t| t.section != Some(ASSEMBLY_SECTION));
    }
    tools
}

fn open(world: &mut World) {
    let Some(mode) = crate::document::popup_mode(world) else {
        return;
    };
    let mut q_dialogs = world.query_filtered::<(), With<cadrs_ui::DialogRoot>>();
    if q_dialogs.iter(world).next().is_some() {
        return;
    }
    let tools = gather(world, mode);
    if tools.is_empty() {
        return;
    }
    let scale = world.get_resource::<UiScale>().map_or(1.0, |s| s.0);
    let mut windows = world.query_filtered::<&Window, With<bevy::window::PrimaryWindow>>();
    let (size, cursor) = windows
        .iter(world)
        .next()
        .map(|w| (w.size() / scale, w.cursor_position().map(|c| c / scale)))
        .unwrap_or((Vec2::splat(800.0), None));
    let pointer = cursor.unwrap_or(size / 2.0);
    let shown = world
        .resource::<PopupArrangement>()
        .0
        .mode(mode)
        .arrange(&ids(&tools), &off_by_default(mode, &tools))
        .0
        .len();
    let at = place(pointer, panel_size(shown.max(1)), size);
    {
        let mut s = world.resource_mut::<PopupState>();
        s.mode = Some(mode);
        s.at = at;
        s.editing = false;
        s.tools = tools;
    }
    build(world);
}

/// The tools a mode leaves out until dragged in: an assembly shows its Assembly tab's tools
/// alone, part modelling all but those.
fn off_by_default(mode: &str, tools: &[ToolEntry]) -> Vec<String> {
    let assembly = |t: &ToolEntry| t.section == Some(ASSEMBLY_SECTION);
    tools
        .iter()
        .filter(|t| match mode {
            "assembly" => !assembly(t),
            "part" => assembly(t),
            _ => false,
        })
        .map(|t| t.id.clone())
        .collect()
}

fn ids(tools: &[ToolEntry]) -> Vec<String> {
    tools.iter().map(|t| t.id.clone()).collect()
}

/// The panel's size (UI px) with `n` tools in it, without the editing area.
fn panel_size(n: usize) -> Vec2 {
    let cols = n.min(COLUMNS);
    let rows = n.div_ceil(COLUMNS);
    Vec2::new(
        cols as f32 * (CELL + GAP) + 2.0 * PAD,
        rows as f32 * (CELL + GAP) + 2.0 * PAD + 26.0,
    )
}

/// Where a panel of `size` opens beside `pointer`: to its right, or its left where the window
/// ends, and inside the window.
fn place(pointer: Vec2, size: Vec2, window: Vec2) -> Vec2 {
    let mut x = pointer.x + 16.0;
    if x + size.x > window.x - 4.0 {
        x = pointer.x - 16.0 - size.x;
    }
    let y = (pointer.y - 20.0).min(window.y - size.y - 4.0);
    Vec2::new(x.max(4.0), y.max(4.0))
}

/// (Re)builds the open pop-up from [`PopupState`].
fn build(world: &mut World) {
    if let Some(old) = world.resource_mut::<PopupState>().root.take()
        && let Ok(e) = world.get_entity_mut(old)
    {
        e.despawn();
    }
    let theme = world.resource::<Theme>().clone();
    let s = world.resource::<PopupState>();
    let Some(mode) = s.mode else {
        return;
    };
    let (at, editing) = (s.at, s.editing);
    let tools = s.tools.clone();
    let (shown, hidden) = world
        .resource::<PopupArrangement>()
        .0
        .mode(mode)
        .arrange(&ids(&tools), &off_by_default(mode, &tools));
    let index = |id: &String| tools.iter().position(|t| &t.id == id);
    let shown: Vec<usize> = shown.iter().filter_map(index).collect();
    let hidden: Vec<usize> = hidden.iter().filter_map(index).collect();
    let t = theme.clone();
    let root = world
        .spawn((
            Name::new("popup-toolbar-root"),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            GlobalZIndex(cadrs_ui::z::MENU),
            DespawnOnExit(AppState::Document),
            // (Presses inside the panel stop at the panel.)
            observe(|mut press: On<PointerPress>, mut commands: Commands| {
                press.propagate(false);
                commands.queue(close);
            }),
        ))
        .id();
    let mode_title = mode_label(mode);
    world.entity_mut(root).with_children(|r| {
        r.spawn((
            Name::new("popup-toolbar"),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(at.x),
                top: Val::Px(at.y),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                padding: UiRect::all(Val::Px(PAD)),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(t.radius_panel)),
                max_width: Val::Px(COLUMNS as f32 * (CELL + GAP) + 2.0 * PAD + 2.0),
                ..default()
            },
            BackgroundColor(t.popover),
            BorderColor::all(t.border),
            BoxShadow::new(
                t.shadow,
                Val::Px(0.0),
                Val::Px(2.0),
                Val::Px(0.0),
                Val::Px(8.0),
            ),
            observe(|mut press: On<PointerPress>| press.propagate(false)),
        ))
        .with_children(|p| {
            p.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: Val::Px(4.0),
                min_height: Val::Px(22.0),
                ..default()
            })
            .with_children(|h| {
                h.spawn((
                    t.text(
                        mode_title,
                        t.font_xs,
                        FontWeight::MEDIUM,
                        t.muted_foreground,
                    ),
                    Node {
                        flex_grow: 1.0,
                        ..default()
                    },
                    Pickable::IGNORE,
                ));
                if editing {
                    h.spawn(
                        cadrs_ui::Button::new("popup-toolbar-reset")
                            .label(tr("popup-toolbar-reset"))
                            .ghost()
                            .small()
                            .build(&t),
                    )
                    .observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(reset);
                    });
                    h.spawn(
                        cadrs_ui::Button::new("popup-toolbar-done")
                            .label(tr("popup-toolbar-done"))
                            .primary()
                            .small()
                            .build(&t),
                    )
                    .observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(|w: &mut World| set_editing(w, false));
                    });
                } else {
                    h.spawn(
                        IconButton::new("popup-toolbar-customize", "edit")
                            .ghost()
                            .small()
                            .tooltip(tr("popup-toolbar-customize"))
                            .build(&t),
                    )
                    .observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(|w: &mut World| set_editing(w, true));
                    });
                }
            });
            grid(p, &t, &tools, &shown, true, editing);
            if editing {
                p.spawn((
                    t.text(
                        tr("popup-toolbar-not-shown"),
                        t.font_xs,
                        FontWeight::MEDIUM,
                        t.muted_foreground,
                    ),
                    Pickable::IGNORE,
                ));
                grid(p, &t, &tools, &hidden, false, editing);
            }
        });
    });
    world.resource_mut::<PopupState>().root = Some(root);
}

/// A grid of tool buttons.
fn grid(
    p: &mut ChildSpawner,
    t: &Theme,
    tools: &[ToolEntry],
    which: &[usize],
    shown: bool,
    editing: bool,
) {
    p.spawn((
        Name::new(if shown {
            "popup-toolbar-tools"
        } else {
            "popup-toolbar-not-shown"
        }),
        PopupGrid(shown),
        Node {
            display: Display::Grid,
            grid_template_columns: RepeatedGridTrack::px(
                which
                    .len()
                    .clamp(if editing { COLUMNS } else { 1 }, COLUMNS) as u16,
                CELL,
            ),
            column_gap: Val::Px(GAP),
            row_gap: Val::Px(GAP),
            // (While editing, an empty grid is still somewhere to drop a tool.)
            min_height: Val::Px(if editing { CELL } else { 0.0 }),
            border: UiRect::all(Val::Px(if editing { 1.0 } else { 0.0 })),
            border_radius: BorderRadius::all(Val::Px(t.radius)),
            ..default()
        },
        BorderColor::all(t.border),
    ))
    .with_children(|g| {
        for &i in which {
            let tool = &tools[i];
            let tip = match &tool.shortcut {
                Some(k) => format!("{} ({k})", tool.label),
                None => tool.label.clone(),
            };
            g.spawn((
                ToolButton::new(format!("popup-tool-{}", tool.id), tool.icon.clone())
                    .tooltip(tip)
                    .icon_size(20.0)
                    .disabled(!tool.enabled && !editing)
                    .build(t),
                PopupTool(i),
            ));
        }
    });
}

/// The pop-up's title: the mode's name.
fn mode_label(mode: &str) -> String {
    tr(match mode {
        "sketch" => "common-sketch",
        "sketch-3d" => "shell-tool-sketch-3d",
        "part" => "common-part-studio",
        "assembly" => "common-assembly",
        "drawing" => "common-drawing",
        _ => "popup-toolbar-tools",
    })
}

fn set_editing(world: &mut World, on: bool) {
    world.resource_mut::<PopupState>().editing = on;
    build(world);
}

fn reset(world: &mut World) {
    let Some(mode) = world.resource::<PopupState>().mode else {
        return;
    };
    arrange(world, |a| a.reset(mode));
}

/// Changes the arrangement, saves it and rebuilds the pop-up.
fn arrange(world: &mut World, change: impl FnOnce(&mut PopupToolbars)) {
    change(&mut world.resource_mut::<PopupArrangement>().0);
    let arranged = world.resource::<PopupArrangement>().0.clone();
    if let Some(store) = world.get_resource::<DocumentStore>()
        && let Err(e) = arranged.save(store.0.root())
    {
        warn!("cannot save the pop-up toolbars: {e}");
    }
    build(world);
}

/// A click on a tool (not while editing) closes the pop-up and starts it.
fn on_tool(a: On<Activate>, q: Query<&PopupTool>, mut commands: Commands) {
    let Ok(&PopupTool(i)) = q.get(a.entity) else {
        return;
    };
    commands.queue(move |world: &mut World| {
        let s = world.resource::<PopupState>();
        if s.editing {
            return;
        }
        let Some(tool) = s.tools.get(i).cloned() else {
            return;
        };
        if !tool.enabled {
            return;
        }
        close(world);
        launch_tool(world, tool.launch);
    });
}

fn on_drag_start(
    ev: On<PointerDragStart>,
    q: Query<(), With<PopupTool>>,
    state: Res<PopupState>,
    mut commands: Commands,
) {
    if state.editing && q.contains(ev.entity) {
        commands
            .entity(ev.entity)
            .insert(GlobalZIndex(cadrs_ui::z::MENU + 1));
    }
}

/// The tool follows the pointer.
fn on_drag(
    ev: On<PointerDrag>,
    mut q: Query<&mut UiTransform, With<PopupTool>>,
    state: Res<PopupState>,
    scale: Option<Res<UiScale>>,
) {
    if !state.editing {
        return;
    }
    let k = scale.map_or(1.0, |s| s.0);
    if let Ok(mut t) = q.get_mut(ev.entity) {
        t.translation = Val2::px(ev.distance.x / k, ev.distance.y / k);
    }
}

/// A tool's rectangle in the window (UI px).
fn rect_of(node: &ComputedNode, at: &UiGlobalTransform) -> Rect {
    let s = node.inverse_scale_factor();
    Rect::from_center_size(at.translation * s, node.size() * s)
}

/// Where a tool dropped at `pos` goes among `tools` (the other tools of a grid, in reading
/// order): before the first one after `pos` in reading order, or last (none).
fn landing(pos: Vec2, tools: &[(usize, Rect)]) -> Option<usize> {
    tools
        .iter()
        .find(|(_, r)| {
            let same_row = (pos.y - r.center().y).abs() <= r.height() / 2.0;
            (same_row && pos.x < r.center().x) || r.min.y > pos.y
        })
        .map(|(i, _)| *i)
}

fn on_drag_end(
    ev: On<PointerDragEnd>,
    q_tools: Query<(&PopupTool, &ChildOf, &ComputedNode, &UiGlobalTransform)>,
    q_grids: Query<(
        &PopupGrid,
        Option<&Children>,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
    state: Res<PopupState>,
    scale: Option<Res<UiScale>>,
    mut commands: Commands,
) {
    if !state.editing {
        return;
    }
    let Ok((&PopupTool(dragged), ..)) = q_tools.get(ev.entity) else {
        return;
    };
    let pos = ev.pointer.position / scale.map_or(1.0, |s| s.0);
    let Some(mode) = state.mode else {
        return;
    };
    let target = q_grids.iter().find_map(|(grid, children, node, at)| {
        // (A drop just outside a grid's edge still counts.)
        if !rect_of(node, at).inflate(GAP * 2.0).contains(pos) {
            return None;
        }
        let others: Vec<(usize, Rect)> = children
            .into_iter()
            .flat_map(|c| c.iter())
            .filter(|c| *c != ev.entity)
            .filter_map(|c| q_tools.get(c).ok())
            .map(|(t, _, n, a)| (t.0, rect_of(n, a)))
            .collect();
        Some((grid.0, landing(pos, &others)))
    });
    let tools = state.tools.clone();
    let entity = ev.entity;
    commands.queue(move |world: &mut World| {
        let Some((shown, before)) = target else {
            // Dropped elsewhere: back where it was.
            if let Some(mut t) = world.get_mut::<UiTransform>(entity) {
                t.translation = Val2::ZERO;
            }
            if let Ok(mut e) = world.get_entity_mut(entity) {
                e.remove::<GlobalZIndex>();
            }
            return;
        };
        let all = ids(&tools);
        let id = tools[dragged].id.clone();
        let before = before.map(|b| tools[b].id.clone());
        let off = off_by_default(mode, &tools);
        arrange(world, |a| {
            a.mode_mut(mode)
                .place(&all, &off, &id, before.as_deref(), shown)
        });
    });
}

/// Esc closes the pop-up.
fn close_on_key(
    mut keys: MessageReader<KeyboardInput>,
    state: Res<PopupState>,
    mut commands: Commands,
) {
    if state.root.is_none() {
        keys.clear();
        return;
    }
    if keys
        .read()
        .any(|k| k.state == ButtonState::Pressed && k.shortcut_code() == KeyCode::Escape)
    {
        commands.queue(close);
    }
}

/// The pop-up closes when the toolbar's mode changes (a sketch begun or finished, another tab).
fn close_on_mode_change(world: &mut World) {
    let s = world.resource::<PopupState>();
    if s.root.is_some() && s.mode != crate::document::popup_mode(world) {
        close(world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_tool_lands_before_the_next_in_reading_order() {
        let cell = |i: usize, col: f32, row: f32| {
            (
                i,
                Rect::from_corners(
                    Vec2::new(col * 34.0, row * 34.0),
                    Vec2::new(col * 34.0 + 32.0, row * 34.0 + 32.0),
                ),
            )
        };
        let tools = [cell(0, 0.0, 0.0), cell(1, 1.0, 0.0), cell(2, 0.0, 1.0)];
        // Left of the second tool, in the first row.
        assert_eq!(landing(Vec2::new(40.0, 16.0), &tools), Some(1));
        // After the first row's last tool: before the second row's first.
        assert_eq!(landing(Vec2::new(90.0, 16.0), &tools), Some(2));
        // After the last tool.
        assert_eq!(landing(Vec2::new(60.0, 50.0), &tools), None);
    }

    #[test]
    fn the_pop_up_opens_beside_the_pointer_inside_the_window() {
        let window = Vec2::new(1000.0, 700.0);
        let size = Vec2::new(200.0, 100.0);
        assert_eq!(
            place(Vec2::new(100.0, 100.0), size, window),
            Vec2::new(116.0, 80.0)
        );
        // Near the right edge it opens to the pointer's left; near the bottom, higher.
        assert_eq!(
            place(Vec2::new(900.0, 690.0), size, window),
            Vec2::new(684.0, 596.0)
        );
    }
}
