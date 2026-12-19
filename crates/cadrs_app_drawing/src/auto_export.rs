//! Automatic exports (Preferences › Exports, [`cadrs_core::auto_export`]): when the open
//! document gets a new version, every drawing's sheet named for PDF is written as PDF and its
//! sheet named for DXF as DXF, into the export folder, as `<name> <version>.<ext>` (the name
//! from properties, [`cadrs_core::auto_export::file_base`], else the drawing's). The files
//! are written off the main thread, from the document as it was when the version was made, and
//! a toast says where they went.
//!
//! **Export drawings to zip** ([`export_drawings_zip`], the cadrs menu) writes the same sheets of
//! the document's latest version into one zip in the export folder, named from the main
//! assembly's properties ([`cadrs_core::auto_export::zip_base`]); it refuses, naming them, when
//! the main assembly lacks a property the file name reads.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use bevy::prelude::*;
use cadrs_app::auto_export::AutoExports;
use cadrs_app::history_panel::DocLog;
use cadrs_app::{ActiveDocument, AppClock, AppState};
use cadrs_core::Document;
use cadrs_core::auto_export::{AutoExport, drawings_zip, sheet_exports, zip_base};
use cadrs_core::history_log::document_hash;
use cadrs_core::ids::DocumentId;
use cadrs_core::views::ViewGeometry;
use cadrs_drawing::ViewId;
use cadrs_drawing::export::ExportOptions;
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::{Notification, Theme, show_notification};

pub struct AutoExportPlugin;

impl Plugin for AutoExportPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Seen>()
            .init_resource::<Finished>()
            .add_systems(
                Update,
                (export_new_versions, report_exports).run_if(in_state(AppState::Document)),
            );
    }
}

/// The open document and how many versions it had last frame.
#[derive(Resource, Default)]
struct Seen(Option<(DocumentId, usize)>);

/// What the exports running off the main thread wrote, or why they failed.
#[derive(Resource)]
struct Finished {
    tx: Sender<Outcome>,
    rx: Mutex<Receiver<Outcome>>,
}

impl Default for Finished {
    fn default() -> Self {
        let (tx, rx) = channel();
        Self {
            tx,
            rx: Mutex::new(rx),
        }
    }
}

/// The files written and the errors of one version's exports.
#[derive(Debug, Default)]
pub(crate) struct Outcome {
    pub folder: String,
    pub files: Vec<PathBuf>,
    pub errors: Vec<String>,
    /// Export drawings to zip's: the zip written and how many files it holds.
    pub zip: Option<(PathBuf, usize)>,
}

fn export_new_versions(world: &mut World) {
    let now = world
        .get_resource::<DocLog>()
        .and_then(|l| l.log.as_ref())
        .map(|l| {
            let name = l.versions().last().map(|v| v.name().to_string());
            (l.document, l.versions().len(), name)
        });
    let before = world.resource::<Seen>().0;
    world.resource_mut::<Seen>().0 = now.as_ref().map(|(d, n, _)| (*d, *n));
    let (Some((doc_id, count, Some(version))), Some((seen_id, seen_count))) = (now, before) else {
        return;
    };
    // (Another document opened is not a new version.)
    if doc_id != seen_id || count <= seen_count {
        return;
    }
    let settings = world
        .get_resource::<AutoExports>()
        .map(|e| e.0.clone())
        .unwrap_or_default();
    if !settings.drawings || settings.folder.trim().is_empty() {
        return;
    }
    let Some(doc) = world
        .get_resource::<ActiveDocument>()
        .map(|d| d.doc.clone())
    else {
        return;
    };
    let cached: HashMap<ViewId, Arc<ViewGeometry>> = {
        let cache = world.resource::<super::views::ViewCache>();
        doc.elements
            .iter()
            .filter_map(|el| el.drawing_data())
            .flat_map(|d| d.sheets.iter().flat_map(|s| s.views.iter()))
            .filter_map(|v| cache.geometry(v).map(|g| (v.id, g)))
            .collect()
    };
    let date = super::notes::today(world.get_resource::<AppClock>());
    let tx = world.resource::<Finished>().tx.clone();
    let spawned = cadrs_core::background::spawn("auto-export", move || {
        let _ = tx.send(export(&doc, &version, &settings, date, &cached));
    });
    if let Err(e) = spawned {
        warn!("cannot start the automatic exports: {e}");
    }
}

/// Writes the sheets `settings` names of every drawing of `doc` into its folder.
pub(crate) fn export(
    doc: &Document,
    version: &str,
    settings: &AutoExport,
    date: Option<(i32, u32, u32)>,
    cached: &HashMap<ViewId, Arc<ViewGeometry>>,
) -> Outcome {
    let folder = settings.folder.trim();
    let mut out = Outcome {
        folder: folder.to_string(),
        ..Outcome::default()
    };
    for e in sheet_exports(doc, settings, version) {
        let el = &doc.elements[e.element];
        let Some(d) = el.drawing_data() else {
            continue;
        };
        let pages = cadrs_core::drawing_export::pages(doc, &el.name, d, &[e.sheet], date, &|v| {
            cached.get(&v.id).cloned()
        });
        let opts = ExportOptions {
            format: e.format,
            ..ExportOptions::default()
        };
        match cadrs_drawing::export::write_files(&pages, &opts, Path::new(folder), &e.base) {
            Ok(files) => out.files.extend(files),
            Err(e) => out.errors.push(e),
        }
    }
    out
}

/// The document as at its latest version, and that version's name; the open document with no
/// name when it has no version.
fn latest_version(world: &World) -> Option<(Document, Option<String>)> {
    let open = world.get_resource::<ActiveDocument>()?.doc.clone();
    let at = world
        .get_resource::<DocLog>()
        .and_then(|l| l.log.as_ref())
        .and_then(|l| {
            let v = l.versions().last()?;
            Some((l.document_at_version(v.id())?, v.name().to_string()))
        });
    Some(match at {
        Some((doc, name)) => (doc, Some(name)),
        None => (open, None),
    })
}

fn warn_toast(world: &mut World, text: String) {
    let theme = world.resource::<Theme>().clone();
    let mut commands = world.commands();
    show_notification(
        &mut commands,
        &theme,
        Notification::warning(text).name("drawings-zip-toast"),
    );
    world.flush();
}

/// **Export drawings to zip**: the sheets Preferences › Exports names, of every drawing of the
/// document's latest version, into `<file name> <version>.zip` in the export folder, the name
/// from the main assembly's properties; off the main thread.
pub fn export_drawings_zip(world: &mut World) {
    let settings = world
        .get_resource::<AutoExports>()
        .map(|e| e.0.clone())
        .unwrap_or_default();
    if settings.folder.trim().is_empty() {
        warn_toast(world, tr("drawings-zip-no-folder"));
        return;
    }
    let Some((doc, version)) = latest_version(world) else {
        return;
    };
    let base = match zip_base(&doc, &settings.name, version.as_deref()) {
        Ok(b) => b,
        Err(m) => {
            let properties = m.missing.join(", ");
            let text = match &m.assembly {
                Some(a) => tr_with(
                    "drawings-zip-missing",
                    &[("properties", &properties), ("assembly", a)],
                ),
                None => tr_with("drawings-zip-no-assembly", &[("properties", &properties)]),
            };
            warn_toast(world, text);
            return;
        }
    };
    // The open document's view geometry fits only when it is the version's.
    let open = world
        .get_resource::<ActiveDocument>()
        .map(|d| d.doc.clone());
    let cached: HashMap<ViewId, Arc<ViewGeometry>> = match open {
        Some(o) if document_hash(&o) == document_hash(&doc) => {
            let cache = world.resource::<super::views::ViewCache>();
            doc.elements
                .iter()
                .filter_map(|el| el.drawing_data())
                .flat_map(|d| d.sheets.iter().flat_map(|s| s.views.iter()))
                .filter_map(|v| cache.geometry(v).map(|g| (v.id, g)))
                .collect()
        }
        _ => HashMap::new(),
    };
    let date = super::notes::today(world.get_resource::<AppClock>());
    let tx = world.resource::<Finished>().tx.clone();
    let spawned = cadrs_core::background::spawn("drawings-zip", move || {
        let version = version.unwrap_or_default();
        let _ = tx.send(write_zip(&doc, &version, &base, &settings, date, &cached));
    });
    if let Err(e) = spawned {
        warn!("cannot start Export drawings to zip: {e}");
    }
}

/// Writes the zip of `doc`'s drawings as `<base>.zip` into the folder of `settings`.
pub(crate) fn write_zip(
    doc: &Document,
    version: &str,
    base: &str,
    settings: &AutoExport,
    date: Option<(i32, u32, u32)>,
    cached: &HashMap<ViewId, Arc<ViewGeometry>>,
) -> Outcome {
    let folder = settings.folder.trim();
    let mut out = Outcome {
        folder: folder.to_string(),
        ..Outcome::default()
    };
    let zipped = drawings_zip(doc, version, settings, date, &|v| {
        cached.get(&v.id).cloned()
    });
    let written = zipped.and_then(|z| {
        let Some((bytes, names)) = z else {
            return Ok(None);
        };
        let dir = Path::new(folder);
        cadrs_fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(format!("{}.zip", cadrs_drawing::export::file_safe(base)));
        let tmp = path.with_extension("zip.tmp");
        cadrs_fs::write(&tmp, &bytes)
            .and_then(|()| cadrs_fs::rename(&tmp, &path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Some((path, names.len())))
    });
    match written {
        Ok(Some((path, n))) => {
            out.files.push(path.clone());
            out.zip = Some((path, n));
        }
        // No drawing has a sheet the settings name.
        Ok(None) => out.zip = Some((PathBuf::new(), 0)),
        Err(e) => out.errors.push(e),
    }
    out
}

fn report_exports(world: &mut World) {
    let outcomes: Vec<Outcome> = {
        let f = world.resource::<Finished>();
        let rx = f.rx.lock().unwrap_or_else(|e| e.into_inner());
        rx.try_iter().collect()
    };
    for o in outcomes {
        for f in &o.files {
            info!("exported {}", f.display());
        }
        let note = if let Some((path, n)) = &o.zip {
            let sheets = || {
                let s = world.resource::<AutoExports>();
                [s.0.pdf_sheet.trim(), s.0.dxf_sheet.trim()]
                    .into_iter()
                    .filter(|n| !n.is_empty())
                    .map(|n| format!("“{n}”"))
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            if let Some(e) = o.errors.first() {
                Notification::warning(tr_with("drawings-zip-failed", &[("error", e)]))
            } else if *n == 0 {
                Notification::warning(tr_with("drawings-zip-no-sheets", &[("sheets", &sheets())]))
            } else {
                Notification::info(tr_with(
                    "drawings-zip-done",
                    &[
                        ("count", &n.to_string()),
                        ("file", &path.display().to_string()),
                    ],
                ))
                .seconds(8.0)
            }
        } else if let Some(e) = o.errors.first() {
            Notification::warning(tr_with("auto-export-failed", &[("error", e)]))
        } else if o.files.is_empty() {
            continue;
        } else {
            Notification::info(tr_with(
                "auto-export-done",
                &[("count", &o.files.len().to_string()), ("folder", &o.folder)],
            ))
            .seconds(8.0)
        };
        let theme = world.resource::<Theme>().clone();
        let mut commands = world.commands();
        show_notification(&mut commands, &theme, note.name("auto-export-toast"));
        world.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cadrs_core::Element;

    /// The named sheets go out as `<drawing> <version>.<ext>`; a name no sheet has, or none,
    /// exports nothing.
    #[test]
    fn the_named_sheets_are_written_for_the_version() {
        let dir = std::env::temp_dir().join(format!("cadrs-auto-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = &cadrs_drawing::template::builtin_templates()[0];
        let drawing = cadrs_drawing::Drawing::from_template(t, None);
        let sheet = drawing.sheets[0].name.clone();
        let mut doc = Document::new("Doc");
        doc.elements.push(Element::drawing("Drawing 1", drawing));
        let settings = AutoExport {
            drawings: true,
            folder: dir.display().to_string(),
            pdf_sheet: format!(" {sheet} "),
            dxf_sheet: "No such sheet".into(),
            name: String::new(),
        };
        let out = export(&doc, "V2", &settings, None, &HashMap::new());
        assert!(out.errors.is_empty(), "{:?}", out.errors);
        assert_eq!(out.files, vec![dir.join("Drawing 1 V2.pdf")]);
        assert!(dir.join("Drawing 1 V2.pdf").is_file());
        let both = AutoExport {
            dxf_sheet: sheet,
            ..settings
        };
        let out = export(&doc, "V3", &both, None, &HashMap::new());
        assert_eq!(out.files.len(), 2);
        assert!(dir.join("Drawing 1 V3.dxf").is_file());
        // Named from a property two drawings share: the second gets a number.
        let mut d = cadrs_drawing::Drawing::from_template(t, None);
        d.title
            .custom
            .push(cadrs_drawing::title_block::CustomProperty {
                name: "Customer".into(),
                value: "ACME: North".into(),
            });
        let mut doc = Document::new("Doc");
        doc.elements.push(Element::drawing("Drawing 1", d.clone()));
        doc.elements.push(Element::drawing("Drawing 2", d));
        let named = AutoExport {
            name: "{Customer}".into(),
            dxf_sheet: String::new(),
            ..both
        };
        let out = export(&doc, "V4", &named, None, &HashMap::new());
        assert!(out.errors.is_empty(), "{:?}", out.errors);
        assert_eq!(
            out.files,
            vec![
                dir.join("ACME_ North V4.pdf"),
                dir.join("ACME_ North V4 (2).pdf")
            ]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The zip goes into the export folder as `<base>.zip`, replacing one of that name; with no
    /// named sheet nothing is written.
    #[test]
    fn the_zip_is_written_into_the_export_folder() {
        let dir = std::env::temp_dir().join(format!("cadrs-drawings-zip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = &cadrs_drawing::template::builtin_templates()[0];
        let drawing = cadrs_drawing::Drawing::from_template(t, None);
        let sheet = drawing.sheets[0].name.clone();
        let mut doc = Document::new("Doc");
        doc.elements.push(Element::drawing("Drawing 1", drawing));
        let settings = AutoExport {
            drawings: false,
            folder: dir.display().to_string(),
            pdf_sheet: sheet.clone(),
            dxf_sheet: sheet,
            name: String::new(),
        };
        for _ in 0..2 {
            let out = write_zip(&doc, "V1", "Doc: V1", &settings, None, &HashMap::new());
            assert!(out.errors.is_empty(), "{:?}", out.errors);
            assert_eq!(out.zip, Some((dir.join("Doc_ V1.zip"), 2)));
        }
        let names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("Doc_ V1.zip")]);
        let none = AutoExport {
            pdf_sheet: "No such sheet".into(),
            dxf_sheet: String::new(),
            ..settings
        };
        let out = write_zip(&doc, "V1", "Other", &none, None, &HashMap::new());
        assert_eq!(out.zip, Some((PathBuf::new(), 0)));
        assert!(!dir.join("Other.zip").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A version made in the open document exports; opening a document doesn't.
    #[test]
    fn a_new_version_exports_and_opening_does_not() {
        let dir = std::env::temp_dir().join(format!("cadrs-auto-export-v-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t = &cadrs_drawing::template::builtin_templates()[0];
        let drawing = cadrs_drawing::Drawing::from_template(t, None);
        let sheet = drawing.sheets[0].name.clone();
        let mut doc = Document::new("Doc");
        doc.elements.push(Element::drawing("Drawing 1", drawing));
        let mut world = World::new();
        world.init_resource::<Seen>();
        world.init_resource::<Finished>();
        world.init_resource::<crate::views::ViewCache>();
        world.insert_resource(AutoExports(AutoExport {
            drawings: true,
            folder: dir.display().to_string(),
            pdf_sheet: sheet,
            dxf_sheet: String::new(),
            name: String::new(),
        }));
        let mut log = DocLog::default();
        let mut h = cadrs_core::history_log::HistoryLog::start(&doc, 0, "me");
        h.create_version("V1", "", 1, "me");
        log.log = Some(h);
        world.insert_resource(log);
        world.insert_resource(ActiveDocument::new(doc));
        export_new_versions(&mut world);
        assert!(
            world
                .resource::<Finished>()
                .rx
                .lock()
                .unwrap()
                .try_recv()
                .is_err()
        );
        let mut log = world.resource_mut::<DocLog>();
        log.log.as_mut().unwrap().create_version("", "", 2, "me");
        export_new_versions(&mut world);
        let out = world
            .resource::<Finished>()
            .rx
            .lock()
            .unwrap()
            .recv_timeout(std::time::Duration::from_secs(30))
            .unwrap();
        assert_eq!(out.files, vec![dir.join("Drawing 1 V2.pdf")]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
