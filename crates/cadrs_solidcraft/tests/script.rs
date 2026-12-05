//! Command scripts (`Recipe::from_script`) judged as the stress corpus judges them: each
//! primitive against its closed-form volume, then the commands that act on them.

use std::f64::consts::PI;

use serde_json::{Value, json};

use cadrs_solidcraft::stress::{Outcome, run_item};

const BLOCK: (&str, f64) = ("solid.box", 60.0 * 40.0 * 25.0);

fn command(name: &str, params: Value) -> Value {
    json!({ "command": name, "params": params })
}

/// A 60 × 40 × 25 block on Z = 0, centred on the origin, named Part.
fn block() -> Value {
    command(
        BLOCK.0,
        json!({
            "length": 60.0, "width": 40.0, "height": 25.0, "corner": [-30.0, -20.0, 0.0],
            "operation": "new", "body_name": "Part",
        }),
    )
}

/// Runs the commands and expects them to build `bodies` solids of `volume` together.
fn builds(commands: Vec<Value>, bodies: u64, volume: f64) {
    let record = json!({
        "id": "T", "script": { "commands": commands },
        "expected": { "bodies": bodies, "volume_mm3": volume, "refusal_ok": false },
    });
    let v = run_item(&record);
    assert_eq!(v.outcome, Outcome::Correct, "{}", v.detail);
}

#[test]
fn primitives_have_their_volumes() {
    builds(vec![block()], 1, BLOCK.1);
    for (axis, base) in [("Z", [1.0, 2.0, 3.0]), ("Y", [0.0, -5.0, 2.0])] {
        builds(
            vec![command(
                "solid.cylinder",
                json!({
                    "radius": 20.0, "height": 60.0, "base": base, "axis": axis,
                    "operation": "new", "body_name": "Part",
                }),
            )],
            1,
            PI * 400.0 * 60.0,
        );
    }
    builds(
        vec![command(
            "solid.cone",
            json!({
                "radius": 25.0, "top_radius": 10.0, "height": 50.0, "base": [3.0, 4.0, 0.0],
                "operation": "new", "body_name": "Part",
            }),
        )],
        1,
        PI * 50.0 / 3.0 * (625.0 + 250.0 + 100.0),
    );
    builds(
        vec![command(
            "solid.sphere",
            json!({
                "center": [5.0, 6.0, 7.0], "radius": 25.0, "operation": "new",
                "body_name": "Part",
            }),
        )],
        1,
        4.0 / 3.0 * PI * 25.0f64.powi(3),
    );
    builds(
        vec![command(
            "solid.torus",
            json!({
                "center": [0.0, 0.0, 0.0], "major": 30.0, "minor": 8.0, "operation": "new",
                "body_name": "Part",
            }),
        )],
        1,
        2.0 * PI * PI * 30.0 * 64.0,
    );
}

#[test]
fn a_cut_a_pattern_and_a_move() {
    let hole = PI * 4.0 * 10.0;
    builds(
        vec![
            block(),
            command(
                "solid.cylinder",
                json!({
                    "radius": 2.0, "height": 10.0, "base": [10.0, -6.0, 15.0], "axis": "Z",
                    "operation": "cut", "targets": ["Part"], "name": "Hole1",
                }),
            ),
            command(
                "solid.pattern.rectangular",
                json!({
                    "features": ["Hole1"], "dir1": [0.0, 1.0, 0.0], "count1": 3, "spacing1": 6.0,
                }),
            ),
            command(
                "solid.move",
                json!({
                    "bodies": ["Part"], "axis": [1.0, 0.0, 0.0], "angle": "17 deg",
                    "origin": [0.0, 0.0, 0.0],
                }),
            ),
            command(
                "solid.move",
                json!({ "bodies": ["Part"], "translate": [10000.0, 0.0, 0.0] }),
            ),
        ],
        1,
        BLOCK.1 - 3.0 * hole,
    );
}

#[test]
fn a_sketch_extruded_and_split() {
    builds(
        vec![
            command(
                "sketch.create",
                json!({
                    "name": "Outline",
                    "plane": { "origin": [0, 0, 0], "x_dir": [1, 0, 0], "y_dir": [0, 1, 0] },
                }),
            ),
            command(
                "sketch.rectangle.two_point",
                json!({ "p0": [-30.0, -20.0], "p1": [30.0, 20.0] }),
            ),
            command("sketch.finish", json!({})),
            command(
                "solid.extrude",
                json!({
                    "sketch": "Outline", "distance": 25.0, "operation": "new",
                    "body_name": "Part",
                }),
            ),
            command(
                "solid.split_body",
                json!({
                    "body": "Part",
                    "plane": { "origin": [0.0, 0.0, 10.0], "normal": [0.0, 0.0, 1.0] },
                }),
            ),
            command(
                "solid.move",
                json!({ "bodies": ["Part", "Part (1)"], "translate": [0.0, 5.0, 0.0] }),
            ),
        ],
        2,
        BLOCK.1,
    );
}

#[test]
fn a_command_not_translated_is_skipped() {
    let record = json!({
        "id": "T", "script": { "commands": [command("sheet.fold", json!({}))] },
        "expected": { "bodies": 1, "refusal_ok": false },
    });
    assert_eq!(run_item(&record).outcome, Outcome::Skipped);
    let none = json!({ "id": "T", "script": null, "unsupported": "by hand", "expected": {} });
    assert_eq!(run_item(&none).outcome, Outcome::Skipped);
}

#[test]
fn a_refusal_is_judged_by_the_item() {
    // A hollow whose walls would meet: 30 mm walls in a block 25 mm tall.
    let shell = command(
        "solid.shell",
        json!({ "faces": [], "thickness": 30.0, "body": "Part" }),
    );
    for (refusal_ok, outcome) in [
        (true, Outcome::CorrectRefusal),
        (false, Outcome::WrongRefusal),
    ] {
        let record = json!({
            "id": "T", "script": { "commands": [block(), shell] },
            "expected": { "bodies": 1, "refusal_ok": refusal_ok },
        });
        let v = run_item(&record);
        assert_eq!(v.outcome, outcome, "{}", v.detail);
    }
}

/// Batch 01 of the corpus (`tests/stress_corpus`): nothing built wrong, and no fewer good
/// items than the README's "Stress corpus" records.
#[test]
#[ignore = "slow: a hundred parts"]
fn batch_01_holds_its_floor() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/stress_corpus/batch-01.jsonl"
    );
    let text = std::fs::read_to_string(path).unwrap();
    let records: Vec<serde_json::Value> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let mut good = 0;
    for record in &records {
        let v = run_item(record);
        assert_ne!(
            v.outcome,
            Outcome::WrongResult,
            "{}: {}",
            record["id"],
            v.detail
        );
        good += usize::from(v.outcome.good());
    }
    assert!(good >= 89, "{good} of {} good", records.len());
}
