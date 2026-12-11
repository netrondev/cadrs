//! Sheet properties (D2.8, X5): opened from a right-click on empty sheet space ("Sheet
//! properties…"; the same menu has Edit sheet, [`super::title_edit`]) or from a sheet's context menu in the Sheets flyout ("Properties…"). It edits
//! only that sheet: its name, scale, size and orientation, border, zones and title block, and
//! the referenced part or assembly the title block reads, and what the title block says (the
//! drawing's, shown on every sheet, #267): each cell's text, which reads properties in braces,
//! its captions and its tolerance note (#555), and the drawing's own properties (the document's
//! custom properties listed by name, the referenced part's value greyed until one is typed, and
//! **Add property** for one of the drawing's alone). OK applies it as one undoable step; **Save
//! as template** keeps the title block in My templates.

use bevy::prelude::*;
use bevy::text::FontWeight;
use bevy::ui_widgets::{Activate, observe};
use cadrs_core::ElementKind;
use cadrs_core::commands::EditDrawing;
use cadrs_drawing::title_block::{Caption, CustomProperty};
use cadrs_drawing::{
    DrawingOp, ObjectRef, Orientation, Scale, SheetFormat, SheetId, SheetProps, SheetSize,
    Template, TitleProps,
};
use cadrs_ui::Button;
use cadrs_ui::i18n::{Translated, tr, tr_with};
use cadrs_ui::prelude::*;
use cadrs_ui::{CheckboxState, DialogClose, Select, SelectState, form_row};

use super::{DrawingUi, active_drawing};
use cadrs_app::{ActiveDocument, AppState};

pub struct SheetDialogPlugin;

impl Plugin for SheetDialogPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(on_sheet_menu_action)
            .add_observer(on_orientation_change);
    }
}

/// The dialog, for `sheet`; `refs[i]` is the reference option `i` stands for.
#[derive(Component, Clone)]
struct SheetPropsDialog {
    sheet: SheetId,
    refs: Vec<Option<ObjectRef>>,
    scales: Vec<Scale>,
}

/// The title block's cells as the dialog lists them: field name, catalog key, the caption that
/// heads the cell, and what an empty cell reads.
const TITLE_CELLS: [(&str, &str, Option<Caption>, &str); 12] = [
    (
        "title",
        "drawing-title-title",
        Some(Caption::Title),
        "{Name}",
    ),
    ("description", "common-description", None, "{Description}"),
    (
        "material",
        "common-material",
        Some(Caption::Material),
        "{Material}",
    ),
    (
        "number",
        "drawing-title-number",
        Some(Caption::Number),
        "{Part number}",
    ),
    (
        "revision",
        "drawing-title-revision",
        Some(Caption::Revision),
        "{Revision}",
    ),
    (
        "drawn-by",
        "drawing-title-drawn-by",
        Some(Caption::Drawn),
        "",
    ),
    ("drawn-date", "drawing-title-drawn-date", None, ""),
    (
        "checked-by",
        "drawing-title-checked-by",
        Some(Caption::Checked),
        "",
    ),
    ("checked-date", "drawing-title-checked-date", None, ""),
    (
        "approved-by",
        "drawing-title-approved-by",
        Some(Caption::Approved),
        "",
    ),
    ("approved-date", "drawing-title-approved-date", None, ""),
    (
        "company",
        "drawing-title-company",
        Some(Caption::Company),
        "",
    ),
];

/// The captions that head no cell of [`TITLE_CELLS`].
const OTHER_CAPTIONS: [Caption; 7] = [
    Caption::Name,
    Caption::Date,
    Caption::DoNotScale,
    Caption::Projection,
    Caption::Size,
    Caption::Scale,
    Caption::Sheet,
];

/// The title block field `name` of [`TITLE_CELLS`].
fn title_field<'a>(t: &'a mut TitleProps, name: &str) -> Option<&'a mut Option<String>> {
    Some(match name {
        "title" => &mut t.title,
        "description" => &mut t.description,
        "material" => &mut t.material,
        "number" => &mut t.number,
        "revision" => &mut t.revision,
        "drawn-by" => &mut t.drawn_by,
        "drawn-date" => &mut t.drawn_date,
        "checked-by" => &mut t.checked_by,
        "checked-date" => &mut t.checked_date,
        "approved-by" => &mut t.approved_by,
        "approved-date" => &mut t.approved_date,
        "company" => &mut t.company,
        _ => return None,
    })
}

/// The name of a caption's input.
fn caption_input(c: Caption) -> String {
    format!("sheet-props-caption-{}", format!("{c:?}").to_lowercase())
}

/// The title block as the dialog's fields have it now, `old` where it has none.
fn typed_title(world: &mut World, old: &TitleProps) -> TitleProps {
    let mut qt = world.query::<(&Name, &bevy::text::EditableText)>();
    let typed: std::collections::HashMap<String, String> = qt
        .iter(world)
        .filter(|(n, _)| {
            n.starts_with("sheet-props-title-") || n.starts_with("sheet-props-caption-")
        })
        .map(|(n, t)| (n.as_str().to_string(), t.value().to_string()))
        .collect();
    let mut title = old.clone();
    let text = |v: &String| Some(v.trim().to_string()).filter(|v| !v.is_empty());
    for (name, ..) in TITLE_CELLS {
        if let Some(v) = typed.get(&format!("sheet-props-title-{name}-field"))
            && let Some(f) = title_field(&mut title, name)
        {
            *f = text(v);
        }
    }
    if let Some(v) = typed.get("sheet-props-title-note-field") {
        title.note = text(v);
    }
    for c in Caption::ALL {
        if let Some(v) = typed.get(&format!("{}-field", caption_input(c))) {
            title.set_caption(c, v);
        }
    }
    // The custom property rows, in order; one without a name or a value is left out.
    let mut custom = Vec::new();
    for i in 0.. {
        let (Some(name), Some(value)) = (
            typed.get(&format!("{}-field", custom_input(i, "name"))),
            typed.get(&format!("{}-field", custom_input(i, "value"))),
        ) else {
            break;
        };
        let (name, value) = (name.trim(), value.trim());
        if !name.is_empty()
            && !value.is_empty()
            && !custom.iter().any(|c: &CustomProperty| c.name == name)
        {
            custom.push(CustomProperty {
                name: name.to_string(),
                value: value.to_string(),
            });
        }
    }
    if typed.contains_key(&format!("{}-field", custom_input(0, "name"))) {
        title.custom = custom;
    }
    title
}

/// The name of custom property row `i`'s name or value input.
fn custom_input(i: usize, part: &str) -> String {
    format!("sheet-props-title-custom-{i}-{part}")
}

/// The custom properties' list (rows are added to it).
#[derive(Component)]
struct CustomRows;

/// One custom property row: its name and value, what an empty value reads, the name fixed (a
/// property of the document's).
fn custom_row(
    t: &Theme,
    i: usize,
    (name, value, reads, fixed): (&str, &str, &str, bool),
    locked: bool,
) -> impl Bundle {
    (
        Name::new(format!("sheet-props-title-custom-{i}-row")),
        Node {
            column_gap: Val::Px(12.0),
            align_items: AlignItems::Center,
            ..default()
        },
        children![
            TextInput::new(custom_input(i, "name"))
                .value(name.to_string())
                .placeholder(tr("drawing-title-custom-name"))
                .width(Val::Px(138.0))
                .disabled(locked || fixed)
                .build(t),
            TextInput::new(custom_input(i, "value"))
                .value(value.to_string())
                .placeholder(reads.to_string())
                .width(Val::Px(220.0))
                .disabled(locked)
                .build(t),
        ],
    )
}

/// **Add property**: an empty row at the end of the list.
fn add_custom_row(world: &mut World) {
    let mut q = world.query_filtered::<(Entity, Option<&Children>), With<CustomRows>>();
    let Some((list, n)) = q
        .iter(world)
        .next()
        .map(|(e, c)| (e, c.map_or(0, |c| c.len())))
    else {
        return;
    };
    let t = world.resource::<Theme>().clone();
    world.commands().entity(list).with_children(|p| {
        p.spawn(custom_row(&t, n, ("", "", "", false), false));
    });
    world.flush();
}

/// **Save as template**: the title block as typed, with the sheet's size and the drawing's
/// units and projection, kept in My templates under the name typed (one of that name is
/// replaced).
fn save_as_template(world: &mut World) {
    let mut q = world.query::<&SheetPropsDialog>();
    let Some(sheet) = q.iter(world).next().map(|d| d.sheet) else {
        return;
    };
    let Some((format, units, projection, old, drawing_name)) =
        world.get_resource::<ActiveDocument>().and_then(|doc| {
            let (id, d) = active_drawing(doc)?;
            let name = doc.doc.element(id).map(|e| e.name.clone())?;
            Some((
                d.sheet(sheet)?.format,
                d.units,
                d.projection,
                d.title.clone(),
                name,
            ))
        })
    else {
        return;
    };
    let title = typed_title(world, &old).for_template();
    // The size and orientation as the dialog has them now.
    let mut qs = world.query::<(&Name, &SelectState)>();
    let mut picked = |name: &str| {
        qs.iter(world)
            .find(|(n, _)| n.as_str() == name)
            .map(|(_, s)| s.selected)
    };
    let size = picked("sheet-props-size").and_then(|i| SheetSize::ALL.get(i).copied());
    let orientation =
        picked("sheet-props-orientation").and_then(|i| Orientation::ALL.get(i).copied());
    let format = SheetFormat::new(
        size.unwrap_or(format.size),
        orientation.unwrap_or(format.orientation),
    );
    let mut qt = world.query::<(&Name, &bevy::text::EditableText)>();
    let name = qt
        .iter(world)
        .find(|(n, _)| n.as_str() == "sheet-props-template-name-field")
        .map(|(_, t)| t.value().to_string())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or(drawing_name);
    let template = Template::saved(&name, format, units, projection, title);
    let store = world.resource::<cadrs_app::DocumentStore>().clone();
    let mut lib = world.resource_mut::<crate::create_dialog::TemplateLibrary>();
    lib.ensure_loaded(&store);
    lib.custom.retain(|t| t.name != template.name);
    lib.custom.push(template.clone());
    lib.save(&store);
    let theme = world.resource::<Theme>().clone();
    let mut commands = world.commands();
    cadrs_ui::show_toast(
        &mut commands,
        &theme,
        tr_with("drawing-title-template-saved", &[("name", &template.name)]),
    );
    world.flush();
}

/// The anchor of the sheet's right-click menu.
#[derive(Component)]
struct SheetSpaceMenu;

/// A right-click on the sheet: its menu.
pub fn open_sheet_menu(world: &mut World, pos: Vec2) {
    let editing = world.resource::<DrawingUi>().editing_sheet;
    let theme = world.resource::<Theme>().clone();
    let mut commands = world.commands();
    let menu = Menu::new("sheet-space-menu")
        .min_width(190.0)
        .item(
            MenuItem::new(
                "sheet-space-properties",
                tr("drawing-sheet-properties-ellipsis"),
            )
            .icon("info"),
        )
        .item(
            MenuItem::new(
                "sheet-space-drawing-properties",
                tr("drawing-drawing-properties-ellipsis"),
            )
            .icon("tool"),
        )
        .item(if editing {
            MenuItem::new("sheet-space-edit-sheet", tr("drawing-edit-sheet-finish")).icon("check")
        } else {
            MenuItem::new("sheet-space-edit-sheet", tr("drawing-edit-sheet")).icon("sheet-edit")
        })
        .separator()
        .item(
            MenuItem::new(
                "sheet-space-insert-view",
                tr("drawing-insert-view-ellipsis"),
            )
            .icon("part"),
        )
        .item(
            MenuItem::new("sheet-space-fit", tr("common-zoom-to-fit"))
                .shortcut("F")
                .icon("find"),
        );
    let anchor = open_context_menu(&mut commands, pos, menu.build(&theme));
    commands
        .entity(anchor)
        .insert((SheetSpaceMenu, DespawnOnExit(AppState::Document)));
    world.flush();
}

fn on_sheet_menu_action(
    ev: On<MenuAction>,
    q: Query<(), With<SheetSpaceMenu>>,
    mut commands: Commands,
) {
    if !q.contains(ev.entity) {
        return;
    }
    match ev.item.as_str() {
        "sheet-space-properties" => commands.queue(|w: &mut World| {
            let sheet = w.get_resource::<ActiveDocument>().and_then(|doc| {
                let (id, d) = active_drawing(doc)?;
                let ui = w.resource::<DrawingUi>();
                d.sheets.get(ui.sheet_index(id, d)).map(|s| s.id)
            });
            if let Some(s) = sheet {
                open_sheet_properties(w, s);
            }
        }),
        "sheet-space-insert-view" => commands.queue(super::view_tools::open_insert_view),
        "sheet-space-edit-sheet" => commands.queue(|w: &mut World| {
            if w.resource::<DrawingUi>().editing_sheet {
                super::title_edit::finish(w);
            } else {
                super::title_edit::start(w);
            }
        }),
        "sheet-space-drawing-properties" => commands.queue(|w: &mut World| {
            w.resource_mut::<DrawingUi>().props_open = true;
        }),
        "sheet-space-fit" => commands.queue(|w: &mut World| {
            let rect = *w.resource::<cadrs_app::viewport::ViewportRect>();
            let Some((sheet, size)) = w.get_resource::<ActiveDocument>().and_then(|doc| {
                let (id, d) = active_drawing(doc)?;
                let ui = w.resource::<DrawingUi>();
                d.sheets
                    .get(ui.sheet_index(id, d))
                    .map(|s| ((id, s.id), s.size_mm()))
            }) else {
                return;
            };
            let mut ui = w.resource_mut::<DrawingUi>();
            let area = super::sheet_area(&rect, &ui);
            ui.views.insert(sheet, super::fitted_view(size, area));
        }),
        _ => {}
    }
}

/// Opens Sheet properties for `sheet` of the active drawing.
pub fn open_sheet_properties(world: &mut World, sheet: SheetId) {
    let Some(doc) = world.get_resource::<ActiveDocument>() else {
        return;
    };
    let Some((_, d)) = active_drawing(doc) else {
        return;
    };
    let Some(s) = d.sheet(sheet).cloned() else {
        return;
    };
    let mut title = d.title.clone();
    // Locked drawing properties (Drawing properties ▸ Lock) lock the title block's too.
    let title_locked = d.locked;
    let title_values: Vec<(&str, &str, String)> = TITLE_CELLS
        .iter()
        .map(|(name, key, ..)| {
            let v = title_field(&mut title, name).and_then(|v| v.clone());
            (*name, *key, v.unwrap_or_default())
        })
        .collect();
    let note = title.note.clone().unwrap_or_default();
    let captions = title.captions.clone();
    // The drawing's own properties, then the document's custom ones it gives no value, each
    // showing the referenced part's value until one is typed.
    let part = super::reference_props(&doc.doc, s.reference);
    let part_value = |name: &str| {
        part.more
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    let defined: Vec<String> = doc
        .doc
        .properties
        .definitions
        .iter()
        .map(|d| d.name.clone())
        .collect();
    let mut custom_rows: Vec<(String, String, String, bool)> = title
        .custom
        .iter()
        .map(|c| {
            let fixed = defined.iter().any(|d| d.eq_ignore_ascii_case(&c.name));
            (c.name.clone(), c.value.clone(), part_value(&c.name), fixed)
        })
        .collect();
    for d in &defined {
        if !custom_rows.iter().any(|r| r.0.eq_ignore_ascii_case(d)) {
            custom_rows.push((d.clone(), String::new(), part_value(d), true));
        }
    }
    if custom_rows.is_empty() {
        custom_rows.push(Default::default());
    }
    let template_name = active_drawing(doc)
        .and_then(|(id, _)| doc.doc.element(id))
        .map(|e| e.name.clone())
        .unwrap_or_default();
    // Reference choices: none, then every Part Studio and Assembly of the document.
    let mut refs: Vec<Option<ObjectRef>> = vec![None];
    let mut ref_labels = vec![tr("common-none")];
    for el in &doc.doc.elements {
        if matches!(
            el.kind,
            ElementKind::PartStudio { .. } | ElementKind::Assembly
        ) {
            refs.push(Some(ObjectRef {
                element: el.id.0,
                part: None,
            }));
            ref_labels.push(el.name.clone());
        }
    }
    let ref_selected = match s.reference {
        None => 0,
        Some(r) => refs
            .iter()
            .position(|x| x.map(|x| x.element) == Some(r.element))
            .unwrap_or_else(|| {
                refs.push(Some(r));
                ref_labels.push(
                    super::reference_props(&doc.doc, Some(r))
                        .name
                        .unwrap_or_default(),
                );
                refs.len() - 1
            }),
    };
    let mut scales: Vec<Scale> = Scale::COMMON.to_vec();
    if !scales.contains(&s.scale) {
        scales.push(s.scale);
    }
    let scale_selected = scales.iter().position(|x| *x == s.scale).unwrap_or(0);
    let size_selected = SheetSize::ALL
        .iter()
        .position(|x| *x == s.format.size)
        .unwrap_or(0);
    let orient_selected = Orientation::ALL
        .iter()
        .position(|x| *x == s.format.orientation)
        .unwrap_or(0);
    let theme = world.resource::<Theme>().clone();
    let (tb, tf) = (theme.clone(), theme.clone());
    let dialog = SheetPropsDialog {
        sheet,
        refs,
        scales: scales.clone(),
    };
    let name = s.name.clone();
    let mut commands = world.commands();
    commands.spawn((
        Dialog::new("sheet-properties-dialog")
            .title(tr_with(
                "drawing-sheet-properties-title",
                &[("name", &name)],
            ))
            .width(560.0)
            .body(move |b| {
                let t = &tb;
                let lw = 150.0;
                b.spawn(form_row(t, "sheet-props-name-row", tr("common-name"), lw))
                    .with_child(
                        TextInput::new("sheet-props-name")
                            .value(name)
                            .width(Val::Px(220.0))
                            .build(t),
                    );
                let mut sc = Select::new("sheet-props-scale").width(Val::Px(220.0));
                for x in &scales {
                    sc = sc.option(x.label(), true);
                }
                b.spawn(form_row(
                    t,
                    "sheet-props-scale-row",
                    tr("drawing-scale"),
                    lw,
                ))
                .with_child(sc.selected(scale_selected).build(t));
                // Any other ratio, typed (#330): it wins over the list when it reads as one.
                b.spawn(form_row(t, "sheet-props-scale-custom-row", "", lw))
                    .with_child(
                        TextInput::new("sheet-props-scale-custom")
                            .placeholder(tr("drawing-scale-custom"))
                            .width(Val::Px(220.0))
                            .build(t),
                    );
                let mut sz = Select::new("sheet-props-size").width(Val::Px(220.0));
                for x in SheetSize::ALL {
                    sz = sz.option(x.oriented_label(s.format.orientation), true);
                }
                b.spawn(form_row(t, "sheet-props-size-row", tr("common-size"), lw))
                    .with_child(sz.selected(size_selected).build(t));
                let mut or = Select::new("sheet-props-orientation").width(Val::Px(220.0));
                for x in Orientation::ALL {
                    or = or.option(super::create_dialog::orientation_name(x), true);
                }
                b.spawn(form_row(
                    t,
                    "sheet-props-orientation-row",
                    tr("drawing-orientation"),
                    lw,
                ))
                .with_child(or.selected(orient_selected).build(t));
                b.spawn((
                    t.text(
                        tr("drawing-sheet-border-and-zones"),
                        t.font_base,
                        FontWeight::SEMIBOLD,
                        t.foreground,
                    ),
                    Translated("drawing-sheet-border-and-zones"),
                    Node {
                        margin: UiRect::top(Val::Px(6.0)),
                        ..default()
                    },
                ));
                b.spawn(
                    Checkbox::new("sheet-props-border")
                        .label(tr("drawing-sheet-show-border"))
                        .checked(s.border)
                        .build(t),
                );
                b.spawn(
                    Checkbox::new("sheet-props-zones")
                        .label(tr("drawing-sheet-show-zones"))
                        .checked(s.zones)
                        .build(t),
                );
                b.spawn(
                    Checkbox::new("sheet-props-title-block")
                        .label(tr("drawing-sheet-show-title-block"))
                        .checked(s.title_block)
                        .build(t),
                );
                let mut rf = Select::new("sheet-props-reference")
                    .width(Val::Px(220.0))
                    .open_up();
                for l in ref_labels {
                    rf = rf.option(l, true);
                }
                b.spawn(form_row(
                    t,
                    "sheet-props-reference-row",
                    tr("drawing-sheet-referenced-object"),
                    lw,
                ))
                .with_child(rf.selected(ref_selected).build(t));
                b.spawn((
                    t.text(
                        tr("drawing-sheet-reference-help"),
                        t.font_sm,
                        FontWeight::NORMAL,
                        t.muted_foreground,
                    ),
                    Translated("drawing-sheet-reference-help"),
                    Node {
                        max_width: Val::Px(400.0),
                        ..default()
                    },
                ))
                .insert(TextLayout::new(
                    bevy::text::Justify::Left,
                    bevy::text::LineBreak::WordBoundary,
                ));
                // The title block's own fields, the same on every sheet (#267).
                b.spawn((
                    t.text(
                        tr("drawing-title-fields"),
                        t.font_base,
                        FontWeight::SEMIBOLD,
                        t.foreground,
                    ),
                    Translated("drawing-title-fields"),
                    Node {
                        margin: UiRect::top(Val::Px(6.0)),
                        ..default()
                    },
                ));
                b.spawn((
                    Name::new("sheet-props-title-help"),
                    t.text(
                        tr("drawing-title-help"),
                        t.font_sm,
                        FontWeight::NORMAL,
                        t.muted_foreground,
                    ),
                    Translated("drawing-title-help"),
                    Node {
                        max_width: Val::Px(500.0),
                        ..default()
                    },
                ))
                .insert(TextLayout::new(
                    bevy::text::Justify::Left,
                    bevy::text::LineBreak::WordBoundary,
                ));
                // A caption's input shows the block's own caption until one is typed.
                let caption = |c: Caption| {
                    TextInput::new(caption_input(c))
                        .value(captions.get(&c).cloned().unwrap_or_default())
                        .placeholder(c.default_text())
                        .width(Val::Px(130.0))
                        .disabled(title_locked)
                        .build(t)
                };
                for ((name, key, value), (_, _, heads, reads)) in
                    title_values.iter().zip(TITLE_CELLS)
                {
                    b.spawn(form_row(
                        t,
                        format!("sheet-props-title-{name}-row"),
                        tr(key),
                        lw,
                    ))
                    .with_children(|r| {
                        r.spawn(
                            TextInput::new(format!("sheet-props-title-{name}"))
                                .value(value.clone())
                                .placeholder(reads)
                                .width(Val::Px(220.0))
                                .disabled(title_locked)
                                .build(t),
                        );
                        if let Some(c) = heads {
                            r.spawn(caption(c));
                        }
                    });
                }
                b.spawn((
                    Name::new("sheet-props-title-note-row"),
                    Node {
                        column_gap: Val::Px(12.0),
                        ..default()
                    },
                ))
                .with_children(|r| {
                    r.spawn((
                        t.text(
                            tr("drawing-title-note"),
                            t.font_base,
                            FontWeight::MEDIUM,
                            t.foreground,
                        ),
                        Translated("drawing-title-note"),
                        Node {
                            width: Val::Px(lw),
                            flex_shrink: 0.0,
                            margin: UiRect::top(Val::Px(6.0)),
                            ..default()
                        },
                    ));
                    r.spawn(
                        TextInput::new("sheet-props-title-note")
                            .value(note.clone())
                            .lines(5)
                            .width(Val::Px(362.0))
                            .disabled(title_locked)
                            .build(t),
                    );
                });
                b.spawn((
                    t.text(
                        tr("drawing-title-captions"),
                        t.font_base,
                        FontWeight::SEMIBOLD,
                        t.foreground,
                    ),
                    Translated("drawing-title-captions"),
                    Node {
                        margin: UiRect::top(Val::Px(6.0)),
                        ..default()
                    },
                ));
                for c in OTHER_CAPTIONS {
                    b.spawn(form_row(
                        t,
                        format!("{}-row", caption_input(c)),
                        c.default_text(),
                        lw,
                    ))
                    .with_child(caption(c));
                }
                b.spawn((
                    t.text(
                        tr("drawing-title-custom"),
                        t.font_base,
                        FontWeight::SEMIBOLD,
                        t.foreground,
                    ),
                    Translated("drawing-title-custom"),
                    Node {
                        margin: UiRect::top(Val::Px(6.0)),
                        ..default()
                    },
                ));
                b.spawn((
                    t.text(
                        tr("drawing-title-custom-help"),
                        t.font_sm,
                        FontWeight::NORMAL,
                        t.muted_foreground,
                    ),
                    Translated("drawing-title-custom-help"),
                    Node {
                        max_width: Val::Px(500.0),
                        ..default()
                    },
                ))
                .insert(TextLayout::new(
                    bevy::text::Justify::Left,
                    bevy::text::LineBreak::WordBoundary,
                ));
                b.spawn((
                    Name::new("sheet-props-title-custom-list"),
                    CustomRows,
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        ..default()
                    },
                ))
                .with_children(|l| {
                    for (i, (name, value, reads, fixed)) in custom_rows.iter().enumerate() {
                        l.spawn(custom_row(t, i, (name, value, reads, *fixed), title_locked));
                    }
                });
                if !title_locked {
                    b.spawn((
                        Button::new("sheet-props-add-custom")
                            .label(tr("drawing-title-add-custom"))
                            .icon("plus")
                            .build(t),
                        observe(|_: On<Activate>, mut commands: Commands| {
                            commands.queue(add_custom_row);
                        }),
                    ));
                }
                b.spawn(form_row(
                    t,
                    "sheet-props-template-row",
                    tr("drawing-title-template-name"),
                    lw,
                ))
                .with_children(|r| {
                    r.spawn(
                        TextInput::new("sheet-props-template-name")
                            .value(template_name.clone())
                            .width(Val::Px(220.0))
                            .build(t),
                    );
                    r.spawn((
                        Button::new("sheet-props-save-template")
                            .label(tr("drawing-title-save-template"))
                            .build(t),
                        observe(|_: On<Activate>, mut commands: Commands| {
                            commands.queue(save_as_template);
                        }),
                    ));
                });
            })
            .footer(move |f| {
                let t = &tf;
                f.spawn((
                    Button::new("sheet-props-ok")
                        .label(tr("common-ok"))
                        .primary()
                        .build(t),
                    observe(|_: On<Activate>, mut commands: Commands| {
                        commands.queue(apply_sheet_properties);
                    }),
                ));
                f.spawn((
                    Button::new("sheet-props-cancel")
                        .label(tr("common-cancel"))
                        .build(t),
                    observe(
                        |_: On<Activate>,
                         q: Query<Entity, With<SheetPropsDialog>>,
                         mut commands: Commands| {
                            for e in &q {
                                commands.trigger(DialogClose { entity: e });
                            }
                        },
                    ),
                ));
            })
            .build(&theme),
        dialog,
        DespawnOnExit(AppState::Document),
    ));
    world.flush();
}

/// The Size list shows width × height the way the chosen orientation turns the sheet.
fn on_orientation_change(
    ev: On<cadrs_ui::SelectChange>,
    q: Query<&Name>,
    mut q_sel: Query<(&Name, &mut SelectState)>,
) {
    if !q
        .get(ev.entity)
        .is_ok_and(|n| n.as_str() == "sheet-props-orientation")
    {
        return;
    }
    let orientation = Orientation::ALL[ev.index.min(1)];
    for (n, mut state) in &mut q_sel {
        if n.as_str() == "sheet-props-size" {
            for (i, size) in SheetSize::ALL.iter().enumerate() {
                if let Some(o) = state.options.get_mut(i) {
                    o.0 = size.oriented_label(orientation);
                }
            }
        }
    }
}

fn apply_sheet_properties(world: &mut World) {
    let mut q = world.query::<(Entity, &SheetPropsDialog)>();
    let Some((entity, dialog)) = q.iter(world).next().map(|(e, d)| (e, d.clone())) else {
        return;
    };
    let mut selects = std::collections::HashMap::new();
    let mut qs = world.query::<(&Name, &SelectState)>();
    for (n, s) in qs.iter(world) {
        selects.insert(n.as_str().to_string(), s.selected);
    }
    let mut checks = std::collections::HashMap::new();
    let mut qc = world.query::<(&Name, &CheckboxState)>();
    for (n, c) in qc.iter(world) {
        checks.insert(n.as_str().to_string(), c.checked);
    }
    let mut qt = world.query::<(&Name, &bevy::text::EditableText)>();
    let new_name = qt
        .iter(world)
        .find(|(n, _)| n.as_str() == "sheet-props-name-field")
        .map(|(_, t)| t.value().to_string());
    let typed_scale = qt
        .iter(world)
        .find(|(n, _)| n.as_str() == "sheet-props-scale-custom-field")
        .and_then(|(_, t)| Scale::parse(t.value().to_string().as_str()));
    let Some((element, sheet, old_title)) =
        world.get_resource::<ActiveDocument>().and_then(|doc| {
            let (id, d) = active_drawing(doc)?;
            Some((id, d.sheet(dialog.sheet)?.clone(), d.title.clone()))
        })
    else {
        return;
    };
    let title = typed_title(world, &old_title);
    let get = |k: &str| selects.get(k).copied();
    let props = SheetProps {
        format: SheetFormat::new(
            get("sheet-props-size")
                .and_then(|i| SheetSize::ALL.get(i).copied())
                .unwrap_or(sheet.format.size),
            get("sheet-props-orientation")
                .and_then(|i| Orientation::ALL.get(i).copied())
                .unwrap_or(sheet.format.orientation),
        ),
        scale: typed_scale.unwrap_or(
            get("sheet-props-scale")
                .and_then(|i| dialog.scales.get(i).copied())
                .unwrap_or(sheet.scale),
        ),
        border: checks
            .get("sheet-props-border")
            .copied()
            .unwrap_or(sheet.border),
        zones: checks
            .get("sheet-props-zones")
            .copied()
            .unwrap_or(sheet.zones),
        title_block: checks
            .get("sheet-props-title-block")
            .copied()
            .unwrap_or(sheet.title_block),
        reference: get("sheet-props-reference")
            .and_then(|i| dialog.refs.get(i).copied())
            .unwrap_or(sheet.reference),
    };
    let format_changed = props.format != sheet.format;
    if let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() {
        if let Some(n) = new_name
            && n.trim() != sheet.name
            && !n.trim().is_empty()
        {
            let _ = doc.execute(&EditDrawing {
                element,
                op: DrawingOp::RenameSheet {
                    id: sheet.id,
                    name: n,
                },
            });
        }
        let set = DrawingOp::SetSheetProps {
            id: sheet.id,
            props,
        };
        let op = if title == old_title {
            set
        } else {
            DrawingOp::Batch {
                label: set.label(),
                ops: vec![set, DrawingOp::SetTitle(title)],
            }
        };
        if let Err(e) = doc.execute(&EditDrawing { element, op }) {
            warn!("cannot change the sheet: {e}");
        }
    }
    if format_changed {
        // A new size: fit it again.
        world
            .resource_mut::<DrawingUi>()
            .views
            .remove(&(element, sheet.id));
    }
    world.trigger(DialogClose { entity });
}
