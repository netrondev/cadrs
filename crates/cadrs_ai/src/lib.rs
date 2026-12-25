//! The in-app AI assistant: the chat panel's brain, without Bevy.
//!
//! - [`config`]: the provider, model and policies the user chose (`ai.ron`); [`secrets`]: API
//!   keys, in the keyring or a private file, never in `ai.ron`.
//! - [`model`]: a conversation with a provider through genai (Anthropic, OpenAI, Gemini,
//!   Ollama, any OpenAI-compatible server), or a scripted one for tests.
//! - [`agent`]: the loop that asks the model and runs the tools it asks for, on its own thread,
//!   reporting [`transcript::Event`]s that [`transcript::Transcript`] folds into what the panel
//!   shows.
//! - [`tools`]: what the model is told about the tools, which a profile shows, which ask first.
//! - [`audio`], [`stt`] and (feature `mic`) [`mic`]: voice input.

pub mod agent;
pub mod audio;
pub mod config;
pub mod markdown;
#[cfg(feature = "mic")]
pub mod mic;
pub mod model;
pub mod secrets;
pub mod stt;
pub mod tools;
pub mod transcript;

pub use agent::{Agent, AgentSettings};
pub use config::AiConfig;
pub use transcript::{Entry, Event, Transcript};

/// cadrs' part of the system prompt.
pub const SYSTEM_PROMPT: &str = "You are the assistant built into cadrs, a parametric CAD \
application (units: millimetres). You act on the user's open document through the tools you are \
given: every change is an undoable step the user sees in the feature list. Look before you change \
(get_document, get_selection, screenshot); when the user says \"this\" or \"here\", use what they \
selected or point at (get_selection, get_pointer_target). Keep answers short: the user may be \
working in a VR headset and hearing or glancing at them. When something fails, say what and why in \
one sentence.";

/// The system prompt for a turn: cadrs' own, then the user's instructions.
pub fn system_prompt(config: &AiConfig) -> String {
    let extra = config.instructions.trim();
    if extra.is_empty() {
        SYSTEM_PROMPT.to_string()
    } else {
        format!("{SYSTEM_PROMPT}\n\nThe user's instructions:\n{extra}")
    }
}

/// The settings an agent runs with, from the user's config.
pub fn agent_settings(config: &AiConfig) -> AgentSettings {
    AgentSettings {
        system: system_prompt(config),
        profile: config.tools,
        confirm: config.confirm,
        max_tool_turns: config.max_tool_turns,
    }
}
