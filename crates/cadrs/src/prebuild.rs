//! `cadrs --prebuild <file.cadrs or document> --out <dir> [--tab <name>] [--spec <file.json>]
//! [--max <n>] [--data-dir <dir>]`: builds every combination of a configurable product's inputs
//! to a `.glb` model and a BOM, with no window ([`cadrs_core::prebuild`]). Exits 1 when a
//! combination failed or rebuilt with errors, 2 when the arguments or the document are wrong.

use std::path::PathBuf;

use cadrs_core::Store;
use cadrs_core::prebuild::Spec;

pub struct Prebuild {
    /// A `.cadrs` file, or a stored document's name or id.
    document: String,
    out: PathBuf,
    tab: Option<String>,
    spec: Option<PathBuf>,
    max: usize,
    data_dir: Option<PathBuf>,
}

/// `Some` when the arguments ask for a pre-build.
pub fn parse(args: &[String]) -> Option<Result<Prebuild, String>> {
    let i = args.iter().position(|a| a == "--prebuild")?;
    let value = |flag: &str| {
        args.iter()
            .position(|a| a == flag)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    Some((|| {
        let document = args
            .get(i + 1)
            .filter(|a| !a.starts_with("--"))
            .cloned()
            .ok_or("--prebuild needs a .cadrs file or a document's name")?;
        let out = value("--out").ok_or("--prebuild needs --out <folder>")?;
        let max = match value("--max") {
            Some(n) => n.parse().map_err(|_| format!("bad --max {n:?}"))?,
            None => 500,
        };
        Ok(Prebuild {
            document,
            out: out.into(),
            tab: value("--tab"),
            spec: value("--spec").map(PathBuf::from),
            max,
            data_dir: value("--data-dir")
                .map(PathBuf::from)
                .or_else(|| std::env::var_os("CADRS_DATA_DIR").map(PathBuf::from))
                .or_else(Store::default_root),
        })
    })())
}

pub fn run(p: &Prebuild) -> u8 {
    let path = PathBuf::from(&p.document);
    let doc = if path.is_file() {
        match Store::load_path(&path) {
            Ok(f) => f.document,
            Err(e) => {
                eprintln!("cannot read {}: {e}", path.display());
                return 2;
            }
        }
    } else {
        let Some(root) = &p.data_dir else {
            eprintln!("no document store: pass --data-dir");
            return 2;
        };
        match crate::check::load_stored(root, &p.document) {
            Ok((_, f)) => f.document,
            Err(e) => {
                eprintln!("{e}");
                return 2;
            }
        }
    };
    let element = match &p.tab {
        Some(name) => doc
            .elements
            .iter()
            .find(|e| e.name.eq_ignore_ascii_case(name))
            .map(|e| e.id),
        None => cadrs_core::prebuild::product_tab(&doc),
    };
    let Some(element) = element else {
        eprintln!(
            "{}; tabs: {}",
            match &p.tab {
                Some(t) => format!("no tab \"{t}\""),
                None => "no tab has configuration inputs: pass --tab <name>".into(),
            },
            doc.elements
                .iter()
                .map(|e| e.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        );
        return 2;
    };
    let spec: Spec = match &p.spec {
        None => Spec::default(),
        Some(f) => match std::fs::read(f)
            .map_err(|e| e.to_string())
            .and_then(|b| Spec::from_json(&b))
        {
            Ok(s) => s,
            Err(e) => {
                eprintln!("cannot read {}: {e}", f.display());
                return 2;
            }
        },
    };
    let name = doc
        .element(element)
        .map(|e| e.name.clone())
        .unwrap_or_default();
    println!("Pre-building \"{name}\" into {}", p.out.display());
    let config = doc
        .element(element)
        .map(|e| e.configuration.clone())
        .unwrap_or_default();
    let result = cadrs_core::prebuild::write_all(
        &doc,
        element,
        &spec,
        p.max,
        // A combination the configuration's rules refuse is not built.
        &|v| config.rule_problem(v).is_none(),
        &p.out,
        &mut |n, total, o| {
            println!(
                "  [{n}/{total}] {} {}: {}",
                o.key,
                if o.ok { "ok" } else { "FAILED" },
                o.message
            )
        },
    );
    match result {
        Ok(outcomes) => {
            let failed = outcomes.iter().filter(|o| !o.ok).count();
            println!(
                "{} combination(s), {failed} with errors; manifest: {}",
                outcomes.len(),
                p.out.join("manifest.json").display()
            );
            u8::from(failed > 0)
        }
        Err(e) => {
            eprintln!("{e}");
            2
        }
    }
}
