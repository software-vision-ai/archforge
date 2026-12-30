mod access;
mod accounts;
mod sessions;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, OnceLock};

use archforge_agents::{Discovery, HostEnv, RuntimeKind, Workspace};
use archforge_secrets::{KeyringStore, Secret, SecretError, SecretName, SecretStore};
use archforge_ui_egui::ai_agents::{
    AccountError, AgentHost, CodexAccount, CodexSignIn, Key, KeyText, Keys, LoginEvent, LoginWay, Look, Program, Provider, Store, System, last_four,
};
use archforge_ui_egui::chat::{ChatRefusal, ChatStart, EventSink};

pub use access::{Window, start_control};

const QUIT_BUDGET: std::time::Duration = std::time::Duration::from_secs(12);

type Opened = Result<Box<dyn SecretStore>, SecretError>;

type Opener = Arc<dyn Fn() -> Opened + Send + Sync>;

type CliPath = Arc<dyn Fn() -> Result<PathBuf, String> + Send + Sync>;

pub(crate) struct Inner {
    workspace: PathBuf,
    env: Option<HostEnv>,
    store: OnceLock<Opened>,
    opener: Opener,
    cli: CliPath,
    quitting: AtomicBool,
    threads: Mutex<Vec<std::thread::JoinHandle<()>>>,
    sink: Mutex<Option<EventSink>>,
    access: Mutex<access::Access>,
    sessions: Mutex<HashMap<String, sessions::Handle>>,
    forgetting: Mutex<HashMap<String, sessions::Removing>>,
    #[cfg(test)]
    as_folder_goes: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    login: Mutex<Option<Arc<AtomicBool>>>,
    sign_in_millis: AtomicU64,
}

fn locked<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Inner {
    fn spawn(self: &Arc<Self>, name: &str, work: impl FnOnce() + Send + 'static) -> bool {
        let mut threads = locked(&self.threads);
        if self.quitting.load(Ordering::SeqCst) {
            return false;
        }
        threads.retain(|t| !t.is_finished());
        match std::thread::Builder::new().name(name.into()).spawn(work) {
            Ok(t) => {
                threads.push(t);
                true
            }
            Err(e) => {
                log::warn!("the {name} thread could not start: {e}");
                false
            }
        }
    }

    fn answer<T: Send + 'static>(self: &Arc<Self>, name: &str, work: impl FnOnce(&Arc<Inner>) -> T + Send + 'static) -> Receiver<T> {
        let (tx, rx) = std::sync::mpsc::channel();
        let inner = self.clone();
        self.spawn(name, move || {
            let _ = tx.send(work(&inner));
        });
        rx
    }

    fn quitting(&self) -> bool {
        self.quitting.load(Ordering::SeqCst)
    }

    fn store(&self) -> &Opened {
        self.store.get_or_init(|| (self.opener)())
    }

    fn sink(&self) -> Option<EventSink> {
        locked(&self.sink).clone()
    }

    fn runtime(&self, kind: RuntimeKind) -> Result<archforge_agents::Runtime, archforge_agents::AgentError> {
        let env = self.env.clone().unwrap_or_else(HostEnv::from_process);
        let workspace = Workspace::open(&self.workspace)?;
        archforge_agents::find(kind, &env, &workspace)?.into_result()
    }

    fn key(&self, provider: Provider) -> Result<Secret, SecretError> {
        self.store().as_ref().map_err(Clone::clone)?.get(&secret_name(provider))
    }
}

pub struct Agents {
    inner: Arc<Inner>,
}

fn open_system_store() -> Opened {
    KeyringStore::open().map(|s| Box::new(s) as Box<dyn SecretStore>)
}

fn system_cli() -> Result<PathBuf, String> {
    archforge_control::cli_path().map_err(|e| e.to_string())
}

impl Agents {
    pub fn new(settings: &Path, window: Window) -> Agents {
        Agents::build(settings, Arc::new(open_system_store), None, Arc::new(system_cli), window)
    }

    #[cfg(test)]
    pub fn with(settings: &Path, store: Box<dyn SecretStore>, env: HostEnv) -> Agents {
        let (window, _) = Window::new();
        let agents = Agents::build(
            settings,
            Arc::new(|| Err(SecretError::NoSecureStore { reason: "not used".into() })),
            Some(env),
            Arc::new(|| Err("no tool here".into())),
            window,
        );
        let _ = agents.inner.store.set(Ok(store));
        agents
    }

    fn build(settings: &Path, opener: Opener, env: Option<HostEnv>, cli: CliPath, window: Window) -> Agents {
        Agents {
            inner: Arc::new(Inner {
                workspace: settings.join("agents"),
                env,
                store: OnceLock::new(),
                opener,
                cli,
                quitting: AtomicBool::new(false),
                threads: Mutex::new(Vec::new()),
                sink: Mutex::new(None),
                access: Mutex::new(access::Access::new(settings, window)),
                sessions: Mutex::new(HashMap::new()),
                forgetting: Mutex::new(HashMap::new()),
                #[cfg(test)]
                as_folder_goes: Mutex::new(None),
                login: Mutex::new(None),
                sign_in_millis: AtomicU64::new(u64::try_from(accounts::SIGN_IN_BUDGET.as_millis()).unwrap_or(u64::MAX)),
            }),
        }
    }

    pub fn shutdown(&self) {
        let inner = &self.inner;
        let threads = {
            let mut threads = locked(&inner.threads);
            inner.quitting.store(true, Ordering::SeqCst);
            std::mem::take(&mut *threads)
        };
        locked(&inner.access).quit(inner.sink().as_ref());
        if let Some(cancel) = locked(&inner.login).take() {
            cancel.store(true, Ordering::SeqCst);
        }
        for handle in locked(&inner.sessions).values() {
            handle.end();
        }
        let deadline = std::time::Instant::now() + QUIT_BUDGET;
        while threads.iter().any(|t| !t.is_finished()) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut left = Vec::new();
        for t in threads {
            if t.is_finished() {
                let _ = t.join();
            } else {
                left.push(t.thread().name().unwrap_or("agents").to_string());
            }
        }
        if left.is_empty() {
            log::info!("the agents host stopped: every program ended and every thread joined");
        } else {
            log::warn!(
                "the agents host stopped with {} thread(s) still waiting after {} s, left to end with Archforge: {left:?}",
                left.len(),
                QUIT_BUDGET.as_secs()
            );
        }
    }
}

fn store_kind(store: &Opened) -> Store {
    match store {
        Ok(_) if cfg!(target_os = "macos") => Store::MacKeychain,
        Ok(_) if cfg!(target_os = "linux") => Store::SecretService,
        Ok(_) => Store::Other,
        Err(e) => Store::Missing { why: e.to_string() },
    }
}

fn secret_name(p: Provider) -> SecretName {
    match p {
        Provider::Claude => SecretName::ANTHROPIC_API_KEY,
        Provider::Codex => SecretName::OPENAI_API_KEY,
    }
}

fn kind(p: Provider) -> RuntimeKind {
    match p {
        Provider::Claude => RuntimeKind::Claude,
        Provider::Codex => RuntimeKind::Codex,
    }
}

fn key_of(store: &Opened, p: Provider) -> (Key, Option<String>) {
    let Ok(store) = store else { return (Key::Absent, None) };
    match store.get(&secret_name(p)) {
        Ok(secret) => (Key::Saved { last4: last_four(secret.expose()) }, None),
        Err(SecretError::NotFound { .. }) => (Key::Absent, None),
        Err(e @ SecretError::NoSecureStore { .. }) => (Key::Absent, Some(e.to_string())),
        Err(e) => (Key::Unreadable { why: e.to_string() }, None),
    }
}

fn program_of(p: Provider, env: &HostEnv, workspace: &Result<Workspace, String>) -> Program {
    let workspace = match workspace {
        Ok(w) => w,
        Err(why) => return Program::Unusable { why: why.clone() },
    };
    match archforge_agents::find(kind(p), env, workspace) {
        Ok(Discovery::Found(runtime)) => Program::Found { version: runtime.version().to_string(), tested: runtime.tested() },
        Ok(Discovery::TooOld { version, floor, .. }) => Program::TooOld { version: version.to_string(), floor: floor.to_string() },
        Ok(Discovery::Unsupported { reason, .. }) => Program::Unusable { why: reason.to_string() },
        Ok(Discovery::Missing { .. }) => Program::Missing,
        Ok(Discovery::NotAvailable { .. }) => Program::Unusable { why: "agent programs are not available on this system yet".into() },
        Err(e) => Program::Unusable { why: e.to_string() },
    }
}

impl Agents {
    pub fn check_keys(&self, text: String) -> Receiver<Result<Option<Option<Provider>>, String>> {
        self.inner.answer("agents-check-keys", move |inner| match inner.store() {
            Err(SecretError::NoSecureStore { .. }) => Ok(None),
            Err(e) => Err(format!("the saved keys could not be read to check the question: {e}")),
            Ok(store) => match archforge_secrets::held_key_in(store.as_ref(), &text) {
                Ok(None) => Ok(None),
                Ok(Some(name)) if name == SecretName::OPENAI_API_KEY => Ok(Some(Some(Provider::Codex))),
                Ok(Some(name)) if name == SecretName::ANTHROPIC_API_KEY => Ok(Some(Some(Provider::Claude))),
                Ok(Some(_)) => Ok(Some(None)),
                Err(e) => Err(format!("the saved keys could not be read to check the question: {e}")),
            },
        })
    }
}

impl AgentHost for Agents {
    fn system(&self) -> System {
        if cfg!(any(target_os = "macos", target_os = "linux")) { System::Supported } else { System::NotYet }
    }

    fn look(&self) -> Receiver<Look> {
        self.inner.answer("agents-look", |inner| {
            let env = inner.env.clone().unwrap_or_else(HostEnv::from_process);
            let workspace = Workspace::open(&inner.workspace).map_err(|e| e.to_string());
            let look = Look {
                claude: program_of(Provider::Claude, &env, &workspace),
                codex: program_of(Provider::Codex, &env, &workspace),
                ..Look::default()
            };
            log::info!("agent programs: claude {:?}, codex {:?}", look.claude, look.codex);
            look
        })
    }

    fn read_keys(&self) -> Receiver<Keys> {
        self.inner.answer("agents-keys", |inner| {
            let store = inner.store();
            let (claude_key, gone) = key_of(store, Provider::Claude);
            let (codex_key, gone_too) = key_of(store, Provider::Codex);
            let keys = Keys {
                store: match gone.or(gone_too) {
                    Some(why) => Store::Missing { why },
                    None => store_kind(store),
                },
                claude_key,
                codex_key,
            };
            log::info!("secure store {:?}; keys saved: claude {}, codex {}", keys.store, keys.claude_key.saved(), keys.codex_key.saved());
            keys
        })
    }

    fn save_key(&self, provider: Provider, key: KeyText) -> Receiver<Result<Key, String>> {
        self.inner.answer("agents-key", move |inner| {
            let store = inner.store().as_ref().map_err(|e| e.to_string())?;
            let last4 = last_four(key.expose());
            let secret = Secret::new(key.take()).map_err(|e| e.to_string())?;
            store.set(&secret_name(provider), &secret).map_err(|e| e.to_string())?;
            log::info!("the {} API key was saved in the secure store", provider.name());
            Ok(Key::Saved { last4 })
        })
    }

    fn remove_key(&self, provider: Provider) -> Receiver<Result<Key, String>> {
        self.inner.answer("agents-key", move |inner| {
            let store = inner.store().as_ref().map_err(|e| e.to_string())?;
            store.delete(&secret_name(provider)).map_err(|e| e.to_string())?;
            log::info!("the {} API key was removed from the secure store", provider.name());
            Ok(Key::Absent)
        })
    }

    fn test_message(&self, provider: Provider, model: &str, sign_in: CodexSignIn) -> Receiver<Result<(), AccountError>> {
        let model = model.to_string();
        self.inner.answer("agents-test", move |inner| accounts::test_message(inner, provider, &model, sign_in))
    }

    fn codex_account_read(&self) -> Receiver<Result<CodexAccount, AccountError>> {
        self.inner.answer("agents-account", accounts::read)
    }

    fn codex_login_start(&self, way: LoginWay) -> Receiver<LoginEvent> {
        let cancel = Arc::new(AtomicBool::new(false));
        if let Some(before) = locked(&self.inner.login).replace(cancel.clone()) {
            before.store(true, Ordering::SeqCst);
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let inner = self.inner.clone();
        self.inner.spawn("agents-sign-in", move || accounts::sign_in(&inner, way, &cancel, &tx));
        rx
    }

    fn codex_login_cancel(&self) {
        if let Some(cancel) = locked(&self.inner.login).take() {
            cancel.store(true, Ordering::SeqCst);
        }
    }

    fn codex_logout(&self) -> Receiver<Result<(), AccountError>> {
        self.inner.answer("agents-sign-out", accounts::sign_out)
    }

    fn connect(&self, sink: EventSink) {
        *locked(&self.inner.sink) = Some(sink);
    }

    fn start(&self, request: ChatStart) -> Result<(), ChatRefusal> {
        sessions::start(&self.inner, request)
    }

    fn send(&self, chat: &str, text: String) -> Result<(), ChatRefusal> {
        sessions::command(&self.inner, chat, sessions::Command::Send(text))
    }

    fn stop(&self, chat: &str) -> Result<(), ChatRefusal> {
        sessions::command(&self.inner, chat, sessions::Command::Stop)
    }

    fn end(&self, chat: &str) -> Result<(), ChatRefusal> {
        sessions::command(&self.inner, chat, sessions::Command::End)
    }

    fn forget(&self, chat: &str) -> Receiver<Result<bool, String>> {
        sessions::forget(&self.inner, chat, Vec::new())
    }

    fn forget_after(&self, chat: &str, answers: archforge_ui_egui::ai_agents::Awaited) -> Receiver<Result<bool, String>> {
        sessions::forget(&self.inner, chat, answers)
    }
}
