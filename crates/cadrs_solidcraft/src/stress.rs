//! The Dutchman stress corpus (<https://github.com/dutchman-cad/stress-corpus>) run through
//! cadrs: each item's command script replayed ([`Recipe::from_script`]) and judged by the
//! corpus's own rule (its `scripts.py`), so cadrs's outcomes compare with the ones it records
//! for SolidCraft.

use serde_json::{Value, json};

use crate::{Pick, Recipe, Stop, measure};

/// How an item ended, in the corpus's words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Outcome {
    /// Built, with the expected bodies (and volume, where the item has one).
    Correct,
    /// Built something else.
    WrongResult,
    /// Refused an item that may be refused (`refusal_ok`).
    CorrectRefusal,
    /// Refused an item that builds.
    WrongRefusal,
    /// The process died.
    Crash,
    /// No result in the time allowed.
    Hang,
    /// Not run: no script, or a command not translated yet.
    Skipped,
}

impl Outcome {
    pub const ALL: [Outcome; 7] = [
        Outcome::Correct,
        Outcome::CorrectRefusal,
        Outcome::WrongResult,
        Outcome::WrongRefusal,
        Outcome::Crash,
        Outcome::Hang,
        Outcome::Skipped,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Outcome::Correct => "correct",
            Outcome::WrongResult => "wrong-result",
            Outcome::CorrectRefusal => "correct-refusal",
            Outcome::WrongRefusal => "wrong-refusal",
            Outcome::Crash => "crash",
            Outcome::Hang => "hang",
            Outcome::Skipped => "skipped",
        }
    }

    pub fn named(name: &str) -> Option<Outcome> {
        Outcome::ALL.into_iter().find(|o| o.name() == name)
    }

    /// Neither a wrong answer nor a failure to answer.
    pub fn good(self) -> bool {
        matches!(self, Outcome::Correct | Outcome::CorrectRefusal)
    }
}

/// One item's result: a line of a results file, less what the runner adds (times, versions).
#[derive(Debug, Clone)]
pub struct Verdict {
    pub outcome: Outcome,
    pub detail: String,
    /// The solids built and their volume together (mm³).
    pub measured: Option<(usize, f64)>,
}

impl Verdict {
    fn new(outcome: Outcome, detail: impl Into<String>) -> Self {
        Self {
            outcome,
            detail: detail.into(),
            measured: None,
        }
    }

    pub fn json(&self, id: &str) -> Value {
        let mut v = json!({ "id": id, "outcome": self.outcome.name(), "detail": self.detail });
        if let Some((bodies, volume)) = self.measured {
            v["measured"] = json!({ "bodies": bodies, "volume_mm3": volume });
        }
        v
    }
}

/// Runs one record of a scripts file (`{id, script, unsupported, expected}`).
pub fn run_item(record: &Value) -> Verdict {
    let expected = &record["expected"];
    if record["script"].is_null() {
        let why = record["unsupported"].as_str().unwrap_or("");
        return Verdict::new(Outcome::Skipped, format!("no script: {why}"));
    }
    let built = match Recipe::from_script(&record["script"]) {
        Ok(r) => r,
        Err(Stop::Unsupported(what)) => {
            return Verdict::new(Outcome::Skipped, format!("not translated yet: {what}"));
        }
        Err(Stop::Failed(what)) => {
            let ok = expected["refusal_ok"].as_bool().unwrap_or(false);
            return Verdict::new(
                if ok {
                    Outcome::CorrectRefusal
                } else {
                    Outcome::WrongRefusal
                },
                what,
            );
        }
    };
    let parts = cadrs_core::rebuild::build(&built.features_now())
        .parts
        .clone();
    let m = measure(&parts, Pick::Solids);
    let want_bodies = expected["bodies"].as_u64();
    let want_volume = expected["volume_mm3"].as_f64();
    // The corpus's tolerance (`scripts.py`'s `judge`).
    let wrong = want_bodies.is_some_and(|b| b as usize != m.bodies)
        || want_volume.is_some_and(|v| (m.volume - v).abs() > 1e-6 * v.abs().max(1.0) + 1e-4);
    let detail = format!(
        "bodies {} volume {} (expected {}, {})",
        m.bodies,
        m.volume,
        want_bodies.map_or("-".into(), |b| b.to_string()),
        want_volume.map_or("-".into(), |v| v.to_string()),
    );
    Verdict {
        outcome: if wrong {
            Outcome::WrongResult
        } else {
            Outcome::Correct
        },
        detail: if wrong || want_volume.is_some() {
            detail
        } else {
            format!("body count only: {detail}")
        },
        measured: Some((m.bodies, m.volume)),
    }
}

/// The commands a record's script uses, in order.
pub fn commands(record: &Value) -> Vec<String> {
    record["script"]["commands"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c["command"].as_str().map(str::to_string))
        .collect()
}
