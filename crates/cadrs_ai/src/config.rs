//! What the user chose in Preferences › AI assistants › AI chat: the model's provider, the
//! speech-to-text service, and how far the assistant may go on its own. Saved by the app as
//! `ai.ron` beside the preferences; every field has a default so an older or newer file reads.
//!
//! API keys are not here: [`crate::secrets`] keeps them.

use serde::{Deserialize, Serialize};

/// Who answers the chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub enum ProviderKind {
    #[default]
    Anthropic,
    OpenAi,
    Gemini,
    /// Ollama on this computer or the local network.
    Ollama,
    /// Any server speaking OpenAI's chat completions (LM Studio, vLLM, llama.cpp's server, …).
    OpenAiCompatible,
}

impl ProviderKind {
    pub const ALL: [ProviderKind; 5] = [
        ProviderKind::Anthropic,
        ProviderKind::OpenAi,
        ProviderKind::Gemini,
        ProviderKind::Ollama,
        ProviderKind::OpenAiCompatible,
    ];

    /// A stable code for menus, scenario ids and the key store.
    pub fn code(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "anthropic",
            ProviderKind::OpenAi => "openai",
            ProviderKind::Gemini => "gemini",
            ProviderKind::Ollama => "ollama",
            ProviderKind::OpenAiCompatible => "openai-compatible",
        }
    }

    pub fn from_code(code: &str) -> Option<ProviderKind> {
        ProviderKind::ALL.into_iter().find(|p| p.code() == code)
    }

    /// Its name as shown.
    pub fn label(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "Anthropic (Claude)",
            ProviderKind::OpenAi => "OpenAI",
            ProviderKind::Gemini => "Google Gemini",
            ProviderKind::Ollama => "Ollama",
            ProviderKind::OpenAiCompatible => "OpenAI-compatible server",
        }
    }

    /// Whether what is sent leaves for someone else's computer (and so needs the user's consent
    /// once, and hides under "local only").
    pub fn is_cloud(self) -> bool {
        matches!(
            self,
            ProviderKind::Anthropic | ProviderKind::OpenAi | ProviderKind::Gemini
        )
    }

    /// Whether it needs an API key. A local server may still take one.
    pub fn needs_key(self) -> bool {
        self.is_cloud()
    }

    /// The environment variable read when no key is stored.
    pub fn key_env(self) -> Option<&'static str> {
        match self {
            ProviderKind::Anthropic => Some("ANTHROPIC_API_KEY"),
            ProviderKind::OpenAi => Some("OPENAI_API_KEY"),
            ProviderKind::Gemini => Some("GEMINI_API_KEY"),
            ProviderKind::Ollama => None,
            ProviderKind::OpenAiCompatible => Some("OPENAI_COMPATIBLE_API_KEY"),
        }
    }

    /// The base URL used when the user gives none.
    pub fn default_base_url(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "https://api.anthropic.com/v1/",
            ProviderKind::OpenAi => "https://api.openai.com/v1/",
            ProviderKind::Gemini => "https://generativelanguage.googleapis.com/v1beta/",
            ProviderKind::Ollama => "http://localhost:11434/",
            ProviderKind::OpenAiCompatible => "http://localhost:1234/v1/",
        }
    }

    /// A model to start with, before the provider's list has been read.
    pub fn default_model(self) -> &'static str {
        match self {
            ProviderKind::Anthropic => "claude-sonnet-5-5",
            ProviderKind::OpenAi => "gpt-5",
            ProviderKind::Gemini => "gemini-2.5-pro",
            ProviderKind::Ollama => "qwen3",
            ProviderKind::OpenAiCompatible => "local-model",
        }
    }
}

/// How hard the model thinks before it answers (where it can).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Thinking {
    Off,
    #[default]
    Low,
    Medium,
    High,
}

impl Thinking {
    pub const ALL: [Thinking; 4] = [
        Thinking::Off,
        Thinking::Low,
        Thinking::Medium,
        Thinking::High,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Thinking::Off => "off",
            Thinking::Low => "low",
            Thinking::Medium => "medium",
            Thinking::High => "high",
        }
    }
}

/// When the assistant asks before it runs a tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ConfirmPolicy {
    /// Only the tools that always ask ([`crate::tools::always_asks`]).
    Never,
    /// Before anything that changes the document.
    #[default]
    Edits,
    /// Before every tool.
    Always,
}

impl ConfirmPolicy {
    pub const ALL: [ConfirmPolicy; 3] = [
        ConfirmPolicy::Never,
        ConfirmPolicy::Edits,
        ConfirmPolicy::Always,
    ];

    pub fn code(self) -> &'static str {
        match self {
            ConfirmPolicy::Never => "never",
            ConfirmPolicy::Edits => "edits",
            ConfirmPolicy::Always => "always",
        }
    }
}

/// Which tools the model is shown: a small local model does better with fewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ToolProfile {
    /// Looking only: the document, selection, screenshots, the camera.
    View,
    /// Modelling: sketches, features, parts, variables, versions.
    Model,
    /// CAM and machines.
    Cam,
    #[default]
    All,
}

impl ToolProfile {
    pub const ALL: [ToolProfile; 4] = [
        ToolProfile::View,
        ToolProfile::Model,
        ToolProfile::Cam,
        ToolProfile::All,
    ];

    pub fn code(self) -> &'static str {
        match self {
            ToolProfile::View => "view",
            ToolProfile::Model => "model",
            ToolProfile::Cam => "cam",
            ToolProfile::All => "all",
        }
    }
}

/// Where speech becomes text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SttKind {
    /// No voice input.
    #[default]
    Off,
    /// OpenAI's transcription service.
    OpenAi,
    /// A server with OpenAI's `/audio/transcriptions` (faster-whisper-server, speaches,
    /// whisper.cpp's server, …), usually on the local network.
    OpenAiCompatible,
}

impl SttKind {
    pub const ALL: [SttKind; 3] = [SttKind::Off, SttKind::OpenAi, SttKind::OpenAiCompatible];

    pub fn code(self) -> &'static str {
        match self {
            SttKind::Off => "off",
            SttKind::OpenAi => "openai",
            SttKind::OpenAiCompatible => "openai-compatible",
        }
    }

    pub fn is_cloud(self) -> bool {
        self == SttKind::OpenAi
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            SttKind::Off | SttKind::OpenAi => "https://api.openai.com/v1/",
            SttKind::OpenAiCompatible => "http://localhost:8000/v1/",
        }
    }

    pub fn default_model(self) -> &'static str {
        match self {
            SttKind::Off | SttKind::OpenAi => "whisper-1",
            SttKind::OpenAiCompatible => "Systran/faster-whisper-small",
        }
    }

    /// The key store's name for its key (OpenAI's shares the chat's).
    pub fn secret_name(self) -> &'static str {
        match self {
            SttKind::Off | SttKind::OpenAi => ProviderKind::OpenAi.code(),
            SttKind::OpenAiCompatible => "stt-openai-compatible",
        }
    }
}

/// Speech-to-text settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SttConfig {
    #[serde(default)]
    pub kind: SttKind,
    /// Empty: [`SttKind::default_base_url`].
    #[serde(default)]
    pub base_url: String,
    /// Empty: [`SttKind::default_model`].
    #[serde(default)]
    pub model: String,
    /// An ISO-639-1 code to help recognition ("en"); empty lets the service guess.
    #[serde(default)]
    pub language: String,
    /// Send what was said as soon as it is recognised (otherwise it waits in the input).
    #[serde(default = "yes")]
    pub send_at_once: bool,
    /// The SpaceMouse button (0 the first) held to talk; none: the device's buttons are left
    /// alone.
    #[serde(default)]
    pub space_mouse_button: Option<u8>,
}

impl Default for SttConfig {
    fn default() -> Self {
        SttConfig {
            kind: SttKind::Off,
            base_url: String::new(),
            model: String::new(),
            language: String::new(),
            send_at_once: true,
            space_mouse_button: None,
        }
    }
}

impl SttConfig {
    pub fn base_url(&self) -> &str {
        non_empty(&self.base_url).unwrap_or(self.kind.default_base_url())
    }

    pub fn model(&self) -> &str {
        non_empty(&self.model).unwrap_or(self.kind.default_model())
    }
}

fn yes() -> bool {
    true
}

fn non_empty(s: &str) -> Option<&str> {
    let s = s.trim();
    (!s.is_empty()).then_some(s)
}

/// The most tool rounds one message may take before the assistant stops and says so: an
/// assistant that keeps calling tools without converging is stopped rather than left to run.
pub const DEFAULT_MAX_TOOL_TURNS: u32 = 24;

/// The AI chat's settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AiConfig {
    #[serde(default)]
    pub provider: ProviderKind,
    /// Empty: [`ProviderKind::default_base_url`].
    #[serde(default)]
    pub base_url: String,
    /// Empty: [`ProviderKind::default_model`].
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub thinking: Thinking,
    #[serde(default)]
    pub confirm: ConfirmPolicy,
    #[serde(default)]
    pub tools: ToolProfile,
    /// Added to the system prompt.
    #[serde(default)]
    pub instructions: String,
    /// Hide and refuse the cloud providers: nothing leaves this computer or its network.
    #[serde(default)]
    pub local_only: bool,
    /// The cloud providers the user agreed to send the document, screenshots and messages to.
    #[serde(default)]
    pub consented: Vec<ProviderKind>,
    /// Whether the user agreed to send speech to OpenAI's transcription service.
    #[serde(default)]
    pub stt_consented: bool,
    #[serde(default = "default_max_tool_turns")]
    pub max_tool_turns: u32,
    #[serde(default)]
    pub stt: SttConfig,
}

fn default_max_tool_turns() -> u32 {
    DEFAULT_MAX_TOOL_TURNS
}

impl Default for AiConfig {
    fn default() -> Self {
        AiConfig {
            provider: ProviderKind::default(),
            base_url: String::new(),
            model: String::new(),
            thinking: Thinking::default(),
            confirm: ConfirmPolicy::default(),
            tools: ToolProfile::default(),
            instructions: String::new(),
            local_only: false,
            consented: Vec::new(),
            stt_consented: false,
            max_tool_turns: DEFAULT_MAX_TOOL_TURNS,
            stt: SttConfig::default(),
        }
    }
}

impl AiConfig {
    pub fn base_url(&self) -> &str {
        non_empty(&self.base_url).unwrap_or(self.provider.default_base_url())
    }

    pub fn model(&self) -> &str {
        non_empty(&self.model).unwrap_or(self.provider.default_model())
    }

    /// Why the chat can't send now, if it can't: a cloud provider under "local only", or one
    /// the user hasn't agreed to.
    pub fn blocked(&self) -> Option<Blocked> {
        if !self.provider.is_cloud() {
            return None;
        }
        if self.local_only {
            return Some(Blocked::LocalOnly);
        }
        (!self.consented.contains(&self.provider)).then_some(Blocked::NeedsConsent(self.provider))
    }

    /// The same for speech.
    pub fn stt_blocked(&self) -> Option<Blocked> {
        if !self.stt.kind.is_cloud() {
            return None;
        }
        if self.local_only {
            return Some(Blocked::LocalOnly);
        }
        (!self.stt_consented).then_some(Blocked::NeedsSttConsent)
    }

    /// The providers to list: without the cloud ones under "local only".
    pub fn listed_providers(&self) -> Vec<ProviderKind> {
        ProviderKind::ALL
            .into_iter()
            .filter(|p| !(self.local_only && p.is_cloud()))
            .collect()
    }

    /// Reads the saved text; a file that doesn't parse gives the defaults (and says why).
    pub fn from_ron(text: &str) -> Result<AiConfig, String> {
        ron::from_str(text).map_err(|e| e.to_string())
    }

    pub fn to_ron(&self) -> String {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default()).unwrap_or_default()
    }
}

/// Why sending is held back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blocked {
    LocalOnly,
    NeedsConsent(ProviderKind),
    NeedsSttConsent,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_reads_as_the_defaults() {
        assert_eq!(AiConfig::from_ron("()").unwrap(), AiConfig::default());
    }

    #[test]
    fn settings_round_trip() {
        let c = AiConfig {
            provider: ProviderKind::Ollama,
            base_url: "http://192.168.1.20:11434/".into(),
            model: "qwen3:14b".into(),
            thinking: Thinking::High,
            confirm: ConfirmPolicy::Always,
            tools: ToolProfile::Model,
            instructions: "Answer briefly.".into(),
            local_only: true,
            consented: vec![ProviderKind::Anthropic],
            stt_consented: true,
            max_tool_turns: 5,
            stt: SttConfig {
                kind: SttKind::OpenAiCompatible,
                base_url: "http://gpu:8000/v1/".into(),
                model: "small".into(),
                language: "en".into(),
                send_at_once: false,
                space_mouse_button: Some(1),
            },
        };
        assert_eq!(AiConfig::from_ron(&c.to_ron()).unwrap(), c);
    }

    #[test]
    fn empty_fields_fall_back_to_the_providers_defaults() {
        let c = AiConfig {
            provider: ProviderKind::Ollama,
            model: "  ".into(),
            ..AiConfig::default()
        };
        assert_eq!(c.base_url(), "http://localhost:11434/");
        assert_eq!(c.model(), ProviderKind::Ollama.default_model());
    }

    #[test]
    fn cloud_providers_need_consent_and_are_refused_when_local_only() {
        let mut c = AiConfig::default();
        assert_eq!(
            c.blocked(),
            Some(Blocked::NeedsConsent(ProviderKind::Anthropic))
        );
        c.consented.push(ProviderKind::Anthropic);
        assert_eq!(c.blocked(), None);
        c.local_only = true;
        assert_eq!(c.blocked(), Some(Blocked::LocalOnly));
        assert!(!c.listed_providers().iter().any(|p| p.is_cloud()));
        c.provider = ProviderKind::Ollama;
        assert_eq!(c.blocked(), None);
    }

    #[test]
    fn codes_round_trip() {
        for p in ProviderKind::ALL {
            assert_eq!(ProviderKind::from_code(p.code()), Some(p));
        }
    }
}
