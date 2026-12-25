//! The model: a conversation with one provider. [`Model`] is what the agent drives; [`GenaiModel`]
//! is the real one (through the `genai` crate), and [`ScriptedModel`] answers from a script for
//! tests. The conversation, with whatever each provider needs to continue it (Anthropic's signed
//! thinking blocks among them), lives inside the model.

use std::sync::Arc;

use futures::StreamExt;
use genai::adapter::AdapterKind;
use genai::chat::{
    ChatMessage, ChatOptions, ChatRequest, ChatStreamEvent, ContentPart, MessageContent,
    ReasoningEffort, Tool, ToolCall, ToolResponse,
};
use genai::resolver::{AuthData, Endpoint, ProviderConfig};
use genai::{ModelIden, ServiceTarget};
use serde_json::Value;

use crate::config::{AiConfig, ProviderKind, Thinking};
use crate::tools::{BoxFuture, Image, ToolOutput, ToolSpec};

/// A message of the user's.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct UserMessage {
    pub text: String,
    pub images: Vec<Image>,
}

/// A tool the model asked for.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolRequest {
    pub id: String,
    pub name: String,
    pub args: Value,
}

/// A piece of the answer as it streams.
#[derive(Debug, Clone, PartialEq)]
pub enum Delta {
    Text(String),
    Thinking(String),
}

/// Receives the deltas.
pub type DeltaSink<'a> = &'a (dyn Fn(Delta) + Send + Sync);

/// A conversation with a model.
pub trait Model: Send {
    fn push_user(&mut self, m: UserMessage);
    /// The answers to the tools the last step asked for, in its order.
    fn push_tool_results(&mut self, results: Vec<(ToolRequest, ToolOutput)>);
    /// Asks the model for its next step, streaming its text and thinking to `delta`, and gives
    /// the tools it wants run (none: it is done).
    fn step<'a>(
        &'a mut self,
        system: &'a str,
        tools: &'a [ToolSpec],
        delta: DeltaSink<'a>,
    ) -> BoxFuture<'a, Result<Vec<ToolRequest>, String>>;
}

/// An HTTPS client with rustls on ring and the Mozilla roots (no C build, as the rest of
/// cadrs' network code).
pub fn http_client() -> Result<reqwest::Client, String> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let tls = rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|e| e.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    reqwest::Client::builder()
        .tls_backend_preconfigured(tls)
        .build()
        .map_err(|e| e.to_string())
}

fn adapter(p: ProviderKind) -> AdapterKind {
    match p {
        ProviderKind::Anthropic => AdapterKind::Anthropic,
        ProviderKind::OpenAi | ProviderKind::OpenAiCompatible => AdapterKind::OpenAI,
        ProviderKind::Gemini => AdapterKind::Gemini,
        ProviderKind::Ollama => AdapterKind::Ollama,
    }
}

/// A base URL as genai joins paths to it: ending in `/`.
fn endpoint(url: &str) -> Endpoint {
    let url = url.trim();
    if url.ends_with('/') {
        Endpoint::from_owned(url.to_string())
    } else {
        Endpoint::from_owned(format!("{url}/"))
    }
}

fn client() -> Result<genai::Client, String> {
    genai::Client::builder()
        .with_reqwest(http_client()?)
        .build()
        .map_err(|e| e.to_string())
}

/// The models a provider offers (for the Preferences' list, and "Test connection").
pub async fn list_models(config: &AiConfig, key: Option<String>) -> Result<Vec<String>, String> {
    let client = client()?;
    let pc = ProviderConfig::from_endpoint(endpoint(config.base_url()))
        .with_auth(AuthData::from_single(key.unwrap_or_default()));
    let mut names = client
        .all_model_names(adapter(config.provider), pc)
        .await
        .map_err(|e| e.to_string())?;
    names.sort();
    names.dedup();
    Ok(names)
}

/// A real model through genai.
pub struct GenaiModel {
    client: genai::Client,
    target: ServiceTarget,
    options: ChatOptions,
    history: Vec<ChatMessage>,
}

impl GenaiModel {
    /// A conversation with the configured provider and model; `key` its API key, if any.
    pub fn new(config: &AiConfig, key: Option<String>) -> Result<GenaiModel, String> {
        let kind = adapter(config.provider);
        let target = ServiceTarget {
            endpoint: endpoint(config.base_url()),
            auth: AuthData::from_single(key.unwrap_or_default()),
            model: ModelIden::new(kind, config.model().to_string()),
        };
        let mut options = ChatOptions::default()
            .with_capture_content(true)
            .with_capture_tool_calls(true)
            .with_capture_reasoning_content(true)
            .with_normalize_reasoning_content(true);
        // Local servers take no effort setting, and some refuse one.
        if config.provider.is_cloud() {
            options = match config.thinking {
                Thinking::Off => options,
                Thinking::Low => options.with_reasoning_effort(ReasoningEffort::Low),
                Thinking::Medium => options.with_reasoning_effort(ReasoningEffort::Medium),
                Thinking::High => options.with_reasoning_effort(ReasoningEffort::High),
            };
        }
        Ok(GenaiModel {
            client: client()?,
            target,
            options,
            history: Vec::new(),
        })
    }

    /// Seeds the conversation with earlier turns as plain text (a reloaded session).
    pub fn with_history(mut self, turns: &[(bool, String)]) -> Self {
        for (user, text) in turns {
            self.history.push(if *user {
                ChatMessage::user(text.clone())
            } else {
                ChatMessage::assistant(text.clone())
            });
        }
        self
    }
}

fn image_part(i: &Image) -> ContentPart {
    ContentPart::from_binary_base64(i.mime.clone(), i.base64.clone(), None)
}

fn genai_tool(t: &ToolSpec) -> Tool {
    Tool::new(t.name.clone())
        .with_description(t.description.clone())
        .with_schema(t.schema.clone())
}

impl Model for GenaiModel {
    fn push_user(&mut self, m: UserMessage) {
        let mut parts: Vec<ContentPart> = m.images.iter().map(image_part).collect();
        if !m.text.is_empty() || parts.is_empty() {
            parts.push(ContentPart::from_text(m.text));
        }
        self.history
            .push(ChatMessage::user(MessageContent::from_parts(parts)));
    }

    fn push_tool_results(&mut self, results: Vec<(ToolRequest, ToolOutput)>) {
        let mut images = Vec::new();
        for (req, out) in results {
            let text = if out.is_error {
                format!("Error: {}", out.text)
            } else if out.text.is_empty() && !out.images.is_empty() {
                "(image attached below)".to_string()
            } else {
                out.text
            };
            self.history.push(ChatMessage::tool(
                ToolResponse::new(req.id.clone(), text).with_fn_name(req.name.clone()),
            ));
            images.extend(out.images.into_iter().map(|i| (req.name.clone(), i)));
        }
        // Tool answers are text to every provider: the pictures follow as a user message.
        if !images.is_empty() {
            let mut parts = vec![ContentPart::from_text(format!(
                "The image(s) returned by {}:",
                images
                    .iter()
                    .map(|(n, _)| n.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))];
            parts.extend(images.iter().map(|(_, i)| image_part(i)));
            self.history
                .push(ChatMessage::user(MessageContent::from_parts(parts)));
        }
    }

    fn step<'a>(
        &'a mut self,
        system: &'a str,
        tools: &'a [ToolSpec],
        delta: DeltaSink<'a>,
    ) -> BoxFuture<'a, Result<Vec<ToolRequest>, String>> {
        Box::pin(async move {
            let mut req = ChatRequest::new(self.history.clone());
            if !system.is_empty() {
                req = req.with_system(system.to_string());
            }
            if !tools.is_empty() {
                req = req.with_tools(tools.iter().map(genai_tool));
            }
            let res = self
                .client
                .exec_chat_stream(self.target.clone(), req, Some(&self.options))
                .await
                .map_err(|e| e.to_string())?;
            let mut stream = res.stream;
            let mut text = String::new();
            let mut chunks: Vec<ToolCall> = Vec::new();
            let mut end = None;
            while let Some(ev) = stream.next().await {
                match ev.map_err(|e| e.to_string())? {
                    ChatStreamEvent::Chunk(c) => {
                        text.push_str(&c.content);
                        delta(Delta::Text(c.content));
                    }
                    ChatStreamEvent::ReasoningChunk(c) => delta(Delta::Thinking(c.content)),
                    ChatStreamEvent::ToolCallChunk(c) => chunks.push(c.tool_call),
                    ChatStreamEvent::End(e) => end = Some(e),
                    ChatStreamEvent::Start
                    | ChatStreamEvent::ThoughtSignatureChunk(_)
                    | ChatStreamEvent::Heartbeat => {}
                }
            }
            // The captured content carries what continues the conversation (signed thinking,
            // text and tool calls, in the provider's order); without it, what streamed.
            let content = end.and_then(|e| e.captured_content).unwrap_or_else(|| {
                let mut c = MessageContent::from_text(text);
                if !chunks.is_empty() {
                    c.extend(MessageContent::from_tool_calls(merge_chunks(chunks)));
                }
                c
            });
            let calls: Vec<ToolRequest> = content
                .tool_calls()
                .into_iter()
                .map(|c| ToolRequest {
                    id: c.call_id.clone(),
                    name: c.fn_name.clone(),
                    args: c.fn_arguments.clone(),
                })
                .collect();
            if !content.parts().is_empty() {
                self.history.push(ChatMessage::assistant(content));
            }
            Ok(calls)
        })
    }
}

/// Tool-call chunks as whole calls: one per id, the last chunk's arguments (genai sends each
/// call's arguments whole by the time its chunk repeats).
fn merge_chunks(chunks: Vec<ToolCall>) -> Vec<ToolCall> {
    let mut out: Vec<ToolCall> = Vec::new();
    for c in chunks {
        match out.iter_mut().find(|o| o.call_id == c.call_id) {
            Some(o) => *o = c,
            None => out.push(c),
        }
    }
    out
}

/// What a scripted model does on one step.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptStep {
    pub thinking: String,
    pub text: String,
    pub calls: Vec<ToolRequest>,
}

/// A model that answers from a script (tests, and the scenario harness): each step streams its
/// thinking and text, then asks for its tools. Past the script's end it says nothing more.
#[derive(Default)]
pub struct ScriptedModel {
    pub steps: std::collections::VecDeque<ScriptStep>,
    /// What it was sent, for tests to check: user texts and tool result texts.
    pub seen: Arc<std::sync::Mutex<Vec<String>>>,
    /// How long each step takes (to test Stop).
    pub delay: std::time::Duration,
}

impl Model for ScriptedModel {
    fn push_user(&mut self, m: UserMessage) {
        if let Ok(mut s) = self.seen.lock() {
            s.push(format!("user: {}", m.text));
        }
    }

    fn push_tool_results(&mut self, results: Vec<(ToolRequest, ToolOutput)>) {
        if let Ok(mut s) = self.seen.lock() {
            for (r, o) in results {
                s.push(format!("tool {}: {}", r.name, o.text));
            }
        }
    }

    fn step<'a>(
        &'a mut self,
        _system: &'a str,
        _tools: &'a [ToolSpec],
        delta: DeltaSink<'a>,
    ) -> BoxFuture<'a, Result<Vec<ToolRequest>, String>> {
        Box::pin(async move {
            if !self.delay.is_zero() {
                tokio::time::sleep(self.delay).await;
            }
            let Some(s) = self.steps.pop_front() else {
                return Ok(Vec::new());
            };
            if !s.thinking.is_empty() {
                delta(Delta::Thinking(s.thinking));
            }
            if !s.text.is_empty() {
                delta(Delta::Text(s.text));
            }
            Ok(s.calls)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoints_end_in_a_slash() {
        assert_eq!(endpoint("http://h:1/v1").base_url(), "http://h:1/v1/");
        assert_eq!(endpoint("http://h:1/v1/").base_url(), "http://h:1/v1/");
    }

    #[test]
    fn repeated_tool_chunks_merge_by_id() {
        let c = |id: &str, a: i32| ToolCall {
            call_id: id.into(),
            fn_name: "f".into(),
            fn_arguments: serde_json::json!({ "a": a }),
            thought_signatures: None,
        };
        let m = merge_chunks(vec![c("1", 1), c("2", 2), c("1", 3)]);
        assert_eq!(m.len(), 2);
        assert_eq!(m[0].fn_arguments, serde_json::json!({ "a": 3 }));
    }

    #[test]
    fn the_https_client_builds_without_a_system_provider() {
        http_client().unwrap();
    }
}
