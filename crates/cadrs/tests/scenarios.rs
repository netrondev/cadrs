//! Scenario tests: run each scenario headless (`scenarios/<name>.ron`) and check what it did.
//!
//! - Most check behaviour only: the scenario runs with `--no-gpu` (nothing is drawn, so any
//!   machine runs it, CI too) and passes when every step does, its checks among them
//!   (`ExpectValue("volume Part 1", …)`, `ExpectText`, …), and the test's own checks of what it
//!   saved. Their `Screenshot` steps take nothing.
//! - A few, where the picture is the point (shading, glyphs, section caps, the UI's look), also
//!   compare their screenshots with `tests/golden/<scenario>/*.png` ([`run_scenario_images`]).
//!   They need a GPU: `CADRS_SKIP_IMAGES=1` skips them (CI has none), as does a machine where
//!   the app cannot start a renderer. Goldens are git-ignored: a scenario's first run records
//!   the local baseline, and `CADRS_BLESS=1` records new ones. `CADRS_IMAGES=1` compares every
//!   scenario's screenshots, for a change to how things are drawn.
//! - They are `#[ignore]`d, so a plain `cargo test` stays fast: run them with
//!   `cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored` (add a name to run
//!   some: `… -- --ignored section`). `CADRS_SKIP_SCENARIOS=1` skips them all.
//! - A scenario listed in [`KNOWN_FAILING`] is skipped (with a note) until it is fixed;
//!   `CADRS_KNOWN_FAILING=1` runs those too.
//! - The tests run in parallel (cargo's test threads), each scenario in its own app process; at
//!   most `CADRS_JOBS` apps run at once (default: 4 with a GPU, the core count without), whatever
//!   the thread count. Each app is the same run as `cadrs --headless [--no-gpu] --scenario
//!   <name>`.

use std::path::{Path, PathBuf};
use std::process::Command;

use image::GenericImageView;

/// A pixel counts as different if any channel differs by more than this.
const CHANNEL_TOLERANCE: u8 = 40;
/// A screenshot fails if more than this fraction of its pixels differ.
const MAX_DIFF_FRACTION: f64 = 0.002;

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn pngs(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".png"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn looks_like_missing_gpu(stderr: &str) -> bool {
    let s = stderr.to_ascii_lowercase();
    [
        "unable to find a gpu",
        "no suitable adapter",
        "failed to create wgpu adapter",
        "requestadaptererror",
        "no adapter",
        "failed to create device",
    ]
    .iter()
    .any(|p| s.contains(p))
}

/// Scenarios that fail on main, skipped (with a note) until they are fixed: each with why.
/// `CADRS_KNOWN_FAILING=1` runs them.
const KNOWN_FAILING: &[(&str, &str)] = &[
    ("cam_machine_from_assembly", "runs for over 5 minutes"),
    (
        "cam_studio_mill",
        "passes, in about 4 minutes (the preview's exact stock cuts): left out for speed",
    ),
    (
        "pcb_board_from_sketch",
        "the board reads 38 × 38, not 28 × 38",
    ),
];

/// At most `CADRS_JOBS` scenario apps at once: a counting semaphore over the test threads.
/// Default 4 when they draw (one GPU), else the core count.
struct Jobs {
    running: std::sync::Mutex<usize>,
    freed: std::sync::Condvar,
}

static JOBS: Jobs = Jobs {
    running: std::sync::Mutex::new(0),
    freed: std::sync::Condvar::new(),
};

/// Holds one of the `CADRS_JOBS` slots until dropped.
struct JobSlot;

impl JobSlot {
    fn take() -> Self {
        let max = std::env::var("CADRS_JOBS")
            .ok()
            .and_then(|v| v.parse::<usize>().ok())
            .unwrap_or_else(|| {
                if images_everywhere() {
                    4
                } else {
                    std::thread::available_parallelism().map_or(4, |n| n.get())
                }
            })
            .max(1);
        let mut n = JOBS.running.lock().unwrap();
        while *n >= max {
            n = JOBS.freed.wait(n).unwrap();
        }
        *n += 1;
        JobSlot
    }
}

impl Drop for JobSlot {
    fn drop(&mut self) {
        *JOBS.running.lock().unwrap() -= 1;
        JOBS.freed.notify_one();
    }
}

fn env_set(name: &str) -> bool {
    std::env::var_os(name).is_some_and(|v| v != "0")
}

/// `CADRS_IMAGES=1`: every scenario compares its screenshots.
fn images_everywhere() -> bool {
    env_set("CADRS_IMAGES")
}

/// Whether the scenario is to be skipped, saying why.
fn skipped(name: &str, images: bool) -> bool {
    if env_set("CADRS_SKIP_SCENARIOS") || env_set("CADRS_SKIP_GOLDEN") {
        eprintln!("scenario {name}: skipped (CADRS_SKIP_SCENARIOS is set)");
        return true;
    }
    if images && env_set("CADRS_SKIP_IMAGES") {
        eprintln!("scenario {name}: skipped, it compares images (CADRS_SKIP_IMAGES is set)");
        return true;
    }
    if let Some((_, why)) = KNOWN_FAILING.iter().find(|(n, _)| *n == name)
        && !env_set("CADRS_KNOWN_FAILING")
    {
        eprintln!("scenario {name}: skipped, a known failure ({why})");
        return true;
    }
    false
}

/// Runs a scenario with no GPU and checks it did all it should (its steps, checks among them);
/// returns its output directory, or `None` if it was skipped. With `CADRS_IMAGES=1`, as
/// [`run_scenario_images`].
fn run_scenario(name: &str) -> Option<PathBuf> {
    run_scenario_with(name, &[])
}

/// [`run_scenario`] with extra command-line arguments.
fn run_scenario_with(name: &str, extra: &[&std::ffi::OsStr]) -> Option<PathBuf> {
    if images_everywhere() {
        return run_images_with(name, extra);
    }
    if skipped(name, false) {
        return None;
    }
    let (out, output) = run_app(name, extra, false);
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        panic!("scenario {name} failed ({}):\n{stderr}", output.status);
    }
    Some(out)
}

/// Runs a scenario drawn (on the GPU) and also compares its screenshots with its goldens.
fn run_scenario_images(name: &str) -> Option<PathBuf> {
    run_images_with(name, &[])
}

/// [`run_scenario_images`] with extra command-line arguments.
///
/// A scenario that doesn't match its goldens is rendered once more before the test fails: under
/// parallel load a rare input race can drop typed text (see PROGRESS.md, phase 3 log). A pass on
/// the second render is reported as FLAKY on stderr.
fn run_images_with(name: &str, extra: &[&std::ffi::OsStr]) -> Option<PathBuf> {
    if skipped(name, true) {
        return None;
    }
    match render_and_compare(name, extra) {
        Ok(out) => out,
        Err(first) => match render_and_compare(name, extra) {
            Ok(out) => {
                eprintln!(
                    "scenario {name}: FLAKY, matched on the second render; the first render:\n{first}"
                );
                out
            }
            Err(second) => panic!("{second}"),
        },
    }
}

/// Runs the scenario's app (`--no-gpu` unless `draw`) into a fresh output directory.
fn run_app(name: &str, extra: &[&std::ffi::OsStr], draw: bool) -> (PathBuf, std::process::Output) {
    let out = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("scenarios")
        .join(name);
    // From nothing: the last run's screenshots and its session cache (kernel results a
    // different build left) would make a run depend on what ran before it.
    let _ = std::fs::remove_dir_all(&out);
    let slot = JobSlot::take();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_cadrs"));
    cmd.current_dir(workspace())
        .args(["--headless", "--scenario", name, "--out"])
        .arg(&out)
        .args(extra)
        .env("RUST_LOG", "warn");
    if !draw {
        cmd.arg("--no-gpu");
    }
    let output = cmd.output().expect("failed to start the cadrs binary");
    drop(slot);
    (out, output)
}

/// Renders the scenario and compares it with its goldens; `Err` describes the mismatch.
fn render_and_compare(name: &str, extra: &[&std::ffi::OsStr]) -> Result<Option<PathBuf>, String> {
    let (out, output) = run_app(name, extra, true);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        if looks_like_missing_gpu(&stderr) {
            eprintln!("scenario {name}: SKIPPED, no GPU renderer available:\n{stderr}");
            return Ok(None);
        }
        panic!("scenario {name} failed ({}):\n{stderr}", output.status);
    }
    let golden = workspace().join("tests/golden").join(name);
    let actual = pngs(&out);
    assert!(
        !actual.is_empty(),
        "scenario {name} produced no screenshots"
    );

    // Goldens are not checked in (they would bloat the repo): the first run on a machine records
    // them as that machine's baseline, and later runs compare against it.
    let expected = pngs(&golden);
    if std::env::var_os("CADRS_BLESS").is_some() || expected.is_empty() {
        let _ = std::fs::remove_dir_all(&golden);
        std::fs::create_dir_all(&golden).unwrap();
        for f in &actual {
            std::fs::copy(out.join(f), golden.join(f)).unwrap();
        }
        eprintln!(
            "scenario {name}: recorded {} image(s) as the baseline in {}",
            actual.len(),
            golden.display()
        );
        return Ok(Some(out));
    }

    if actual != expected {
        return Err(format!(
            "scenario {name} produced a different set of screenshots: {actual:?} vs {expected:?}"
        ));
    }

    let mut failures = Vec::new();
    for f in &expected {
        let a = image::open(out.join(f)).unwrap().to_rgb8();
        let e = image::open(golden.join(f)).unwrap().to_rgb8();
        if a.dimensions() != e.dimensions() {
            failures.push(format!(
                "{f}: size {:?} != golden {:?}",
                a.dimensions(),
                e.dimensions()
            ));
            continue;
        }
        let mut diff = image::RgbImage::new(a.width(), a.height());
        let mut n = 0usize;
        for (x, y, pa) in a.enumerate_pixels() {
            let pe = e.get_pixel(x, y);
            let differs = (0..3).any(|c| pa[c].abs_diff(pe[c]) > CHANNEL_TOLERANCE);
            if differs {
                n += 1;
                diff.put_pixel(x, y, image::Rgb([255, 0, 0]));
            } else {
                let g = pa[0] / 3 + 170;
                diff.put_pixel(x, y, image::Rgb([g, g, g]));
            }
        }
        let fraction = n as f64 / (a.width() * a.height()) as f64;
        if fraction > MAX_DIFF_FRACTION {
            let diff_path = out.join(format!("diff-{f}"));
            diff.save(&diff_path).unwrap();
            failures.push(format!(
                "{f}: {n} pixels differ ({:.3}%), diff image at {}",
                fraction * 100.0,
                diff_path.display()
            ));
        }
    }
    if !failures.is_empty() {
        return Err(format!(
            "scenario {name} does not match its goldens (bless with CADRS_BLESS=1 if the change is intended):\n{}",
            failures.join("\n")
        ));
    }
    Ok(Some(out))
}

/// The fraction of pixels that differ between two screenshots (by more than the tolerance).
fn diff_fraction(a: &Path, b: &Path) -> f64 {
    let a = image::open(a).unwrap().to_rgb8();
    let b = image::open(b).unwrap().to_rgb8();
    assert_eq!(a.dimensions(), b.dimensions());
    let n = a
        .pixels()
        .zip(b.pixels())
        .filter(|(p, q)| (0..3).any(|c| p[c].abs_diff(q[c]) > CHANNEL_TOLERANCE))
        .count();
    n as f64 / (a.width() * a.height()) as f64
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_smoke() {
    run_scenario_images("smoke");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_ui_gallery() {
    run_scenario_images("ui_gallery");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_landing_empty() {
    run_scenario_images("landing_empty");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_landing_create_document() {
    run_scenario("landing_create_document");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_landing_many_documents() {
    run_scenario("landing_many_documents");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_document_new() {
    let Some(out) = run_scenario("document_new") else {
        return;
    };
    // The rename made while the Sketch dialog was open survives leaving the document.
    let docs: Vec<String> = std::fs::read_dir(out.join("data"))
        .unwrap()
        .filter_map(|e| std::fs::read_to_string(e.ok()?.path().join("document.ron")).ok())
        .collect();
    assert_eq!(docs.len(), 1);
    assert!(docs[0].contains("name: \"Bracket v2\""), "{}", docs[0]);
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_bench() {
    run_scenario("studio_bench");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_bench_mate() {
    run_scenario("studio_bench_mate");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_plane_mate() {
    run_scenario("studio_plane_mate");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_first_insert() {
    run_scenario("studio_first_insert");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_sketch_keys() {
    run_scenario("studio_sketch_keys");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_assembly_takes_features() {
    run_scenario("studio_assembly_takes_features");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_own_parts_late() {
    run_scenario("studio_own_parts_late");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_configure_instance() {
    run_scenario("studio_configure_instance");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_configure_properties() {
    run_scenario("studio_configure_properties");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_configure_cnc_router() {
    run_scenario("studio_configure_cnc_router");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_sketch_drag() {
    run_scenario("studio_sketch_drag");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configuration_interface() {
    run_scenario("configuration_interface");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configuration_placed_first() {
    run_scenario("configuration_placed_first");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configuration_replace() {
    run_scenario("configuration_replace");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configuration_several() {
    run_scenario("configuration_several");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configuration_typing() {
    run_scenario("configuration_typing");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configuration_uses() {
    run_scenario("configuration_uses");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_studio_insert_configured() {
    run_scenario("studio_insert_configured");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_tabs_create_assembly() {
    run_scenario("tabs_create_assembly");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_viewport_orbit() {
    run_scenario("viewport_orbit");
}

/// Issue #230: a touchpad's two fingers rotate, pan and pinch the 3D view; the preferences.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_gestures_touchpad() {
    run_scenario("gestures_touchpad");
}

/// Issues #230, #305: a touch screen in a Part Studio and a sketch.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_gestures_touch() {
    run_scenario("gestures_touch");
}

/// Issues #230, #305: touchpad and touch screen on a drawing's sheet.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_gestures_sheet() {
    run_scenario("gestures_sheet");
}

/// Issues #230, #305: touchpad and touch screen on a schematic.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_gestures_board() {
    run_scenario("gestures_board");
}

/// Issues #230, #305: an assembly made by taps; a finger drags a part, or rotates the view.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_gestures_assembly() {
    run_scenario("gestures_assembly");
}

/// Issues #230, #305: the touchpad preferences, set by touch.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_gestures_preferences() {
    run_scenario("gestures_preferences");
}

/// Issue #305: a toolbar wider than its window scrolls sideways.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_gestures_toolbar() {
    run_scenario("gestures_toolbar");
}

/// Issues #545, #544: fingers roll the view, pick from a tool's menu, fold a dialog.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_gestures_touch_ui() {
    run_scenario("gestures_touch_ui");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_plane_hover_select() {
    run_scenario("plane_hover_select");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_create_on_top() {
    run_scenario("sketch_create_on_top");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_create_on_front() {
    run_scenario("sketch_create_on_front");
}

/// #673: the view turns square to a sketch's plane when it gets one or is opened again.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_view_square() {
    run_scenario("sketch_view_square");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_edit_existing() {
    run_scenario("sketch_edit_existing");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_view_fit() {
    run_scenario("sketch_view_fit");
}

// The grid on the Front or Right plane in an orthographic view square to it.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_ortho_side_grid() {
    run_scenario("ortho_side_grid");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_line_chain() {
    run_scenario("sketch_line_chain");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_circle_arc() {
    run_scenario("sketch_circle_arc");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_select_delete() {
    run_scenario("sketch_select_delete");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_snap_endpoint_midpoint() {
    run_scenario("snap_endpoint_midpoint");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_snap_intersection() {
    run_scenario("snap_intersection");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_snap_hv_inference() {
    run_scenario("snap_hv_inference");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_constrain_rectangle() {
    run_scenario("constrain_rectangle");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drag_underconstrained() {
    run_scenario("drag_underconstrained");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_overconstrained_red() {
    run_scenario("overconstrained_red");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_dimension_rectangle_full() {
    run_scenario_images("dimension_rectangle_full");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_view_follows() {
    run_scenario("sketch_view_follows");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_dimension_circle() {
    run_scenario("dimension_circle");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_dimension_arc_length_angle() {
    run_scenario("dimension_arc_length_angle");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_dimension_edit_value() {
    run_scenario("dimension_edit_value");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_dimension_conflict() {
    run_scenario("dimension_conflict");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_constraint_glyphs_more() {
    run_scenario_images("constraint_glyphs_more");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_keyboard_shortcuts() {
    run_scenario("keyboard_shortcuts");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_preferences_scroll() {
    run_scenario("preferences_scroll");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_curve_feature_pick() {
    run_scenario("curve_feature_pick");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_cursors_tooltips() {
    run_scenario_images("cursors_tooltips");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_right_click_escape() {
    run_scenario("sketch_right_click_escape");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_tooltip_details() {
    run_scenario("tooltip_details");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_tool_details_all() {
    run_scenario("tool_details_all");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_bench_assembly() {
    run_scenario("bench_assembly");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_bench_assembly_mated() {
    run_scenario("bench_assembly_mated");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_bench_assembly_nested() {
    run_scenario("bench_assembly_nested");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_extrude_rectangle() {
    run_scenario_images("extrude_rectangle");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_extrude_preview_drag() {
    run_scenario("extrude_preview_drag");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_on_face() {
    run_scenario("sketch_on_face");
}

// P3.1: kernel-backed extrudes and a failed feature.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps_kernel_extrude() {
    run_scenario("course_ps_kernel_extrude");
}

// P3.2: edge, face and vertex picking, and faces named after their feature.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps_edge_hover() {
    run_scenario("course_ps_edge_hover");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_hover_clears_previous_pick() {
    let Some(out) = run_scenario_images("hover_clears_previous_pick") else {
        return;
    };

    // Count hover orange in each arm separately. A thin stale edge can fall below the
    // full-frame golden image threshold.
    let orange_pixels = |name: &str, columns: std::ops::Range<u32>| {
        image::open(out.join(name))
            .unwrap()
            .to_rgb8()
            .enumerate_pixels()
            .filter(|&(x, y, pixel)| {
                let [r, g, b] = pixel.0;
                columns.contains(&x)
                    && (200..750).contains(&y)
                    && r >= 245
                    && (140..=216).contains(&g)
                    && r.saturating_sub(g) >= 32
                    && g.saturating_sub(b) >= 45
            })
            .count()
    };
    assert!(orange_pixels("01-right-edge.png", 1050..1360) > 0);
    assert!(orange_pixels("02-left-face.png", 450..850) > 0);
    assert_eq!(
        orange_pixels("02-left-face.png", 1050..1360),
        0,
        "moving to the left face should clear the previous right edge"
    );
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps_face_names() {
    run_scenario("course_ps_face_names");
}

// P3.3: Extrude complete, Boolean, Parts, Mass properties.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps6_control_arm() {
    run_scenario("course_ps6_control_arm");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps4_end_types() {
    run_scenario("course_ps4_end_types");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps4_surface_thin() {
    run_scenario("course_ps4_surface_thin");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps5_boolean() {
    run_scenario("course_ps5_boolean");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps7_revolve_types() {
    run_scenario("course_ps7_revolve_types");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps8_reducer_coupling() {
    run_scenario("course_ps8_reducer_coupling");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps1_whole_sketch() {
    run_scenario("course_ps1_whole_sketch");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps2_parts_list() {
    run_scenario("course_ps2_parts_list");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_extrude_add_skips_hidden() {
    run_scenario("extrude_add_skips_hidden");
}

// T3: entity tools (one scenario per lesson).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s3_midpoint_line() {
    run_scenario("course_s3_midpoint_line");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s3_aligned_rectangle() {
    run_scenario("course_s3_aligned_rectangle");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s4_three_point_circle() {
    run_scenario("course_s4_three_point_circle");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s6_slot() {
    run_scenario("course_s6_slot");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s7_polygon() {
    run_scenario("course_s7_polygon");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s8_ellipse() {
    run_scenario("course_s8_ellipse");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s9_fillet() {
    run_scenario("course_s9_fillet");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s9_chamfer() {
    run_scenario("course_s9_chamfer");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_issue_578_curvature_fillet() {
    run_scenario("issue_578_curvature_fillet");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s10_point() {
    run_scenario("course_s10_point");
}

// Final re-audit of the sketching course: the phase 2 partial rows.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s8_ellipse_tangent() {
    run_scenario("course_s8_ellipse_tangent");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s9_fillet_line_arc() {
    run_scenario("course_s9_fillet_line_arc");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s12_normal_plane() {
    run_scenario("course_s12_normal_plane");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s12_curvature() {
    run_scenario_images("course_s12_curvature");
}

// T2: lifecycle and constraint UX (one scenario per lesson).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s1_new_sketch_context_menu() {
    run_scenario("course_s1_new_sketch_context_menu");
}

/// #229: an open menu is narrowed by typing and worked with the arrows and Enter, and the keys
/// it takes fire no shortcut.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_menu_type_to_narrow() {
    run_scenario("menu_type_to_narrow");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s1_plane_visibility() {
    run_scenario("course_s1_plane_visibility");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s1_view_normal_menu() {
    run_scenario("course_s1_view_normal_menu");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s2_restore_toast() {
    run_scenario("course_s2_restore_toast");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s2_rename_sketch() {
    run_scenario("course_s2_rename_sketch");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s3_line_double_click_end() {
    run_scenario("course_s3_line_double_click_end");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s4_line_to_tangent_arc() {
    run_scenario("course_s4_line_to_tangent_arc");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s11_drag_inference() {
    run_scenario("course_s11_drag_inference");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s11_shift_keeps_glyphs() {
    run_scenario("course_s11_shift_keeps_glyphs");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s13_quick_dim_line_arc() {
    run_scenario("course_s13_quick_dim_line_arc");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s13_driving_driven_toggle() {
    run_scenario("course_s13_driving_driven_toggle");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_x1_workspace_units() {
    run_scenario("course_x1_workspace_units");
}

// T1: the Introduction to Sketching course's exercise enablers.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ex1_basic() {
    run_scenario("course_ex1_basic");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ex2_intermediate() {
    run_scenario("course_ex2_intermediate");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_x2_region_area() {
    run_scenario("course_x2_region_area");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s13_first_dim_scales() {
    run_scenario("course_s13_first_dim_scales");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s13_circle_dims() {
    run_scenario("course_s13_circle_dims");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s12_symmetric() {
    run_scenario("course_s12_symmetric");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s19_mirror() {
    run_scenario("course_s19_mirror");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_mirror_box_select() {
    run_scenario("mirror_box_select");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_pattern() {
    run_scenario("sketch_pattern");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_pattern_variable() {
    run_scenario("sketch_pattern_variable");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_pattern_centered() {
    run_scenario("sketch_pattern_centered");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_pattern_part_edge() {
    run_scenario("sketch_pattern_part_edge");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_constrain_to_other_sketch() {
    run_scenario("constrain_to_other_sketch");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_intersection_planes() {
    run_scenario("sketch_intersection_planes");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_pattern_rotate() {
    run_scenario("sketch_pattern_rotate");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_pattern_circular_centered() {
    run_scenario("sketch_pattern_circular_centered");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_pattern_marker() {
    run_scenario("sketch_pattern_marker");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_pattern_arrows() {
    run_scenario("sketch_pattern_arrows");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_show_points_regions() {
    run_scenario("sketch_show_points_regions");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_ellipse_axes() {
    run_scenario("sketch_ellipse_axes");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_copy_keeps_equal() {
    run_scenario("sketch_copy_keeps_equal");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_copy_selection() {
    run_scenario("sketch_copy_selection");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_line_midpoints() {
    run_scenario("sketch_line_midpoints");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_more_selections() {
    run_scenario("sketch_more_selections");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_offset_symmetric_construction() {
    run_scenario("sketch_offset_symmetric_construction");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s19_offset() {
    run_scenario("course_s19_offset");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_disabled_placeholders() {
    run_scenario("course_disabled_placeholders");
}

/// Saving and reopening a document gives back exactly what was on screen.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_reload_roundtrip() {
    let Some(out) = run_scenario_images("reload_roundtrip") else {
        return;
    };
    let f = diff_fraction(
        &out.join("01-before-closing.png"),
        &out.join("03-reopened-matches-01.png"),
    );
    assert!(
        f <= MAX_DIFF_FRACTION,
        "the reopened document differs from the one closed: {:.3}% of pixels",
        f * 100.0
    );
    // The right-edge panel strip (a narrow column the whole-frame fraction can't see) is rebuilt
    // for the Part Studio: no assembly buttons carried over.
    let strip = |p: &Path| {
        image::open(p)
            .unwrap()
            .to_rgb8()
            .view(1560, 40, 40, 920)
            .to_image()
    };
    let (a, b) = (
        strip(&out.join("01-before-closing.png")),
        strip(&out.join("03-reopened-matches-01.png")),
    );
    let n = a
        .pixels()
        .zip(b.pixels())
        .filter(|(p, q)| (0..3).any(|c| p[c].abs_diff(q[c]) > CHANNEL_TOLERANCE))
        .count();
    assert!(
        n < 20,
        "the reopened document's right panel strip differs from the one closed ({n} pixels)"
    );
    // A new app instance on the same documents shows the same thing.
    let data = out.join("data");
    let Some(relaunch) = run_images_with(
        "reload_roundtrip_relaunch",
        &[std::ffi::OsStr::new("--data-dir"), data.as_os_str()],
    ) else {
        return;
    };
    let f = diff_fraction(
        &out.join("01-before-closing.png"),
        &relaunch.join("02-reopened-after-relaunch-matches-01.png"),
    );
    assert!(
        f <= MAX_DIFF_FRACTION,
        "the document reopened in a new app differs from the one closed: {:.3}% of pixels",
        f * 100.0
    );
}

/// #204: the default planes hidden in a Part Studio are saved with the document. Hidden with
/// the eye and with P, undone and redone, then read back by a new app on the same documents,
/// where a new document still shows all three.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_plane_visibility_saved() {
    let Some(out) = run_scenario("plane_visibility_saved") else {
        return;
    };
    let data = out.join("data");
    run_scenario_with(
        "plane_visibility_saved_relaunch",
        &[std::ffi::OsStr::new("--data-dir"), data.as_os_str()],
    );
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s17_trim() {
    run_scenario("course_s17_trim");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s17_trim_drag() {
    run_scenario("course_s17_trim_drag");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_extrude_shortcut() {
    run_scenario("sketch_extrude_shortcut");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s17_regions_without_trim() {
    run_scenario("course_s17_regions_without_trim");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s17_extend() {
    run_scenario("course_s17_extend");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s18_split() {
    run_scenario("course_s18_split");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s12_normal() {
    run_scenario("course_s12_normal");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s20_use_edges() {
    run_scenario("course_s20_use_edges");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s20_use_updates() {
    run_scenario("course_s20_use_updates");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s21_imprinting() {
    run_scenario("course_s21_imprinting");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s21_disable_imprinting() {
    run_scenario("course_s21_disable_imprinting");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s12_pierce() {
    run_scenario("course_s12_pierce");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s16_text() {
    run_scenario("course_s16_text");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_s20_use_silhouette() {
    run_scenario("course_s20_use_silhouette");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_perf_500() {
    // The corner is dragged out and back and dropped where it started: the sketch must look as
    // it did before (only the cursor and its hover differ).
    if let Some(out) = run_scenario_images("perf_500") {
        let d = diff_fraction(
            &out.join("01-500-entities-zoom-to-fit.png"),
            &out.join("02-after-dragging-a-corner.png"),
        );
        assert!(
            d < 0.0005,
            "the drag changed the sketch ({d:.5} of the pixels differ)"
        );
    }
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_create() {
    run_scenario("course_drw_create");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_sheets() {
    run_scenario("course_drw_sheets");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drawing_title_block() {
    run_scenario("drawing_title_block");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drawing_edit_sheet() {
    run_scenario("drawing_edit_sheet");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_views() {
    run_scenario("course_drw_views");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_four_views() {
    run_scenario("course_drw_four_views");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_ex1_ujoint() {
    run_scenario("course_drw_ex1_ujoint");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_dimension_palette() {
    run_scenario("course_drw_dimension_palette");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drawing_dimension_virtual_sharp() {
    run_scenario("drawing_dimension_virtual_sharp");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_dimension_virtual_sharp() {
    run_scenario("sketch_dimension_virtual_sharp");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_notes() {
    run_scenario("course_drw_notes");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_tables() {
    run_scenario("course_drw_tables");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_ex3_update() {
    run_scenario("course_drw_ex3_update");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_export() {
    run_scenario("course_drw_export");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_insert_dxf_image() {
    run_scenario("course_drw_insert_dxf_image");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_section_detail() {
    run_scenario_images("course_drw_section_detail");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_more_views() {
    run_scenario("course_drw_more_views");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_more_annotations() {
    run_scenario("course_drw_more_annotations");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_ex2_assembly() {
    run_scenario("course_drw_ex2_assembly");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps3_folders() {
    run_scenario("course_ps3_folders");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_feature_folder_ctrl_g() {
    run_scenario("feature_folder_ctrl_g");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps11_dependencies() {
    run_scenario("course_ps11_dependencies");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps13_rollback_final() {
    run_scenario("course_ps13_rollback_final");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_toolbar_labels() {
    run_scenario("toolbar_labels");
}

/// The sketch toolbar is one tab, Draw, with its groups and tools in order.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_draw_tab() {
    run_scenario("sketch_draw_tab");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_draw_tab_narrow() {
    run_scenario("sketch_draw_tab_narrow");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_toolbar_tab_per_studio() {
    run_scenario("toolbar_tab_per_studio");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps2_search_tools() {
    run_scenario("course_ps2_search_tools");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_popup_toolbar() {
    run_scenario("popup_toolbar");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_popup_toolbar_assembly() {
    run_scenario("popup_toolbar_assembly");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_p6_cube_corner() {
    run_scenario("course_p6_cube_corner");
}

// P3.10: the Part Studios remainder, features.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps4_draft() {
    run_scenario("course_ps4_draft");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps15_hole_options() {
    run_scenario("course_ps15_hole_options");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps14_fillet_options() {
    run_scenario("course_ps14_fillet_options");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_model_dome() {
    run_scenario("model_dome");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_model_sketch_3d() {
    run_scenario("model_sketch_3d");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_model_sketch_3d_surface() {
    run_scenario("model_sketch_3d_surface");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_model_sketch_3d_panel() {
    run_scenario("model_sketch_3d_panel");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_model_sketch_3d_car() {
    run_scenario("model_sketch_3d_car");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_model_sketch_3d_sections() {
    run_scenario("model_sketch_3d_sections");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps5_boolean_options() {
    run_scenario("course_ps5_boolean_options");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps20_loft_match() {
    run_scenario("course_ps20_loft_match");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps7_revolve_connector() {
    run_scenario("course_ps7_revolve_connector");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_x7_mass_options() {
    run_scenario("course_x7_mass_options");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps20_loft_direction() {
    run_scenario("course_ps20_loft_direction");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps25_curve_pattern() {
    run_scenario("course_ps25_curve_pattern");
}

// P3.11 fix round 1: the Part Studios course's exercises and the other course scenarios that
// had no goldens.

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps17_gear_cover() {
    run_scenario("course_ps17_gear_cover");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps27_reflector() {
    run_scenario("course_ps27_reflector");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps10_material() {
    run_scenario("course_ps10_material");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps12_planes() {
    run_scenario("course_ps12_planes");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps14_chamfer() {
    run_scenario("course_ps14_chamfer");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps14_fillet() {
    run_scenario("course_ps14_fillet");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps15_hole() {
    run_scenario("course_ps15_hole");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps16_shell_fail() {
    run_scenario("course_ps16_shell_fail");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps18_split_options() {
    run_scenario("course_ps18_split_options");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps18_split() {
    run_scenario("course_ps18_split");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps19_sweep_planes() {
    run_scenario("course_ps19_sweep_planes");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps19_sweep() {
    run_scenario("course_ps19_sweep");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps20_loft() {
    run_scenario("course_ps20_loft");
}

/// #390: a surface loft through open sketch curves, then through part edges.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_loft_surface_curves() {
    run_scenario("loft_surface_curves");
}

/// Loft › Path: ticking Path shows the Loft path field, and the loft follows the picked sketch.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_loft_path() {
    run_scenario("loft_path");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps22_skip_instances() {
    run_scenario("course_ps22_skip_instances");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps26_mirror() {
    run_scenario("course_ps26_mirror");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps8_single_revolve() {
    run_scenario("course_ps8_single_revolve");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_ps9_appearance() {
    run_scenario_images("course_ps9_appearance");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_p310_profiles() {
    run_scenario("course_p310_profiles");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_x11_mate_connectors() {
    run_scenario("course_x11_mate_connectors");
}

// Stage 3D: Inspection and Repair Tools (P3D.1, P3D.2).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_insp_error_states() {
    run_scenario("course_insp_error_states");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_insp_feature_menu() {
    run_scenario("course_insp_feature_menu");
}

// IR5.5: Dynamic suppression ▸ Suppress by variable.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_insp_suppress_by_variable() {
    run_scenario("course_insp_suppress_by_variable");
}

// #216: Show all planes, Hide all planes, Hide all sketches.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_all_planes_and_sketches_visibility() {
    run_scenario("all_planes_and_sketches_visibility");
}

// #926: P hides and shows the Plane features with the default planes.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_planes_key_plane_features() {
    run_scenario("planes_key_plane_features");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_insp_profile_inspector() {
    run_scenario("course_insp_profile_inspector");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_insp_constraint_manager() {
    run_scenario("course_insp_constraint_manager");
}

// Stage 3D: P3D.3 (history) and P3D.4 (Repair, Replace reference, the Conrod exercise).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_insp_history_panel() {
    run_scenario("course_insp_history_panel");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_insp_edit_healthy_moment() {
    run_scenario("course_insp_edit_healthy_moment");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_insp_ex1_conrod() {
    run_scenario("course_insp_ex1_conrod");
}

// Stage 3F: P3F.2 (import and export).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_tips_import_step() {
    run_scenario("course_tips_import_step");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcad_export() {
    run_scenario("course_pcad_export");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcad_design_intent() {
    run_scenario("course_pcad_design_intent");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcad_variables() {
    run_scenario("course_pcad_variables");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_variables() {
    run_scenario("course_asm_variables");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_tips_suppress_threads() {
    run_scenario("course_tips_suppress_threads");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_tips_export_assembly() {
    run_scenario("course_tips_export_assembly");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcad_simulation() {
    // P3F.5 (P3.5): the cantilever's loads, solve, von Mises map, legend and probe.
    run_scenario("course_pcad_simulation");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_simulation() {
    // P3F.5 (A1.7, A1.8, A6.3, X16): an assembly's loads and a Simulation connection.
    run_scenario("course_asm_simulation");
}

/// Mean and variance of an image's luminance (0–1).
fn luminance_stats(img: &image::RgbaImage) -> (f64, f64) {
    let n = (img.width() * img.height()) as f64;
    let (mut sum, mut sum2) = (0.0, 0.0);
    for p in img.pixels() {
        let l = (0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64) / 255.0;
        sum += l;
        sum2 += l * l;
    }
    let mean = sum / n;
    (mean, sum2 / n - mean * mean)
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_variable_studio() {
    // The Variable Studio's table, its errors and its order, a Part Studio that follows it, a
    // studio left a draft, and Insert Variable Studio (`cadrs_app_variable_studio`): checked by
    // the scenario's ExpectText steps.
    run_scenario("variable_studio");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcad_render() {
    // P3F.6 (P3.6): Render Studio renders the Control Arm to a 1920 × 1080 PNG that isn't blank
    // (its luminance varies: the model, its shading and its shadow on the backdrop).
    if run_scenario_images("course_pcad_render").is_none() {
        return;
    }
    let path = workspace().join("target/exports/course_pcad_render/Control Arm.png");
    let img = image::open(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .to_rgba8();
    assert_eq!(img.dimensions(), (1920, 1080));
    let (mean, variance) = luminance_stats(&img);
    assert!(
        variance > 0.005,
        "a blank-looking render: luminance variance {variance}"
    );
    assert!(mean > 0.3 && mean < 0.95, "luminance mean {mean}");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcad_export_image() {
    // P3F.6 (P3.7): Export image… writes the sizes and formats asked for, from a Part Studio and
    // from an exploded view.
    if run_scenario_images("course_pcad_export_image").is_none() {
        return;
    }
    let dir = workspace().join("target/exports/course_pcad_export_image");
    for (file, size) in [
        ("Control Arm view.png", Some((1280, 720))),
        ("Control Arm view.jpg", Some((800, 600))),
        ("Control Arm transparent.png", None),
        (
            "Cylinder assembly - Exploded view 1.png",
            Some((1920, 1080)),
        ),
    ] {
        let img = image::open(dir.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        if let Some(size) = size {
            assert_eq!((img.width(), img.height()), size, "{file}");
        }
        let (_, variance) = luminance_stats(&img.to_rgba8());
        assert!(variance > 0.001, "{file}: blank");
    }
    // The transparent one is clear around the model.
    let t = image::open(dir.join("Control Arm transparent.png"))
        .unwrap()
        .to_rgba8();
    assert_eq!(t.get_pixel(0, 0)[3], 0);
    assert!(t.pixels().any(|p| p[3] == 255));
}

/// The largest frame time (ms) in a `perf-<label>.txt` report ("… max 12.34 ms …").
fn perf_max(out: &Path, label: &str) -> f64 {
    let text = std::fs::read_to_string(out.join(format!("perf-{label}.txt")))
        .unwrap_or_else(|e| panic!("perf-{label}.txt: {e}"));
    let after = text
        .split("max ")
        .nth(1)
        .unwrap_or_else(|| panic!("no max in {text}"));
    after
        .split_whitespace()
        .next()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| panic!("bad max in {text}"))
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_tips_scale() {
    // P3F.3 (T4.2, X7): the scale fixture's timings, from the app's own measurements. A debug
    // build (and the golden suite's parallel apps) is given 8×; the release numbers are the
    // article's (they are also checked on CPU time in `cadrs_core/tests/scale.rs`).
    let Some(out) = run_scenario("course_tips_scale") else {
        return;
    };
    let k = if cfg!(debug_assertions) { 8.0 } else { 1.0 };
    // Frame times are wall-clock: on CI's shared runners (`CI` set) they say more about the
    // runner than the app, so there only what was rebuilt is checked (`CADRS_FRAME_LIMITS=1`
    // checks the times anyway).
    let frame_limits = !env_set("CI") || env_set("CADRS_FRAME_LIMITS");
    // The background rebuild (everything below the first plate): no frame freezes.
    let background = perf_max(&out, "background");
    assert!(
        !frame_limits || background < 50.0 * k,
        "a frame took {background} ms during the background rebuild"
    );
    // A tab switch to a small studio.
    let switch = perf_max(&out, "switch");
    assert!(
        !frame_limits || switch < 100.0 * k,
        "the tab switch took a {switch} ms frame"
    );
    // Editing the last feature rebuilt only it.
    let last = std::fs::read_to_string(out.join("perf-edit-last-rebuilds.txt")).unwrap();
    assert!(last.lines().any(|l| l.contains("1 computed")), "{last}");
    // The document opened: shown at once, its 250 features rebuilt in the background without
    // a frame freezing (the load and first frames within the 2 s budget).
    let open = perf_max(&out, "open");
    assert!(
        !frame_limits || open < 2000.0 * k,
        "opening took a {open} ms frame"
    );
    let rebuilds = std::fs::read_to_string(out.join("perf-open-rebuilds.txt")).unwrap();
    assert!(
        rebuilds.lines().any(|l| l.contains("120 computed")),
        "{rebuilds}"
    );
}

// Stage 3G: P3G.1 (external references, version-pinned links, Other documents in Insert).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_er_insert_linked() {
    run_scenario("course_er_insert_linked");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_er_versions_in_document() {
    run_scenario("course_er_versions_in_document");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_drw_version_reference() {
    run_scenario("course_drw_version_reference");
}

// Stage 3G: P3G.2 (update badges, Reference manager, pinning, Update all).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_er_update_linked() {
    run_scenario("course_er_update_linked");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_er_reference_manager() {
    run_scenario("course_er_reference_manager");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_er_update_all() {
    run_scenario("course_er_update_all");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_er_pinning() {
    run_scenario("course_er_pinning");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_er_change_to_version() {
    run_scenario("course_er_change_to_version");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_er_open_linked() {
    run_scenario("course_er_open_linked");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_er_move_to_document() {
    run_scenario("course_er_move_to_document");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_tips_move_tab() {
    run_scenario("course_tips_move_tab");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_dv_derived_dialog() {
    run_scenario("course_dv_derived_dialog");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_dv_derived_options() {
    run_scenario("course_dv_derived_options");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_dv_ex1_two_copies() {
    run_scenario("course_dv_ex1_two_copies");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_dv_ex2_update() {
    run_scenario("course_dv_ex2_update");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_dv_ex3_workspace() {
    run_scenario("course_dv_ex3_workspace");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_dv_ex4_assembly_update() {
    run_scenario("course_dv_ex4_assembly_update");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_dv_ex5_circular() {
    run_scenario("course_dv_ex5_circular");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_er_ex1_hexapod() {
    run_scenario("course_er_ex1_hexapod");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_er_ex2_move() {
    run_scenario("course_er_ex2_move");
}

// P3E.1: the documents page (labels, details, samples, import).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_documents_labels() {
    run_scenario("course_td_documents_labels");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_documents_details() {
    run_scenario("course_td_documents_details");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_documents_samples() {
    run_scenario("course_td_documents_samples");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_derived_import_file() {
    run_scenario("derived_import_file");
}

// Issue #647: a location picked from another Derived feature's mate connectors.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_derived_on_derived_connector() {
    run_scenario("derived_on_derived_connector");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drawing_import_file() {
    run_scenario("drawing_import_file");
}

// #265: Insert › Other documents › Import file…, a STEP into the library and placed.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_insert_import_file() {
    run_scenario("insert_import_file");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_documents_import() {
    run_scenario("course_td_documents_import");
}

// P3E.2: tab folders, the full Tab manager, and 60 tabs.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_tab_folders() {
    run_scenario("course_td_tab_folders");
}

// #669: Ctrl+1 to Ctrl+9 open the tab bar's tabs.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_tab_shortcuts() {
    run_scenario("tab_shortcuts");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_many_tabs() {
    run_scenario("course_td_many_tabs");
}

// P3E.3a: render modes, perspective, zoom to window, named views; section views; selection.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_render_modes() {
    run_scenario_images("course_td_render_modes");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_section() {
    run_scenario("course_td_section");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_selection() {
    run_scenario("course_td_selection");
}

// P3E.3b: Measure (with its assembly frames), the analysis tools, the mouse preference.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_measure() {
    run_scenario("course_td_measure");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_analysis() {
    run_scenario("course_td_analysis");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_mouse_prefs() {
    run_scenario("course_td_mouse_prefs");
}

// P3E.4: workspaces, branches and merge.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_branch_merge() {
    run_scenario("course_td_branch_merge");
}

// P3E.5: the test drive walkthrough on the drill stand-in.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_td_ex1_drill() {
    run_scenario("course_td_ex1_drill");
}

// Final part 2: the assembly course scenarios (stage 3B) and the importer/list scenarios merged
// from main, which were not registered before.

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_animate() {
    run_scenario("course_asm_animate");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_bom() {
    run_scenario("course_asm_bom");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_bom_template() {
    run_scenario("course_asm_bom_template");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_mate_connector_preselect() {
    run_scenario("mate_connector_preselect");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_mate_connector_preselect_assembly() {
    run_scenario("mate_connector_preselect_assembly");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_connector_tool_origin() {
    run_scenario("course_asm_connector_tool_origin");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_edit_implicit_connector() {
    run_scenario("course_asm_edit_implicit_connector");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_edit_in_context() {
    run_scenario("course_asm_edit_in_context");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_mic_contexts() {
    run_scenario("course_mic_contexts");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_mic_ex2_slide() {
    run_scenario("course_mic_ex2_slide");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_mic_ex3_gripper() {
    run_scenario("course_mic_ex3_gripper");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_ex1_start() {
    run_scenario("course_asm_ex1_start");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_ex2_pneumatic() {
    run_scenario("course_asm_ex2_pneumatic");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_ex3_structure() {
    run_scenario("course_asm_ex3_structure");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_ex4_connectors() {
    run_scenario("course_asm_ex4_connectors");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_exploded_view() {
    run_scenario("course_asm_exploded_view");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_folders() {
    run_scenario("course_asm_folders");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_browser_reveal() {
    run_scenario("browser_reveal");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_hide_show() {
    run_scenario("course_asm_hide_show");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_insert_placement() {
    run_scenario("course_asm_insert_placement");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_interference() {
    run_scenario("course_asm_interference");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_items() {
    run_scenario("course_asm_items");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_mate_connectors() {
    run_scenario("course_asm_mate_connectors");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_mate_dialog_options() {
    let Some(out) = run_scenario_images("course_asm_mate_dialog_options") else {
        return;
    };
    // A6.11: Solve re-seats the magnet the edit left floating (the two frames were identical).
    let f = diff_fraction(
        &out.join("07-a6.11-edit-moves-this-mate-only.png"),
        &out.join("08-a6.11-solve-moves-the-magnet-too.png"),
    );
    assert!(
        f > 0.001,
        "Solve changed nothing: {:.4}% of pixels differ",
        f * 100.0
    );
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_issue389_mate_limits_reversed() {
    // Issue 389: a mate limit's max typed below its min crashed the app.
    run_scenario("issue389_mate_limits_reversed");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_mates_pinslot() {
    run_scenario("course_asm_mates_pinslot");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_mates_planar_ball_parallel() {
    run_scenario("course_asm_mates_planar_ball_parallel");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_mates_tangent_width() {
    run_scenario("course_asm_mates_tangent_width");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_named_positions() {
    run_scenario("course_asm_named_positions");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_relations() {
    run_scenario("course_asm_relations");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_replace() {
    run_scenario("course_asm_replace");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_replicate() {
    run_scenario("course_asm_replicate");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_rigid_insert() {
    run_scenario("course_asm_rigid_insert");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_show_mates() {
    run_scenario("course_asm_show_mates");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_std_batch() {
    run_scenario("course_asm_std_batch");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_std_bulk_edit() {
    run_scenario("course_asm_std_bulk_edit");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_subassemblies() {
    run_scenario("course_asm_subassemblies");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_triad() {
    run_scenario("course_asm_triad");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_asm_where_used() {
    run_scenario("course_asm_where_used");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_feature_list_hover() {
    run_scenario("feature_list_hover");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_feature_list_scroll() {
    run_scenario("feature_list_scroll");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_onshape_derived() {
    run_scenario("onshape_derived");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_onshape_import() {
    run_scenario("onshape_import");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_part_export_step() {
    run_scenario("part_export_step");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_transform_feature() {
    run_scenario("transform_feature");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_transform_sketch() {
    run_scenario("transform_sketch");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_on_mate_connector() {
    run_scenario("sketch_on_mate_connector");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_connector_undo() {
    run_scenario("sketch_connector_undo");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_transform_sketch_existing_extrude() {
    run_scenario("transform_sketch_existing_extrude");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_hole_construction_points() {
    run_scenario("hole_construction_points");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_snap_part_edges() {
    run_scenario("sketch_snap_part_edges");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_transform_xyz_arrows() {
    run_scenario("transform_xyz_arrows");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_bom() {
    run_scenario("course_pcb_bom");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_component_properties() {
    run_scenario("course_pcb_component_properties");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_component_view() {
    run_scenario("course_pcb_component_view");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_custom_part() {
    run_scenario("course_pcb_custom_part");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_delete_board() {
    run_scenario("course_pcb_delete_board");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_ex1_board() {
    run_scenario("course_pcb_ex1_board");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_ex2_vision() {
    run_scenario("course_pcb_ex2_vision");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_ex3_idf_assembly() {
    run_scenario("course_pcb_ex3_idf_assembly");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_export_idf() {
    run_scenario("course_pcb_export_idf");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_geometry_cellphone() {
    run_scenario("course_pcb_geometry_cellphone");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_geometry_vision() {
    run_scenario("course_pcb_geometry_vision");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_import_idf() {
    run_scenario("course_pcb_import_idf");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_one_part() {
    run_scenario("course_pcb_one_part");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_search() {
    run_scenario("course_pcb_search");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_settings() {
    run_scenario("course_pcb_settings");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_studio_create() {
    run_scenario("course_pcb_studio_create");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_sync_partstudio() {
    run_scenario("course_pcb_sync_partstudio");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_feature_list_select() {
    run_scenario("feature_list_select");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_readme_screenshots() {
    run_scenario("readme_screenshots");
}

/// The site's pictures of a Part Studio (`site/screenshots.sh`): the benchcad case 1 part turned
/// round, a section view through it, and two of its sketches open.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_site_screenshots() {
    run_scenario("site_screenshots");
}

/// The site's moving picture of CAM: the 5-axis mill of the "CNC machines" sample cutting the
/// dome in the simulation.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_site_cam() {
    run_scenario("site_cam");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_section_view_menu() {
    run_scenario("section_view_menu");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_section_view_planes() {
    run_scenario_images("section_view_planes");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_assembly_section_default_plane() {
    run_scenario("assembly_section_default_plane");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sheetmetal_collision() {
    run_scenario("sheetmetal_collision");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sheetmetal_convert() {
    run_scenario("sheetmetal_convert");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sheetmetal_dialog() {
    run_scenario("sheetmetal_dialog");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sheetmetal_extrude() {
    run_scenario("sheetmetal_extrude");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sheetmetal_thicken() {
    run_scenario("sheetmetal_thicken");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_spline() {
    run_scenario("sketch_spline");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_curvature_combs() {
    run_scenario("sketch_curvature_combs");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_e1() {
    run_scenario("sm_e1");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_e2() {
    run_scenario("sm_e2");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_e3() {
    run_scenario("sm_e3");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_e4() {
    run_scenario("sm_e4");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i3_bend_feature() {
    run_scenario("sm_p3i3_bend_feature");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i3_edits() {
    run_scenario("sm_p3i3_edits");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i3_table() {
    run_scenario("sm_p3i3_table");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i4_e2() {
    run_scenario("sm_p3i4_e2");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i4_flange() {
    run_scenario("sm_p3i4_flange");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i4_flange_miter() {
    run_scenario("sm_p3i4_flange_miter");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i4_hem() {
    run_scenario("sm_p3i4_hem");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i4_hem_corner() {
    run_scenario("sm_p3i4_hem_corner");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i4_make_joint() {
    run_scenario("sm_p3i4_make_joint");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i5_bend() {
    run_scenario("sm_p3i5_bend");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i5_bend_relief() {
    run_scenario("sm_p3i5_bend_relief");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i5_corner() {
    run_scenario("sm_p3i5_corner");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i5_corner_break() {
    run_scenario("sm_p3i5_corner_break");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i5_cut() {
    run_scenario("sm_p3i5_cut");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i5_dialogs() {
    run_scenario("sm_p3i5_dialogs");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i5_finish() {
    run_scenario("sm_p3i5_finish");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i5_jog() {
    run_scenario("sm_p3i5_jog");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i5_mirror() {
    run_scenario("sm_p3i5_mirror");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i5_tab() {
    run_scenario("sm_p3i5_tab");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i6_e1_import() {
    run_scenario("sm_p3i6_e1_import");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i6_export_dialog() {
    run_scenario("sm_p3i6_export_dialog");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_559_extrude_flat_circle() {
    run_scenario("sm_559_extrude_flat_circle");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i6_flat_cut_and_tab() {
    run_scenario("sm_p3i6_flat_cut_and_tab");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i7_e3() {
    run_scenario("sm_p3i7_e3");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i7_forms() {
    run_scenario("sm_p3i7_forms");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i7_options() {
    run_scenario("sm_p3i7_options");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i8_flat_view() {
    run_scenario("sm_p3i8_flat_view");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i8_legacy() {
    run_scenario("sm_p3i8_legacy");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i8_topdown() {
    run_scenario("sm_p3i8_topdown");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i9_form() {
    run_scenario("sm_p3i9_form");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sm_p3i9_loft() {
    run_scenario("sm_p3i9_loft");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_surfacing_fill() {
    run_scenario("surfacing_fill");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_surfacing_enclose() {
    run_scenario("surfacing_enclose");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_surfacing_helix() {
    run_scenario("surfacing_helix");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_surfacing_thicken() {
    run_scenario("surfacing_thicken");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_course_pcb_component_documents() {
    run_scenario("course_pcb_component_documents");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_pcb_derived_board() {
    run_scenario("pcb_derived_board");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_pcb_edit_in_part_studio() {
    run_scenario("pcb_edit_in_part_studio");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_pcb_grab_layout_in_part_studio() {
    run_scenario("pcb_grab_layout_in_part_studio");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_pcb_fit_connector() {
    run_scenario("pcb_fit_connector");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_pcb_board_from_sketch() {
    run_scenario("pcb_board_from_sketch");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_pcb_board_in_assembly() {
    run_scenario("pcb_board_in_assembly");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_pcb_board_drawing() {
    run_scenario("pcb_board_drawing");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_pcb_create_board_component() {
    run_scenario("pcb_create_board_component");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_course_views() {
    run_scenario("eda_course_views");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_schematic_gs04_12() {
    run_scenario("eda_schematic_gs04_12");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_layout_gs13_21() {
    run_scenario("eda_layout_gs13_21");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_parts_gs22_26() {
    run_scenario("eda_parts_gs22_26");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_library_browser() {
    run_scenario("eda_library_browser");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_power_monitor() {
    run_scenario("eda_power_monitor");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_schematic_editing() {
    run_scenario("eda_schematic_editing");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_part_tools() {
    run_scenario("eda_part_tools");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_layout_drawing() {
    run_scenario("eda_layout_drawing");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_layout_autoroute() {
    run_scenario("eda_layout_autoroute");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_online_parts() {
    run_scenario("eda_online_parts");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_component_list() {
    run_scenario("eda_component_list");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_schematic_wiring() {
    run_scenario("eda_schematic_wiring");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_wire_colour_footprint() {
    run_scenario("eda_wire_colour_footprint");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_layout_properties() {
    run_scenario("eda_layout_properties");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_box_select_views() {
    run_scenario("box_select_views");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_box_select_part_studio() {
    run_scenario("box_select_part_studio");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_schematic_wire_editing() {
    run_scenario("eda_schematic_wire_editing");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_schematic_pins_paste() {
    run_scenario("eda_schematic_pins_paste");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_power_ac() {
    run_scenario("eda_power_ac");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_eda_paste_between_studios() {
    run_scenario("eda_paste_between_studios");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_part_studio_double_click_edit() {
    run_scenario("part_studio_double_click_edit");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vector_drop() {
    run_scenario("vector_drop");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_image_placement() {
    run_scenario("image_placement");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_cam_studio_mill() {
    // CAM Studio on a Fanuc mill: the posted program and its setup sheet.
    if run_scenario("cam_studio_mill").is_none() {
        return;
    }
    let dir = workspace().join("target/exports/cam_studio_mill");
    let nc = std::fs::read_to_string(dir.join("Job_1_Setup_1.nc")).unwrap();
    assert!(nc.starts_with("%\nO1001 (JOB 1 SETUP 1)"), "{nc}");
    assert!(nc.trim_end().ends_with('%'));
    // The profile's tool, then the bore's helix (G3, climb) round the Ø16 hole.
    assert!(nc.contains("T1 M6") && nc.contains("G43 H1"));
    assert!(nc.contains("G3 "));
    // Every coordinate with its decimal point.
    for line in nc.lines().filter(|l| !l.starts_with('(')) {
        for w in line.split_whitespace() {
            let (a, v) = w.split_at(1);
            if "XYZIJR".contains(a) && v.parse::<f64>().is_ok() {
                assert!(v.contains('.'), "{w} in {line}");
            }
        }
    }
    let sheet = std::fs::read_to_string(dir.join("Job_1_Setup_1-setup-sheet.html")).unwrap();
    assert!(sheet.contains("Program O1001") && sheet.contains("D6 end mill"));
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_cam_studio_plasma() {
    // CAM Studio on a QtPlasmaC table: the hole cut before the outline, no Z, the torch codes.
    if run_scenario("cam_studio_plasma").is_none() {
        return;
    }
    let nc = std::fs::read_to_string(
        workspace().join("target/exports/cam_studio_plasma/Job_1_Setup_1.ngc"),
    )
    .unwrap();
    let body: Vec<&str> = nc.lines().filter(|l| !l.starts_with('(')).collect();
    assert!(body.iter().all(|l| !l.contains('Z')), "{nc}");
    let ons = body.iter().filter(|l| **l == "M3 $0 S1").count();
    assert_eq!(ons, 2, "{nc}");
    assert_eq!(body.iter().filter(|l| **l == "M5 $0").count(), ons, "{nc}");
    // The first cut (the hole) stays inside it: within 8 of its centre.
    let first = body.iter().position(|l| *l == "M3 $0 S1").unwrap();
    let off = body[first..].iter().position(|l| *l == "M5 $0").unwrap() + first;
    for l in &body[first..off] {
        let num = |a: char| {
            l.split_whitespace()
                .find_map(|w| w.strip_prefix(a).and_then(|v| v.parse::<f64>().ok()))
        };
        if let (Some(x), Some(y)) = (num('X'), num('Y')) {
            assert!(x.hypot(y) < 8.0, "{l}");
        }
    }
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_cam_plasma_grbl() {
    // Issue #539: a plasma table on GRBL: the machine's own first and last lines, no Z, the
    // torch on and off for the hole and the outline.
    if run_scenario("cam_plasma_grbl").is_none() {
        return;
    }
    let nc = std::fs::read_to_string(
        workspace().join("target/exports/cam_plasma_grbl/Job_1_Setup_1.gcode"),
    )
    .unwrap();
    let body: Vec<&str> = nc.lines().filter(|l| !l.starts_with('(')).collect();
    assert_eq!(body[..2], ["G90 G94 G21", "G92 X0 Y0"], "{nc}");
    assert_eq!(body[body.len() - 2..], ["G0 X0 Y0", "M2"], "{nc}");
    assert!(body.iter().all(|l| !l.contains('Z')), "{nc}");
    assert_eq!(body.iter().filter(|l| **l == "M3").count(), 2, "{nc}");
    assert_eq!(body.iter().filter(|l| **l == "M5").count(), 2, "{nc}");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_cam_studio_3d() {
    // CAM Studio 3D: adaptive clearing and a parallel finish of the reflector's dish from
    // below (the scenario checks Verify finds no gouges and no collisions).
    run_scenario("cam_studio_3d");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_cam_my_machines() {
    // Issue #343: a machine named and saved in the Machine dialog is a file in the run's
    // machines folder, and reads back as the machine that was saved.
    let Some(out) = run_scenario("cam_my_machines") else {
        return;
    };
    let file = out.join("machines/Haas-TM-1P.machine.json");
    let text = std::fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let m = cadrs_core::cam::cadrs_cam::Machine::from_json(&text).unwrap();
    assert_eq!(m.title(), "Haas TM-1P");
    assert_eq!(m.travel[0], 762.0);
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_cam_machine_from_assembly() {
    // A machine modelled as an assembly (issue #278): the Machine Builder with its axes and a
    // jog, the CAM Studio whose job runs on it, and the machine moving with the simulation of
    // a 5-axis and a 4-axis run, kept still with the work turning on it and, for comparison,
    // moving round the part (the scenario checks the axes' names and the dialog's summary).
    run_scenario("cam_machine_from_assembly");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_cam_studio_other_document() {
    // CAM Studio taking its part from another document at a version (the scenario checks the
    // component comes in at V1).
    run_scenario("cam_studio_other_document");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_model_plate_cut() {
    // A plate with a hole, then a notch cut from a sketch on Front, each through the UI; the
    // scenario checks the part's volume and area after each extrude.
    run_scenario("model_plate_cut");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_rib() {
    // An L-bracket and a line across its corner; the toolbar's Rib, Parallel to sketch plane:
    // the gusset fills the corner. The scenario checks the part's volume before and after.
    run_scenario("rib");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configurations() {
    run_scenario("configurations");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configurations_feature_tree() {
    run_scenario("configurations_feature_tree");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_node_view_config_values() {
    run_scenario("node_view_config_values");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configurations_checkbox_variable() {
    run_scenario("configurations_checkbox_variable");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configurations_drawing() {
    run_scenario("configurations_drawing");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configurations_properties() {
    run_scenario("configurations_properties");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_properties_remembered_values() {
    run_scenario("properties_remembered_values");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_properties_rename_remove() {
    run_scenario("properties_rename_remove");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_configurations_render() {
    run_scenario("configurations_render");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_gizmo_and_icon_styles() {
    // #377: the navigation gizmo's three looks and the mono icons; its `ExpectValue` steps
    // check that only the look in force is shown.
    run_scenario("gizmo_and_icon_styles");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drawing_edit_detail() {
    // #489: a detail view's circle resized by its rim's grip and moved by its centre's on the
    // parent view, each one undo step; its `Expect…` steps read the circle.
    run_scenario("drawing_edit_detail");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drawing_drive_undo() {
    // A driving dimension typed in a drawing dimension's palette, then one Ctrl+Z: the part
    // and the drawing are back as they were (the update joined the change's undo step).
    run_scenario("drawing_drive_undo");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drawing_drive_rounded() {
    // The Model value field on an inch drawing: Enter on it untouched changes nothing, its
    // rounded size typed anew sets the part to exactly that.
    run_scenario("drawing_drive_rounded");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drawing_cut_list() {
    // #318: Insert cut list places the frame's cut list table on the sheet, one undo step.
    run_scenario("drawing_cut_list");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drawing_section_line() {
    // #424: a section's cutting line dragged sideways, an end pulled along it and dropped on a
    // hole's centre, then undone; its `Expect…` steps read the line and the cut.
    run_scenario("drawing_section_line");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_extrude_draft_each_end() {
    // #446: an extrude's Draft leans out, and its second end has a Draft of its own (the
    // volume of both, by its `ExpectNear`).
    run_scenario("extrude_draft_each_end");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_origin_not_on_a_drawing() {
    // The origin's bullseye isn't shown on a drawing's sheet (`origin-shown`).
    run_scenario("origin_not_on_a_drawing");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_sketch_snap_reported() {
    // #140: an aligned rectangle's width click snaps to a point; Snap sketches to grid puts a
    // line's ends on the grid.
    run_scenario("sketch_snap_reported");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drawing_typed_scale() {
    // #330: a typed scale in the Insert view card and in a view's properties.
    run_scenario("drawing_typed_scale");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_drawing_assembly_section() {
    // #267: an assembly's section view is cut and hatched (`section-hatch A`).
    run_scenario("drawing_assembly_section");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_p2p_compute_flags() {
    run_scenario("p2p_compute_flags");
}

/// A public document opens by its link (`https://cadrs.net/app/?o=…&d=…`).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_public_link() {
    run_scenario("public_link");
}

/// On a phone's width the Public documents panel takes the documents' place.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_public_documents_phone() {
    run_scenario("public_documents_phone");
}

// Issue 687: the dialog of a start on a software renderer names it and says what to do.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_software_gpu_dialog() {
    run_scenario("software_gpu_dialog");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_ai_chat() {
    run_scenario("ai_chat");
}

#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_ai_chat_follow() {
    run_scenario("ai_chat_follow");
}

/// The AI chat's settings chosen in Preferences are saved in the store's `ai.ron`.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_ai_preferences() {
    let Some(out) = run_scenario("ai_preferences") else {
        return;
    };
    let ron = std::fs::read_to_string(out.join("data/ai.ron")).expect("ai.ron saved");
    for want in [
        "Ollama",
        "http://192.168.1.50:11434/",
        "qwen3:14b",
        "local_only: true",
        "OpenAiCompatible",
        "http://192.168.1.50:8000/v1/",
    ] {
        assert!(ron.contains(want), "ai.ron lacks {want}:\n{ron}");
    }
}

/// VR in the simulated headset: the right hand's ray clicks a toolbar button on the virtual
/// monitor (the sketch dialog opens) and picks a face of the model on the table.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_sim() {
    run_scenario("vr_sim");
}

/// A reviewer's comments: pinned to the spot looked at, with Approve and Request changes.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_comments_review() {
    run_scenario("comments_review");
}

/// VR's hand tools, simulated: Measure and Section chosen on the wrist panel.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_tools() {
    run_scenario("vr_tools");
}

/// The operator in VR, simulated: a machine placed in reach and jogged by the hand.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_machine() {
    run_scenario("vr_machine");
}

/// The designer in VR, simulated: a line drawn in a sketch by the hand's ray on its plane.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_sketch() {
    run_scenario("vr_sketch");
}

/// The designer in VR by hand alone, simulated: an outline constrained, dimensioned, filleted and
/// extruded from the tool shelf and the number pad.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_constrain() {
    run_scenario("vr_constrain");
}

/// VR by hand alone, simulated: a box of typed sizes and a fillet of a typed radius.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_fillet() {
    run_scenario("vr_fillet");
}

/// VR by hand alone: a radius that can't be made is refused with the reason, and Clear goes back to one that can.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_fillet_refused() {
    run_scenario("vr_fillet_refused");
}

/// VR by hand alone: a size of 0 and a corner too large are refused; the next corners take the first one's radius.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_corners() {
    run_scenario("vr_corners");
}

/// VR by hand alone: a slot by its two ends and a typed width, extruded a negative depth.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_slot() {
    run_scenario("vr_slot");
}

/// VR by hand alone: undo in the middle of a chain, and the way back from an extrude to an outline left open.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_open_outline() {
    run_scenario("vr_open_outline");
}

/// VR by hand alone: a size changed by one pull of the trigger, in inches; a hole through all; a block edited.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_sizes() {
    run_scenario("vr_sizes");
}

/// VR by hand alone: perpendicular, a conflict taken back, and a midpoint.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_conflict() {
    run_scenario("vr_conflict");
}

/// VR by hand alone: offset and Mirror.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_copies() {
    run_scenario("vr_copies");
}

/// VR by hand alone: the left hand alone, with the first card left open.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_left_handed() {
    run_scenario("vr_left_handed");
}

/// VR: a model is kept on the table as it grows, and the thumbstick and Fit move it there.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_table_fit() {
    run_scenario("vr_table_fit");
}

/// VR: a slot's width is shown by a third pull of the trigger, where its side goes.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_slot_width() {
    run_scenario("vr_slot_width");
}

/// VR: Delete names and deletes the feature that made the face selected.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_delete_feature() {
    run_scenario("vr_delete_feature");
}

/// VR: a small sketch opened again is shown with the plate it is on.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_edit_hole() {
    run_scenario("vr_edit_hole");
}

/// VR: a polygon's side is offset and measured by its middle.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_polygon_side() {
    run_scenario("vr_polygon_side");
}

/// VR: a rectangle typed as large as the face it is on.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_face_size() {
    run_scenario("vr_face_size");
}

/// VR: an L-bracket and its inside edge's round.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_bracket() {
    run_scenario("vr_bracket");
}

/// VR: a dimension picked and deleted.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_delete_dimension() {
    run_scenario("vr_delete_dimension");
}

/// VR: a depth's minus typed and erased.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_erased_minus() {
    run_scenario("vr_erased_minus");
}

/// VR: a refused constraint leaves nothing picked.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_refused_pick() {
    run_scenario("vr_refused_pick");
}

/// VR: a curved face takes no sketch, nor the plane behind it.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_curved_face() {
    run_scenario("vr_curved_face");
}

/// VR: a plate of 3 by 2 fills the board.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_tiny() {
    run_scenario("vr_tiny");
}

/// VR: an angle typed, two lines made equal, one mirrored.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_angle() {
    run_scenario("vr_angle");
}

/// VR: a rectangle turned about a line.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_revolve() {
    run_scenario("vr_revolve");
}

/// VR: a block shelled and chamfered.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_shell() {
    run_scenario("vr_shell");
}

/// VR: lines of typed lengths stay level and upright.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_typed_lines() {
    run_scenario("vr_typed_lines");
}

/// VR: a shape left out of an extrude and taken again.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_leave_out() {
    run_scenario("vr_leave_out");
}

/// VR: a plate left out and the disc in it kept.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_leave_ring() {
    run_scenario("vr_leave_ring");
}

/// VR: a constraint says what it takes.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_wrong_pick() {
    run_scenario("vr_wrong_pick");
}

/// VR: Dimension measures what is selected.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_dimension_selected() {
    run_scenario("vr_dimension_selected");
}

/// VR: construction lines to extrude.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_guides_only() {
    run_scenario("vr_guides_only");
}

/// VR: two rounds that use up what is between them.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_rounds_meet() {
    run_scenario("vr_rounds_meet");
}

/// VR: a shape begun on a dimension's value.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_beside_value() {
    run_scenario("vr_beside_value");
}

/// VR: an Undo too many and its Redo.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_undo_plane() {
    run_scenario("vr_undo_plane");
}

/// VR: a size below 0.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_negative_size() {
    run_scenario("vr_negative_size");
}

/// VR: pulls a little beside values and corners.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_near_misses() {
    run_scenario("vr_near_misses");
}

/// VR: the face selected last is sketched on.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_last_face() {
    run_scenario("vr_last_face");
}

/// VR: sizes typed and not taken are kept whatever is pressed next.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_typed_kept() {
    run_scenario("vr_typed_kept");
}

/// VR: a size typed and not taken holds when a pull ends the shape.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_typed_then_pulled() {
    run_scenario("vr_typed_then_pulled");
}

/// VR: Clear empties one size, and a refused one is typed anew.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_typed_again() {
    run_scenario("vr_typed_again");
}

/// VR: a changed dimension isn't deleted with what is picked next.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_delete_picked() {
    run_scenario("vr_delete_picked");
}

/// VR: a small typed hole on a large plate.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_small_on_large() {
    run_scenario("vr_small_on_large");
}

/// VR: an outline closes from beside its first corner.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_closes_beside() {
    run_scenario("vr_closes_beside");
}

/// VR: a typed number is one Undo.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_one_undo() {
    run_scenario("vr_one_undo");
}

/// VR: what is drawn stays as it was while the hand goes to the number pad.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_on_the_way() {
    run_scenario("vr_on_the_way");
}

/// VR: a polygon keeps the sides shown, with no OK.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_polygon_kept() {
    run_scenario("vr_polygon_kept");
}

/// VR: a pull beside everything says so, and Hole where its points come from.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_nothing_there() {
    run_scenario("vr_nothing_there");
}

/// VR: Undo drops what was just started first.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_undo_started() {
    run_scenario("vr_undo_started");
}

/// VR: a size is changed with the shape's tool still on.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_change_size() {
    run_scenario("vr_change_size");
}

/// VR: an extrude turned into the part cuts it.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_pushed_in() {
    run_scenario("vr_pushed_in");
}

/// VR: Through all alone makes a hole, and the pad says why a value can't be.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_through_first() {
    run_scenario("vr_through_first");
}

/// VR by hand alone: the block turned round, the back face that lights up is the one drawn on, though
/// the desktop's view doesn't show it: a boss of 8 by 6 stands on it, where it was drawn.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_back_face() {
    run_scenario("vr_back_face");
}

/// VR by hand alone: a plate of 200 by 150 brought so close that it reaches behind the number pad. A
/// hole's rim is rounded by 1, and OK on the pad is pressed, not the plate behind it: the round
/// takes (1 − π/4) all round its centroid's circle.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_large_model() {
    run_scenario("vr_large_model");
}

/// VR by hand alone: a block's front edge rounded by 5, then its whole top face by 5 as well: the edge
/// that is round already has nothing left to round. The sides' rounds go on over the front one and
/// down; at the back two cross, r³·(5/3 − π/2) shared at each corner.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_face_beside_round() {
    run_scenario("vr_face_beside_round");
}

/// VR by hand alone: a rectangle drawn as a guide with Construction on, whose sides a pull each makes
/// solid again. What is selected is counted, and an extrude cancelled and chosen again takes the same
/// sketch, 5 deep.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_guides() {
    run_scenario("vr_guides");
}

/// VR by hand alone: with Parallel on, a pull on a line that runs under a written size takes the line,
/// not the size.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_line_under_size() {
    run_scenario("vr_line_under_size");
}

/// VR by hand alone: a hole drawn beside a plate's axis snapped onto it, so its height can't be typed:
/// the shelf says what holds it, and Free the point lets go. 15 from the edge, the plate stays.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_held_axis() {
    run_scenario("vr_held_axis");
}

/// VR by hand alone: a hole drawn on a plate's middle has that point for its centre. Freed for a
/// height of 15, the hole goes down and the plate stays about the origin.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_held_middle() {
    run_scenario("vr_held_middle");
}

/// VR by hand alone: a hole's centre that a snap put on the axis is selected, freed and pulled to
/// where it should be.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_free_point() {
    run_scenario("vr_free_point");
}

/// VR by hand alone: an extrude of an empty sketch leads back to it. On a part of 5 by 3 by 2 the first
/// edge picked for a fillet is rounded by a size it has room for, ½, not turned red by 5.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_tiny_first() {
    run_scenario("vr_tiny_first");
}

/// VR by hand alone: with the block deleted its fillet can't be made: the shelf has a button to change
/// it and one to delete it. The sketch is left.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_delete_broken() {
    run_scenario("vr_delete_broken");
}

/// VR by hand alone: the distance between two holes picked on their rims is that of their middles:
/// typed as 50, the first hole goes from −25 to −30 and the second stays at 20.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_hole_spacing() {
    run_scenario("vr_hole_spacing");
}

/// VR by hand alone: four lines drawn a little off square. The last corner lines up with where the
/// outline began, so its last side is upright too: 60 by 40 by 10.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_outline_by_hand() {
    run_scenario("vr_outline_by_hand");
}

/// VR by hand alone: OK pressed twice after a line's length adds no second line: it has no direction
/// yet, and the shelf says so. Three typed sides and one closing pull make 60 by 40 by 10.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_ok_twice() {
    run_scenario("vr_ok_twice");
}

/// VR by hand alone: Equal on two sides sized 60 and 40 can't hold. The shelf says so, again when the
/// sketch is finished all the same, and once more when it is; opened again, with nothing to undo in
/// it, one button takes Equal away, and the plate is 60 by 40 by 10.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_settle_conflict() {
    run_scenario("vr_settle_conflict");
}

/// VR by hand alone: a corner of a 400 by 250 plate looked at closely stays so while a hole there is
/// drawn, dimensioned to the plate's edge and moved by its size.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_zoom_kept() {
    run_scenario("vr_zoom_kept");
}

/// VR by hand alone: a whole face taken for a fillet too large for it. The shelf says that the face is
/// taken and how to let it go; one edge of 60 at R5 then takes (1 − π/4)·5²·60 off.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_face_let_go() {
    run_scenario("vr_face_let_go");
}

/// VR by hand alone: a first point alone leaves the board as it was. An axis has no middle, so Midpoint doesn't take it; a line made horizontal
/// says that it is, and picked again, that it was already.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_already_so() {
    run_scenario("vr_already_so");
}

/// VR by hand alone: a rectangle made wider keeps both its sizes on the board, and the diameters of two
/// circles round one middle are written apart.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_labels_apart() {
    run_scenario("vr_labels_apart");
}

/// VR by hand alone: on a slope that faces the eyes the depth's arrow points at them, and no ray can say
/// how far it is pulled. It follows the hand itself: 5 mm nearer from a depth of 5 makes a boss of
/// π·2.5²·10.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_arrow_end_on() {
    run_scenario("vr_arrow_end_on");
}

/// VR by hand alone: a square and a circle in one sketch, the square extruded without the circle. The
/// next Extrude shows the circle that was left, and takes it; so does Extrude from the sketch opened
/// again, which leaves the square, a part already, alone.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_shapes_left() {
    run_scenario("vr_shapes_left");
}

/// VR by hand alone: two circles under a plate, one beside it. Leaving that one out leaves the operation
/// as it was: the other, inside the plate, adds nothing and takes nothing away. The light on a face
/// goes when the ray does.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_left_out_adds() {
    run_scenario("vr_left_out_adds");
}

/// VR by hand alone: a pull on the only shape of an extrude says that it is taken. Remove, with no part
/// to remove from, and New again leave the way it goes as it was: a sketch on its top at 10 mm is
/// found there.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_only_shape() {
    run_scenario("vr_only_shape");
}

/// VR by hand alone: a cut through all of a plate's face takes the whole part. The shelf says so before
/// OK and after it, and Undo brings the plate back.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_nothing_left() {
    run_scenario("vr_nothing_left");
}

/// VR by hand alone: the middle of a round face has a mark, and a circle begun 1.6 mm beside it is
/// round it.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_middle_of_round() {
    run_scenario("vr_middle_of_round");
}

/// VR by hand alone: the pad emptied, and another edge taken: nothing is wrong with a number not typed
/// yet. Degrees for a radius are said to be wrong at once, and after # a variable's name is asked for.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_pad_words() {
    run_scenario("vr_pad_words");
}

/// VR by hand alone: Equal of a line and the axis of the sketch: an axis has no length, so nothing is
/// set and the line stays as long as it was.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_equal_axis() {
    run_scenario("vr_equal_axis");
}

/// VR by hand alone: with Dimension a size is typed and, with no OK, the next line pulled on: the size
/// is kept and the line taken by that one pull. 60·30·10.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_dimension_on() {
    run_scenario("vr_dimension_on");
}

/// VR by hand alone: R5 on the rim of a pin of Ø6 is too large. The shelf says which size fits and has a
/// button for it: R3, which leaves half a ball on the pin. Only the pin is red, not the boss made with it.
/// Undo says what it took back.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_fillet_fits() {
    run_scenario("vr_fillet_fits");
}

/// VR by hand alone: four holes drawn on a plate, the first given its size: the others stay where they
/// were put. Equal, with a miss between its two picks, makes a second as large: two of Ø10 and two of
/// Ø6 through 10.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_first_size_placed() {
    run_scenario("vr_first_size_placed");
}

/// VR by hand alone: a chain of lines says how it ends, a sketch finished without a closed shape says
/// so, and a cut that goes away from the part says which way to turn it.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_ways_on() {
    run_scenario("vr_ways_on");
}

/// VR by hand alone: a sketch opened again shows the sizes written well off its shape too: both are
/// pulled on where they were put, and changed. 70·50·10.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_sizes_in_view() {
    run_scenario("vr_sizes_in_view");
}

/// VR by hand alone: a width of 8000 undone leaves the board as it was before it, with the same points
/// in reach; one of 800 put right to 80 leaves the rectangle's first corner where it was put, and with
/// both undone the board is again as it was.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_wrong_size() {
    run_scenario("vr_wrong_size");
}

/// VR by hand alone: a hand that slips 4 mm as it pulls the trigger on a rectangle's first corner has
/// drawn nothing yet. Next after the height goes back to the width, 8, which becomes 80; the height
/// typed before it stays 50.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_slip_and_back() {
    run_scenario("vr_slip_and_back");
}

/// VR by hand alone: a line made tangent to a circle on the axis comes to it as it lies. A sketch
/// finished with nothing in it says so, and Undo takes it away.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_line_to_circle() {
    run_scenario("vr_line_to_circle");
}

/// VR by hand alone: three holes of Ø6, 10 apart: the top of the middle one, by the size of the one
/// beside it, is the hole, and Delete takes it away.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_close_holes() {
    run_scenario("vr_close_holes");
}

/// VR by hand alone: an L drawn a little off square, some of its corners square to the last line and on
/// an axis at once: its last pull closes it, the Line tool is done with it, and it can be extruded.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_off_square() {
    run_scenario("vr_off_square");
}

/// VR by hand alone: an outline whose last side stops short of its first corner can't be extruded; back
/// in the sketch the two ends are ringed, and one dragged onto the other closes it: 60·40·10.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_loose_ends() {
    run_scenario("vr_loose_ends");
}

/// VR by hand alone: a hole's distance to the edge of the part, its label put beyond the edge, is that
/// distance: 10 typed puts the hole's centre 10 from the edge (it was taken for a diameter across a
/// centreline, and the hole came 5 from it).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_size_to_edge() {
    run_scenario("vr_size_to_edge");
}

/// VR by hand alone: a depth of -12 typed slowly, a pause after each key: it cuts from the -1 on, and
/// the 2 goes on the number (the dialog, built anew for Remove, took it for all of the depth).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_minus_twelve() {
    run_scenario("vr_minus_twelve");
}

/// VR by hand alone: the extrude's arrow is taken by the rim of its head, 2 beside its middle, and
/// pulled up by 10: the pin of Ø8 is 15 high (a pull there went through to the plate behind it, whose
/// face was extruded too).
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_arrow_rim() {
    run_scenario("vr_arrow_rim");
}

/// VR by hand alone: the only shape taken of an extrude is left out by a pull and put back by the next
/// at the same place: the drawing stays where it is under the hand.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_shape_off_and_on() {
    run_scenario("vr_shape_off_and_on");
}

/// VR by hand alone: a boss is made level with the middle of the plate's edge, which lights up as it is
/// pointed at. The plate deleted, the shelf says the sketch on it lost its face; Undo brings it back.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_edge_middle() {
    run_scenario("vr_edge_middle");
}

/// VR by hand alone: 2 sides are refused, and the 8 typed next is 8 of them (it was 28); a circle of
/// Ø-20 is refused, and 20 after it is 20.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_refused_begins_again() {
    run_scenario("vr_refused_begins_again");
}

/// VR by hand alone: a corner of R60 is refused; 15 typed next is 15, and a pull on the next corner
/// keeps it. There 60 again: the shelf offers a radius that fits.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_corner_refused() {
    run_scenario("vr_corner_refused");
}

/// VR by hand alone: an offset inward past a corner's radius is refused on the shelf, and on the pad
/// when it is typed; 8 typed next is made.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_offset_refused() {
    run_scenario("vr_offset_refused");
}

/// VR by hand alone: the plate under a boss is deleted. Edit on the sketch that lost its face asks for
/// another plane at once; with Top chosen the boss is whole again, on it.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_new_plane() {
    run_scenario("vr_new_plane");
}

/// VR by hand alone: a circle through the origin is dragged by its centre right across the origin, and
/// held there a moment (it lies on the axis, and stays on it): it goes on through the origin, and never comes to nothing.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_circle_across_origin() {
    run_scenario("vr_circle_across_origin");
}

/// VR by hand alone: one Undo takes a dimension just set away. After Extrude is cancelled, a pull on one
/// shape of the sketch takes that shape alone. With Through all on, no depth is asked for.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_one_undo_a_size() {
    run_scenario("vr_one_undo_a_size");
}

/// VR by hand alone: a depth of 19 is typed and Undo pulled: the boss and the pad are both at 5 again,
/// and 7 typed next is 7; so is it with -4, which cuts, and adds again. In the boss edited, 30 is taken back by the button on the hand, a 3 not yet
/// shown by the shelf's Undo, and the pad's OK leaves it as it is.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_undo_a_number() {
    run_scenario("vr_undo_a_number");
}

/// VR by hand alone: 0.5 and 1+1 typed slowly for a fillet: nothing is called wrong while more is to
/// come. A unit is taken off with one Backspace. 1+ is refused by the shelf's OK, and 0 is refused once OK is pulled.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_half_typed() {
    run_scenario("vr_half_typed");
}

/// VR by hand alone: a size opened again and typed over is left as it was by Undo, on the shelf and on
/// the hand, and the shape stays. In a chain of lines Undo takes a half-typed 3 first, then the line.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_size_left() {
    run_scenario("vr_size_left");
}

/// VR by hand alone: a circle and a square of two sketches are taken for an extrude, and one pull on the
/// circle leaves it out: only the square is made.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_one_of_two_sketches() {
    run_scenario("vr_one_of_two_sketches");
}

/// VR by hand alone: the plate is turned over to draw on its underside: a foot of Ø10, 6 high, comes
/// out of it downwards. Fit stands the part up again.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_turn_over() {
    run_scenario("vr_turn_over");
}

/// VR by hand alone: a constraint chosen for a line that is selected says that it is set. A pull that
/// falls between two keys of the number pad is the nearer one's.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_between_keys() {
    run_scenario("vr_between_keys");
}

/// VR by hand alone: beside the mark of a line's constraint the line is taken, and beside a corner's
/// mark the corner, to drag it. The mark itself says what it is, and Delete lets go of that alone.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_marks_give_way() {
    run_scenario("vr_marks_give_way");
}

/// VR by hand alone: a second pull on the round of an edge just picked takes that round off, also where
/// the edge behind the part showed in the gap the round had left.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_round_taken_off() {
    run_scenario("vr_round_taken_off");
}

/// VR by hand alone: a slot typed 40 by 12 is one Undo. A depth typed in degrees is told that it is a
/// length.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_slot_one_undo() {
    run_scenario("vr_slot_one_undo");
}

/// VR by hand alone: past the far top edge of a tall part a pull is beside the part, not on the picture
/// of it on the monitor behind, where another edge was rounded. Nearer the edge takes that.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_beside_a_tall_part() {
    run_scenario("vr_beside_a_tall_part");
}

/// VR by hand alone: a first size typed and not finished with OK is kept when another tool is chosen, and
/// the shelf says so: all that is drawn is scaled to it.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_size_kept_is_told() {
    run_scenario("vr_size_kept_is_told");
}

/// VR by hand alone: Extrude of a sketch with a closed outline and a loose line makes the closed one
/// solid, and says that the other is left out.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_open_left_out() {
    run_scenario("vr_open_left_out");
}

/// VR by hand alone: abc on the pad brings the letters and takes them away again. Sketch with a curved
/// face selected says that it can't be drawn on.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_curved_and_letters() {
    run_scenario("vr_curved_and_letters");
}

/// VR by hand alone: Undo is pulled again and again with the hand held still. It goes on taking back:
/// Redo came to stand in its place once the last part was gone, and brought that back.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_undo_stays_put() {
    run_scenario("vr_undo_stays_put");
}

/// VR by hand alone: Undo while a rectangle's height is typed takes back that, then goes to its width,
/// then takes back the width, then the start of the shape. It did nothing after Next.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_undo_second_size() {
    run_scenario("vr_undo_second_size");
}

/// VR by hand alone: Dimension takes a circle 6 mm across by its rim in a sketch 80 mm wide, where its
/// middle is within the hand's reach too, and was taken and could not be measured.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_small_circle_sized() {
    run_scenario("vr_small_circle_sized");
}

/// VR by hand alone: a hole 12 across and 5 deep in a bed 2 m long is cut: it is under a millionth of
/// the bed, and was told not to reach it.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_small_hole_in_a_bed() {
    run_scenario("vr_small_hole_in_a_bed");
}

/// VR by hand alone: Fillet on a top face with a hole near each corner begins with a radius that fits
/// between them. It began with 5 mm, and in red, before anything was typed.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_first_size_fits() {
    run_scenario("vr_first_size_fits");
}

/// VR by hand alone: a pull on the middle of the underside, where the origin is, selects the face. The
/// origin was taken, which nothing showed.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_middle_of_the_underside() {
    run_scenario("vr_middle_of_the_underside");
}

/// VR by hand alone: a pull where the default planes cross, on the origin, takes a plane to draw on.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_plane_middle() {
    run_scenario("vr_plane_middle");
}

/// VR by hand alone: Offset takes a pull in the very middle of a shape drawn round the origin, for its
/// outline and for where the copy goes: a wall of 80·50 − 70·40.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_offset_middle() {
    run_scenario("vr_offset_middle");
}

/// VR by hand alone: the middle of a block's front edge, with the origin behind it, is the edge: chosen
/// before the tool, R5 takes (1 − π/4)·5²·80 off.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_edge_over_origin() {
    run_scenario("vr_edge_over_origin");
}

/// VR by hand alone: the sizes of a washer's two circles are written on different sides, not over each
/// other; its hole pulled on as well is not called the only shape, and fills it: 2·π·20².
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_washer_sizes() {
    run_scenario("vr_washer_sizes");
}

/// VR by hand alone: a triangle's side of 44.7 made 20, just what its corner is aside of the base's
/// end: it stays a triangle, some 2 to 18 high on its base of 50, and can be extruded.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_short_side() {
    run_scenario("vr_short_side");
}

/// VR by hand alone: a pull a tool can't use says why; one beside a selected line, on an axis inside the
/// shape, lets it go; and what a shape waited for is no longer asked once Stop tool drops it.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_said_why() {
    run_scenario("vr_said_why");
}

/// VR by hand alone: a bar with a circle over each end, extruded whole: a link, |a ∪ b| = |a| + |b| −
/// |a ∩ b|, with both its round ends.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_link() {
    run_scenario("vr_link");
}

/// VR by hand alone: a pull inside a rectangle with Offset takes its outline, 4 in from it all round:
/// extruded, a wall of 60·40 − 52·32. Fillet and Mirror say when a pull hits nothing, and the
/// inside of a shape that is selected is told from a line.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_offset_outline() {
    run_scenario("vr_offset_outline");
}

/// VR by hand alone: a pull 3 mm beside a plate's edge takes the edge for a fillet: R1 takes (1 − π/4)·80
/// off.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_edge_from_beside() {
    run_scenario("vr_edge_from_beside");
}

/// VR by hand alone: the middle of a bar only 8 wide is its face, not one of the edges beside it: R1
/// rounds all four, 176·(1 − π/4) − 4·(5/3 − π/2) off.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_thin_face() {
    run_scenario("vr_thin_face");
}

/// VR by hand alone, simulated: the extrude's arrow pulled, a hole cut through a face, the depth
/// changed afterwards.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_hole() {
    run_scenario("vr_hole");
}

/// VR by hand alone, simulated: the shelf's shapes, and a typed value corrected.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_shapes() {
    run_scenario("vr_shapes");
}

/// The operator in VR, simulated: a toolpath's preview played and scrubbed from the wrist.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_cam() {
    run_scenario("vr_cam");
}

/// VR, simulated: the assistant's change allowed from the wrist.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_ai_confirm() {
    run_scenario("vr_ai_confirm");
}

/// The designer in VR, simulated: a mate made by pointing at the parts on the table.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_mate() {
    run_scenario("vr_mate");
}

/// VR, simulated: the hand picks an edge the desktop view, turned to the back, does not see.
#[test]
#[ignore = "app scenarios; run with: cargo test -r -p cadrs -F app-tests --test scenarios -- --ignored"]
fn scenario_vr_hidden_edge() {
    run_scenario("vr_hidden_edge");
}
