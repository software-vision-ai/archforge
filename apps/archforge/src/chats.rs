use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use archforge_mof::Uuid;
use archforge_project as project;
use archforge_secrets::{Deleted, Secret, SecretError, SecretName, SecretStore};
use archforge_ui_egui::ai_agents::Provider;
use archforge_ui_egui::chat::FailureKind;
use archforge_ui_egui::chat_panel::Chip;
use archforge_ui_egui::chat_store::{
    Anchor, AnchorRole, Answer, ChangeKind, ChangeState, ChatStore, Listed, Outcome, Refusal, Row, Stored, StoredBody, StoredChange, StoredMessage,
    StoredTurn, ToolFacts, ToolStatus, Write,
};

pub struct Chats {
    projects: Arc<crate::projects::Projects>,
    agents: Arc<crate::agents::Agents>,
    deleted: Before,
}

type Before = Arc<std::sync::Mutex<std::collections::HashMap<(PathBuf, Uuid), String>>>;

impl Chats {
    pub fn new(projects: Arc<crate::projects::Projects>, agents: Arc<crate::agents::Agents>) -> Chats {
        Chats { projects, agents, deleted: Before::default() }
    }
}

struct Checked;

impl SecretStore for Checked {
    fn get(&self, name: &SecretName) -> Result<Secret, SecretError> {
        Err(SecretError::NotFound { name: name.as_str().to_string() })
    }
    fn set(&self, _name: &SecretName, _secret: &Secret) -> Result<(), SecretError> {
        Err(SecretError::NoSecureStore { reason: "the chat writer keeps no keys".into() })
    }
    fn delete(&self, _name: &SecretName) -> Result<Deleted, SecretError> {
        Ok(Deleted::WasAbsent)
    }
}

fn stamp(secs: u64) -> String {
    project::timestamp(secs)
}

pub fn seconds(text: &str) -> Option<u64> {
    let b = text.as_bytes();
    if b.len() != 20 || b.get(4) != Some(&b'-') || b.get(7) != Some(&b'-') || b.get(10) != Some(&b'T') || b.get(19) != Some(&b'Z') {
        return None;
    }
    let num = |from: usize, to: usize| -> Option<i64> { text.get(from..to).filter(|s| s.bytes().all(|c| c.is_ascii_digit()))?.parse().ok() };
    let (y, m, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hh, mm, ss) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let month_days = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=12).contains(&m) || !(1..=month_days).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    u64::try_from(days * 86_400 + hh * 3_600 + mm * 60 + ss).ok()
}

fn provider_to(p: Provider) -> project::Provider {
    match p {
        Provider::Claude => project::Provider::Claude,
        Provider::Codex => project::Provider::Codex,
    }
}

fn provider_from(p: project::Provider) -> Provider {
    match p {
        project::Provider::Claude => Provider::Claude,
        project::Provider::Codex => Provider::Codex,
    }
}

fn provider_of_key(name: &str) -> Option<Provider> {
    if name == SecretName::ANTHROPIC_API_KEY.as_str() {
        Some(Provider::Claude)
    } else if name == SecretName::OPENAI_API_KEY.as_str() {
        Some(Provider::Codex)
    } else {
        None
    }
}

fn error_to(kind: FailureKind) -> project::TurnError {
    match kind {
        FailureKind::MissingRuntime => project::TurnError::MissingRuntime,
        FailureKind::NoCredential | FailureKind::InvalidCredential => project::TurnError::InvalidCredential,
        FailureKind::SignInExpired => project::TurnError::SignInExpired,
        FailureKind::RateLimited => project::TurnError::RateLimited,
        FailureKind::Network => project::TurnError::Network,
        FailureKind::ModelUnavailable => project::TurnError::ModelUnavailable,
        FailureKind::Other => project::TurnError::Other,
    }
}

fn error_from(e: project::TurnError) -> FailureKind {
    match e {
        project::TurnError::MissingRuntime => FailureKind::MissingRuntime,
        project::TurnError::InvalidCredential => FailureKind::InvalidCredential,
        project::TurnError::SignInExpired => FailureKind::SignInExpired,
        project::TurnError::RateLimited => FailureKind::RateLimited,
        project::TurnError::Network => FailureKind::Network,
        project::TurnError::ModelUnavailable => FailureKind::ModelUnavailable,
        project::TurnError::Other => FailureKind::Other,
    }
}

fn outcome_to(o: Outcome) -> project::TurnOutcome {
    match o {
        Outcome::Running => project::TurnOutcome::Running,
        Outcome::Completed => project::TurnOutcome::Completed,
        Outcome::Stopped => project::TurnOutcome::Stopped,
        Outcome::Failed => project::TurnOutcome::Failed,
        Outcome::Interrupted => project::TurnOutcome::Interrupted,
    }
}

fn outcome_from(o: project::TurnOutcome) -> Outcome {
    match o {
        project::TurnOutcome::Running => Outcome::Running,
        project::TurnOutcome::Completed => Outcome::Completed,
        project::TurnOutcome::Stopped => Outcome::Stopped,
        project::TurnOutcome::Failed => Outcome::Failed,
        project::TurnOutcome::Interrupted => Outcome::Interrupted,
    }
}

fn state_to(s: ChangeState) -> project::ChangeState {
    match s {
        ChangeState::Applied => project::ChangeState::Applied,
        ChangeState::Undone => project::ChangeState::Undone,
        ChangeState::Discarded => project::ChangeState::Discarded,
    }
}

fn state_from(s: project::ChangeState) -> ChangeState {
    match s {
        project::ChangeState::Applied => ChangeState::Applied,
        project::ChangeState::Undone => ChangeState::Undone,
        project::ChangeState::Discarded => ChangeState::Discarded,
    }
}

fn role_to(r: AnchorRole) -> project::AnchorRole {
    match r {
        AnchorRole::Project => project::AnchorRole::Project,
        AnchorRole::Diagram => project::AnchorRole::Diagram,
        AnchorRole::Selection => project::AnchorRole::Selection,
        AnchorRole::Read => project::AnchorRole::Read,
        AnchorRole::Target => project::AnchorRole::Target,
    }
}

fn role_from(r: project::AnchorRole) -> AnchorRole {
    match r {
        project::AnchorRole::Project => AnchorRole::Project,
        project::AnchorRole::Diagram => AnchorRole::Diagram,
        project::AnchorRole::Selection => AnchorRole::Selection,
        project::AnchorRole::Read => AnchorRole::Read,
        project::AnchorRole::Target => AnchorRole::Target,
    }
}

fn anchors_to(given: &[Anchor]) -> Vec<project::NewAnchor> {
    given
        .iter()
        .map(|a| project::NewAnchor { element: a.element, role: role_to(a.role), metaclass: a.metaclass.clone(), name: a.name.clone() })
        .collect()
}

fn status_to(s: ToolStatus) -> project::ToolStatus {
    match s {
        ToolStatus::Done => project::ToolStatus::Done,
        ToolStatus::Refused => project::ToolStatus::Refused,
        ToolStatus::Failed => project::ToolStatus::Failed,
    }
}

fn status_from(s: project::ToolStatus) -> ToolStatus {
    match s {
        project::ToolStatus::Done => ToolStatus::Done,
        project::ToolStatus::Refused | project::ToolStatus::Denied => ToolStatus::Refused,
        project::ToolStatus::Failed | project::ToolStatus::Running => ToolStatus::Failed,
    }
}

fn kind_to(k: ChangeKind) -> project::ChangeKind {
    match k {
        ChangeKind::Added => project::ChangeKind::Added,
        ChangeKind::Changed => project::ChangeKind::Changed,
        ChangeKind::Removed => project::ChangeKind::Removed,
    }
}

fn refused(e: project::Error) -> Refusal {
    match e {
        project::Error::HeldKey { name } => Refusal::HeldKey { provider: provider_of_key(&name) },
        project::Error::ChatListed { .. } => Refusal::Listed,
        project::Error::ChangedOutside => Refusal::ChangedOutside,
        project::Error::ChatNotDeleted { why, .. } | project::Error::ChatNotRestored { why, .. } => Refusal::Failed(why),
        e => Refusal::Failed(e.to_string()),
    }
}

const ORIGIN_TRIES: u32 = 16;

fn next_origin(listed: &[project::Listed], skip: &[String]) -> String {
    archforge_ui_egui::chat_store::next_origin(listed.iter().filter_map(|l| l.entry.as_ref().ok()).map(|s| s.chat.origin.as_str()), skip)
}

fn apply(p: &project::Project, write: Write, created_by: &str, deleted: &Before) -> Result<Answer, Refusal> {
    match write {
        Write::Create { chat, title, provider, model, skip, now } => {
            let first = next_origin(&p.list_chats().map_err(refused)?, &skip);
            let n: u32 = first.strip_prefix("Chat ").and_then(|n| n.parse().ok()).unwrap_or(1);
            let mut last = None;
            for k in 0..ORIGIN_TRIES {
                let origin = format!("Chat {}", n.saturating_add(k));
                let new = project::NewChat {
                    id: chat,
                    origin: origin.clone(),
                    title: title.clone(),
                    provider: provider_to(provider),
                    model: model.clone(),
                    created_by: created_by.to_string(),
                    now: stamp(now),
                };
                match p.create_chat(&new, &Checked) {
                    Ok(()) => return Ok(Answer::Created { origin }),
                    Err(project::Error::ChatValue { what: "the conversation's origin", why }) => last = Some(why),
                    Err(e) => return Err(refused(e)),
                }
            }
            Err(Refusal::Failed(last.unwrap_or_default()))
        }
        Write::Ask { chat, turn, question, text, chips, model, allow_changes, now } => {
            let turn = project::NewTurn { id: turn, chat, model, allow_changes, now: stamp(now) };
            let question = project::NewQuestion { id: question, body: text, anchors: anchors_to(&chips) };
            let number = p.start_turn(&turn, &question, &Checked).map_err(refused)?;
            Ok(Answer::Asked { number })
        }
        Write::Rerun { turn, model, allow_changes, question, now } => {
            let rerun = project::Rerun { turn, model, allow_changes, question: question.map(|(q, chips)| (q, anchors_to(&chips))), now: stamp(now) };
            p.rerun_turn(&rerun, &Checked).map_err(refused)?;
            Ok(Answer::Done)
        }
        Write::Reply { id, turn, text, complete, shortened, now } => {
            p.append_reply(&project::NewReply { id, turn, body: text, complete, shortened, now: stamp(now) }).map_err(refused)?;
            Ok(Answer::Done)
        }
        Write::Tool { id, turn, facts, arguments, result, error, now } => {
            let call = project::NewToolCall {
                id,
                turn,
                tool: facts.tool,
                command: facts.command,
                detail: facts.detail,
                status: status_to(facts.status),
                changed_model: facts.changed_model,
                element_count: facts.element_count,
                arguments,
                result,
                error,
                anchors: anchors_to(&facts.anchors),
                now: stamp(now),
            };
            p.append_tool_call(&call).map_err(refused)?;
            Ok(Answer::Done)
        }
        Write::End { turn, outcome, error, changes, now } => {
            let changes = changes.map(|c| project::TurnChanges {
                changes: c.changes,
                elements: c.elements,
                changed: c
                    .changed
                    .into_iter()
                    .map(|e| project::ChangedElement { element: e.element, kind: kind_to(e.kind), metaclass: e.metaclass, name: e.name })
                    .collect(),
            });
            let end = project::TurnEnd { turn, outcome: outcome_to(outcome), error: error.map(error_to), now: stamp(now), changes };
            p.end_turn(&end).map_err(refused)?;
            Ok(Answer::Done)
        }
        Write::States { moves, now } => {
            let moves: Vec<(Uuid, project::ChangeState)> = moves.into_iter().map(|(t, s)| (t, state_to(s))).collect();
            p.set_change_states(&moves, &stamp(now)).map_err(refused)?;
            Ok(Answer::Done)
        }
        Write::Model { chat, model, now } => {
            p.set_chat_model(chat, &model, &stamp(now)).map_err(refused)?;
            Ok(Answer::Done)
        }
        Write::Chips { chat, removed } => {
            let roles: BTreeSet<project::AnchorRole> = removed.into_iter().map(chip_to).collect();
            p.set_removed_chips(chat, &roles).map_err(refused)?;
            Ok(Answer::Done)
        }
        Write::Delete { chat } => {
            deleted.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&(p.path().to_path_buf(), chat));
            let done = p.delete_chat(chat).inspect_err(|e| log::warn!("the conversation {chat} was not deleted: {e}")).map_err(refused)?;
            log::info!("the conversation {chat} ({}) was deleted after commit {}", done.origin, done.before);
            deleted.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert((p.path().to_path_buf(), chat), done.before.clone());
            Ok(Answer::Deleted { before: done.before })
        }
        Write::Restore { chat, from } => {
            let remembered = deleted.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(&(p.path().to_path_buf(), chat)).cloned();
            let Some(from) = from.or(remembered) else {
                let listed = p.list_chats().is_ok_and(|l| l.iter().any(|c| c.id == chat));
                log::warn!("the conversation {chat} was not brought back: no deletion of it was asked here");
                return Err(if listed { Refusal::Listed } else { Refusal::Failed("no deletion of it was asked in this project".into()) });
            };
            let origin =
                p.restore_chat(chat, &from).inspect_err(|e| log::warn!("the conversation {chat} was not brought back: {e}")).map_err(refused)?;
            log::info!("the conversation {chat} ({origin}) was brought back from commit {from}");
            deleted.lock().unwrap_or_else(std::sync::PoisonError::into_inner).remove(&(p.path().to_path_buf(), chat));
            Ok(Answer::Done)
        }
    }
}

fn row(chat: project::Chat, messages: u32) -> Result<Row, String> {
    let updated_at = seconds(&chat.updated_at).ok_or_else(|| format!("its last activity {:?} is not a time", chat.updated_at))?;
    let removed = chat.removed_chips.iter().map(|r| chip_from(*r)).collect::<Result<BTreeSet<Chip>, String>>()?;
    Ok(Row {
        id: chat.id,
        origin: chat.origin,
        title: chat.title,
        provider: provider_from(chat.provider),
        model: chat.model,
        updated_at,
        messages,
        removed,
    })
}

fn chip_to(chip: Chip) -> project::AnchorRole {
    match chip {
        Chip::Project => project::AnchorRole::Project,
        Chip::Diagram => project::AnchorRole::Diagram,
        Chip::Selection => project::AnchorRole::Selection,
    }
}

fn chip_from(role: project::AnchorRole) -> Result<Chip, String> {
    match role {
        project::AnchorRole::Project => Ok(Chip::Project),
        project::AnchorRole::Diagram => Ok(Chip::Diagram),
        project::AnchorRole::Selection => Ok(Chip::Selection),
        other => Err(format!("its chips removed name {:?}, which is not a chip", other.code())),
    }
}

fn stored(c: project::Conversation) -> Result<Stored, String> {
    let questions = u32::try_from(c.messages.iter().filter(|m| matches!(m.message.role, project::Role::User | project::Role::Assistant)).count())
        .unwrap_or(u32::MAX);
    let turns = c
        .turns
        .into_iter()
        .map(|t| StoredTurn {
            id: t.turn.id,
            number: t.turn.number,
            model: t.turn.model,
            allow_changes: t.turn.allow_changes,
            outcome: outcome_from(t.turn.outcome),
            error: t.turn.error.map(error_from),
            change: t.change.map(|c| StoredChange { changes: c.changes, state: state_from(c.state) }),
        })
        .collect();
    let mut messages = Vec::new();
    for m in c.messages {
        let body = match m.message.role {
            project::Role::User => StoredBody::Question {
                text: m.message.body.unwrap_or_default(),
                chips: m
                    .anchors
                    .iter()
                    .map(|a| Anchor { element: a.element, role: role_from(a.role), metaclass: a.metaclass.clone(), name: a.name.clone() })
                    .collect(),
            },
            project::Role::Assistant => {
                StoredBody::Reply { text: m.message.body.unwrap_or_default(), complete: m.message.complete, shortened: m.message.shortened }
            }
            project::Role::Tool => {
                let Some(t) = m.tool else { return Err(format!("the tool row {} has no details", m.message.id)) };
                let anchors = m
                    .anchors
                    .into_iter()
                    .map(|a| Anchor { element: a.element, role: role_from(a.role), metaclass: a.metaclass, name: a.name })
                    .collect();
                StoredBody::Tool(ToolFacts {
                    tool: t.tool,
                    command: t.command,
                    detail: t.detail,
                    status: status_from(t.status),
                    changed_model: t.changed_model,
                    element_count: t.element_count,
                    anchors,
                })
            }
        };
        messages.push(StoredMessage { id: m.message.id, turn: m.message.turn, body });
    }
    Ok(Stored { row: row(c.chat, questions)?, turns, messages })
}

fn typed(write: &Write) -> Option<&str> {
    match write {
        Write::Create { title, .. } => Some(title),
        Write::Ask { text, .. } => Some(text),
        Write::Rerun { question: Some((text, _)), .. } => Some(text),
        _ => None,
    }
}

impl ChatStore for Chats {
    fn list(&self, project: &Path) -> Receiver<Result<Vec<Listed>, String>> {
        self.projects.on_writer(project, |p| {
            let listed = p.list_chats().map_err(|e| e.to_string())?;
            Ok(listed.into_iter().map(|l| Listed { id: l.id, entry: l.entry.and_then(|s| row(s.chat, s.messages)) }).collect())
        })
    }

    fn load(&self, project: &Path, chat: Uuid) -> Receiver<Result<Stored, String>> {
        self.projects.on_writer(project, move |p| p.load_chat(chat).map_err(|e| e.to_string()).and_then(stored))
    }

    fn write(&self, project: &Path, write: Write) -> Receiver<Result<Answer, Refusal>> {
        let generation = self.projects.generation_of(project);
        let Some(text) = typed(&write).map(str::to_string) else {
            return write_now(&self.projects, project, generation, write, &self.deleted);
        };
        let (tx, rx) = channel();
        let projects = self.projects.clone();
        let deleted = self.deleted.clone();
        let path = project.to_path_buf();
        let checked = self.agents.check_keys(text);
        let started = std::thread::Builder::new().name("archforge-chat-keys".into()).spawn(move || {
            let answer = match checked.recv() {
                Ok(Ok(None)) => write_now(&projects, &path, generation, write, &deleted)
                    .recv()
                    .unwrap_or_else(|_| Err(Refusal::Failed("the writer stopped".into()))),
                Ok(Ok(Some(provider))) => Err(Refusal::HeldKey { provider }),
                Ok(Err(why)) => Err(Refusal::Failed(why)),
                Err(_) => Err(Refusal::Failed("the keys could not be checked".into())),
            };
            let _ = tx.send(answer);
        });
        if let Err(e) = started {
            let (tx, rx) = channel();
            let _ = tx.send(Err(Refusal::Failed(format!("the question could not be checked: {e}"))));
            return rx;
        }
        rx
    }
}

fn write_now(
    projects: &crate::projects::Projects,
    project: &Path,
    generation: u64,
    write: Write,
    deleted: &Before,
) -> Receiver<Result<Answer, Refusal>> {
    let deleted = deleted.clone();
    let created_by = projects.created_by().to_string();
    let shown = project.display().to_string();
    let looked = projects.looker(project);
    projects.on_writer_open(project, generation, move |p| match p {
        Ok(p) => {
            let looks = matches!(write, Write::Create { .. } | Write::Ask { .. } | Write::Rerun { .. });
            let answer = apply(p, write, &created_by, &deleted);
            match answer {
                Err(Refusal::ChangedOutside) => looked(false),
                Ok(_) if looks => looked(true),
                _ => {}
            }
            answer
        }
        Err(crate::projects::NoProject::NotOpen) => Err(Refusal::Failed(format!("{shown} is no longer open"))),
        Err(crate::projects::NoProject::OtherBranch) => Err(Refusal::BranchChanged),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_time_reads_back_as_the_seconds_it_was_made_from() {
        for secs in [0, 1_762_437_731, 1_794_060_120, 4_102_444_799] {
            assert_eq!(seconds(&stamp(secs)), Some(secs), "{secs}");
        }
        for bad in [
            "",
            "2026-02-31T00:00:00Z",
            "2025-02-29T00:00:00Z",
            "2026-11-06 14:02:11Z",
            "2026-13-06T14:02:11Z",
            "2026-11-06T24:02:11Z",
            "x026-11-06T14:02:11Z",
            "2026-11-06T14:02:11+01",
        ] {
            assert_eq!(seconds(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_next_origin_is_one_past_the_highest_kept() {
        assert_eq!(next_origin(&[], &[]), "Chat 1");
        assert_eq!(
            next_origin(&[], &["Chat 7".into(), "Chat 3".into()]),
            "Chat 8",
            "a deleted conversation's label is skipped while it can come back"
        );
    }
}
