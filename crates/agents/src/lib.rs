use std::fmt;

pub mod claude;
pub mod codex;
mod discover;
mod error;
mod folder;
mod output;
mod process;
mod session;
mod sys;
mod version;

pub use discover::{Discovery, HostEnv, Runtime, Unsupported, find};
pub use error::{AgentError, ErrorKind, MAX_DETAIL_BYTES};
pub use folder::{ConversationFolder, ConversationId, MAX_CONVERSATION_ID_BYTES, Workspace};
pub use output::{Dropped, OutputEvent};
pub use process::{Exit, Limits, MAX_GRACE, RuntimeProcess, SpawnRequest, spawn};
pub use session::{AgentSession, SessionEvent, Skipped, ToolServer, TurnOutcome, Usage};
pub use version::{Fit, Version, VersionRange};

pub const PROBE_BUDGET: std::time::Duration = std::time::Duration::from_secs(5);

pub const PROBE_OUTPUT_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RuntimeKind {
    Claude,
    Codex,
}

impl RuntimeKind {
    pub const ALL: [RuntimeKind; 2] = [RuntimeKind::Claude, RuntimeKind::Codex];

    pub fn program(self) -> &'static str {
        match self {
            RuntimeKind::Claude => "claude",
            RuntimeKind::Codex => "codex",
        }
    }

    pub fn override_var(self) -> &'static str {
        match self {
            RuntimeKind::Claude => "ARCHFORGE_CLAUDE",
            RuntimeKind::Codex => "ARCHFORGE_CODEX",
        }
    }

    pub fn config_var(self) -> &'static str {
        match self {
            RuntimeKind::Claude => "CLAUDE_CONFIG_DIR",
            RuntimeKind::Codex => "CODEX_HOME",
        }
    }

    pub fn range(self) -> VersionRange {
        match self {
            RuntimeKind::Claude => VersionRange { floor: Version::new(2, 1, 286), below: Version::new(3, 0, 0), tested: Version::new(2, 1, 317) },
            RuntimeKind::Codex => VersionRange { floor: Version::new(0, 166, 0), below: Version::new(1, 0, 0), tested: Version::new(0, 166, 0) },
        }
    }
}

impl fmt::Display for RuntimeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.program())
    }
}
