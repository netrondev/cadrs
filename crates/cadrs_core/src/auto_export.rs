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
//!
//! **Export drawings to zip** ([`drawings_zip`]) puts the same sheets into one zip, named by
//! [`AutoExport::name`] from the properties of the document's [`main_assembly`] ([`zip_base`]).

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cadrs_drawing::export::{ExportOptions, Format};
use cadrs_drawing::rich::{RefProp, ReferenceProperties};
use cadrs_drawing::title_block::{TitleContext, expand_names, lookup, property_names};
use cadrs_drawing::{Drawing, View};
use serde::{Deserialize, Serialize};

use crate::document::{Document, Element};
use crate::views::ViewGeometry;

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
            tidy(&expand_names(pattern, &read, ""))
        }
        _ => String::new(),
    };
    let name = if name.is_empty() { drawing } else { &name };
    format!("{name} {version}")
}

/// `text` with runs of white space made one space, and the separators an empty value left at
/// either end taken off.
fn tidy(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.trim_matches(|c: char| c.is_whitespace() || "-_.,;+".contains(c))
        .to_string()
}

/// The names `pattern` reads in braces, each once, in order.
pub fn pattern_names(pattern: &str) -> Vec<String> {
    let names = std::cell::RefCell::new(Vec::<String>::new());
    expand_names(
        pattern,
        &|n| {
            let n = n.trim();
            let mut names = names.borrow_mut();
            if !n.is_empty() && !names.iter().any(|o| o.eq_ignore_ascii_case(n)) {
                names.push(n.to_string());
            }
            Some(None)
        },
        "",
    );
    names.into_inner()
}

/// The document's **main assembly**: the Assembly tab no other tab of the document inserts (a
/// top-level assembly, not a subassembly); with several, the first in tab order.
pub fn main_assembly(doc: &Document) -> Option<&Element> {
    let assemblies = || doc.elements.iter().filter(|e| e.assembly_model().is_some());
    let inserted = |id| {
        assemblies().any(|a| {
            a.id != id
                && a.assembly
                    .instances
                    .iter()
                    .any(|i| i.source.element() == id)
        })
    };
    let first = assemblies().next();
    assemblies().find(|a| !inserted(a.id)).or(first)
}

/// Why the zip can't be named: the main assembly (`None`: the document has none) lacks the
/// properties `missing` the file name reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingProperties {
    pub assembly: Option<String>,
    pub missing: Vec<String>,
}

/// The zip's name, without extension: `pattern` with the properties of the document's
/// [`main_assembly`] (and the document's name) put in, then `version` when there is one; an empty
/// pattern names it after the document. Refused, naming them, when a property the pattern reads
/// has no value.
pub fn zip_base(
    doc: &Document,
    pattern: &str,
    version: Option<&str>,
) -> Result<String, MissingProperties> {
    let assembly = main_assembly(doc);
    let props = crate::drawing_export::reference_props(
        doc,
        assembly.map(|a| cadrs_drawing::ObjectRef {
            element: a.id.0,
            part: None,
        }),
    );
    let read = |n: &str| -> Option<String> {
        let n = n.trim();
        if n.eq_ignore_ascii_case(DOCUMENT_NAME) {
            return Some(doc.name.clone());
        }
        assembly?;
        let value = match RefProp::ALL
            .into_iter()
            .find(|p| p.label().eq_ignore_ascii_case(n))
        {
            Some(p) => props.reference_property(p),
            None => props
                .more
                .iter()
                .find(|(label, _)| label.trim().eq_ignore_ascii_case(n))
                .map(|(_, v)| v.clone()),
        };
        value.filter(|v| !v.trim().is_empty())
    };
    let missing: Vec<String> = pattern_names(pattern)
        .into_iter()
        .filter(|n| read(n).is_none())
        .collect();
    if !missing.is_empty() {
        return Err(MissingProperties {
            assembly: assembly.map(|a| a.name.clone()),
            missing,
        });
    }
    let name = tidy(&expand_names(pattern, &|n| Some(read(n)), ""));
    let name = if name.is_empty() {
        doc.name.trim()
    } else {
        &name
    };
    Ok(match version.map(str::trim).filter(|v| !v.is_empty()) {
        Some(v) => format!("{name} {v}"),
        None => name.to_string(),
    })
}

/// A sheet `settings` exports: sheet `sheet` of the drawing at `element` in the document's tabs,
/// as `format`, named `base` (file-safe, unique per format).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetExport {
    pub element: usize,
    pub sheet: usize,
    pub format: Format,
    pub base: String,
}

/// Every drawing's sheets `settings` names, PDF then DXF per drawing, in tab order; two named
/// alike get a number, so both are kept.
pub fn sheet_exports(doc: &Document, settings: &AutoExport, version: &str) -> Vec<SheetExport> {
    let wanted = [
        (Format::Pdf, settings.pdf_sheet.trim()),
        (Format::Dxf, settings.dxf_sheet.trim()),
    ];
    let mut out: Vec<SheetExport> = Vec::new();
    for (element, el) in doc.elements.iter().enumerate() {
        let Some(d) = el.drawing_data() else {
            continue;
        };
        for (format, sheet) in wanted {
            if sheet.is_empty() {
                continue;
            }
            let Some(i) = d.sheets.iter().position(|s| s.name.trim() == sheet) else {
                continue;
            };
            let named = file_base(doc, &el.name, d, i, &settings.name, version);
            let named = cadrs_drawing::export::file_safe(&named);
            let mut base = named.clone();
            let mut n = 1;
            while out
                .iter()
                .any(|e| e.format == format && e.base.eq_ignore_ascii_case(&base))
            {
                n += 1;
                base = format!("{named} ({n})");
            }
            out.push(SheetExport {
                element,
                sheet: i,
                format,
                base,
            });
        }
    }
    out
}

/// The zip of every drawing's sheets `settings` names ([`sheet_exports`]), each view's geometry
/// from `cached` when it has it: the zip's bytes and the names of the files in it. `None` when
/// no drawing has such a sheet.
pub fn drawings_zip(
    doc: &Document,
    version: &str,
    settings: &AutoExport,
    date: Option<(i32, u32, u32)>,
    cached: &dyn Fn(&View) -> Option<Arc<ViewGeometry>>,
) -> Result<Option<(Vec<u8>, Vec<String>)>, String> {
    let exports = sheet_exports(doc, settings, version);
    if exports.is_empty() {
        return Ok(None);
    }
    let opts = ExportOptions::default();
    let mut zip = zip::ZipWriter::new(io::Cursor::new(Vec::new()));
    let mut names = Vec::new();
    for e in exports {
        let el = &doc.elements[e.element];
        let Some(d) = el.drawing_data() else {
            continue;
        };
        let pages = crate::drawing_export::pages(doc, &el.name, d, &[e.sheet], date, cached);
        let bytes = match e.format {
            Format::Dxf => pages
                .first()
                .map(|p| cadrs_drawing::dxf::write_dxf_version(p, opts.dxf_version).into_bytes())
                .unwrap_or_default(),
            _ => cadrs_drawing::pdf::write_pdf(
                &pages,
                &cadrs_drawing::pdf::PdfOptions { color: opts.color },
            ),
        };
        let name = format!("{}.{}", e.base, e.format.extension());
        zip.start_file(
            name.as_str(),
            zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated),
        )
        .map_err(|e| e.to_string())?;
        zip.write_all(&bytes).map_err(|e| e.to_string())?;
        names.push(name);
    }
    let bytes = zip.finish().map_err(|e| e.to_string())?.into_inner();
    Ok(Some((bytes, names)))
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

    /// A document with assembly `Sub` inserted in assembly `Top` (Sub's tab first), Top with
    /// Part number `ASM-1` and an empty custom `Customer`, and one drawing.
    fn assembly_doc() -> (Document, crate::ElementId, crate::ElementId) {
        use crate::assembly::{Instance, InstanceSource};
        use crate::properties::{
            PropertyDef, PropertyDefId, PropertyKey, PropertyKind, PropertyOwner, PropertyValue,
            set,
        };
        let mut doc = Document::new("Gate");
        let sub = Element::assembly("Sub");
        let mut top = Element::assembly("Top");
        top.assembly.instances.push(Instance::new(
            crate::assembly::InstanceId::new(),
            InstanceSource::Assembly { element: sub.id },
            Default::default(),
        ));
        let (sub_id, top_id) = (sub.id, top.id);
        doc.elements.push(sub);
        doc.elements.push(top);
        let t = &cadrs_drawing::template::builtin_templates()[0];
        doc.elements.push(Element::drawing(
            "Drawing 1",
            Drawing::from_template(t, None),
        ));
        doc.properties.definitions.push(PropertyDef {
            id: PropertyDefId(1),
            name: "Customer".into(),
            kind: PropertyKind::Text,
        });
        let owner = PropertyOwner::Assembly { element: top_id };
        set(
            &mut doc,
            owner,
            PropertyKey::PartNumber,
            &PropertyValue::Text("ASM-1".into()),
        )
        .unwrap();
        (doc, sub_id, top_id)
    }

    /// The main assembly is the one no other assembly inserts, whatever the tab order; with no
    /// subassembly, the first.
    #[test]
    fn the_main_assembly_is_the_top_level_one() {
        let (mut doc, sub, top) = assembly_doc();
        assert_eq!(main_assembly(&doc).map(|a| a.id), Some(top));
        doc.elements.retain(|e| e.id != top);
        assert_eq!(main_assembly(&doc).map(|a| a.id), Some(sub));
        doc.elements.push(Element::assembly("Other"));
        assert_eq!(main_assembly(&doc).map(|a| a.id), Some(sub));
        assert!(main_assembly(&Document::new("Empty")).is_none());
    }

    /// The zip is named from the main assembly's properties and the version; a property with no
    /// value refuses it, naming each missing one once.
    #[test]
    fn the_zip_is_named_from_the_main_assembly() {
        use crate::properties::{PropertyDefId, PropertyKey, PropertyOwner, PropertyValue, set};
        let (mut doc, _, top) = assembly_doc();
        assert_eq!(zip_base(&doc, "", Some("V2")), Ok("Gate V2".into()));
        assert_eq!(
            zip_base(&doc, "{Part number}_{Name} - {document name}", Some("V2")),
            Ok("ASM-1_Top - Gate V2".into())
        );
        assert_eq!(zip_base(&doc, "{Part number}", None), Ok("ASM-1".into()));
        assert_eq!(
            zip_base(
                &doc,
                "{Part number} {Customer} {Revision} {customer}",
                Some("V2")
            ),
            Err(MissingProperties {
                assembly: Some("Top".into()),
                missing: vec!["Customer".into(), "Revision".into()],
            })
        );
        // A drawing's own name means nothing for the zip.
        assert_eq!(
            zip_base(&doc, "{Drawing name}", None).unwrap_err().missing,
            vec![DRAWING_NAME.to_string()]
        );
        set(
            &mut doc,
            PropertyOwner::Assembly { element: top },
            PropertyKey::Custom(PropertyDefId(1)),
            &PropertyValue::Text("ACME".into()),
        )
        .unwrap();
        assert_eq!(
            zip_base(&doc, "{Customer}-{Part number}", Some("V3")),
            Ok("ACME-ASM-1 V3".into())
        );
        // No assembly: only the document's name can be read.
        let plain = Document::new("Plate");
        assert_eq!(
            zip_base(&plain, "{Document name}", Some("V1")),
            Ok("Plate V1".into())
        );
        assert_eq!(
            zip_base(&plain, "{Part number}", Some("V1")),
            Err(MissingProperties {
                assembly: None,
                missing: vec!["Part number".into()],
            })
        );
        assert_eq!(
            pattern_names("{A}-{ b }{a}{}"),
            vec!["A".to_string(), "b".to_string()]
        );
    }

    /// The zip holds each drawing's named sheets, one file per sheet and format, named like the
    /// automatic exports; no named sheet, no zip.
    #[test]
    fn the_zip_holds_the_named_sheets() {
        let (mut doc, _, _) = assembly_doc();
        let t = &cadrs_drawing::template::builtin_templates()[0];
        let d = Drawing::from_template(t, None);
        let sheet = d.sheets[0].name.clone();
        doc.elements.push(Element::drawing("Drawing 2", d));
        let settings = AutoExport {
            drawings: false,
            folder: String::new(),
            pdf_sheet: sheet.clone(),
            dxf_sheet: format!(" {sheet} "),
            name: String::new(),
        };
        let (bytes, names) = drawings_zip(&doc, "V5", &settings, None, &|_| None)
            .unwrap()
            .unwrap();
        let expected = [
            "Drawing 1 V5.pdf",
            "Drawing 1 V5.dxf",
            "Drawing 2 V5.pdf",
            "Drawing 2 V5.dxf",
        ];
        assert_eq!(names, expected);
        let mut zip = zip::ZipArchive::new(io::Cursor::new(bytes)).unwrap();
        assert_eq!(zip.len(), expected.len());
        for n in expected {
            let mut f = zip.by_name(n).unwrap();
            let mut data = Vec::new();
            io::Read::read_to_end(&mut f, &mut data).unwrap();
            if n.ends_with(".pdf") {
                assert!(data.starts_with(b"%PDF"), "{n}");
            } else {
                assert!(String::from_utf8_lossy(&data).contains("EOF"), "{n}");
            }
        }
        // Files named alike in one format are both kept.
        let alike = AutoExport {
            name: "{Document name}".into(),
            dxf_sheet: String::new(),
            ..settings.clone()
        };
        let (_, names) = drawings_zip(&doc, "V5", &alike, None, &|_| None)
            .unwrap()
            .unwrap();
        assert_eq!(names, ["Gate V5.pdf", "Gate V5 (2).pdf"]);
        let none = AutoExport {
            pdf_sheet: "No such sheet".into(),
            dxf_sheet: String::new(),
            ..settings
        };
        assert_eq!(
            drawings_zip(&doc, "V5", &none, None, &|_| None).unwrap(),
            None
        );
    }
}
