use std::collections::VecDeque;
use std::fmt;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::rpc::{Conn, Incoming, LINES_PER_CALL, RpcError, deadline_in};
use super::{CodexHome, CredentialStore, checked_api_key, initialize, timeout_check};
use crate::folder::ScratchFolder;
use crate::{AgentError, ErrorKind, Exit, Limits, Runtime, RuntimeKind, SpawnRequest, Workspace, spawn};

const MAX_QUEUED_EVENTS: usize = 256;
pub const MAX_URL_BYTES: usize = 8 * 1024;
pub const MAX_USER_CODE_BYTES: usize = 32;
pub const MAX_CURSOR_BYTES: usize = 64 * 1024;
pub const MAX_MODEL_PAGES: usize = 64;
pub const MAX_MODELS: usize = 4096;
const MAX_TEXT_BYTES: usize = 320;
const MAX_LATE_LOGINS: usize = 16;
pub const LOGIN_NOT_COMPLETED: &str = "Login was not completed";
pub const BROWSER_LOGIN_NOT_COMPLETED: &str = "Login server error: Login was not completed";

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct LoginId(String);

impl LoginId {
    pub fn checked(raw: &str) -> Option<LoginId> {
        let groups: Vec<&str> = raw.split('-').collect();
        let lengths = [8, 4, 4, 4, 12];
        let shaped = raw.len() == 36
            && groups.len() == lengths.len()
            && groups.iter().zip(lengths).all(|(g, n)| g.len() == n && g.bytes().all(|b| b.is_ascii_hexdigit()));
        shaped.then(|| LoginId(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for LoginId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LoginId({} bytes)", self.0.len())
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct BrowserLogin {
    pub login_id: LoginId,
    pub auth_url: String,
}

impl fmt::Debug for BrowserLogin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BrowserLogin").field("login_id", &self.login_id).field("auth_url_bytes", &self.auth_url.len()).finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DeviceLogin {
    pub login_id: LoginId,
    pub verification_url: String,
    pub user_code: String,
}

impl fmt::Debug for DeviceLogin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceLogin")
            .field("login_id", &self.login_id)
            .field("verification_url_bytes", &self.verification_url.len())
            .field("user_code_bytes", &self.user_code.len())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum Account {
    ApiKey,
    ChatGpt { email: Option<String>, plan: Option<String> },
    Other { kind: String },
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Account::ApiKey => f.write_str("ApiKey"),
            Account::ChatGpt { email, plan } => {
                f.debug_struct("ChatGpt").field("email_bytes", &email.as_ref().map(String::len)).field("plan", plan).finish()
            }
            Account::Other { kind } => f.debug_struct("Other").field("kind", kind).finish(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountState {
    pub account: Option<Account>,
    pub requires_openai_auth: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoginOutcome {
    SignedIn,
    Cancelled,
    Failed { detail: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelStatus {
    Canceled,
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    pub id: String,
    pub display_name: String,
    pub hidden: bool,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountEvent {
    LoginCompleted { login_id: Option<LoginId>, outcome: LoginOutcome },
    AccountUpdated { auth_mode: Option<String> },
    Ended { exit: Option<Exit>, error: Option<AgentError> },
}

pub struct CodexAccount {
    conn: Conn,
    store: CredentialStore,
    request_timeout: Duration,
    events: VecDeque<AccountEvent>,
    late_logins: VecDeque<u64>,
    skipped: u64,
    ended: bool,
    end_reason: Option<AgentError>,
    scratch: ScratchFolder,
}

impl fmt::Debug for CodexAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CodexAccount")
            .field("conn", &self.conn)
            .field("store", &self.store)
            .field("queued_events", &self.events.len())
            .field("skipped", &self.skipped)
            .field("ended", &self.ended)
            .finish()
    }
}

impl CodexAccount {
    pub fn start(
        runtime: &Runtime,
        workspace: &Workspace,
        home: &CodexHome,
        store: CredentialStore,
        limits: Limits,
        request_timeout: Duration,
        timeout: Duration,
    ) -> Result<CodexAccount, AgentError> {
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
        timeout_check(request_timeout)?;
        limits.check()?;
        let deadline = deadline_in(timeout.min(request_timeout));
        let scratch = workspace.scratch("codex")?;
        let folder = scratch
            .folder()
            .ok_or_else(|| AgentError::Folder { path: workspace.root().to_path_buf(), problem: "has an unfinished scratch folder".to_owned() })?;
        let request =
            SpawnRequest { args: super::command_line(store, None)?, config_dir: Some(home.path().to_path_buf()), limits, ..SpawnRequest::default() };
        let process = spawn(runtime, folder, request)?;
        let mut account = CodexAccount {
            conn: Conn::new(process),
            store,
            request_timeout,
            events: VecDeque::new(),
            late_logins: VecDeque::new(),
            skipped: 0,
            ended: false,
            end_reason: None,
            scratch,
        };
        let answer = account.call("initialize", Some(initialize::params()), deadline, None)?;
        initialize::check(&answer)?;
        account.conn.notify("initialized")?;
        Ok(account)
    }

    pub fn folder(&self) -> Option<&crate::ConversationFolder> {
        self.scratch.folder()
    }

    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    pub fn process(&self) -> &crate::RuntimeProcess {
        self.conn.process()
    }

    pub fn read(&mut self, refresh: bool, timeout: Duration) -> Result<AccountState, AgentError> {
        let deadline = self.deadline(timeout);
        let answer = self.call("account/read", Some(json!({ "refreshToken": refresh })), deadline, None)?;
        account_state(&answer)
    }

    pub fn login_api_key(&mut self, key: &archforge_secrets::Secret, timeout: Duration) -> Result<(), AgentError> {
        if self.store != CredentialStore::Ephemeral {
            return Err(AgentError::InvalidSetting {
                setting: "credential store",
                bytes: 0,
                reason: "an API key goes only to a Codex started with the ephemeral store, so it is never stored".to_owned(),
            });
        }
        checked_api_key(key)?;
        let deadline = self.deadline(timeout);
        let scrub = archforge_secrets::Secret::new(key.expose().to_owned()).map_err(|e| AgentError::InvalidSetting {
            setting: "Codex API key",
            bytes: 0,
            reason: e.to_string(),
        })?;
        self.conn.add_input_secret(scrub);
        if !self.conn.is_open() {
            return Err(self.closed(deadline));
        }
        let id = self.conn.request_secret(|id| super::api_key_line(id, key))?;
        let answer = self.wait(id, "account/login/start", deadline, Some(ErrorKind::InvalidCredential), false)?;
        match answer.get("type").and_then(Value::as_str) {
            Some("apiKey") => Ok(()),
            _ => Err(unreadable("account/login/start", "its type is not apiKey")),
        }
    }

    pub fn login_chatgpt(&mut self, timeout: Duration) -> Result<BrowserLogin, AgentError> {
        self.check_chatgpt_store()?;
        let deadline = self.deadline(timeout);
        let answer = self.call_with("account/login/start", Some(json!({ "type": "chatgpt" })), deadline, None, true)?;
        let raw_id = answer.get("loginId").and_then(Value::as_str).and_then(LoginId::checked);
        let checked = (|| {
            if answer.get("type").and_then(Value::as_str) != Some("chatgpt") {
                return Err("its type is not chatgpt");
            }
            let login_id = raw_id.clone().ok_or("its login id is not a UUID")?;
            let auth_url = checked_url(answer.get("authUrl"))?;
            Ok(BrowserLogin { login_id, auth_url })
        })();
        self.refused_login(checked, raw_id, deadline)
    }

    pub fn login_device_code(&mut self, timeout: Duration) -> Result<DeviceLogin, AgentError> {
        self.check_chatgpt_store()?;
        let deadline = self.deadline(timeout);
        let answer = self.call_with("account/login/start", Some(json!({ "type": "chatgptDeviceCode" })), deadline, None, true)?;
        let raw_id = answer.get("loginId").and_then(Value::as_str).and_then(LoginId::checked);
        let checked = (|| {
            if answer.get("type").and_then(Value::as_str) != Some("chatgptDeviceCode") {
                return Err("its type is not chatgptDeviceCode");
            }
            let login_id = raw_id.clone().ok_or("its login id is not a UUID")?;
            let verification_url = checked_url(answer.get("verificationUrl"))?;
            let user_code = answer.get("userCode").and_then(Value::as_str).ok_or("it has no device code")?;
            let fits =
                !user_code.is_empty() && user_code.len() <= MAX_USER_CODE_BYTES && user_code.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
            if !fits {
                return Err("its device code is not 1 to 32 letters, digits and hyphens");
            }
            Ok(DeviceLogin { login_id, verification_url, user_code: user_code.to_owned() })
        })();
        self.refused_login(checked, raw_id, deadline)
    }

    pub fn cancel_login(&mut self, login_id: &LoginId, timeout: Duration) -> Result<CancelStatus, AgentError> {
        let deadline = self.deadline(timeout);
        let answer = self.call("account/login/cancel", Some(json!({ "loginId": login_id.as_str() })), deadline, None)?;
        match answer.get("status").and_then(Value::as_str) {
            Some("canceled") => Ok(CancelStatus::Canceled),
            Some("notFound") => Ok(CancelStatus::NotFound),
            _ => Err(unreadable("account/login/cancel", "its status is neither canceled nor notFound")),
        }
    }

    pub fn logout(&mut self, timeout: Duration) -> Result<(), AgentError> {
        let deadline = self.deadline(timeout);
        self.call("account/logout", None, deadline, None).map(drop)
    }

    pub fn models(&mut self, timeout: Duration) -> Result<Vec<ModelInfo>, AgentError> {
        let deadline = self.deadline_total(timeout);
        let mut models = Vec::new();
        let mut cursor: Option<String> = None;
        let mut seen = std::collections::HashSet::new();
        for _ in 0..MAX_MODEL_PAGES {
            let mut params = json!({ "includeHidden": false });
            if let (Some(c), Some(object)) = (&cursor, params.as_object_mut()) {
                object.insert("cursor".to_owned(), json!(c));
            }
            let page_deadline = deadline.min(Instant::now().checked_add(self.request_timeout).unwrap_or(deadline));
            let answer = self.call("model/list", Some(params), page_deadline, None)?;
            let data = answer.get("data").and_then(Value::as_array).ok_or_else(|| unreadable("model/list", "it has no list of models"))?;
            for model in data {
                if models.len() >= MAX_MODELS {
                    return Err(unreadable("model/list", "it lists more models than Archforge takes"));
                }
                models.push(model_info(model)?);
            }
            match answer.get("nextCursor") {
                None | Some(Value::Null) => return Ok(models),
                Some(Value::String(next)) if !next.is_empty() && next.len() <= MAX_CURSOR_BYTES => {
                    if !seen.insert(next.clone()) {
                        return Err(unreadable("model/list", "its next cursor repeats an earlier one"));
                    }
                    cursor = Some(next.clone());
                }
                Some(Value::String(next)) if next.is_empty() => return Err(unreadable("model/list", "its next cursor is empty")),
                Some(Value::String(_)) => return Err(unreadable("model/list", "its next cursor is longer than Archforge passes back")),
                Some(_) => return Err(unreadable("model/list", "its next cursor is not text")),
            }
        }
        Err(unreadable("model/list", "it has more pages than Archforge reads"))
    }

    pub fn next_event(&mut self, timeout: Duration) -> Option<AccountEvent> {
        let deadline = deadline_in(timeout);
        let mut budget = LINES_PER_CALL;
        loop {
            if let Some(event) = self.events.pop_front() {
                return Some(event);
            }
            if self.ended {
                self.conn.reap();
                return None;
            }
            let incoming = self.conn.poll(deadline, &mut budget)?;
            self.take(incoming);
        }
    }

    pub fn shutdown(&mut self, grace: Duration) -> Result<Exit, AgentError> {
        self.conn.shutdown(grace)
    }

    fn deadline(&self, timeout: Duration) -> Instant {
        deadline_in(timeout.min(self.request_timeout))
    }

    fn deadline_total(&self, timeout: Duration) -> Instant {
        deadline_in(timeout)
    }

    fn check_chatgpt_store(&self) -> Result<(), AgentError> {
        if self.store == CredentialStore::Ephemeral {
            return Err(AgentError::InvalidSetting {
                setting: "credential store",
                bytes: 0,
                reason: "a ChatGPT sign-in is kept in Codex's own files; the ephemeral store would lose it".to_owned(),
            });
        }
        Ok(())
    }

    fn refused_login<T>(&mut self, checked: Result<T, &'static str>, raw_id: Option<LoginId>, deadline: Instant) -> Result<T, AgentError> {
        let why = match checked {
            Ok(login) => return Ok(login),
            Err(why) => why,
        };
        match raw_id {
            Some(id) => match self.call("account/login/cancel", Some(json!({ "loginId": id.as_str() })), deadline, None) {
                Ok(_) => log::warn!("codex's sign-in answer was refused ({why}); the sign-in it started was cancelled"),
                Err(e) => log::warn!("codex's sign-in answer was refused ({why}); cancelling the sign-in it started failed: {e}"),
            },
            None => log::warn!(
                "codex's sign-in answer was refused ({why}); its login id is not a UUID, so it is not sent back and the sign-in ends on Codex's own timeout"
            ),
        }
        Err(unreadable("account/login/start", why))
    }

    fn call(&mut self, method: &'static str, params: Option<Value>, deadline: Instant, refused: Option<ErrorKind>) -> Result<Value, AgentError> {
        self.call_with(method, params, deadline, refused, false)
    }

    fn call_with(
        &mut self,
        method: &'static str,
        params: Option<Value>,
        deadline: Instant,
        refused: Option<ErrorKind>,
        late_login: bool,
    ) -> Result<Value, AgentError> {
        if !self.conn.is_open() {
            return Err(self.closed(deadline));
        }
        let id = self.conn.request(method, params)?;
        self.wait(id, method, deadline, refused, late_login)
    }

    fn closed(&mut self, deadline: Instant) -> AgentError {
        while !self.ended {
            let mut budget = LINES_PER_CALL;
            match self.conn.poll(deadline, &mut budget) {
                Some(incoming) => self.take(incoming),
                None if Instant::now() >= deadline => break,
                None => {}
            }
        }
        self.end_reason.clone().unwrap_or(AgentError::InputClosed { runtime: RuntimeKind::Codex })
    }

    fn wait(&mut self, id: u64, method: &'static str, deadline: Instant, refused: Option<ErrorKind>, late_login: bool) -> Result<Value, AgentError> {
        let started = Instant::now();
        loop {
            if self.ended {
                return Err(self.end_reason.clone().unwrap_or(AgentError::InputClosed { runtime: RuntimeKind::Codex }));
            }
            let mut budget = LINES_PER_CALL;
            let Some(incoming) = self.conn.poll(deadline, &mut budget) else {
                if Instant::now() >= deadline {
                    if late_login {
                        self.remember_late_login(id);
                    }
                    return Err(AgentError::TimedOut { runtime: RuntimeKind::Codex, request: method, after_ms: started.elapsed().as_millis() });
                }
                continue;
            };
            match incoming {
                Incoming::Response { id: answered, result } if answered == id => {
                    return result.map_err(|e: RpcError| e.into_error(method, refused));
                }
                Incoming::Ended { exit, error } => {
                    self.end(exit, error);
                    return Err(self.end_reason.clone().unwrap_or(AgentError::InputClosed { runtime: RuntimeKind::Codex }));
                }
                other => self.take(other),
            }
        }
    }

    fn take(&mut self, incoming: Incoming) {
        match incoming {
            Incoming::Notification { method, params } => self.notification(&method, &params),
            Incoming::Request { id, method } => {
                log::warn!("codex asked the account process {}, which it does not handle; refused", super::rpc::kind_name(&method));
                if let Err(e) = self.conn.respond_error(&id, super::rpc::METHOD_NOT_FOUND, "Archforge's account process does not handle this request")
                {
                    log::warn!("codex's request could not be answered: {e}");
                }
            }
            Incoming::Response { id, result } => self.late_answer(id, result),
            Incoming::Skipped(why) => {
                log::debug!("codex wrote a line the account process skipped: {why:?}");
                self.skipped = self.skipped.saturating_add(1);
            }
            Incoming::Ended { exit, error } => self.end(exit, error),
        }
    }

    fn late_answer(&mut self, id: u64, result: Result<Value, RpcError>) {
        let Some(at) = self.late_logins.iter().position(|late| *late == id) else {
            log::debug!("codex answered request {id} after its call gave up; the answer is dropped");
            return;
        };
        self.late_logins.remove(at);
        let Ok(answer) = result else { return };
        match answer.get("loginId").and_then(Value::as_str).and_then(LoginId::checked) {
            Some(login) => {
                if let Err(e) = self.conn.request("account/login/cancel", Some(json!({ "loginId": login.as_str() }))) {
                    log::warn!("a sign-in that started late could not be cancelled: {e}");
                }
            }
            None => log::warn!("a sign-in started late without a usable login id; it ends on Codex's own timeout"),
        }
    }

    fn end(&mut self, exit: Option<Exit>, error: Option<AgentError>) {
        self.ended = true;
        self.end_reason = Some(error.clone().unwrap_or_else(|| AgentError::reported(ErrorKind::Other, "codex ended before it answered")));
        self.push(AccountEvent::Ended { exit, error });
    }

    fn remember_late_login(&mut self, id: u64) {
        if self.late_logins.len() >= MAX_LATE_LOGINS {
            self.late_logins.pop_front();
        }
        self.late_logins.push_back(id);
    }

    fn notification(&mut self, method: &str, params: &Value) {
        match method {
            "account/login/completed" => {
                let login_id = params.get("loginId").and_then(Value::as_str).and_then(LoginId::checked);
                let outcome = match (params.get("success").and_then(Value::as_bool), params.get("error").and_then(Value::as_str)) {
                    (Some(true), _) => LoginOutcome::SignedIn,
                    (_, Some(LOGIN_NOT_COMPLETED | BROWSER_LOGIN_NOT_COMPLETED)) => LoginOutcome::Cancelled,
                    (_, error) => LoginOutcome::Failed {
                        detail: cut(&self.conn.redact(error.unwrap_or("no reason given").to_owned()), crate::MAX_DETAIL_BYTES),
                    },
                };
                self.push(AccountEvent::LoginCompleted { login_id, outcome });
            }
            "account/updated" => {
                let auth_mode = params.get("authMode").and_then(Value::as_str).map(super::rpc::kind_name);
                self.push(AccountEvent::AccountUpdated { auth_mode });
            }
            "remoteControl/status/changed" | "account/rateLimits/updated" | "configWarning" | "deprecationNotice" | "warning" => {}
            other => {
                log::debug!("codex sent the account process {}; it was skipped", super::rpc::kind_name(other));
                self.skipped = self.skipped.saturating_add(1);
            }
        }
    }

    fn push(&mut self, event: AccountEvent) {
        if self.events.len() >= MAX_QUEUED_EVENTS {
            log::warn!("the account process's events are not read; the oldest was dropped");
            self.events.pop_front();
        }
        self.events.push_back(event);
    }
}

impl Drop for CodexAccount {
    fn drop(&mut self) {
        self.conn.reap();
    }
}

fn cut(text: &str, max: usize) -> String {
    if text.len() > max {
        log::debug!("codex wrote a text of {} bytes to the account process; the first {max} are kept", text.len());
    }
    crate::error::capped_to(text.to_owned(), max)
}

fn unreadable(request: &'static str, reason: &str) -> AgentError {
    AgentError::Unreadable { runtime: RuntimeKind::Codex, request, reason: reason.to_owned() }
}

pub(crate) fn account_state(answer: &Value) -> Result<AccountState, AgentError> {
    let requires_openai_auth = answer
        .get("requiresOpenaiAuth")
        .and_then(Value::as_bool)
        .ok_or_else(|| unreadable("account/read", "requiresOpenaiAuth is missing or not a boolean"))?;
    let account = match answer.get("account") {
        None | Some(Value::Null) => None,
        Some(Value::Object(object)) => Some(match object.get("type").and_then(Value::as_str) {
            Some("apiKey") => Account::ApiKey,
            Some("chatgpt") => Account::ChatGpt {
                email: object.get("email").and_then(Value::as_str).map(|e| cut(e, MAX_TEXT_BYTES)),
                plan: object.get("planType").and_then(Value::as_str).map(super::rpc::kind_name),
            },
            Some(other) => Account::Other { kind: super::rpc::kind_name(other) },
            None => return Err(unreadable("account/read", "its account has no type")),
        }),
        Some(_) => return Err(unreadable("account/read", "its account is not an object")),
    };
    Ok(AccountState { account, requires_openai_auth })
}

fn model_info(model: &Value) -> Result<ModelInfo, AgentError> {
    let id = super::rpc::checked_id(model.get("id")).ok_or_else(|| unreadable("model/list", "a model's id is not readable"))?;
    let display_name = model.get("displayName").and_then(Value::as_str).map_or_else(|| id.clone(), |n| cut(n, MAX_TEXT_BYTES));
    let hidden = model.get("hidden").and_then(Value::as_bool).unwrap_or(false);
    let is_default = model.get("isDefault").and_then(Value::as_bool).unwrap_or(false);
    Ok(ModelInfo { id, display_name, hidden, is_default })
}

fn checked_url(value: Option<&Value>) -> Result<String, &'static str> {
    let url = value.and_then(Value::as_str).ok_or("it has no address")?;
    if url.len() > MAX_URL_BYTES || !url.bytes().all(|b| (0x21..=0x7e).contains(&b)) {
        return Err("its address is too long or holds a character an address cannot");
    }
    let rest = url.strip_prefix("https://").ok_or("its address is not https")?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || host.contains('@') {
        return Err("its address has no host, or a user part");
    }
    Ok(url.to_owned())
}

pub(crate) fn key_line_len(id: u64, key: &str) -> usize {
    format!("{{\"id\":{id},\"method\":\"account/login/start\",\"params\":{{\"apiKey\":\"\",\"type\":\"apiKey\"}}}}").len().saturating_add(key.len())
}

pub(crate) fn write_key_line(line: &mut Zeroizing<String>, id: u64, key: &str) {
    line.push_str(&format!("{{\"id\":{id},\"method\":\"account/login/start\",\"params\":{{\"apiKey\":\""));
    line.push_str(key);
    line.push_str("\",\"type\":\"apiKey\"}}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_read_requires_the_boolean_and_reads_a_missing_account_as_signed_out() {
        let read = |v: Value| account_state(&v);
        assert_eq!(read(json!({"account": null, "requiresOpenaiAuth": true})).unwrap(), AccountState { account: None, requires_openai_auth: true });
        assert_eq!(read(json!({"requiresOpenaiAuth": false})).unwrap(), AccountState { account: None, requires_openai_auth: false });
        for bad in [
            json!({"account": null}),
            json!({"account": null, "requiresOpenaiAuth": "true"}),
            json!({"account": null, "requiresOpenaiAuth": null}),
            json!({}),
        ] {
            assert!(matches!(read(bad.clone()), Err(AgentError::Unreadable { request: "account/read", .. })), "{bad}");
        }
        assert!(matches!(read(json!({"account": 7, "requiresOpenaiAuth": true})), Err(AgentError::Unreadable { .. })));
        assert!(matches!(read(json!({"account": {}, "requiresOpenaiAuth": true})), Err(AgentError::Unreadable { .. })));
        assert_eq!(read(json!({"account": {"type": "apiKey"}, "requiresOpenaiAuth": true})).unwrap().account, Some(Account::ApiKey));
        let chatgpt =
            read(json!({"account": {"type": "chatgpt", "email": "person@example.com", "planType": "plus"}, "requiresOpenaiAuth": true})).unwrap();
        assert_eq!(chatgpt.account, Some(Account::ChatGpt { email: Some("person@example.com".into()), plan: Some("plus".into()) }));
        assert_eq!(
            read(json!({"account": {"type": "gcp"}, "requiresOpenaiAuth": true})).unwrap().account,
            Some(Account::Other { kind: "gcp".into() })
        );
    }

    #[test]
    fn login_ids_are_uuids() {
        assert_eq!(LoginId::checked("019a0000-0000-7000-8000-00000000c002").unwrap().as_str(), "019a0000-0000-7000-8000-00000000c002");
        assert!(LoginId::checked("019A0000-0000-7000-8000-00000000C002").is_some());
        for bad in [
            "",
            "019a0000-0000-7000-8000-00000000c00",
            "019a0000-0000-7000-8000-00000000c0022",
            "019a0000_0000-7000-8000-00000000c002",
            "g19a0000-0000-7000-8000-00000000c002",
            "login-1",
        ] {
            assert!(LoginId::checked(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn sign_in_addresses_are_checked() {
        assert!(checked_url(Some(&json!("https://auth.openai.com/oauth/authorize?x=1"))).is_ok());
        for bad in [
            json!("http://auth.openai.com/"),
            json!("https://"),
            json!("https:///path"),
            json!("https://user@evil.example/"),
            json!("https://a b"),
            json!("javascript:alert(1)"),
            json!(7),
            json!(format!("https://a/{}", "x".repeat(MAX_URL_BYTES))),
        ] {
            assert!(checked_url(Some(&bad)).is_err(), "{bad}");
        }
        assert!(checked_url(None).is_err());
    }

    #[test]
    fn the_key_line_is_built_at_its_final_size() {
        let key = "sk-test-0123456789";
        let mut line = Zeroizing::new(String::with_capacity(key_line_len(42, key)));
        let capacity = line.capacity();
        write_key_line(&mut line, 42, key);
        assert_eq!(line.len(), key_line_len(42, key));
        assert_eq!(line.capacity(), capacity, "no growth");
        let value: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(value, json!({"id": 42, "method": "account/login/start", "params": {"apiKey": key, "type": "apiKey"}}));
    }

    #[test]
    fn debug_output_never_shows_sign_in_values() {
        let login_id = LoginId::checked("019a0000-0000-7000-8000-00000000c001").unwrap();
        let browser = BrowserLogin { login_id: login_id.clone(), auth_url: "https://auth.openai.com/oauth/authorize?state=SECRETSTATE".into() };
        let device = DeviceLogin {
            login_id: login_id.clone(),
            verification_url: "https://auth.openai.com/codex/device?SECRETURL".into(),
            user_code: "SECRET-CODE".into(),
        };
        let account = Account::ChatGpt { email: Some("secret-person@example.com".into()), plan: Some("plus".into()) };
        let event = AccountEvent::LoginCompleted { login_id: Some(login_id), outcome: LoginOutcome::SignedIn };
        for shown in [
            format!("{browser:?}"),
            format!("{browser:#?}"),
            format!("{device:?}"),
            format!("{device:#?}"),
            format!("{account:?}"),
            format!("{account:#?}"),
            format!("{event:?}"),
            format!("{event:#?}"),
        ] {
            for secret in ["SECRETSTATE", "SECRETURL", "SECRET-CODE", "secret-person", "019a0000"] {
                assert!(!shown.contains(secret), "{secret} in {shown}");
            }
        }
    }
}
