//! Whole-document native export and library import.
use crate::{ActiveDocument, AppClock, AppState, DocumentStore, UserProfile};
use bevy::{
    prelude::*,
    text::{EditableText, FontWeight, TextEdit},
    ui_widgets::Activate,
};
use cadrs_ui::i18n::{Translated, tr, tr_with};
use cadrs_ui::{
    Button, DialogClose, Notification, TextInputField, TextSubmit, prelude::*, show_notification,
};
use std::path::{Path, PathBuf};

pub struct NativeDocumentPlugin;
impl Plugin for NativeDocumentPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(activate)
            .add_observer(submit)
            .add_systems(Update, (folder_picked, finish_products));
    }
}
/// The open export dialog; `product`: the Part Studio it publishes as a product package.
#[derive(Component)]
struct NativeExport {
    product: Option<cadrs_core::ElementId>,
}

pub fn open_export(world: &mut World) {
    open(world, None);
}

/// The document menu's Publish product package…: the active Part Studio or Assembly, configured
/// or not, else the document's first configured one.
pub fn open_product_export(world: &mut World) {
    let Some(doc) = world.get_resource::<ActiveDocument>() else {
        return;
    };
    let studio = doc
        .active
        .and_then(|id| doc.doc.element(id))
        .filter(|e| e.is_studio())
        .or(cadrs_core::product_package::studios(&doc.doc)
            .first()
            .copied())
        .map(|e| e.id);
    match studio {
        Some(id) => open(world, Some(id)),
        None => notify(world, Notification::warning(tr("io-product-none"))),
    }
}

fn open(world: &mut World, product: Option<cadrs_core::ElementId>) {
    let Some(doc) = world.get_resource::<ActiveDocument>() else {
        return;
    };
    let base = doc.doc.name.clone();
    let uncoded: Vec<String> = product
        .map(|id| cadrs_core::product_package::priced_parts(&doc.doc, id))
        .unwrap_or_default()
        .into_iter()
        .filter(|p| !p.missing.is_empty())
        .map(|p| p.name)
        .collect();
    let uncoded = (!uncoded.is_empty()).then(|| {
        tr_with(
            "io-product-uncoded",
            &[
                ("property", cadrs_core::product_package::PRICE_CODE),
                ("parts", &uncoded.join(", ")),
            ],
        )
    });
    let no_floor = product
        .and_then(|id| doc.doc.element(id))
        .is_some_and(|e| cadrs_core::product_package::floor_plane(e).is_none());
    let (title, format, contents) = match product.and_then(|id| doc.doc.element(id)) {
        Some(studio) => (
            tr("io-product-title"),
            tr("io-product-format"),
            tr_with(
                "io-product-contents",
                &[
                    ("studio", &studio.name),
                    ("inputs", &studio.configuration.inputs.len().to_string()),
                ],
            ),
        ),
        None => (
            tr("io-native-export-title"),
            tr("io-native-export-format"),
            tr("io-native-export-contents"),
        ),
    };
    let dir = crate::export_dir(world)
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let theme = world.resource::<Theme>().clone();
    let (body, footer) = (theme.clone(), theme.clone());
    world.commands().spawn((
        Dialog::new("native-export-dialog")
            .title(title)
            .width(460.0)
            .body(move |b| {
                let t = &body;
                b.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(10.0),
                    width: Val::Percent(100.0),
                    ..default()
                })
                .with_children(|g| {
                    g.spawn((
                        t.text(
                            tr("common-file-name"),
                            t.font_base,
                            FontWeight::BOLD,
                            t.foreground,
                        ),
                        Translated("common-file-name"),
                    ));
                    g.spawn(
                        TextInput::new("native-export-name")
                            .value(base)
                            .autofocus()
                            .select_all_on_focus()
                            .width(Val::Percent(100.0))
                            .height(26.0)
                            .build(t),
                    );
                    g.spawn(t.text(format, t.font_base, FontWeight::NORMAL, t.foreground));
                    g.spawn(t.text(contents, t.font_sm, FontWeight::NORMAL, t.muted_foreground))
                        .insert((
                            TextLayout::new(
                                bevy::text::Justify::Left,
                                bevy::text::LineBreak::WordBoundary,
                            ),
                            Node {
                                width: Val::Percent(100.0),
                                min_width: Val::Px(0.0),
                                ..default()
                            },
                        ));
                    g.spawn((
                        t.text(
                            tr("common-folder"),
                            t.font_base,
                            FontWeight::BOLD,
                            t.foreground,
                        ),
                        Translated("common-folder"),
                    ));
                    g.spawn(
                        TextInput::new("native-export-folder")
                            .value(dir)
                            .width(Val::Percent(100.0))
                            .height(26.0)
                            .build(t),
                    );
                    g.spawn(
                        Button::new("native-export-browse")
                            .label(tr("common-browse"))
                            .outline()
                            .build(t),
                    );
                    // Parts without a Price code for CPQ as they are or in any of their
                    // configurations: a notice only, the codes are set in the parts.
                    if let Some(text) = &uncoded {
                        g.spawn(t.text(text.clone(), t.font_sm, FontWeight::NORMAL, t.danger))
                            .insert((
                                Name::new("product-uncoded"),
                                TextLayout::new(
                                    bevy::text::Justify::Left,
                                    bevy::text::LineBreak::WordBoundary,
                                ),
                                Node {
                                    width: Val::Percent(100.0),
                                    min_width: Val::Px(0.0),
                                    ..default()
                                },
                            ));
                    }
                    // The plane the CPQ stands the product on, else a warning.
                    if no_floor {
                        g.spawn(t.text(
                            tr_with(
                                "io-product-no-floor",
                                &[("plane", cadrs_core::product_package::FLOOR_PLANE)],
                            ),
                            t.font_sm,
                            FontWeight::NORMAL,
                            t.danger,
                        ))
                        .insert((
                            Name::new("product-no-floor"),
                            TextLayout::new(
                                bevy::text::Justify::Left,
                                bevy::text::LineBreak::WordBoundary,
                            ),
                            Node {
                                width: Val::Percent(100.0),
                                min_width: Val::Px(0.0),
                                ..default()
                            },
                        ));
                    }
                });
            })
            .footer(move |f| {
                f.spawn(
                    Button::new("native-export-ok")
                        .label(tr("common-export"))
                        .primary()
                        .build(&footer),
                );
                f.spawn(
                    Button::new("native-export-cancel")
                        .label(tr("common-cancel"))
                        .build(&footer),
                );
            })
            .build(&theme),
        NativeExport { product },
        DespawnOnExit(AppState::Document),
    ));
    world.flush();
}
fn field(world: &mut World, name: &str) -> String {
    let mut q = world.query_filtered::<(&Name, &EditableText), With<TextInputField>>();
    q.iter(world)
        .find(|(n, _)| n.as_str() == name)
        .map(|(_, t)| t.value().to_string())
        .unwrap_or_default()
}
fn close(world: &mut World) {
    let mut q = world.query_filtered::<Entity, With<NativeExport>>();
    for entity in q.iter(world).collect::<Vec<_>>() {
        world.trigger(DialogClose { entity });
    }
}
fn notify(world: &mut World, note: Notification) {
    let theme = world.resource::<Theme>().clone();
    show_notification(
        &mut world.commands(),
        &theme,
        note.name("native-document-toast"),
    );
    world.flush();
}
fn export(world: &mut World) {
    let name = field(world, "native-export-name-field");
    let folder = field(world, "native-export-folder-field");
    if name.trim().is_empty() || folder.trim().is_empty() {
        notify(world, Notification::warning(tr("io-native-export-missing")));
        return;
    }
    let product = {
        let mut q = world.query::<&NativeExport>();
        q.iter(world).find_map(|d| d.product)
    };
    let ext = match product {
        Some(_) => cadrs_core::product_package::EXTENSION,
        None => "cadrs",
    };
    let base = name.trim();
    let suffix = format!(".{ext}");
    let base = if base.to_ascii_lowercase().ends_with(&suffix) {
        &base[..base.len() - suffix.len()]
    } else {
        base
    };
    let (base, folder) = (base.to_string(), folder.trim().to_string());
    if world.get_resource::<ActiveDocument>().is_none() {
        return;
    }
    // The package carries the document's thumbnail: drawn first if the saved one is not of the
    // document as it is now (issue #232: a document exported before it was ever closed had the
    // placeholder).
    close(world);
    crate::thumbnail::then(world, move |world| match product {
        Some(studio) => start_product(world, base, folder, studio),
        None => write_package(world, &base, &folder, None, &[]),
    });
}

/// A product package waiting for its combinations to be pre-built on the rebuild worker.
#[derive(Component)]
struct RunningProduct {
    pending:
        cadrs_core::rebuild::PendingJob<Result<Vec<cadrs_core::product_package::Prebuilt>, String>>,
    base: String,
    folder: String,
    studio: cadrs_core::ElementId,
}

/// Pre-builds `studio`'s combinations, then writes its package ([`finish_products`]); with too
/// many combinations, writes it without them and says so.
fn start_product(world: &mut World, base: String, folder: String, studio: cadrs_core::ElementId) {
    let Some(doc) = world.get_resource::<ActiveDocument>() else {
        return;
    };
    match cadrs_core::product_package::prebuild_job(&doc.doc, studio) {
        Ok(pending) => {
            notify(world, Notification::info(tr("io-product-prebuilding")));
            world.spawn((
                RunningProduct {
                    pending,
                    base,
                    folder,
                    studio,
                },
                DespawnOnExit(AppState::Document),
            ));
        }
        Err(why) => {
            notify(
                world,
                Notification::warning(tr_with("io-product-not-prebuilt", &[("error", &why)])),
            );
            write_package(world, &base, &folder, Some(studio), &[]);
        }
    }
}

fn finish_products(world: &mut World) {
    let mut q = world.query::<(Entity, &RunningProduct)>();
    let done: Vec<_> = q
        .iter(world)
        .filter_map(|(e, run)| run.pending.poll().map(|r| (e, r)))
        .collect();
    for (e, result) in done {
        let Some(run) = world.entity_mut(e).take::<RunningProduct>() else {
            continue;
        };
        world.despawn(e);
        match result.unwrap_or_else(|| Err(tr("io-kernel-stopped"))) {
            Ok(prebuilt) => {
                write_package(world, &run.base, &run.folder, Some(run.studio), &prebuilt)
            }
            Err(why) => notify(
                world,
                Notification::warning(tr_with("io-export-failed", &[("error", &why)])),
            ),
        }
    }
}

/// Writes the open document's package into `folder` as `<base>.cadrs` (or, with `product`, that
/// Part Studio's product package as `<base>.cadrs-product`), and says so.
fn write_package(
    world: &mut World,
    base: &str,
    folder: &str,
    product: Option<cadrs_core::ElementId>,
    prebuilt: &[cadrs_core::product_package::Prebuilt],
) {
    let ext = match product {
        Some(_) => cadrs_core::product_package::EXTENSION,
        None => "cadrs",
    };
    let path = cadrs_core::export::unique_path_ext(
        Path::new(folder),
        &cadrs_core::export::sanitize(base),
        ext,
    );
    let Some(doc) = world.get_resource::<ActiveDocument>() else {
        return;
    };
    let meta = doc.meta.clone().unwrap_or_else(|| {
        cadrs_core::DocumentMeta::new(
            &world.resource::<UserProfile>().id,
            world.resource::<AppClock>().now(),
        )
    });
    let store = &world.resource::<DocumentStore>().0;
    let result = match product {
        Some(studio) => cadrs_core::product_package::pack(&doc.doc, &meta, store, studio, prebuilt)
            .and_then(|bytes| cadrs_core::native::write_new(&path, &bytes)),
        None => cadrs_core::native::export(&path, &doc.doc, &meta, store),
    };
    // Parts the CPQ can't price, by combination, so the gap shows when publishing.
    let unpriced = product
        .and_then(|s| doc.doc.element(s))
        .map(|el| cadrs_core::product_package::unpriced(el, prebuilt))
        .unwrap_or_default();
    match result {
        Ok(()) => {
            notify(
                world,
                Notification::info(tr_with(
                    "io-exported-path",
                    &[("path", &path.display().to_string())],
                )),
            );
            if product.is_some()
                && prebuilt
                    .first()
                    .is_some_and(|p| p.combination.floor.is_none())
            {
                notify(
                    world,
                    Notification::warning(tr_with(
                        "io-product-no-floor",
                        &[("plane", cadrs_core::product_package::FLOOR_PLANE)],
                    )),
                );
            }
            if !unpriced.is_empty() {
                notify(
                    world,
                    Notification::warning(tr_with(
                        "io-product-unpriced",
                        &[("parts", &unpriced.join("; "))],
                    )),
                );
            }
        }
        Err(e) => notify(
            world,
            Notification::warning(tr_with("io-export-failed", &[("error", &e.to_string())])),
        ),
    }
}
fn activate(ev: On<Activate>, names: Query<&Name>, mut commands: Commands) {
    let Ok(name) = names.get(ev.entity) else {
        return;
    };
    match name.as_str() {
        "native-export-ok" => commands.queue(export),
        "native-export-cancel" => commands.queue(close),
        "native-export-browse" => commands.queue(|world: &mut World| {
            let dir = PathBuf::from(field(world, "native-export-folder-field").trim());
            let dir = if cadrs_fs::is_dir(&dir) {
                dir
            } else {
                std::env::current_dir().unwrap_or_default()
            };
            let theme = world.resource::<Theme>().clone();
            cadrs_ui::file_picker::open_folder_picker(
                &mut world.commands(),
                &theme,
                "folder-picker",
                &tr("common-choose-folder"),
                "native-export-folder",
                dir,
            );
            world.flush();
        }),
        _ => {}
    }
}
fn submit(ev: On<TextSubmit>, names: Query<&Name>, mut commands: Commands) {
    if names
        .get(ev.entity)
        .is_ok_and(|n| n.as_str() == "native-export-name-field")
    {
        commands.queue(export);
    }
}
fn folder_picked(mut msgs: MessageReader<cadrs_ui::FilePicked>, mut commands: Commands) {
    for m in msgs.read().filter(|m| m.tag == "native-export-folder") {
        let text = m.path.display().to_string();
        commands.queue(move |world: &mut World| {
            let mut q = world.query_filtered::<(&Name, &mut EditableText), With<TextInputField>>();
            if let Some((_, mut t)) = q
                .iter_mut(world)
                .find(|(n, _)| n.as_str() == "native-export-folder-field")
            {
                t.queue_edit(TextEdit::SelectAll);
                t.queue_edit(TextEdit::Insert(text.into()));
            }
        });
    }
}
pub fn import(world: &mut World, path: &Path) {
    let store = world.resource::<DocumentStore>().0.clone();
    let now = world.resource::<AppClock>().now();
    let user = world.resource::<UserProfile>().id.clone();
    match cadrs_core::native::import(path, &store, &user, now) {
        Ok(file) => {
            let name = file.document.name.clone();
            let mut active = ActiveDocument::stored(file.document, file.meta);
            active.fresh = true;
            world.insert_resource(active);
            world
                .resource_mut::<NextState<AppState>>()
                .set(AppState::Document);
            notify(
                world,
                Notification::info(tr_with("io-imported-name", &[("name", &name)])),
            );
        }
        Err(e) => notify(
            world,
            Notification::warning(tr_with("io-import-failed", &[("error", &e.to_string())])),
        ),
    }
}
