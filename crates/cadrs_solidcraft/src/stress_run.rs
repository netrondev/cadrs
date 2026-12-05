//! `cadrs-solidcraft stress`: the Dutchman stress corpus's scripts files run item by item, each
//! in a process of its own, so one that crashes or hangs costs only itself.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use cadrs_solidcraft::stress::{Outcome, commands, run_item};

fn records(path: &Path) -> Result<Vec<Value>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(|e| format!("{}: {e}", path.display())))
        .collect()
}

/// `stress-item <scripts.jsonl> <id>`: one item's verdict, a JSON line.
pub fn item(args: &[String]) -> ExitCode {
    let [file, id] = args else {
        eprintln!("stress-item: <scripts.jsonl> <id>");
        return ExitCode::from(2);
    };
    let found =
        records(Path::new(file)).map(|rs| rs.into_iter().find(|r| r["id"].as_str() == Some(id)));
    match found {
        Ok(Some(record)) => {
            println!("{}", run_item(&record).json(id));
            ExitCode::SUCCESS
        }
        Ok(None) => {
            eprintln!("{file}: no item `{id}`");
            ExitCode::from(2)
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}

/// One item in a child process: its result line (`outcome`, `detail`, `measured`, `seconds`).
fn run_child(file: &Path, id: &str, timeout: Duration, scratch: &Path) -> Value {
    let (out, err) = (
        scratch.join(format!("{id}.out")),
        scratch.join(format!("{id}.err")),
    );
    let died = |outcome: Outcome, detail: String, started: Instant| {
        json!({
            "id": id, "outcome": outcome.name(), "detail": detail,
            "seconds": started.elapsed().as_secs_f64(),
        })
    };
    let started = Instant::now();
    let spawned = std::fs::File::create(&out)
        .and_then(|o| Ok((o, std::fs::File::create(&err)?)))
        .and_then(|(o, e)| {
            Command::new(std::env::current_exe()?)
                .arg("stress-item")
                .arg(file)
                .arg(id)
                .stdin(Stdio::null())
                .stdout(o)
                .stderr(e)
                .spawn()
        });
    let mut child = match spawned {
        Ok(c) => c,
        Err(e) => return died(Outcome::Crash, format!("could not start: {e}"), started),
    };
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return died(
                    Outcome::Hang,
                    format!("no result in {} s", timeout.as_secs()),
                    started,
                );
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => return died(Outcome::Crash, format!("wait: {e}"), started),
        }
    };
    let line = std::fs::read_to_string(&out).unwrap_or_default();
    match serde_json::from_str::<Value>(line.trim()) {
        Ok(mut v) if status.success() => {
            v["seconds"] = json!(started.elapsed().as_secs_f64());
            v
        }
        _ => {
            let text = std::fs::read_to_string(&err).unwrap_or_default();
            // A panic's message is the line after "panicked at <place>:".
            let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
            let first = lines.next().unwrap_or("");
            let said = match lines.next() {
                Some(next) if first.contains("panicked at") => format!("{first} {next}"),
                _ => first.to_string(),
            };
            died(Outcome::Crash, format!("{status}: {said}"), started)
        }
    }
}

/// SolidCraft's latest outcome per item in a corpus results file.
fn baseline(path: &Path) -> Result<BTreeMap<String, Outcome>, String> {
    let mut map = BTreeMap::new();
    for r in records(path)? {
        if r["pipeline"].as_str() != Some("solidcraft") {
            continue;
        }
        if let (Some(id), Some(o)) = (
            r["id"].as_str(),
            r["outcome"].as_str().and_then(Outcome::named),
        ) {
            map.insert(id.to_string(), o);
        }
    }
    Ok(map)
}

fn tally<'a>(outcomes: impl Iterator<Item = &'a Outcome>) -> String {
    let mut counts: BTreeMap<Outcome, usize> = BTreeMap::new();
    for o in outcomes {
        *counts.entry(*o).or_default() += 1;
    }
    Outcome::ALL
        .into_iter()
        .filter_map(|o| counts.get(&o).map(|n| format!("{} {n}", o.name())))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn stress(args: &[String], usage: &str) -> ExitCode {
    let mut jobs = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut timeout = Duration::from_secs(120);
    let mut results: Option<PathBuf> = None;
    let mut base: Vec<PathBuf> = Vec::new();
    let mut only: Vec<String> = Vec::new();
    let mut files: Vec<PathBuf> = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut number = |what: &str| -> Option<u64> {
            let n = it.next().and_then(|v| v.parse().ok());
            if n.is_none() {
                eprintln!("{what} takes a number");
            }
            n
        };
        match a.as_str() {
            "--jobs" => match number("--jobs") {
                Some(n) => jobs = (n as usize).max(1),
                None => return ExitCode::from(2),
            },
            "--timeout" => match number("--timeout") {
                Some(n) => timeout = Duration::from_secs(n),
                None => return ExitCode::from(2),
            },
            "--results" => results = it.next().map(PathBuf::from),
            "--baseline" => base.extend(it.next().map(PathBuf::from)),
            "--only" => only.extend(
                it.next()
                    .into_iter()
                    .flat_map(|v| v.split(',').map(str::to_string)),
            ),
            other if other.starts_with('-') => {
                eprintln!("unknown option `{other}`\n{usage}");
                return ExitCode::from(2);
            }
            other => files.push(PathBuf::from(other)),
        }
    }
    if files.is_empty() {
        eprintln!("stress: no scripts file given\n{usage}");
        return ExitCode::from(2);
    }
    // (file, id, the commands its script uses)
    let mut work: Vec<(PathBuf, String, Vec<String>)> = Vec::new();
    for f in &files {
        match records(f) {
            Ok(rs) => {
                for r in rs {
                    let id = r["id"].as_str().unwrap_or("").to_string();
                    if only.is_empty() || only.contains(&id) {
                        work.push((f.clone(), id, commands(&r)));
                    }
                }
            }
            Err(e) => {
                eprintln!("{e}");
                return ExitCode::from(2);
            }
        }
    }
    let scratch = std::env::temp_dir().join(format!("cadrs-stress-{}", std::process::id()));
    if let Err(e) = std::fs::create_dir_all(&scratch) {
        eprintln!("{}: {e}", scratch.display());
        return ExitCode::from(2);
    }
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<Option<Value>>> = Mutex::new(vec![None; work.len()]);
    std::thread::scope(|s| {
        for _ in 0..jobs.min(work.len()) {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    let Some((file, id, _)) = work.get(k) else {
                        break;
                    };
                    let line = run_child(file, id, timeout, &scratch);
                    eprintln!(
                        "{id} {} ({:.1} s)",
                        line["outcome"].as_str().unwrap_or(""),
                        line["seconds"].as_f64().unwrap_or(0.0)
                    );
                    done.lock().unwrap()[k] = Some(line);
                }
            });
        }
    });
    let _ = std::fs::remove_dir_all(&scratch);
    let lines: Vec<Value> = done.into_inner().unwrap().into_iter().flatten().collect();
    let outcome = |l: &Value| {
        l["outcome"]
            .as_str()
            .and_then(Outcome::named)
            .unwrap_or(Outcome::Crash)
    };

    if let Some(path) = &results {
        let version = format!("cadrs {}", env!("CARGO_PKG_VERSION"));
        let text: String = lines
            .iter()
            .map(|l| {
                let mut r = json!({
                    "id": l["id"], "pipeline": "cadrs", "outcome": l["outcome"],
                    "version": version, "build": version, "link": "",
                    "seconds": l["seconds"], "jobs": jobs,
                });
                if !outcome(l).good() {
                    r["signature"] = l["detail"].clone();
                }
                if !l["measured"].is_null() {
                    r["measured"] = l["measured"].clone();
                }
                format!("{r}\n")
            })
            .collect();
        if let Err(e) = std::fs::write(path, text) {
            eprintln!("{}: {e}", path.display());
            return ExitCode::from(2);
        }
    }

    println!("| item | cadrs | detail |");
    println!("|---|---|---|");
    for l in lines.iter().filter(|l| !outcome(l).good()) {
        println!(
            "| {} | {} | {} |",
            l["id"].as_str().unwrap_or(""),
            outcome(l).name(),
            l["detail"].as_str().unwrap_or("").replace('|', "/")
        );
    }
    let ours: Vec<Outcome> = lines.iter().map(outcome).collect();
    println!("\ncadrs, {} items: {}", ours.len(), tally(ours.iter()));

    // Each command: the items that use it, and how many of those ended well.
    let mut by_command: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for ((_, _, cmds), o) in work.iter().zip(&ours) {
        let mut seen: Vec<&str> = cmds.iter().map(String::as_str).collect();
        seen.sort_unstable();
        seen.dedup();
        for c in seen {
            let e = by_command.entry(c).or_default();
            e.0 += 1;
            e.1 += o.good() as usize;
        }
    }
    println!("\n| command | items | good |");
    println!("|---|---|---|");
    for (c, (n, good)) in &by_command {
        println!("| {c} | {n} | {good} |");
    }

    if !base.is_empty() {
        let mut theirs = BTreeMap::new();
        for path in &base {
            match baseline(path) {
                Ok(t) => theirs.extend(t),
                Err(e) => {
                    eprintln!("{e}");
                    return ExitCode::from(2);
                }
            }
        }
        let pairs: Vec<(&str, Outcome, Outcome)> = lines
            .iter()
            .filter_map(|l| {
                let id = l["id"].as_str()?;
                Some((id, outcome(l), *theirs.get(id)?))
            })
            .collect();
        println!(
            "SolidCraft, the same {} items: {}",
            pairs.len(),
            tally(pairs.iter().map(|p| &p.2))
        );
        let list = |pick: &dyn Fn(Outcome, Outcome) -> bool| -> String {
            pairs
                .iter()
                .filter(|(_, a, b)| pick(*a, *b))
                .map(|(id, a, b)| format!("{id} ({} / {})", a.name(), b.name()))
                .collect::<Vec<_>>()
                .join(", ")
        };
        println!(
            "good in SolidCraft, not in cadrs (cadrs / SolidCraft): {}",
            list(&|a, b| b.good() && !a.good())
        );
        println!(
            "good in cadrs, not in SolidCraft: {}",
            list(&|a, b| a.good() && !b.good())
        );
    }
    ExitCode::SUCCESS
}
