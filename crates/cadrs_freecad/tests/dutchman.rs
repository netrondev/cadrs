//! The Dutchman fixture recipes' FreeCAD sets (`tests/dutchman/<FreeCAD version>/`, CC0, from
//! <https://github.com/dutchman-cad/fixtures>) imported: small parts that change one thing at a
//! time, each with what FreeCAD measured of it in the set's `manifest.json`. None may fail to
//! read, and a history that builds must build the manifest's volume and extent.

use std::path::{Path, PathBuf};

use serde_json::Value;

fn sets() -> Vec<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/dutchman");
    let mut out: Vec<PathBuf> = std::fs::read_dir(&root)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path())
        .filter(|p| p.join("manifest.json").is_file())
        .collect();
    out.sort();
    out
}

/// Fixtures whose import differs from the manifest today, and how: each is work to do, and the
/// test fails when one no longer differs, so it leaves this list.
const KNOWN: &[(&str, &str)] = &[
    (
        "A01d",
        "the report measures the parts shown, the manifest a hidden one too",
    ),
    (
        "N13b",
        "the report measures the Bodies shown, the manifest a hidden one too",
    ),
    ("N05a", "a hyperbola arc's pad is 1.2e-4 short of volume"),
    // (FreeCAD's box of a swept B-spline face is its control points', 1 mm past the pipe.)
    (
        "P10a",
        "the pipe's volume agrees, the manifest's extent is not the shape's",
    ),
    (
        "P10b",
        "the pipe's volume agrees, the manifest's extent is not the shape's",
    ),
];

/// How one fixture went.
enum Went {
    /// The history builds FreeCAD's shape, and that is the manifest's.
    Built,
    /// Imported, with FreeCAD's shape standing in for some object.
    StandsIn,
    /// The imported design differs from the manifest (said how).
    Differs(String),
    Unread(String),
}

fn import(dir: &Path, f: &Value, vol_rel: f64, len: f64) -> Went {
    let name = f["file"].as_str().unwrap_or("");
    let Ok(bytes) = std::fs::read(dir.join(name)) else {
        return Went::Unread("no file".into());
    };
    let linked = |path: &str| std::fs::read(dir.join(path)).ok();
    let i = match cadrs_freecad::import_with(name, &bytes, &linked) {
        Ok(i) => i,
        Err(e) => return Went::Unread(e),
    };
    let m = &f["measured"];
    // A sheet metal part whose last object is its flat pattern is measured flat: by the
    // manifest's flat size, as the folded part's volume is not the pattern's.
    let flat: Vec<f64> = f["expected"]["flat_mm"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_f64)
        .collect();
    if let ([x, y], Some(got)) = (&flat[..], i.report.replayed)
        && (got.bbox[3] - got.bbox[0] - x).abs() < 0.01
        && (got.bbox[4] - got.bbox[1] - y).abs() < 0.01
    {
        return if i.report.matches() {
            Went::Built
        } else {
            Went::StandsIn
        };
    }
    if let (Some(want), Some(got)) = (m["volume_mm3"].as_f64(), i.report.replayed)
        && !got.sheet
    {
        if (got.volume - want).abs() > vol_rel * want.abs().max(1.0) {
            return Went::Differs(format!("volume {} for {want}", got.volume));
        }
        // The extent is the mesh's: a curved side's chords fall short of it.
        let want_box: Vec<f64> = m["bbox_mm"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|c| c.as_array().into_iter().flatten())
            .filter_map(Value::as_f64)
            .collect();
        if want_box.len() == 6 {
            let diagonal = (0..3)
                .map(|k| (want_box[k + 3] - want_box[k]).powi(2))
                .sum::<f64>()
                .sqrt();
            let off = (0..6)
                .map(|k| (got.bbox[k] - want_box[k]).abs())
                .fold(0.0, f64::max);
            if off > len + 2e-3 * diagonal {
                return Went::Differs(format!("extent {:?} for {want_box:?}", got.bbox));
            }
        }
    }
    if i.report.matches() {
        Went::Built
    } else {
        Went::StandsIn
    }
}

#[test]
#[ignore = "slow: imports 532 documents (cargo test -r -p cadrs_freecad --test dutchman -- --ignored)"]
fn fixtures_import() {
    let sets = sets();
    assert!(!sets.is_empty(), "no fixtures in tests/dutchman");
    let (mut unread, mut differs) = (Vec::new(), Vec::new());
    let mut known = std::collections::BTreeSet::new();
    for dir in &sets {
        let manifest: Value =
            serde_json::from_slice(&std::fs::read(dir.join("manifest.json")).unwrap()).unwrap();
        let tol = &manifest["tolerance"];
        let (vol_rel, len) = (
            tol["volume_rel"].as_f64().unwrap_or(1e-4),
            tol["length_mm"].as_f64().unwrap_or(0.01),
        );
        let (mut built, mut stands_in, mut total) = (0, 0, 0);
        let mut standing = Vec::new();
        for f in manifest["fixtures"].as_array().into_iter().flatten() {
            let id = format!(
                "{}/{}",
                manifest["set"].as_str().unwrap_or(""),
                f["id"].as_str().unwrap_or("")
            );
            total += 1;
            match import(dir, f, vol_rel, len) {
                Went::Built => built += 1,
                Went::StandsIn => {
                    stands_in += 1;
                    standing.push(f["id"].as_str().unwrap_or("").to_string());
                }
                Went::Differs(how) => {
                    let fixture = f["id"].as_str().unwrap_or("");
                    match KNOWN.iter().find(|(k, _)| *k == fixture) {
                        Some((k, why)) => {
                            println!("known: {id}: {how} ({why})");
                            known.insert(*k);
                        }
                        None => differs.push(format!("{id}: {how}")),
                    }
                }
                Went::Unread(why) => unread.push(format!("{id}: {why}")),
            }
        }
        println!(
            "{}: {built} of {total} histories build the design; FreeCAD's shape stands in for part of {stands_in}: {}",
            manifest["set"].as_str().unwrap_or(""),
            standing.join(" ")
        );
    }
    for d in &differs {
        println!("differs: {d}");
    }
    assert!(unread.is_empty(), "{}", unread.join("\n"));
    assert!(differs.is_empty(), "{}", differs.join("\n"));
    let fixed: Vec<&str> = KNOWN
        .iter()
        .map(|(k, _)| *k)
        .filter(|k| !known.contains(k))
        .collect();
    assert!(fixed.is_empty(), "no longer differ: {fixed:?}");
}
