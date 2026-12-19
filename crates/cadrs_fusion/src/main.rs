//! `cadrs-fusion`: Fusion files and the Fusion 360 Gallery dataset run through cadrs.

use std::process::ExitCode;

const USAGE: &str = "\
cadrs-fusion import <file.f3d>…   import each file's history; what became of each feature
cadrs-fusion cadir <file.f3d>     print the CADIR document cadmpeg reads from the file
cadrs-fusion census <dir>         what the gallery's reconstruction designs in <dir> use
cadrs-fusion sweep <dir> [--steps] [--out file] [--jobs n] [--timeout s] [--limit n] [--only id]
                                  every body of <dir> imported and measured against what Fusion
                                  recorded (--steps: the body after each extrude too)
cadrs-fusion replay <dir> [the same flags]
                                  every design's history replayed, each extrude's parts against
                                  the body the dataset saved after it
cadrs-fusion gallery <design.json>…    replay designs and say what became of each feature
cadrs-fusion body <file.step|.smt>     what cadrs makes of a body file, face by face
cadrs-fusion boolean <union|subtract|intersect> <target.body> <tool.body>
                                  a boolean of two bodies the kernel dumped (CADRS_DUMP_DIR)
cadrs-fusion summary <results.jsonl>   a sweep's or a replay's results again";

fn main() -> ExitCode {
    // (No dialog shows a feature's preview here.)
    cadrs_core::rebuild::stages(false);
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((c, rest)) if c == "import" => import(rest),
        Some((c, [file])) if c == "cadir" => cadir(file),
        Some((c, [dir])) if c == "census" => census(dir),
        Some((c, [op, target, tool])) if c == "boolean" => boolean(op, target, tool),
        Some((c, [file])) if c == "body" => {
            match cadrs_fusion::sweep::describe(std::path::Path::new(file)) {
                Ok(s) => {
                    print!("{s}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some((c, rest)) if c == "sweep" => cadrs_fusion::sweep::run(rest),
        Some((c, [file, flags @ ..])) if c == "sweep-item" => {
            let steps = flags.iter().any(|f| f == "--steps");
            line(cadrs_fusion::sweep::item(std::path::Path::new(file), steps))
        }
        Some((c, rest)) if c == "replay" => cadrs_fusion::replay::run(rest),
        Some((c, [file, ..])) if c == "replay-item" => line(
            cadrs_fusion::replay::item(std::path::Path::new(file)).map(|mut v| {
                if let Some(cpu) = cpu_seconds() {
                    v["cpu_seconds"] = cpu.into();
                }
                v
            }),
        ),
        Some((c, rest)) if c == "gallery" => gallery(rest),
        Some((c, [file])) if c == "summary" => match lines(file) {
            Ok(results) => {
                if results
                    .first()
                    .is_some_and(|r| r.get("rows").is_some() || r.get("result").is_some())
                {
                    print!("{}", cadrs_fusion::replay::summary(&results));
                } else {
                    print!("{}", cadrs_fusion::sweep::summary(&results));
                }
                ExitCode::SUCCESS
            }
            Err(e) => fail(e),
        },
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn import(files: &[String]) -> ExitCode {
    let (mut builds, mut built, mut total) = (0, 0, 0);
    let mut reports = Vec::new();
    for path in files {
        let imported = std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|b| cadrs_fusion::import(path, &b));
        match imported {
            Ok(i) => {
                print!("{}", i.report.text());
                built += i
                    .report
                    .count(|o| !matches!(o, cadrs_fusion::Outcome::Skipped(_)));
                total += i.report.rows.len();
                builds += usize::from(i.report.matches());
                if std::env::var_os("CADRS_FUSION_DEBUG").is_some() {
                    let s = cadrs_cadir::Studio::new(i.doc.clone());
                    for e in &s.doc.elements {
                        for part in s.parts(e.id) {
                            let m = cadrs_fusion::measure::measure(std::slice::from_ref(&part));
                            eprintln!(
                                "{}: {:.3} mm³, {} faces, box {:.3?}",
                                e.name, m.volume, m.faces, m.bbox
                            );
                        }
                    }
                }
                reports.push(i.report);
            }
            Err(e) => println!("{path}: {e}"),
        }
    }
    if files.len() > 1 {
        print!("\n{}", cadrs_fusion::coverage(&reports));
    }
    println!(
        "{builds} of {} files: the history builds the part; {built} of {total} features built",
        files.len()
    );
    ExitCode::SUCCESS
}

fn cadir(file: &str) -> ExitCode {
    let design = std::fs::read(file)
        .map_err(|e| e.to_string())
        .and_then(|b| cadrs_cadmpeg::to_design(file, &b));
    match design {
        Ok(d) => {
            println!("{}", String::from_utf8_lossy(&d.cadir));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{file}: {e}");
            ExitCode::FAILURE
        }
    }
}

fn fail(e: String) -> ExitCode {
    eprintln!("{e}");
    ExitCode::FAILURE
}

/// A child's result line.
/// This process's CPU time so far, all its threads' (Linux: `/proc/self/stat`, in ticks of
/// a hundredth of a second). Load stretches a design's wall time, not this.
fn cpu_seconds() -> Option<f64> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // (after the command's name, which may hold spaces: state, then the 11th and 12th on)
    let mut rest = stat.rsplit_once(')')?.1.split_whitespace().skip(11);
    let ticks = rest.next()?.parse::<f64>().ok()? + rest.next()?.parse::<f64>().ok()?;
    Some(ticks / 100.0)
}

fn line(r: Result<serde_json::Value, String>) -> ExitCode {
    match r {
        Ok(v) => {
            println!("{v}");
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}

fn lines(file: &str) -> Result<Vec<serde_json::Value>, String> {
    std::fs::read_to_string(file)
        .map_err(|e| format!("{file}: {e}"))?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map_err(|e| format!("{file}: {e}")))
        .collect()
}

fn census(dir: &str) -> ExitCode {
    let designs = match cadrs_fusion::sweep::designs(std::path::Path::new(dir)) {
        Ok(d) => d,
        Err(e) => return fail(e),
    };
    let mut census = cadrs_fusion::census::Census::default();
    for path in designs {
        let read = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).map_err(|e| e.to_string()));
        match read {
            Ok(v) => census.add(&v),
            Err(e) => eprintln!("{}: {e}", path.display()),
        }
    }
    print!("{}", census.markdown(|_, _| ""));
    ExitCode::SUCCESS
}

fn gallery(files: &[String]) -> ExitCode {
    for path in files {
        let p = std::path::Path::new(path);
        let id = p.file_stem().and_then(|s| s.to_str()).unwrap_or("design");
        let replayed = std::fs::read_to_string(p)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).map_err(|e| e.to_string()))
            .and_then(|v| {
                let saved = std::fs::read(p.with_extension("step")).ok();
                cadrs_fusion::gallery::import(id, &v, saved.as_deref())
            });
        match replayed {
            Ok(r) => print!("{}", r.report.text()),
            Err(e) => println!("{path}: {e}"),
        }
    }
    ExitCode::SUCCESS
}

/// A boolean of two dumped bodies, and what came of it.
fn boolean(op: &str, target: &str, tool: &str) -> ExitCode {
    use cadrs_kernel::{BoolOp, DefaultKernel, Kernel};
    let op = match op {
        "union" => BoolOp::Union,
        "subtract" => BoolOp::Subtract,
        "intersect" => BoolOp::Intersect,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let mut k = DefaultKernel::new();
    let mut read = |path: &str| {
        let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
        let b = k.read_body(&bytes).map_err(|e| format!("{path}: {e}"))?;
        let faces = k.faces(b).map(|f| f.len()).unwrap_or(0);
        let volume = k.mass_properties(b).map(|m| m.volume).unwrap_or(f64::NAN);
        println!("{path}: {faces} faces, {volume:.6} mm³");
        Ok::<_, String>(b)
    };
    let bodies = read(target).and_then(|a| Ok((a, read(tool)?)));
    let (a, b) = match bodies {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };
    match k.boolean(op, a, &[b]) {
        Ok(r) => {
            for body in r.bodies {
                let faces = k.faces(body).map(|f| f.len()).unwrap_or(0);
                let volume = k
                    .mass_properties(body)
                    .map(|m| m.volume)
                    .unwrap_or(f64::NAN);
                println!("result: {faces} faces, {volume:.6} mm³");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            println!("failed: {e}");
            ExitCode::FAILURE
        }
    }
}
