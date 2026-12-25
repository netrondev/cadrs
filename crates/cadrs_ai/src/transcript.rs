//! The conversation as the chat panel shows it: what the user said, what the model answered and
//! thought, the tools it called and what they answered. The agent ([`crate::agent`]) sends
//! [`Event`]s; [`Transcript::apply`] folds them in and says which entry changed, so the panel
//! re-lays out only that one.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::tools::{Image, ToolOutput};

/// One message of the user's and everything the assistant did about it.
pub type TurnId = u64;

/// How a turn ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Outcome {
    Finished,
    /// The user pressed Stop.
    Stopped,
    /// It reached the most tool rounds a message may take.
    TurnLimit,
    Failed,
}

/// What the agent reports.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    TurnStarted {
        turn: TurnId,
    },
    TextDelta {
        turn: TurnId,
        text: String,
    },
    ThinkingDelta {
        turn: TurnId,
        text: String,
    },
    /// The model asked for a tool; `needs_confirm` when it waits for the user's yes.
    ToolCall {
        turn: TurnId,
        id: String,
        name: String,
        args: Value,
        needs_confirm: bool,
    },
    /// The user said yes; the tool runs.
    ToolRunning {
        turn: TurnId,
        id: String,
    },
    ToolResult {
        turn: TurnId,
        id: String,
        output: ToolOutput,
        millis: u64,
    },
    /// The user said no (or stopped the turn while it waited).
    ToolDenied {
        turn: TurnId,
        id: String,
    },
    Error {
        turn: TurnId,
        message: String,
    },
    TurnDone {
        turn: TurnId,
        outcome: Outcome,
    },
}

impl Event {
    pub fn turn(&self) -> TurnId {
        match self {
            Event::TurnStarted { turn }
            | Event::TextDelta { turn, .. }
            | Event::ThinkingDelta { turn, .. }
            | Event::ToolCall { turn, .. }
            | Event::ToolRunning { turn, .. }
            | Event::ToolResult { turn, .. }
            | Event::ToolDenied { turn, .. }
            | Event::Error { turn, .. }
            | Event::TurnDone { turn, .. } => *turn,
        }
    }
}

/// Where a tool call stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToolStatus {
    AwaitingConfirm,
    Running,
    Done,
    Failed,
    Denied,
}

/// One block of the transcript.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Entry {
    User {
        turn: TurnId,
        text: String,
        images: Vec<Image>,
        /// Said aloud (voice input) rather than typed.
        spoken: bool,
    },
    Assistant {
        turn: TurnId,
        text: String,
    },
    Thinking {
        turn: TurnId,
        text: String,
        /// Still coming in (the panel shows it open while it does).
        streaming: bool,
    },
    Tool {
        turn: TurnId,
        id: String,
        name: String,
        args: Value,
        status: ToolStatus,
        output: Option<ToolOutput>,
        millis: Option<u64>,
    },
    Error {
        turn: TurnId,
        message: String,
    },
    /// The turn's end: how it ended (the panel shows a stop or the tool round limit, and
    /// "Undo this turn" after a turn that edited).
    Ended {
        turn: TurnId,
        outcome: Outcome,
    },
}

impl Entry {
    pub fn turn(&self) -> TurnId {
        match self {
            Entry::User { turn, .. }
            | Entry::Assistant { turn, .. }
            | Entry::Thinking { turn, .. }
            | Entry::Tool { turn, .. }
            | Entry::Error { turn, .. }
            | Entry::Ended { turn, .. } => *turn,
        }
    }
}

/// What an event did to the transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    None,
    /// A new entry at this index.
    Appended(usize),
    /// The entry at this index changed.
    Updated(usize),
}

/// The conversation.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Transcript {
    pub entries: Vec<Entry>,
    next_turn: TurnId,
    /// The turn the assistant is working on.
    #[serde(skip)]
    pub busy: Option<TurnId>,
}

impl Transcript {
    /// Adds the user's message and gives the turn it starts.
    pub fn push_user(&mut self, text: String, images: Vec<Image>, spoken: bool) -> TurnId {
        self.next_turn += 1;
        let turn = self.next_turn;
        self.entries.push(Entry::User {
            turn,
            text,
            images,
            spoken,
        });
        turn
    }

    /// Folds in an event.
    pub fn apply(&mut self, ev: Event) -> Change {
        // Any event but more thinking closes the thinking block before it.
        if !matches!(ev, Event::ThinkingDelta { .. })
            && let Some(Entry::Thinking { streaming, .. }) = self.entries.last_mut()
            && *streaming
        {
            *streaming = false;
        }
        match ev {
            Event::TurnStarted { turn } => {
                self.busy = Some(turn);
                Change::None
            }
            Event::TextDelta { turn, text } => {
                if let Some(Entry::Assistant { turn: t, text: s }) = self.entries.last_mut()
                    && *t == turn
                {
                    s.push_str(&text);
                    return Change::Updated(self.entries.len() - 1);
                }
                self.push(Entry::Assistant { turn, text })
            }
            Event::ThinkingDelta { turn, text } => {
                if let Some(Entry::Thinking {
                    turn: t,
                    text: s,
                    streaming: true,
                }) = self.entries.last_mut()
                    && *t == turn
                {
                    s.push_str(&text);
                    return Change::Updated(self.entries.len() - 1);
                }
                self.push(Entry::Thinking {
                    turn,
                    text,
                    streaming: true,
                })
            }
            Event::ToolCall {
                turn,
                id,
                name,
                args,
                needs_confirm,
            } => self.push(Entry::Tool {
                turn,
                id,
                name,
                args,
                status: if needs_confirm {
                    ToolStatus::AwaitingConfirm
                } else {
                    ToolStatus::Running
                },
                output: None,
                millis: None,
            }),
            Event::ToolRunning { id, .. } => self.set_tool(&id, |status, _, _| {
                *status = ToolStatus::Running;
            }),
            Event::ToolResult {
                id, output, millis, ..
            } => self.set_tool(&id, move |status, out, ms| {
                *status = if output.is_error {
                    ToolStatus::Failed
                } else {
                    ToolStatus::Done
                };
                *out = Some(output);
                *ms = Some(millis);
            }),
            Event::ToolDenied { id, .. } => self.set_tool(&id, |status, _, _| {
                *status = ToolStatus::Denied;
            }),
            Event::Error { turn, message } => self.push(Entry::Error { turn, message }),
            Event::TurnDone { turn, outcome } => {
                if self.busy == Some(turn) {
                    self.busy = None;
                }
                // Tools still waiting when the turn ends were never run.
                for e in self.entries.iter_mut().rev() {
                    if e.turn() != turn {
                        break;
                    }
                    if let Entry::Tool { status, .. } = e
                        && matches!(*status, ToolStatus::AwaitingConfirm | ToolStatus::Running)
                    {
                        *status = ToolStatus::Denied;
                    }
                }
                self.push(Entry::Ended { turn, outcome })
            }
        }
    }

    fn push(&mut self, e: Entry) -> Change {
        self.entries.push(e);
        Change::Appended(self.entries.len() - 1)
    }

    fn set_tool(
        &mut self,
        id: &str,
        f: impl FnOnce(&mut ToolStatus, &mut Option<ToolOutput>, &mut Option<u64>),
    ) -> Change {
        let Some(i) = self
            .entries
            .iter()
            .rposition(|e| matches!(e, Entry::Tool { id: x, .. } if x == id))
        else {
            return Change::None;
        };
        if let Entry::Tool {
            status,
            output,
            millis,
            ..
        } = &mut self.entries[i]
        {
            f(status, output, millis);
        }
        Change::Updated(i)
    }

    /// The tool call waiting for the user's yes, if any.
    pub fn awaiting_confirm(&self) -> Option<(&str, &str)> {
        self.entries.iter().rev().find_map(|e| match e {
            Entry::Tool {
                id,
                name,
                status: ToolStatus::AwaitingConfirm,
                ..
            } => Some((id.as_str(), name.as_str())),
            _ => None,
        })
    }

    /// The conversation as plain text turns (for a new model after a reload: the tools' calls
    /// and the thinking are left out), oldest first.
    pub fn plain_history(&self) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for e in &self.entries {
            match e {
                Entry::User { text, .. } => out.push((true, text.clone())),
                Entry::Assistant { text, .. } => match out.last_mut() {
                    Some((false, s)) => {
                        s.push_str("\n\n");
                        s.push_str(text);
                    }
                    _ => out.push((false, text.clone())),
                },
                _ => {}
            }
        }
        out
    }

    /// Whether a turn changed the document (ran a tool that edits), so "Undo this turn" applies.
    pub fn turn_edited(&self, turn: TurnId) -> bool {
        self.entries.iter().any(|e| {
            matches!(e, Entry::Tool { turn: t, name, status: ToolStatus::Done, .. }
                if *t == turn && !crate::tools::is_read_only(name))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(turn: TurnId, id: &str, needs_confirm: bool) -> Event {
        Event::ToolCall {
            turn,
            id: id.into(),
            name: "extrude".into(),
            args: serde_json::json!({"depth": 10}),
            needs_confirm,
        }
    }

    #[test]
    fn deltas_grow_one_block_and_a_new_kind_starts_another() {
        let mut t = Transcript::default();
        let turn = t.push_user("hi".into(), vec![], false);
        assert_eq!(t.apply(Event::TurnStarted { turn }), Change::None);
        assert_eq!(
            t.apply(Event::ThinkingDelta {
                turn,
                text: "Let".into()
            }),
            Change::Appended(1)
        );
        assert_eq!(
            t.apply(Event::ThinkingDelta {
                turn,
                text: " me".into()
            }),
            Change::Updated(1)
        );
        assert_eq!(
            t.apply(Event::TextDelta {
                turn,
                text: "Hel".into()
            }),
            Change::Appended(2)
        );
        assert_eq!(
            t.apply(Event::TextDelta {
                turn,
                text: "lo".into()
            }),
            Change::Updated(2)
        );
        assert!(
            matches!(&t.entries[1], Entry::Thinking { text, streaming: false, .. } if text == "Let me")
        );
        assert!(matches!(&t.entries[2], Entry::Assistant { text, .. } if text == "Hello"));
        assert_eq!(t.busy, Some(turn));
        t.apply(Event::TurnDone {
            turn,
            outcome: Outcome::Finished,
        });
        assert_eq!(t.busy, None);
        assert!(matches!(
            t.entries[3],
            Entry::Ended {
                outcome: Outcome::Finished,
                ..
            }
        ));
    }

    #[test]
    fn a_tool_call_moves_through_confirm_run_and_result() {
        let mut t = Transcript::default();
        let turn = t.push_user("make a box".into(), vec![], true);
        assert_eq!(t.apply(tool(turn, "c1", true)), Change::Appended(1));
        assert_eq!(t.awaiting_confirm(), Some(("c1", "extrude")));
        assert_eq!(
            t.apply(Event::ToolRunning {
                turn,
                id: "c1".into()
            }),
            Change::Updated(1)
        );
        assert_eq!(t.awaiting_confirm(), None);
        t.apply(Event::ToolResult {
            turn,
            id: "c1".into(),
            output: ToolOutput::text("ok"),
            millis: 12,
        });
        assert!(matches!(
            &t.entries[1],
            Entry::Tool {
                status: ToolStatus::Done,
                millis: Some(12),
                ..
            }
        ));
        assert!(t.turn_edited(turn));
    }

    #[test]
    fn stopping_marks_waiting_tools_denied_and_says_so() {
        let mut t = Transcript::default();
        let turn = t.push_user("go".into(), vec![], false);
        t.apply(tool(turn, "c1", true));
        assert_eq!(
            t.apply(Event::TurnDone {
                turn,
                outcome: Outcome::Stopped
            }),
            Change::Appended(2)
        );
        assert!(matches!(
            &t.entries[1],
            Entry::Tool {
                status: ToolStatus::Denied,
                ..
            }
        ));
        assert!(!t.turn_edited(turn));
    }

    #[test]
    fn plain_history_keeps_only_the_words() {
        let mut t = Transcript::default();
        let turn = t.push_user("a".into(), vec![], false);
        t.apply(Event::TextDelta {
            turn,
            text: "b".into(),
        });
        t.apply(tool(turn, "c", false));
        t.apply(Event::TextDelta {
            turn,
            text: "c".into(),
        });
        assert_eq!(
            t.plain_history(),
            vec![(true, "a".into()), (false, "b\n\nc".into())]
        );
    }

    #[test]
    fn a_transcript_round_trips_through_json() {
        let mut t = Transcript::default();
        let turn = t.push_user("a".into(), vec![], false);
        t.apply(tool(turn, "c", false));
        let back: Transcript = serde_json::from_str(&serde_json::to_string(&t).unwrap()).unwrap();
        assert_eq!(back.entries, t.entries);
        // The next turn after a reload doesn't reuse an id.
        let mut back = back;
        assert_eq!(back.push_user("b".into(), vec![], false), turn + 1);
    }
}
