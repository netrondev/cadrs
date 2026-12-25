//! The same tools, served to an assistant inside the app (the chat panel, `cadrs_ai`) over an
//! in-memory pipe: no port is opened, and it works with the HTTP server off.
//!
//! [`channel`] gives the app its [`Requests`] (taken each frame beside the HTTP server's, and
//! answered the same way) and a [`Connector`] for the assistant's thread, whose
//! [`Connector::connect`] starts the server end and an MCP client on that thread's tokio
//! runtime.

use std::sync::{Mutex, mpsc};

use rmcp::model::{CallToolRequestParams, ContentBlock};
use rmcp::service::{RoleClient, RunningService};
use serde_json::Value;

use crate::{Cadrs, Request};

/// The size of the pipe's buffer: one MCP message usually fits (a screenshot streams through
/// in several).
const PIPE_BYTES: usize = 64 * 1024;

/// The calls waiting for the app.
pub struct Requests(Mutex<mpsc::Receiver<Request>>);

impl Requests {
    /// The next call waiting, if any.
    pub fn try_next(&self) -> Option<Request> {
        self.0.lock().ok()?.try_recv().ok()
    }
}

/// Connects an assistant's thread to the tools.
#[derive(Clone)]
pub struct Connector(mpsc::Sender<Request>);

/// A pair: what the app takes, and what the assistant connects with.
pub fn channel() -> (Requests, Connector) {
    let (tx, rx) = mpsc::channel();
    (Requests(Mutex::new(rx)), Connector(tx))
}

/// A tool as the client lists it.
#[derive(Debug, Clone)]
pub struct ToolInfo {
    pub name: String,
    pub description: String,
    pub schema: Value,
}

/// What a tool answered.
#[derive(Debug, Clone, Default)]
pub struct ToolAnswer {
    pub text: String,
    /// (MIME type, base64 data).
    pub images: Vec<(String, String)>,
    pub is_error: bool,
}

/// An MCP client connected to the tools.
pub struct ToolClient {
    client: RunningService<RoleClient, ()>,
}

impl Connector {
    /// Starts the server end and connects a client to it. Call from inside a tokio runtime with
    /// time enabled (the server times its calls out); both ends run on it.
    pub async fn connect(&self) -> Result<ToolClient, String> {
        let (server_io, client_io) = tokio::io::duplex(PIPE_BYTES);
        let handler = Cadrs::new(self.0.clone());
        tokio::spawn(async move {
            match rmcp::serve_server(handler, server_io).await {
                Ok(running) => {
                    let _ = running.waiting().await;
                }
                Err(e) => eprintln!("cadrs mcp (in-process): {e}"),
            }
        });
        let client = rmcp::serve_client((), client_io)
            .await
            .map_err(|e| e.to_string())?;
        Ok(ToolClient { client })
    }
}

impl ToolClient {
    /// Every tool, with its JSON schema.
    pub async fn list(&self) -> Result<Vec<ToolInfo>, String> {
        let tools = self
            .client
            .list_all_tools()
            .await
            .map_err(|e| e.to_string())?;
        Ok(tools
            .into_iter()
            .map(|t| ToolInfo {
                name: t.name.to_string(),
                description: t.description.map(|d| d.to_string()).unwrap_or_default(),
                schema: Value::Object((*t.input_schema).clone()),
            })
            .collect())
    }

    /// Calls a tool; a failure of the call itself comes back as an error answer.
    pub async fn call(&self, name: String, args: Value) -> ToolAnswer {
        let mut params = CallToolRequestParams::new(name);
        if let Value::Object(map) = args {
            params = params.with_arguments(map);
        }
        match self.client.call_tool(params).await {
            Ok(r) => {
                let mut a = ToolAnswer {
                    is_error: r.is_error.unwrap_or(false),
                    ..ToolAnswer::default()
                };
                for block in r.content {
                    match block {
                        ContentBlock::Text(t) => {
                            if !a.text.is_empty() {
                                a.text.push('\n');
                            }
                            a.text.push_str(&t.text);
                        }
                        ContentBlock::Image(i) => a.images.push((i.mime_type, i.data)),
                        _ => {}
                    }
                }
                a
            }
            Err(e) => ToolAnswer {
                text: e.to_string(),
                images: Vec::new(),
                is_error: true,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The client lists the tools and a call reaches the app's queue and comes back.
    #[test]
    fn a_call_goes_through_the_pipe_to_the_app_and_back() {
        let (requests, connector) = channel();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        // The "app": answers the first call it sees, for at most five seconds.
        let app = std::thread::spawn(move || {
            let start = std::time::Instant::now();
            while start.elapsed() < std::time::Duration::from_secs(5) {
                if let Some(r) = requests.try_next() {
                    let name = format!("{:?}", r.call);
                    r.reply(Ok(serde_json::json!({ "call": name })));
                    return true;
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            false
        });
        rt.block_on(async {
            let client = connector.connect().await.unwrap();
            let tools = client.list().await.unwrap();
            assert!(tools.iter().any(|t| t.name == "get_document"));
            assert!(tools.iter().all(|t| t.schema.is_object()));
            let a = client
                .call("get_document".into(), serde_json::json!({}))
                .await;
            assert!(!a.is_error, "{}", a.text);
            assert!(a.text.contains("GetDocument"), "{}", a.text);
        });
        assert!(app.join().unwrap());
    }
}
