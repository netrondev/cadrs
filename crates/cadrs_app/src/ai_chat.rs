//! The AI chat (the top bar's robot menu › **Chat**): a panel on the right of the window where
//! the user talks to an assistant that works the app through the same tools external assistants
//! get over MCP, served in-process ([`cadrs_mcp::in_process`]), so no port is opened.
//!
//! - **The transcript** shows the user's messages (with their pictures), the assistant's
//!   answers, its thinking (open while it streams, then folded), its tool calls as cards (folded;
//!   one waiting for the user's yes shows **Allow** and **Deny**), errors, and after a turn that
//!   changed the document **Undo this turn**.
//! - **Autoscroll**: the transcript follows new content while it is scrolled to the bottom. A
//!   scroll up lets go; new content then shows a small **New activity ↓** pill at the bottom,
//!   which scrolls to the end and follows again. Only the user's scrolling changes this, never
//!   the content growing ([`follow_end`]).
//! - **The input**: Enter sends, Shift+Enter starts a new line; the mic button records (the
//!   `voice-input` feature) and sends what was said; **+** attaches files: pictures go to the
//!   model as images (thumbnails in the chat), text files as text. Pictures dropped on the panel
//!   or pasted (Ctrl+V) are attached too.
//! - **One turn, one undo step**: what the assistant changed in one turn is joined into one
//!   undo step where it can be, and **Undo this turn** takes it all back.
//! - The settings are Preferences › AI assistants › AI chat ([`AiSettings`], `ai.ron` beside the
//!   preferences; API keys in the keyring or a private file, [`cadrs_ai::secrets`]).
//!
//! Not in the browser build.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};

use bevy::asset::RenderAssetUsages;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::text::{FontWeight, LineBreak};
use bevy::ui::ScrollPosition;
use cadrs_ai::config::{Blocked, ProviderKind};
use cadrs_ai::markdown::{self, Block, Run};
use cadrs_ai::model::{GenaiModel, UserMessage};
use cadrs_ai::secrets::Secrets;
use cadrs_ai::tools::{BoxFuture, Image as AiImage, ToolHost, ToolOutput, ToolSpec};
use cadrs_ai::transcript::{Change, Entry, Outcome, ToolStatus, TurnId};
use cadrs_ai::{Agent, AiConfig, Transcript};
use cadrs_mcp::in_process::{Connector, ToolClient};
use cadrs_ui::i18n::{tr, tr_with};
use cadrs_ui::input::TextSubmit;
use cadrs_ui::prelude::*;
use cadrs_ui::scrollbar::{WheelScroll, vertical_scrollbar};

use crate::DocumentStore;

pub struct AiChatPlugin;

impl Plugin for AiChatPlugin {
    fn build(&self, app: &mut App) {
        let (requests, connector) = cadrs_mcp::in_process::channel();
        app.insert_resource(crate::mcp::InProcessMcp(requests))
            .insert_resource(AiChat::new(connector))
            .init_resource::<AiSettings>()
            .init_resource::<AiContextNotes>()
            .init_resource::<ChatThumbs>()
            // The store is opened after start-up: read the settings once it is.
            .add_systems(
                PreUpdate,
                load_settings.run_if(resource_exists_and_changed::<DocumentStore>),
            )
            .add_systems(
                Update,
                (
                    pump_events,
                    poll_transcription,
                    take_picked_files,
                    paste_image,
                    sync_panel,
                    sync_entries,
                    sync_footer,
                    show_level,
                )
                    .chain(),
            )
            .add_systems(PostUpdate, follow_end.after(bevy::ui::UiSystems::Layout))
            .add_message::<crate::spacemouse::SpaceMouseButton>()
            .add_systems(Update, (script_commands, push_to_talk))
            .add_observer(on_activate)
            .add_observer(on_submit)
            .add_observer(on_resize_drag);
    }
}

// -------------------------------------------------------------------------------------------
// Settings

/// The AI chat's settings, saved as `ai.ron` beside the preferences.
#[derive(Resource, Default)]
pub struct AiSettings {
    pub config: AiConfig,
    /// The store root the file lives in (none without a store: tests).
    root: Option<PathBuf>,
    /// Keys in the private file only, never the system keyring ([`NoKeyring`]).
    file_keys: bool,
}

/// Scenarios and headless runs keep keys in their own store's file: they never read or write
/// the user's keyring.
#[derive(Resource)]
pub struct NoKeyring;

impl AiSettings {
    const FILE: &'static str = "ai.ron";

    /// Saves the settings (nothing without a store).
    pub fn save(&self) {
        let Some(root) = &self.root else { return };
        let path = root.join(Self::FILE);
        let tmp = path.with_extension("tmp");
        let saved = cadrs_fs::create_dir_all(root)
            .and_then(|()| cadrs_fs::write(&tmp, self.config.to_ron()))
            .and_then(|()| cadrs_fs::rename(&tmp, &path));
        if let Err(e) = saved {
            warn!("cannot save the AI chat settings: {e}");
        }
    }

    /// The key store, beside the settings.
    pub fn secrets(&self) -> Option<Secrets> {
        let root = self.root.as_deref()?;
        Some(if self.file_keys {
            Secrets::file_only(root)
        } else {
            Secrets::new(root)
        })
    }

    /// The chat provider's key: stored, or from its environment variable.
    pub fn provider_key(&self) -> Option<String> {
        self.secrets()?.provider_key(self.config.provider)
    }

    /// The speech-to-text service's key.
    pub fn stt_key(&self) -> Option<String> {
        let kind = self.config.stt.kind;
        let env = match kind {
            cadrs_ai::config::SttKind::OpenAi | cadrs_ai::config::SttKind::Off => {
                Some("OPENAI_API_KEY")
            }
            cadrs_ai::config::SttKind::OpenAiCompatible => None,
        };
        self.secrets()?.get(kind.secret_name(), env).map(|(k, _)| k)
    }
}

fn load_settings(
    store: Option<Res<DocumentStore>>,
    no_keyring: Option<Res<NoKeyring>>,
    mut settings: ResMut<AiSettings>,
) {
    settings.file_keys = no_keyring.is_some();
    let Some(store) = store else { return };
    let root = store.0.root().to_path_buf();
    if settings.root.as_ref() == Some(&root) {
        return;
    }
    settings.config = AiConfig::default();
    if let Ok(text) = cadrs_fs::read_to_string(root.join(AiSettings::FILE)) {
        match AiConfig::from_ron(&text) {
            Ok(c) => settings.config = c,
            Err(e) => warn!("the AI chat settings don't read ({e}); using the defaults"),
        }
    }
    settings.root = Some(root);
}

/// Changes the settings and saves them; the next message uses them.
pub fn set_config(world: &mut World, f: impl FnOnce(&mut AiConfig)) {
    let mut s = world.resource_mut::<AiSettings>();
    f(&mut s.config);
    s.save();
    let config = s.config.clone();
    if let Some(agent) = &world.resource::<AiChat>().agent {
        agent.set_settings(cadrs_ai::agent_settings(&config));
    }
}

/// The AI chat's settings as Preferences shows them until Apply: the settings, and the keys
/// typed (empty: keep the stored one).
#[derive(Clone, PartialEq, Default)]
pub struct AiDraft {
    pub config: AiConfig,
    pub key: String,
    pub stt_key: String,
}

/// The keys typed are never printed.
impl std::fmt::Debug for AiDraft {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiDraft")
            .field("config", &self.config)
            .field("key", &(!self.key.is_empty()).then_some("…"))
            .field("stt_key", &(!self.stt_key.is_empty()).then_some("…"))
            .finish()
    }
}

/// The settings in force, for Preferences to edit.
pub fn draft(world: &World) -> AiDraft {
    AiDraft {
        config: world
            .get_resource::<AiSettings>()
            .map(|s| s.config.clone())
            .unwrap_or_default(),
        ..AiDraft::default()
    }
}

/// Preferences' Apply: the settings saved, and the keys typed stored.
pub fn apply_draft(world: &mut World, d: &AiDraft) -> Result<(), String> {
    let Some(settings) = world.get_resource::<AiSettings>() else {
        return Ok(());
    };
    if let Some(secrets) = settings.secrets() {
        if !d.key.trim().is_empty() {
            secrets
                .set(d.config.provider.code(), d.key.trim())
                .map_err(|e| e.to_string())?;
        }
        if !d.stt_key.trim().is_empty() {
            secrets
                .set(d.config.stt.kind.secret_name(), d.stt_key.trim())
                .map_err(|e| e.to_string())?;
        }
    }
    let config = d.config.clone();
    set_config(world, move |c| *c = config);
    Ok(())
}

/// Forgets the stored key of a provider (`stt`: of the speech service).
pub fn forget_key(world: &mut World, config: &AiConfig, stt: bool) {
    if let Some(secrets) = world.resource::<AiSettings>().secrets() {
        let code = if stt {
            config.stt.kind.secret_name()
        } else {
            config.provider.code()
        };
        let _ = secrets.remove(code);
    }
}

/// Where a key is kept now, said for Preferences.
pub fn key_status(world: &World, config: &AiConfig, stt: bool) -> String {
    use cadrs_ai::secrets::KeySource;
    let Some(secrets) = world
        .get_resource::<AiSettings>()
        .and_then(AiSettings::secrets)
    else {
        return String::new();
    };
    let found = if stt {
        let env = match config.stt.kind {
            cadrs_ai::config::SttKind::OpenAiCompatible => None,
            _ => Some("OPENAI_API_KEY"),
        };
        secrets.get(config.stt.kind.secret_name(), env)
    } else {
        secrets.get(config.provider.code(), config.provider.key_env())
    };
    match found {
        None => tr("ai-prefs-key-none"),
        Some((_, KeySource::Keyring)) => tr("ai-prefs-key-keyring"),
        Some((_, KeySource::File)) => tr("ai-prefs-key-file"),
        Some((_, KeySource::Env)) => tr("ai-prefs-key-env"),
    }
}

/// Lines other parts of the app add to what the assistant is told with each message (the VR
/// session, what the controller points at), by topic.
#[derive(Resource, Default)]
pub struct AiContextNotes(pub BTreeMap<&'static str, String>);

// -------------------------------------------------------------------------------------------
// State

/// A file waiting to go with the next message.
#[derive(Debug, Clone)]
pub enum Attachment {
    Image { name: String, image: AiImage },
    Text { name: String, text: String },
}

impl Attachment {
    fn name(&self) -> &str {
        match self {
            Attachment::Image { name, .. } | Attachment::Text { name, .. } => name,
        }
    }
}

/// Where voice input stands.
#[derive(Default)]
enum Voice {
    #[default]
    Idle,
    /// Recording; `push` while push-to-talk holds it (released, it sends).
    #[cfg(feature = "voice-input")]
    Recording {
        recorder: cadrs_ai::mic::Recorder,
        push: bool,
    },
    /// The recording is being turned into text. (Never, without a microphone.)
    #[cfg_attr(not(feature = "voice-input"), allow(dead_code))]
    Transcribing(Mutex<mpsc::Receiver<Result<String, String>>>),
}

/// The chat.
#[derive(Resource)]
pub struct AiChat {
    pub open: bool,
    /// The panel's width (px), dragged at its left edge.
    pub width: f32,
    pub transcript: Transcript,
    agent: Option<Agent>,
    /// The settings the agent was made with (a new provider, model, URL or key needs a new one).
    agent_for: Option<(AiConfig, Option<String>)>,
    connector: Connector,
    pub pending: Vec<Attachment>,
    /// Follow new content (see the module docs).
    stick: bool,
    /// Something arrived while not following.
    unseen: bool,
    /// The transcript's scroll as last seen or put after layout (another is the user's).
    scrolled_to: Option<f32>,
    /// Entries the user opened or closed (thinking and tool cards), by index.
    toggled: HashSet<usize>,
    /// The undo stack at each turn's start: its history's id and depth.
    turn_marks: HashMap<TurnId, (u64, usize)>,
    /// The turns' prompts, for their undo step's label.
    turn_prompts: HashMap<TurnId, String>,
    /// Changes to draw.
    dirty: Vec<Change>,
    /// Redraw the whole transcript.
    rebuild: bool,
    voice: Voice,
    /// A line under the input (why sending failed, what the microphone is doing).
    status: Option<String>,
    /// The collaboration voice was muted for recording (and is unmuted after).
    #[cfg_attr(not(feature = "voice-input"), allow(dead_code))]
    muted_collab: bool,
    /// The text field that had the focus when the user started talking (not the chat's): what
    /// they say is typed into it (dictating a comment, a name) instead of sent to the assistant.
    dictate: Option<Entity>,
    /// The agent answers from a script (`Custom("ai-chat-scripted")` in a scenario): no
    /// provider, key or consent is asked for.
    scripted: bool,
}

impl AiChat {
    fn new(connector: Connector) -> Self {
        AiChat {
            open: false,
            width: DEFAULT_WIDTH,
            transcript: Transcript::default(),
            agent: None,
            agent_for: None,
            connector,
            pending: Vec::new(),
            stick: true,
            unseen: false,
            scrolled_to: None,
            toggled: HashSet::new(),
            turn_marks: HashMap::new(),
            turn_prompts: HashMap::new(),
            dirty: Vec::new(),
            rebuild: true,
            voice: Voice::Idle,
            status: None,
            muted_collab: false,
            dictate: None,
            scripted: false,
        }
    }

    /// Whether the assistant is working on a turn.
    pub fn busy(&self) -> bool {
        self.transcript.busy.is_some()
    }

    /// Whether the mic is recording.
    pub fn recording(&self) -> bool {
        #[cfg(feature = "voice-input")]
        return matches!(self.voice, Voice::Recording { .. });
        #[cfg(not(feature = "voice-input"))]
        false
    }

    pub fn transcribing(&self) -> bool {
        matches!(self.voice, Voice::Transcribing(_))
    }

    /// Whether an entry shows open: thinking while it streams, then folded; tool cards folded,
    /// except one waiting for the user; the user's toggle flips that.
    fn expanded(&self, i: usize) -> bool {
        let default = match self.transcript.entries.get(i) {
            Some(Entry::Thinking { streaming, .. }) => *streaming,
            Some(Entry::Tool { status, .. }) => *status == ToolStatus::AwaitingConfirm,
            _ => false,
        };
        default != self.toggled.contains(&i)
    }
}

/// The panel's width at first, and the least and most it may be dragged to.
const DEFAULT_WIDTH: f32 = 380.0;
const MIN_WIDTH: f32 = 280.0;
const MAX_WIDTH: f32 = 900.0;
/// The gap between the panel and the window's edges.
const EDGE_GAP: f32 = 8.0;
/// Above the dialogs' layer's floor, below dialogs, menus and tooltips (`cadrs_ui::z`).
const PANEL_Z: i32 = cadrs_ui::z::DIALOG / 2;
/// How near the end (logical px) still counts as at the end: about a line.
const AT_END_SLACK: f32 = 24.0;
/// The longest side of a picture sent to the model (larger ones are scaled down): what the
/// providers resize to themselves, so nothing is lost and less is sent.
const IMAGE_SEND_MAX_SIDE: u32 = 1568;
/// The longest side of a thumbnail (px).
const THUMB_SIDE: u32 = 160;
/// The largest text file attached as text (bytes): more is cut there.
const TEXT_ATTACH_MAX: usize = 200_000;
/// The most characters of a tool's answer shown in its card (the model gets all of it).
const TOOL_TEXT_SHOWN: usize = 4000;

// -------------------------------------------------------------------------------------------
// Opening, sending, stopping

/// Opens the panel, or closes it.
pub fn toggle(world: &mut World) {
    let mut chat = world.resource_mut::<AiChat>();
    chat.open = !chat.open;
    if chat.open {
        chat.stick = true;
        chat.scrolled_to = None;
        chat.unseen = false;
        chat.rebuild = true;
    }
}

/// Opens the panel.
pub fn open(world: &mut World) {
    if !world.resource::<AiChat>().open {
        toggle(world);
    }
}

/// The input field's text.
/// The focused text field other than the chat's own: where speech is dictated into.
fn dictation_field(world: &mut World) -> Option<Entity> {
    // In VR, the value the number pad is for, touched or not.
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(value) = crate::xr::keypad::dictate_into(world) {
        return Some(value);
    }
    let focused = world
        .get_resource::<bevy::input_focus::InputFocus>()?
        .get()?;
    let e = world.get_entity(focused).ok()?;
    (e.contains::<cadrs_ui::input::TextInputField>()
        && e.get::<Name>()
            .is_none_or(|n| n.as_str() != "ai-chat-input-field"))
    .then_some(focused)
}

fn input_text(world: &mut World) -> String {
    let mut q = world.query::<(&Name, &bevy::text::EditableText)>();
    q.iter(world)
        .find(|(n, _)| n.as_str() == "ai-chat-input-field")
        .map(|(_, t)| t.value().to_string())
        .unwrap_or_default()
}

/// What the app knows now, for the system prompt.
fn context(world: &mut World) -> String {
    let mut lines = vec!["Units: millimetres.".to_string()];
    if let Some(doc) = world.get_resource::<crate::ActiveDocument>() {
        if doc.meta.is_some() {
            lines.push(format!("Open document: \"{}\".", doc.doc.name));
        }
        if let Some(e) = doc.active.and_then(|id| doc.doc.element(id)) {
            lines.push(format!("Open tab: \"{}\" ({:?}).", e.name, e.kind));
        }
        if doc.read_only.is_some() {
            lines.push("The document is view-only: changes are refused.".into());
        }
    } else {
        lines.push("No document is open (the documents page).".into());
    }
    if let Some(sel) = world.get_resource::<crate::viewport::Selection>()
        && !sel.0.is_empty()
    {
        lines.push(format!(
            "The user has {} item(s) selected in the 3D view (get_selection lists them).",
            sel.0.len()
        ));
    }
    for note in world.resource::<AiContextNotes>().0.values() {
        lines.push(note.clone());
    }
    format!("Context now:\n{}", lines.join("\n"))
}

/// Sends `text` (and the pending attachments) as the user's message. `spoken`: said aloud.
pub fn send(world: &mut World, text: String, spoken: bool) {
    let text = text.trim().to_string();
    let pending = std::mem::take(&mut world.resource_mut::<AiChat>().pending);
    if text.is_empty() && pending.is_empty() {
        return;
    }
    let config = world.resource::<AiSettings>().config.clone();
    let scripted = world.resource::<AiChat>().scripted;
    if let Some(why) = config.blocked().filter(|_| !scripted) {
        world.resource_mut::<AiChat>().pending = pending;
        world.resource_mut::<AiChat>().status = Some(blocked_text(why));
        open(world);
        return;
    }
    if world.resource::<AiChat>().busy() {
        // One turn at a time: the message waits in the input.
        world.resource_mut::<AiChat>().pending = pending;
        world.resource_mut::<AiChat>().status = Some(tr("ai-chat-busy"));
        return;
    }
    let key = world.resource::<AiSettings>().provider_key();
    if config.provider.needs_key() && key.is_none() && !scripted {
        world.resource_mut::<AiChat>().pending = pending;
        world.resource_mut::<AiChat>().status = Some(tr_with(
            "ai-chat-needs-key",
            &[("provider", config.provider.label())],
        ));
        open(world);
        return;
    }
    if !scripted && let Err(e) = ensure_agent(world, &config, key) {
        world.resource_mut::<AiChat>().pending = pending;
        world.resource_mut::<AiChat>().status = Some(e);
        return;
    }
    // The message: its text, text files as text, pictures as images.
    let mut message = UserMessage {
        text: text.clone(),
        images: Vec::new(),
    };
    let mut shown_images = Vec::new();
    for a in &pending {
        match a {
            Attachment::Image { image, .. } => {
                message.images.push(image.clone());
                shown_images.push(image.clone());
            }
            Attachment::Text { name, text } => {
                message
                    .text
                    .push_str(&format!("\n\nAttached file {name}:\n```\n{text}\n```"));
            }
        }
    }
    let shown_text = if pending.iter().any(|a| matches!(a, Attachment::Text { .. })) {
        let names: Vec<&str> = pending
            .iter()
            .filter(|a| matches!(a, Attachment::Text { .. }))
            .map(Attachment::name)
            .collect();
        format!("{text}\n📎 {}", names.join(", "))
    } else {
        text.clone()
    };
    let ctx = context(world);
    let mark = world
        .get_resource::<crate::ActiveDocument>()
        .map(|d| (d.history.id(), d.history.undo_len()));
    let mut chat = world.resource_mut::<AiChat>();
    let turn = chat.transcript.push_user(shown_text, shown_images, spoken);
    let n = chat.transcript.entries.len() - 1;
    chat.dirty.push(Change::Appended(n));
    chat.stick = true;
    chat.scrolled_to = None;
    chat.unseen = false;
    chat.status = None;
    if let Some(m) = mark {
        chat.turn_marks.insert(turn, m);
    }
    chat.turn_prompts.insert(turn, text);
    if let Some(agent) = &chat.agent {
        agent.send(turn, message, ctx);
    }
    cadrs_ui::input::set_field_text(world, "ai-chat-input-field", "");
    open(world);
}

fn blocked_text(b: Blocked) -> String {
    match b {
        Blocked::LocalOnly => tr("ai-chat-local-only"),
        Blocked::NeedsConsent(p) => tr_with("ai-chat-consent", &[("provider", p.label())]),
        Blocked::NeedsSttConsent => tr("ai-chat-stt-consent"),
    }
}

/// Makes the agent, or a new one when the provider, model, URL or key changed (the
/// conversation so far carried over as plain text).
fn ensure_agent(world: &mut World, config: &AiConfig, key: Option<String>) -> Result<(), String> {
    let wanted = (config.clone(), key.clone());
    let same = {
        let chat = world.resource::<AiChat>();
        chat.agent.is_some()
            && chat.agent_for.as_ref().is_some_and(|(c, k)| {
                c.provider == config.provider
                    && c.base_url() == config.base_url()
                    && c.model() == config.model()
                    && c.thinking == config.thinking
                    && *k == key
            })
    };
    if same {
        return Ok(());
    }
    let history = world.resource::<AiChat>().transcript.plain_history();
    let model = GenaiModel::new(config, key)?.with_history(&history);
    let tools: Arc<dyn ToolHost> =
        Arc::new(McpTools::new(world.resource::<AiChat>().connector.clone()));
    let agent = Agent::start(Box::new(model), tools, cadrs_ai::agent_settings(config))
        .map_err(|e| e.to_string())?;
    let mut chat = world.resource_mut::<AiChat>();
    chat.agent = Some(agent);
    chat.agent_for = Some(wanted);
    Ok(())
}

/// Stops the turn in hand.
pub fn stop(world: &mut World) {
    if let Some(a) = &world.resource::<AiChat>().agent {
        a.stop();
    }
}

/// Starts a new conversation (the old one is kept in the sessions folder).
pub fn new_chat(world: &mut World) {
    stop(world);
    archive_session(world);
    let mut chat = world.resource_mut::<AiChat>();
    chat.transcript = Transcript::default();
    chat.agent = None;
    chat.agent_for = None;
    chat.scripted = false;
    chat.toggled.clear();
    chat.turn_marks.clear();
    chat.turn_prompts.clear();
    chat.pending.clear();
    chat.status = None;
    chat.rebuild = true;
    chat.stick = true;
    chat.scrolled_to = None;
    chat.unseen = false;
}

/// Undoes what the assistant did in `turn`: the undo steps above its start, while the history
/// is the one it started on.
pub fn undo_turn(world: &mut World, turn: TurnId) {
    let Some((id, mark)) = world.resource::<AiChat>().turn_marks.get(&turn).copied() else {
        return;
    };
    let Some(mut doc) = world.get_resource_mut::<crate::ActiveDocument>() else {
        return;
    };
    if doc.history.id() != id {
        return;
    }
    let steps = doc.history.undo_len().saturating_sub(mark);
    for _ in 0..steps {
        if doc.undo().is_none() {
            break;
        }
    }
    world.resource_mut::<AiChat>().turn_marks.remove(&turn);
    world.resource_mut::<AiChat>().rebuild = true;
}

/// Joins what a turn changed into one undo step named for the prompt, where the steps allow
/// (steps of different scopes stay apart; **Undo this turn** still takes them all).
fn join_turn(world: &mut World, turn: TurnId) {
    let Some((id, mark)) = world.resource::<AiChat>().turn_marks.get(&turn).copied() else {
        return;
    };
    let prompt = world
        .resource::<AiChat>()
        .turn_prompts
        .get(&turn)
        .cloned()
        .unwrap_or_default();
    let Some(mut doc) = world.get_resource_mut::<crate::ActiveDocument>() else {
        return;
    };
    if doc.history.id() != id || doc.history.undo_len() <= mark + 1 {
        return;
    }
    let label = format!("AI: {}", short(&prompt, 48));
    doc.squash_since(mark, label);
}

fn short(s: &str, n: usize) -> String {
    let s = s.trim().replace('\n', " ");
    if s.chars().count() <= n {
        s
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

/// The agent's events, folded into the transcript.
fn pump_events(world: &mut World) {
    let mut events = Vec::new();
    if let Some(agent) = &world.resource::<AiChat>().agent {
        while let Some(e) = agent.try_event() {
            events.push(e);
        }
    }
    if events.is_empty() {
        return;
    }
    let mut done = Vec::new();
    {
        let mut chat = world.resource_mut::<AiChat>();
        for e in events {
            if let cadrs_ai::Event::TurnDone { turn, .. } = &e {
                done.push(*turn);
            }
            let change = chat.transcript.apply(e);
            if change != Change::None {
                chat.dirty.push(change);
                if !chat.stick {
                    chat.unseen = true;
                }
            }
        }
    }
    for turn in done {
        join_turn(world, turn);
        save_session(world);
    }
}

/// Scenario set-up: `Custom("ai-chat-scripted")` gives the chat an assistant that answers from
/// a script: it thinks, looks at the document (`get_document`), asks to add a Part Studio (which
/// waits for Allow), and answers in markdown.
fn script_commands(mut msgs: MessageReader<cadrs_ui::ScriptCommand>, mut commands: Commands) {
    for m in msgs.read() {
        let long = match m.0.trim() {
            "ai-chat-scripted" => false,
            "ai-chat-scripted-long" => true,
            _ => continue,
        };
        {
            commands.queue(move |w: &mut World| {
                use cadrs_ai::model::{ScriptStep, ScriptedModel, ToolRequest};
                let mut steps = vec![
                    ScriptStep {
                        thinking: "The user wants a new studio. First see what the document has."
                            .into(),
                        text: "Let me look at the document first.".into(),
                        calls: vec![ToolRequest {
                            id: "call-1".into(),
                            name: "get_document".into(),
                            args: serde_json::json!({}),
                        }],
                    },
                    ScriptStep {
                        thinking: String::new(),
                        text: "It has one Part Studio. Adding another:".into(),
                        calls: vec![ToolRequest {
                            id: "call-2".into(),
                            name: "add_part_studio".into(),
                            args: serde_json::json!({ "name": "AI studio" }),
                        }],
                    },
                    ScriptStep {
                        thinking: String::new(),
                        text: "**Done.** The document now has:\n\n- its first Part Studio\n- `AI studio`, *new*"
                            .into(),
                        calls: Vec::new(),
                    },
                ];
                if long {
                    // Enough to scroll, arriving slowly enough for a scenario to scroll up while
                    // it comes: the first answer, then each next one a while later.
                    let lines: Vec<String> =
                        (1..=40).map(|i| format!("{i}. A line of a long answer.")).collect();
                    steps = vec![
                        ScriptStep {
                            thinking: String::new(),
                            text: lines.join("\n"),
                            calls: vec![ToolRequest {
                                id: "call-1".into(),
                                name: "get_document".into(),
                                args: serde_json::json!({}),
                            }],
                        },
                        ScriptStep {
                            thinking: String::new(),
                            text: "And the last part of it.".into(),
                            calls: Vec::new(),
                        },
                    ];
                }
                let model = ScriptedModel {
                    steps: steps.into_iter().collect(),
                    delay: if long {
                        std::time::Duration::from_secs(2)
                    } else {
                        std::time::Duration::ZERO
                    },
                    ..ScriptedModel::default()
                };
                let tools: Arc<dyn ToolHost> =
                    Arc::new(McpTools::new(w.resource::<AiChat>().connector.clone()));
                let config = w.resource::<AiSettings>().config.clone();
                match Agent::start(Box::new(model), tools, cadrs_ai::agent_settings(&config)) {
                    Ok(agent) => {
                        let mut chat = w.resource_mut::<AiChat>();
                        chat.agent = Some(agent);
                        chat.agent_for = None;
                        chat.scripted = true;
                    }
                    Err(e) => error!("ai-chat-scripted: {e}"),
                }
            });
        }
    }
}

// -------------------------------------------------------------------------------------------
// Sessions

fn sessions_dir(world: &World) -> Option<PathBuf> {
    world
        .get_resource::<DocumentStore>()
        .map(|s| s.0.root().join("ai-sessions"))
}

fn save_session(world: &World) {
    let Some(dir) = sessions_dir(world) else {
        return;
    };
    let _ = cadrs_fs::create_dir_all(&dir);
    let t = &world.resource::<AiChat>().transcript;
    if let Ok(json) = serde_json::to_string(t)
        && let Err(e) = cadrs_fs::write(dir.join("current.json"), json)
    {
        warn!("cannot save the AI chat: {e}");
    }
}

fn archive_session(world: &World) {
    let Some(dir) = sessions_dir(world) else {
        return;
    };
    let current = dir.join("current.json");
    if world.resource::<AiChat>().transcript.entries.is_empty() || !current.exists() {
        return;
    }
    let stamp = world.resource::<crate::AppClock>().now();
    let _ = cadrs_fs::rename(&current, dir.join(format!("chat-{stamp}.json")));
}

/// Reopens the last conversation (at the first opening).
fn restore_session(world: &mut World) {
    let Some(dir) = sessions_dir(world) else {
        return;
    };
    let Ok(text) = cadrs_fs::read_to_string(dir.join("current.json")) else {
        return;
    };
    if let Ok(t) = serde_json::from_str::<Transcript>(&text) {
        let mut chat = world.resource_mut::<AiChat>();
        chat.transcript = t;
        chat.rebuild = true;
    }
}

// -------------------------------------------------------------------------------------------
// Tools

/// The MCP tools, through the in-process client (connected on the agent's thread at its first
/// use).
struct McpTools {
    connector: Connector,
    client: tokio::sync::OnceCell<ToolClient>,
}

impl McpTools {
    fn new(connector: Connector) -> Self {
        McpTools {
            connector,
            client: tokio::sync::OnceCell::new(),
        }
    }

    async fn client(&self) -> Result<&ToolClient, String> {
        self.client
            .get_or_try_init(|| async { self.connector.connect().await })
            .await
    }
}

impl ToolHost for McpTools {
    fn tools(&self) -> BoxFuture<'_, Result<Vec<ToolSpec>, String>> {
        Box::pin(async move {
            let list = self.client().await?.list().await?;
            Ok(list
                .into_iter()
                .map(|t| ToolSpec {
                    name: t.name,
                    description: t.description,
                    schema: t.schema,
                })
                .collect())
        })
    }

    fn call(&self, name: String, args: serde_json::Value) -> BoxFuture<'_, ToolOutput> {
        Box::pin(async move {
            let client = match self.client().await {
                Ok(c) => c,
                Err(e) => return ToolOutput::error(e),
            };
            let a = client.call(name, args).await;
            ToolOutput {
                text: a.text,
                images: a
                    .images
                    .into_iter()
                    .map(|(mime, base64)| AiImage { mime, base64 })
                    .collect(),
                is_error: a.is_error,
            }
        })
    }
}

// -------------------------------------------------------------------------------------------
// Attachments

/// The MIME type of a picture file, by its extension.
fn image_mime(path: &Path) -> Option<&'static str> {
    match path.extension()?.to_str()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

/// A picture's bytes made ready to send: as they are when small enough, else scaled down so its
/// longest side is [`IMAGE_SEND_MAX_SIDE`] and sent as PNG.
pub fn image_for_model(bytes: &[u8], mime: &str) -> Result<AiImage, String> {
    use base64::Engine;
    let img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let (w, h) = (img.width(), img.height());
    if w.max(h) <= IMAGE_SEND_MAX_SIDE && mime != "image/webp" {
        return Ok(AiImage {
            mime: mime.to_string(),
            base64: base64::engine::general_purpose::STANDARD.encode(bytes),
        });
    }
    let scaled = img.resize(
        IMAGE_SEND_MAX_SIDE,
        IMAGE_SEND_MAX_SIDE,
        image::imageops::FilterType::Triangle,
    );
    let mut png = Vec::new();
    scaled
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(AiImage {
        mime: "image/png".into(),
        base64: base64::engine::general_purpose::STANDARD.encode(png),
    })
}

/// A file read as an attachment: a picture, or text.
pub fn attachment_of(path: &Path) -> Result<Attachment, String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let bytes = cadrs_fs::read(path).map_err(|e| format!("{name}: {e}"))?;
    if let Some(mime) = image_mime(path) {
        let image = image_for_model(&bytes, mime).map_err(|e| format!("{name}: {e}"))?;
        return Ok(Attachment::Image { name, image });
    }
    let cut = &bytes[..bytes.len().min(TEXT_ATTACH_MAX)];
    let text = std::str::from_utf8(cut)
        .map_err(|_| tr_with("ai-chat-attach-unreadable", &[("name", &name)]))?;
    Ok(Attachment::Text {
        name,
        text: text.to_string(),
    })
}

/// Attaches files to the next message (the + button, drops on the panel).
pub fn attach_paths(world: &mut World, paths: Vec<PathBuf>) {
    for p in paths {
        match attachment_of(&p) {
            Ok(a) => world.resource_mut::<AiChat>().pending.push(a),
            Err(e) => world.resource_mut::<AiChat>().status = Some(e),
        }
    }
    open(world);
}

/// Files dropped while the pointer is over the chat panel are for the chat (`crate::drop_import`
/// asks first). Says whether it took them.
pub fn take_drop(world: &mut World, at: Option<Vec2>, paths: &[PathBuf]) -> bool {
    let Some(at) = at else { return false };
    if !world.resource::<AiChat>().open {
        return false;
    }
    let mut q = world.query::<(&Name, &ComputedNode, &bevy::ui::UiGlobalTransform)>();
    let over = q.iter(world).any(|(n, node, t)| {
        n.as_str() == "ai-chat-panel" && {
            let s = node.inverse_scale_factor();
            let (c, size) = (t.translation * s, node.size() * s);
            (at - c).abs().cmple(size / 2.0).all()
        }
    });
    if over {
        attach_paths(world, paths.to_vec());
    }
    over
}

fn take_picked_files(
    mut picked: MessageReader<cadrs_ui::file_picker::FilesPicked>,
    mut commands: Commands,
) {
    for p in picked.read() {
        if p.tag == "ai-chat-attach" {
            let paths = p.paths.clone();
            commands.queue(move |w: &mut World| attach_paths(w, paths));
        }
    }
}

/// Ctrl+V with the chat's input focused and a picture on the clipboard attaches it.
fn paste_image(
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<bevy::input_focus::InputFocus>,
    names: Query<&Name>,
    mut commands: Commands,
) {
    let ctrl = keys.any_pressed([
        KeyCode::ControlLeft,
        KeyCode::ControlRight,
        KeyCode::SuperLeft,
        KeyCode::SuperRight,
    ]);
    if !(ctrl && keys.just_pressed(KeyCode::KeyV)) {
        return;
    }
    let focused = focus
        .get()
        .and_then(|e| names.get(e).ok())
        .is_some_and(|n| n.as_str() == "ai-chat-input-field");
    if !focused {
        return;
    }
    commands.queue(|w: &mut World| {
        let Some(mut clip) = w.get_resource_mut::<bevy::clipboard::Clipboard>() else {
            return;
        };
        let Ok(img) = clip.fetch_image() else { return };
        let Some(rgba) = img.try_into_dynamic().ok().map(|d| d.to_rgba8()) else {
            return;
        };
        let mut png = Vec::new();
        if image::DynamicImage::ImageRgba8(rgba)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .is_err()
        {
            return;
        }
        if let Ok(image) = image_for_model(&png, "image/png") {
            w.resource_mut::<AiChat>().pending.push(Attachment::Image {
                name: tr("ai-chat-pasted-image"),
                image,
            });
        }
    });
}

/// Thumbnails, by the picture's data.
#[derive(Resource, Default)]
struct ChatThumbs(HashMap<u64, Handle<Image>>);

fn thumb(world: &mut World, img: &AiImage) -> Option<Handle<Image>> {
    use base64::Engine;
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    img.base64.hash(&mut h);
    let key = h.finish();
    if let Some(handle) = world.resource::<ChatThumbs>().0.get(&key) {
        return Some(handle.clone());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&img.base64)
        .ok()?;
    let small = image::load_from_memory(&bytes)
        .ok()?
        .thumbnail(THUMB_SIDE, THUMB_SIDE)
        .to_rgba8();
    let (w, h) = small.dimensions();
    let handle = world.resource_mut::<Assets<Image>>().add(Image::new(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        small.into_raw(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ));
    world
        .resource_mut::<ChatThumbs>()
        .0
        .insert(key, handle.clone());
    Some(handle)
}

// -------------------------------------------------------------------------------------------
// Voice

/// Starts or stops recording (the mic button). Stopping sends what was said.
pub fn toggle_listening(world: &mut World) {
    if world.resource::<AiChat>().recording() {
        stop_listening(world);
    } else {
        start_listening(world, false);
    }
}

/// Starts recording; `push`: held by push-to-talk.
pub fn start_listening(world: &mut World, push: bool) {
    let _ = push;
    let config = world.resource::<AiSettings>().config.clone();
    if config.stt.kind == cadrs_ai::config::SttKind::Off {
        world.resource_mut::<AiChat>().status = Some(tr("ai-chat-voice-off"));
        open(world);
        return;
    }
    if let Some(why) = config.stt_blocked() {
        world.resource_mut::<AiChat>().status = Some(blocked_text(why));
        open(world);
        return;
    }
    let chat = world.resource::<AiChat>();
    if chat.recording() || chat.transcribing() {
        return;
    }
    let dictate = dictation_field(world);
    world.resource_mut::<AiChat>().dictate = dictate;
    if dictate.is_none() {
        open(world);
    }
    #[cfg(feature = "voice-input")]
    {
        match cadrs_ai::mic::Recorder::start() {
            Ok(recorder) => {
                mute_collab(world, true);
                let mut chat = world.resource_mut::<AiChat>();
                chat.voice = Voice::Recording { recorder, push };
                chat.status = Some(tr("ai-chat-listening"));
            }
            Err(e) => {
                world.resource_mut::<AiChat>().status =
                    Some(tr_with("ai-chat-mic-failed", &[("why", &e)]));
            }
        }
    }
    #[cfg(not(feature = "voice-input"))]
    {
        world.resource_mut::<AiChat>().status = Some(tr("ai-chat-no-mic-build"));
    }
}

/// Stops recording and sends it to be transcribed.
pub fn stop_listening(world: &mut World) {
    #[cfg(feature = "voice-input")]
    {
        let voice = std::mem::take(&mut world.resource_mut::<AiChat>().voice);
        let Voice::Recording { recorder, .. } = voice else {
            world.resource_mut::<AiChat>().voice = voice;
            return;
        };
        mute_collab(world, false);
        let rec = recorder.finish();
        if rec.seconds() < MIN_SPEECH_SECS {
            world.resource_mut::<AiChat>().status = None;
            return;
        }
        let wav = rec.speech_wav();
        let stt = world.resource::<AiSettings>().config.stt.clone();
        let key = world.resource::<AiSettings>().stt_key();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let r = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .map_err(|e| e.to_string())
                .and_then(|rt| rt.block_on(cadrs_ai::stt::transcribe(&stt, key, wav)));
            let _ = tx.send(r);
        });
        let mut chat = world.resource_mut::<AiChat>();
        chat.voice = Voice::Transcribing(Mutex::new(rx));
        chat.status = Some(tr("ai-chat-transcribing"));
    }
    #[cfg(not(feature = "voice-input"))]
    let _ = world;
}

/// The key held to talk to the chat (and the SpaceMouse button chosen in Preferences): the
/// recording is sent when it is let go.
pub const PUSH_TO_TALK_KEY: KeyCode = KeyCode::F9;

fn push_to_talk(
    mut keys: MessageReader<bevy::input::keyboard::KeyboardInput>,
    mut buttons: MessageReader<crate::spacemouse::SpaceMouseButton>,
    settings: Res<AiSettings>,
    mut commands: Commands,
) {
    use cadrs_ui::ShortcutKey;
    let mut held = None;
    for k in keys.read() {
        if k.shortcut_code() == PUSH_TO_TALK_KEY && !k.repeat {
            held = Some(k.state == bevy::input::ButtonState::Pressed);
        }
    }
    let button = settings.config.stt.space_mouse_button;
    for b in buttons.read() {
        if Some(b.index) == button {
            held = Some(b.pressed);
        }
    }
    match held {
        Some(true) => commands.queue(|w: &mut World| start_listening(w, true)),
        Some(false) => commands.queue(release_to_talk),
        None => {}
    }
}

/// Push-to-talk let go: what was said is sent (a recording the mic button started goes on).
pub fn release_to_talk(world: &mut World) {
    #[cfg(feature = "voice-input")]
    if matches!(
        world.resource::<AiChat>().voice,
        Voice::Recording { push: true, .. }
    ) {
        stop_listening(world);
    }
    #[cfg(not(feature = "voice-input"))]
    let _ = world;
}

/// Mutes the collaboration voice while the user talks to the assistant (`on`), and unmutes it
/// after if it was this that muted it.
#[cfg_attr(not(feature = "voice-input"), allow(dead_code))]
fn mute_collab(world: &mut World, on: bool) {
    let Some(ui) = world.get_resource::<crate::collab::presence::VoiceUi>() else {
        return;
    };
    let (joined, muted) = (ui.joined, ui.muted);
    let mut chat = world.resource_mut::<AiChat>();
    let flip = if on {
        let f = joined && !muted;
        chat.muted_collab = f;
        f
    } else {
        std::mem::take(&mut chat.muted_collab) && joined && muted
    };
    if flip && let Some(mut ui) = world.get_resource_mut::<crate::collab::presence::VoiceUi>() {
        ui.toggle_mute = true;
    }
}

/// Words that act at once without the model: "stop" (or "cancel") while it works stops it.
fn spoken_command(world: &mut World, text: &str) -> bool {
    let word: String = text.trim().trim_end_matches(['.', '!', '?']).to_lowercase();
    let busy = world.resource::<AiChat>().busy();
    if busy && matches!(word.as_str(), "stop" | "cancel" | "stop it" | "never mind") {
        stop(world);
        return true;
    }
    false
}

/// A recording shorter than this is a slip of the button, not speech: dropped.
#[cfg(feature = "voice-input")]
const MIN_SPEECH_SECS: f32 = 0.3;

/// What was said, once transcribed: sent at once, or put in the input.
fn poll_transcription(world: &mut World) {
    let result = match &world.resource::<AiChat>().voice {
        Voice::Transcribing(rx) => match rx.lock().ok().and_then(|r| r.try_recv().ok()) {
            Some(r) => r,
            None => return,
        },
        _ => {
            #[cfg(feature = "voice-input")]
            if let Voice::Recording { recorder, .. } = &world.resource::<AiChat>().voice
                && recorder.is_full()
            {
                stop_listening(world);
            }
            return;
        }
    };
    world.resource_mut::<AiChat>().voice = Voice::Idle;
    match result {
        Ok(text) if text.trim().is_empty() => {
            world.resource_mut::<AiChat>().status = Some(tr("ai-chat-heard-nothing"));
        }
        Ok(text) => {
            world.resource_mut::<AiChat>().status = None;
            if spoken_command(world, &text) {
                return;
            }
            if let Some(field) = world.resource_mut::<AiChat>().dictate.take()
                && cadrs_ui::input::insert_into_field(world, field, &text)
            {
                return;
            }
            if world.resource::<AiSettings>().config.stt.send_at_once {
                send(world, text, true);
            } else {
                let typed = input_text(world);
                let joined = if typed.trim().is_empty() {
                    text
                } else {
                    format!("{typed} {text}")
                };
                cadrs_ui::input::set_field_text(world, "ai-chat-input-field", &joined);
            }
        }
        Err(e) => {
            world.resource_mut::<AiChat>().status =
                Some(tr_with("ai-chat-transcribe-failed", &[("why", &e)]));
        }
    }
}

// -------------------------------------------------------------------------------------------
// The panel

#[derive(Component)]
struct ChatPanel;

/// The transcript's scroll area.
#[derive(Component)]
struct TranscriptArea;

/// The column holding the entries' views.
#[derive(Component)]
struct EntryList;

/// An entry's view: its index in the transcript.
#[derive(Component)]
struct EntryView(usize);

/// The part of the footer rebuilt as its state changes (banner, attachments, status, buttons).
#[derive(Component)]
struct FooterDynamic(FooterKey);

/// The microphone's level bar, while recording.
#[derive(Component)]
struct MicLevel;

/// The level bar follows the microphone. Speech's RMS sits far below full scale, so the bar
/// shows it on a decibel scale from [`LEVEL_FLOOR_DB`] (empty) to 0 dBFS (full).
fn show_level(chat: Res<AiChat>, mut q: Query<&mut Node, With<MicLevel>>) {
    #[cfg(feature = "voice-input")]
    let level = match &chat.voice {
        Voice::Recording { recorder, .. } => recorder.level(),
        _ => 0.0,
    };
    #[cfg(not(feature = "voice-input"))]
    let level = {
        let _ = &chat;
        0.0
    };
    let fill = level_fill(level);
    for mut n in &mut q {
        let w = Val::Percent(fill * 100.0);
        if n.width != w {
            n.width = w;
        }
    }
}

/// Where the level bar starts: quieter than this shows nothing (a quiet room).
const LEVEL_FLOOR_DB: f32 = -60.0;

/// An RMS level (0 to 1) as the bar's fill (0 to 1), in decibels above [`LEVEL_FLOOR_DB`].
pub fn level_fill(rms: f32) -> f32 {
    if rms <= 0.0 {
        return 0.0;
    }
    let db = 20.0 * rms.log10();
    ((db - LEVEL_FLOOR_DB) / -LEVEL_FLOOR_DB).clamp(0.0, 1.0)
}

/// The "New activity ↓" pill.
#[derive(Component)]
struct NewActivityPill;

#[derive(Clone, PartialEq)]
struct FooterKey {
    busy: bool,
    recording: bool,
    transcribing: bool,
    pending: Vec<String>,
    status: Option<String>,
    banner: Option<String>,
    awaiting: Option<String>,
}

fn footer_key(world: &World) -> FooterKey {
    let chat = world.resource::<AiChat>();
    let config = &world.resource::<AiSettings>().config;
    let banner = config
        .blocked()
        .filter(|_| !chat.scripted)
        .map(blocked_text)
        .or_else(|| {
            (config.provider.needs_key()
                && !chat.scripted
                && world.resource::<AiSettings>().provider_key().is_none())
            .then(|| {
                tr_with(
                    "ai-chat-needs-key",
                    &[("provider", config.provider.label())],
                )
            })
        });
    FooterKey {
        busy: chat.busy(),
        recording: chat.recording(),
        transcribing: chat.transcribing(),
        pending: chat.pending.iter().map(|a| a.name().to_string()).collect(),
        status: chat.status.clone(),
        banner,
        awaiting: chat
            .transcript
            .awaiting_confirm()
            .map(|(_, name)| name.to_string()),
    }
}

/// The tool call waiting for the user's yes, if one is: its name.
pub fn awaiting(world: &World) -> Option<String> {
    let chat = world.get_resource::<AiChat>()?;
    chat.transcript
        .awaiting_confirm()
        .map(|(_, name)| name.to_string())
}

/// Answers the tool call waiting for the user's yes (the panel's Allow and Deny, and the VR
/// wrist's).
pub fn answer(world: &mut World, allow: bool) {
    let Some(chat) = world.get_resource::<AiChat>() else {
        return;
    };
    if let (Some((id, _)), Some(agent)) = (chat.transcript.awaiting_confirm(), &chat.agent) {
        agent.confirm(id, allow);
    }
}

fn sync_panel(world: &mut World, q: &mut QueryState<Entity, With<ChatPanel>>) {
    let open = world.resource::<AiChat>().open;
    let existing: Vec<Entity> = q.iter(world).collect();
    if open == !existing.is_empty() {
        // Width follows the drag.
        if let Some(&e) = existing.first() {
            let w = world.resource::<AiChat>().width;
            if let Some(mut n) = world.get_mut::<Node>(e)
                && n.width != Val::Px(w)
            {
                n.width = Val::Px(w);
            }
        }
        return;
    }
    for e in existing {
        world.entity_mut(e).despawn();
    }
    if !open {
        return;
    }
    if world.resource::<AiChat>().transcript.entries.is_empty() {
        restore_session(world);
    }
    spawn_panel(world);
    world.resource_mut::<AiChat>().rebuild = true;
}

fn header_button(t: &Theme, name: &'static str, icon: &'static str, tip: String) -> impl Bundle {
    IconButton::new(name, icon)
        .icon_size(16.0)
        .tooltip(tip)
        .build(t)
}

fn spawn_panel(world: &mut World) {
    let theme = world.resource::<Theme>().clone();
    let t = &theme;
    let (width, model) = {
        let chat = world.resource::<AiChat>();
        let c = &world.resource::<AiSettings>().config;
        (
            chat.width,
            format!("{} · {}", c.provider.label(), c.model()),
        )
    };
    let panel = world
        .spawn((
            Name::new("ai-chat-panel"),
            ChatPanel,
            GlobalZIndex(PANEL_Z),
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(EDGE_GAP),
                top: Val::Px(t.top_bar_height + EDGE_GAP),
                bottom: Val::Px(EDGE_GAP),
                width: Val::Px(width),
                overflow: Overflow::clip(),
                ..cadrs_ui::glass::panel_node(t)
            },
            cadrs_ui::glass::panel(t),
        ))
        .id();
    world.entity_mut(panel).with_children(|p| {
        // The resize handle on the left edge.
        p.spawn((
            Name::new("ai-chat-resize"),
            Node {
                position_type: PositionType::Absolute,
                left: Val::Px(0.0),
                top: Val::Px(0.0),
                bottom: Val::Px(0.0),
                width: Val::Px(6.0),
                ..default()
            },
            Hovered::default(),
            cadrs_ui::HoverCursor(cadrs_ui::CursorKind::ColResize),
        ));
        // Header.
        p.spawn(Node {
            height: Val::Px(40.0),
            flex_shrink: 0.0,
            padding: UiRect::new(Val::Px(12.0), Val::Px(6.0), Val::ZERO, Val::ZERO),
            align_items: AlignItems::Center,
            column_gap: Val::Px(4.0),
            ..default()
        })
        .with_children(|h| {
            h.spawn(cadrs_ui::icon("assistant", 16.0, t.primary));
            h.spawn(Node {
                flex_direction: FlexDirection::Column,
                flex_grow: 1.0,
                margin: UiRect::left(Val::Px(6.0)),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|c| {
                c.spawn(t.text(
                    tr("ai-chat-title"),
                    t.font_lg,
                    FontWeight::BOLD,
                    t.foreground,
                ));
                c.spawn((
                    Name::new("ai-chat-model"),
                    t.text(model, t.font_xs, FontWeight::NORMAL, t.muted_foreground),
                ));
            });
            h.spawn(header_button(
                t,
                "ai-chat-new",
                "file-new",
                tr("ai-chat-new"),
            ));
            h.spawn(header_button(
                t,
                "ai-chat-settings",
                "settings",
                tr("ai-chat-settings"),
            ));
            h.spawn(header_button(
                t,
                "ai-chat-close",
                "close",
                tr("ai-chat-close"),
            ));
        });
        // The transcript, with the pill over its bottom.
        p.spawn(Node {
            flex_grow: 1.0,
            min_height: Val::Px(0.0),
            ..default()
        })
        .with_children(|wrap| {
            let area = wrap
                .spawn((
                    Name::new("ai-chat-transcript"),
                    TranscriptArea,
                    WheelScroll,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Percent(100.0),
                        overflow: Overflow::scroll_y(),
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::new(
                            Val::Px(12.0),
                            Val::Px(14.0),
                            Val::Px(4.0),
                            Val::Px(12.0),
                        ),
                        ..default()
                    },
                ))
                .with_children(|a| {
                    a.spawn((
                        Name::new("ai-chat-list"),
                        EntryList,
                        Node {
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(10.0),
                            width: Val::Percent(100.0),
                            ..default()
                        },
                    ));
                })
                .id();
            wrap.spawn(vertical_scrollbar(t, "ai-chat-scrollbar", area));
            wrap.spawn((
                Name::new("ai-chat-new-activity"),
                NewActivityPill,
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(8.0),
                    left: Val::Px(0.0),
                    right: Val::Px(0.0),
                    justify_content: JustifyContent::Center,
                    display: Display::None,
                    ..default()
                },
                Visibility::Hidden,
                Pickable::IGNORE,
            ))
            .with_children(|row| {
                row.spawn((
                    Button::new("ai-chat-new-activity-button")
                        .label(tr("ai-chat-new-activity"))
                        .icon("arrow-down")
                        .primary()
                        .small()
                        .build(t),
                    BoxShadow::new(t.shadow, Val::ZERO, Val::Px(2.0), Val::ZERO, Val::Px(6.0)),
                ));
            });
        });
        // The footer: what changes, then the input row.
        p.spawn((
            Name::new("ai-chat-footer"),
            Node {
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.0,
                padding: UiRect::new(Val::Px(10.0), Val::Px(10.0), Val::Px(6.0), Val::Px(10.0)),
                row_gap: Val::Px(6.0),
                border: UiRect::top(Val::Px(1.0)),
                ..default()
            },
            BorderColor::all(t.separator),
        ))
        .with_children(|f| {
            f.spawn((
                Name::new("ai-chat-footer-dynamic"),
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    ..default()
                },
            ));
            f.spawn(Node {
                align_items: AlignItems::FlexEnd,
                column_gap: Val::Px(4.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn(header_button(
                    t,
                    "ai-chat-attach",
                    "plus",
                    tr("ai-chat-attach"),
                ));
                row.spawn(Node {
                    flex_grow: 1.0,
                    ..default()
                })
                .with_children(|i| {
                    i.spawn(
                        TextInput::new("ai-chat-input")
                            .placeholder(tr("ai-chat-placeholder"))
                            .grow_lines(6)
                            .build(t),
                    );
                });
                row.spawn((
                    Name::new("ai-chat-buttons"),
                    Node {
                        column_gap: Val::Px(2.0),
                        ..default()
                    },
                ));
            });
        });
    });
}

/// Puts the footer's changing part (and the mic and send buttons) in step with the chat.
fn sync_footer(world: &mut World) {
    if !world.resource::<AiChat>().open {
        return;
    }
    let key = footer_key(world);
    let mut q = world.query::<(Entity, &Name, Option<&FooterDynamic>)>();
    let Some((dynamic, same)) = q
        .iter(world)
        .find(|(_, n, _)| n.as_str() == "ai-chat-footer-dynamic")
        .map(|(e, _, f)| (e, f.is_some_and(|f| f.0 == key)))
    else {
        return;
    };
    if same {
        return;
    }
    let buttons = q
        .iter(world)
        .find(|(_, n, _)| n.as_str() == "ai-chat-buttons")
        .map(|(e, _, _)| e);
    let theme = world.resource::<Theme>().clone();
    let t = &theme;
    world.entity_mut(dynamic).despawn_related::<Children>();
    world.entity_mut(dynamic).insert(FooterDynamic(key.clone()));
    let pending = world.resource::<AiChat>().pending.clone();
    let thumbs: Vec<Option<Handle<Image>>> = pending
        .iter()
        .map(|a| match a {
            Attachment::Image { image, .. } => thumb(world, image),
            Attachment::Text { .. } => None,
        })
        .collect();
    world.entity_mut(dynamic).with_children(|d| {
        if let Some(b) = &key.banner {
            d.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(t.radius)),
                    ..default()
                },
                BackgroundColor(t.info_background),
                BorderColor::all(t.info_border),
            ))
            .with_children(|n| {
                n.spawn(wrapped(t, b.clone(), t.font_sm, t.foreground));
                n.spawn(Node {
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|r| {
                    let config = &world_config_hint(b);
                    if config.consent {
                        r.spawn(
                            Button::new("ai-chat-consent")
                                .label(tr("ai-chat-agree"))
                                .primary()
                                .small()
                                .build(t),
                        );
                    }
                    r.spawn(
                        Button::new("ai-chat-settings-banner")
                            .label(tr("ai-chat-open-settings"))
                            .small()
                            .build(t),
                    );
                });
            });
        }
        if let Some(name) = &key.awaiting {
            d.spawn((
                Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(6.0)),
                    border_radius: BorderRadius::all(Val::Px(t.radius)),
                    ..default()
                },
                BackgroundColor(t.warning_background),
            ))
            .with_children(|r| {
                r.spawn((
                    wrapped(
                        t,
                        tr_with("ai-chat-confirm", &[("tool", name)]),
                        t.font_sm,
                        t.foreground,
                    ),
                    Node {
                        flex_grow: 1.0,
                        ..default()
                    },
                ));
                r.spawn(
                    Button::new("ai-chat-allow")
                        .label(tr("ai-chat-allow"))
                        .primary()
                        .small()
                        .build(t),
                );
                r.spawn(
                    Button::new("ai-chat-deny")
                        .label(tr("ai-chat-deny"))
                        .small()
                        .build(t),
                );
            });
        }
        if !pending.is_empty() {
            d.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(6.0),
                row_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|r| {
                for (i, (a, th)) in pending.iter().zip(thumbs).enumerate() {
                    r.spawn((
                        Node {
                            align_items: AlignItems::Center,
                            column_gap: Val::Px(4.0),
                            padding: UiRect::all(Val::Px(3.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(t.radius)),
                            ..default()
                        },
                        BorderColor::all(t.border),
                    ))
                    .with_children(|c| {
                        match th {
                            Some(h) => {
                                c.spawn((
                                    ImageNode::new(h),
                                    Node {
                                        height: Val::Px(48.0),
                                        max_width: Val::Px(96.0),
                                        border_radius: BorderRadius::all(Val::Px(t.radius_sm)),
                                        ..default()
                                    },
                                ));
                            }
                            None => {
                                c.spawn(t.text(
                                    short(a.name(), 24),
                                    t.font_xs,
                                    FontWeight::NORMAL,
                                    t.foreground,
                                ));
                            }
                        }
                        c.spawn(
                            IconButton::new(format!("ai-chat-unattach-{i}"), "close")
                                .icon_size(12.0)
                                .tooltip(tr("ai-chat-unattach"))
                                .build(t),
                        );
                    });
                }
            });
        }
        if let Some(s) = &key.status {
            d.spawn(wrapped(t, s.clone(), t.font_xs, t.muted_foreground));
        }
        if key.recording {
            // How loud the microphone hears the user, so they see it listens.
            d.spawn((
                Node {
                    height: Val::Px(3.0),
                    width: Val::Percent(100.0),
                    border_radius: BorderRadius::all(Val::Px(1.5)),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(t.secondary),
            ))
            .with_children(|m| {
                m.spawn((
                    Name::new("ai-chat-level"),
                    MicLevel,
                    Node {
                        height: Val::Percent(100.0),
                        width: Val::Percent(0.0),
                        ..default()
                    },
                    BackgroundColor(t.primary),
                ));
            });
        }
    });
    let Some(buttons) = buttons else { return };
    world.entity_mut(buttons).despawn_related::<Children>();
    world.entity_mut(buttons).with_children(|b| {
        let mic_tip = if key.recording {
            tr("ai-chat-mic-stop")
        } else {
            tr("ai-chat-mic-start")
        };
        let mut mic = IconButton::new("ai-chat-mic", "mic")
            .icon_size(16.0)
            .tooltip(mic_tip)
            .selected(key.recording);
        if key.transcribing {
            mic = mic.disabled(true);
        }
        b.spawn(mic.build(t));
        if key.busy {
            b.spawn(
                IconButton::new("ai-chat-stop", "stop")
                    .icon_size(14.0)
                    .tooltip(tr("ai-chat-stop"))
                    .build(t),
            );
        } else {
            b.spawn(
                IconButton::new("ai-chat-send", "send")
                    .icon_size(16.0)
                    .tooltip(tr("ai-chat-send"))
                    .build(t),
            );
        }
    });
}

/// What a banner offers.
struct BannerHint {
    consent: bool,
}

fn world_config_hint(banner: &str) -> BannerHint {
    // The consent banner's text is the one that asks to agree.
    let consent = ProviderKind::ALL
        .iter()
        .any(|p| banner == tr_with("ai-chat-consent", &[("provider", p.label())]))
        || banner == tr("ai-chat-stt-consent");
    BannerHint { consent }
}

fn wrapped(t: &Theme, text: String, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(text),
        t.font(size, FontWeight::NORMAL),
        TextColor(color),
        TextLayout::new(Justify::Left, LineBreak::WordBoundary),
    )
}

// -------------------------------------------------------------------------------------------
// The entries' views

fn sync_entries(world: &mut World) {
    if !world.resource::<AiChat>().open {
        return;
    }
    let mut q = world.query_filtered::<Entity, With<EntryList>>();
    let Some(list) = q.iter(world).next() else {
        return;
    };
    let (rebuild, dirty) = {
        let mut chat = world.resource_mut::<AiChat>();
        (
            std::mem::take(&mut chat.rebuild),
            std::mem::take(&mut chat.dirty),
        )
    };
    if rebuild {
        world.entity_mut(list).despawn_related::<Children>();
        let n = world.resource::<AiChat>().transcript.entries.len();
        for i in 0..n {
            let e = spawn_entry(world, i);
            world.entity_mut(list).add_child(e);
        }
        return;
    }
    // Each entry once, however many deltas it had this frame.
    let mut seen = HashSet::new();
    for c in dirty {
        let i = match c {
            Change::Appended(i) | Change::Updated(i) => i,
            Change::None => continue,
        };
        if !seen.insert(i) {
            continue;
        }
        let views: Vec<(Entity, usize)> = world
            .entity(list)
            .get::<Children>()
            .map(|c| {
                c.iter()
                    .filter_map(|e| world.get::<EntryView>(e).map(|v| (e, v.0)))
                    .collect()
            })
            .unwrap_or_default();
        let e = spawn_entry(world, i);
        match views.iter().position(|(_, k)| *k == i) {
            Some(pos) => {
                world.entity_mut(views[pos].0).despawn();
                world.entity_mut(list).insert_children(pos, &[e]);
            }
            None => {
                world.entity_mut(list).add_child(e);
            }
        }
    }
}

fn runs_spans(
    t: &Theme,
    runs: &[Run],
    size: f32,
    color: Color,
) -> Vec<(TextSpan, TextFont, TextColor)> {
    runs.iter()
        .map(|r| {
            let weight = if r.bold {
                FontWeight::BOLD
            } else {
                FontWeight::NORMAL
            };
            let mut font = t.font(size, weight);
            if r.italic {
                font.style = bevy::text::FontStyle::Italic;
            }
            let c = if r.code { t.primary } else { color };
            (TextSpan::new(r.text.clone()), font, TextColor(c))
        })
        .collect()
}

/// Spawns a text node of styled runs.
fn spawn_runs(p: &mut ChildSpawner, t: &Theme, runs: &[Run], size: f32, color: Color, node: Node) {
    let spans = runs_spans(t, runs, size, color);
    p.spawn((
        Text::new(""),
        t.font(size, FontWeight::NORMAL),
        TextColor(color),
        TextLayout::new(Justify::Left, LineBreak::WordBoundary),
        node,
    ))
    .with_children(|s| {
        for span in spans {
            s.spawn(span);
        }
    });
}

fn spawn_markdown(p: &mut ChildSpawner, t: &Theme, md: &str, color: Color) {
    for block in markdown::parse(md) {
        match block {
            Block::Paragraph(runs) => spawn_runs(p, t, &runs, t.font_base, color, Node::default()),
            Block::Heading(level, runs) => {
                let size = match level {
                    1 => t.font_xl,
                    2 => t.font_lg,
                    _ => t.font_md,
                };
                let runs: Vec<Run> = runs.into_iter().map(|r| Run { bold: true, ..r }).collect();
                spawn_runs(p, t, &runs, size, color, Node::default());
            }
            Block::Item(depth, marker, runs) => {
                p.spawn(Node {
                    margin: UiRect::left(Val::Px(14.0 * depth as f32)),
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|r| {
                    r.spawn((
                        t.text(marker, t.font_base, FontWeight::NORMAL, t.muted_foreground),
                        Node {
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ));
                    spawn_runs(
                        r,
                        t,
                        &runs,
                        t.font_base,
                        color,
                        Node {
                            flex_grow: 1.0,
                            flex_shrink: 1.0,
                            ..default()
                        },
                    );
                });
            }
            Block::Code(code) => {
                p.spawn((
                    Node {
                        padding: UiRect::all(Val::Px(8.0)),
                        border_radius: BorderRadius::all(Val::Px(t.radius)),
                        ..default()
                    },
                    BackgroundColor(t.secondary),
                ))
                .with_children(|c| {
                    c.spawn(wrapped(t, code, t.font_sm, t.foreground));
                });
            }
            Block::Rule => {
                p.spawn((
                    Node {
                        height: Val::Px(1.0),
                        width: Val::Percent(100.0),
                        ..default()
                    },
                    BackgroundColor(t.separator),
                ));
            }
        }
    }
}

fn status_color(t: &Theme, s: ToolStatus) -> Color {
    match s {
        ToolStatus::AwaitingConfirm => t.warning_icon,
        ToolStatus::Running => t.primary,
        ToolStatus::Done => t.success,
        ToolStatus::Failed => t.danger,
        ToolStatus::Denied => t.muted_foreground,
    }
}

fn spawn_entry(world: &mut World, i: usize) -> Entity {
    let theme = world.resource::<Theme>().clone();
    let t = &theme;
    let entry = world.resource::<AiChat>().transcript.entries[i].clone();
    let expanded = world.resource::<AiChat>().expanded(i);
    let images: Vec<Option<Handle<Image>>> = match &entry {
        Entry::User { images, .. } => images.iter().map(|im| thumb(world, im)).collect(),
        Entry::Tool {
            output: Some(o), ..
        } if expanded => o.images.iter().map(|im| thumb(world, im)).collect(),
        _ => Vec::new(),
    };
    let edited = match &entry {
        Entry::Ended { turn, .. } => {
            world.resource::<AiChat>().transcript.turn_edited(*turn)
                && world.resource::<AiChat>().turn_marks.contains_key(turn)
        }
        _ => false,
    };
    let root = world
        .spawn((
            Name::new(format!("ai-chat-entry-{i}")),
            EntryView(i),
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                width: Val::Percent(100.0),
                ..default()
            },
        ))
        .id();
    world.entity_mut(root).with_children(|p| match entry {
        Entry::User { text, spoken, .. } => {
            p.spawn(Node {
                justify_content: JustifyContent::FlexEnd,
                width: Val::Percent(100.0),
                ..default()
            })
            .with_children(|row| {
                row.spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        max_width: Val::Percent(85.0),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(7.0)),
                        border_radius: BorderRadius::all(Val::Px(t.radius_lg)),
                        ..default()
                    },
                    BackgroundColor(t.secondary),
                ))
                .with_children(|b| {
                    if !images.is_empty() {
                        b.spawn(Node {
                            flex_wrap: FlexWrap::Wrap,
                            column_gap: Val::Px(4.0),
                            row_gap: Val::Px(4.0),
                            ..default()
                        })
                        .with_children(|r| {
                            for h in images.iter().flatten() {
                                r.spawn((
                                    ImageNode::new(h.clone()),
                                    Node {
                                        height: Val::Px(72.0),
                                        max_width: Val::Px(160.0),
                                        border_radius: BorderRadius::all(Val::Px(t.radius)),
                                        ..default()
                                    },
                                ));
                            }
                        });
                    }
                    if !text.is_empty() {
                        b.spawn(Node {
                            column_gap: Val::Px(6.0),
                            align_items: AlignItems::FlexStart,
                            ..default()
                        })
                        .with_children(|r| {
                            if spoken {
                                r.spawn((
                                    cadrs_ui::icon("mic", 13.0, t.muted_foreground),
                                    Tooltip::new(tr("ai-chat-spoken")),
                                ));
                            }
                            r.spawn(wrapped(t, text, t.font_base, t.foreground));
                        });
                    }
                });
            });
        }
        Entry::Assistant { text, .. } => spawn_markdown(p, t, &text, t.foreground),
        Entry::Thinking {
            text, streaming, ..
        } => {
            let label = if streaming {
                tr("ai-chat-thinking")
            } else {
                tr("ai-chat-thought")
            };
            p.spawn(Node::default()).with_children(|r| {
                r.spawn(
                    Button::new(format!("ai-chat-toggle-{i}"))
                        .label(label)
                        .icon(if expanded {
                            "chevron-down"
                        } else {
                            "chevron-right"
                        })
                        .ghost()
                        .small()
                        .build(t),
                );
            });
            if expanded {
                p.spawn((
                    Node {
                        padding: UiRect::left(Val::Px(10.0)),
                        border: UiRect::left(Val::Px(2.0)),
                        ..default()
                    },
                    BorderColor::all(t.separator),
                ))
                .with_children(|b| {
                    b.spawn(wrapped(t, text, t.font_sm, t.muted_foreground));
                });
            }
        }
        Entry::Tool {
            name,
            args,
            status,
            output,
            millis,
            ..
        } => {
            p.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    padding: UiRect::all(Val::Px(6.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(t.radius)),
                    ..default()
                },
                BorderColor::all(t.border),
            ))
            .with_children(|card| {
                let note = match status {
                    ToolStatus::AwaitingConfirm => tr("ai-chat-tool-waiting"),
                    ToolStatus::Running => tr("ai-chat-tool-running"),
                    ToolStatus::Denied => tr("ai-chat-tool-denied"),
                    ToolStatus::Failed => tr("ai-chat-tool-failed"),
                    ToolStatus::Done => millis.map(|m| format!("{m} ms")).unwrap_or_default(),
                };
                card.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|h| {
                    h.spawn(
                        Button::new(format!("ai-chat-toggle-{i}"))
                            .label(name.clone())
                            .icon(if expanded {
                                "chevron-down"
                            } else {
                                "chevron-right"
                            })
                            .ghost()
                            .small()
                            .build(t),
                    );
                    h.spawn((
                        Node {
                            width: Val::Px(7.0),
                            height: Val::Px(7.0),
                            border_radius: BorderRadius::all(Val::Px(3.5)),
                            ..default()
                        },
                        BackgroundColor(status_color(t, status)),
                    ));
                    h.spawn(t.text(note, t.font_xs, FontWeight::NORMAL, t.muted_foreground));
                });
                if expanded {
                    let args = serde_json::to_string_pretty(&args).unwrap_or_default();
                    card.spawn(t.text(
                        tr("ai-chat-tool-input"),
                        t.font_xs,
                        FontWeight::SEMIBOLD,
                        t.muted_foreground,
                    ));
                    card.spawn((
                        Node {
                            padding: UiRect::all(Val::Px(6.0)),
                            border_radius: BorderRadius::all(Val::Px(t.radius_sm)),
                            ..default()
                        },
                        BackgroundColor(t.secondary),
                    ))
                    .with_children(|c| {
                        c.spawn(wrapped(t, args, t.font_xs, t.foreground));
                    });
                    if let Some(o) = &output {
                        card.spawn(t.text(
                            tr("ai-chat-tool-output"),
                            t.font_xs,
                            FontWeight::SEMIBOLD,
                            t.muted_foreground,
                        ));
                        if !o.text.is_empty() {
                            let shown: String = o.text.chars().take(TOOL_TEXT_SHOWN).collect();
                            card.spawn((
                                Node {
                                    padding: UiRect::all(Val::Px(6.0)),
                                    border_radius: BorderRadius::all(Val::Px(t.radius_sm)),
                                    ..default()
                                },
                                BackgroundColor(t.secondary),
                            ))
                            .with_children(|c| {
                                c.spawn(wrapped(
                                    t,
                                    shown,
                                    t.font_xs,
                                    if o.is_error { t.danger } else { t.foreground },
                                ));
                            });
                        }
                        for h in images.iter().flatten() {
                            card.spawn((
                                ImageNode::new(h.clone()),
                                Node {
                                    max_width: Val::Percent(100.0),
                                    max_height: Val::Px(THUMB_SIDE as f32),
                                    border_radius: BorderRadius::all(Val::Px(t.radius)),
                                    ..default()
                                },
                            ));
                        }
                    }
                }
            });
        }
        Entry::Error { message, .. } => {
            p.spawn(Node {
                column_gap: Val::Px(6.0),
                ..default()
            })
            .with_children(|r| {
                r.spawn(cadrs_ui::icon("close", 13.0, t.danger));
                r.spawn(wrapped(t, message, t.font_sm, t.danger));
            });
        }
        Entry::Ended { turn, outcome } => {
            let note = match outcome {
                Outcome::Finished | Outcome::Failed => None,
                Outcome::Stopped => Some(tr("ai-chat-stopped")),
                Outcome::TurnLimit => Some(tr("ai-chat-turn-limit")),
            };
            if note.is_some() || edited {
                p.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|r| {
                    if let Some(n) = note {
                        r.spawn(t.text(n, t.font_xs, FontWeight::NORMAL, t.muted_foreground));
                    }
                    if edited {
                        r.spawn(
                            Button::new(format!("ai-chat-undo-turn-{turn}"))
                                .label(tr("ai-chat-undo-turn"))
                                .icon("undo")
                                .link()
                                .small()
                                .build(t),
                        );
                    }
                });
            }
        }
    });
    root
}

// -------------------------------------------------------------------------------------------
// Following the end

/// Whether a scroll position is at the end of its area's content (within a line).
pub fn at_end(y: f32, content: f32, size: f32, inverse_scale: f32) -> bool {
    let max = (content - size).max(0.0) * inverse_scale;
    y >= max - AT_END_SLACK
}

/// After layout, the transcript's scroll. While following, it is put at the end of what was laid
/// out (the next frame shows it), and the value put is remembered: a different one is the user's
/// scroll (the wheel, the scrollbar), which lets go unless it is still at the end. Not following,
/// a scroll of the user's back to the end follows again. Content growing never decides it.
#[allow(clippy::type_complexity)]
fn follow_end(
    mut chat: ResMut<AiChat>,
    mut q: Query<(&mut ScrollPosition, &ComputedNode), With<TranscriptArea>>,
    mut pill: Query<(&mut Node, &mut Visibility), With<NewActivityPill>>,
) {
    for (mut pos, node) in &mut q {
        let inv = node.inverse_scale_factor();
        let (content, size) = (node.content_size().y, node.size().y);
        let end = at_end(pos.y, content, size, inv);
        let max = (content - size).max(0.0) * inv;
        let moved = chat.scrolled_to.is_some_and(|y| y != pos.y);
        if chat.stick {
            if moved && !end {
                chat.stick = false;
                chat.scrolled_to = None;
                continue;
            }
            if pos.y != max {
                pos.y = max;
            }
            chat.scrolled_to = Some(max);
        } else if moved && end {
            chat.stick = true;
            chat.unseen = false;
            chat.scrolled_to = Some(pos.y);
        } else {
            chat.scrolled_to = Some(pos.y);
        }
    }
    let show = !chat.stick && chat.unseen;
    for (mut n, mut vis) in &mut pill {
        let want = if show { Display::Flex } else { Display::None };
        if n.display != want {
            n.display = want;
            *vis = if show {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            };
        }
    }
}

// -------------------------------------------------------------------------------------------
// Input

fn on_submit(ev: On<TextSubmit>, names: Query<&Name>, mut commands: Commands) {
    if names
        .get(ev.entity)
        .is_ok_and(|n| n.as_str() == "ai-chat-input-field")
    {
        let text = ev.value.clone();
        commands.queue(move |w: &mut World| send(w, text, false));
    }
}

fn on_resize_drag(ev: On<PointerDrag>, names: Query<&Name>, mut chat: ResMut<AiChat>) {
    if names
        .get(ev.entity)
        .is_ok_and(|n| n.as_str() == "ai-chat-resize")
    {
        // Dragging left widens the panel (it sits on the right).
        chat.width = (chat.width - ev.delta.x).clamp(MIN_WIDTH, MAX_WIDTH);
    }
}

fn on_activate(a: On<Activate>, q: Query<&Name>, mut commands: Commands) {
    let Ok(name) = q.get(a.entity).map(|n| n.as_str().to_string()) else {
        return;
    };
    if !name.starts_with("ai-chat-") {
        return;
    }
    commands.queue(move |w: &mut World| match name.as_str() {
        "ai-chat-close" => w.resource_mut::<AiChat>().open = false,
        "ai-chat-new" => new_chat(w),
        "ai-chat-settings" | "ai-chat-settings-banner" => {
            crate::preferences_dialog::open_preferences_at(
                w,
                crate::preferences_dialog::Section::Assistants,
            )
        }
        "ai-chat-send" => {
            let text = input_text(w);
            send(w, text, false);
        }
        "ai-chat-stop" => stop(w),
        "ai-chat-mic" => toggle_listening(w),
        "ai-chat-attach" => {
            let theme = w.resource::<Theme>().clone();
            let dir = cadrs_ui::file_picker::home_dir().unwrap_or_default();
            let mut commands = w.commands();
            cadrs_ui::file_picker::open_files_picker(
                &mut commands,
                &theme,
                "ai-chat-attach-picker",
                &tr("ai-chat-attach"),
                "ai-chat-attach",
                dir,
                &[],
            );
            w.flush();
        }
        "ai-chat-new-activity-button" => {
            let mut chat = w.resource_mut::<AiChat>();
            chat.stick = true;
            chat.scrolled_to = None;
            chat.unseen = false;
        }
        "ai-chat-allow" | "ai-chat-deny" => answer(w, name == "ai-chat-allow"),
        "ai-chat-consent" => {
            let provider = w.resource::<AiSettings>().config.provider;
            set_config(w, |c| {
                if c.provider.is_cloud() && !c.consented.contains(&provider) {
                    c.consented.push(provider);
                }
                if c.stt.kind.is_cloud() {
                    c.stt_consented = true;
                }
            });
            w.resource_mut::<AiChat>().status = None;
        }
        n if n.starts_with("ai-chat-toggle-") => {
            if let Ok(i) = n["ai-chat-toggle-".len()..].parse::<usize>() {
                let mut chat = w.resource_mut::<AiChat>();
                if !chat.toggled.remove(&i) {
                    chat.toggled.insert(i);
                }
                chat.dirty.push(Change::Updated(i));
            }
        }
        n if n.starts_with("ai-chat-unattach-") => {
            if let Ok(i) = n["ai-chat-unattach-".len()..].parse::<usize>() {
                let mut chat = w.resource_mut::<AiChat>();
                if i < chat.pending.len() {
                    chat.pending.remove(i);
                }
            }
        }
        n if n.starts_with("ai-chat-undo-turn-") => {
            if let Ok(turn) = n["ai-chat-undo-turn-".len()..].parse::<TurnId>() {
                undo_turn(w, turn);
            }
        }
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_end_is_within_a_line_of_the_bottom() {
        // 1000 px of content in a 400 px area at scale 1: the end is at 600.
        assert!(at_end(600.0, 1000.0, 400.0, 1.0));
        assert!(at_end(590.0, 1000.0, 400.0, 1.0));
        assert!(!at_end(500.0, 1000.0, 400.0, 1.0));
        // Content that fits is always at its end.
        assert!(at_end(0.0, 300.0, 400.0, 1.0));
        // At scale 2 the physical sizes halve to logical.
        assert!(!at_end(300.0, 2000.0, 800.0, 0.5));
        assert!(at_end(600.0, 2000.0, 800.0, 0.5));
    }

    #[test]
    fn a_small_picture_goes_as_it_is_and_a_large_one_is_scaled_down() {
        let small = image::RgbaImage::new(10, 20);
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(small)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let a = image_for_model(&png, "image/png").unwrap();
        assert_eq!(a.mime, "image/png");
        use base64::Engine;
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(&a.base64)
                .unwrap(),
            png
        );

        let big = image::RgbaImage::new(IMAGE_SEND_MAX_SIDE * 2, 100);
        let mut png = Vec::new();
        image::DynamicImage::ImageRgba8(big)
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .unwrap();
        let a = image_for_model(&png, "image/png").unwrap();
        let back = image::load_from_memory(
            &base64::engine::general_purpose::STANDARD
                .decode(&a.base64)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(back.width(), IMAGE_SEND_MAX_SIDE);
        assert_eq!(back.height(), 50);
    }

    #[test]
    fn text_files_attach_as_text_and_binary_ones_are_refused() {
        let dir = std::env::temp_dir().join(format!("cadrs-ai-attach-{}", std::process::id()));
        cadrs_fs::create_dir_all(&dir).unwrap();
        let txt = dir.join("notes.txt");
        cadrs_fs::write(&txt, "hole 6 mm").unwrap();
        assert!(
            matches!(attachment_of(&txt), Ok(Attachment::Text { text, .. }) if text == "hole 6 mm")
        );
        let bin = dir.join("blob.bin");
        cadrs_fs::write(&bin, [0xff, 0xfe, 0x00, 0x80]).unwrap();
        assert!(attachment_of(&bin).is_err());
        let _ = cadrs_fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_level_bar_is_on_a_decibel_scale() {
        assert_eq!(level_fill(0.0), 0.0);
        assert_eq!(level_fill(1.0), 1.0);
        // −30 dBFS is half way from the floor (−60) to full scale.
        assert!((level_fill(10f32.powf(-30.0 / 20.0)) - 0.5).abs() < 1e-5);
        assert_eq!(level_fill(1e-6), 0.0);
    }

    #[test]
    fn short_labels_cut_with_an_ellipsis() {
        assert_eq!(short("make a box", 48), "make a box");
        assert_eq!(short("abcdef", 3), "abc…");
        assert_eq!(short("a\nb", 10), "a b");
    }
}
