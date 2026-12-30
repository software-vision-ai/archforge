use std::collections::BTreeSet;
use std::path::Path;
use std::sync::mpsc::Receiver;

use archforge_mof::Uuid;

use crate::ai_agents::Provider;
use crate::chat::FailureKind;
use crate::chat_panel::Chip;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Running,
    Completed,
    Stopped,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeState {
    Applied,
    Undone,
    Discarded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Changed,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolStatus {
    Done,
    Refused,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorRole {
    Project,
    Diagram,
    Selection,
    Read,
    Target,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anchor {
    pub element: Uuid,
    pub role: AnchorRole,
    pub metaclass: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolFacts {
    pub tool: String,
    pub command: Option<String>,
    pub detail: Option<String>,
    pub status: ToolStatus,
    pub changed_model: bool,
    pub element_count: Option<u32>,
    pub anchors: Vec<Anchor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedElement {
    pub element: Uuid,
    pub kind: ChangeKind,
    pub metaclass: String,
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Changes {
    pub changes: u32,
    pub elements: u32,
    pub changed: Vec<ChangedElement>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: Uuid,
    pub origin: String,
    pub title: String,
    pub provider: Provider,
    pub model: String,
    pub updated_at: u64,
    pub messages: u32,
    pub removed: BTreeSet<Chip>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub id: Uuid,
    pub entry: Result<Row, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredChange {
    pub changes: u32,
    pub state: ChangeState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredTurn {
    pub id: Uuid,
    pub number: u32,
    pub model: String,
    pub allow_changes: bool,
    pub outcome: Outcome,
    pub error: Option<FailureKind>,
    pub change: Option<StoredChange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoredBody {
    Question { text: String, chips: Vec<Anchor> },
    Reply { text: String, complete: bool, shortened: bool },
    Tool(ToolFacts),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredMessage {
    pub id: Uuid,
    pub turn: Uuid,
    pub body: StoredBody,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub row: Row,
    pub turns: Vec<StoredTurn>,
    pub messages: Vec<StoredMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write {
    Create { chat: Uuid, title: String, provider: Provider, model: String, skip: Vec<String>, now: u64 },
    Ask { chat: Uuid, turn: Uuid, question: Uuid, text: String, chips: Vec<Anchor>, model: String, allow_changes: bool, now: u64 },
    Rerun { turn: Uuid, model: String, allow_changes: bool, question: Option<(String, Vec<Anchor>)>, now: u64 },
    Reply { id: Uuid, turn: Uuid, text: String, complete: bool, shortened: bool, now: u64 },
    Tool { id: Uuid, turn: Uuid, facts: ToolFacts, arguments: Option<String>, result: Option<String>, error: Option<String>, now: u64 },
    End { turn: Uuid, outcome: Outcome, error: Option<FailureKind>, changes: Option<Changes>, now: u64 },
    States { moves: Vec<(Uuid, ChangeState)>, now: u64 },
    Model { chat: Uuid, model: String, now: u64 },
    Chips { chat: Uuid, removed: BTreeSet<Chip> },
    Delete { chat: Uuid },
    Restore { chat: Uuid, from: Option<String> },
}

impl Write {
    pub fn kind(&self) -> &'static str {
        match self {
            Write::Create { .. } => "create",
            Write::Ask { .. } => "ask",
            Write::Rerun { .. } => "rerun",
            Write::Reply { .. } => "reply",
            Write::Tool { .. } => "tool",
            Write::End { .. } => "end",
            Write::States { .. } => "states",
            Write::Model { .. } => "model",
            Write::Chips { .. } => "chips",
            Write::Delete { .. } => "delete",
            Write::Restore { .. } => "restore",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    Created { origin: String },
    Asked { number: u32 },
    Deleted { before: String },
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    HeldKey { provider: Option<Provider> },
    Listed,
    BranchChanged,
    ChangedOutside,
    Failed(String),
}

pub fn next_origin<'a>(kept: impl Iterator<Item = &'a str>, skip: &[String]) -> String {
    let number = |o: &str| o.strip_prefix("Chat ").and_then(|n| n.parse::<u32>().ok());
    let highest = kept.filter_map(number).chain(skip.iter().filter_map(|o| number(o))).max().unwrap_or(0);
    format!("Chat {}", highest.saturating_add(1))
}

pub trait ChatStore: Send + Sync {
    fn list(&self, project: &Path) -> Receiver<Result<Vec<Listed>, String>>;
    fn load(&self, project: &Path, chat: Uuid) -> Receiver<Result<Stored, String>>;
    fn write(&self, project: &Path, write: Write) -> Receiver<Result<Answer, Refusal>>;
}

#[cfg(any(test, feature = "testing"))]
pub mod fake {
    use std::sync::Mutex;

    use super::*;

    #[derive(Debug, Clone)]
    pub struct Kept {
        pub row: Row,
        pub turns: Vec<StoredTurn>,
        pub messages: Vec<StoredMessage>,
        pub calls: Vec<(Uuid, Option<String>, Option<String>)>,
        pub ends: Vec<(Uuid, Option<Changes>)>,
    }

    #[derive(Default)]
    pub struct Memory {
        pub chats: Mutex<Vec<Kept>>,
        pub keys: Vec<(Provider, String)>,
        pub refuse: Mutex<Option<String>>,
        pub outside: std::sync::atomic::AtomicBool,
        pub log: Mutex<Vec<&'static str>>,
        pub projects: Mutex<Vec<std::path::PathBuf>>,
        pub unreadable: Mutex<Option<String>>,
        pub deleted: Mutex<Vec<(String, Kept)>>,
        pub hold: std::sync::atomic::AtomicBool,
        pub held: Mutex<Vec<(Write, std::sync::mpsc::Sender<Result<Answer, Refusal>>)>>,
    }

    fn answered<T: Send + 'static>(value: T) -> Receiver<T> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(value);
        rx
    }

    fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    impl Memory {
        pub fn kept(&self, chat: Uuid) -> Option<Kept> {
            lock(&self.chats).iter().find(|c| c.row.id == chat).cloned()
        }

        pub fn hold(&self, kept: Kept) {
            lock(&self.chats).push(kept);
        }

        pub fn release(&self) {
            self.hold.store(false, std::sync::atomic::Ordering::SeqCst);
            let held = std::mem::take(&mut *lock(&self.held));
            for (write, tx) in held {
                let mut chats = lock(&self.chats);
                let _ = tx.send(self.apply(&mut chats, write));
            }
        }

        fn held_key(&self, text: &str) -> Option<Provider> {
            self.keys.iter().find(|(_, k)| !k.is_empty() && text.contains(k.as_str())).map(|(p, _)| *p)
        }

        fn apply(&self, chats: &mut Vec<Kept>, write: Write) -> Result<Answer, Refusal> {
            let failed = |why: &str| Refusal::Failed(why.to_string());
            let turn_of = |chats: &mut Vec<Kept>, turn: Uuid| -> Option<(usize, usize)> {
                chats.iter().enumerate().find_map(|(c, k)| k.turns.iter().position(|t| t.id == turn).map(|t| (c, t)))
            };
            match write {
                Write::Create { chat, title, provider, model, skip, now } => {
                    if let Some(p) = self.held_key(&title) {
                        return Err(Refusal::HeldKey { provider: Some(p) });
                    }
                    let origin = crate::chat_store::next_origin(chats.iter().map(|c| c.row.origin.as_str()), &skip);
                    let title: String =
                        title.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().trim().chars().take(200).collect();
                    let row =
                        Row { id: chat, origin: origin.clone(), title, provider, model, updated_at: now, messages: 0, removed: BTreeSet::new() };
                    chats.insert(0, Kept { row, turns: Vec::new(), messages: Vec::new(), calls: Vec::new(), ends: Vec::new() });
                    Ok(Answer::Created { origin })
                }
                Write::Ask { chat, turn, question, text, chips, model, allow_changes, now } => {
                    if text.len() > crate::chat_panel::QUESTION_BYTES {
                        return Err(failed("a question is longer than 64 KiB"));
                    }
                    if let Some(p) = self.held_key(&text) {
                        return Err(Refusal::HeldKey { provider: Some(p) });
                    }
                    let kept = chats.iter_mut().find(|c| c.row.id == chat).ok_or_else(|| failed("no such conversation"))?;
                    if kept.turns.iter().any(|t| t.outcome == Outcome::Running) {
                        return Err(failed("another turn of this conversation is still running"));
                    }
                    let number = u32::try_from(kept.turns.len()).unwrap_or(u32::MAX).saturating_add(1);
                    kept.turns.push(StoredTurn { id: turn, number, model, allow_changes, outcome: Outcome::Running, error: None, change: None });
                    kept.messages.push(StoredMessage { id: question, turn, body: StoredBody::Question { text, chips } });
                    kept.row.updated_at = now;
                    kept.row.messages = kept.row.messages.saturating_add(1);
                    Ok(Answer::Asked { number })
                }
                Write::Rerun { turn, model, allow_changes, question, now } => {
                    if let Some((text, _)) = &question {
                        if text.len() > crate::chat_panel::QUESTION_BYTES {
                            return Err(failed("a question is longer than 64 KiB"));
                        }
                        if let Some(p) = self.held_key(text) {
                            return Err(Refusal::HeldKey { provider: Some(p) });
                        }
                    }
                    let (c, t) = turn_of(chats, turn).ok_or_else(|| failed("no such turn"))?;
                    let kept = &mut chats[c];
                    let last = kept.turns.len() == t + 1;
                    let row = &mut kept.turns[t];
                    if row.outcome != Outcome::Failed || !last || row.change.is_some() {
                        return Err(failed("only the last failed turn that changed nothing runs again"));
                    }
                    row.outcome = Outcome::Running;
                    row.error = None;
                    row.model = model;
                    row.allow_changes = allow_changes;
                    if let Some((text, chips)) = question
                        && let Some(m) = kept.messages.iter_mut().find(|m| m.turn == turn && matches!(m.body, StoredBody::Question { .. }))
                    {
                        m.body = StoredBody::Question { text, chips };
                    }
                    kept.row.updated_at = now;
                    Ok(Answer::Done)
                }
                Write::Reply { id, turn, text, complete, shortened: cut_before, now } => {
                    let (c, t) = turn_of(chats, turn).ok_or_else(|| failed("no such turn"))?;
                    if chats[c].turns[t].outcome != Outcome::Running {
                        return Err(failed("the turn has ended"));
                    }
                    let shortened = cut_before || text.len() > crate::chat_panel::REPLY_BYTES;
                    let text = crate::chat_panel::cut(&text, crate::chat_panel::REPLY_BYTES).to_string();
                    chats[c].messages.push(StoredMessage { id, turn, body: StoredBody::Reply { text, complete, shortened } });
                    chats[c].row.messages = chats[c].row.messages.saturating_add(1);
                    chats[c].row.updated_at = now;
                    Ok(Answer::Done)
                }
                Write::Tool { id, turn, facts, arguments, result, error: _, now } => {
                    let (c, t) = turn_of(chats, turn).ok_or_else(|| failed("no such turn"))?;
                    if chats[c].turns[t].outcome != Outcome::Running {
                        return Err(failed("the turn has ended"));
                    }
                    chats[c].messages.push(StoredMessage { id, turn, body: StoredBody::Tool(facts) });
                    chats[c].calls.push((id, arguments, result));
                    chats[c].row.updated_at = now;
                    Ok(Answer::Done)
                }
                Write::End { turn, outcome, error, changes, now } => {
                    let (c, t) = turn_of(chats, turn).ok_or_else(|| failed("no such turn"))?;
                    let row = &mut chats[c].turns[t];
                    if row.outcome != Outcome::Running {
                        return Err(failed("the turn has ended"));
                    }
                    if (outcome == Outcome::Failed) != error.is_some() {
                        return Err(failed("a failed turn names why, and only a failed one"));
                    }
                    row.outcome = outcome;
                    row.error = error;
                    row.change = changes.as_ref().map(|c| StoredChange { changes: c.changes, state: ChangeState::Applied });
                    chats[c].ends.push((turn, changes));
                    chats[c].row.updated_at = now;
                    Ok(Answer::Done)
                }
                Write::States { moves, now: _ } => {
                    for (turn, state) in moves {
                        let (c, t) = turn_of(chats, turn).ok_or_else(|| failed("no such turn"))?;
                        let change = chats[c].turns[t].change.as_mut().ok_or_else(|| failed("the turn changed nothing"))?;
                        change.state = state;
                    }
                    Ok(Answer::Done)
                }
                Write::Model { chat, model, now } => {
                    let kept = chats.iter_mut().find(|c| c.row.id == chat).ok_or_else(|| failed("no such conversation"))?;
                    kept.row.model = model;
                    kept.row.updated_at = now;
                    Ok(Answer::Done)
                }
                Write::Chips { chat, removed } => {
                    let kept = chats.iter_mut().find(|c| c.row.id == chat).ok_or_else(|| failed("no such conversation"))?;
                    kept.row.removed = removed;
                    Ok(Answer::Done)
                }
                Write::Delete { chat } => {
                    let at = chats.iter().position(|c| c.row.id == chat).ok_or_else(|| failed("no such conversation"))?;
                    let mut deleted = lock(&self.deleted);
                    let before = format!("{:032}", deleted.len().saturating_add(1));
                    deleted.push((before.clone(), chats.remove(at)));
                    Ok(Answer::Deleted { before })
                }
                Write::Restore { chat, from } => {
                    if chats.iter().any(|c| c.row.id == chat) {
                        return Err(Refusal::Listed);
                    }
                    let deleted = lock(&self.deleted);
                    let kept = deleted
                        .iter()
                        .rev()
                        .find(|(at, k)| from.as_ref().is_none_or(|f| f == at) && k.row.id == chat)
                        .map(|(_, k)| k.clone())
                        .ok_or_else(|| failed("that commit does not hold it"))?;
                    if chats.iter().any(|c| c.row.origin == kept.row.origin) {
                        return Err(failed("another conversation has its label now"));
                    }
                    chats.push(kept);
                    Ok(Answer::Done)
                }
            }
        }
    }

    impl ChatStore for Memory {
        fn list(&self, _project: &Path) -> Receiver<Result<Vec<Listed>, String>> {
            if let Some(why) = lock(&self.unreadable).clone() {
                return answered(Err(why));
            }
            let mut rows: Vec<Row> = lock(&self.chats).iter().map(|c| c.row.clone()).collect();
            rows.sort_by_key(|r| std::cmp::Reverse(r.updated_at));
            answered(Ok(rows.into_iter().map(|r| Listed { id: r.id, entry: Ok(r) }).collect()))
        }

        fn load(&self, _project: &Path, chat: Uuid) -> Receiver<Result<Stored, String>> {
            answered(
                self.kept(chat)
                    .map(|k| Stored { row: k.row, turns: k.turns, messages: k.messages })
                    .ok_or_else(|| format!("no conversation {chat} is in the project")),
            )
        }

        fn write(&self, project: &Path, write: Write) -> Receiver<Result<Answer, Refusal>> {
            lock(&self.log).push(write.kind());
            lock(&self.projects).push(project.to_path_buf());
            if let Some(why) = lock(&self.refuse).clone() {
                return answered(Err(Refusal::Failed(why)));
            }
            let asks = matches!(write, Write::Create { .. } | Write::Ask { .. } | Write::Rerun { .. });
            if asks && self.outside.load(std::sync::atomic::Ordering::SeqCst) {
                return answered(Err(Refusal::ChangedOutside));
            }
            if self.hold.load(std::sync::atomic::Ordering::SeqCst) {
                let (tx, rx) = std::sync::mpsc::channel();
                lock(&self.held).push((write, tx));
                return rx;
            }
            let mut chats = lock(&self.chats);
            answered(self.apply(&mut chats, write))
        }
    }
}
