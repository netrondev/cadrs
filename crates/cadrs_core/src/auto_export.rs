//! **Automatic exports**: what is exported, and where, each time a document gets a new version.
//! It is the person's, not a document's, kept beside the preferences in
//! `<store root>/auto_export.ron` (the preferences are a plain value to copy, and these are
//! texts), and set in Preferences › Exports.
//!
//! With [`AutoExport::drawings`] on, each drawing's sheet named [`AutoExport::pdf_sheet`] is
//! written as PDF and its sheet named [`AutoExport::dxf_sheet`] as DXF, into
//! [`AutoExport::folder`]; an empty name exports no sheet in that format.
//!
//! A file is named [`AutoExport::name`] with its properties put in ([`file_base`]), else after
//! the drawing, and then the version: `<name> <version>.<ext>`.

use std::io;
use std::path::{Path, PathBuf};

use cadrs_drawing::Drawing;
use cadrs_drawing::title_block::{TitleContext, expand_names, lookup, property_names};
use serde::{Deserialize, Serialize};

use crate::document::Document;

/// The names a file name reads besides a title block's: the drawing's tab and the document.
pub const DRAWING_NAME: &str = "Drawing name";
pub const DOCUMENT_NAME: &str = "Document name";

/// The file the settings live in, in the document store's root.
pub const AUTO_EXPORT_FILE: &str = "auto_export.ron";

/// The automatic exports' settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoExport {
    /// Drawings are exported when their document gets a new version.
    #[serde(default)]
    pub drawings: bool,
    /// The folder the files go to.
    #[serde(default)]
    pub folder: String,
    /// The name of the sheet exported as PDF.
    #[serde(default)]
    pub pdf_sheet: String,
    /// The name of the sheet exported as DXF.
    #[serde(default)]
    pub dxf_sheet: String,
    /// The files' name, properties in braces (`{Part number} {Description}`); empty: the
    /// drawing's name. The version follows it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
}

/// Every property a file name can read, for Preferences › Exports: the drawing's and the
/// document's names, what a title block reads, and the custom properties of `doc` and of its
/// drawings.
pub fn file_name_properties(doc: Option<&Document>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |n: &str| {
        let n = n.trim();
        if !n.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(n)) {
            out.push(n.to_string());
        }
    };
    add(DRAWING_NAME);
    add(DOCUMENT_NAME);
    for n in property_names() {
        add(n);
    }
    if let Some(doc) = doc {
        for d in &doc.properties.definitions {
            add(&d.name);
        }
        for d in doc.elements.iter().filter_map(|e| e.drawing_data()) {
            for c in &d.title.custom {
                add(&c.name);
            }
        }
    }
    out
}

/// The name, without extension, of sheet `sheet` of drawing `d` (tab `drawing` of `doc`)
/// exported for `version`: `pattern` with its properties put in, then the version. A property
/// with no value reads as nothing, and the separators it leaves at either end go; a pattern that
/// comes out empty names the file after the drawing.
pub fn file_base(
    doc: &Document,
    drawing: &str,
    d: &Drawing,
    sheet: usize,
    pattern: &str,
    version: &str,
) -> String {
    let name = match d.sheets.get(sheet) {
        Some(s) if !pattern.trim().is_empty() => {
            let reference = crate::drawing_export::reference_props(doc, s.reference);
            let ctx = TitleContext {
                reference: &reference,
                props: &d.title,
                sheet_name: &s.name,
                size: s.format.size,
                scale: s.scale,
                projection: d.projection,
                sheet_index: sheet,
                sheet_count: d.sheets.len(),
            };
            let block = lookup(&ctx);
            let read = |n: &str| {
                block(n).or_else(|| {
                    let n = n.trim();
                    if n.eq_ignore_ascii_case(DRAWING_NAME) {
                        Some(Some(drawing.to_string()))
                    } else if n.eq_ignore_ascii_case(DOCUMENT_NAME) {
                        Some(Some(doc.name.clone()))
                    } else {
                        None
                    }
                })
            };
            let text = expand_names(pattern, &read, "");
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            text.trim_matches(|c: char| c.is_whitespace() || "-_.,;+".contains(c))
                .to_string()
        }
        _ => String::new(),
    };
    let name = if name.is_empty() { drawing } else { &name };
    format!("{name} {version}")
}

impl AutoExport {
    /// The file in a store root.
    pub fn path(root: &Path) -> PathBuf {
        root.join(AUTO_EXPORT_FILE)
    }

    /// Reads the settings from a store root; the defaults when there is no file or it can't be
    /// read.
    pub fn load(root: &Path) -> Self {
        cadrs_fs::read_to_string(Self::path(root))
            .ok()
            .and_then(|s| ron::from_str::<Self>(&s).ok())
            .unwrap_or_default()
    }

    /// Writes the settings into a store root.
    pub fn save(&self, root: &Path) -> io::Result<()> {
        let text = ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map_err(io::Error::other)?;
        cadrs_fs::create_dir_all(root)?;
        let path = Self::path(root);
        let tmp = path.with_extension("tmp");
        cadrs_fs::write(&tmp, text)?;
        cadrs_fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_are_kept_in_the_store_root() {
        let dir = std::env::temp_dir().join(format!("cadrs-auto-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(AutoExport::load(&dir), AutoExport::default());
        assert!(!AutoExport::default().drawings);
        let s = AutoExport {
            drawings: true,
            folder: "/home/me/exports".into(),
            pdf_sheet: "Sheet 1".into(),
            dxf_sheet: "Flat pattern".into(),
            name: "{Part number} {Revision}".into(),
        };
        s.save(&dir).unwrap();
        assert_eq!(AutoExport::load(&dir), s);
        // A file with only some fields reads the rest as the defaults.
        std::fs::write(AutoExport::path(&dir), "(drawings: true)").unwrap();
        assert_eq!(
            AutoExport::load(&dir),
            AutoExport {
                drawings: true,
                ..AutoExport::default()
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A name reads the drawing's properties, its tab's and the document's names; empty values
    /// and the separators they leave go, and the version always follows.
    #[test]
    fn a_file_is_named_from_properties() {
        use cadrs_drawing::title_block::CustomProperty;
        let t = &cadrs_drawing::template::builtin_templates()[0];
        let mut d = Drawing::from_template(t, None);
        d.title.custom.push(CustomProperty {
            name: "Customer".into(),
            value: "ACME".into(),
        });
        d.title.custom.push(CustomProperty {
            name: "Order".into(),
            value: String::new(),
        });
        let mut doc = Document::new("Bracket");
        doc.elements
            .push(crate::document::Element::drawing("Drawing 1", d.clone()));
        let base = |pattern: &str| file_base(&doc, "Drawing 1", &d, 0, pattern, "V3");
        assert_eq!(base(""), "Drawing 1 V3");
        assert_eq!(base("  "), "Drawing 1 V3");
        assert_eq!(
            base("{Document name}_{customer} - {Drawing name}"),
            "Bracket_ACME - Drawing 1 V3"
        );
        assert_eq!(base("{Customer}-{Order}"), "ACME V3");
        assert_eq!(base("{Order}"), "Drawing 1 V3");
        assert_eq!(base("{Sheet name}"), format!("{} V3", d.sheets[0].name));
        // A name no property has stays as typed.
        assert_eq!(base("{Nothing}"), "{Nothing} V3");
        let names = file_name_properties(Some(&doc));
        for n in [
            DRAWING_NAME,
            DOCUMENT_NAME,
            "Part number",
            "Customer",
            "Order",
        ] {
            assert!(names.iter().any(|x| x == n), "{n}");
        }
        assert!(!file_name_properties(None).iter().any(|x| x == "Customer"));
    }
}
