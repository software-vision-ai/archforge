pub mod account;
pub mod history;
pub mod parse;
pub mod rpc;

use std::collections::{HashMap, VecDeque};
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use archforge_secrets::Secret;
use serde_json::{Value, json};
use zeroize::Zeroizing;

pub use account::{AccountEvent, AccountState, BrowserLogin, CancelStatus, CodexAccount, DeviceLogin, LoginId, LoginOutcome, ModelInfo};
pub use history::History;
pub use parse::{SignedInWith, kind_of};
pub use rpc::{EXPIRED_SIGN_IN_MESSAGES, RpcError};

pub use crate::claude::{Bridge, Model, Start};
use crate::session::{AgentSession, SessionEvent, Skipped, ToolServer, TurnOutcome};
use crate::{AgentError, ConversationFolder, ErrorKind, Exit, Limits, Runtime, RuntimeKind, SpawnRequest, Workspace, spawn};
use rpc::{Conn, Incoming, LINES_PER_CALL};

pub const HOME_FOLDER: &str = "codex-home";
pub const SERVER_NAME: &str = "archforge";
pub const KEY_LABEL: &str = "OPENAI_API_KEY";
pub const MIN_REQUEST_TIMEOUT: Duration = Duration::from_millis(10);
pub const MAX_REQUEST_TIMEOUT: Duration = Duration::from_secs(600);
pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
pub const MIN_SESSION_LINE_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_INSTRUCTIONS_BYTES: usize = 64 * 1024;
pub const LATE_FACTOR: u32 = 10;
pub const MAX_LATE: usize = 16;
pub const MAX_HELD_STATUSES: usize = 64;
pub const MAX_HELD_BYTES: usize = 1024 * 1024;
const DISABLED: [&str; 14] = [
    "shell_tool",
    "unified_exec",
    "apps",
    "plugins",
    "multi_agent",
    "view_image",
    "image_generation",
    "browser_use",
    "computer_use",
    "goals",
    "hooks",
    "skill_search",
    "tool_suggest",
    "sleep_tool",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CredentialStore {
    Ephemeral,
    File,
}

impl CredentialStore {
    pub fn as_str(self) -> &'static str {
        match self {
            CredentialStore::Ephemeral => "ephemeral",
            CredentialStore::File => "file",
        }
    }
}

#[derive(Debug)]
pub enum Auth {
    ApiKey(Secret),
    ChatGpt,
}

impl Auth {
    pub fn store(&self) -> CredentialStore {
        match self {
            Auth::ApiKey(_) => CredentialStore::Ephemeral,
            Auth::ChatGpt => CredentialStore::File,
        }
    }

    pub fn signed_in_with(&self) -> SignedInWith {
        match self {
            Auth::ApiKey(_) => SignedInWith::ApiKey,
            Auth::ChatGpt => SignedInWith::ChatGpt,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexHome {
    path: PathBuf,
}

impl CodexHome {
    pub fn open(workspace: &Workspace) -> Result<CodexHome, AgentError> {
        let path = workspace.root().join(HOME_FOLDER);
        crate::folder::ensure_private(&path, crate::sys::current_uid())?;
        Ok(CodexHome { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodexConfig {
    pub start: Start,
    pub model: Option<Model>,
    pub bridge: Option<Bridge>,
    pub instructions: Option<String>,
    pub limits: Limits,
    pub request_timeout: Duration,
}

pub fn command_line(store: CredentialStore, bridge: Option<&Bridge>) -> Result<Vec<OsString>, AgentError> {
    let mut args: Vec<String> = vec!["app-server".into(), "--strict-config".into()];
    for value in [
        format!("cli_auth_credentials_store={}", toml_string("credential store", store.as_str())?),
        "history.persistence=\"none\"".to_owned(),
        "analytics.enabled=false".to_owned(),
        "web_search=\"disabled\"".to_owned(),
    ] {
        args.push("-c".into());
        args.push(value);
    }
    for feature in DISABLED {
        args.push("--disable".into());
        args.push(feature.into());
    }
    if let Some(bridge) = bridge {
        for value in bridge_overrides(bridge)? {
            args.push("-c".into());
            args.push(value);
        }
    }
    Ok(args.into_iter().map(OsString::from).collect())
}

fn bridge_overrides(bridge: &Bridge) -> Result<Vec<String>, AgentError> {
    let (cli, bridge_args) = crate::claude::bridge_command(bridge)?;
    let mut quoted = Vec::new();
    for arg in &bridge_args {
        quoted.push(toml_string("bridge argument", arg)?);
    }
    Ok(vec![
        format!("mcp_servers.{SERVER_NAME}.command={}", toml_string("archforge-cli path", &cli)?),
        format!("mcp_servers.{SERVER_NAME}.args=[{}]", quoted.join(",")),
        format!("mcp_servers.{SERVER_NAME}.startup_timeout_sec=10"),
        format!("mcp_servers.{SERVER_NAME}.tool_timeout_sec=60"),
    ])
}

fn toml_string(what: &'static str, text: &str) -> Result<String, AgentError> {
    if text.chars().any(char::is_control) {
        return Err(setting(what, text, "it holds a control character"));
    }
    serde_json::to_string(text).map_err(|e| setting(what, text, &e.to_string()))
}

fn setting(what: &'static str, value: &str, reason: &str) -> AgentError {
    AgentError::InvalidSetting { setting: what, bytes: value.len(), reason: reason.to_owned() }
}

pub(crate) fn timeout_check(timeout: Duration) -> Result<(), AgentError> {
    if timeout < MIN_REQUEST_TIMEOUT || timeout > MAX_REQUEST_TIMEOUT {
        return Err(AgentError::InvalidLimit {
            limit: "request timeout (ms)",
            value: timeout.as_millis(),
            accepted: format!("{} to {}", MIN_REQUEST_TIMEOUT.as_millis(), MAX_REQUEST_TIMEOUT.as_millis()),
        });
    }
    Ok(())
}

pub(crate) fn checked_api_key(key: &Secret) -> Result<(), AgentError> {
    let fits = key.expose().bytes().all(|b| (0x21..=0x7e).contains(&b) && b != b'"' && b != b'\\');
    if fits {
        Ok(())
    } else {
        Err(AgentError::InvalidSetting {
            setting: "Codex API key",
            bytes: key.expose().len(),
            reason: "a key is printable ASCII without quotes or backslashes".to_owned(),
        })
    }
}

pub(crate) fn api_key_line(id: u64, key: &Secret) -> Zeroizing<String> {
    let mut line = Zeroizing::new(String::with_capacity(account::key_line_len(id, key.expose())));
    account::write_key_line(&mut line, id, key.expose());
    line
}

pub(crate) mod initialize {
    use serde_json::{Value, json};

    use crate::{AgentError, ErrorKind, Fit, RuntimeKind, Version};

    pub(crate) fn params() -> Value {
        json!({
            "clientInfo": { "name": "archforge", "title": "Archforge", "version": env!("CARGO_PKG_VERSION") },
            "capabilities": { "experimentalApi": false, "requestAttestation": false },
        })
    }

    pub(crate) fn check(answer: &Value) -> Result<(), AgentError> {
        let agent = answer.get("userAgent").and_then(Value::as_str).ok_or_else(|| AgentError::Unreadable {
            runtime: RuntimeKind::Codex,
            request: "initialize",
            reason: "its userAgent is missing or not text".to_owned(),
        })?;
        let version = agent.split_once('/').and_then(|(_, rest)| rest.split(' ').next()).and_then(Version::parse);
        let Some(version) = version else {
            log::warn!("codex's handshake names no version Archforge can read");
            return Ok(());
        };
        let range = RuntimeKind::Codex.range();
        match range.fit(version) {
            Fit::Tested => Ok(()),
            Fit::NewerThanTested => {
                log::warn!("codex {version} is newer than {}, the version Archforge was tested with", range.tested);
                Ok(())
            }
            Fit::TooOld | Fit::TooNew => Err(AgentError::reported(
                ErrorKind::MissingRuntime,
                &format!("codex says it is version {version}, outside the versions Archforge works with ({} up to {})", range.floor, range.below),
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    Initialize,
    Login,
    ThreadStart,
    Inject { thread: String },
    TurnStart { turn: u64, thread: String },
    Interrupt { turn: u64 },
    Unsubscribe { thread: String },
    LateInterrupt { thread: String },
}

impl Call {
    fn method(&self) -> &'static str {
        match self {
            Call::Initialize => "initialize",
            Call::Login => "account/login/start",
            Call::ThreadStart => "thread/start",
            Call::Inject { .. } => "thread/inject_items",
            Call::TurnStart { .. } => "turn/start",
            Call::Interrupt { .. } | Call::LateInterrupt { .. } => "turn/interrupt",
            Call::Unsubscribe { .. } => "thread/unsubscribe",
        }
    }
}

#[derive(Debug)]
struct Pending {
    call: Call,
    sent: Instant,
    deadline: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handshake {
    Initializing,
    SigningIn,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ThreadState {
    None,
    Starting,
    Injecting { id: String, model: String, next: usize },
    Ready { id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    None,
    Wanted { at: Instant },
    Sent,
    Failed { deadline: Instant },
}

struct Turn {
    number: u64,
    text: String,
    thread: Option<String>,
    sent: bool,
    accepted: bool,
    accepted_at: Option<Instant>,
    id: Option<String>,
    stop: Stop,
    last_error: Option<AgentError>,
    retries: u32,
}

impl fmt::Debug for Turn {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Turn")
            .field("number", &self.number)
            .field("text_bytes", &self.text.len())
            .field("sent", &self.sent)
            .field("accepted", &self.accepted)
            .field("named", &self.id.is_some())
            .field("stop", &self.stop)
            .finish()
    }
}

impl Turn {
    fn unnamed_stop_due(&self, timeout: Duration) -> Option<Instant> {
        match (self.stop, self.accepted_at, &self.id) {
            (Stop::Wanted { at }, Some(accepted), None) => at.max(accepted).checked_add(timeout),
            _ => None,
        }
    }
}

#[derive(Debug)]
struct LateStart {
    request: u64,
    forget_at: Instant,
}

#[derive(Debug)]
struct Retired {
    thread: String,
    request: u64,
    forget_at: Instant,
}

pub struct CodexSession {
    conn: Conn,
    copy_path: PathBuf,
    work: String,
    model: Option<Model>,
    instructions: Option<String>,
    signed_in_with: SignedInWith,
    request_timeout: Duration,
    max_line_bytes: usize,
    key: Option<Secret>,
    handshake: Handshake,
    thread: ThreadState,
    history: History,
    damaged_copy: Option<PathBuf>,
    calls: HashMap<u64, Pending>,
    late_starts: VecDeque<LateStart>,
    retired: VecDeque<Retired>,
    held: Vec<(Option<String>, ToolServer)>,
    held_bytes: usize,
    servers: Vec<ToolServer>,
    thread_model: String,
    unsaved: Option<AgentError>,
    turn: Option<Turn>,
    turns: u64,
    events: VecDeque<SessionEvent>,
    skipped: u64,
    ended: bool,
}

impl fmt::Debug for CodexSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CodexSession")
            .field("conn", &self.conn)
            .field("handshake", &self.handshake)
            .field("thread_ready", &matches!(self.thread, ThreadState::Ready { .. }))
            .field("history", &self.history)
            .field("calls", &self.calls.len())
            .field("turn", &self.turn.as_ref().map(|t| t.number))
            .field("key_held", &self.key.is_some())
            .field("skipped", &self.skipped)
            .field("ended", &self.ended)
            .finish()
    }
}

impl CodexSession {
    pub fn start(
        runtime: &Runtime,
        folder: &ConversationFolder,
        home: &CodexHome,
        config: CodexConfig,
        auth: Auth,
    ) -> Result<CodexSession, AgentError> {
        if runtime.kind() != RuntimeKind::Codex {
            return Err(AgentError::InvalidSetting {
                setting: "runtime",
                bytes: 0,
                reason: format!("the Codex adapter cannot drive {}", runtime.kind()),
            });
        }
        if !crate::sys::AVAILABLE {
            return Err(AgentError::NotAvailable);
        }
        config.limits.check()?;
        if config.limits.max_line_bytes < MIN_SESSION_LINE_BYTES {
            return Err(AgentError::InvalidLimit {
                limit: "max_line_bytes for a Codex session",
                value: u128::try_from(config.limits.max_line_bytes).unwrap_or(u128::MAX),
                accepted: format!("{MIN_SESSION_LINE_BYTES} to {}", Limits::MAX_LINE_BYTES),
            });
        }
        timeout_check(config.request_timeout)?;
        if let Some(instructions) = &config.instructions
            && instructions.len() > MAX_INSTRUCTIONS_BYTES
        {
            return Err(setting("instructions", instructions, &format!("instructions are at most {MAX_INSTRUCTIONS_BYTES} bytes")));
        }
        let work = folder
            .work()
            .to_str()
            .map(str::to_owned)
            .ok_or_else(|| AgentError::Folder { path: folder.work().to_path_buf(), problem: "is not UTF-8 text, which Codex needs".to_owned() })?;
        if let Auth::ApiKey(key) = &auth {
            checked_api_key(key)?;
        }
        let copy_path = folder.path().join(history::COPY_FILE);
        let (history, damaged_copy) = match config.start {
            Start::New => match std::fs::symlink_metadata(&copy_path) {
                Ok(_) => {
                    return Err(AgentError::Folder {
                        path: copy_path,
                        problem:
                            "already holds a conversation copy; a new conversation starts in a fresh folder, and Start::Resume continues this one"
                                .to_owned(),
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (History::default(), None),
                Err(e) => return Err(AgentError::Folder { path: copy_path, problem: format!("cannot be checked for a conversation copy: {e}") }),
            },
            Start::Resume => History::load(&copy_path)?,
        };
        let store = auth.store();
        let signed_in_with = auth.signed_in_with();
        let (input_secrets, key) = match auth {
            Auth::ApiKey(key) => {
                let scrub = Secret::new(key.expose().to_owned()).map_err(|e| AgentError::InvalidSetting {
                    setting: "Codex API key",
                    bytes: 0,
                    reason: e.to_string(),
                })?;
                (vec![(KEY_LABEL.to_owned(), scrub)], Some(key))
            }
            Auth::ChatGpt => (Vec::new(), None),
        };
        let request = SpawnRequest {
            args: command_line(store, config.bridge.as_ref())?,
            input_secrets,
            config_dir: Some(home.path().to_path_buf()),
            limits: config.limits,
            ..SpawnRequest::default()
        };
        let process = spawn(runtime, folder, request)?;
        let mut session = CodexSession {
            conn: Conn::new(process),
            copy_path,
            work,
            model: config.model,
            instructions: config.instructions,
            signed_in_with,
            request_timeout: config.request_timeout,
            max_line_bytes: config.limits.max_line_bytes,
            key,
            handshake: Handshake::Initializing,
            thread: ThreadState::None,
            history,
            damaged_copy,
            calls: HashMap::new(),
            late_starts: VecDeque::new(),
            retired: VecDeque::new(),
            held: Vec::new(),
            held_bytes: 0,
            servers: Vec::new(),
            thread_model: String::new(),
            unsaved: None,
            turn: None,
            turns: 0,
            events: VecDeque::new(),
            skipped: 0,
            ended: false,
        };
        session.request(Call::Initialize, Some(initialize::params()))?;
        Ok(session)
    }

    pub fn damaged_copy(&self) -> Option<&Path> {
        self.damaged_copy.as_deref()
    }

    pub fn copy_error(&self) -> Option<&AgentError> {
        self.unsaved.as_ref()
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    pub fn turn_running(&self) -> bool {
        self.turn.is_some()
    }

    pub fn process(&self) -> &crate::RuntimeProcess {
        self.conn.process()
    }

    #[cfg(feature = "testing")]
    pub fn set_request_timeout(&mut self, timeout: Duration) -> Result<(), AgentError> {
        timeout_check(timeout)?;
        self.request_timeout = timeout;
        Ok(())
    }

    fn request(&mut self, call: Call, params: Option<Value>) -> Result<u64, AgentError> {
        let id = self.conn.request(call.method(), params)?;
        self.pending(id, call);
        Ok(id)
    }

    fn pending(&mut self, id: u64, call: Call) {
        let sent = Instant::now();
        let deadline = sent.checked_add(self.request_timeout).unwrap_or(sent);
        self.calls.insert(id, Pending { call, sent, deadline });
    }

    fn fail(&mut self, reason: AgentError) {
        if let Some(turn) = self.turn.take() {
            self.settle_history(&turn);
            self.events.push_back(SessionEvent::TurnFinished { outcome: TurnOutcome::Failed(reason.clone()), usage: Default::default() });
        }
        self.conn.fail(reason);
    }

    fn settle_history(&mut self, turn: &Turn) {
        if turn.sent || turn.accepted {
            self.history.keep();
            self.history.trim();
            self.save();
        } else {
            self.history.restore();
        }
    }

    fn save(&mut self) {
        match self.history.save(&self.copy_path) {
            Ok(()) => self.unsaved = None,
            Err(e) => {
                log::warn!("the conversation's copy could not be saved: {e}");
                self.unsaved = Some(e);
            }
        }
    }

    fn close_turn(&mut self, outcome: TurnOutcome) {
        if let Some(turn) = self.turn.take() {
            self.settle_history(&turn);
            self.events.push_back(SessionEvent::TurnFinished { outcome, usage: Default::default() });
        }
    }

    fn advance(&mut self) -> Result<(), AgentError> {
        let waiting = self.turn.as_ref().is_some_and(|t| !t.sent);
        if !waiting || self.handshake != Handshake::Done {
            return Ok(());
        }
        match self.thread.clone() {
            ThreadState::None => {
                let mut params = json!({ "approvalPolicy": "on-request", "cwd": self.work, "ephemeral": true, "sandbox": "read-only" });
                if let Some(object) = params.as_object_mut() {
                    if let Some(model) = &self.model {
                        object.insert("model".to_owned(), json!(model.as_str()));
                    }
                    if let Some(instructions) = &self.instructions {
                        object.insert("developerInstructions".to_owned(), json!(instructions));
                    }
                }
                self.request(Call::ThreadStart, Some(params))?;
                self.thread = ThreadState::Starting;
                Ok(())
            }
            ThreadState::Starting | ThreadState::Injecting { .. } => Ok(()),
            ThreadState::Ready { id } => {
                let Some(turn) = self.turn.as_ref() else { return Ok(()) };
                let mut params = json!({ "threadId": id, "input": [{ "type": "text", "text": turn.text, "text_elements": [] }] });
                if let (Some(model), Some(object)) = (&self.model, params.as_object_mut()) {
                    object.insert("model".to_owned(), json!(model.as_str()));
                }
                let number = turn.number;
                self.request(Call::TurnStart { turn: number, thread: id.clone() }, Some(params))?;
                if let Some(turn) = self.turn.as_mut() {
                    turn.sent = true;
                    turn.thread = Some(id);
                }
                Ok(())
            }
        }
    }

    fn advance_or_fail_turn(&mut self) {
        if let Err(e) = self.advance() {
            self.close_turn(TurnOutcome::Failed(e));
        }
    }

    fn thread_failed(&mut self, error: AgentError) {
        self.thread = ThreadState::None;
        self.held.clear();
        self.held_bytes = 0;
        self.close_turn(TurnOutcome::Failed(error));
    }

    fn thread_ready(&mut self, id: String, model: String) {
        self.thread = ThreadState::Ready { id: id.clone() };
        self.thread_model = model.clone();
        self.events.push_back(SessionEvent::Started { session_id: id, model, tools: Vec::new(), servers: self.servers.clone() });
        self.advance_or_fail_turn();
    }

    fn inject(&mut self, id: String, model: String, next: usize) {
        let messages = self.history.before_turn();
        if next >= messages.len() {
            self.thread_ready(id, model);
            return;
        }
        let budget = self.max_line_bytes / 2;
        let mut items = Vec::new();
        let mut bytes = 0usize;
        let mut end = next;
        for message in messages.iter().skip(next) {
            let item = match message.role {
                history::Role::User => json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": message.text }] }),
                history::Role::Assistant => {
                    json!({ "type": "message", "role": "assistant", "content": [{ "type": "output_text", "text": message.text }] })
                }
            };
            let size = item.to_string().len();
            if !items.is_empty() && bytes.saturating_add(size) > budget {
                break;
            }
            bytes = bytes.saturating_add(size);
            items.push(item);
            end = end.saturating_add(1);
        }
        match self.request(Call::Inject { thread: id.clone() }, Some(json!({ "threadId": id, "items": items }))) {
            Ok(_) => self.thread = ThreadState::Injecting { id, model, next: end },
            Err(e) => {
                self.unsubscribe(&id);
                self.thread_failed(e);
            }
        }
    }

    fn unsubscribe(&mut self, id: &str) {
        if !self.conn.is_open() {
            return;
        }
        if let Err(e) = self.request(Call::Unsubscribe { thread: id.to_owned() }, Some(json!({ "threadId": id }))) {
            log::warn!("a codex thread could not be released: {e}");
        }
    }

    fn send_interrupt(&mut self) {
        let Some(turn) = self.turn.as_ref() else { return };
        let (Some(thread), Some(turn_id)) = (turn.thread.clone(), turn.id.clone()) else { return };
        let number = turn.number;
        let sent = self.request(Call::Interrupt { turn: number }, Some(json!({ "threadId": thread, "turnId": turn_id })));
        if let Some(turn) = self.turn.as_mut() {
            turn.stop = match sent {
                Ok(_) => Stop::Sent,
                Err(e) => {
                    log::warn!("codex's stop request could not be sent: {e}");
                    Stop::Failed { deadline: deadline_after(self.request_timeout) }
                }
            };
        }
    }

    fn is_current(&self, turn: u64) -> bool {
        self.turn.as_ref().is_some_and(|t| t.number == turn)
    }

    fn tick(&mut self, now: Instant) {
        let due: Vec<u64> = self.calls.iter().filter(|(_, p)| p.deadline <= now).map(|(id, _)| *id).collect();
        for id in due {
            if let Some(pending) = self.calls.remove(&id) {
                self.timed_out(id, pending);
            }
        }
        if let Some((stop, unnamed_due)) = self.turn.as_ref().map(|t| (t.stop, t.unnamed_stop_due(self.request_timeout))) {
            match stop {
                Stop::Failed { deadline } if deadline <= now => {
                    self.fail(AgentError::reported(
                        ErrorKind::Other,
                        "codex did not stop the turn and may still be running it, so the session was ended; start it again with Start::Resume to go on with the conversation",
                    ));
                    return;
                }
                Stop::Wanted { .. } if unnamed_due.is_some_and(|due| due <= now) => {
                    log::warn!("codex never named the turn being stopped; its thread is released");
                    if let ThreadState::Ready { id } = self.thread.clone() {
                        self.unsubscribe(&id);
                    }
                    self.thread = ThreadState::None;
                    self.close_turn(TurnOutcome::Stopped);
                }
                _ => {}
            }
        }
        while self.late_starts.front().is_some_and(|l| l.forget_at <= now) {
            self.late_starts.pop_front();
        }
        while let Some(at) = self.retired.iter().position(|r| r.forget_at <= now) {
            if let Some(retired) = self.retired.remove(at) {
                self.unsubscribe(&retired.thread);
            }
        }
    }

    fn next_timer(&self) -> Option<Instant> {
        let calls = self.calls.values().map(|p| p.deadline);
        let stop = self.turn.as_ref().and_then(|t| match t.stop {
            Stop::Failed { deadline } => Some(deadline),
            Stop::Wanted { .. } => t.unnamed_stop_due(self.request_timeout),
            _ => None,
        });
        let late = self.late_starts.iter().map(|l| l.forget_at);
        let retired = self.retired.iter().map(|r| r.forget_at);
        calls.chain(stop).chain(late).chain(retired).min()
    }

    fn timed_out(&mut self, id: u64, pending: Pending) {
        let error = AgentError::TimedOut {
            runtime: RuntimeKind::Codex,
            request: pending.call.method(),
            after_ms: pending.deadline.saturating_duration_since(pending.sent).as_millis(),
        };
        match pending.call {
            Call::Initialize | Call::Login => self.fail(error),
            Call::ThreadStart => {
                if self.late_starts.len() >= MAX_LATE {
                    log::warn!("too many codex thread starts timed out; the oldest is forgotten, and a thread it starts late stays until codex ends");
                    self.late_starts.pop_front();
                }
                self.late_starts.push_back(LateStart { request: id, forget_at: late_deadline(self.request_timeout) });
                self.thread_failed(error);
            }
            Call::Inject { thread } => {
                self.unsubscribe(&thread);
                self.thread_failed(error);
            }
            Call::TurnStart { turn, thread } => {
                if !self.is_current(turn) {
                    return;
                }
                if self.retired.len() >= MAX_LATE
                    && let Some(oldest) = self.retired.pop_front()
                {
                    self.unsubscribe(&oldest.thread);
                }
                self.retired.push_back(Retired { thread, request: id, forget_at: late_deadline(self.request_timeout) });
                self.thread = ThreadState::None;
                self.close_turn(TurnOutcome::Failed(error));
            }
            Call::Interrupt { turn } => {
                if let Some(open) = self.turn.as_mut()
                    && open.number == turn
                    && open.stop == Stop::Sent
                {
                    log::warn!("codex did not answer the stop request in time; the turn gets one more request timeout to end");
                    open.stop = Stop::Failed { deadline: deadline_after(self.request_timeout) };
                }
            }
            Call::Unsubscribe { .. } => log::warn!("codex did not answer a thread's release in time"),
            Call::LateInterrupt { thread } => self.unsubscribe(&thread),
        }
    }

    fn take(&mut self, incoming: Incoming) {
        match incoming {
            Incoming::Response { id, result } => self.answer(id, result),
            Incoming::Notification { method, params } => self.notification(&method, &params),
            Incoming::Request { id, method } => self.server_request(&id, &method),
            Incoming::Skipped(why) => {
                self.skipped = self.skipped.saturating_add(1);
                self.events.push_back(SessionEvent::Ignored(why));
            }
            Incoming::Ended { exit, error } => self.finish(exit, error),
        }
    }

    fn finish(&mut self, exit: Option<Exit>, error: Option<AgentError>) {
        self.ended = true;
        self.calls.clear();
        if let Some(turn) = self.turn.take() {
            self.settle_history(&turn);
            let failed = error.clone().unwrap_or_else(|| AgentError::reported(ErrorKind::Other, "codex ended before the turn did"));
            self.events.push_back(SessionEvent::TurnFinished { outcome: TurnOutcome::Failed(failed), usage: Default::default() });
        }
        self.events.push_back(SessionEvent::Ended { exit, error });
    }

    fn answer(&mut self, id: u64, result: Result<Value, RpcError>) {
        let Some(pending) = self.calls.remove(&id) else {
            self.late_answer(id, result);
            return;
        };
        let method = pending.call.method();
        match pending.call {
            Call::Initialize => match result.map_err(|e| e.into_error(method, None)).and_then(|answer| initialize::check(&answer)) {
                Ok(()) => self.initialized(),
                Err(e) => self.fail(e),
            },
            Call::Login => {
                let accepted = result.map_err(|e| e.into_error(method, Some(ErrorKind::InvalidCredential))).and_then(|answer| {
                    match answer.get("type").and_then(Value::as_str) {
                        Some("apiKey") => Ok(()),
                        _ => {
                            Err(AgentError::Unreadable { runtime: RuntimeKind::Codex, request: method, reason: "its type is not apiKey".to_owned() })
                        }
                    }
                });
                match accepted {
                    Ok(()) => {
                        self.handshake = Handshake::Done;
                        self.advance_or_fail_turn();
                    }
                    Err(e) => self.fail(e),
                }
            }
            Call::ThreadStart => match result {
                Ok(answer) => match rpc::checked_id(answer.get("thread").and_then(|t| t.get("id"))) {
                    Some(thread) => {
                        let model = answer.get("model").and_then(Value::as_str).map(|m| parse::capped(m, crate::claude::MAX_NAME_BYTES));
                        if model.is_none() {
                            log::warn!("codex's thread names no model; Started says none");
                        }
                        let model = model.unwrap_or_default();
                        let held = std::mem::take(&mut self.held);
                        self.held_bytes = 0;
                        self.servers.clear();
                        for (named, server) in held {
                            if named.as_deref() == Some(thread.as_str()) {
                                update_server(&mut self.servers, server);
                            }
                        }
                        self.inject(thread, model, 0);
                    }
                    None => self.thread_failed(AgentError::Unreadable {
                        runtime: RuntimeKind::Codex,
                        request: method,
                        reason: "its thread id is not readable".to_owned(),
                    }),
                },
                Err(e) => self.thread_failed(e.into_error(method, None)),
            },
            Call::Inject { thread } => match (result, self.thread.clone()) {
                (Ok(_), ThreadState::Injecting { id, model, next }) if id == thread => self.inject(id, model, next),
                (Ok(_), _) => log::debug!("an injection answer came for a thread no longer being prepared"),
                (Err(e), _) => {
                    self.unsubscribe(&thread);
                    self.thread_failed(e.into_error(method, None));
                }
            },
            Call::TurnStart { turn, thread } => {
                if !self.is_current(turn) {
                    return;
                }
                match result {
                    Ok(answer) => {
                        self.history.keep();
                        self.save();
                        let named = rpc::checked_id(answer.get("turn").and_then(|t| t.get("id")));
                        let mut interrupt = false;
                        if let Some(open) = self.turn.as_mut() {
                            open.accepted = true;
                            open.accepted_at = Some(Instant::now());
                            open.thread = Some(thread);
                            if open.id.is_none() {
                                open.id = named;
                            }
                            interrupt = matches!(open.stop, Stop::Wanted { .. }) && open.id.is_some();
                        }
                        if interrupt {
                            self.send_interrupt();
                        }
                    }
                    Err(e) => {
                        let error = e.into_error(method, None);
                        self.history.restore();
                        if let Some(open) = self.turn.as_mut() {
                            open.sent = false;
                        }
                        self.close_turn(TurnOutcome::Failed(error));
                    }
                }
            }
            Call::Interrupt { turn } => {
                let Err(e) = result else { return };
                if let Some(open) = self.turn.as_mut()
                    && open.number == turn
                    && open.stop == Stop::Sent
                {
                    log::warn!("codex refused the stop request ({}); the turn gets one more request timeout to end", e.message);
                    open.stop = Stop::Failed { deadline: deadline_after(self.request_timeout) };
                }
            }
            Call::Unsubscribe { .. } => {
                if let Err(e) = result {
                    log::debug!("codex refused a thread's release: {}", e.message);
                }
            }
            Call::LateInterrupt { thread } => self.unsubscribe(&thread),
        }
    }

    fn initialized(&mut self) {
        if let Err(e) = self.conn.notify("initialized") {
            self.fail(e);
            return;
        }
        match self.key.take() {
            Some(key) => match self.conn.request_secret(|id| api_key_line(id, &key)) {
                Ok(id) => {
                    self.pending(id, Call::Login);
                    self.handshake = Handshake::SigningIn;
                }
                Err(e) => self.fail(e),
            },
            None => {
                self.handshake = Handshake::Done;
                self.advance_or_fail_turn();
            }
        }
    }

    fn late_answer(&mut self, id: u64, result: Result<Value, RpcError>) {
        if let Some(at) = self.late_starts.iter().position(|l| l.request == id) {
            self.late_starts.remove(at);
            if let Ok(answer) = result {
                match rpc::checked_id(answer.get("thread").and_then(|t| t.get("id"))) {
                    Some(thread) => self.unsubscribe(&thread),
                    None => log::warn!("a thread codex started late has no readable id, so it is not released"),
                }
            }
            return;
        }
        if let Some(at) = self.retired.iter().position(|r| r.request == id) {
            let named = result.ok().and_then(|answer| rpc::checked_id(answer.get("turn").and_then(|t| t.get("id"))));
            match named {
                Some(turn_id) => self.interrupt_retired(at, &turn_id),
                None => {
                    if let Some(retired) = self.retired.remove(at) {
                        self.unsubscribe(&retired.thread);
                    }
                }
            }
            return;
        }
        log::debug!("codex answered request {id} after it was given up; the answer is dropped");
    }

    fn interrupt_retired(&mut self, at: usize, turn_id: &str) {
        let Some(retired) = self.retired.remove(at) else { return };
        let thread = retired.thread;
        if self.request(Call::LateInterrupt { thread: thread.clone() }, Some(json!({ "threadId": thread, "turnId": turn_id }))).is_err() {
            self.unsubscribe(&thread);
        }
    }

    fn for_open_turn(&self, thread: Option<&str>, turn: Option<&str>) -> bool {
        let Some(open) = &self.turn else { return false };
        let thread_matches = open.thread.as_deref().is_some_and(|t| Some(t) == thread);
        let turn_matches = match (&open.id, turn) {
            (Some(id), Some(turn)) => id == turn,
            _ => true,
        };
        open.sent && thread_matches && turn_matches
    }

    fn notification(&mut self, method: &str, params: &Value) {
        let thread = parse::thread_of(params);
        let turn_id = parse::turn_of(params);
        match method {
            "turn/started" => {
                if let Some(at) = self.retired.iter().position(|r| Some(r.thread.as_str()) == thread.as_deref()) {
                    if let Some(turn_id) = &turn_id {
                        self.interrupt_retired(at, turn_id);
                    }
                    return;
                }
                if self.for_open_turn(thread.as_deref(), turn_id.as_deref()) {
                    let mut interrupt = false;
                    if let Some(open) = self.turn.as_mut()
                        && open.id.is_none()
                    {
                        open.id = turn_id;
                        interrupt = matches!(open.stop, Stop::Wanted { .. }) && open.id.is_some();
                    }
                    if interrupt {
                        self.send_interrupt();
                    }
                }
            }
            "turn/completed" => {
                if let Some(at) = self.retired.iter().position(|r| Some(r.thread.as_str()) == thread.as_deref()) {
                    if let Some(retired) = self.retired.remove(at) {
                        self.unsubscribe(&retired.thread);
                    }
                    return;
                }
                if self.for_open_turn(thread.as_deref(), turn_id.as_deref()) {
                    let Some(open) = self.turn.as_mut() else { return };
                    let stop_requested = open.stop != Stop::None;
                    let last_error = open.last_error.take();
                    let outcome = parse::turn_completed(params.get("turn").unwrap_or(&Value::Null), last_error, stop_requested, self.signed_in_with);
                    open.accepted = true;
                    self.close_turn(outcome);
                }
            }
            "item/agentMessage/delta" => {
                if self.for_open_turn(thread.as_deref(), turn_id.as_deref())
                    && let Some(event) = parse::delta(params)
                {
                    self.events.push_back(event);
                }
            }
            "item/started" => {
                if self.for_open_turn(thread.as_deref(), turn_id.as_deref())
                    && let Some(event) = parse::item_started(params)
                {
                    self.events.push_back(event);
                }
            }
            "item/completed" => {
                if self.for_open_turn(thread.as_deref(), turn_id.as_deref())
                    && let Some((event, answer)) = parse::item_completed(params)
                {
                    if let Some(text) = answer
                        && self.turn.as_ref().is_some_and(|t| t.sent)
                    {
                        self.history.push_answer(&text);
                    }
                    self.events.push_back(event);
                }
            }
            "error" => {
                if !self.for_open_turn(thread.as_deref(), turn_id.as_deref()) {
                    return;
                }
                let Some(error) = params.get("error").and_then(|e| parse::failure(e, self.signed_in_with)) else { return };
                let Some(open) = self.turn.as_mut() else { return };
                if params.get("willRetry").and_then(Value::as_bool) == Some(true) {
                    open.retries = open.retries.saturating_add(1);
                    let kind = error.kind();
                    self.events.push_back(SessionEvent::Retrying { attempt: open.retries, max_attempts: None, delay_ms: None, kind });
                } else {
                    open.last_error = Some(error);
                }
            }
            "mcpServer/startupStatus/updated" => self.server_status(params),
            "account/login/completed" => {
                if params.get("success").and_then(Value::as_bool) == Some(false) {
                    self.fail(AgentError::reported(ErrorKind::InvalidCredential, "codex did not accept the API key"));
                }
            }
            "account/updated" => {
                if params.get("authMode").is_some_and(Value::is_null) {
                    log::warn!("codex says it is no longer signed in");
                }
            }
            "thread/started"
            | "thread/status/changed"
            | "thread/tokenUsage/updated"
            | "thread/name/updated"
            | "thread/settings/updated"
            | "thread/compacted"
            | "thread/closed"
            | "remoteControl/status/changed"
            | "account/rateLimits/updated"
            | "serverRequest/resolved"
            | "turn/diff/updated"
            | "turn/plan/updated"
            | "item/plan/delta"
            | "item/mcpToolCall/progress"
            | "item/reasoning/summaryTextDelta"
            | "item/reasoning/summaryPartAdded"
            | "item/reasoning/textDelta"
            | "item/commandExecution/outputDelta"
            | "item/fileChange/outputDelta"
            | "hook/started"
            | "hook/completed"
            | "model/rerouted"
            | "modelProvider/authRecoveryStarted"
            | "modelProvider/authRecoveryCompleted"
            | "warning"
            | "configWarning"
            | "deprecationNotice" => {}
            other => {
                let kind = rpc::kind_name(other);
                log::debug!("codex sent the notification {kind}, which Archforge does not read; it was skipped");
                self.skipped = self.skipped.saturating_add(1);
                self.events.push_back(SessionEvent::Ignored(Skipped::Unknown { kind }));
            }
        }
    }

    fn server_status(&mut self, params: &Value) {
        let Some((named, server)) = parse::server_status(params) else {
            self.skipped = self.skipped.saturating_add(1);
            self.events
                .push_back(SessionEvent::Ignored(Skipped::Malformed { kind: "mcpServer/startupStatus/updated", reason: "it has no name or state" }));
            return;
        };
        match self.thread.clone() {
            ThreadState::Starting => {
                let size = server.name.len().saturating_add(server.status.len()).saturating_add(named.as_ref().map_or(0, String::len));
                if self.held.len() >= MAX_HELD_STATUSES || self.held_bytes.saturating_add(size) > MAX_HELD_BYTES {
                    log::warn!("too many tool server states came before codex's thread; one was dropped");
                    return;
                }
                self.held_bytes = self.held_bytes.saturating_add(size);
                self.held.push((named, server));
            }
            ThreadState::Injecting { id, .. } if named.as_deref() == Some(id.as_str()) => update_server(&mut self.servers, server),
            ThreadState::Ready { id } if named.as_deref() == Some(id.as_str()) => {
                update_server(&mut self.servers, server);
                let model = self.thread_model.clone();
                self.events.push_back(SessionEvent::Started { session_id: id, model, tools: Vec::new(), servers: self.servers.clone() });
            }
            _ => log::debug!("a tool server state for another thread was skipped"),
        }
    }

    fn server_request(&mut self, id: &Value, method: &str) {
        let answered = match method {
            "item/commandExecution/requestApproval" | "item/fileChange/requestApproval" => self.conn.respond(id, json!({ "decision": "decline" })),
            "mcpServer/elicitation/request" => self.conn.respond(id, json!({ "action": "decline", "content": null, "_meta": null })),
            "item/permissions/requestApproval" => self.conn.respond(id, json!({ "permissions": {}, "scope": "turn" })),
            other => {
                log::warn!("codex asked {}, which Archforge does not handle; refused", rpc::kind_name(other));
                self.conn.respond_error(id, rpc::METHOD_NOT_FOUND, "Archforge does not handle this request")
            }
        };
        if let Err(e) = answered {
            log::warn!("codex's request could not be answered: {e}");
        }
    }
}

fn update_server(servers: &mut Vec<ToolServer>, server: ToolServer) {
    if let Some(known) = servers.iter_mut().find(|s| s.name == server.name) {
        known.status = server.status;
    } else if servers.len() < MAX_HELD_STATUSES {
        servers.push(server);
    } else {
        log::warn!("codex reports more tool servers than Archforge keeps; one was dropped");
    }
}

fn deadline_after(timeout: Duration) -> Instant {
    let now = Instant::now();
    now.checked_add(timeout).unwrap_or(now)
}

fn late_deadline(timeout: Duration) -> Instant {
    deadline_after(timeout.saturating_mul(LATE_FACTOR))
}

impl AgentSession for CodexSession {
    fn send(&mut self, text: &str) -> Result<(), AgentError> {
        if self.ended || !self.conn.is_open() {
            return Err(AgentError::InputClosed { runtime: RuntimeKind::Codex });
        }
        if self.turn.is_some() {
            return Err(AgentError::TurnRunning { runtime: RuntimeKind::Codex });
        }
        if text.is_empty() {
            return Err(AgentError::InvalidSetting { setting: "message", bytes: 0, reason: "a message is not empty".to_owned() });
        }
        self.history.begin_turn(text)?;
        self.turns = self.turns.saturating_add(1);
        self.turn = Some(Turn {
            number: self.turns,
            text: text.to_owned(),
            thread: None,
            sent: false,
            accepted: false,
            accepted_at: None,
            id: None,
            stop: Stop::None,
            last_error: None,
            retries: 0,
        });
        if let Err(e) = self.advance() {
            self.history.restore();
            self.turn = None;
            return Err(e);
        }
        Ok(())
    }

    fn stop(&mut self) -> Result<(), AgentError> {
        if self.ended {
            return Ok(());
        }
        let Some((stop, sent, named)) = self.turn.as_ref().map(|t| (t.stop, t.sent, t.id.is_some())) else { return Ok(()) };
        if stop != Stop::None {
            return Ok(());
        }
        if !sent {
            self.close_turn(TurnOutcome::Stopped);
        } else if named {
            self.send_interrupt();
        } else if let Some(turn) = self.turn.as_mut() {
            turn.stop = Stop::Wanted { at: Instant::now() };
        }
        Ok(())
    }

    fn next_event(&mut self, timeout: Duration) -> Option<SessionEvent> {
        let deadline = rpc::deadline_in(timeout);
        let mut budget = LINES_PER_CALL;
        loop {
            if let Some(event) = self.events.pop_front() {
                return Some(event);
            }
            if self.ended {
                self.conn.reap();
                return None;
            }
            let now = Instant::now();
            self.tick(now);
            if !self.events.is_empty() {
                continue;
            }
            let wake = self.next_timer().map_or(deadline, |t| t.max(now.checked_add(Duration::from_millis(1)).unwrap_or(now)).min(deadline));
            match self.conn.poll(wake, &mut budget) {
                Some(incoming) => self.take(incoming),
                None => {
                    if budget == 0 || Instant::now() >= deadline {
                        self.tick(Instant::now());
                        return self.events.pop_front();
                    }
                }
            }
        }
    }

    fn shutdown(&mut self, grace: Duration) -> Result<Exit, AgentError> {
        self.conn.shutdown(grace)
    }
}

impl Drop for CodexSession {
    fn drop(&mut self) {
        self.conn.reap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_line_carries_the_store_and_the_bridge() {
        let bridge = Bridge {
            cli: PathBuf::from("/opt/archforge/bin/archforge-cli"),
            port: 47000,
            origin: "Chat 1".to_owned(),
            allow_changes: false,
            token_file: PathBuf::from("/Users/person/Library/Application Support/Archforge/control-47000-0123456789abcdef.token"),
        };
        let args: Vec<String> = command_line(Auth::ChatGpt.store(), Some(&bridge)).unwrap().into_iter().map(|a| a.into_string().unwrap()).collect();
        assert_eq!(&args[..4], ["app-server", "--strict-config", "-c", "cli_auth_credentials_store=\"file\""]);
        for feature in DISABLED {
            assert!(args.windows(2).any(|w| w[0] == "--disable" && w[1] == feature), "{feature}");
        }
        assert!(args.contains(&"mcp_servers.archforge.command=\"/opt/archforge/bin/archforge-cli\"".to_owned()), "{args:?}");
        assert!(
            args.contains(
                &"mcp_servers.archforge.args=[\"mcp\",\"--bridge\",\"47000\",\"--token-file\",\"/Users/person/Library/Application Support/Archforge/control-47000-0123456789abcdef.token\",\"--read-only\",\"--origin\",\"Chat 1\"]"
                    .to_owned()
            ),
            "{args:?}"
        );
        assert!(!args.iter().any(|a| a.contains("mcp_servers.archforge.env")), "the bridge needs no home of its own: {args:?}");
        let allowed = Bridge { allow_changes: true, ..bridge.clone() };
        let args: Vec<String> =
            command_line(CredentialStore::Ephemeral, Some(&allowed)).unwrap().into_iter().map(|a| a.into_string().unwrap()).collect();
        assert!(!args.iter().any(|a| a.contains("--read-only")));
        assert!(args.contains(&"cli_auth_credentials_store=\"ephemeral\"".to_owned()));
        let account: Vec<String> = command_line(CredentialStore::File, None).unwrap().into_iter().map(|a| a.into_string().unwrap()).collect();
        assert!(!account.iter().any(|a| a.contains("mcp_servers")));
        for bad in [
            Bridge { cli: PathBuf::from("archforge-cli"), ..bridge.clone() },
            Bridge { port: 0, ..bridge.clone() },
            Bridge { origin: "-x".into(), ..bridge.clone() },
            Bridge { token_file: PathBuf::from("control.token"), ..bridge.clone() },
            Bridge { cli: PathBuf::from("/opt/a\u{7}b"), ..bridge.clone() },
        ] {
            assert!(matches!(command_line(CredentialStore::File, Some(&bad)), Err(AgentError::InvalidSetting { .. })), "{bad:?}");
        }
        assert_eq!(toml_string("x", "a\"b\\c").unwrap(), "\"a\\\"b\\\\c\"");
    }

    #[test]
    fn timeouts_and_keys_are_checked() {
        assert!(timeout_check(DEFAULT_REQUEST_TIMEOUT).is_ok());
        assert!(timeout_check(Duration::from_millis(1)).is_err());
        assert!(timeout_check(MAX_REQUEST_TIMEOUT + Duration::from_millis(1)).is_err());
        assert!(checked_api_key(&Secret::new("sk-proj-AbC_123-xyz".into()).unwrap()).is_ok());
        for bad in ["sk \"quoted\"", "sk\\x", "sk\nline", "sk é"] {
            let error = checked_api_key(&Secret::new(bad.into()).unwrap()).unwrap_err();
            assert!(!format!("{error:?}{error}").contains(bad), "{error:?}");
        }
    }

    #[test]
    fn the_handshake_version_is_checked() {
        let agent = |v: &str| json!({ "userAgent": format!("archforge/{v} (Mac OS 27.2.0; arm64) unknown (archforge; 0.13.0)") });
        assert!(initialize::check(&agent("0.166.0")).is_ok());
        assert!(initialize::check(&agent("0.170.2")).is_ok());
        assert_eq!(initialize::check(&agent("0.165.9")).unwrap_err().kind(), ErrorKind::MissingRuntime);
        assert_eq!(initialize::check(&agent("1.0.0")).unwrap_err().kind(), ErrorKind::MissingRuntime);
        assert!(initialize::check(&json!({ "userAgent": "something else" })).is_ok());
        assert!(matches!(initialize::check(&json!({})), Err(AgentError::Unreadable { .. })));
    }

    #[test]
    fn debug_never_shows_the_key() {
        let auth = Auth::ApiKey(Secret::new("sk-SECRET-KEY-123".into()).unwrap());
        for shown in [format!("{auth:?}"), format!("{auth:#?}")] {
            assert!(!shown.contains("sk-SECRET"), "{shown}");
        }
    }
}
