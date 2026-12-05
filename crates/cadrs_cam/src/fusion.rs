//! Fusion tool libraries read into a [`ToolLibrary`]: a `.tools` export (a zip holding JSON) or
//! a `.json` one.
//!
//! A library is `{"data": [entry…]}`; an entry is a tool (`type`, `unit`, `geometry`,
//! `start-values.presets`, `holder`, `post-process`) or a holder (`type` `holder`, with
//! `segments`). Sizes come in the entry's `unit` and are kept in mm. A tool cadrs has no kind
//! for is named in [`Imported::skipped`], never dropped silently.
//!
//! | Fusion `type` | [`ToolKind`] |
//! |---|---|
//! | `flat end mill` | `EndMill` |
//! | `ball end mill` | `BallMill` |
//! | `bull nose end mill` | `BullMill` (`RE` its corner radius) |
//! | `chamfer mill`, `counter sink` | `ChamferMill` (twice `TA`; a countersink's `SIG`) |
//! | `tapered mill` | `TaperMill`, or `TaperBall` when its tip is a ball (`RE` half the tip) |
//! | `face mill` | `FaceMill` |
//! | `lollipop mill` | `Lollipop` (`SFDM` its neck) |
//! | `drill`, `spot drill`, `center drill` | `Drill` (`SIG` its point) |
//! | `tap right hand`, `tap left hand` | `Tap` (`TP` its pitch) |
//! | `thread mill` | `ThreadMill` (`TP` its pitch) |
//! | `laser cutter`, `plasma cutter`, `water jet cutter` | `Laser`, `Plasma`, `Waterjet` |

use std::io::Read;

use serde_json::Value;

use crate::tool::{Hand, Profile, Tool, ToolKind, ToolLibrary, Unit};

/// A Fusion library as cadrs tools.
#[derive(Debug, Clone, Default)]
pub struct Imported {
    pub library: ToolLibrary,
    /// The tools not read, each with why ("T12 Reamer 8 mm: no cadrs tool for `reamer`").
    pub skipped: Vec<String>,
}

/// Whether `bytes` look like a Fusion tool library rather than cadrs's own.
pub fn is_fusion(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK")
        || json_of(bytes).is_ok_and(|v| v["data"].is_array() && v.get("format").is_none())
}

/// Reads a `.tools` or `.json` Fusion tool library.
pub fn read(bytes: &[u8]) -> Result<Imported, String> {
    let mut docs = Vec::new();
    if bytes.starts_with(b"PK") {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
            .map_err(|e| format!("Not a Fusion tool library: {e}"))?;
        let mut names: Vec<String> = zip
            .file_names()
            .filter_map(Result::ok)
            .filter(|n| n.to_ascii_lowercase().ends_with(".json"))
            .map(|n| n.to_string())
            .collect();
        names.sort();
        for name in names {
            let mut text = Vec::new();
            zip.by_name(&name)
                .and_then(|mut f| Ok(f.read_to_end(&mut text)?))
                .map_err(|e| format!("{name}: {e}"))?;
            docs.push(json_of(&text).map_err(|e| format!("{name}: {e}"))?);
        }
        if docs.is_empty() {
            return Err("The archive holds no tool library".into());
        }
    } else {
        docs.push(json_of(bytes)?);
    }
    let mut out = Imported::default();
    let mut any = false;
    for doc in &docs {
        for entry in doc["data"].as_array().into_iter().flatten() {
            any = true;
            if entry["type"].as_str() == Some("holder") {
                if let Some(h) = holder(entry, scale_of(entry).unwrap_or(1.0)) {
                    out.library.add_holder(&h);
                }
                continue;
            }
            match tool(entry) {
                Ok(t) => {
                    if let Some(h) = &t.holder {
                        out.library.add_holder(h);
                    }
                    out.library.add(&t);
                }
                Err(why) => out.skipped.push(format!("{}: {why}", label(entry))),
            }
        }
    }
    if !any {
        return Err("Not a Fusion tool library: it has no `data` list".into());
    }
    Ok(out)
}

/// JSON text as UTF-8 or (with its byte order mark) UTF-16, which Fusion on Windows writes.
fn json_of(bytes: &[u8]) -> Result<Value, String> {
    let text = match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    };
    serde_json::from_str(&text).map_err(|e| format!("Not a tool library: {e}"))
}

fn utf16(bytes: &[u8], word: fn([u8; 2]) -> u16) -> String {
    let words: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|c| word(*c)).collect();
    String::from_utf16_lossy(&words)
}

/// "T5 6 mm flat end mill": the entry by its tool number and description.
fn label(entry: &Value) -> String {
    let name = entry["description"].as_str().unwrap_or("").trim();
    let kind = entry["type"].as_str().unwrap_or("tool");
    let name = if name.is_empty() { kind } else { name };
    match entry["post-process"]["number"].as_i64() {
        Some(n) => format!("T{n} {name}"),
        None => name.to_string(),
    }
}

/// mm per unit of the entry's sizes.
fn scale_of(entry: &Value) -> Result<f64, String> {
    match entry["unit"].as_str().unwrap_or("millimeters") {
        "millimeters" => Ok(1.0),
        "inches" => Ok(25.4),
        other => Err(format!("its unit `{other}` is not read")),
    }
}

/// A holder's segments (each a cone from `lower-diameter` to `upper-diameter` over `height`,
/// from the tool up) as a profile.
fn holder(entry: &Value, scale: f64) -> Option<Profile> {
    let mut points: Vec<[f64; 2]> = Vec::new();
    let mut z = 0.0;
    for s in entry["segments"].as_array()? {
        let (lower, upper, h) = (
            s["lower-diameter"].as_f64()? * scale,
            s["upper-diameter"].as_f64()? * scale,
            s["height"].as_f64()? * scale,
        );
        if points.last() != Some(&[lower / 2.0, z]) {
            points.push([lower / 2.0, z]);
        }
        z += h;
        points.push([upper / 2.0, z]);
    }
    if points.len() < 2 || z <= 0.0 {
        return None;
    }
    let name = entry["description"].as_str().unwrap_or("").trim();
    Some(Profile {
        name: if name.is_empty() {
            "Fusion holder".into()
        } else {
            name.to_string()
        },
        points,
    })
}

fn tool(entry: &Value) -> Result<Tool, String> {
    let scale = scale_of(entry)?;
    let g = &entry["geometry"];
    let len = |key: &str| g[key].as_f64().filter(|v| *v > 0.0).map(|v| v * scale);
    let deg = |key: &str| g[key].as_f64().filter(|v| *v > 0.0);
    let kind_name = entry["type"].as_str().unwrap_or("");
    let tip = len("tip-diameter").unwrap_or(0.0);
    let kind = match kind_name {
        "flat end mill" => ToolKind::EndMill,
        "ball end mill" => ToolKind::BallMill,
        "bull nose end mill" => ToolKind::BullMill,
        "chamfer mill" | "counter sink" => ToolKind::ChamferMill,
        // A ball tip: its corner radius is half the tip's width.
        "tapered mill" if tip > 0.0 && len("RE").is_some_and(|r| (2.0 * r - tip).abs() < 1e-6) => {
            ToolKind::TaperBall
        }
        "tapered mill" => ToolKind::TaperMill,
        "face mill" => ToolKind::FaceMill,
        "lollipop mill" => ToolKind::Lollipop,
        "drill" | "spot drill" | "center drill" => ToolKind::Drill,
        "tap right hand" | "tap left hand" => ToolKind::Tap,
        "thread mill" => ToolKind::ThreadMill,
        "laser cutter" => ToolKind::Laser,
        "plasma cutter" => ToolKind::Plasma,
        "water jet cutter" => ToolKind::Waterjet,
        other => return Err(format!("no cadrs tool for `{other}`")),
    };
    // A beam's width is its kerf.
    let diameter = len("DC")
        .or_else(|| len("kerf-width"))
        .or_else(|| len("nozzle-diameter"))
        .ok_or("it has no diameter")?;
    let mut t = Tool::new(kind, diameter);
    t.unit = if scale == 1.0 { Unit::Mm } else { Unit::Inch };
    if kind_name == "tap left hand" {
        t.hand = Hand::Left;
    }
    if let Some(flutes) = len("LCF").or_else(|| len("LB")) {
        t.cutting_length = flutes;
    }
    // Out of the holder: the body length, else the whole tool.
    if let Some(out) = len("LB").or_else(|| len("OAL")) {
        t.overall_length = out.max(t.cutting_length);
    }
    if let Some(n) = g["NOF"].as_u64().filter(|n| (1..=32).contains(n)) {
        t.flutes = n as u32;
    }
    match kind {
        ToolKind::BullMill => t.corner_radius = len("RE").unwrap_or(0.0).min(diameter / 2.0),
        ToolKind::ChamferMill => {
            // `TA` is the side's angle from the axis; a countersink gives its included angle.
            t.angle = match kind_name {
                "counter sink" => deg("SIG").unwrap_or(90.0),
                _ => deg("TA").map_or(90.0, |a| 2.0 * a),
            };
            t.tip_diameter = tip.min(diameter * 0.999);
        }
        ToolKind::TaperMill | ToolKind::TaperBall => {
            t.angle = deg("TA").map_or(t.angle, |a| 2.0 * a);
            t.tip_diameter = if tip > 0.0 { tip } else { t.tip_diameter };
        }
        ToolKind::Lollipop => {
            t.neck_diameter = len("SFDM")
                .filter(|n| *n < diameter)
                .unwrap_or(diameter * 0.5);
        }
        ToolKind::Drill => t.angle = deg("SIG").unwrap_or(118.0),
        ToolKind::Tap | ToolKind::ThreadMill => {
            if let Some(pitch) = len("TP") {
                t.pitch = pitch;
            }
        }
        _ => {}
    }
    t.holder = holder(&entry["holder"], scale);
    speeds(&mut t, entry, scale);
    let name = entry["description"].as_str().unwrap_or("").trim();
    t.name = if name.is_empty() {
        t.default_name()
    } else {
        name.to_string()
    };
    t.check()?;
    Ok(t)
}

/// The tool's speeds from its first preset for every material, else its first preset: `n`
/// (rev/min), `v_f` (feed per minute, else `f_n` per turn or `f_z` per tooth), `v_f_plunge`,
/// `stepdown` and `stepover`.
fn speeds(t: &mut Tool, entry: &Value, scale: f64) {
    let presets = entry["start-values"]["presets"].as_array();
    let Some(p) = presets.and_then(|ps| {
        ps.iter()
            .find(|p| p["material"]["category"].as_str() == Some("all"))
            .or(ps.first())
    }) else {
        return;
    };
    let num = |key: &str| p[key].as_f64().filter(|v| *v > 0.0);
    let rpm = num("n");
    if let Some(n) = rpm {
        t.cutting.spindle_rpm = n;
    }
    let feed = num("v_f")
        .or_else(|| Some(num("f_n")? * rpm?))
        .or_else(|| Some(num("f_z")? * t.flutes as f64 * rpm?));
    if let Some(f) = feed {
        t.cutting.feed = f * scale;
        t.cutting.plunge_feed = t.cutting.plunge_feed.min(t.cutting.feed);
    }
    if let Some(f) = num("v_f_plunge") {
        t.cutting.plunge_feed = f * scale;
    }
    if let Some(d) = num("stepdown") {
        t.cutting.step_down = d * scale;
    }
    if let Some(o) = num("stepover") {
        t.cutting.step_over = o * scale;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn library() -> Value {
        json!({ "data": [
            {
                "type": "flat end mill", "unit": "millimeters", "description": "6 mm 3 flute",
                "geometry": { "DC": 6.0, "LCF": 20.0, "LB": 30.0, "OAL": 60.0, "NOF": 3 },
                "post-process": { "number": 5 },
                "holder": { "description": "ER16", "segments": [
                    { "height": 10.0, "lower-diameter": 20.0, "upper-diameter": 28.0 },
                    { "height": 30.0, "lower-diameter": 28.0, "upper-diameter": 28.0 },
                ] },
                "start-values": { "presets": [
                    { "material": { "category": "steel" }, "n": 4000.0, "v_f": 300.0 },
                    { "material": { "category": "all" }, "n": 12000.0, "f_z": 0.03,
                      "v_f_plunge": 250.0, "stepdown": 3.0, "stepover": 2.4 },
                ] },
            },
            {
                "type": "bull nose end mill", "unit": "inches", "description": "1/2 R1/16",
                "geometry": { "DC": 0.5, "RE": 0.0625, "LCF": 1.0, "OAL": 3.0, "NOF": 4 },
            },
            {
                "type": "chamfer mill", "unit": "millimeters",
                "geometry": { "DC": 10.0, "TA": 45.0, "tip-diameter": 1.0, "LCF": 5.0 },
            },
            {
                "type": "tap left hand", "unit": "millimeters", "description": "M6 LH",
                "geometry": { "DC": 6.0, "TP": 1.0, "LCF": 15.0 },
            },
            { "type": "reamer", "unit": "millimeters", "description": "8H7",
              "geometry": { "DC": 8.0 }, "post-process": { "number": 12 } },
            { "type": "holder", "unit": "millimeters", "description": "BT30",
              "segments": [{ "height": 40.0, "lower-diameter": 30.0, "upper-diameter": 46.0 }] },
        ] })
    }

    #[test]
    fn a_library_is_read() {
        let got = read(library().to_string().as_bytes()).unwrap();
        let tools = &got.library.tools;
        assert_eq!(tools.len(), 4);
        let mill = &tools[0];
        assert_eq!(
            (mill.kind, mill.name.as_str()),
            (ToolKind::EndMill, "6 mm 3 flute")
        );
        assert_eq!(
            (mill.diameter, mill.cutting_length, mill.overall_length),
            (6.0, 20.0, 30.0)
        );
        assert_eq!(mill.flutes, 3);
        // The preset for every material: 0.03 mm a tooth, 3 teeth, 12000 rev/min.
        assert_eq!(mill.cutting.spindle_rpm, 12000.0);
        assert!((mill.cutting.feed - 1080.0).abs() < 1e-9);
        assert_eq!(mill.cutting.plunge_feed, 250.0);
        assert_eq!((mill.cutting.step_down, mill.cutting.step_over), (3.0, 2.4));
        let holder = mill.holder.as_ref().unwrap();
        assert_eq!(holder.points, vec![[10.0, 0.0], [14.0, 10.0], [14.0, 40.0]]);

        let bull = &tools[1];
        assert_eq!((bull.kind, bull.unit), (ToolKind::BullMill, Unit::Inch));
        assert!((bull.diameter - 12.7).abs() < 1e-9 && (bull.corner_radius - 1.5875).abs() < 1e-9);

        let chamfer = &tools[2];
        assert_eq!(
            (chamfer.kind, chamfer.angle, chamfer.tip_diameter),
            (ToolKind::ChamferMill, 90.0, 1.0)
        );
        assert_eq!(
            (tools[3].kind, tools[3].hand, tools[3].pitch),
            (ToolKind::Tap, Hand::Left, 1.0)
        );

        assert_eq!(got.skipped, vec!["T12 8H7: no cadrs tool for `reamer`"]);
        let holders: Vec<&str> = got
            .library
            .holders
            .iter()
            .map(|h| h.name.as_str())
            .collect();
        assert_eq!(holders, ["ER16", "BT30"]);
    }

    #[test]
    fn a_tools_archive_and_utf16_are_read() {
        let text = library().to_string();
        let mut bytes = Vec::new();
        {
            use std::io::Write;
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut bytes));
            zip.start_file("tools.json", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(text.as_bytes()).unwrap();
            zip.finish().unwrap();
        }
        assert!(is_fusion(&bytes));
        assert_eq!(read(&bytes).unwrap().library.tools.len(), 4);

        let mut wide = vec![0xFF, 0xFE];
        wide.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        assert!(is_fusion(&wide));
        assert_eq!(read(&wide).unwrap().library.tools.len(), 4);
    }

    #[test]
    fn cadrs_own_library_is_not_fusion() {
        assert!(!is_fusion(ToolLibrary::default().to_json().as_bytes()));
        assert!(read(b"{}").is_err());
    }
}
