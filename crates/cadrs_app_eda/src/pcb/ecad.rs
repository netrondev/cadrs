//! Altium and Gerber import (the `ecad` feature): Import ECAD files also takes an Altium
//! `.PcbDoc`, and a Gerber job file or layer with the rest of its set beside it, and each
//! becomes a native board of the studio. The reading stays in `cadrs_ecad`; dropping the
//! feature removes this module and the extensions from the picker.

use std::path::{Path, PathBuf};

use bevy::prelude::*;
use cadrs_core::pcb::AddBoard;

use cadrs_app::ActiveDocument;

/// The file extensions Import ECAD files offers for Altium and Gerber.
pub fn extensions() -> Vec<&'static str> {
    std::iter::once(cadrs_ecad::ALTIUM_EXTENSION)
        .chain(cadrs_ecad::GERBER_EXTENSIONS)
        .collect()
}

fn extension(p: &Path) -> String {
    p.extension()
        .map(|x| x.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_altium(p: &Path) -> bool {
    extension(p) == cadrs_ecad::ALTIUM_EXTENSION
}

fn is_gerber(p: &Path) -> bool {
    cadrs_ecad::GERBER_EXTENSIONS.contains(&extension(p).as_str())
}

/// A Gerber set read from the folder of `entry`: every Gerber file there is offered, and the
/// reader takes the ones that belong with `entry`.
fn read_gerber(entry: &Path) -> Result<cadrs_ecad::Imported, String> {
    let dir = entry.parent().unwrap_or(Path::new("."));
    let mut files = Vec::new();
    for e in cadrs_fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
    {
        let path = e.path();
        if !cadrs_fs::is_file(&path) {
            continue;
        }
        let Ok(bytes) = cadrs_fs::read(&path) else {
            continue;
        };
        if cadrs_ecad::is_gerber(&bytes[..bytes.len().min(4096)])
            && let Some(name) = path.file_name()
        {
            files.push((name.to_string_lossy().into_owned(), bytes));
        }
    }
    let name = entry
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    cadrs_ecad::read_gerber(&name, files)
}

/// One board per Altium file among `paths`, and one per folder of Gerber files (its job file
/// the entry when one was picked). Returns the imported names (with their component counts),
/// the warnings and the errors.
pub fn import(world: &mut World, paths: &[PathBuf]) -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut entries: Vec<PathBuf> = paths.iter().filter(|p| is_altium(p)).cloned().collect();
    let mut sets: Vec<PathBuf> = vec![];
    for p in paths.iter().filter(|p| is_gerber(p)) {
        match sets.iter_mut().find(|q| q.parent() == p.parent()) {
            Some(q) if extension(p) == "gbrjob" => *q = p.clone(),
            Some(_) => {}
            None => sets.push(p.clone()),
        }
    }
    entries.extend(sets);
    let (mut names, mut warnings, mut errors) = (vec![], vec![], vec![]);
    if entries.is_empty() {
        return (names, warnings, errors);
    }
    let Some(mut doc) = world.get_resource_mut::<ActiveDocument>() else {
        return (names, warnings, errors);
    };
    let Some(element) = doc
        .active_element()
        .filter(|e| e.pcb().is_some())
        .map(|e| e.id)
    else {
        errors.push(cadrs_ui::i18n::tr("pcb-import-open-studio"));
        return (names, warnings, errors);
    };
    for path in entries {
        let read = if is_altium(&path) {
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            cadrs_fs::read(&path)
                .map_err(|e| e.to_string())
                .and_then(|bytes| cadrs_ecad::read_altium(&stem, &bytes))
        } else {
            read_gerber(&path)
        };
        let mut imported = match read {
            Ok(i) => i,
            Err(e) => {
                errors.push(format!("{}: {e}", path.display()));
                continue;
            }
        };
        store_models(&mut imported);
        let n = imported
            .design
            .board
            .footprints
            .iter()
            .filter(|f| !f.footprint.attrs.board_only)
            .count();
        let cmd = AddBoard {
            element,
            name: Some(imported.name.clone()),
            design: Box::new(imported.design),
            imported_from: Some(path.to_string_lossy().into_owned()),
        };
        match doc.execute(&cmd) {
            Ok(()) => {
                let name = doc
                    .active_element()
                    .and_then(|e| e.pcb())
                    .and_then(|s| s.active_board())
                    .map(|b| b.name().to_string())
                    .unwrap_or_default();
                names.push(cadrs_ui::i18n::tr_with(
                    "pcb-import-board-components",
                    &[("name", &name), ("count", &n.to_string())],
                ));
                warnings.extend(imported.warnings);
            }
            Err(e) => errors.push(e.to_string()),
        }
    }
    (names, warnings, errors)
}

/// Puts the models the board holds into the document (blobs) and points the footprints that
/// use them at them.
fn store_models(imported: &mut cadrs_ecad::Imported) {
    for m in std::mem::take(&mut imported.models) {
        // The viewer reads a model by its name's extension.
        let name = if Path::new(&m.name).extension().is_some() {
            m.name
        } else {
            format!("{}.step", m.name)
        };
        let hash = cadrs_core::blobs::insert(m.step);
        for f in &mut imported.design.board.footprints {
            for model in f.footprint.models.iter_mut().filter(|x| x.source == m.id) {
                model.blob = Some(hash.clone());
                model.source = name.clone();
            }
        }
    }
}
