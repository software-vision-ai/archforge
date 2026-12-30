use std::sync::mpsc::{Receiver, TryRecvError};

use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

use crate::i18n::tr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default)]
pub enum Provider {
    #[default]
    Claude,
    Codex,
}

impl Provider {
    pub const ALL: [Provider; 2] = [Provider::Claude, Provider::Codex];

    pub fn name(self) -> &'static str {
        match self {
            Provider::Claude => "Claude",
            Provider::Codex => "Codex",
        }
    }

    pub fn program(self) -> &'static str {
        match self {
            Provider::Claude => "claude",
            Provider::Codex => "codex",
        }
    }

    pub fn key(self) -> &'static str {
        self.program()
    }

    fn index(self) -> usize {
        match self {
            Provider::Claude => 0,
            Provider::Codex => 1,
        }
    }

    pub fn install_command(self) -> &'static str {
        match self {
            Provider::Claude => "npm install -g @anthropic-ai/claude-code",
            Provider::Codex => "npm install -g @openai/codex",
        }
    }

    pub fn install_guide(self) -> &'static str {
        match self {
            Provider::Claude => "https://code.claude.com/docs/en/setup",
            Provider::Codex => "https://github.com/openai/codex#readme",
        }
    }

    pub fn models(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Provider::Claude => &[("default", "The program's default"), ("sonnet", "Sonnet"), ("opus", "Opus"), ("haiku", "Haiku")],
            Provider::Codex => &[("default", "The program's default")],
        }
    }
}

pub fn model_name(id: &str, provider: Provider) -> String {
    match provider.models().iter().find(|(m, _)| *m == id).map(|(_, n)| *n) {
        Some("The program's default") => tr("The program's default"),
        Some(name) => name.to_string(),
        None => id.to_string(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum System {
    #[default]
    Supported,
    NotYet,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Program {
    #[default]
    NotLooked,
    Found {
        version: String,
        tested: bool,
    },
    TooOld {
        version: String,
        floor: String,
    },
    Unusable {
        why: String,
    },
    Missing,
}

impl Program {
    pub fn found(&self) -> bool {
        matches!(self, Program::Found { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Key {
    #[default]
    NotRead,
    Absent,
    Saved {
        last4: String,
    },
    Unreadable {
        why: String,
    },
}

impl Key {
    pub fn saved(&self) -> bool {
        matches!(self, Key::Saved { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Store {
    #[default]
    NotLooked,
    MacKeychain,
    SecretService,
    Other,
    Missing {
        why: String,
    },
}

impl Store {
    pub fn missing(&self) -> bool {
        matches!(self, Store::Missing { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Look {
    pub store: Store,
    pub claude: Program,
    pub codex: Program,
    pub claude_key: Key,
    pub codex_key: Key,
}

impl Look {
    pub fn program(&self, p: Provider) -> &Program {
        match p {
            Provider::Claude => &self.claude,
            Provider::Codex => &self.codex,
        }
    }

    pub fn key(&self, p: Provider) -> &Key {
        match p {
            Provider::Claude => &self.claude_key,
            Provider::Codex => &self.codex_key,
        }
    }

    fn key_mut(&mut self, p: Provider) -> &mut Key {
        match p {
            Provider::Claude => &mut self.claude_key,
            Provider::Codex => &mut self.codex_key,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Keys {
    pub store: Store,
    pub claude_key: Key,
    pub codex_key: Key,
}

pub const MAX_KEY_BYTES: usize = 1024;

#[derive(Default)]
pub struct KeyText(String);

impl KeyText {
    pub fn new(mut typed: String) -> Result<KeyText, KeyRefusal> {
        let trimmed = typed.trim();
        let verdict = if trimmed.is_empty() {
            Err(KeyRefusal::Empty)
        } else if trimmed.len() > MAX_KEY_BYTES {
            Err(KeyRefusal::TooLong)
        } else if trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
            Err(KeyRefusal::NotOneWord)
        } else {
            Ok(KeyText(trimmed.to_string()))
        };
        typed.zeroize();
        verdict
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn take(mut self) -> String {
        std::mem::take(&mut self.0)
    }
}

impl Drop for KeyText {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for KeyText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeyText(<redacted>)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRefusal {
    Empty,
    NotOneWord,
    TooLong,
}

pub fn last_four(key: &str) -> String {
    let n = key.chars().count();
    if n < 12 { String::new() } else { key.chars().skip(n - 4).collect() }
}

#[derive(Clone, PartialEq, Eq)]
pub enum CodexAccount {
    NotSignedIn,
    SignedIn { email: String, plan: Option<String> },
    Expired { email: String },
}

impl std::fmt::Debug for CodexAccount {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CodexAccount::NotSignedIn => f.write_str("NotSignedIn"),
            CodexAccount::SignedIn { email, plan } => f.debug_struct("SignedIn").field("email_bytes", &email.len()).field("plan", plan).finish(),
            CodexAccount::Expired { email } => f.debug_struct("Expired").field("email_bytes", &email.len()).finish(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountError {
    NotAvailableYet,
    KeyRefused { detail: String },
    NoCredential,
    SignInTimedOut,
    SignInCancelled,
    Failed { detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoginWay {
    Browser,
    DeviceCode,
}

#[derive(Clone, PartialEq, Eq)]
pub enum LoginEvent {
    OpenBrowser { url: String },
    DeviceCode { code: String, url: String, minutes: u32 },
    Done(CodexAccount),
    Failed(AccountError),
}

impl std::fmt::Debug for LoginEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoginEvent::OpenBrowser { url } => f.debug_struct("OpenBrowser").field("url_bytes", &url.len()).finish(),
            LoginEvent::DeviceCode { code, url, minutes } => {
                f.debug_struct("DeviceCode").field("code_bytes", &code.len()).field("url_bytes", &url.len()).field("minutes", minutes).finish()
            }
            LoginEvent::Done(account) => f.debug_tuple("Done").field(account).finish(),
            LoginEvent::Failed(e) => f.debug_tuple("Failed").field(e).finish(),
        }
    }
}

pub trait AgentHost: Send + Sync {
    fn system(&self) -> System {
        System::Supported
    }
    fn look(&self) -> Receiver<Look>;
    fn read_keys(&self) -> Receiver<Keys>;
    fn save_key(&self, provider: Provider, key: KeyText) -> Receiver<Result<Key, String>>;
    fn remove_key(&self, provider: Provider) -> Receiver<Result<Key, String>>;
    fn test_message(&self, provider: Provider, model: &str, sign_in: CodexSignIn) -> Receiver<Result<(), AccountError>>;
    fn codex_account_read(&self) -> Receiver<Result<CodexAccount, AccountError>>;
    fn codex_login_start(&self, way: LoginWay) -> Receiver<LoginEvent>;
    fn codex_login_cancel(&self);
    fn codex_logout(&self) -> Receiver<Result<(), AccountError>>;
    fn connect(&self, sink: crate::chat::EventSink);
    fn start(&self, request: crate::chat::ChatStart) -> Result<(), crate::chat::ChatRefusal>;
    fn send(&self, chat: &str, text: String) -> Result<(), crate::chat::ChatRefusal>;
    fn stop(&self, chat: &str) -> Result<(), crate::chat::ChatRefusal>;
    fn end(&self, chat: &str) -> Result<(), crate::chat::ChatRefusal>;
    fn forget(&self, chat: &str) -> Receiver<Result<bool, String>>;
    fn forget_after(&self, chat: &str, answers: Awaited) -> Receiver<Result<bool, String>>;
}

pub type Awaited = Vec<(Receiver<Result<crate::chat_store::Answer, crate::chat_store::Refusal>>, FolderGoes)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderGoes {
    IfDeleted,
    IfNotRestored,
}

impl FolderGoes {
    pub fn decides(self, answer: &Result<crate::chat_store::Answer, crate::chat_store::Refusal>) -> bool {
        use crate::chat_store::{Answer, Refusal};
        match self {
            FolderGoes::IfDeleted => matches!(answer, Ok(Answer::Deleted { .. })),
            FolderGoes::IfNotRestored => matches!(answer, Err(Refusal::Failed(_) | Refusal::HeldKey { .. })),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CodexSignIn {
    #[default]
    ChatGpt,
    ApiKey,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentPrefs {
    pub default_agent: Provider,
    pub claude_model: String,
    pub codex_model: String,
    pub codex_sign_in: CodexSignIn,
}

impl Default for AgentPrefs {
    fn default() -> Self {
        Self { default_agent: Provider::Claude, claude_model: "default".into(), codex_model: "default".into(), codex_sign_in: CodexSignIn::ChatGpt }
    }
}

impl AgentPrefs {
    pub fn model(&self, p: Provider) -> &str {
        match p {
            Provider::Claude => &self.claude_model,
            Provider::Codex => &self.codex_model,
        }
    }

    pub fn set_model(&mut self, p: Provider, id: &str) {
        match p {
            Provider::Claude => self.claude_model = id.to_string(),
            Provider::Codex => self.codex_model = id.to_string(),
        }
    }

    pub fn sanitize(&mut self) {
        for p in Provider::ALL {
            if !p.models().iter().any(|(m, _)| *m == self.model(p)) {
                log::warn!("the stored {} model {:?} is not one Archforge offers; the program's default is used", p.name(), self.model(p));
                self.set_model(p, "default");
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    Ready,
    NotFound,
    NoKey,
    KeyRefused,
    NotSignedIn,
    SignInExpired,
    SignInNotAvailable,
    NotLooked,
    TooOld,
    Unusable,
    SignInUnreadable,
}

impl Readiness {
    pub fn tone(self) -> u8 {
        match self {
            Readiness::Ready => 0,
            Readiness::KeyRefused | Readiness::SignInExpired => 2,
            _ => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Checked { at: u64, agents: Vec<(Provider, Readiness)> },
    TestAnswered { at: u64, provider: Provider },
    TestFailed { at: u64, provider: Provider, error: AccountError },
}

pub struct Login {
    pub way: LoginWay,
    rx: Receiver<LoginEvent>,
    pub code: Option<(String, String, u32)>,
}

#[derive(Default)]
pub struct State {
    pub look: Look,
    looking: Option<Receiver<Look>>,
    asked: bool,
    keys_reading: Option<Receiver<Keys>>,
    keys_known: bool,
    changed_while_reading: [bool; 2],
    pub codex: Option<Result<CodexAccount, AccountError>>,
    reading: Option<Receiver<Result<CodexAccount, AccountError>>>,
    account_wanted: bool,
    account_stale: bool,
    known_email: String,
    expired_seen: bool,
    checking: bool,
    pub outcome: Option<Outcome>,
    saving: [Option<Receiver<Result<Key, String>>>; 2],
    pub key_error: [Option<String>; 2],
    pub refused: [Option<String>; 2],
    testing: Option<(Provider, Receiver<Result<(), AccountError>>)>,
    pub login: Option<Login>,
    logout: Option<Receiver<Result<(), AccountError>>>,
    pub login_error: Option<AccountError>,
}

impl State {
    pub fn busy(&self) -> bool {
        self.looking.is_some()
            || self.keys_reading.is_some()
            || self.reading.is_some()
            || self.saving.iter().any(Option::is_some)
            || self.testing.is_some()
            || self.login.is_some()
            || self.logout.is_some()
    }

    pub fn looking(&self) -> bool {
        self.looking.is_some() || self.keys_reading.is_some()
    }

    pub fn reading_account(&self) -> bool {
        self.reading.is_some() || (self.account_wanted && (self.codex.is_none() || self.account_stale) && self.looking.is_some())
    }

    pub fn keys_known(&self) -> bool {
        self.keys_known
    }

    pub fn checking(&self) -> bool {
        self.checking
    }

    pub fn saving(&self, p: Provider) -> bool {
        self.saving[p.index()].is_some()
    }

    pub fn testing(&self) -> bool {
        self.testing.is_some()
    }

    pub fn signing_out(&self) -> bool {
        self.logout.is_some()
    }

    pub fn set_look(&mut self, look: Look) {
        self.keys_known = look.claude_key != Key::NotRead || look.codex_key != Key::NotRead;
        self.look = look;
        self.asked = true;
    }
}

pub(crate) fn start(shell: &mut crate::Shell) {
    if shell.agents.asked {
        return;
    }
    shell.agents.asked = true;
    look_programs(shell);
}

fn host(shell: &crate::Shell) -> Option<std::sync::Arc<dyn AgentHost>> {
    shell.services.agents.clone().filter(|h| h.system() == System::Supported)
}

fn look_programs(shell: &mut crate::Shell) {
    let Some(host) = host(shell) else { return };
    if shell.agents.looking.is_none() {
        shell.agents.looking = Some(host.look());
    }
}

fn read_keys(shell: &mut crate::Shell) {
    let Some(host) = host(shell) else { return };
    if shell.agents.keys_reading.is_none() {
        shell.agents.changed_while_reading = [false; 2];
        shell.agents.keys_reading = Some(host.read_keys());
    }
}

pub fn need_keys(shell: &mut crate::Shell) {
    if !shell.agents.keys_known {
        read_keys(shell);
    }
}

pub fn look(shell: &mut crate::Shell) {
    look_programs(shell);
    read_keys(shell);
}

pub fn check_connection(shell: &mut crate::Shell) {
    look(shell);
    reread_account(shell);
    shell.agents.checking = shell.agents.looking.is_some() || shell.agents.keys_reading.is_some();
    if !shell.agents.checking {
        finish_check(shell);
    }
}

pub fn save_key(shell: &mut crate::Shell, provider: Provider, key: KeyText) {
    let Some(host) = shell.services.agents.clone() else { return };
    let i = provider.index();
    if shell.agents.saving[i].is_some() {
        return;
    }
    shell.agents.key_error[i] = None;
    shell.agents.saving[i] = Some(host.save_key(provider, key));
}

pub fn remove_key(shell: &mut crate::Shell, provider: Provider) {
    let Some(host) = shell.services.agents.clone() else { return };
    let i = provider.index();
    if shell.agents.saving[i].is_some() {
        return;
    }
    shell.agents.key_error[i] = None;
    shell.agents.saving[i] = Some(host.remove_key(provider));
}

pub fn need_account(shell: &mut crate::Shell) {
    if shell.agents.account_wanted {
        return;
    }
    shell.agents.account_wanted = true;
    read_account(shell);
}

pub fn reread_account(shell: &mut crate::Shell) {
    shell.agents.account_wanted = true;
    shell.agents.account_stale = true;
    read_when_idle(shell);
}

pub fn sign_in_expired(shell: &mut crate::Shell) {
    shell.agents.expired_seen = true;
    if let Some(Ok(CodexAccount::SignedIn { email, .. })) = &shell.agents.codex {
        shell.agents.codex = Some(Ok(CodexAccount::Expired { email: email.clone() }));
    }
    reread_account(shell);
}

fn read_when_idle(shell: &mut crate::Shell) {
    if !shell.agents.account_stale || shell.agents.looking.is_some() || shell.agents.reading.is_some() {
        return;
    }
    shell.agents.account_stale = false;
    read_account(shell);
}

fn take_account(shell: &mut crate::Shell, account: Result<CodexAccount, AccountError>) {
    let a = &mut shell.agents;
    let account = match account {
        Ok(CodexAccount::Expired { email }) if email.is_empty() && !a.known_email.is_empty() => {
            Ok(CodexAccount::Expired { email: a.known_email.clone() })
        }
        Ok(CodexAccount::SignedIn { email, .. }) if a.expired_seen && !email.is_empty() && (a.known_email.is_empty() || email == a.known_email) => {
            Ok(CodexAccount::Expired { email })
        }
        other => other,
    };
    match &account {
        Ok(CodexAccount::SignedIn { email, .. } | CodexAccount::Expired { email }) if !email.is_empty() => {
            if matches!(&account, Ok(CodexAccount::SignedIn { .. })) && !a.known_email.is_empty() && *email != a.known_email {
                a.expired_seen = false;
            }
            a.known_email = email.clone();
        }
        Ok(CodexAccount::NotSignedIn) => {
            a.known_email.clear();
            a.expired_seen = false;
        }
        _ => {}
    }
    a.codex = Some(account);
}

pub fn send_test(shell: &mut crate::Shell) {
    let Some(accounts) = host(shell) else { return };
    if shell.agents.testing.is_some() {
        return;
    }
    let p = shell.state.agents.default_agent;
    let model = shell.state.agents.model(p).to_string();
    shell.agents.testing = Some((p, accounts.test_message(p, &model, shell.state.agents.codex_sign_in)));
}

pub fn sign_in(shell: &mut crate::Shell, way: LoginWay) {
    let Some(accounts) = host(shell) else { return };
    if shell.agents.login.is_some() {
        return;
    }
    shell.agents.login_error = None;
    shell.agents.login = Some(Login { way, rx: accounts.codex_login_start(way), code: None });
}

pub fn cancel_sign_in(shell: &mut crate::Shell) {
    if shell.agents.login.take().is_some()
        && let Some(accounts) = host(shell)
    {
        accounts.codex_login_cancel();
    }
}

pub fn sign_out(shell: &mut crate::Shell) {
    let Some(accounts) = host(shell) else { return };
    shell.agents.login_error = None;
    shell.agents.logout = Some(accounts.codex_logout());
}

fn account_changed(shell: &mut crate::Shell, account: CodexAccount) {
    shell.agents.reading = None;
    shell.agents.account_stale = false;
    take_account(shell, Ok(account));
    if shell.agents.checking && shell.agents.looking.is_none() && shell.agents.keys_reading.is_none() {
        finish_check(shell);
    }
}

fn read_account(shell: &mut crate::Shell) {
    if shell.agents.reading.is_some() || !shell.agents.look.codex.found() {
        return;
    }
    if let Some(accounts) = host(shell) {
        shell.agents.reading = Some(accounts.codex_account_read());
    }
}

pub fn readiness(shell: &crate::Shell, p: Provider) -> Readiness {
    let a = &shell.agents;
    match a.look.program(p) {
        Program::NotLooked => return Readiness::NotLooked,
        Program::Found { .. } => {}
        Program::TooOld { .. } => return Readiness::TooOld,
        Program::Unusable { .. } => return Readiness::Unusable,
        Program::Missing => return Readiness::NotFound,
    }
    let by_key = |p: Provider| {
        if a.refused[p.index()].is_some() {
            Readiness::KeyRefused
        } else if a.look.key(p).saved() {
            Readiness::Ready
        } else {
            Readiness::NoKey
        }
    };
    match p {
        Provider::Claude => by_key(p),
        Provider::Codex if shell.state.agents.codex_sign_in == CodexSignIn::ApiKey => by_key(p),
        Provider::Codex => match &a.codex {
            Some(Ok(CodexAccount::SignedIn { .. })) => Readiness::Ready,
            Some(Ok(CodexAccount::Expired { .. })) => Readiness::SignInExpired,
            Some(Err(AccountError::NotAvailableYet)) => Readiness::SignInNotAvailable,
            Some(Err(_)) => Readiness::SignInUnreadable,
            Some(Ok(CodexAccount::NotSignedIn)) => Readiness::NotSignedIn,
            None => Readiness::NotLooked,
        },
    }
}

fn finish_check(shell: &mut crate::Shell) {
    shell.agents.checking = false;
    let agents = Provider::ALL.iter().map(|p| (*p, readiness(shell, *p))).collect();
    shell.agents.outcome = Some(Outcome::Checked { at: crate::home::now(), agents });
}

pub(crate) fn poll(shell: &mut crate::Shell, ctx: &egui::Context) {
    if let Some(rx) = &shell.agents.looking {
        match rx.try_recv() {
            Ok(look) => {
                shell.agents.looking = None;
                shell.agents.look.claude = look.claude;
                shell.agents.look.codex = look.codex;
                if shell.agents.account_wanted && shell.agents.codex.is_none() {
                    shell.agents.account_stale = true;
                }
                read_when_idle(shell);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                shell.agents.looking = None;
                log::warn!("the look for the agent programs stopped without an answer");
                read_when_idle(shell);
            }
        }
    }
    if let Some(rx) = &shell.agents.keys_reading {
        let answer = match rx.try_recv() {
            Ok(keys) => Some(keys),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => {
                let why = tr("The secure store stopped without an answer");
                Some(Keys { store: Store::NotLooked, claude_key: Key::Unreadable { why: why.clone() }, codex_key: Key::Unreadable { why } })
            }
        };
        if let Some(keys) = answer {
            shell.agents.keys_reading = None;
            shell.agents.keys_known = true;
            let look = &mut shell.agents.look;
            look.store = keys.store;
            for (p, key) in [(Provider::Claude, keys.claude_key), (Provider::Codex, keys.codex_key)] {
                if std::mem::take(&mut shell.agents.changed_while_reading[p.index()]) {
                    continue;
                }
                if &key != look.key(p) && look.key(p) != &Key::NotRead {
                    shell.agents.refused[p.index()] = None;
                }
                *look.key_mut(p) = key;
            }
        }
    }
    if let Some(rx) = &shell.agents.reading {
        match rx.try_recv() {
            Ok(answer) => {
                shell.agents.reading = None;
                take_account(shell, answer);
                read_when_idle(shell);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                shell.agents.reading = None;
                shell.agents.codex = Some(Err(AccountError::Failed { detail: tr("The look stopped without an answer") }));
                read_when_idle(shell);
            }
        }
    }
    if shell.agents.checking && shell.agents.looking.is_none() && shell.agents.keys_reading.is_none() && shell.agents.reading.is_none() {
        finish_check(shell);
    }
    for p in Provider::ALL {
        let i = p.index();
        let Some(rx) = &shell.agents.saving[i] else { continue };
        match rx.try_recv() {
            Ok(Ok(key)) => {
                shell.agents.saving[i] = None;
                shell.agents.refused[i] = None;
                if shell.agents.keys_reading.is_some() {
                    shell.agents.changed_while_reading[i] = true;
                }
                *shell.agents.look.key_mut(p) = key;
            }
            Ok(Err(why)) => {
                shell.agents.saving[i] = None;
                shell.agents.key_error[i] = Some(why);
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                shell.agents.saving[i] = None;
                shell.agents.key_error[i] = Some(tr("The secure store stopped without an answer"));
            }
        }
    }
    if let Some((p, rx)) = &shell.agents.testing {
        let p = *p;
        let answer = match rx.try_recv() {
            Ok(a) => Some(a),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(AccountError::Failed { detail: tr("The test stopped without an answer") })),
        };
        if let Some(answer) = answer {
            shell.agents.testing = None;
            let at = crate::home::now();
            shell.agents.outcome = Some(match answer {
                Ok(()) => {
                    shell.agents.refused[p.index()] = None;
                    Outcome::TestAnswered { at, provider: p }
                }
                Err(error) => {
                    if let AccountError::KeyRefused { detail } = &error {
                        shell.agents.refused[p.index()] = Some(detail.clone());
                    }
                    Outcome::TestFailed { at, provider: p, error }
                }
            });
        }
    }
    let mut login_over = false;
    if let Some(login) = &mut shell.agents.login {
        loop {
            match login.rx.try_recv() {
                Ok(LoginEvent::DeviceCode { code, url, minutes }) if device_code_ok(&code) => login.code = Some((code, url, minutes)),
                Ok(LoginEvent::OpenBrowser { url }) => match approved_browser_page(&url) {
                    Some(page) => ctx.open_url(egui::OpenUrl::new_tab(page)),
                    None => {
                        shell.agents.login_error = Some(AccountError::Failed { detail: tr("Not an address Archforge opens") });
                        login_over = true;
                        break;
                    }
                },
                Ok(LoginEvent::DeviceCode { .. }) => {
                    shell.agents.login_error =
                        Some(AccountError::Failed { detail: tr("The sign-in gave a code that is not letters, digits and hyphens.") });
                    login_over = true;
                    break;
                }
                Ok(LoginEvent::Done(account)) => {
                    shell.agents.expired_seen = false;
                    account_changed(shell, account);
                    login_over = true;
                    break;
                }
                Ok(LoginEvent::Failed(e)) => {
                    shell.agents.login_error = Some(e);
                    login_over = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    shell.agents.login_error = Some(AccountError::Failed { detail: tr("The sign-in stopped without an answer") });
                    login_over = true;
                    break;
                }
            }
        }
    }
    if login_over {
        shell.agents.login = None;
    }
    if let Some(rx) = &shell.agents.logout {
        let answer = match rx.try_recv() {
            Ok(a) => Some(a),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(AccountError::Failed { detail: tr("The sign-out stopped without an answer") })),
        };
        if let Some(answer) = answer {
            shell.agents.logout = None;
            match answer {
                Ok(()) => account_changed(shell, CodexAccount::NotSignedIn),
                Err(e) => shell.agents.login_error = Some(e),
            }
        }
    }
}

fn device_code_ok(code: &str) -> bool {
    (1..=32).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn approved_sign_in_page(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://auth.openai.com/")?;
    let ok = rest.len() <= 128 && rest.chars().all(|c| c.is_ascii_alphanumeric() || "/-_".contains(c));
    ok.then_some(url)
}

pub fn approved_browser_page(url: &str) -> Option<&str> {
    let rest = url.strip_prefix("https://auth.openai.com/")?;
    let ok = url.len() <= 8 * 1024 && rest.bytes().all(|b| b.is_ascii_graphic() && b != b'\\' && b != b'"');
    ok.then_some(url)
}

#[cfg(any(test, feature = "testing"))]
pub mod fake {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[derive(Debug, Default)]
    pub struct Calls {
        pub look: AtomicUsize,
        pub keys: AtomicUsize,
        pub save: AtomicUsize,
        pub remove: AtomicUsize,
        pub test: AtomicUsize,
        pub account: AtomicUsize,
        pub login: AtomicUsize,
        pub cancel: AtomicUsize,
        pub logout: AtomicUsize,
        pub connect: AtomicUsize,
        pub start: AtomicUsize,
        pub send: AtomicUsize,
        pub stop: AtomicUsize,
        pub end: AtomicUsize,
    }

    impl Calls {
        pub fn outward(&self) -> usize {
            self.test.load(Ordering::Relaxed) + self.login.load(Ordering::Relaxed) + self.logout.load(Ordering::Relaxed)
        }
        pub fn total(&self) -> usize {
            self.outward()
                + self.look.load(Ordering::Relaxed)
                + self.keys.load(Ordering::Relaxed)
                + self.save.load(Ordering::Relaxed)
                + self.remove.load(Ordering::Relaxed)
                + self.account.load(Ordering::Relaxed)
                + self.cancel.load(Ordering::Relaxed)
        }
    }

    pub struct Fake {
        pub system: System,
        pub look: Mutex<Look>,
        pub account: Mutex<Result<CodexAccount, AccountError>>,
        pub test: Mutex<Result<(), AccountError>>,
        pub login: Mutex<Vec<LoginEvent>>,
        pub saved: Mutex<Vec<(Provider, String)>>,
        pub calls: Calls,
        pub(crate) open: Mutex<Vec<std::sync::mpsc::Sender<LoginEvent>>>,
        pub hold_keys: bool,
        pub(crate) held: Mutex<Vec<(std::sync::mpsc::Sender<Keys>, Keys)>>,
        pub sink: Mutex<Option<crate::chat::EventSink>>,
        pub started: Mutex<Vec<crate::chat::ChatStart>>,
        pub running: Mutex<Vec<String>>,
        pub sent: Mutex<Vec<(String, String)>>,
        pub hold_ends: std::sync::atomic::AtomicBool,
        pub forgotten: Mutex<Vec<String>>,
        pub after: Mutex<Vec<(String, super::Awaited, std::sync::mpsc::Sender<Result<bool, String>>)>>,
        pub wanted: Mutex<Vec<String>>,
        pub hold_account: std::sync::atomic::AtomicBool,
        pub held_account: Mutex<Vec<(std::sync::mpsc::Sender<Result<CodexAccount, AccountError>>, Result<CodexAccount, AccountError>)>>,
    }

    impl Default for Fake {
        fn default() -> Self {
            Fake {
                system: System::Supported,
                look: Mutex::new(Look::default()),
                account: Mutex::new(Ok(CodexAccount::NotSignedIn)),
                test: Mutex::new(Ok(())),
                login: Mutex::new(Vec::new()),
                saved: Mutex::new(Vec::new()),
                calls: Calls::default(),
                open: Mutex::new(Vec::new()),
                hold_keys: false,
                held: Mutex::new(Vec::new()),
                sink: Mutex::new(None),
                started: Mutex::new(Vec::new()),
                running: Mutex::new(Vec::new()),
                sent: Mutex::new(Vec::new()),
                hold_ends: std::sync::atomic::AtomicBool::new(false),
                forgotten: Mutex::new(Vec::new()),
                after: Mutex::new(Vec::new()),
                wanted: Mutex::new(Vec::new()),
                hold_account: std::sync::atomic::AtomicBool::new(false),
                held_account: Mutex::new(Vec::new()),
            }
        }
    }

    fn answered<T: Send + 'static>(value: T) -> Receiver<T> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(value);
        rx
    }

    fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    impl AgentHost for Fake {
        fn system(&self) -> System {
            self.system
        }
        fn look(&self) -> Receiver<Look> {
            self.calls.look.fetch_add(1, Ordering::Relaxed);
            let look = lock(&self.look);
            answered(Look { claude: look.claude.clone(), codex: look.codex.clone(), ..Look::default() })
        }
        fn read_keys(&self) -> Receiver<Keys> {
            self.calls.keys.fetch_add(1, Ordering::Relaxed);
            let look = lock(&self.look);
            let keys = Keys { store: look.store.clone(), claude_key: look.claude_key.clone(), codex_key: look.codex_key.clone() };
            if self.hold_keys {
                let (tx, rx) = std::sync::mpsc::channel();
                lock(&self.held).push((tx, keys));
                return rx;
            }
            answered(keys)
        }
        fn save_key(&self, provider: Provider, key: KeyText) -> Receiver<Result<Key, String>> {
            self.calls.save.fetch_add(1, Ordering::Relaxed);
            let mut look = lock(&self.look);
            if look.store.missing() {
                return answered(Err("there is no secure store on this system".into()));
            }
            let kept = Key::Saved { last4: last_four(key.expose()) };
            *look.key_mut(provider) = kept.clone();
            lock(&self.saved).push((provider, last_four(key.expose())));
            answered(Ok(kept))
        }
        fn remove_key(&self, provider: Provider) -> Receiver<Result<Key, String>> {
            self.calls.remove.fetch_add(1, Ordering::Relaxed);
            *lock(&self.look).key_mut(provider) = Key::Absent;
            answered(Ok(Key::Absent))
        }
        fn connect(&self, sink: crate::chat::EventSink) {
            self.calls.connect.fetch_add(1, Ordering::Relaxed);
            *lock(&self.sink) = Some(sink);
        }
        fn start(&self, request: crate::chat::ChatStart) -> Result<(), crate::chat::ChatRefusal> {
            self.calls.start.fetch_add(1, Ordering::Relaxed);
            crate::chat::check_id(&request.chat)?;
            if lock(&self.after).iter().any(|(chat, ..)| *chat == request.chat) {
                lock(&self.wanted).push(request.chat.clone());
                return Err(crate::chat::ChatRefusal::Forgetting);
            }
            let mut running = lock(&self.running);
            if running.contains(&request.chat) {
                return Err(crate::chat::ChatRefusal::AlreadyRunning);
            }
            if running.len() >= crate::chat::MAX_RUNNING {
                return Err(crate::chat::ChatRefusal::TooMany { most: crate::chat::MAX_RUNNING });
            }
            running.push(request.chat.clone());
            lock(&self.started).push(request);
            Ok(())
        }
        fn send(&self, chat: &str, text: String) -> Result<(), crate::chat::ChatRefusal> {
            self.calls.send.fetch_add(1, Ordering::Relaxed);
            self.known(chat)?;
            lock(&self.sent).push((chat.to_string(), text));
            Ok(())
        }
        fn stop(&self, chat: &str) -> Result<(), crate::chat::ChatRefusal> {
            self.calls.stop.fetch_add(1, Ordering::Relaxed);
            self.known(chat)
        }
        fn end(&self, chat: &str) -> Result<(), crate::chat::ChatRefusal> {
            self.calls.end.fetch_add(1, Ordering::Relaxed);
            self.known(chat)?;
            if self.hold_ends.load(Ordering::Relaxed) {
                return Ok(());
            }
            lock(&self.running).retain(|c| c != chat);
            self.emit(chat, crate::chat::ChatEvent::Ended { failure: None });
            Ok(())
        }
        fn forget_after(&self, chat: &str, answers: super::Awaited) -> Receiver<Result<bool, String>> {
            let (tx, rx) = std::sync::mpsc::channel();
            lock(&self.after).push((chat.to_string(), answers, tx));
            rx
        }
        fn forget(&self, chat: &str) -> Receiver<Result<bool, String>> {
            if let Err(e) = crate::chat::check_id(chat) {
                return answered(Err(e.to_string()));
            }
            if lock(&self.running).iter().any(|c| c == chat) {
                let _ = self.end(chat);
            }
            lock(&self.forgotten).push(chat.to_string());
            answered(Ok(true))
        }
        fn test_message(&self, _provider: Provider, _model: &str, _sign_in: CodexSignIn) -> Receiver<Result<(), AccountError>> {
            self.calls.test.fetch_add(1, Ordering::Relaxed);
            answered(lock(&self.test).clone())
        }
        fn codex_account_read(&self) -> Receiver<Result<CodexAccount, AccountError>> {
            self.calls.account.fetch_add(1, Ordering::Relaxed);
            let account = lock(&self.account).clone();
            if self.hold_account.load(Ordering::Relaxed) {
                let (tx, rx) = std::sync::mpsc::channel();
                lock(&self.held_account).push((tx, account));
                return rx;
            }
            answered(account)
        }
        fn codex_login_start(&self, _way: LoginWay) -> Receiver<LoginEvent> {
            self.calls.login.fetch_add(1, Ordering::Relaxed);
            let (tx, rx) = std::sync::mpsc::channel();
            for e in lock(&self.login).iter().cloned() {
                let _ = tx.send(e);
            }
            lock(&self.open).push(tx);
            rx
        }
        fn codex_login_cancel(&self) {
            self.calls.cancel.fetch_add(1, Ordering::Relaxed);
        }
        fn codex_logout(&self) -> Receiver<Result<(), AccountError>> {
            self.calls.logout.fetch_add(1, Ordering::Relaxed);
            *lock(&self.account) = Ok(CodexAccount::NotSignedIn);
            answered(Ok(()))
        }
    }

    impl Fake {
        pub fn settle_after(&self) {
            let waiting = std::mem::take(&mut *lock(&self.after));
            for (chat, answers, tx) in waiting {
                let let_go =
                    answers.into_iter().all(|(answer, goes)| answer.recv_timeout(std::time::Duration::from_secs(5)).is_ok_and(|a| goes.decides(&a)));
                let wanted = {
                    let mut wanted = lock(&self.wanted);
                    let was = wanted.contains(&chat);
                    wanted.retain(|c| *c != chat);
                    was
                };
                let gone = let_go && !wanted;
                if gone {
                    lock(&self.forgotten).push(chat);
                }
                let _ = tx.send(Ok(gone));
            }
        }
    }

    impl Fake {
        fn known(&self, chat: &str) -> Result<(), crate::chat::ChatRefusal> {
            if lock(&self.running).iter().any(|c| c == chat) { Ok(()) } else { Err(crate::chat::ChatRefusal::NotRunning) }
        }

        pub fn emit(&self, chat: &str, event: crate::chat::ChatEvent) -> bool {
            let sink = lock(&self.sink).clone();
            sink.is_some_and(|s| s.send(crate::chat::HostEvent::Chat { chat: chat.to_string(), event, ticket: crate::chat::Ticket::uncounted() }))
        }

        pub fn access(&self, held: bool) -> bool {
            let sink = lock(&self.sink).clone();
            sink.is_some_and(|s| s.send(crate::chat::HostEvent::Access { held }))
        }

        pub fn release_account(&self) {
            for (tx, account) in lock(&self.held_account).drain(..) {
                let _ = tx.send(account);
            }
        }

        pub fn release_keys(&self) {
            for (tx, keys) in lock(&self.held).drain(..) {
                let _ = tx.send(keys);
            }
        }
    }

    pub fn found(p: Provider) -> Program {
        Program::Found { version: if p == Provider::Claude { "2.1.317".into() } else { "0.166.0".into() }, tested: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_kept_as_one_word_and_shown_by_its_last_four() {
        assert_eq!(
            KeyText::new("  sk-ant-api03-abcdefgh4F2a \n".into()).map(|k| k.expose().to_string()).ok().as_deref(),
            Some("sk-ant-api03-abcdefgh4F2a")
        );
        assert_eq!(KeyText::new("   ".into()).err(), Some(KeyRefusal::Empty));
        assert_eq!(KeyText::new("sk ant".into()).err(), Some(KeyRefusal::NotOneWord));
        assert_eq!(KeyText::new("x".repeat(MAX_KEY_BYTES + 1)).err(), Some(KeyRefusal::TooLong));
        assert_eq!(last_four("sk-ant-api03-abcdefgh4F2a"), "4F2a");
        assert_eq!(last_four("short-key"), "", "a short key shows nothing of itself");
        assert_eq!(last_four("ключ-ключ-ключ-ёжик"), "ёжик", "characters, not bytes");
        assert_eq!(format!("{:?}", KeyText::new("sk-secret-canary-0000".into()).ok()), "Some(KeyText(<redacted>))");
    }

    #[test]
    fn only_openais_sign_in_host_opens_from_a_device_code() {
        assert!(approved_sign_in_page("https://auth.openai.com/codex/device").is_some());
        for refused in [
            "http://auth.openai.com/codex/device",
            "https://auth.openai.com.evil.example/",
            "https://evil.example/?https://auth.openai.com/",
            "https://auth.openai.com/a?b=c",
        ] {
            assert!(approved_sign_in_page(refused).is_none(), "{refused}");
        }
    }

    #[test]
    fn a_stored_model_the_page_does_not_offer_goes_back_to_the_default() {
        let mut prefs = AgentPrefs { claude_model: "gpt-9".into(), codex_model: "default".into(), ..AgentPrefs::default() };
        prefs.sanitize();
        assert_eq!(prefs.claude_model, "default");
        let mut kept = AgentPrefs { claude_model: "opus".into(), ..AgentPrefs::default() };
        kept.sanitize();
        assert_eq!(kept.claude_model, "opus");
    }
}
