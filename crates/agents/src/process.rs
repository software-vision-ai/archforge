use std::ffi::OsString;
use std::fmt;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use archforge_secrets::Secret;
use zeroize::Zeroize;

use crate::discover::is_locale_var;
use crate::output::{OutputEvent, Tail, read_lines, read_tail};
use crate::{AgentError, ConversationFolder, Runtime, RuntimeKind, sys};

pub const MAX_GRACE: Duration = Duration::from_secs(60);
const POLL: Duration = Duration::from_millis(10);
const MAX_VAR_NAME_BYTES: usize = 128;
const BUSY_RETRIES: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub max_line_bytes: usize,
    pub stderr_tail_bytes: usize,
    pub queued_lines: usize,
}

impl Limits {
    pub const MAX_LINE_BYTES: usize = 64 * 1024 * 1024;
    pub const MAX_STDERR_TAIL_BYTES: usize = 1024 * 1024;
    pub const MAX_QUEUED_LINES: usize = 4096;
    pub const MAX_BUFFERED_BYTES: usize = 256 * 1024 * 1024;

    pub fn check(&self) -> Result<(), AgentError> {
        let check = |limit: &'static str, value: usize, max: usize| {
            if value == 0 || value > max {
                Err(AgentError::InvalidLimit { limit, value: u128::try_from(value).unwrap_or(u128::MAX), accepted: format!("1 to {max}") })
            } else {
                Ok(())
            }
        };
        check("max_line_bytes", self.max_line_bytes, Limits::MAX_LINE_BYTES)?;
        check("stderr_tail_bytes", self.stderr_tail_bytes, Limits::MAX_STDERR_TAIL_BYTES)?;
        check("queued_lines", self.queued_lines, Limits::MAX_QUEUED_LINES)?;
        let buffered = self.max_line_bytes.saturating_mul(self.queued_lines.saturating_add(1));
        if buffered > Limits::MAX_BUFFERED_BYTES {
            return Err(AgentError::InvalidLimit {
                limit: "max_line_bytes times (queued_lines + 1)",
                value: u128::try_from(buffered).unwrap_or(u128::MAX),
                accepted: format!("at most {}", Limits::MAX_BUFFERED_BYTES),
            });
        }
        Ok(())
    }
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { max_line_bytes: 8 * 1024 * 1024, stderr_tail_bytes: 16 * 1024, queued_lines: 16 }
    }
}

#[derive(Debug, Default)]
pub struct SpawnRequest {
    pub args: Vec<OsString>,
    pub vars: Vec<(String, OsString)>,
    pub secret_vars: Vec<(String, Secret)>,
    pub input_secrets: Vec<(String, Secret)>,
    pub config_dir: Option<PathBuf>,
    pub limits: Limits,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exit {
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

impl Exit {
    pub fn success(&self) -> bool {
        self.code == Some(0)
    }
}

impl fmt::Display for Exit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.code, self.signal) {
            (Some(code), _) => write!(f, "exit code {code}"),
            (None, Some(signal)) => write!(f, "signal {signal}"),
            (None, None) => f.write_str("an unknown status"),
        }
    }
}

pub fn spawn(runtime: &Runtime, folder: &ConversationFolder, request: SpawnRequest) -> Result<RuntimeProcess, AgentError> {
    if !sys::AVAILABLE {
        return Err(AgentError::NotAvailable);
    }
    let SpawnRequest { args, vars, secret_vars, input_secrets, config_dir, limits } = request;
    limits.check()?;
    let mut names: Vec<&str> = Vec::new();
    for name in vars.iter().map(|(n, _)| n.as_str()).chain(secret_vars.iter().map(|(n, _)| n.as_str())) {
        check_name(name)?;
        if names.contains(&name) {
            return Err(AgentError::InvalidVariable { name: Some(name.to_owned()), bytes: name.len(), reason: "it is given twice".to_owned() });
        }
        names.push(name);
    }
    for (name, value) in &vars {
        if value.as_encoded_bytes().contains(&0) {
            return Err(AgentError::InvalidVariable { name: Some(name.clone()), bytes: name.len(), reason: "its value holds a NUL byte".to_owned() });
        }
    }
    for (name, secret) in &secret_vars {
        if secret.expose().contains('\0') {
            return Err(AgentError::InvalidVariable { name: Some(name.clone()), bytes: name.len(), reason: "its value holds a NUL byte".to_owned() });
        }
    }
    for (name, secret) in secret_vars.iter().chain(&input_secrets) {
        let value = secret.expose();
        let appears_in = |text: &OsString| contains_bytes(text.as_encoded_bytes(), value.as_bytes());
        if args.iter().any(appears_in) {
            return Err(AgentError::SecretExposed { variable: name.clone(), place: "command line" });
        }
        if vars.iter().any(|(_, v)| appears_in(v)) {
            return Err(AgentError::SecretExposed { variable: name.clone(), place: "plain variables" });
        }
    }
    if let Some(dir) = &config_dir {
        if !dir.is_absolute() {
            return Err(AgentError::Folder { path: dir.clone(), problem: "is not an absolute path".to_owned() });
        }
        crate::folder::check_private(dir, sys::current_uid())?;
    }
    let kind = runtime.kind();
    let path = runtime.path();
    match std::fs::metadata(path) {
        Ok(meta) if sys::is_executable(&meta) => {}
        _ => {
            return Err(AgentError::Spawn {
                runtime: kind,
                path: path.to_path_buf(),
                detail: "it is no longer an executable file".to_owned(),
                not_found: true,
            });
        }
    }

    let mut command = Command::new(path);
    command
        .args(&args)
        .env_clear()
        .env("PATH", runtime.child_path())
        .envs(runtime.locale().iter().map(|(k, v)| (k, v)))
        .env("HOME", folder.home())
        .env("TMPDIR", folder.tmp())
        .env(kind.config_var(), config_dir.as_deref().unwrap_or(folder.config()))
        .envs(vars.iter().map(|(k, v)| (k, v)))
        .envs(secret_vars.iter().map(|(k, s)| (k, s.expose())))
        .current_dir(folder.work())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    sys::own_group(&mut command);
    let spawned = spawn_retrying(&mut command);
    drop(command);
    let mut child = spawned.map_err(|e| AgentError::Spawn {
        runtime: kind,
        path: path.to_path_buf(),
        detail: e.to_string(),
        not_found: matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied),
    })?;

    let thread_failed = |child: &mut Child, e: io::Error| {
        sys::kill_group(child.id());
        let _ = child.wait();
        AgentError::Spawn {
            runtime: kind,
            path: path.to_path_buf(),
            detail: format!("no thread could be started to supervise it: {e}"),
            not_found: false,
        }
    };
    let (tx, events) = sync_channel(limits.queued_lines);
    if let Some(out) = child.stdout.take() {
        let max = limits.max_line_bytes;
        start_thread(format!("{kind}-stdout"), move || read_lines(out, max, kind, tx)).map_err(|e| thread_failed(&mut child, e))?;
    }
    let tail = Arc::new(Mutex::new(Tail::new(limits.stderr_tail_bytes)));
    if let Some(err) = child.stderr.take() {
        let tail = Arc::clone(&tail);
        start_thread(format!("{kind}-stderr"), move || read_tail(err, tail)).map_err(|e| thread_failed(&mut child, e))?;
    }
    let input_failed = Arc::new(Mutex::new(None));
    let mut input = None;
    if let Some(stdin) = child.stdin.take() {
        let (lines, queue) = sync_channel(limits.queued_lines);
        let failed = Arc::clone(&input_failed);
        start_thread(format!("{kind}-stdin"), move || write_lines(stdin, queue, failed)).map_err(|e| thread_failed(&mut child, e))?;
        input = Some(lines);
    }
    let scrub = secret_vars.into_iter().chain(input_secrets).map(|(_, s)| s).collect();
    Ok(RuntimeProcess { kind, input, input_failed, max_line_bytes: limits.max_line_bytes, events, tail, exit: None, scrub, child })
}

pub(crate) fn start_thread(name: String, work: impl FnOnce() + Send + 'static) -> io::Result<()> {
    std::thread::Builder::new().name(name).spawn(work).map(|_| ())
}

fn write_lines(mut stdin: ChildStdin, queue: Receiver<Vec<u8>>, failed: Arc<Mutex<Option<String>>>) {
    while let Ok(mut line) = queue.recv() {
        let written = stdin.write_all(&line).and_then(|()| stdin.flush());
        line.zeroize();
        if let Err(e) = written {
            *failed.lock().unwrap_or_else(PoisonError::into_inner) = Some(e.to_string());
            drop(stdin);
            for mut left in queue.try_iter() {
                left.zeroize();
            }
            return;
        }
    }
}

fn check_name(name: &str) -> Result<(), AgentError> {
    let malformed = |reason: &str| AgentError::InvalidVariable { name: None, bytes: name.len(), reason: reason.to_owned() };
    if name.is_empty() || name.len() > MAX_VAR_NAME_BYTES {
        return Err(malformed(&format!("a name is 1 to {MAX_VAR_NAME_BYTES} bytes")));
    }
    if name.starts_with(|c: char| c.is_ascii_digit()) || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Err(malformed("a name is ASCII letters, digits and underscores, not starting with a digit"));
    }
    let reserved = ["PATH", "HOME", "TMPDIR", RuntimeKind::Claude.config_var(), RuntimeKind::Codex.config_var()];
    if reserved.contains(&name) || is_locale_var(name) {
        return Err(AgentError::InvalidVariable {
            name: Some(name.to_owned()),
            bytes: name.len(),
            reason: "Archforge sets it itself (PATH, HOME, TMPDIR, the settings folder and the locale come from the conversation and the host)"
                .to_owned(),
        });
    }
    Ok(())
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

pub(crate) fn spawn_retrying(command: &mut Command) -> io::Result<Child> {
    let mut tries = 0;
    loop {
        match command.spawn() {
            Err(e) if e.kind() == io::ErrorKind::ExecutableFileBusy && tries < BUSY_RETRIES => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            other => return other,
        }
    }
}

pub struct RuntimeProcess {
    kind: RuntimeKind,
    child: Child,
    input: Option<SyncSender<Vec<u8>>>,
    input_failed: Arc<Mutex<Option<String>>>,
    max_line_bytes: usize,
    events: Receiver<OutputEvent>,
    tail: Arc<Mutex<Tail>>,
    exit: Option<Exit>,
    scrub: Vec<Secret>,
}

impl fmt::Debug for RuntimeProcess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RuntimeProcess")
            .field("kind", &self.kind)
            .field("pid", &self.child.id())
            .field("input_open", &self.input.is_some())
            .field("exit", &self.exit)
            .field("secrets", &self.scrub.len())
            .finish()
    }
}

impl RuntimeProcess {
    pub fn kind(&self) -> RuntimeKind {
        self.kind
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    pub fn send_line(&mut self, line: &str) -> Result<(), AgentError> {
        let kind = self.kind;
        if line.contains('\n') {
            return Err(AgentError::InvalidLine { runtime: kind, bytes: line.len(), reason: "it holds a line break; one message is one line" });
        }
        if line.len() >= self.max_line_bytes {
            return Err(AgentError::InvalidLine { runtime: kind, bytes: line.len(), reason: "it is longer than the line limit" });
        }
        if let Some(detail) = self.input_failed.lock().unwrap_or_else(PoisonError::into_inner).clone() {
            return Err(AgentError::Io { runtime: kind, action: "write a line to", detail });
        }
        let queue = self.input.as_ref().ok_or(AgentError::InputClosed { runtime: kind })?;
        let mut bytes = Vec::with_capacity(line.len().saturating_add(1));
        bytes.extend_from_slice(line.as_bytes());
        bytes.push(b'\n');
        match queue.try_send(bytes) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(mut bytes)) => {
                bytes.zeroize();
                Err(AgentError::InputBacklog { runtime: kind })
            }
            Err(TrySendError::Disconnected(mut bytes)) => {
                bytes.zeroize();
                match self.input_failed.lock().unwrap_or_else(PoisonError::into_inner).clone() {
                    Some(detail) => Err(AgentError::Io { runtime: kind, action: "write a line to", detail }),
                    None => Err(AgentError::InputClosed { runtime: kind }),
                }
            }
        }
    }

    pub fn add_input_secret(&mut self, secret: Secret) {
        if !self.scrub.iter().any(|held| held.expose() == secret.expose()) {
            self.scrub.push(secret);
        }
    }

    pub fn close_input(&mut self) {
        self.input = None;
    }

    pub fn next_event(&self, timeout: Duration) -> Option<OutputEvent> {
        match self.events.recv_timeout(timeout) {
            Ok(event) => Some(event),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(OutputEvent::End),
        }
    }

    pub fn try_next_event(&self) -> Option<OutputEvent> {
        match self.events.try_recv() {
            Ok(event) => Some(event),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(OutputEvent::End),
        }
    }

    pub fn interrupt(&mut self) -> Result<(), AgentError> {
        if self.status()?.is_some() {
            return Err(AgentError::NotRunning { runtime: self.kind });
        }
        sys::signal_process(self.child.id(), sys::Sig::Interrupt).map_err(|e| self.io("interrupt", e))
    }

    pub fn status(&mut self) -> Result<Option<Exit>, AgentError> {
        if self.exit.is_some() {
            return Ok(self.exit);
        }
        if sys::has_ended(&self.child).map_err(|e| self.io("check on", e))? { self.collect().map(Some) } else { Ok(None) }
    }

    pub fn shutdown(&mut self, grace: Duration) -> Result<Exit, AgentError> {
        if grace > MAX_GRACE {
            return Err(AgentError::InvalidLimit {
                limit: "grace period (ms)",
                value: grace.as_millis(),
                accepted: format!("0 to {}", MAX_GRACE.as_millis()),
            });
        }
        self.close_input();
        if let Some(exit) = self.exit {
            return Ok(exit);
        }
        if !self.wait_for_end(grace)? {
            if let Err(e) = sys::signal_group(self.child.id(), sys::Sig::Terminate) {
                log::warn!("{} could not be sent SIGTERM: {e}", self.kind);
            }
            self.wait_for_end(grace)?;
        }
        self.collect()
    }

    pub fn terminate(&mut self) {
        self.close_input();
        if self.exit.is_some() {
            return;
        }
        let pid = self.child.id();
        for sig in [sys::Sig::Terminate, sys::Sig::Kill] {
            let _ = sys::signal_group(pid, sig);
            let _ = sys::signal_process(pid, sig);
        }
        self.try_reap();
    }

    pub fn try_reap(&mut self) -> Option<Exit> {
        if self.exit.is_some() {
            return self.exit;
        }
        match sys::has_ended(&self.child) {
            Ok(true) => {}
            Ok(false) => return None,
            Err(e) => {
                log::warn!("{} could not be checked: {e}", self.kind);
                return None;
            }
        }
        let _ = sys::signal_group(self.child.id(), sys::Sig::Kill);
        match self.child.try_wait() {
            Ok(Some(status)) => {
                let exit = sys::exit_of(status);
                self.exit = Some(exit);
                Some(exit)
            }
            Ok(None) => None,
            Err(e) => {
                log::warn!("{} could not be collected: {e}", self.kind);
                None
            }
        }
    }

    pub fn stderr_closed(&self) -> bool {
        self.tail.lock().unwrap_or_else(PoisonError::into_inner).closed()
    }

    pub fn stderr_tail(&self) -> String {
        self.tail.lock().unwrap_or_else(PoisonError::into_inner).render(&self.scrub, usize::MAX)
    }

    pub fn redact(&self, text: String) -> String {
        crate::output::scrub(text, &self.scrub)
    }

    pub fn exit_error(&self, exit: Exit) -> AgentError {
        let stderr_tail = self.tail.lock().unwrap_or_else(PoisonError::into_inner).render(&self.scrub, crate::MAX_DETAIL_BYTES);
        match (exit.code, exit.signal) {
            (None, Some(signal)) => AgentError::Crashed { runtime: self.kind, signal, stderr_tail },
            (code, _) => AgentError::Exited { runtime: self.kind, code, stderr_tail },
        }
    }

    fn wait_for_end(&self, grace: Duration) -> Result<bool, AgentError> {
        let started = Instant::now();
        loop {
            if sys::has_ended(&self.child).map_err(|e| self.io("check on", e))? {
                return Ok(true);
            }
            if started.elapsed() >= grace {
                return Ok(false);
            }
            std::thread::sleep(POLL);
        }
    }

    fn collect(&mut self) -> Result<Exit, AgentError> {
        sys::kill_group(self.child.id());
        let status = self.child.wait().map_err(|e| self.io("collect", e))?;
        let exit = sys::exit_of(status);
        self.exit = Some(exit);
        Ok(exit)
    }

    fn io(&self, action: &'static str, e: io::Error) -> AgentError {
        AgentError::Io { runtime: self.kind, action, detail: e.to_string() }
    }
}

impl Drop for RuntimeProcess {
    fn drop(&mut self) {
        self.input = None;
        if self.exit.is_none() {
            let pid = self.child.id();
            match sys::has_ended(&self.child) {
                Ok(_) => {
                    sys::kill_group(pid);
                    let _ = self.child.wait();
                }
                Err(e) => log::warn!("{} (process {pid}) is not signalled on drop: it cannot be checked ({e})", self.kind),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_out_of_range_are_refused() {
        assert!(Limits::default().check().is_ok());
        assert!(Limits { max_line_bytes: Limits::MAX_LINE_BYTES, queued_lines: 3, stderr_tail_bytes: Limits::MAX_STDERR_TAIL_BYTES }.check().is_ok());
        assert!(Limits { max_line_bytes: 1, queued_lines: Limits::MAX_QUEUED_LINES, ..Limits::default() }.check().is_ok());
        for bad in [
            Limits { max_line_bytes: 0, ..Limits::default() },
            Limits { max_line_bytes: Limits::MAX_LINE_BYTES + 1, ..Limits::default() },
            Limits { stderr_tail_bytes: 0, ..Limits::default() },
            Limits { queued_lines: Limits::MAX_QUEUED_LINES + 1, ..Limits::default() },
            Limits { max_line_bytes: Limits::MAX_LINE_BYTES, queued_lines: 4, ..Limits::default() },
            Limits { max_line_bytes: 1024 * 1024, queued_lines: Limits::MAX_QUEUED_LINES, ..Limits::default() },
        ] {
            assert!(matches!(bad.check(), Err(AgentError::InvalidLimit { .. })), "{bad:?}");
        }
    }

    #[test]
    fn variable_names_are_checked_and_reserved_ones_refused() {
        assert!(check_name("ANTHROPIC_API_KEY").is_ok() && check_name("_X1").is_ok());
        for bad in ["", "1X", "A-B", "A=B", "A B", "É"] {
            assert!(matches!(check_name(bad), Err(AgentError::InvalidVariable { name: None, .. })), "{bad}");
        }
        for reserved in ["PATH", "HOME", "TMPDIR", "CLAUDE_CONFIG_DIR", "CODEX_HOME", "LANG", "LC_ALL"] {
            assert!(matches!(check_name(reserved), Err(AgentError::InvalidVariable { name: Some(_), .. })), "{reserved}");
        }
    }
}
