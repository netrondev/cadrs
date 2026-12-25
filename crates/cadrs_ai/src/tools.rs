//! The tools the assistant may call: what it is told about them ([`ToolSpec`]), what they answer
//! ([`ToolOutput`]), who runs them ([`ToolHost`], in the app the MCP server's own tools served
//! in-process), which a [`ToolProfile`] shows, and which need the user's yes first.

use std::future::Future;
use std::pin::Pin;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{ConfirmPolicy, ToolProfile};

/// A boxed future, for the object-safe traits here.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A tool as the model is told about it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    /// Its parameters' JSON schema (an object schema).
    pub schema: Value,
}

/// A PNG, as a tool answers one (a screenshot) or the user attaches one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Image {
    /// `image/png`, `image/jpeg`, …
    pub mime: String,
    /// The file's bytes, base64.
    pub base64: String,
}

/// What a tool answered.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ToolOutput {
    pub text: String,
    pub images: Vec<Image>,
    /// The tool failed (the text says why).
    pub is_error: bool,
}

impl ToolOutput {
    pub fn text(text: impl Into<String>) -> ToolOutput {
        ToolOutput {
            text: text.into(),
            ..ToolOutput::default()
        }
    }

    pub fn error(text: impl Into<String>) -> ToolOutput {
        ToolOutput {
            text: text.into(),
            images: Vec::new(),
            is_error: true,
        }
    }
}

/// Runs the tools.
pub trait ToolHost: Send + Sync {
    /// Every tool it has.
    fn tools(&self) -> BoxFuture<'_, Result<Vec<ToolSpec>, String>>;
    /// Runs one; a failure is an error output the model reads, not an `Err`.
    fn call(&self, name: String, args: Value) -> BoxFuture<'_, ToolOutput>;
}

/// No tools (a chat without the app, and tests).
pub struct NoTools;

impl ToolHost for NoTools {
    fn tools(&self) -> BoxFuture<'_, Result<Vec<ToolSpec>, String>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn call(&self, name: String, _args: Value) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move { ToolOutput::error(format!("no tool {name}")) })
    }
}

/// Tools that only look: they change neither the document nor the files.
pub fn is_read_only(name: &str) -> bool {
    name.starts_with("get_")
        || name.starts_with("list_")
        || matches!(
            name,
            "screenshot"
                | "show_feature"
                | "show_section"
                | "open_tab"
                | "place_in_vr"
                | "highlight"
        )
}

/// Tools that ask every time, whatever the policy: they remove work, reach outside the
/// document (files on disk, the app's settings, scripts), or put back an older version.
pub fn always_asks(name: &str) -> bool {
    name.starts_with("delete_")
        || name.starts_with("import_")
        || name.starts_with("export_")
        || matches!(
            name,
            "restore_version" | "set_preferences" | "run_scenario" | "remove_footprint"
        )
}

/// Whether `name` needs a yes before it runs, under `policy`.
pub fn needs_confirmation(name: &str, policy: ConfirmPolicy) -> bool {
    if always_asks(name) {
        return true;
    }
    match policy {
        ConfirmPolicy::Never => false,
        ConfirmPolicy::Edits => !is_read_only(name),
        ConfirmPolicy::Always => true,
    }
}

fn is_cam(name: &str) -> bool {
    name.contains("cam") || name.contains("machine")
}

fn is_board(name: &str) -> bool {
    name.contains("board") || name.contains("footprint") || name.contains("outline")
}

/// Whether a profile shows `name`.
pub fn in_profile(name: &str, profile: ToolProfile) -> bool {
    match profile {
        ToolProfile::All => true,
        ToolProfile::View => is_read_only(name) && name != "run_scenario",
        ToolProfile::Model => !is_cam(name) && !is_board(name),
        ToolProfile::Cam => is_read_only(name) || is_cam(name) || name == "undo",
    }
}

/// The tools a profile shows, in their order.
pub fn filter(tools: Vec<ToolSpec>, profile: ToolProfile) -> Vec<ToolSpec> {
    tools
        .into_iter()
        .filter(|t| in_profile(&t.name, profile))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_never_asks_under_edits_and_removing_always_asks() {
        assert!(!needs_confirmation("get_document", ConfirmPolicy::Edits));
        assert!(!needs_confirmation("screenshot", ConfirmPolicy::Edits));
        assert!(needs_confirmation("extrude", ConfirmPolicy::Edits));
        assert!(!needs_confirmation("extrude", ConfirmPolicy::Never));
        for t in [
            "delete_feature",
            "delete_tab",
            "restore_version",
            "set_preferences",
            "import_file",
            "export_step",
            "run_scenario",
        ] {
            assert!(needs_confirmation(t, ConfirmPolicy::Never), "{t}");
        }
        assert!(needs_confirmation("get_document", ConfirmPolicy::Always));
    }

    #[test]
    fn profiles_narrow_the_tools() {
        assert!(in_profile("get_cam", ToolProfile::View));
        assert!(!in_profile("extrude", ToolProfile::View));
        assert!(in_profile("extrude", ToolProfile::Model));
        assert!(!in_profile("jog_machine", ToolProfile::Model));
        assert!(!in_profile("derive_board", ToolProfile::Model));
        assert!(in_profile("jog_machine", ToolProfile::Cam));
        assert!(!in_profile("extrude", ToolProfile::Cam));
        assert!(in_profile("derive_board", ToolProfile::All));
    }
}
