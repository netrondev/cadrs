//! The client's side of the line protocol: one adapter process, one request in flight, every
//! reply held to a time limit. Nothing here panics on a misbehaving adapter; a worker that dies
//! or runs out of time is started again for the next request, and its solids are gone.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use serde_json::{Value, json};

use crate::native::tol;
use crate::{KernelError, Result};

/// The protocol's major version this client speaks: an adapter of another is refused.
const MAJOR: &str = "1";

/// What an adapter says of its kernel (`hello`).
#[derive(Debug, Clone, PartialEq)]
pub struct Adapter {
    /// The kernel's name.
    pub name: String,
    /// The kernel's version.
    pub version: String,
    /// The linear tolerance declared for the kernel (mm).
    pub tolerance: f64,
    /// What the adapter set differently from the kernel's defaults, in words.
    pub configuration: String,
    /// The functions the kernel offers, by their protocol names.
    pub supports: Vec<String>,
}

/// A solid the worker holds: its handle, good only in the process (`run`) that issued it.
#[derive(Debug)]
pub(super) struct Held {
    id: u64,
    run: u64,
    /// How many solids are held, of any run.
    live: Arc<AtomicUsize>,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.live.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Why a request gave no value.
#[derive(Debug)]
pub(super) enum Failure {
    /// The worker that held one of the request's solids is gone: send the solid again.
    Stale,
    /// Anything else, as the kernel's error.
    Kernel(KernelError),
}

impl From<KernelError> for Failure {
    fn from(e: KernelError) -> Self {
        Self::Kernel(e)
    }
}

/// A running adapter process.
struct Process {
    child: Child,
    requests: Sender<String>,
    replies: Receiver<String>,
}

impl Drop for Process {
    fn drop(&mut self) {
        // (A worker exits when its stdin closes; one that hangs would not.)
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Process {
    fn start(command: &[String]) -> Result<Self> {
        let failed = |why: String| KernelError::OperationFailed(format!("the adapter {why}"));
        let (program, args) = command
            .split_first()
            .ok_or_else(|| KernelError::InvalidParameter("an adapter needs a command".into()))?;
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| failed(format!("{program:?} did not start: {e}")))?;
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(failed("has no pipes".into()));
        };
        // A thread for each pipe, so that a worker that stops reading (or writing) holds up
        // neither: the caller waits on a channel, with a time limit. Each ends with its pipe.
        let (requests, to_send) = channel::<String>();
        std::thread::spawn(move || {
            for line in to_send {
                if writeln!(stdin, "{line}")
                    .and_then(|()| stdin.flush())
                    .is_err()
                {
                    break;
                }
            }
        });
        let (reply, replies) = channel::<String>();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if reply.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            requests,
            replies,
        })
    }

    /// One request and its reply: `None` when the worker is gone, `Some(None)` when it ran out
    /// of time.
    fn ask(&self, request: &Value, limit: Duration) -> Option<Option<String>> {
        self.requests.send(request.to_string()).ok()?;
        match self.replies.recv_timeout(limit) {
            Ok(line) => Some(Some(line)),
            Err(RecvTimeoutError::Timeout) => Some(None),
            Err(RecvTimeoutError::Disconnected) => None,
        }
    }
}

/// The worker's state, under its lock.
#[derive(Default)]
struct Session {
    process: Option<Process>,
    /// Counts the sets of handles: it goes up whenever those before are gone.
    run: u64,
    /// Whether this run has issued any handle.
    issued: bool,
}

/// An adapter's worker, shared by a kernel and its forks.
pub(super) struct Worker {
    command: Vec<String>,
    limit: Duration,
    adapter: Adapter,
    session: Mutex<Session>,
    live: Arc<AtomicUsize>,
}

impl std::fmt::Debug for Worker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Worker")
            .field("command", &self.command)
            .field("adapter", &self.adapter)
            .finish_non_exhaustive()
    }
}

impl Worker {
    /// Starts the adapter and reads its `hello`.
    pub fn open(command: &[String], limit: Duration) -> Result<Self> {
        let process = Process::start(command)?;
        let hello = answer("hello", process.ask(&json!({"cmd": "hello"}), limit)).1?;
        let text = |k: &str| hello[k].as_str().unwrap_or_default().to_owned();
        let protocol = text("protocol");
        if protocol.split('.').next() != Some(MAJOR) {
            return Err(KernelError::OperationFailed(format!(
                "the adapter speaks protocol {protocol:?}, and cadrs version {MAJOR}"
            )));
        }
        let tolerance = hello["tolerance"].as_f64().filter(|t| *t > 0.0);
        let adapter = Adapter {
            name: text("name"),
            version: text("version"),
            tolerance: tolerance.ok_or_else(|| {
                KernelError::OperationFailed("the adapter declares no tolerance".into())
            })?,
            configuration: text("configuration"),
            supports: hello["supports"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s.as_str().map(str::to_owned))
                .collect(),
        };
        Ok(Self {
            command: command.to_vec(),
            limit,
            adapter,
            session: Mutex::new(Session {
                process: Some(process),
                ..Session::default()
            }),
            live: Arc::default(),
        })
    }

    pub fn adapter(&self) -> &Adapter {
        &self.adapter
    }

    pub fn offers(&self, function: &str) -> bool {
        self.adapter.supports.iter().any(|s| s == function)
    }

    /// Whether the worker that issued `held` still runs.
    pub fn holds(&self, held: &Held) -> bool {
        self.lock().run == held.run
    }

    fn lock(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Calls `function` with the fields `fields` makes of the handles of `solids`.
    pub fn call(
        &self,
        function: &'static str,
        solids: &[&Held],
        fields: &dyn Fn(&[u64]) -> Value,
    ) -> std::result::Result<Value, Failure> {
        self.run(&mut self.lock(), function, solids, fields)
    }

    /// [`Self::call`] for a function that returns solids (one, or a list of them).
    pub fn make(
        &self,
        function: &'static str,
        solids: &[&Held],
        fields: &dyn Fn(&[u64]) -> Value,
    ) -> std::result::Result<Vec<Held>, Failure> {
        // (One lock for the call and for taking its handles: no reset comes between.)
        let mut s = self.lock();
        let v = self.run(&mut s, function, solids, fields)?;
        let ids = match &v {
            Value::Array(a) => a.iter().map(Value::as_u64).collect(),
            one => one.as_u64().map(|x| vec![x]),
        };
        let ids: Vec<u64> =
            ids.ok_or_else(|| malformed(function, &format!("{v} where a solid belongs")))?;
        s.issued = true;
        self.live.fetch_add(ids.len(), Ordering::Relaxed);
        Ok(ids
            .into_iter()
            .map(|id| Held {
                id,
                run: s.run,
                live: self.live.clone(),
            })
            .collect())
    }

    fn run(
        &self,
        s: &mut Session,
        function: &'static str,
        solids: &[&Held],
        fields: &dyn Fn(&[u64]) -> Value,
    ) -> std::result::Result<Value, Failure> {
        if !self.offers(function) {
            return Err(KernelError::Unsupported(function).into());
        }
        // Nothing holds a solid of this run any more: the worker may let them all go (the
        // protocol frees them in no other way).
        if s.issued && self.live.load(Ordering::Relaxed) == 0 {
            self.send(s, "reset", &json!({"cmd": "reset"}))?;
            s.issued = false;
            s.run += 1;
        }
        if solids.iter().any(|h| h.run != s.run) {
            return Err(Failure::Stale);
        }
        let ids: Vec<u64> = solids.iter().map(|h| h.id).collect();
        let mut request = fields(&ids);
        // (JSON has no number that isn't finite: serde_json writes null for one.)
        if holds_null(&request) {
            return Err(KernelError::InvalidParameter(format!(
                "{function}: a number that isn't finite"
            ))
            .into());
        }
        request["cmd"] = function.into();
        Ok(self.send(s, function, &request)?)
    }

    /// Sends a request to the worker, started again if it is gone.
    fn send(&self, s: &mut Session, function: &'static str, request: &Value) -> Result<Value> {
        let process = match &mut s.process {
            Some(p) => p,
            gone => {
                s.run += 1;
                s.issued = false;
                gone.insert(Process::start(&self.command)?)
            }
        };
        let (alive, reply) = answer(function, process.ask(request, self.limit));
        if !alive {
            // Its handles are gone with it. (The next request starts another.)
            s.process = None;
            s.run += 1;
            s.issued = false;
        }
        reply
    }
}

fn malformed(function: &str, what: &str) -> KernelError {
    KernelError::OperationFailed(format!("{function}: the adapter answered {what}"))
}

/// The adapter's answer to `function` (see [`Process::ask`]), and whether the worker can go on.
fn answer(function: &'static str, line: Option<Option<String>>) -> (bool, Result<Value>) {
    let line = match line {
        Some(Some(line)) => line,
        Some(None) => {
            let why = format!("{function}: the adapter did not answer within its time limit");
            return (
                false,
                Err(KernelError::BudgetExhausted {
                    stage: "adapter",
                    why,
                }),
            );
        }
        None => {
            let why = format!("{function}: the adapter stopped");
            return (false, Err(KernelError::OperationFailed(why)));
        }
    };
    let Ok(Value::Object(mut reply)) = serde_json::from_str(&line) else {
        // (What it writes next may answer this request or the next one.)
        return (false, Err(malformed(function, "with no reply")));
    };
    if let Some(v) = reply.remove("ok") {
        return (true, Ok(v));
    }
    let text = |k: &str| reply.get(k).and_then(Value::as_str);
    let e = match (text("err"), text("crash")) {
        (Some(why), _) => {
            let why = format!("{function}: {why}");
            match text("kind") {
                Some("unsupported") => KernelError::Unsupported(function),
                Some("invalid") => KernelError::InvalidParameter(why),
                _ => KernelError::OperationFailed(why),
            }
        }
        (None, Some(why)) => {
            KernelError::OperationFailed(format!("{function}: the kernel crashed: {why}"))
        }
        _ => malformed(function, "with no value and no reason"),
    };
    (true, Err(e))
}

fn holds_null(v: &Value) -> bool {
    match v {
        Value::Null => true,
        Value::Array(a) => a.iter().any(holds_null),
        Value::Object(o) => o.values().any(holds_null),
        _ => false,
    }
}

/// The time limit of a call unless the session sets another.
pub(super) fn default_limit() -> Duration {
    Duration::from_secs(tol::ADAPTER_CALL_SECONDS)
}
