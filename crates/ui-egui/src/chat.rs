use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};

use crate::ai_agents::Provider;

pub const MAX_SESSIONS: usize = 64;
pub const MAX_WAITING: usize = 4096;
pub const MAX_WAITING_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_RUNNING: usize = 8;
const PER_FRAME: usize = 8192;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatStart {
    pub chat: String,
    pub provider: Provider,
    pub model: String,
    pub origin: String,
    pub allow_changes: bool,
    pub resume: bool,
    pub codex_sign_in: crate::ai_agents::CodexSignIn,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatRefusal {
    BadId { bytes: usize },
    AlreadyRunning,
    NotRunning,
    TooMany { most: usize },
    NotAvailable,
    Closing,
    Forgetting,
    Refused { why: String },
}

impl std::fmt::Display for ChatRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ChatRefusal::BadId { bytes } => write!(f, "the conversation id ({bytes} bytes) is not a lowercase UUID"),
            ChatRefusal::AlreadyRunning => f.write_str("the conversation is running already"),
            ChatRefusal::NotRunning => f.write_str("the conversation is not running"),
            ChatRefusal::TooMany { most } => write!(f, "at most {most} conversations run at once"),
            ChatRefusal::NotAvailable => f.write_str("conversations are not available here"),
            ChatRefusal::Closing => f.write_str("Archforge is closing"),
            ChatRefusal::Forgetting => f.write_str("the conversation's private folder is being removed; it starts once that is done"),
            ChatRefusal::Refused { why } => f.write_str(why),
        }
    }
}

pub fn valid_id(id: &str) -> bool {
    let groups: Vec<&str> = id.split('-').collect();
    id.len() == 36
        && groups.len() == 5
        && groups.iter().zip([8, 4, 4, 4, 12]).all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

pub fn check_id(id: &str) -> Result<(), ChatRefusal> {
    if valid_id(id) { Ok(()) } else { Err(ChatRefusal::BadId { bytes: id.len() }) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    MissingRuntime,
    NoCredential,
    InvalidCredential,
    SignInExpired,
    RateLimited,
    Network,
    ModelUnavailable,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatFailure {
    pub kind: FailureKind,
    pub detail: String,
    pub reset: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnEnd {
    Completed,
    Stopped,
    Failed(ChatFailure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChatEvent {
    Started { model: String, access: bool },
    Text { delta: String },
    Message { text: String },
    ToolStarted { id: String, tool: String, input: String },
    ToolFinished { id: String, ok: bool, summary: String },
    Retrying { attempt: u32, max: Option<u32> },
    TurnEnded(TurnEnd),
    Ended { failure: Option<ChatFailure> },
}

impl ChatEvent {
    pub fn bytes(&self) -> usize {
        let failure = |f: &ChatFailure| f.detail.len();
        match self {
            ChatEvent::Started { model, .. } => model.len(),
            ChatEvent::Text { delta } => delta.len(),
            ChatEvent::Message { text } => text.len(),
            ChatEvent::ToolStarted { id, tool, input } => id.len().saturating_add(tool.len()).saturating_add(input.len()),
            ChatEvent::ToolFinished { id, summary, .. } => id.len().saturating_add(summary.len()),
            ChatEvent::Retrying { .. } | ChatEvent::TurnEnded(TurnEnd::Completed | TurnEnd::Stopped) => 0,
            ChatEvent::TurnEnded(TurnEnd::Failed(f)) => failure(f),
            ChatEvent::Ended { failure: f } => f.as_ref().map_or(0, failure),
        }
    }
}

#[derive(Debug, Default)]
pub struct Waiting {
    events: AtomicUsize,
    bytes: AtomicUsize,
}

pub struct Ticket(Option<(Arc<Waiting>, usize)>);

impl Ticket {
    pub fn take(waiting: &Arc<Waiting>, bytes: usize) -> Option<Ticket> {
        let counted = waiting.events.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| (n < MAX_WAITING).then(|| n.saturating_add(1)));
        counted.ok()?;
        let room =
            waiting.bytes.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_add(bytes).filter(|total| *total <= MAX_WAITING_BYTES));
        if room.is_err() {
            let _ = waiting.events.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| Some(n.saturating_sub(1)));
            return None;
        }
        Some(Ticket(Some((waiting.clone(), bytes))))
    }

    pub fn uncounted() -> Ticket {
        Ticket(None)
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        if let Some((w, bytes)) = &self.0 {
            let _ = w.events.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| Some(n.saturating_sub(1)));
            let _ = w.bytes.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| Some(n.saturating_sub(*bytes)));
        }
    }
}

impl std::fmt::Debug for Ticket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() { "Ticket(counted)" } else { "Ticket(uncounted)" })
    }
}

#[derive(Debug)]
pub enum HostEvent {
    Chat { chat: String, event: ChatEvent, ticket: Ticket },
    Access { held: bool },
}

#[derive(Clone)]
pub struct EventSink {
    tx: Sender<HostEvent>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl EventSink {
    pub fn new(tx: Sender<HostEvent>, wake: Arc<dyn Fn() + Send + Sync>) -> EventSink {
        EventSink { tx, wake }
    }

    pub fn send(&self, event: HostEvent) -> bool {
        let sent = self.tx.send(event).is_ok();
        (self.wake)();
        sent
    }
}

impl std::fmt::Debug for EventSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EventSink")
    }
}

struct Kept {
    chat: String,
    events: VecDeque<(ChatEvent, Ticket)>,
    bytes: usize,
    running: bool,
    dropped: u64,
}

#[derive(Default)]
pub struct State {
    rx: Option<Receiver<HostEvent>>,
    kept: Vec<Kept>,
    access: bool,
    pub(crate) letting_go: Vec<(String, Option<String>)>,
    pub(crate) deletions: Vec<crate::chat_delete::Deletion>,
    pub(crate) forgetting: Vec<(String, Receiver<Result<bool, String>>)>,
    pub(crate) branch_deletes: Vec<(Receiver<Result<Vec<archforge_mof::Uuid>, crate::BranchNotDeleted>>, Sender<Result<(), crate::BranchRefused>>)>,
}

impl State {
    pub fn holds_access(&self) -> bool {
        self.access
    }

    pub fn running(&self, chat: &str) -> bool {
        self.kept.iter().any(|k| k.chat == chat && k.running)
    }

    pub fn kept(&self) -> usize {
        self.kept.len()
    }

    pub fn dropped(&self, chat: &str) -> u64 {
        self.kept.iter().find(|k| k.chat == chat).map_or(0, |k| k.dropped)
    }
}

fn host(shell: &crate::Shell) -> Option<Arc<dyn crate::ai_agents::AgentHost>> {
    shell.services.agents.clone().filter(|h| h.system() == crate::ai_agents::System::Supported)
}

pub(crate) fn frame(shell: &mut crate::Shell, ctx: &egui::Context) {
    let Some(host) = host(shell) else { return };
    if shell.chats.rx.is_none() {
        let (tx, rx) = std::sync::mpsc::channel();
        let window = ctx.clone();
        host.connect(EventSink::new(tx, Arc::new(move || window.request_repaint())));
        shell.chats.rx = Some(rx);
    }
    poll(shell);
}

fn poll(shell: &mut crate::Shell) {
    for _ in 0..PER_FRAME {
        let Some(rx) = &shell.chats.rx else { return };
        let event = match rx.try_recv() {
            Ok(e) => e,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                shell.chats.rx = None;
                shell.chats.access = false;
                return;
            }
        };
        match event {
            HostEvent::Access { held } => shell.chats.access = held,
            HostEvent::Chat { chat, event, ticket } => keep(&mut shell.chats, chat, event, ticket),
        }
    }
}

fn keep(state: &mut State, chat: String, event: ChatEvent, ticket: Ticket) {
    let Some(kept) = state.kept.iter_mut().find(|k| k.chat == chat) else {
        log::warn!("an event came for the conversation {chat:?}, which this window does not know; it is dropped");
        return;
    };
    let ended = matches!(event, ChatEvent::Ended { .. });
    let size = event.bytes().min(MAX_WAITING_BYTES);
    let full = |k: &Kept| k.events.len() >= MAX_WAITING || k.bytes.saturating_add(size) > MAX_WAITING_BYTES;
    if full(kept) && !ended {
        drop_one(kept);
        return;
    }
    while full(kept) {
        let Some((oldest, _)) = kept.events.pop_front() else { break };
        kept.bytes = kept.bytes.saturating_sub(oldest.bytes().min(MAX_WAITING_BYTES));
        drop_one(kept);
    }
    if ended {
        kept.running = false;
    }
    kept.bytes = kept.bytes.saturating_add(size);
    kept.events.push_back((event, ticket));
}

fn drop_one(kept: &mut Kept) {
    if kept.dropped == 0 {
        log::warn!("the conversation {:?} has {MAX_WAITING} events waiting; later ones are dropped until they are taken", kept.chat);
    }
    kept.dropped = kept.dropped.saturating_add(1);
}

pub fn start(shell: &mut crate::Shell, request: ChatStart) -> Result<(), ChatRefusal> {
    check_id(&request.chat)?;
    let host = host(shell).ok_or(ChatRefusal::NotAvailable)?;
    if shell.chats.running(&request.chat) {
        return Err(ChatRefusal::AlreadyRunning);
    }
    shell.chats.kept.retain(|k| k.running || !k.events.is_empty() || k.chat == request.chat);
    let known = shell.chats.kept.iter().any(|k| k.chat == request.chat);
    if !known && shell.chats.kept.len() >= MAX_SESSIONS {
        return Err(ChatRefusal::TooMany { most: MAX_SESSIONS });
    }
    let (chat, provider) = (request.chat.clone(), request.provider);
    host.start(request)?;
    match shell.chats.kept.iter_mut().find(|k| k.chat == chat) {
        Some(k) => k.running = true,
        None => shell.chats.kept.push(Kept { chat, events: VecDeque::new(), bytes: 0, running: true, dropped: 0 }),
    }
    if provider == Provider::Codex {
        crate::ai_agents::need_account(shell);
    }
    Ok(())
}

pub fn send(shell: &crate::Shell, chat: &str, text: String) -> Result<(), ChatRefusal> {
    check_id(chat)?;
    host(shell).ok_or(ChatRefusal::NotAvailable)?.send(chat, text)
}

pub fn stop(shell: &crate::Shell, chat: &str) -> Result<(), ChatRefusal> {
    check_id(chat)?;
    host(shell).ok_or(ChatRefusal::NotAvailable)?.stop(chat)
}

pub fn end(shell: &crate::Shell, chat: &str) -> Result<(), ChatRefusal> {
    check_id(chat)?;
    host(shell).ok_or(ChatRefusal::NotAvailable)?.end(chat)
}

pub fn take_events(shell: &mut crate::Shell, chat: &str) -> Vec<ChatEvent> {
    let Some(kept) = shell.chats.kept.iter_mut().find(|k| k.chat == chat) else { return Vec::new() };
    let events = kept.events.drain(..).map(|(e, _)| e).collect();
    kept.bytes = 0;
    shell.chats.kept.retain(|k| k.running || !k.events.is_empty());
    events
}
