//! The agent: takes the user's messages one at a time, asks the model, runs the tools it asks
//! for (after the user's yes where [`crate::tools::needs_confirmation`] says so), and reports
//! everything as [`Event`]s, on a thread of its own with its own tokio runtime so the app
//! needs neither.
//!
//! Every loop is bounded: a message takes at most [`AgentSettings::max_tool_turns`] tool rounds,
//! and Stop ends the turn at once (a tool already running in the app still finishes there; its
//! answer is no longer waited for).

use std::sync::{Arc, Mutex, mpsc};

use tokio_util::sync::CancellationToken;

use crate::config::{ConfirmPolicy, ToolProfile};
use crate::model::{Delta, Model, ToolRequest, UserMessage};
use crate::tools::{self, ToolHost, ToolOutput, ToolSpec};
use crate::transcript::{Event, Outcome, TurnId};

/// How the agent works.
#[derive(Debug, Clone)]
pub struct AgentSettings {
    /// The system prompt (cadrs' own and the user's instructions).
    pub system: String,
    pub profile: ToolProfile,
    pub confirm: ConfirmPolicy,
    pub max_tool_turns: u32,
}

enum Command {
    Send {
        turn: TurnId,
        msg: UserMessage,
        /// What the app knows now (document, selection, …), added to the system prompt.
        context: String,
    },
    Settings(AgentSettings),
}

/// The running agent. Dropping it ends its thread once the turn in hand is over.
pub struct Agent {
    commands: tokio::sync::mpsc::UnboundedSender<Command>,
    confirms: tokio::sync::mpsc::UnboundedSender<(String, bool)>,
    events: Mutex<mpsc::Receiver<Event>>,
    /// The current turn's stop.
    cancel: Arc<Mutex<CancellationToken>>,
}

impl Agent {
    /// Starts the agent on `model`, with the tools `host` runs.
    pub fn start(
        model: Box<dyn Model>,
        host: Arc<dyn ToolHost>,
        settings: AgentSettings,
    ) -> std::io::Result<Agent> {
        let (commands, mut command_rx) = tokio::sync::mpsc::unbounded_channel();
        let (confirms, mut confirm_rx) = tokio::sync::mpsc::unbounded_channel();
        let (event_tx, events) = mpsc::channel();
        let cancel = Arc::new(Mutex::new(CancellationToken::new()));
        let turn_cancel = cancel.clone();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        std::thread::Builder::new()
            .name("cadrs-ai".into())
            .spawn(move || {
                runtime.block_on(async move {
                    let mut model = model;
                    let mut settings = settings;
                    while let Some(cmd) = command_rx.recv().await {
                        match cmd {
                            Command::Settings(s) => settings = s,
                            Command::Send { turn, msg, context } => {
                                let token = {
                                    let mut c =
                                        turn_cancel.lock().unwrap_or_else(|p| p.into_inner());
                                    if c.is_cancelled() {
                                        *c = CancellationToken::new();
                                    }
                                    c.clone()
                                };
                                // Confirmations for an earlier turn are stale.
                                while confirm_rx.try_recv().is_ok() {}
                                let outcome = run_turn(
                                    model.as_mut(),
                                    host.as_ref(),
                                    &settings,
                                    turn,
                                    msg,
                                    &context,
                                    &token,
                                    &mut confirm_rx,
                                    &event_tx,
                                )
                                .await;
                                let _ = event_tx.send(Event::TurnDone { turn, outcome });
                            }
                        }
                    }
                });
            })?;
        Ok(Agent {
            commands,
            confirms,
            events: Mutex::new(events),
            cancel,
        })
    }

    /// Sends the user's message as `turn` (from [`crate::Transcript::push_user`]).
    pub fn send(&self, turn: TurnId, msg: UserMessage, context: String) {
        let _ = self.commands.send(Command::Send { turn, msg, context });
    }

    /// Answers a tool call waiting for the user.
    pub fn confirm(&self, id: &str, allow: bool) {
        let _ = self.confirms.send((id.to_string(), allow));
    }

    /// Stops the turn in hand.
    pub fn stop(&self) {
        if let Ok(c) = self.cancel.lock() {
            c.cancel();
        }
    }

    /// Changes the settings from the next turn on.
    pub fn set_settings(&self, s: AgentSettings) {
        let _ = self.commands.send(Command::Settings(s));
    }

    /// The next event, if any.
    pub fn try_event(&self) -> Option<Event> {
        self.events.lock().ok()?.try_recv().ok()
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_turn(
    model: &mut dyn Model,
    host: &dyn ToolHost,
    settings: &AgentSettings,
    turn: TurnId,
    msg: UserMessage,
    context: &str,
    cancel: &CancellationToken,
    confirms: &mut tokio::sync::mpsc::UnboundedReceiver<(String, bool)>,
    events: &mpsc::Sender<Event>,
) -> Outcome {
    let send = |e: Event| {
        let _ = events.send(e);
    };
    send(Event::TurnStarted { turn });
    model.push_user(msg);
    let tools: Vec<ToolSpec> = match host.tools().await {
        Ok(t) => tools::filter(t, settings.profile),
        Err(e) => {
            send(Event::Error {
                turn,
                message: format!("The cadrs tools are unavailable: {e}"),
            });
            Vec::new()
        }
    };
    let system = if context.is_empty() {
        settings.system.clone()
    } else {
        format!("{}\n\n{context}", settings.system)
    };
    let sink_tx = events.clone();
    let sink = move |d: Delta| {
        let _ = sink_tx.send(match d {
            Delta::Text(text) => Event::TextDelta { turn, text },
            Delta::Thinking(text) => Event::ThinkingDelta { turn, text },
        });
    };
    for _round in 0..settings.max_tool_turns.max(1) {
        let step = tokio::select! {
            biased;
            _ = cancel.cancelled() => return Outcome::Stopped,
            r = model.step(&system, &tools, &sink) => r,
        };
        let calls = match step {
            Ok(c) => c,
            Err(message) => {
                send(Event::Error { turn, message });
                return Outcome::Failed;
            }
        };
        if calls.is_empty() {
            return Outcome::Finished;
        }
        let mut results: Vec<(ToolRequest, ToolOutput)> = Vec::with_capacity(calls.len());
        for call in calls {
            let out = run_call(host, settings, turn, &call, &tools, cancel, confirms, &send).await;
            results.push((call, out));
        }
        // Every call gets its answer, even after Stop, so the conversation stays well formed.
        model.push_tool_results(results);
        if cancel.is_cancelled() {
            return Outcome::Stopped;
        }
    }
    Outcome::TurnLimit
}

#[allow(clippy::too_many_arguments)]
async fn run_call(
    host: &dyn ToolHost,
    settings: &AgentSettings,
    turn: TurnId,
    call: &ToolRequest,
    tools: &[ToolSpec],
    cancel: &CancellationToken,
    confirms: &mut tokio::sync::mpsc::UnboundedReceiver<(String, bool)>,
    send: &impl Fn(Event),
) -> ToolOutput {
    let id = call.id.clone();
    let stopped = || ToolOutput::error("The user stopped this turn before the tool ran.");
    if cancel.is_cancelled() {
        send(Event::ToolDenied { turn, id });
        return stopped();
    }
    let known = tools.iter().any(|t| t.name == call.name);
    let needs = known && tools::needs_confirmation(&call.name, settings.confirm);
    send(Event::ToolCall {
        turn,
        id: id.clone(),
        name: call.name.clone(),
        args: call.args.clone(),
        needs_confirm: needs,
    });
    if !known {
        let out = ToolOutput::error(format!("There is no tool named {}.", call.name));
        send(Event::ToolResult {
            turn,
            id,
            output: out.clone(),
            millis: 0,
        });
        return out;
    }
    if needs {
        let allowed = loop {
            let answer = tokio::select! {
                biased;
                _ = cancel.cancelled() => None,
                a = confirms.recv() => a,
            };
            match answer {
                Some((i, allow)) if i == id => break Some(allow),
                // An answer for another call (stale): keep waiting.
                Some(_) => continue,
                None => break None,
            }
        };
        match allowed {
            Some(true) => send(Event::ToolRunning {
                turn,
                id: id.clone(),
            }),
            Some(false) => {
                send(Event::ToolDenied { turn, id });
                return ToolOutput::error("The user declined to run this tool.");
            }
            None => {
                send(Event::ToolDenied { turn, id });
                return stopped();
            }
        }
    }
    let t0 = web_time::Instant::now();
    let out = tokio::select! {
        biased;
        _ = cancel.cancelled() => ToolOutput::error("The user stopped this turn while the tool ran."),
        o = host.call(call.name.clone(), call.args.clone()) => o,
    };
    send(Event::ToolResult {
        turn,
        id,
        output: out.clone(),
        millis: t0.elapsed().as_millis() as u64,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ScriptStep, ScriptedModel};
    use crate::tools::BoxFuture;
    use crate::transcript::Transcript;
    use serde_json::{Value, json};
    use std::time::Duration;

    /// Tools that echo, counting their calls.
    struct Echo(Arc<Mutex<Vec<String>>>);

    impl ToolHost for Echo {
        fn tools(&self) -> BoxFuture<'_, Result<Vec<ToolSpec>, String>> {
            Box::pin(async {
                Ok(["get_document", "extrude", "delete_feature"]
                    .iter()
                    .map(|n| ToolSpec {
                        name: n.to_string(),
                        description: String::new(),
                        schema: json!({"type": "object"}),
                    })
                    .collect())
            })
        }
        fn call(&self, name: String, args: Value) -> BoxFuture<'_, ToolOutput> {
            self.0.lock().unwrap().push(name.clone());
            Box::pin(async move { ToolOutput::text(format!("{name} {args}")) })
        }
    }

    fn call(id: &str, name: &str) -> ToolRequest {
        ToolRequest {
            id: id.into(),
            name: name.into(),
            args: json!({}),
        }
    }

    fn settings(confirm: ConfirmPolicy, max: u32) -> AgentSettings {
        AgentSettings {
            system: "sys".into(),
            profile: ToolProfile::All,
            confirm,
            max_tool_turns: max,
        }
    }

    /// Collects events until the turn is done, for at most `limit`.
    fn until_done(agent: &Agent, t: &mut Transcript, limit: Duration) -> Vec<Event> {
        let start = std::time::Instant::now();
        let mut seen = Vec::new();
        while start.elapsed() < limit {
            match agent.try_event() {
                Some(e) => {
                    let done = matches!(e, Event::TurnDone { .. });
                    seen.push(e.clone());
                    t.apply(e);
                    if done {
                        return seen;
                    }
                }
                None => std::thread::sleep(Duration::from_millis(2)),
            }
        }
        panic!("the turn did not end in {limit:?}: {seen:?}");
    }

    const WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn a_multi_round_tool_loop_runs_and_finishes() {
        let ran = Arc::new(Mutex::new(Vec::new()));
        let model = ScriptedModel {
            steps: [
                ScriptStep {
                    thinking: "look first".into(),
                    text: "Checking.".into(),
                    calls: vec![call("1", "get_document")],
                },
                ScriptStep {
                    thinking: String::new(),
                    text: String::new(),
                    calls: vec![call("2", "extrude")],
                },
                ScriptStep {
                    thinking: String::new(),
                    text: "Done.".into(),
                    calls: vec![],
                },
            ]
            .into(),
            ..Default::default()
        };
        let seen = model.seen.clone();
        let agent = Agent::start(
            Box::new(model),
            Arc::new(Echo(ran.clone())),
            settings(ConfirmPolicy::Never, 10),
        )
        .unwrap();
        let mut t = Transcript::default();
        let turn = t.push_user("make it".into(), vec![], false);
        agent.send(
            turn,
            UserMessage {
                text: "make it".into(),
                images: vec![],
            },
            String::new(),
        );
        let events = until_done(&agent, &mut t, WAIT);
        assert_eq!(*ran.lock().unwrap(), vec!["get_document", "extrude"]);
        assert!(matches!(
            events.last(),
            Some(Event::TurnDone {
                outcome: Outcome::Finished,
                ..
            })
        ));
        assert_eq!(
            *seen.lock().unwrap(),
            vec![
                "user: make it",
                "tool get_document: get_document {}",
                "tool extrude: extrude {}"
            ]
        );
        assert!(t.turn_edited(turn));
    }

    #[test]
    fn an_edit_waits_for_the_users_yes_and_a_no_is_told_to_the_model() {
        let ran = Arc::new(Mutex::new(Vec::new()));
        let model = ScriptedModel {
            steps: [
                ScriptStep {
                    thinking: String::new(),
                    text: String::new(),
                    calls: vec![call("a", "extrude")],
                },
                ScriptStep {
                    thinking: String::new(),
                    text: String::new(),
                    calls: vec![call("b", "delete_feature")],
                },
            ]
            .into(),
            ..Default::default()
        };
        let seen = model.seen.clone();
        let agent = Agent::start(
            Box::new(model),
            Arc::new(Echo(ran.clone())),
            settings(ConfirmPolicy::Edits, 10),
        )
        .unwrap();
        let mut t = Transcript::default();
        let turn = t.push_user("x".into(), vec![], false);
        agent.send(turn, UserMessage::default(), String::new());
        // Wait for the first call to ask.
        let start = std::time::Instant::now();
        while t.awaiting_confirm().is_none() && start.elapsed() < WAIT {
            if let Some(e) = agent.try_event() {
                t.apply(e);
            } else {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        assert_eq!(t.awaiting_confirm(), Some(("a", "extrude")));
        assert!(ran.lock().unwrap().is_empty());
        agent.confirm("a", true);
        while t.awaiting_confirm() != Some(("b", "delete_feature")) && start.elapsed() < WAIT {
            if let Some(e) = agent.try_event() {
                t.apply(e);
            } else {
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        agent.confirm("b", false);
        until_done(&agent, &mut t, WAIT);
        assert_eq!(*ran.lock().unwrap(), vec!["extrude"]);
        assert!(seen.lock().unwrap().iter().any(|s| s.contains("declined")));
    }

    #[test]
    fn stop_ends_the_turn_within_a_second() {
        let model = ScriptedModel {
            steps: [ScriptStep {
                thinking: String::new(),
                text: "slow".into(),
                calls: vec![],
            }]
            .into(),
            delay: Duration::from_secs(30),
            ..Default::default()
        };
        let agent = Agent::start(
            Box::new(model),
            Arc::new(Echo(Default::default())),
            settings(ConfirmPolicy::Never, 10),
        )
        .unwrap();
        let mut t = Transcript::default();
        let turn = t.push_user("x".into(), vec![], false);
        agent.send(turn, UserMessage::default(), String::new());
        std::thread::sleep(Duration::from_millis(50));
        let t0 = std::time::Instant::now();
        agent.stop();
        let events = until_done(&agent, &mut t, Duration::from_secs(1));
        assert!(t0.elapsed() < Duration::from_secs(1));
        assert!(matches!(
            events.last(),
            Some(Event::TurnDone {
                outcome: Outcome::Stopped,
                ..
            })
        ));
        // The next message gets a fresh stop: it runs until stopped again, not at once.
        let turn = t.push_user("y".into(), vec![], false);
        agent.send(turn, UserMessage::default(), String::new());
        std::thread::sleep(Duration::from_millis(100));
        let mut early = Vec::new();
        while let Some(e) = agent.try_event() {
            early.push(e.clone());
            t.apply(e);
        }
        assert!(early.iter().any(|e| matches!(e, Event::TurnStarted { .. })));
        assert!(!early.iter().any(|e| matches!(e, Event::TurnDone { .. })));
        agent.stop();
        assert!(matches!(
            until_done(&agent, &mut t, Duration::from_secs(1)).last(),
            Some(Event::TurnDone {
                outcome: Outcome::Stopped,
                ..
            })
        ));
    }

    #[test]
    fn a_model_that_keeps_calling_tools_is_stopped_at_the_limit() {
        let steps = (0..10)
            .map(|i| ScriptStep {
                thinking: String::new(),
                text: String::new(),
                calls: vec![call(&i.to_string(), "get_document")],
            })
            .collect();
        let ran = Arc::new(Mutex::new(Vec::new()));
        let agent = Agent::start(
            Box::new(ScriptedModel {
                steps,
                ..Default::default()
            }),
            Arc::new(Echo(ran.clone())),
            settings(ConfirmPolicy::Never, 3),
        )
        .unwrap();
        let mut t = Transcript::default();
        let turn = t.push_user("x".into(), vec![], false);
        agent.send(turn, UserMessage::default(), String::new());
        let events = until_done(&agent, &mut t, WAIT);
        assert_eq!(ran.lock().unwrap().len(), 3);
        assert!(matches!(
            events.last(),
            Some(Event::TurnDone {
                outcome: Outcome::TurnLimit,
                ..
            })
        ));
    }

    #[test]
    fn an_unknown_tool_is_refused_without_running() {
        let ran = Arc::new(Mutex::new(Vec::new()));
        let model = ScriptedModel {
            steps: [ScriptStep {
                thinking: String::new(),
                text: String::new(),
                calls: vec![call("1", "format_disk")],
            }]
            .into(),
            ..Default::default()
        };
        let agent = Agent::start(
            Box::new(model),
            Arc::new(Echo(ran.clone())),
            settings(ConfirmPolicy::Never, 5),
        )
        .unwrap();
        let mut t = Transcript::default();
        let turn = t.push_user("x".into(), vec![], false);
        agent.send(turn, UserMessage::default(), String::new());
        until_done(&agent, &mut t, WAIT);
        assert!(ran.lock().unwrap().is_empty());
    }
}
