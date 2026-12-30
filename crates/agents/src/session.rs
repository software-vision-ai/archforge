use std::time::Duration;

use crate::{AgentError, Exit};

pub trait AgentSession {
    fn send(&mut self, text: &str) -> Result<(), AgentError>;

    fn stop(&mut self) -> Result<(), AgentError>;

    fn next_event(&mut self, timeout: Duration) -> Option<SessionEvent>;

    fn shutdown(&mut self, grace: Duration) -> Result<Exit, AgentError>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    Started { session_id: String, model: String, tools: Vec<String>, servers: Vec<ToolServer> },
    TextDelta { text: String },
    MessageDone { text: String },
    ToolStarted { id: String, server: Option<String>, tool: String, input: String },
    ToolFinished { id: String, tool: Option<String>, ok: bool, summary: String },
    Retrying { attempt: u32, max_attempts: Option<u32>, delay_ms: Option<u64>, kind: crate::ErrorKind },
    TurnFinished { outcome: TurnOutcome, usage: Usage },
    Ignored(Skipped),
    Ended { exit: Option<Exit>, error: Option<AgentError> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnOutcome {
    Completed,
    Stopped,
    Failed(AgentError),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cache_read_input_tokens: u64,
    pub cache_creation_input_tokens: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolServer {
    pub name: String,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Skipped {
    Empty,
    NotJson { bytes: usize },
    NotAnObject,
    Untyped,
    Unknown { kind: String },
    Malformed { kind: &'static str, reason: &'static str },
    TooLong { bytes: u64 },
    NotText { bytes: u64 },
}
