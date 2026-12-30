use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use archforge_agents::claude::{ClaudeConfig, ClaudeSession, Model, SessionId, Start};
use archforge_agents::codex::{Auth, Bridge, CodexConfig, CodexHome, CodexSession};
use archforge_agents::{AgentError, AgentSession, ConversationId, ErrorKind, Limits, SessionEvent, TurnOutcome, Workspace};
use archforge_ui_egui::ai_agents::{Awaited, CodexSignIn, Provider};
use archforge_ui_egui::chat::{ChatEvent, ChatFailure, ChatRefusal, ChatStart, FailureKind, HostEvent, MAX_RUNNING, Ticket, TurnEnd, Waiting};

use super::{Inner, locked};

const TICK: Duration = Duration::from_millis(100);
const GRACE: Duration = Duration::from_secs(2);

pub enum Command {
    Send(String),
    Stop,
    End,
}

impl std::fmt::Debug for Command {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Command::Send(text) => f.debug_struct("Send").field("bytes", &text.len()).finish(),
            Command::Stop => f.write_str("Stop"),
            Command::End => f.write_str("End"),
        }
    }
}

pub struct Handle {
    commands: Sender<Command>,
    token: Token,
}

impl Handle {
    pub fn end(&self) {
        revoke_now(&self.token);
        let _ = self.commands.send(Command::End);
    }
}

type Token = Arc<Mutex<Held>>;

#[derive(Default)]
struct Held {
    grant: Option<archforge_control::Grant>,
    ended: bool,
    #[cfg(test)]
    pause: Option<(Sender<()>, Receiver<()>)>,
}

fn revoke_now(token: &Token) {
    let mut held = locked(token);
    held.ended = true;
    let grant = held.grant.take();
    #[cfg(test)]
    if let Some((took, go)) = held.pause.take() {
        let _ = took.send(());
        let _ = go.recv();
    }
    drop(grant);
}

pub fn start(inner: &Arc<Inner>, request: ChatStart) -> Result<(), ChatRefusal> {
    if inner.quitting() {
        return Err(ChatRefusal::Closing);
    }
    let bad = || ChatRefusal::BadId { bytes: request.chat.len() };
    let id = ConversationId::new(&request.chat).map_err(|_| bad())?;
    let session = SessionId::new(&request.chat).map_err(|_| bad())?;
    archforge_control::check_origin(&request.origin).map_err(|e| ChatRefusal::Refused { why: format!("the origin label: {e}") })?;
    let (commands, rx) = std::sync::mpsc::channel();
    let token = Token::default();
    {
        let mut forgetting = locked(&inner.forgetting);
        if let Some(removing) = forgetting.get_mut(&request.chat) {
            removing.wanted = true;
            return Err(ChatRefusal::Forgetting);
        }
        let mut running = locked(&inner.sessions);
        if running.contains_key(&request.chat) {
            return Err(ChatRefusal::AlreadyRunning);
        }
        if running.len() >= MAX_RUNNING {
            return Err(ChatRefusal::TooMany { most: MAX_RUNNING });
        }
        running.insert(request.chat.clone(), Handle { commands, token: token.clone() });
    }
    log::info!("the conversation {:?} starts with {}", request.chat, request.provider.name());
    let chat = request.chat.clone();
    let thread = inner.clone();
    if !inner.spawn("agents-chat", move || run(&thread, request, id, session, &rx, token)) {
        locked(&inner.sessions).remove(&chat);
        return Err(if inner.quitting() { ChatRefusal::Closing } else { ChatRefusal::Refused { why: "a thread could not start".into() } });
    }
    Ok(())
}

pub fn command(inner: &Inner, chat: &str, command: Command) -> Result<(), ChatRefusal> {
    if ConversationId::new(chat).is_err() || SessionId::new(chat).is_err() {
        return Err(ChatRefusal::BadId { bytes: chat.len() });
    }
    let running = locked(&inner.sessions);
    let handle = running.get(chat).ok_or(ChatRefusal::NotRunning)?;
    if matches!(command, Command::End) {
        revoke_now(&handle.token);
    }
    handle.commands.send(command).map_err(|_| ChatRefusal::NotRunning)
}

const FORGET_WAIT: Duration = Duration::from_secs(5);

#[derive(Debug, Default)]
pub struct Removing {
    under_way: usize,
    wanted: bool,
}

struct Forgetting {
    inner: Arc<Inner>,
    chat: String,
    done: bool,
}

impl Forgetting {
    fn new(inner: &Arc<Inner>, chat: &str) -> Forgetting {
        let mut forgetting = locked(&inner.forgetting);
        let removing = forgetting.entry(chat.to_string()).or_default();
        removing.under_way = removing.under_way.saturating_add(1);
        Forgetting { inner: inner.clone(), chat: chat.to_string(), done: false }
    }

    fn done(&mut self, forgetting: &mut HashMap<String, Removing>) {
        if std::mem::replace(&mut self.done, true) {
            return;
        }
        if let Some(removing) = forgetting.get_mut(&self.chat) {
            removing.under_way = removing.under_way.saturating_sub(1);
            if removing.under_way == 0 {
                forgetting.remove(&self.chat);
            }
        }
    }
}

impl Drop for Forgetting {
    fn drop(&mut self) {
        let inner = self.inner.clone();
        self.done(&mut locked(&inner.forgetting));
    }
}

static ASIDE: AtomicU64 = AtomicU64::new(0);

pub fn forget(inner: &Arc<Inner>, chat: &str, after: Awaited) -> Receiver<Result<bool, String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    let id = match (ConversationId::new(chat), SessionId::new(chat)) {
        (Ok(id), Ok(_)) => id,
        _ => {
            let _ = tx.send(Err(ChatRefusal::BadId { bytes: chat.len() }.to_string()));
            return rx;
        }
    };
    let registered = Forgetting::new(inner, chat);
    let thread = inner.clone();
    let chat = chat.to_string();
    let started = inner.spawn("agents-forget", move || {
        let mut registered = registered;
        let answer = remove(&thread, &chat, &id, after, &mut registered);
        drop(registered);
        let _ = tx.send(answer);
    });
    if !started {
        log::warn!("the private folder of a deleted conversation is kept: Archforge is closing or a thread could not start");
    }
    rx
}

fn remove(thread: &Arc<Inner>, chat: &str, id: &ConversationId, after: Awaited, registered: &mut Forgetting) -> Result<bool, String> {
    let deadline = std::time::Instant::now() + FORGET_WAIT;
    for (answer, goes) in after {
        match answer.recv_timeout(deadline.saturating_duration_since(std::time::Instant::now())) {
            Ok(a) if goes.decides(&a) => {}
            Ok(_) => {
                log::info!("the private folder of the conversation {chat:?} is kept: the project's answer keeps it");
                return Ok(false);
            }
            Err(_) => {
                log::warn!("the private folder of the conversation {chat:?} is kept: the project did not answer within {} s", FORGET_WAIT.as_secs());
                return Ok(false);
            }
        }
    }
    let running = || locked(&thread.sessions).contains_key(chat);
    if let Some(handle) = locked(&thread.sessions).get(chat) {
        handle.end();
    }
    let deadline = std::time::Instant::now() + FORGET_WAIT;
    while running() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(10));
    }
    let answer = if running() {
        Err(format!("its program did not end within {} s", FORGET_WAIT.as_secs()))
    } else {
        match Workspace::open(&thread.workspace) {
            Ok(workspace) => {
                let aside = ConversationId::new(&format!("{chat}-rm-{}-{}", std::process::id(), ASIDE.fetch_add(1, Ordering::Relaxed)))
                    .map_err(|e| e.to_string())?;
                {
                    let mut forgetting = locked(&thread.forgetting);
                    if forgetting.get(chat).is_some_and(|r| r.wanted) {
                        log::info!("the private folder of the deleted conversation {chat:?} is kept: a project asked to start it meanwhile");
                        return Ok(false);
                    }
                    let moved = workspace.move_conversation(id, &aside).map_err(|e| e.to_string())?;
                    registered.done(&mut forgetting);
                    if !moved {
                        return Ok(false);
                    }
                }
                #[cfg(test)]
                if let Some(then) = locked(&thread.as_folder_goes).take() {
                    then();
                }
                workspace.remove_conversation(&aside).map_err(|e| format!("{e} (moved aside as {aside})"))
            }
            Err(e) => Err(e.to_string()),
        }
    };
    match &answer {
        Ok(true) => log::info!("the private folder of the deleted conversation {chat:?} was removed"),
        Ok(false) => log::info!("the deleted conversation {chat:?} had no private folder"),
        Err(why) => log::warn!("the private folder of the deleted conversation {chat:?} is kept: {why}"),
    }
    answer
}

struct Guard {
    inner: Arc<Inner>,
    chat: String,
    token: Token,
    granted: bool,
    failure: Option<ChatFailure>,
    waiting: Arc<Waiting>,
    dropped: bool,
}

impl Guard {
    fn emit(&mut self, event: ChatEvent) {
        let Some(sink) = self.inner.sink() else { return };
        let Some(ticket) = Ticket::take(&self.waiting, event.bytes()) else {
            if !self.dropped {
                log::warn!("the conversation {:?} has too many events waiting in the window; later ones are dropped until they are taken", self.chat);
                self.dropped = true;
            }
            return;
        };
        sink.send(HostEvent::Chat { chat: self.chat.clone(), event, ticket });
    }

    fn revoke(&mut self) {
        revoke_now(&self.token);
        if !std::mem::take(&mut self.granted) {
            return;
        }
        let inner = self.inner.clone();
        let closed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let sink = inner.sink();
            locked(&inner.access).released(sink.as_ref());
        }));
        if closed.is_err() {
            log::error!("agent access could not be closed after the conversation {:?} gave its token back", self.chat);
        }
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        revoke_now(&self.token);
        locked(&self.inner.sessions).remove(&self.chat);
        let sink = self.inner.sink();
        let held = std::mem::take(&mut self.granted);
        let failure = self.failure.take();
        let chat = self.chat.clone();
        let inner = self.inner.clone();
        let told = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            if held {
                locked(&inner.access).released(sink.as_ref());
            }
            if let Some(sink) = sink {
                sink.send(HostEvent::Chat { chat, event: ChatEvent::Ended { failure }, ticket: Ticket::uncounted() });
            }
        }));
        if told.is_err() {
            log::error!("the end of the conversation {:?} could not be told to the window", self.chat);
        }
        if std::thread::panicking() {
            log::error!("the conversation {:?} stopped on a failure inside Archforge; its access was given back", self.chat);
        } else {
            log::info!("the conversation {:?} ended", self.chat);
        }
    }
}

pub(super) fn failure(e: &AgentError) -> ChatFailure {
    ChatFailure { kind: failure_kind(e.kind()), detail: e.to_string(), reset: None }
}

fn failure_kind(kind: ErrorKind) -> FailureKind {
    match kind {
        ErrorKind::MissingRuntime => FailureKind::MissingRuntime,
        ErrorKind::InvalidCredential => FailureKind::InvalidCredential,
        ErrorKind::SignInExpired => FailureKind::SignInExpired,
        ErrorKind::RateLimited => FailureKind::RateLimited,
        ErrorKind::Network => FailureKind::Network,
        ErrorKind::ModelUnavailable => FailureKind::ModelUnavailable,
        ErrorKind::Other => FailureKind::Other,
    }
}

fn other(detail: String) -> ChatFailure {
    ChatFailure { kind: FailureKind::Other, detail, reset: None }
}

fn model(name: &str) -> Result<Model, ChatFailure> {
    Model::new(name).map_err(|e| failure(&e))
}

fn run(inner: &Arc<Inner>, request: ChatStart, id: ConversationId, session: SessionId, commands: &Receiver<Command>, token: Token) {
    let mut guard = Guard {
        inner: inner.clone(),
        chat: request.chat.clone(),
        token,
        granted: false,
        failure: None,
        waiting: Arc::new(Waiting::default()),
        dropped: false,
    };
    let mut program = match begin(inner, &request, &id, session, &mut guard) {
        Ok(Some(p)) => p,
        Ok(None) => return,
        Err(f) => {
            log::warn!("the conversation {:?} could not start: {}", request.chat, f.detail);
            guard.failure = Some(f);
            return;
        }
    };
    loop {
        if inner.quitting() {
            break;
        }
        let mut end = false;
        loop {
            match commands.try_recv() {
                Ok(Command::Send(text)) => match program.send(&text) {
                    Ok(()) => {}
                    Err(e @ AgentError::TurnRunning { .. }) => log::warn!("the conversation {:?}: {e}", request.chat),
                    Err(e) => guard.emit(ChatEvent::TurnEnded(TurnEnd::Failed(failure(&e)))),
                },
                Ok(Command::Stop) => {
                    if let Err(e) = program.stop() {
                        log::warn!("the conversation {:?}'s turn could not be stopped: {e}", request.chat);
                    }
                }
                Ok(Command::End) | Err(TryRecvError::Disconnected) => {
                    end = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
            }
        }
        if end {
            break;
        }
        let Some(event) = program.next_event(TICK) else { continue };
        if let SessionEvent::Ended { error, .. } = &event {
            guard.failure = error.as_ref().map(failure);
            break;
        }
        let access = locked(&guard.token).grant.as_ref().is_some_and(archforge_control::Grant::live);
        if let Some(event) = chat_event(event, access) {
            guard.emit(event);
        }
    }
    guard.revoke();
    if let Err(e) = program.shutdown(GRACE) {
        log::warn!("the conversation {:?}'s program did not shut down cleanly: {e}", request.chat);
    }
}

fn begin(
    inner: &Arc<Inner>,
    request: &ChatStart,
    id: &ConversationId,
    session: SessionId,
    guard: &mut Guard,
) -> Result<Option<Box<dyn AgentSession + Send>>, ChatFailure> {
    if locked(&guard.token).ended {
        return Ok(None);
    }
    let runtime = inner.runtime(super::kind(request.provider)).map_err(|e| failure(&e))?;
    let workspace = Workspace::open(&inner.workspace).map_err(|e| failure(&e))?;
    let folder = workspace.conversation(id).map_err(|e| failure(&e))?;
    let auth = match (request.provider, request.codex_sign_in) {
        (Provider::Claude, _) | (Provider::Codex, CodexSignIn::ApiKey) => Some(key(inner, request.provider)?),
        (Provider::Codex, CodexSignIn::ChatGpt) => None,
    };
    let sink = inner.sink();
    let bound = archforge_control::Bound { key: request.chat.clone(), origin: request.origin.clone() };
    if locked(&guard.token).ended {
        return Ok(None);
    }
    let grant = locked(&inner.access).grant(request.allow_changes, bound, sink.as_ref()).map_err(other)?;
    guard.granted = true;
    let (port, token_file) = (grant.port(), grant.path().to_path_buf());
    let late = {
        let mut held = locked(&guard.token);
        if held.ended {
            Some(grant)
        } else {
            held.grant = Some(grant);
            None
        }
    };
    if late.is_some() {
        drop(late);
        return Ok(None);
    }
    let bridge =
        Some(Bridge { cli: (inner.cli)().map_err(other)?, port, token_file, origin: request.origin.clone(), allow_changes: request.allow_changes });
    if inner.quitting() {
        return Err(other("Archforge is closing".into()));
    }
    if locked(&guard.token).ended {
        return Ok(None);
    }
    let start = if request.resume { Start::Resume } else { Start::New };
    let program: Box<dyn AgentSession + Send> = match request.provider {
        Provider::Claude => {
            let key = auth.ok_or_else(|| other("no key".into()))?;
            let config = ClaudeConfig { session, start, model: model(&request.model)?, bridge, limits: Limits::default() };
            Box::new(ClaudeSession::start(&runtime, &folder, config, key).map_err(|e| failure(&e))?)
        }
        Provider::Codex => {
            let home = CodexHome::open(&workspace).map_err(|e| failure(&e))?;
            let config = CodexConfig {
                start,
                model: if request.model == "default" { None } else { Some(model(&request.model)?) },
                bridge,
                instructions: None,
                limits: Limits::default(),
                request_timeout: archforge_agents::codex::DEFAULT_REQUEST_TIMEOUT,
            };
            let auth = match auth {
                Some(key) => Auth::ApiKey(key),
                None => Auth::ChatGpt,
            };
            Box::new(CodexSession::start(&runtime, &folder, &home, config, auth).map_err(|e| failure(&e))?)
        }
    };
    Ok(Some(program))
}

fn key(inner: &Inner, provider: Provider) -> Result<archforge_secrets::Secret, ChatFailure> {
    inner.key(provider).map_err(|e| match e {
        archforge_secrets::SecretError::NotFound { .. } | archforge_secrets::SecretError::NoSecureStore { .. } => {
            ChatFailure { kind: FailureKind::NoCredential, detail: format!("no {} API key is saved: {e}", provider.name()), reset: None }
        }
        e => other(format!("the {} API key could not be read: {e}", provider.name())),
    })
}

fn chat_event(event: SessionEvent, access: bool) -> Option<ChatEvent> {
    Some(match event {
        SessionEvent::Started { model, .. } => ChatEvent::Started { model, access },
        SessionEvent::TextDelta { text } => ChatEvent::Text { delta: text },
        SessionEvent::MessageDone { text } => ChatEvent::Message { text },
        SessionEvent::ToolStarted { id, tool, input, .. } => ChatEvent::ToolStarted { id, tool, input },
        SessionEvent::ToolFinished { id, ok, summary, .. } => ChatEvent::ToolFinished { id, ok, summary },
        SessionEvent::Retrying { attempt, max_attempts, .. } => ChatEvent::Retrying { attempt, max: max_attempts },
        SessionEvent::TurnFinished { outcome, .. } => ChatEvent::TurnEnded(match outcome {
            TurnOutcome::Completed => TurnEnd::Completed,
            TurnOutcome::Stopped => TurnEnd::Stopped,
            TurnOutcome::Failed(e) => TurnEnd::Failed(failure(&e)),
        }),
        SessionEvent::Ignored(_) | SessionEvent::Ended { .. } => return None,
    })
}

#[cfg(all(test, unix))]
mod revoke_tests {
    use super::*;

    struct OwnFolder(std::path::PathBuf);

    impl OwnFolder {
        fn new(name: &str) -> std::io::Result<OwnFolder> {
            let path = |n: u32| std::env::temp_dir().join(format!("archforge-{name}-{}-{n}", std::process::id()));
            let n = (0u32..1000)
                .find(|n| std::fs::create_dir(path(*n)).is_ok())
                .ok_or_else(|| std::io::Error::other(format!("no free folder name for {name}")))?;
            let folder = OwnFolder(path(n));
            std::fs::set_permissions(&folder.0, std::os::unix::fs::PermissionsExt::from_mode(0o700))?;
            Ok(folder)
        }
    }

    impl Drop for OwnFolder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_revoke_never_returns_while_another_still_holds_the_grant_live() {
        let folder = OwnFolder::new("revoke-race").unwrap();
        let settings = folder.0.clone();
        let handler: archforge_control::Handler = Arc::new(|_| Ok(serde_json::Value::Null));
        let server = archforge_control::Server::open(&settings, handler).unwrap();
        let bound = archforge_control::Bound { key: "7f3c2a10-0000-4000-8000-0000000000d1".into(), origin: "Chat 1".into() };
        let grant = server.grant(archforge_control::Role::Full, Some(bound)).unwrap();
        let file = grant.path().to_path_buf();
        let token = Token::default();
        let (took_tx, took) = std::sync::mpsc::channel();
        let (go, go_rx) = std::sync::mpsc::channel();
        {
            let mut held = locked(&token);
            held.grant = Some(grant);
            held.pause = Some((took_tx, go_rx));
        }
        let first = {
            let token = token.clone();
            std::thread::spawn(move || revoke_now(&token))
        };
        took.recv().unwrap();
        assert!(file.exists(), "the grant is taken and not yet revoked");
        assert!(token.try_lock().is_err(), "the taken grant is held under the token's lock");
        let (done_tx, done) = std::sync::mpsc::channel();
        let second = {
            let token = token.clone();
            let file = file.clone();
            std::thread::spawn(move || {
                revoke_now(&token);
                let _ = done_tx.send(file.exists());
            })
        };
        assert!(done.recv_timeout(Duration::from_millis(500)).is_err(), "the second revoke may not return while the token is live");
        go.send(()).unwrap();
        assert!(!done.recv().unwrap(), "it returns once the token is revoked");
        first.join().unwrap();
        second.join().unwrap();
        assert!(!file.exists());
        drop(server);
    }
}
