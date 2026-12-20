//! Tier 1 of the Fusion 360 Gallery checks: every body the reconstruction dataset holds (as
//! STEP and as Fusion's own `.smt`) imported, measured against the properties Fusion recorded,
//! and written to STEP and read back. Each design runs in a process of its own, so one that
//! crashes or hangs costs only itself.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use cadrs_core::import::{ImportAs, ImportFormat, ImportIds, imported_document};
use cadrs_core::rebuild::Rebuilder;
use cadrs_core::rebuild::exchange::{ExportItem, ExportRequest, ModelFormat};
use cadrs_core::{ElementId, Feature};
use serde_json::{Value, json};

use crate::measure::{Measured, differences, measure};

/// A body file read as cadrs imports it: its parts measured, and the features that hold it.
pub(crate) fn body(path: &Path) -> Result<(Measured, Vec<Feature>, Vec<String>), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("body.step");
    let step = if name.ends_with(".step") {
        bytes
    } else {
        cadrs_cadmpeg::to_step(name, &bytes)?.step
    };
    let debug = std::env::var_os("CADRS_FUSION_DEBUG").is_some();
    let started = std::time::Instant::now();
    let mut rb = Rebuilder::new();
    let plan = rb.plan_import(ImportFormat::Step, &step)?;
    if debug {
        eprintln!("planned in {:.2?}", started.elapsed());
    }
    let doc = imported_document(
        &plan,
        "body.step",
        String::from_utf8_lossy(&step).into_owned(),
        ImportAs::PartStudio,
        ImportIds::fresh(),
    );
    let features = doc.elements[0].features().to_vec();
    let build = rb.rebuild(&features);
    if debug {
        eprintln!("rebuilt in {:.2?}", started.elapsed());
    }
    let errors = build.errors.iter().map(|(_, e)| e.clone()).collect();
    Ok((measure(&build.parts), features, errors))
}

/// What cadrs makes of the body file at `path`, part by part and face by face.
pub fn describe(path: &Path) -> Result<String, String> {
    use std::fmt::Write;
    let (m, features, errors) = body(path)?;
    let mut out = format!("{}\n", m.json());
    for e in errors {
        let _ = writeln!(out, "error: {e}");
    }
    for p in Rebuilder::new().rebuild(&features).parts {
        let mass = p.mass.as_ref().map(|m| (m.volume, m.surface_area));
        let _ = writeln!(
            out,
            "{} {:?} {mass:?}, {} faces, {} edges",
            p.name,
            p.kind,
            p.solid.faces.len(),
            p.solid.edges.len()
        );
        let s = &p.solid;
        for f in &s.faces {
            let triangles: f64 = (f.first_triangle..f.first_triangle + f.triangle_count)
                .map(|t| {
                    let q = |k: usize| s.positions[s.indices[3 * t + k] as usize];
                    let n = cadrs_cadir::cross(
                        cadrs_cadir::sub(q(1), q(0)),
                        cadrs_cadir::sub(q(2), q(0)),
                    );
                    0.5 * cadrs_cadir::dot(n, n).sqrt()
                })
                .sum();
            let _ = writeln!(
                out,
                "  {:?} area {:?}, {} triangles of {triangles:.6}, {} loops",
                f.kind,
                f.area,
                f.triangle_count,
                f.loops.len()
            );
        }
    }
    Ok(out)
}

/// `features`' solids written to STEP and read back: the worst relative change of volume or
/// area.
fn round_trip(features: &[Feature], got: &Measured) -> Result<f64, String> {
    let mut rb = Rebuilder::new();
    let build = rb.rebuild(features);
    let features = std::sync::Arc::new(features.to_vec());
    let items: Vec<ExportItem> = build
        .parts
        .iter()
        .filter(|p| p.kind == cadrs_core::parts::PartKind::Solid)
        .map(|p| ExportItem {
            id: None,
            features: features.clone(),
            part: p.id,
            name: p.name.clone(),
            pose: None,
            source: (ElementId::from_u128(1), p.id),
            source_name: p.name.clone(),
            color: None,
        })
        .collect();
    let files = rb.export_files(&ExportRequest::new(ModelFormat::Step, "part", items))?;
    let text = String::from_utf8_lossy(&files[0].bytes).into_owned();
    let plan = rb.plan_import(ImportFormat::Step, text.as_bytes())?;
    let doc = imported_document(
        &plan,
        "part.step",
        text,
        ImportAs::PartStudio,
        ImportIds::fresh(),
    );
    let back = Rebuilder::new().rebuild(doc.elements[0].features());
    if let Some((_, e)) = back.errors.first() {
        return Err(format!("read back: {e}"));
    }
    let m = measure(&back.parts);
    Ok(((m.volume - got.volume).abs() / got.volume.abs().max(1.0))
        .max((m.area - got.area).abs() / got.area.abs().max(1.0)))
}

/// A panic's message.
pub(crate) fn panic_text(e: Box<dyn std::any::Any + Send>) -> String {
    e.downcast_ref::<String>()
        .cloned()
        .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
        .unwrap_or_else(|| "panic".into())
}

/// One body file's result: `outcome` ("pass", "differs", "error", "panic", "missing"), what it
/// measured, how that differs from `want`, and (`trip`) its STEP round trip.
fn check(path: &Path, want: Option<&Measured>, trip: bool) -> Value {
    if !path.is_file() {
        return json!({"outcome": "missing"});
    }
    let started = Instant::now();
    let read = std::panic::catch_unwind(|| body(path));
    let ms = started.elapsed().as_secs_f64() * 1e3;
    let (got, features, errors) = match read {
        Ok(Ok(x)) => x,
        Ok(Err(e)) => return json!({"outcome": "error", "said": e, "ms": ms}),
        Err(e) => return json!({"outcome": "panic", "said": panic_text(e), "ms": ms}),
    };
    let mut diffs: Vec<(&str, String)> = want.map(|w| differences(&got, w)).unwrap_or_default();
    if let Some(e) = errors.first() {
        diffs.push(("rebuild", e.clone()));
    }
    if got.bodies == 0 {
        diffs.push(("no solid", "the file gave no solid body".into()));
    }
    if trip && got.bodies > 0 {
        let features = features.clone();
        let g = got.clone();
        match std::panic::catch_unwind(move || round_trip(&features, &g)) {
            Ok(Ok(e)) if e <= crate::measure::REL_TOL => {}
            Ok(Ok(e)) => diffs.push(("round trip", format!("{e:.2e} off after STEP out and in"))),
            Ok(Err(e)) => diffs.push(("round trip", e)),
            Err(e) => diffs.push(("round trip", format!("panic: {}", panic_text(e)))),
        }
    }
    json!({
        "outcome": if diffs.is_empty() { "pass" } else { "differs" },
        "diffs": diffs.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
        "measured": got.json(),
        "ms": ms,
    })
}

/// One design's result line: its final body as STEP and as `.smt` against the properties
/// Fusion recorded, and (`steps`) the body after each extrude, the two formats against each
/// other.
pub fn item(design: &Path, steps: bool) -> Result<Value, String> {
    let text = std::fs::read_to_string(design).map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let want = Measured::recorded(&v["properties"]);
    let id = design.file_stem().and_then(|s| s.to_str()).unwrap_or("");
    let dir = design.parent().unwrap_or(Path::new("."));
    let mut out = json!({
        "id": id,
        "recorded": want.as_ref().map(Measured::json),
        "step": check(&dir.join(format!("{id}.step")), want.as_ref(), true),
        "smt": check(&dir.join(format!("{id}.smt")), want.as_ref(), false),
    });
    if steps {
        let mut rows = Vec::new();
        for s in v["sequence"].as_array().into_iter().flatten() {
            let (Some(step), Some(smt)) = (s["step"].as_str(), s["smt"].as_str()) else {
                continue;
            };
            let a = check(&dir.join(step), None, false);
            // (the two readings of one body against each other)
            let b = check(
                &dir.join(smt),
                Measured::from_json(&a["measured"]).as_ref(),
                false,
            );
            rows.push(json!({"index": s["index"], "step": a, "smt": b}));
        }
        out["steps"] = json!(rows);
    }
    Ok(out)
}

/// The design files of a reconstruction folder: `<project>_<file>_<component>.json`.
pub fn designs(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension().is_some_and(|x| x == "json")
                && p.file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.split('_').count() == 3 && s != "train_test")
        })
        .collect();
    out.sort();
    Ok(out)
}

/// `args` of `command` run on `design` in a child process: its result line, or how it died.
pub(crate) fn run_child(
    command: &str,
    design: &Path,
    args: &[&str],
    timeout: Duration,
    scratch: &Path,
) -> Value {
    let id = design
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("item");
    let (out, err) = (
        scratch.join(format!("{id}.out")),
        scratch.join(format!("{id}.err")),
    );
    let started = Instant::now();
    let died = |outcome: &str, said: String| {
        json!({"id": id, "outcome": outcome, "said": said,
               "seconds": started.elapsed().as_secs_f64()})
    };
    let spawned = std::fs::File::create(&out)
        .and_then(|o| Ok((o, std::fs::File::create(&err)?)))
        .and_then(|(o, e)| {
            Command::new(std::env::current_exe()?)
                .arg(command)
                .arg(design)
                .args(args)
                .stdin(Stdio::null())
                .stdout(o)
                .stderr(e)
                .spawn()
        });
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => return died("crash", format!("could not start: {e}")),
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return died("hang", format!("no result in {} s", timeout.as_secs()));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(e) => return died("crash", format!("wait: {e}")),
        }
    };
    let line = std::fs::read_to_string(&out).unwrap_or_default();
    let result = match serde_json::from_str::<Value>(line.trim()) {
        Ok(mut v) if status.success() => {
            v["seconds"] = json!(started.elapsed().as_secs_f64());
            v
        }
        _ => {
            let text = std::fs::read_to_string(&err).unwrap_or_default();
            let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
            let first = lines.next().unwrap_or("");
            let said = match lines.next() {
                Some(next) if first.contains("panicked at") => format!("{first} {next}"),
                _ => first.to_string(),
            };
            died("crash", format!("{status}: {said}"))
        }
    };
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_file(&err);
    result
}

/// What a run over a folder of designs takes besides the folder.
pub(crate) struct Run {
    pub out: PathBuf,
    pub jobs: usize,
    pub timeout: Duration,
    pub limit: usize,
    pub only: Option<String>,
    pub rest: Vec<String>,
}

impl Run {
    /// `<dir> [--out file] [--jobs n] [--timeout s] [--limit n] [--only text]`, other flags
    /// kept for the command (`rest`).
    pub fn parse(args: &[String], default_out: &str) -> Result<(PathBuf, Self), String> {
        let mut dir = None;
        let mut run = Run {
            out: PathBuf::from(default_out),
            jobs: std::thread::available_parallelism().map_or(4, |n| n.get()),
            timeout: Duration::from_secs(120),
            limit: usize::MAX,
            only: None,
            rest: Vec::new(),
        };
        let mut it = args.iter();
        while let Some(a) = it.next() {
            let mut value = |what: &str| it.next().cloned().ok_or(format!("{a}: {what}?"));
            match a.as_str() {
                "--out" => run.out = PathBuf::from(value("a file")?),
                "--jobs" => run.jobs = value("a count")?.parse().map_err(|e| format!("{e}"))?,
                "--timeout" => {
                    run.timeout =
                        Duration::from_secs(value("seconds")?.parse().map_err(|e| format!("{e}"))?)
                }
                "--limit" => run.limit = value("a count")?.parse().map_err(|e| format!("{e}"))?,
                "--only" => run.only = Some(value("part of an id")?),
                f if f.starts_with("--") => run.rest.push(f.to_string()),
                d if dir.is_none() => dir = Some(PathBuf::from(d)),
                x => return Err(format!("unexpected `{x}`")),
            }
        }
        Ok((dir.ok_or("which folder of designs?")?, run))
    }

    /// `command` run on every design of `dir`, each in a child, the result lines written to
    /// `self.out` as they come and returned in the designs' order.
    pub fn over(&self, dir: &Path, command: &str) -> Result<Vec<Value>, String> {
        let mut designs = designs(dir)?;
        if let Some(only) = &self.only {
            designs.retain(|p| p.to_string_lossy().contains(only.as_str()));
        }
        designs.truncate(self.limit);
        if let Some(parent) = self.out.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let scratch = std::env::temp_dir().join(format!("cadrs-fusion-{}", std::process::id()));
        std::fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;
        let file =
            std::fs::File::create(&self.out).map_err(|e| format!("{}: {e}", self.out.display()))?;
        let file = Mutex::new(std::io::BufWriter::new(file));
        let next = AtomicUsize::new(0);
        let done = AtomicUsize::new(0);
        let results: Mutex<Vec<Option<Value>>> = Mutex::new(vec![None; designs.len()]);
        let rest: Vec<&str> = self.rest.iter().map(String::as_str).collect();
        std::thread::scope(|s| {
            for _ in 0..self.jobs.max(1) {
                s.spawn(|| {
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(design) = designs.get(i) else { break };
                        let v = run_child(command, design, &rest, self.timeout, &scratch);
                        {
                            let mut f = file.lock().unwrap();
                            let _ = writeln!(f, "{v}");
                            let _ = f.flush();
                        }
                        results.lock().unwrap()[i] = Some(v);
                        let n = done.fetch_add(1, Ordering::Relaxed) + 1;
                        if n % 500 == 0 {
                            eprintln!("{n} of {}", designs.len());
                        }
                    }
                });
            }
        });
        let _ = std::fs::remove_dir_all(&scratch);
        Ok(results
            .into_inner()
            .unwrap()
            .into_iter()
            .flatten()
            .collect())
    }
}

/// A sweep's result lines as a summary: how each format's bodies ended, and each kind of
/// difference with how many designs show it and a few of them.
pub fn summary(results: &[Value]) -> String {
    let mut s = format!("{} designs\n", results.len());
    let died = results.iter().filter(|r| r["outcome"].is_string()).count();
    if died > 0 {
        s += &format!("{died} died (crash or hang)\n");
        for r in results.iter().filter(|r| r["outcome"].is_string()).take(20) {
            s += &format!(
                "  {} {}: {}\n",
                r["id"].as_str().unwrap_or(""),
                r["outcome"].as_str().unwrap_or(""),
                r["said"].as_str().unwrap_or("")
            );
        }
    }
    for kind in ["step", "smt"] {
        let mut outcomes: BTreeMap<String, usize> = BTreeMap::new();
        let mut diffs: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        let mut said: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        let mut each = |id: &'_ str, r: &Value| {
            let Some(o) = r["outcome"].as_str() else {
                return;
            };
            *outcomes.entry(o.to_string()).or_default() += 1;
            let _ = id;
        };
        for r in results {
            each(r["id"].as_str().unwrap_or(""), &r[kind]);
            for st in r["steps"].as_array().into_iter().flatten() {
                each("", &st[kind]);
            }
        }
        for r in results {
            let id = r["id"].as_str().unwrap_or("");
            let mut rows = vec![&r[kind]];
            rows.extend(
                r["steps"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|st| &st[kind]),
            );
            for row in rows {
                for d in row["diffs"].as_array().into_iter().flatten() {
                    let v = diffs
                        .entry(d[0].as_str().unwrap_or("").to_string())
                        .or_default();
                    if !v.contains(&id) {
                        v.push(id);
                    }
                }
                if matches!(row["outcome"].as_str(), Some("error" | "panic")) {
                    let msg: String = row["said"]
                        .as_str()
                        .unwrap_or("")
                        .chars()
                        .take(90)
                        .collect();
                    let v = said.entry(msg).or_default();
                    if !v.contains(&id) {
                        v.push(id);
                    }
                }
            }
        }
        s += &format!("\n{kind} bodies: ");
        s += &outcomes
            .iter()
            .map(|(k, n)| format!("{n} {k}"))
            .collect::<Vec<_>>()
            .join(", ");
        s += "\n";
        for (k, ids) in &diffs {
            s += &format!("  differs in {k}: {} designs ({})\n", ids.len(), few(ids));
        }
        let mut said: Vec<_> = said.into_iter().collect();
        said.sort_by_key(|(_, ids)| std::cmp::Reverse(ids.len()));
        for (k, ids) in said.iter().take(25) {
            s += &format!("  {} designs: {k} ({})\n", ids.len(), few(ids));
        }
    }
    s
}

fn few(ids: &[&str]) -> String {
    ids.iter().take(4).copied().collect::<Vec<_>>().join(", ")
}

/// `sweep <dir> […]`: the folder's designs swept, the summary printed.
pub fn run(args: &[String]) -> ExitCode {
    let done = Run::parse(args, "target/fusion/sweep.jsonl")
        .and_then(|(dir, run)| run.over(&dir, "sweep-item"));
    match done {
        Ok(results) => {
            print!("{}", summary(&results));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("sweep: {e}");
            ExitCode::from(2)
        }
    }
}
