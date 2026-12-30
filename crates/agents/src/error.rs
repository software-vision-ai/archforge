use std::fmt;
use std::path::PathBuf;

use crate::{RuntimeKind, Version};

pub const MAX_DETAIL_BYTES: usize = 4 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorKind {
    MissingRuntime,
    InvalidCredential,
    SignInExpired,
    RateLimited,
    Network,
    ModelUnavailable,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentError {
    NotAvailable,
    Missing { runtime: RuntimeKind, looked: String },
    TooOld { runtime: RuntimeKind, path: PathBuf, found: Version, floor: Version },
    Unsupported { runtime: RuntimeKind, path: PathBuf, reason: String },
    InvalidVariable { name: Option<String>, bytes: usize, reason: String },
    SecretExposed { variable: String, place: &'static str },
    InvalidLimit { limit: &'static str, value: u128, accepted: String },
    InvalidConversationId { bytes: usize, reason: String },
    Folder { path: PathBuf, problem: String },
    Spawn { runtime: RuntimeKind, path: PathBuf, detail: String, not_found: bool },
    Exited { runtime: RuntimeKind, code: Option<i32>, stderr_tail: String },
    Crashed { runtime: RuntimeKind, signal: i32, stderr_tail: String },
    NotRunning { runtime: RuntimeKind },
    InputClosed { runtime: RuntimeKind },
    InvalidLine { runtime: RuntimeKind, bytes: usize, reason: &'static str },
    InputBacklog { runtime: RuntimeKind },
    Io { runtime: RuntimeKind, action: &'static str, detail: String },
    InvalidSetting { setting: &'static str, bytes: usize, reason: String },
    TurnRunning { runtime: RuntimeKind },
    Reported { kind: ErrorKind, detail: String },
    Refused { runtime: RuntimeKind, request: &'static str, code: i64, message: String, unknown_method: bool },
    TimedOut { runtime: RuntimeKind, request: &'static str, after_ms: u128 },
    Unreadable { runtime: RuntimeKind, request: &'static str, reason: String },
}

impl AgentError {
    pub fn kind(&self) -> ErrorKind {
        match self {
            AgentError::NotAvailable | AgentError::Missing { .. } | AgentError::TooOld { .. } | AgentError::Unsupported { .. } => {
                ErrorKind::MissingRuntime
            }
            AgentError::Spawn { not_found: true, .. } | AgentError::Refused { unknown_method: true, .. } => ErrorKind::MissingRuntime,
            AgentError::Reported { kind, .. } => *kind,
            AgentError::InvalidVariable { .. }
            | AgentError::SecretExposed { .. }
            | AgentError::InvalidLimit { .. }
            | AgentError::InvalidConversationId { .. }
            | AgentError::Folder { .. }
            | AgentError::Spawn { not_found: false, .. }
            | AgentError::Exited { .. }
            | AgentError::Crashed { .. }
            | AgentError::NotRunning { .. }
            | AgentError::InputClosed { .. }
            | AgentError::InvalidLine { .. }
            | AgentError::InputBacklog { .. }
            | AgentError::InvalidSetting { .. }
            | AgentError::TurnRunning { .. }
            | AgentError::Refused { unknown_method: false, .. }
            | AgentError::TimedOut { .. }
            | AgentError::Unreadable { .. }
            | AgentError::Io { .. } => ErrorKind::Other,
        }
    }

    pub fn reported(kind: ErrorKind, detail: &str) -> AgentError {
        AgentError::Reported { kind, detail: capped(detail.to_owned()) }
    }
}

impl fmt::Display for AgentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AgentError::NotAvailable => f.write_str("agent runtimes are not available on this system yet"),
            AgentError::Missing { runtime, looked } => write!(f, "{runtime} was not found: {looked}"),
            AgentError::TooOld { runtime, path, found, floor } => {
                write!(f, "{runtime} at {} is version {found}, older than {floor}, the oldest Archforge works with; update it", path.display())
            }
            AgentError::Unsupported { runtime, path, reason } => write!(f, "{runtime} at {} cannot be used: {reason}", path.display()),
            AgentError::InvalidVariable { name: Some(name), reason, .. } => write!(f, "the environment variable {name} was refused: {reason}"),
            AgentError::InvalidVariable { name: None, bytes, reason } => {
                write!(f, "an environment variable name of {bytes} bytes was refused: {reason}")
            }
            AgentError::SecretExposed { variable, place } => {
                write!(
                    f,
                    "the value of the secret variable {variable} appears in the {place}; a secret reaches a runtime only through its own variable"
                )
            }
            AgentError::InvalidLimit { limit, value, accepted } => write!(f, "{limit} of {value} is refused; accepted: {accepted}"),
            AgentError::InvalidConversationId { bytes, reason } => {
                write!(
                    f,
                    "a conversation id of {bytes} bytes was refused because {reason}; an id is 1 to {} lowercase letters, digits and hyphens, starting with a letter or digit",
                    crate::MAX_CONVERSATION_ID_BYTES
                )
            }
            AgentError::Folder { path, problem } => write!(f, "the private folder {} {problem}", path.display()),
            AgentError::Spawn { runtime, path, detail, .. } => write!(f, "{runtime} at {} could not be started: {detail}", path.display()),
            AgentError::Exited { runtime, code: Some(code), stderr_tail } => write!(f, "{runtime} ended with exit code {code}{}", tail(stderr_tail)),
            AgentError::Exited { runtime, code: None, stderr_tail } => write!(f, "{runtime} ended with an unknown status{}", tail(stderr_tail)),
            AgentError::Crashed { runtime, signal, stderr_tail } => write!(f, "{runtime} was ended by signal {signal}{}", tail(stderr_tail)),
            AgentError::NotRunning { runtime } => write!(f, "{runtime} has already ended"),
            AgentError::InputClosed { runtime } => write!(f, "the input of {runtime} is closed"),
            AgentError::InvalidLine { runtime, bytes, reason } => write!(f, "a line of {bytes} bytes for {runtime} was refused: {reason}"),
            AgentError::InputBacklog { runtime } => write!(f, "{runtime} is not reading its input; the line was not queued"),
            AgentError::Io { runtime, action, detail } => write!(f, "could not {action} {runtime}: {detail}"),
            AgentError::InvalidSetting { setting, bytes, reason } => write!(f, "the {setting} of {bytes} bytes was refused: {reason}"),
            AgentError::TurnRunning { runtime } => write!(f, "{runtime} is still answering; stop the turn or wait for its end before sending"),
            AgentError::Reported { detail, .. } => f.write_str(detail),
            AgentError::Refused { runtime, request, message, unknown_method: true, .. } => {
                write!(f, "{runtime} does not know the request {request}, so it is too old for Archforge; update it ({message})")
            }
            AgentError::Refused { runtime, request, code, message, unknown_method: false } => {
                write!(f, "{runtime} refused {request} (error {code}): {message}")
            }
            AgentError::TimedOut { runtime, request, after_ms } => write!(f, "{runtime} did not answer {request} within {after_ms} ms"),
            AgentError::Unreadable { runtime, request, reason } => write!(f, "the answer of {runtime} to {request} could not be read: {reason}"),
        }
    }
}

impl std::error::Error for AgentError {}

fn tail(text: &str) -> String {
    if text.trim().is_empty() { String::new() } else { format!("; its last output: {}", text.trim()) }
}

pub(crate) fn capped(text: String) -> String {
    capped_to(text, MAX_DETAIL_BYTES)
}

pub(crate) fn capped_to(mut text: String, max: usize) -> String {
    if text.len() > max {
        let mut end = max;
        while !text.is_char_boundary(end) {
            end = end.saturating_sub(1);
        }
        text.truncate(end);
        text.push('…');
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_failures_map_to_neutral_categories() {
        let path = PathBuf::from("/x/claude");
        let runtime = RuntimeKind::Claude;
        assert_eq!(AgentError::NotAvailable.kind(), ErrorKind::MissingRuntime);
        assert_eq!(AgentError::Missing { runtime, looked: "nowhere".into() }.kind(), ErrorKind::MissingRuntime);
        let v = Version::new(1, 0, 0);
        assert_eq!(AgentError::TooOld { runtime, path: path.clone(), found: v, floor: v }.kind(), ErrorKind::MissingRuntime);
        assert_eq!(AgentError::Unsupported { runtime, path: path.clone(), reason: "x".into() }.kind(), ErrorKind::MissingRuntime);
        assert_eq!(AgentError::Spawn { runtime, path: path.clone(), detail: "gone".into(), not_found: true }.kind(), ErrorKind::MissingRuntime);
        assert_eq!(AgentError::Spawn { runtime, path, detail: "busy".into(), not_found: false }.kind(), ErrorKind::Other);
        assert_eq!(AgentError::Exited { runtime, code: Some(1), stderr_tail: String::new() }.kind(), ErrorKind::Other);
        assert_eq!(AgentError::Crashed { runtime, signal: 9, stderr_tail: String::new() }.kind(), ErrorKind::Other);
        assert_eq!(AgentError::reported(ErrorKind::RateLimited, "slow down").kind(), ErrorKind::RateLimited);
    }

    #[test]
    fn a_reported_detail_is_capped() {
        let long = "é".repeat(MAX_DETAIL_BYTES);
        let AgentError::Reported { detail, .. } = AgentError::reported(ErrorKind::Other, &long) else { panic!("not reported") };
        assert!(detail.len() <= MAX_DETAIL_BYTES + '…'.len_utf8() && detail.ends_with('…'));
    }
}
