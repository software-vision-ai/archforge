use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use archforge_mof::{Obj, Store, Uuid};
use serde_json::Value;

use crate::Shell;
use crate::ai_agents::{Provider, Readiness};
use crate::chat::{ChatEvent, ChatFailure, ChatRefusal, ChatStart, FailureKind, TurnEnd};
use crate::chat_store::{
    Anchor, AnchorRole, Answer, ChangeKind, ChangeState, ChangedElement, Changes, ChatStore, Listed, Outcome, Refusal, Stored, StoredBody, ToolFacts,
    ToolStatus, Write,
};
use crate::chat_words::Clock;
use crate::i18n::{fmt, tr};

pub const QUESTION_BYTES: usize = 64 << 10;
pub const REPLY_BYTES: usize = 256 << 10;
pub const MAX_HELD: usize = 64 << 20;
pub const MAX_ROWS: usize = 2_000;
pub const STOP_GRACE: u64 = 10;
const CALL_BYTES: usize = 64 << 10;
const READ_ANCHORS: usize = 500;
const MAX_FOUND: usize = 2_000;
const MAX_WALK: usize = 100_000;

pub fn cut(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end = end.saturating_sub(1);
    }
    text.get(..end).unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Chip {
    Project,
    Diagram,
    Selection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Conversation,
    History,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Session {
    #[default]
    Off,
    Running,
    Ending,
}

#[derive(Debug, Clone)]
pub struct Pending {
    pub text: String,
    pub chips: Vec<Anchor>,
    pub context: String,
    pub turn: Uuid,
    pub question: Uuid,
    pub from_draft: bool,
}

#[derive(Default)]
pub enum Step {
    #[default]
    Idle,
    Creating(Receiver<Result<Answer, Refusal>>, Pending),
    Asking(Receiver<Result<Answer, Refusal>>, Pending),
    Rerunning(Receiver<Result<Answer, Refusal>>, Pending),
    Keeping(Receiver<Result<Answer, Refusal>>, BTreeSet<Chip>, Pending, bool),
}

impl Step {
    pub fn busy(&self) -> bool {
        !matches!(self, Step::Idle)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TurnState {
    Running,
    Completed,
    Stopped,
    Failed(ChatFailure),
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub history: u64,
    pub before: u64,
    pub after: u64,
    pub steps: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub changes: u32,
    pub state: ChangeState,
    pub span: Option<Span>,
}

pub struct Laid {
    pub width: f32,
    pub look: (bool, u64),
    pub job: Arc<egui::text::LayoutJob>,
    pub height: f32,
    pub links: Vec<(egui::Rect, String)>,
}

pub enum Item {
    Text { text: String, complete: bool, shortened: bool, laid: Option<Laid> },
    Tool(ToolFacts),
}

pub struct Turn {
    pub id: Uuid,
    pub number: u32,
    pub question: String,
    pub question_id: Uuid,
    pub chips: Vec<Anchor>,
    pub returned: bool,
    pub items: Vec<Item>,
    pub streaming: Option<(usize, String)>,
    pub state: TurnState,
    pub model: String,
    pub change: Option<Change>,
    pub stopping: bool,
    pub stopping_since: Option<u64>,
    pub cut: bool,
    pub rows_dropped: u64,
    pub laid: Option<Laid>,
    pub retrying: Option<(u32, Option<u32>)>,
    pub removing: bool,
}

impl Turn {
    pub fn answered(&self) -> bool {
        !self.items.is_empty() || self.streaming.as_ref().is_some_and(|(_, t)| !t.is_empty())
    }
}

pub struct Chat {
    pub id: Uuid,
    pub key: String,
    pub origin: Option<String>,
    pub title: String,
    pub provider: Provider,
    pub model: String,
    pub named: Option<String>,
    pub chosen: bool,
    pub allow_changes: bool,
    pub removed: BTreeSet<Chip>,
    pub turns: Vec<Turn>,
    pub session: Session,
    pub resume: bool,
    pub step: Step,
    pub queued: Option<String>,
    pub writes: Vec<Receiver<Result<Answer, Refusal>>>,
    pub chip_writes: Vec<(Receiver<Result<Answer, Refusal>>, BTreeSet<Chip>)>,
    pub chips_stored: BTreeSet<Chip>,
    pub save_error: Option<String>,
    pub held: usize,
}

impl Chat {
    pub fn new(id: Uuid, provider: Provider, model: &str) -> Chat {
        Chat {
            id,
            key: id.to_string(),
            origin: None,
            title: String::new(),
            provider,
            model: model.to_string(),
            named: None,
            chosen: false,
            allow_changes: false,
            removed: BTreeSet::new(),
            turns: Vec::new(),
            session: Session::Off,
            resume: false,
            step: Step::Idle,
            queued: None,
            writes: Vec::new(),
            chip_writes: Vec::new(),
            chips_stored: BTreeSet::new(),
            save_error: None,
            held: 0,
        }
    }

    pub fn busy(&self) -> bool {
        self.step.busy() || self.turns.last().is_some_and(|t| t.state == TurnState::Running)
    }

    fn running(&mut self) -> Option<&mut Turn> {
        self.turns.last_mut().filter(|t| t.state == TurnState::Running)
    }

    pub fn model_label(&self) -> String {
        crate::chat_words::badge(self.provider, &self.model, self.named.as_deref())
    }
}

#[derive(Default)]
pub struct Panel {
    pub view: View,
    pub chat: Option<Chat>,
    pub draft: String,
    pub notice: Option<String>,
    pub history: Option<Result<Vec<Listed>, String>>,
    pub listing: Option<Receiver<Result<Vec<Listed>, String>>>,
    pub loading: Option<(Uuid, Receiver<Result<Stored, String>>)>,
    pub load_error: Option<String>,
    pub link: Option<String>,
    pub menu: bool,
    pub spans: BTreeMap<Uuid, Span>,
    pub scroll: f32,
    pub follow: bool,
    pub at_end: bool,
    pub area: Option<egui::Rect>,
    pub held: Option<egui::Id>,
    pub history_scroll: f32,
    pub history_held: Option<egui::Id>,
    pub writing_off: Option<String>,
    pub list_notice: Option<String>,
    pub ask: Option<crate::chat_delete::Ask>,
    pub row_menu: Option<crate::chat_delete::RowMenu>,
    pub delete_after: Option<crate::chat_delete::Ask>,
    pub focus: Option<crate::chat_delete::FocusTo>,
    pub focus_tries: u8,
    pub loading_stays: bool,
}

pub fn clock(shell: &Shell) -> Clock {
    match &shell.services.clock {
        Some(c) => c(),
        None => Clock { now: crate::home::now(), offset: None },
    }
}

fn fresh(shell: &Shell) -> Option<Uuid> {
    shell.services.ids.as_ref().map(|ids| ids())
}

pub fn metaclass(notations: &archforge_notations::Notations, store: &Store, obj: Obj) -> Option<&'static str> {
    metaclass_in(&notations.storage().0, store, obj)
}

fn metaclass_in(tables: &[archforge_mof::schema::Table], store: &Store, obj: Obj) -> Option<&'static str> {
    let class = store.class_of(obj).ok()?;
    tables.iter().find(|t| t.class == class).map(|t| t.name)
}

fn anchor(shell: &Shell, store: &Store, id: Uuid, role: AnchorRole) -> Option<Anchor> {
    let obj = store.by_uuid(id).filter(|o| store.is_alive(*o))?;
    let metaclass = metaclass(shell.notations, store, obj)?.to_string();
    let name = if store.class_of(obj).ok() == Some(archforge_diagram::DIAGRAM) {
        crate::diagrams::diagram_name(store, obj)
    } else {
        crate::notation_ui::label(shell.notation_uis, store, obj)
    };
    Some(Anchor { element: id, role, metaclass, name: Some(name).filter(|n| !n.is_empty()) })
}

pub struct ChipView {
    pub chip: Chip,
    pub label: String,
    pub icon: &'static crate::ux::Icon,
    pub anchors: Vec<Anchor>,
}

pub fn chips(shell: &Shell) -> Vec<ChipView> {
    let mut out = Vec::new();
    let Some(session) = shell.session.as_ref() else { return out };
    let store = session.doc();
    let project = shell.project.as_ref().map(|p| p.name.clone()).unwrap_or_default();
    if let Some(root) = store.alive().find(|o| store.class_of(*o).ok() == Some(archforge_core::MODEL) && store.container(*o).ok().flatten().is_none())
        && let Ok(id) = store.uuid(root)
        && let Some(mut a) = anchor(shell, store, id, AnchorRole::Project)
    {
        a.name = Some(project.clone()).filter(|n| !n.is_empty()).or(a.name);
        out.push(ChipView { chip: Chip::Project, label: a.name.clone().unwrap_or_default(), icon: &crate::ux::icons::FOLDER, anchors: vec![a] });
    }
    if let Some(d) = shell.canvas.active
        && let Some(obj) = store.by_uuid(d).filter(|o| store.is_alive(*o) && store.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM))
        && let Some(a) = anchor(shell, store, d, AnchorRole::Diagram)
    {
        let icon = crate::kinds::diagram_icon(shell.kinds, store, obj);
        out.push(ChipView { chip: Chip::Diagram, label: a.name.clone().unwrap_or_default(), icon, anchors: vec![a] });
    }
    let selected: Vec<Obj> = session.view().selection.iter().copied().filter(|o| store.is_alive(*o)).take(crate::chat_panel::MAX_FOUND).collect();
    let anchors: Vec<Anchor> =
        selected.iter().filter_map(|o| store.uuid(*o).ok()).filter_map(|id| anchor(shell, store, id, AnchorRole::Selection)).collect();
    match (selected.as_slice(), anchors.as_slice()) {
        ([obj], [a]) => {
            let icon = crate::notation_ui::of(shell.notation_uis, store, *obj)
                .and_then(|u| u.entry(store, *obj))
                .map_or(&crate::ux::icons::CUBE, |e| e.icon);
            out.push(ChipView { chip: Chip::Selection, label: a.name.clone().unwrap_or_default(), icon, anchors: anchors.clone() });
        }
        (_, []) => {}
        (_, many) => out.push(ChipView {
            chip: Chip::Selection,
            label: crate::i18n::trn("{n} element", "{n} elements", u64::try_from(many.len()).unwrap_or(u64::MAX)),
            icon: &crate::ux::icons::CUBE,
            anchors: anchors.clone(),
        }),
    }
    out
}

fn quoted(name: &str) -> String {
    let flat: String = name.chars().map(|c| if c.is_control() || c == '"' { ' ' } else { c }).take(200).collect();
    format!("\"{}\"", flat.trim())
}

pub fn context_line(chips: &[Anchor]) -> String {
    let parts: Vec<String> = chips
        .iter()
        .take(50)
        .map(|a| {
            let what = match a.role {
                AnchorRole::Project => "project",
                AnchorRole::Diagram => "open diagram",
                _ => "selected",
            };
            format!("{what} {} ({}, id {})", quoted(a.name.as_deref().unwrap_or_default()), a.metaclass, a.element)
        })
        .collect();
    if parts.is_empty() {
        return String::new();
    }
    let more = chips.len().saturating_sub(50);
    let tail = if more > 0 { format!("; and {more} more selected") } else { String::new() };
    format!("\n\n[Context the person chose: {}{tail}.]", parts.join("; "))
}

pub fn set_up(shell: &Shell, provider: Provider) -> Option<bool> {
    if shell.services.agents.as_ref().is_none_or(|h| h.system() != crate::ai_agents::System::Supported) {
        return Some(false);
    }
    if !shell.agents.keys_known() {
        return None;
    }
    let ready = match crate::ai_agents::readiness(shell, provider) {
        Readiness::Ready => true,
        Readiness::NotLooked => {
            provider == Provider::Codex
                && shell.state.agents.codex_sign_in == crate::ai_agents::CodexSignIn::ChatGpt
                && shell.agents.look.program(provider).found()
        }
        _ => false,
    };
    Some(ready)
}

pub fn showing(shell: &mut Shell) {
    crate::ai_agents::need_keys(shell);
    let provider = shell.state.agents.default_agent;
    let model = shell.state.agents.model(provider).to_string();
    match shell.chat_panel.chat.as_mut() {
        Some(c) if !c.chosen && c.turns.is_empty() && !c.step.busy() => {
            c.provider = provider;
            c.model = model;
        }
        Some(_) => {}
        None => {
            if let Some(id) = fresh(shell) {
                shell.chat_panel.chat = Some(Chat::new(id, provider, &model));
                shell.chat_panel.follow = true;
            }
        }
    }
    let panel = &shell.chat_panel;
    if panel.history.is_none() && panel.listing.is_none() && branched(shell) {
        read_list(shell);
    }
}

fn store_of(shell: &Shell) -> Option<Arc<dyn ChatStore>> {
    shell.services.chats.clone()
}

pub(crate) struct Out {
    store: Option<Arc<dyn ChatStore>>,
    project: PathBuf,
    clock: Clock,
    ids: Option<Arc<dyn Fn() -> Uuid + Send + Sync>>,
    draft_empty: bool,
    uis: &'static [&'static dyn crate::notation_ui::NotationUi],
    notations: &'static archforge_notations::Notations,
}

impl Out {
    pub(crate) fn of(shell: &Shell, project: PathBuf, draft_empty: bool) -> Out {
        Out {
            store: store_of(shell),
            project,
            clock: clock(shell),
            ids: shell.services.ids.clone(),
            draft_empty,
            uis: shell.notation_uis,
            notations: shell.notations,
        }
    }

    fn shown(shell: &Shell) -> Out {
        let project = shell.project.as_ref().map(|p| p.path.clone()).unwrap_or_default();
        Out::of(shell, project, shell.chat_panel.draft.trim().is_empty())
    }

    fn id(&self) -> Option<Uuid> {
        self.ids.as_ref().map(|ids| ids())
    }

    fn write(&self, chat: &mut Chat, w: Write) {
        match &self.store {
            Some(s) => chat.writes.push(s.write(&self.project, w)),
            None => chat.save_error = Some(tr("This project keeps no conversations")),
        }
    }
}

pub fn refusal_text(r: &Refusal) -> String {
    match r {
        Refusal::HeldKey { provider } => {
            let who = provider.map(|p| p.name()).unwrap_or("an agent's");
            fmt(&tr("This question holds your saved {agent} API key, so it was neither sent nor saved."), &[("agent", who)])
        }
        Refusal::Failed(why) => fmt(&tr("This conversation could not be saved: {why}"), &[("why", why)]),
        Refusal::Listed => fmt(&tr("This conversation could not be saved: {why}"), &[("why", &tr("it is in the conversation list already"))]),
        Refusal::BranchChanged => {
            fmt(&tr("This conversation could not be saved: {why}"), &[("why", &tr("the branch changed while it was on its way"))])
        }
        Refusal::ChangedOutside => fmt(&tr("This conversation could not be saved: {why}"), &[("why", &crate::WriteError::ChangedOutside.words())]),
    }
}

fn question_refused(r: &Refusal) -> String {
    match r {
        Refusal::ChangedOutside => {
            tr("Not sent, because the project was changed outside Archforge. Copy your question before you close the project.")
        }
        r => refusal_text(r),
    }
}

fn composer_off(shell: &Shell) -> bool {
    shell.is_held() || shell.viewing().is_some()
}

pub fn send(shell: &mut Shell) {
    if composer_off(shell) {
        return;
    }
    let text = shell.chat_panel.draft.trim().to_string();
    let Some(busy) = shell.chat_panel.chat.as_ref().map(Chat::busy) else { return };
    if busy || text.is_empty() {
        return;
    }
    let Some(chat) = shell.chat_panel.chat.as_ref() else { return };
    if text.len() > QUESTION_BYTES {
        let kib = (text.len() / 1024).to_string();
        shell.chat_panel.notice = Some(fmt(&tr("A question is at most 64 KiB; this one is {n} KiB."), &[("n", &kib)]));
        return;
    }
    let now = clock(shell).now;
    let returned = chat.turns.last().is_some_and(|t| t.returned && retryable(t, now));
    shell.chat_panel.loading = None;
    if returned {
        retry(shell, Some(text));
        return;
    }
    ask(shell, text, true);
}

fn ask(shell: &mut Shell, text: String, from_draft: bool) {
    let (Some(project), Some(turn), Some(question)) = (shell.project.as_ref().map(|p| p.path.clone()), fresh(shell), fresh(shell)) else {
        shell.chat_panel.notice = Some(tr("This project keeps no conversations"));
        return;
    };
    let removed = shell.chat_panel.chat.as_ref().map(|c| c.removed.clone()).unwrap_or_default();
    let chips: Vec<Anchor> = chips(shell).into_iter().filter(|c| !removed.contains(&c.chip)).flat_map(|c| c.anchors).collect();
    let context = context_line(&chips);
    let store = store_of(shell);
    let now = clock(shell).now;
    let skip = crate::chat_delete::held_labels(shell, &project);
    let Some(chat) = shell.chat_panel.chat.as_mut() else { return };
    shell.chat_panel.notice = None;
    chat.chosen = true;
    let pending = Pending { text: text.clone(), chips, context, turn, question, from_draft };
    let Some(s) = store else {
        shell.chat_panel.notice = Some(tr("This project keeps no conversations"));
        return;
    };
    if chat.origin.is_none() {
        let rx = s.write(&project, Write::Create { chat: chat.id, title: text, provider: chat.provider, model: chat.model.clone(), skip, now });
        chat.step = Step::Creating(rx, pending);
    } else {
        question_goes(chat, s.as_ref(), &project, pending, false, now);
    }
}

fn question_goes(chat: &mut Chat, store: &dyn ChatStore, project: &std::path::Path, pending: Pending, rerun: bool, now: u64) {
    if chat.removed != chat.chips_stored || !chat.chip_writes.is_empty() {
        let set = chat.removed.clone();
        let rx = store.write(project, Write::Chips { chat: chat.id, removed: set.clone() });
        chat.step = Step::Keeping(rx, set, pending, rerun);
        return;
    }
    send_question(chat, store, project, pending, rerun, now);
}

fn send_question(chat: &mut Chat, store: &dyn ChatStore, project: &std::path::Path, pending: Pending, rerun: bool, now: u64) {
    chat.step = if rerun {
        let model = chat.named.clone().unwrap_or_else(|| chat.model.clone());
        let question = Some((pending.text.clone(), pending.chips.clone()));
        Step::Rerunning(store.write(project, Write::Rerun { turn: pending.turn, model, allow_changes: chat.allow_changes, question, now }), pending)
    } else {
        Step::Asking(store.write(project, ask_write(chat, &pending, now)), pending)
    };
}

fn ask_write(chat: &Chat, pending: &Pending, now: u64) -> Write {
    Write::Ask {
        chat: chat.id,
        turn: pending.turn,
        question: pending.question,
        text: pending.text.clone(),
        chips: pending.chips.clone(),
        model: chat.named.clone().unwrap_or_else(|| chat.model.clone()),
        allow_changes: chat.allow_changes,
        now,
    }
}

pub fn retry(shell: &mut Shell, edited: Option<String>) {
    if composer_off(shell) {
        return;
    }
    let removed = shell.chat_panel.chat.as_ref().map(|c| c.removed.clone()).unwrap_or_default();
    let chips_now: Vec<Anchor> = chips(shell).into_iter().filter(|c| !removed.contains(&c.chip)).flat_map(|c| c.anchors).collect();
    let store = store_of(shell);
    let now = clock(shell).now;
    let draft = shell.chat_panel.draft.trim().to_string();
    let (Some(project), Some(s)) = (shell.project.as_ref().map(|p| p.path.clone()), store) else {
        shell.chat_panel.notice = Some(tr("This project keeps no conversations"));
        return;
    };
    let Some(chat) = shell.chat_panel.chat.as_mut() else { return };
    if chat.step.busy() {
        return;
    }
    let Some(last) = chat.turns.last() else { return };
    if !retryable(last, now) {
        return;
    }
    let edited = edited.or_else(|| (last.returned && !draft.is_empty()).then_some(draft));
    if edited.as_ref().is_some_and(|t| t.len() > QUESTION_BYTES) {
        let kib = edited.as_ref().map_or(0, |t| t.len() / 1024).to_string();
        shell.chat_panel.notice = Some(fmt(&tr("A question is at most 64 KiB; this one is {n} KiB."), &[("n", &kib)]));
        return;
    }
    let from_draft = edited.is_some();
    let text = edited.unwrap_or_else(|| last.question.clone());
    let chips = if from_draft { chips_now } else { last.chips.clone() };
    let context = context_line(&chips);
    let pending = Pending { text, chips, context, turn: last.id, question: last.question_id, from_draft };
    shell.chat_panel.notice = None;
    question_goes(chat, s.as_ref(), &project, pending, true, now);
}

pub fn set_chip(shell: &mut Shell, chip: Chip, removed: bool) {
    let project = shell.project.as_ref().map(|p| p.path.clone());
    let store = store_of(shell);
    let Some(chat) = shell.chat_panel.chat.as_mut() else { return };
    let changed = if removed { chat.removed.insert(chip) } else { chat.removed.remove(&chip) };
    if !changed || chat.origin.is_none() {
        return;
    }
    if let (Some(project), Some(s)) = (project, store) {
        let set = chat.removed.clone();
        chat.chip_writes.push((s.write(&project, Write::Chips { chat: chat.id, removed: set.clone() }), set));
    }
}

pub fn retryable(turn: &Turn, now: u64) -> bool {
    match &turn.state {
        TurnState::Failed(f) => turn.change.is_none() && f.reset.is_none_or(|at| now >= at),
        _ => false,
    }
}

fn asked(shell: &mut Shell, answer: Result<Answer, Refusal>, pending: Pending, rerun: bool) {
    let label_turn = |n: u32| fmt(&tr("Turn {n}"), &[("n", &n.to_string())]);
    match answer {
        Err(r) => {
            shell.chat_panel.notice = Some(question_refused(&r));
        }
        Ok(answer) => {
            let Some(chat) = shell.chat_panel.chat.as_mut() else { return };
            let number = if rerun {
                let Some(t) = chat.turns.last_mut() else { return };
                t.state = TurnState::Running;
                t.question = pending.text.clone();
                t.chips = pending.chips.clone();
                t.returned = false;
                t.removing = false;
                t.stopping = false;
                t.stopping_since = None;
                t.retrying = None;
                t.cut = false;
                t.streaming = None;
                t.laid = None;
                t.model = chat.named.clone().unwrap_or_else(|| chat.model.clone());
                t.number
            } else {
                let Answer::Asked { number } = answer else { return };
                chat.held = chat.held.saturating_add(pending.text.len());
                chat.turns.push(Turn {
                    id: pending.turn,
                    number,
                    question: pending.text.clone(),
                    question_id: pending.question,
                    chips: pending.chips.clone(),
                    returned: false,
                    items: Vec::new(),
                    streaming: None,
                    state: TurnState::Running,
                    model: chat.named.clone().unwrap_or_else(|| chat.model.clone()),
                    change: None,
                    stopping: false,
                    stopping_since: None,
                    cut: false,
                    rows_dropped: 0,
                    laid: None,
                    retrying: None,
                    removing: false,
                });
                number
            };
            if chat.title.is_empty() {
                chat.title = pending.text.chars().take(200).collect();
            }
            if pending.from_draft && shell.chat_panel.draft.trim() == pending.text {
                shell.chat_panel.draft.clear();
            }
            shell.chat_panel.follow = true;
            let origin = chat.origin.clone().unwrap_or_default();
            if let Some(s) = shell.session.as_mut()
                && let Err(e) = s.begin_group(&origin, &label_turn(number))
            {
                log::warn!("the turn's changes cannot be grouped into one undo step: {e}");
            }
            deliver(shell, format!("{}{}", pending.text, pending.context));
        }
    }
}

fn deliver(shell: &mut Shell, text: String) {
    if shell.is_held() {
        end_here(shell, TurnState::Stopped);
        return;
    }
    let Some(chat) = shell.chat_panel.chat.as_mut() else { return };
    match chat.session {
        Session::Ending => {
            chat.queued = Some(text);
            return;
        }
        Session::Running => {}
        Session::Off => {
            let request = ChatStart {
                chat: chat.key.clone(),
                provider: chat.provider,
                model: chat.model.clone(),
                origin: chat.origin.clone().unwrap_or_default(),
                allow_changes: chat.allow_changes,
                resume: chat.resume,
                codex_sign_in: shell.state.agents.codex_sign_in,
            };
            match crate::chat::start(shell, request) {
                Ok(()) => {
                    if let Some(c) = shell.chat_panel.chat.as_mut() {
                        c.session = Session::Running;
                        c.resume = true;
                    }
                }
                Err(e) => {
                    log::warn!("the conversation could not start: {e}");
                    let removing = e == ChatRefusal::Forgetting;
                    end_here(shell, TurnState::Failed(ChatFailure { kind: FailureKind::Other, detail: e.to_string(), reset: None }));
                    if removing && let Some(t) = shell.chat_panel.chat.as_mut().and_then(|c| c.turns.last_mut()) {
                        t.removing = true;
                    }
                    return;
                }
            }
        }
    }
    let key = shell.chat_panel.chat.as_ref().map(|c| c.key.clone()).unwrap_or_default();
    if let Err(e) = crate::chat::send(shell, &key, text) {
        log::warn!("the question could not reach the conversation: {e}");
        if let Some(c) = shell.chat_panel.chat.as_mut() {
            c.session = Session::Off;
        }
        end_here(shell, TurnState::Failed(ChatFailure { kind: FailureKind::Other, detail: e.to_string(), reset: None }));
    }
}

pub(crate) fn finish(chat: &mut Chat, session: Option<&mut archforge_notations::Session>, out: &Out, state: TurnState) -> bool {
    let origin = chat.origin.clone().unwrap_or_default();
    let Some(turn) = chat.turns.last_mut().filter(|t| t.state == TurnState::Running) else { return false };
    let complete = state == TurnState::Completed;
    let answered = turn.answered();
    let mut reply: Option<(String, bool, bool)> = None;
    if let Some((at, text)) = turn.streaming.take()
        && !text.is_empty()
    {
        let shortened = text.len() >= REPLY_BYTES || turn.cut;
        let at = at.min(turn.items.len());
        turn.items.insert(at, Item::Text { text: text.clone(), complete, shortened, laid: None });
        reply = Some((text, complete, shortened));
    }
    let mut changes: Option<Changes> = None;
    if let Some(s) = session
        && let Some(group) = s.end_group(&origin)
    {
        let (elements, changed) = group.deltas.as_deref().map(|d| changed_elements(out.notations, out.uis, s.doc(), d)).unwrap_or((0, Vec::new()));
        changes = Some(Changes { changes: group.changes, elements, changed });
        turn.change = Some(Change {
            changes: group.changes,
            state: ChangeState::Applied,
            span: Some(Span { history: s.history(), before: group.before, after: group.after, steps: group.steps }),
        });
    }
    let (outcome, error) = match &state {
        TurnState::Completed => (Outcome::Completed, None),
        TurnState::Stopped => (Outcome::Stopped, None),
        TurnState::Interrupted => (Outcome::Interrupted, None),
        TurnState::Failed(f) => (Outcome::Failed, Some(f.kind)),
        TurnState::Running => (Outcome::Running, None),
    };
    if let TurnState::Failed(f) = &state
        && f.kind == FailureKind::Network
        && out.draft_empty
        && !answered
        && turn.change.is_none()
    {
        turn.returned = true;
    }
    turn.state = state;
    turn.stopping = false;
    turn.stopping_since = None;
    turn.retrying = None;
    let turn_id = turn.id;
    if let Some((text, complete, shortened)) = reply
        && let Some(id) = out.id()
    {
        out.write(chat, Write::Reply { id, turn: turn_id, text, complete, shortened, now: out.clock.now });
    }
    out.write(chat, Write::End { turn: turn_id, outcome, error: error.map(stored_kind), changes, now: out.clock.now });
    true
}

fn stored_kind(kind: FailureKind) -> FailureKind {
    if kind == FailureKind::NoCredential { FailureKind::InvalidCredential } else { kind }
}

pub fn changed_elements(
    notations: &archforge_notations::Notations,
    uis: &[&'static dyn crate::notation_ui::NotationUi],
    store: &Store,
    deltas: &[archforge_mof::Delta],
) -> (u32, Vec<ChangedElement>) {
    use archforge_mof::Op;
    let (tables, _) = notations.storage();
    let mut seen: BTreeMap<Uuid, (bool, bool, Obj)> = BTreeMap::new();
    for op in deltas.iter().flat_map(|d| d.0.iter()) {
        let (obj, created, destroyed) = match op {
            Op::Create { obj, .. } => (*obj, true, false),
            Op::Destroy { obj, .. } => (*obj, false, true),
            Op::Set { obj, .. } | Op::Insert { obj, .. } | Op::Remove { obj, .. } | Op::Move { obj, .. } | Op::Reorder { obj, .. } => {
                (*obj, false, false)
            }
            Op::Placed(_) => continue,
        };
        let Ok(id) = store.uuid(obj) else { continue };
        let entry = seen.entry(id).or_insert((false, false, obj));
        entry.0 |= created;
        entry.1 |= destroyed;
    }
    let mut out = Vec::new();
    for (id, (created, destroyed, obj)) in seen {
        let kind = match (created, destroyed) {
            (true, true) => continue,
            (true, false) => ChangeKind::Added,
            (false, true) => ChangeKind::Removed,
            (false, false) => ChangeKind::Changed,
        };
        let Some(metaclass) = metaclass_in(&tables, store, obj).filter(|m| crate::chat_words::counted(uis, m)) else { continue };
        let name = Some(archforge_core::name_of(store, obj)).filter(|n| !n.is_empty());
        out.push(ChangedElement { element: id, kind, metaclass: metaclass.to_string(), name });
    }
    (u32::try_from(out.len()).unwrap_or(u32::MAX), out)
}

pub fn stop(shell: &mut Shell) {
    let now = clock(shell).now;
    let Some(chat) = shell.chat_panel.chat.as_mut() else { return };
    let key = chat.key.clone();
    let Some(turn) = chat.running() else { return };
    if turn.stopping {
        return;
    }
    turn.stopping = true;
    turn.stopping_since = Some(now);
    if let Err(e) = crate::chat::stop(shell, &key) {
        log::warn!("the turn could not be stopped by its program ({e}); it ends here");
        end_here(shell, TurnState::Stopped);
    }
}

pub(crate) fn end_here(shell: &mut Shell, state: TurnState) {
    let out = Out::shown(shell);
    let mut session = shell.session.take();
    if let Some(c) = shell.chat_panel.chat.as_mut() {
        finish(c, session.as_mut(), &out, state);
    }
    shell.session = session;
}

pub fn set_allow_changes(shell: &mut Shell, on: bool) {
    let Some(chat) = shell.chat_panel.chat.as_mut() else { return };
    if chat.busy() || chat.allow_changes == on {
        return;
    }
    chat.allow_changes = on;
    restart(shell);
}

pub fn choose(shell: &mut Shell, provider: Provider, model: &str) {
    let out = Out::shown(shell);
    let Some(chat) = shell.chat_panel.chat.as_mut() else { return };
    if chat.busy() || (provider != chat.provider && !chat.turns.is_empty()) {
        return;
    }
    chat.chosen = true;
    if chat.provider == provider && chat.model == model {
        return;
    }
    chat.provider = provider;
    chat.model = model.to_string();
    chat.named = None;
    if chat.origin.is_some() {
        out.write(chat, Write::Model { chat: chat.id, model: model.to_string(), now: out.clock.now });
    }
    restart(shell);
}

fn restart(shell: &mut Shell) {
    let Some(chat) = shell.chat_panel.chat.as_mut() else { return };
    if chat.session != Session::Running {
        return;
    }
    let key = chat.key.clone();
    chat.session = Session::Ending;
    if crate::chat::end(shell, &key).is_err()
        && let Some(c) = shell.chat_panel.chat.as_mut()
    {
        c.session = Session::Off;
    }
}

pub fn new_conversation(shell: &mut Shell) {
    if shell.chat_panel.chat.as_ref().is_some_and(Chat::busy) {
        return;
    }
    retire(shell);
    shell.chat_panel.view = View::Conversation;
    shell.chat_panel.notice = None;
    showing(shell);
}

pub(crate) fn retire(shell: &mut Shell) {
    let Some(old) = shell.chat_panel.chat.take() else { return };
    let_go(shell, old.key, old.origin, old.session != Session::Off);
}

fn let_go(shell: &mut Shell, key: String, origin: Option<String>, running: bool) {
    let ended = running && crate::chat::end(shell, &key).is_ok();
    if ended || shell.chats.running(&key) {
        shell.chats.letting_go.push((key, origin));
    }
}

pub fn toggle_history(shell: &mut Shell) {
    if shell.chat_panel.chat.as_ref().is_some_and(Chat::busy) {
        return;
    }
    if shell.chat_panel.view == View::History {
        shell.chat_panel.view = View::Conversation;
        return;
    }
    shell.chat_panel.view = View::History;
    shell.chat_panel.load_error = None;
    read_list(shell);
}

fn read_list(shell: &mut Shell) {
    if let (Some(store), Some(project)) = (store_of(shell), shell.project.as_ref()) {
        shell.chat_panel.listing = Some(store.list(&project.path));
    } else {
        shell.chat_panel.history = Some(Err(tr("This project keeps no conversations")));
    }
}

pub(crate) fn branched(shell: &Shell) -> bool {
    crate::version_chip::branch_name(shell).is_some()
}

pub(crate) fn branch_empty(shell: &Shell, panel: &Panel) -> bool {
    branched(shell) && matches!(&panel.history, Some(Ok(rows)) if rows.is_empty())
}

pub fn open(shell: &mut Shell, id: Uuid) {
    if shell.chat_panel.chat.as_ref().is_some_and(Chat::busy) {
        return;
    }
    if shell.chat_panel.chat.as_ref().is_some_and(|c| c.id == id) {
        shell.chat_panel.view = View::Conversation;
        set_allow_changes(shell, false);
        return;
    }
    if let (Some(store), Some(project)) = (store_of(shell), shell.project.as_ref()) {
        shell.chat_panel.loading = Some((id, store.load(&project.path, id)));
    } else {
        shell.chat_panel.load_error = Some(tr("This project keeps no conversations"));
    }
}

fn from_stored(stored: Stored, spans: &BTreeMap<Uuid, Span>) -> Chat {
    let row = stored.row;
    let mut chat = Chat::new(row.id, row.provider, &row.model);
    chat.origin = Some(row.origin);
    chat.title = row.title;
    chat.chosen = true;
    chat.resume = true;
    chat.chips_stored = row.removed.clone();
    chat.removed = row.removed;
    let mut at: BTreeMap<Uuid, usize> = BTreeMap::new();
    for t in stored.turns {
        let state = match t.outcome {
            Outcome::Running | Outcome::Interrupted => TurnState::Interrupted,
            Outcome::Completed => TurnState::Completed,
            Outcome::Stopped => TurnState::Stopped,
            Outcome::Failed => TurnState::Failed(ChatFailure { kind: t.error.unwrap_or(FailureKind::Other), detail: String::new(), reset: None }),
        };
        let change = t.change.map(|c| Change { changes: c.changes, state: c.state, span: spans.get(&t.id).copied() });
        at.insert(t.id, chat.turns.len());
        chat.turns.push(Turn {
            id: t.id,
            number: t.number,
            question: String::new(),
            question_id: t.id,
            chips: Vec::new(),
            returned: false,
            items: Vec::new(),
            streaming: None,
            state,
            model: t.model,
            change,
            stopping: false,
            stopping_since: None,
            cut: false,
            rows_dropped: 0,
            laid: None,
            retrying: None,
            removing: false,
        });
    }
    for m in stored.messages {
        let Some(turn) = at.get(&m.turn).and_then(|i| chat.turns.get_mut(*i)) else { continue };
        match m.body {
            StoredBody::Question { text, chips } => {
                chat.held = chat.held.saturating_add(text.len());
                turn.question = text;
                turn.question_id = m.id;
                turn.chips = chips;
            }
            StoredBody::Reply { text, complete, shortened } => {
                chat.held = chat.held.saturating_add(text.len());
                turn.items.push(Item::Text { text, complete, shortened, laid: None });
            }
            StoredBody::Tool(facts) => turn.items.push(Item::Tool(facts)),
        }
    }
    chat
}

pub(crate) fn frame(shell: &mut Shell) {
    let letting_go = std::mem::take(&mut shell.chats.letting_go);
    for (key, origin) in letting_go {
        let ended = crate::chat::take_events(shell, &key).iter().any(|e| matches!(e, ChatEvent::Ended { .. }));
        if !ended && shell.chats.running(&key) {
            shell.chats.letting_go.push((key, origin));
        }
    }
    let now = clock(shell).now;
    let overdue = shell.chat_panel.chat.as_ref().and_then(|c| {
        c.turns
            .last()
            .filter(|t| t.state == TurnState::Running && t.stopping_since.is_some_and(|at| now >= at.saturating_add(STOP_GRACE)))
            .map(|_| c.key.clone())
    });
    if let Some(key) = overdue {
        log::warn!("the conversation {key:?} did not stop its turn within {STOP_GRACE} s; its program ends");
        if crate::chat::end(shell, &key).is_ok()
            && let Some(c) = shell.chat_panel.chat.as_mut()
        {
            c.session = Session::Ending;
        }
        end_here(shell, TurnState::Stopped);
    }
    for i in 0..shell.tabs.len() {
        let overdue = shell.tabs.get(i).and_then(|t| t.parked.as_ref()).and_then(|p| p.chat_panel.chat.as_ref()).and_then(|c| {
            c.turns
                .last()
                .filter(|t| t.state == TurnState::Running && t.stopping_since.is_some_and(|at| now >= at.saturating_add(STOP_GRACE)))
                .map(|_| c.key.clone())
        });
        let Some(key) = overdue else { continue };
        log::warn!("the parked conversation {key:?} did not stop its turn within {STOP_GRACE} s; its program ends");
        let ended = crate::chat::end(shell, &key).is_ok();
        let Some(tab) = shell.tabs.get(i) else { continue };
        let out = Out::of(shell, tab.path.clone(), false);
        let Some(parked) = shell.tabs.get_mut(i).and_then(|t| t.parked.as_mut()) else { continue };
        let crate::Parked { chat_panel: panel, session, .. } = &mut **parked;
        if let Some(chat) = panel.chat.as_mut() {
            if ended {
                chat.session = Session::Ending;
            }
            finish(chat, session.as_mut(), &out, TurnState::Stopped);
        }
    }
    let shown = shell.active;
    for i in 0..shell.tabs.len() {
        if Some(i) == shown {
            events_shown(shell);
        } else {
            events_parked(shell, i);
        }
    }
    answers(shell);
    track_undo(shell);
}

fn events_shown(shell: &mut Shell) {
    let Some(key) = shell.chat_panel.chat.as_ref().map(|c| c.key.clone()) else { return };
    let events = crate::chat::take_events(shell, &key);
    if events.is_empty() {
        return;
    }
    let expired = shell.chat_panel.chat.as_ref().is_some_and(|c| c.provider == Provider::Codex) && events.iter().any(sign_in_expired);
    let out = Out::shown(shell);
    let mut session = shell.session.take();
    let mut restart_with: Option<String> = None;
    if let Some(chat) = shell.chat_panel.chat.as_mut() {
        for e in events {
            if let Some(text) = event(chat, e, session.as_mut(), &out) {
                restart_with = Some(text);
            }
        }
    }
    shell.session = session;
    shell.chat_panel.follow |= shell.chat_panel.at_end;
    if shell.chat_panel.draft.trim().is_empty()
        && let Some(t) = shell.chat_panel.chat.as_ref().and_then(|c| c.turns.last()).filter(|t| t.returned)
    {
        shell.chat_panel.draft = t.question.clone();
    }
    if let Some(text) = restart_with {
        deliver(shell, text);
    }
    if expired {
        crate::ai_agents::sign_in_expired(shell);
    }
}

fn sign_in_expired(event: &ChatEvent) -> bool {
    match event {
        ChatEvent::TurnEnded(TurnEnd::Failed(f)) | ChatEvent::Ended { failure: Some(f) } => f.kind == FailureKind::SignInExpired,
        _ => false,
    }
}

fn events_parked(shell: &mut Shell, i: usize) {
    let Some((key, provider)) =
        shell.tabs.get(i).and_then(|t| t.parked.as_ref()).and_then(|p| p.chat_panel.chat.as_ref()).map(|c| (c.key.clone(), c.provider))
    else {
        return;
    };
    let events = crate::chat::take_events(shell, &key);
    if events.is_empty() {
        return;
    }
    if provider == Provider::Codex && events.iter().any(sign_in_expired) {
        crate::ai_agents::sign_in_expired(shell);
    }
    let Some(tab) = shell.tabs.get(i) else { return };
    let draft_empty = tab.parked.as_ref().is_some_and(|p| p.chat_panel.draft.trim().is_empty());
    let out = Out::of(shell, tab.path.clone(), draft_empty);
    let Some(parked) = shell.tabs.get_mut(i).and_then(|t| t.parked.as_mut()) else { return };
    let crate::Parked { chat_panel: panel, session, .. } = &mut **parked;
    if let Some(chat) = panel.chat.as_mut() {
        for e in events {
            let _ = event(chat, e, session.as_mut(), &out);
        }
        chat.queued = None;
        if panel.draft.trim().is_empty()
            && let Some(t) = chat.turns.last().filter(|t| t.returned)
        {
            panel.draft = t.question.clone();
        }
    }
}

fn event(chat: &mut Chat, e: ChatEvent, session: Option<&mut archforge_notations::Session>, out: &Out) -> Option<String> {
    if let Some(turn) = chat.turns.last_mut().filter(|t| t.state == TurnState::Running) {
        match &e {
            ChatEvent::Retrying { attempt, max } => turn.retrying = Some((*attempt, *max)),
            ChatEvent::Started { .. } => {}
            _ => turn.retrying = None,
        }
    }
    match e {
        ChatEvent::Started { model, .. } => {
            if !model.trim().is_empty() && model != "default" {
                let named: String = model.chars().filter(|c| !c.is_control()).take(128).collect();
                if let Some(turn) = chat.turns.last_mut().filter(|t| t.state == TurnState::Running) {
                    turn.model = named.clone();
                }
                chat.named = Some(named);
            }
        }
        ChatEvent::Text { delta } => {
            let room = MAX_HELD.saturating_sub(chat.held);
            let held = &mut chat.held;
            if let Some(turn) = chat.turns.last_mut().filter(|t| t.state == TurnState::Running) {
                let at = turn.items.len();
                let (_, text) = turn.streaming.get_or_insert_with(|| (at, String::new()));
                let take = cut(&delta, REPLY_BYTES.saturating_sub(text.len()).min(room));
                text.push_str(take);
                if take.len() < delta.len() && !turn.cut {
                    turn.cut = true;
                    log::warn!("a reply passed what the conversation may hold; the rest is not kept");
                }
                *held = held.saturating_add(take.len());
                turn.laid = None;
            }
        }
        ChatEvent::Message { text } => {
            let room = MAX_HELD.saturating_sub(chat.held);
            let mut reply = None;
            if let Some(turn) = chat.turns.last_mut().filter(|t| t.state == TurnState::Running) {
                let (at, before) = turn.streaming.take().unwrap_or((turn.items.len(), String::new()));
                let kept = cut(&text, REPLY_BYTES.min(room.saturating_add(before.len())));
                let shortened = kept.len() < text.len();
                let at = at.min(turn.items.len());
                turn.items.insert(at, Item::Text { text: kept.to_string(), complete: true, shortened, laid: None });
                chat.held = chat.held.saturating_sub(before.len()).saturating_add(kept.len());
                turn.laid = None;
                reply = Some((turn.id, kept.to_string(), shortened));
            }
            if let Some((turn, text, shortened)) = reply
                && let Some(id) = out.id()
            {
                out.write(chat, Write::Reply { id, turn, text, complete: true, shortened, now: out.clock.now });
            }
        }
        ChatEvent::ToolStarted { .. } | ChatEvent::ToolFinished { .. } | ChatEvent::Retrying { .. } => {}
        ChatEvent::TurnEnded(end) => {
            let state = match end {
                TurnEnd::Completed => TurnState::Completed,
                TurnEnd::Stopped => TurnState::Stopped,
                TurnEnd::Failed(f) => TurnState::Failed(f),
            };
            finish(chat, session, out, state);
        }
        ChatEvent::Ended { failure } => {
            let was = chat.session;
            chat.session = Session::Off;
            let state = match failure {
                Some(f) => TurnState::Failed(f),
                None => TurnState::Stopped,
            };
            let running = chat.turns.last().is_some_and(|t| t.state == TurnState::Running);
            if running {
                if let Some(text) = chat.queued.take()
                    && was == Session::Ending
                {
                    return Some(text);
                }
                finish(chat, session, out, state);
            }
        }
    }
    None
}

fn answers(shell: &mut Shell) {
    let step = shell.chat_panel.chat.as_mut().map(|c| std::mem::take(&mut c.step));
    match step {
        Some(Step::Creating(rx, pending)) => match rx.try_recv() {
            Ok(Ok(Answer::Created { origin })) => {
                let stale = shell.chat_panel.listing.take().is_some();
                if stale || matches!(&shell.chat_panel.history, Some(Ok(rows)) if rows.is_empty()) {
                    shell.chat_panel.history = None;
                }
                let project = shell.project.as_ref().map(|p| p.path.clone()).unwrap_or_default();
                let store = store_of(shell);
                let now = clock(shell).now;
                if let (Some(chat), Some(s)) = (shell.chat_panel.chat.as_mut(), store) {
                    chat.origin = Some(origin);
                    question_goes(chat, s.as_ref(), &project, pending, false, now);
                }
            }
            Ok(Ok(_)) => shell.chat_panel.notice = Some(refusal_text(&Refusal::Failed(tr("the project gave no label for the conversation")))),
            Ok(Err(r)) => shell.chat_panel.notice = Some(question_refused(&r)),
            Err(TryRecvError::Empty) => {
                if let Some(c) = shell.chat_panel.chat.as_mut() {
                    c.step = Step::Creating(rx, pending);
                }
            }
            Err(TryRecvError::Disconnected) => shell.chat_panel.notice = Some(refusal_text(&Refusal::Failed(tr("the project did not answer")))),
        },
        Some(Step::Asking(rx, pending)) => match rx.try_recv() {
            Ok(answer) => asked(shell, answer, pending, false),
            Err(TryRecvError::Empty) => {
                if let Some(c) = shell.chat_panel.chat.as_mut() {
                    c.step = Step::Asking(rx, pending);
                }
            }
            Err(TryRecvError::Disconnected) => shell.chat_panel.notice = Some(refusal_text(&Refusal::Failed(tr("the project did not answer")))),
        },
        Some(Step::Rerunning(rx, pending)) => match rx.try_recv() {
            Ok(answer) => asked(shell, answer, pending, true),
            Err(TryRecvError::Empty) => {
                if let Some(c) = shell.chat_panel.chat.as_mut() {
                    c.step = Step::Rerunning(rx, pending);
                }
            }
            Err(TryRecvError::Disconnected) => shell.chat_panel.notice = Some(refusal_text(&Refusal::Failed(tr("the project did not answer")))),
        },
        Some(Step::Keeping(rx, set, pending, rerun)) => match rx.try_recv() {
            Ok(Ok(_)) => {
                let project = shell.project.as_ref().map(|p| p.path.clone()).unwrap_or_default();
                let store = store_of(shell);
                let now = clock(shell).now;
                if let (Some(chat), Some(s)) = (shell.chat_panel.chat.as_mut(), store) {
                    chat.chips_stored = set;
                    if chat.removed == chat.chips_stored {
                        send_question(chat, s.as_ref(), &project, pending, rerun, now);
                    } else {
                        question_goes(chat, s.as_ref(), &project, pending, rerun, now);
                    }
                }
            }
            Ok(Err(r)) => shell.chat_panel.notice = Some(question_refused(&r)),
            Err(TryRecvError::Empty) => {
                if let Some(c) = shell.chat_panel.chat.as_mut() {
                    c.step = Step::Keeping(rx, set, pending, rerun);
                }
            }
            Err(TryRecvError::Disconnected) => shell.chat_panel.notice = Some(refusal_text(&Refusal::Failed(tr("the project did not answer")))),
        },
        Some(Step::Idle) | None => {}
    }
    let take = |chat: &mut Chat| {
        let mut stored = None;
        chat.chip_writes.retain(|(rx, set)| match rx.try_recv() {
            Ok(Ok(_)) => {
                stored = Some(set.clone());
                false
            }
            Ok(Err(r)) => {
                log::warn!("the chips removed from the conversation were not kept: {}", refusal_text(&r));
                chat.save_error = Some(refusal_text(&r));
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => {
                chat.save_error = Some(refusal_text(&Refusal::Failed(tr("the project did not answer"))));
                false
            }
        });
        if let Some(set) = stored {
            chat.chips_stored = set;
        }
        chat.writes.retain(|rx| match rx.try_recv() {
            Ok(Ok(_)) => false,
            Ok(Err(r)) => {
                log::warn!("a write to the conversation was refused: {}", refusal_text(&r));
                chat.save_error = Some(refusal_text(&r));
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => {
                chat.save_error = Some(refusal_text(&Refusal::Failed(tr("the project did not answer"))));
                false
            }
        });
    };
    if let Some(c) = shell.chat_panel.chat.as_mut() {
        take(c);
    }
    for tab in shell.tabs.iter_mut() {
        if let Some(c) = tab.parked.as_mut().and_then(|p| p.chat_panel.chat.as_mut()) {
            take(c);
        }
    }
    if let Some(rx) = &shell.chat_panel.listing {
        match rx.try_recv() {
            Ok(Err(why)) if matches!(shell.chat_panel.history, Some(Ok(_))) => {
                log::warn!("the conversations could not be listed again: {why}");
                shell.chat_panel.writing_off = Some(why);
                shell.chat_panel.listing = None;
            }
            Ok(list) => {
                shell.chat_panel.writing_off = None;
                shell.chat_panel.history = Some(list);
                shell.chat_panel.listing = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                shell.chat_panel.history = Some(Err(tr("the project did not answer")));
                shell.chat_panel.listing = None;
            }
        }
    }
    if let Some((id, rx)) = shell.chat_panel.loading.take() {
        match rx.try_recv() {
            Ok(Ok(_)) if shell.chat_panel.chat.as_ref().is_some_and(Chat::busy) => {}
            Ok(Ok(stored)) => {
                retire(shell);
                let mut chat = from_stored(stored, &shell.chat_panel.spans);
                if let Some(at) = shell.chats.letting_go.iter().position(|(k, _)| *k == chat.key) {
                    shell.chats.letting_go.remove(at);
                    chat.session = Session::Ending;
                }
                shell.chat_panel.chat = Some(chat);
                if !std::mem::take(&mut shell.chat_panel.loading_stays) {
                    shell.chat_panel.view = View::Conversation;
                }
                shell.chat_panel.follow = true;
            }
            Ok(Err(why)) => {
                shell.chat_panel.loading_stays = false;
                shell.chat_panel.load_error = Some(fmt(&tr("This conversation cannot be read: {why}"), &[("why", &why)]));
            }
            Err(TryRecvError::Empty) => shell.chat_panel.loading = Some((id, rx)),
            Err(TryRecvError::Disconnected) => {
                shell.chat_panel.loading_stays = false;
                shell.chat_panel.load_error = Some(tr("the project did not answer"));
            }
        }
    }
}

fn track_undo(shell: &mut Shell) {
    let Some((history, revision)) = shell.session.as_ref().map(|s| (s.history(), s.revision())) else { return };
    let out = Out::shown(shell);
    let Some(chat) = shell.chat_panel.chat.as_mut() else { return };
    let mut moves = Vec::new();
    for turn in chat.turns.iter_mut() {
        let Some(change) = turn.change.as_mut() else { continue };
        let Some(span) = change.span.filter(|s| s.history == history && s.before != s.after) else { continue };
        let to = match change.state {
            ChangeState::Applied if revision == span.before => ChangeState::Undone,
            ChangeState::Undone if revision == span.after => ChangeState::Applied,
            _ => continue,
        };
        change.state = to;
        moves.push((turn.id, to));
    }
    for turn in chat.turns.iter() {
        if let Some(span) = turn.change.as_ref().and_then(|c| c.span) {
            shell.chat_panel.spans.insert(turn.id, span);
        }
    }
    if !moves.is_empty() {
        out.write(chat, Write::States { moves, now: out.clock.now });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoRefusal {
    NotApplied,
    ProjectClosed,
    Viewing,
    HistoryGone,
    ChangedDuring,
    ChangedAfter,
}

impl UndoRefusal {
    pub fn words(self) -> String {
        match self {
            UndoRefusal::NotApplied => String::new(),
            UndoRefusal::ProjectClosed => tr("The undo history ends when the project closes, so these changes can no longer be undone here."),
            UndoRefusal::Viewing => tr("Back to current work to undo these changes."),
            UndoRefusal::HistoryGone => tr("The undo history no longer holds this turn's changes, so they can no longer be undone here."),
            UndoRefusal::ChangedDuring => tr("The model changed during this turn, so its changes can no longer be undone on their own."),
            UndoRefusal::ChangedAfter => tr("The model changed after this turn, so its changes can no longer be undone on their own."),
        }
    }
}

pub fn undo_refusal(shell: &Shell, origin: Option<&str>, turn: &Turn) -> Option<UndoRefusal> {
    let change = turn.change.as_ref()?;
    if change.state != ChangeState::Applied {
        return Some(UndoRefusal::NotApplied);
    }
    let Some(span) = change.span else { return Some(UndoRefusal::ProjectClosed) };
    if shell.viewing().is_some() {
        return Some(UndoRefusal::Viewing);
    }
    let Some(s) = shell.session.as_ref().filter(|s| s.history() == span.history) else { return Some(UndoRefusal::HistoryGone) };
    let at_end = s.revision() == span.after;
    if span.steps == 1 && at_end && s.undo_revision() == Some(span.before) && origin.is_some() && s.undo_origin() == origin {
        return None;
    }
    Some(if span.steps > 1 {
        UndoRefusal::ChangedDuring
    } else if !at_end {
        UndoRefusal::ChangedAfter
    } else {
        UndoRefusal::HistoryGone
    })
}

pub fn undo_turn(shell: &mut Shell, turn: Uuid) {
    let Some(chat) = shell.chat_panel.chat.as_ref() else { return };
    let ok = chat.turns.iter().find(|t| t.id == turn).is_some_and(|t| undo_refusal(shell, chat.origin.as_deref(), t).is_none());
    if !ok {
        return;
    }
    if let Some(s) = shell.session.as_mut()
        && let Err(e) = s.undo()
    {
        log::warn!("the turn's changes could not be undone: {e}");
    }
    track_undo(shell);
}

pub(crate) fn waiting(shell: &Shell) -> bool {
    busy(&shell.chat_panel) || shell.tabs.iter().any(|t| t.parked.as_ref().is_some_and(|p| busy(&p.chat_panel)))
}

fn busy(p: &Panel) -> bool {
    let stopping = |c: &Chat| c.turns.last().is_some_and(|t| t.stopping);
    p.chat.as_ref().is_some_and(|c| c.step.busy() || !c.writes.is_empty() || !c.chip_writes.is_empty() || stopping(c))
        || p.listing.is_some()
        || p.loading.is_some()
}

pub(crate) fn settled(shell: &Shell) -> bool {
    !busy(&shell.chat_panel) && !shell.project.as_ref().is_some_and(|p| crate::chat_delete::under_way(shell, &p.path))
}

pub(crate) fn turn_running(shell: &Shell) -> bool {
    shell.chat_panel.chat.as_ref().is_some_and(|c| c.turns.last().is_some_and(|t| t.state == TurnState::Running))
}

pub(crate) fn leaving(shell: &mut Shell) {
    if turn_running(shell) {
        stop(shell);
    }
    if let Some(c) = shell.chat_panel.chat.as_mut() {
        c.queued = None;
    }
    shell.chat_panel.menu = false;
    shell.chat_panel.link = None;
    shell.chat_panel.ask = None;
    shell.chat_panel.row_menu = None;
    if let Some(path) = shell.project.as_ref().map(|p| p.path.clone()) {
        for d in shell.chats.deletions.iter_mut().filter(|d| d.project == path) {
            d.until = None;
        }
    }
}

pub(crate) fn branch_changed(shell: &mut Shell) {
    retire(shell);
    let draft = std::mem::take(&mut shell.chat_panel.draft);
    let view = shell.chat_panel.view;
    shell.chat_panel = Panel { draft, view, ..Panel::default() };
    if let Some(path) = shell.project.as_ref().map(|p| p.path.clone()) {
        crate::chat_delete::settle(shell, Some(&path));
    }
}

pub(crate) fn closing(shell: &mut Shell, chat: Option<(String, Option<String>)>) {
    if let Some((key, origin)) = chat {
        let running = shell.chats.running(&key);
        let_go(shell, key, origin, running);
    }
}

pub(crate) fn gate(shell: &Shell, origin: Option<&str>, conversation: Option<&str>, method: &str, params: &Value) -> Result<(), String> {
    if origin.is_none() && conversation.is_none() {
        return Ok(());
    }
    let origin = origin.unwrap_or_default();
    let is_it = |c: &Chat| match conversation {
        Some(key) => c.key == key,
        None => c.origin.as_deref() == Some(origin),
    };
    let mine = |p: &Panel| p.chat.as_ref().is_some_and(is_it);
    let parked = shell.tabs.iter().filter_map(|t| t.parked.as_ref()).filter(|p| mine(&p.chat_panel)).collect::<Vec<_>>();
    let program_ends = |p: &Panel| mine(p) && p.chat.as_ref().is_some_and(|c| c.session == Session::Ending);
    let ending = shell.chats.letting_go.iter().any(|(k, o)| match conversation {
        Some(key) => k == key,
        None => o.as_deref() == Some(origin),
    }) || program_ends(&shell.chat_panel)
        || parked.iter().any(|p| program_ends(&p.chat_panel));
    let known = mine(&shell.chat_panel) || !parked.is_empty() || ending;
    if !known {
        let label_known = |p: &Panel| p.chat.as_ref().is_some_and(|c| c.origin.as_deref() == Some(origin));
        let taken = label_known(&shell.chat_panel)
            || shell.tabs.iter().filter_map(|t| t.parked.as_ref()).any(|p| label_known(&p.chat_panel))
            || shell.chats.letting_go.iter().any(|(_, o)| o.as_deref() == Some(origin));
        if conversation.is_some() && taken {
            return Err(fmt(
                &tr("this token's conversation is not one Archforge knows; the label {label} belongs to another conversation here"),
                &[("label", &format!("{origin:?}"))],
            ));
        }
        return Ok(());
    }
    let found = shell.chat_panel.chat.as_ref().filter(|c| is_it(c)).and_then(|c| c.origin.as_deref());
    let label = found.unwrap_or(origin);
    let running = |p: &Panel| p.chat.as_ref().is_some_and(|c| is_it(c) && c.turns.last().is_some_and(|t| t.state == TurnState::Running));
    let who = if label.is_empty() { conversation.unwrap_or_default() } else { label };
    if ending {
        return Err(fmt(
            &tr("the conversation {who} is being ended; nothing more runs in its name until its program has ended"),
            &[("who", &format!("{who:?}"))],
        ));
    }
    if !running(&shell.chat_panel) || parked.iter().any(|p| running(&p.chat_panel)) {
        return Err(fmt(&tr("the conversation {who} has no turn running in the project shown in Archforge"), &[("who", &format!("{who:?}"))]));
    }
    let command = params.get("command").and_then(Value::as_str);
    let undo = method == "engine.undo" || (method == "engine.execute" && command == Some("edit.undo"));
    let redo = method == "engine.redo" || (method == "engine.execute" && command == Some("edit.redo"));
    let session = shell.session.as_ref();
    if undo && session.is_none_or(|s| !s.undo_in_group(label)) {
        return Err(fmt(
            &tr("the conversation {who} may undo only its own changes in this turn, and the step on top is not one"),
            &[("who", &format!("{label:?}"))],
        ));
    }
    if redo && session.is_none_or(|s| !s.redo_in_group(label)) {
        return Err(fmt(
            &tr("the conversation {who} may redo only its own changes in this turn, and the step to redo is not one"),
            &[("who", &format!("{label:?}"))],
        ));
    }
    Ok(())
}

pub(crate) struct Before {
    steps: Vec<StepBefore>,
}

struct StepBefore {
    command: Option<String>,
    targets: Vec<Anchor>,
    detail: Option<String>,
    query: bool,
    params: Value,
}

fn ids_in(v: &Value) -> Vec<Uuid> {
    let mut out = Vec::new();
    let mut stack = vec![v];
    let mut walked = 0usize;
    while let Some(v) = stack.pop() {
        walked += 1;
        if walked > MAX_WALK || out.len() >= MAX_FOUND {
            break;
        }
        match v {
            Value::String(s) if s.len() == 36 => {
                if let Some(id) = Uuid::parse(s)
                    && !out.contains(&id)
                {
                    out.push(id);
                }
            }
            Value::Array(a) => stack.extend(a.iter().rev()),
            Value::Object(m) => stack.extend(m.values().rev()),
            _ => {}
        }
    }
    out
}

fn aspect(params: &Value) -> Option<String> {
    let m = params.as_object()?;
    if let Some(p) = m.get("property").and_then(Value::as_str) {
        return Some(p.chars().take(64).collect());
    }
    m.iter()
        .find(|(k, v)| ids_in(v).is_empty() && !matches!(k.as_str(), "coalesce" | "index" | "at" | "x" | "y" | "position"))
        .map(|(k, _)| k.chars().take(64).collect())
}

fn aspect_of(command: Option<&str>, params: &Value) -> Option<String> {
    if command.is_some_and(|c| c.ends_with(".describe")) {
        return Some("description".into());
    }
    aspect(params)
}

pub(crate) fn before(shell: &Shell, method: &str, params: &Value, origin: Option<&str>) -> Option<Before> {
    let origin = origin?;
    let chat = shell.chat_panel.chat.as_ref().filter(|c| c.origin.as_deref() == Some(origin))?;
    chat.turns.last().filter(|t| t.state == TurnState::Running)?;
    let session = shell.session.as_ref();
    let step = |command: Option<&str>, p: &Value| -> StepBefore {
        let targets = match session {
            Some(s) => ids_in(p).into_iter().take(50).filter_map(|id| anchor(shell, s.doc(), id, AnchorRole::Target)).collect(),
            None => Vec::new(),
        };
        let query = command.and_then(|c| session.and_then(|s| s.registry().is_query(c))).unwrap_or(true);
        StepBefore { command: command.map(|c| c.chars().take(128).collect()), targets, detail: aspect_of(command, p), query, params: p.clone() }
    };
    let steps = match method {
        "engine.execute" => {
            let command = params.get("command").and_then(Value::as_str);
            vec![step(command, params.get("params").unwrap_or(&Value::Null))]
        }
        "engine.batch" => params
            .get("steps")
            .and_then(Value::as_array)
            .map(|steps| {
                steps
                    .iter()
                    .take(crate::control::MAX_STEPS)
                    .map(|s| step(s.get("command").and_then(Value::as_str), s.get("params").unwrap_or(&Value::Null)))
                    .collect()
            })
            .unwrap_or_default(),
        "engine.commands" | "engine.describe" | "ui.inspect" | "app.saved" => return None,
        _ => vec![StepBefore {
            command: None,
            targets: Vec::new(),
            detail: None,
            query: !matches!(method, "engine.undo" | "engine.redo" | "app.save"),
            params: Value::Null,
        }],
    };
    Some(Before { steps })
}

fn json_text(v: &Value) -> Option<String> {
    serde_json::to_string(v).ok().map(|s| cut(&s, CALL_BYTES).to_string())
}

pub(crate) fn after(shell: &mut Shell, method: &str, before: Before, answer: &Result<Value, String>, refused: bool) {
    let out = Out::shown(shell);
    let status = match (answer, refused) {
        (Ok(_), _) => ToolStatus::Done,
        (Err(_), true) => ToolStatus::Refused,
        (Err(_), false) => ToolStatus::Failed,
    };
    let results: Vec<Value> = match (method, answer) {
        ("engine.execute", Ok(v)) => vec![v.get("result").cloned().unwrap_or(Value::Null)],
        ("engine.batch", Ok(v)) => v.get("results").and_then(Value::as_array).cloned().unwrap_or_default(),
        (_, Ok(v)) => vec![v.clone()],
        _ => Vec::new(),
    };
    let mut rows = Vec::new();
    for (n, step) in before.steps.into_iter().enumerate() {
        let result = results.get(n);
        let changed = status == ToolStatus::Done && !step.query;
        let mut anchors = step.targets;
        if changed
            && crate::chat_words::verb(step.command.as_deref(), true, ToolStatus::Done) == crate::chat_words::Verb::Added
            && let (Some(r), Some(s)) = (result, shell.session.as_ref())
        {
            let made = r.get("id").and_then(Value::as_str).and_then(Uuid::parse).and_then(|id| anchor(shell, s.doc(), id, AnchorRole::Target));
            if let Some(made) = made {
                anchors = vec![made];
            }
        }
        let mut count = None;
        if status == ToolStatus::Done
            && step.query
            && let (Some(r), Some(s)) = (result, shell.session.as_ref())
        {
            let about: BTreeSet<Uuid> = anchors.iter().map(|a| a.element).collect();
            let named: Vec<Anchor> = ids_in(r)
                .into_iter()
                .filter(|id| !about.contains(id))
                .filter_map(|id| anchor(shell, s.doc(), id, AnchorRole::Read))
                .filter(|a| crate::chat_words::counted(shell.notation_uis, &a.metaclass))
                .collect();
            count = Some(u32::try_from(named.len()).unwrap_or(u32::MAX));
            anchors.extend(named.into_iter().take(READ_ANCHORS));
        }
        let size: usize = anchors.iter().map(|a| a.metaclass.len() + a.name.as_ref().map_or(0, String::len) + 48).sum();
        let held = shell.chat_panel.chat.as_ref().map_or(0, |c| c.held);
        if held.saturating_add(size) > MAX_HELD {
            anchors.retain(|a| a.role == AnchorRole::Target);
        }
        if let Some(c) = shell.chat_panel.chat.as_mut() {
            c.held = c.held.saturating_add(anchors.iter().map(|a| a.metaclass.len() + a.name.as_ref().map_or(0, String::len) + 48).sum());
        }
        let facts = ToolFacts {
            tool: method.to_string(),
            command: step.command,
            detail: step.detail,
            status,
            changed_model: changed,
            element_count: count,
            anchors,
        };
        let error = answer.as_ref().err().map(|e| cut(e, 1024).to_string());
        rows.push((facts, json_text(&step.params), result.and_then(json_text), error));
    }
    let Some(chat) = shell.chat_panel.chat.as_mut() else { return };
    let mut writes = Vec::new();
    if let Some(turn) = chat.turns.last_mut().filter(|t| t.state == TurnState::Running) {
        for (facts, arguments, result, error) in rows {
            if turn.items.len() >= MAX_ROWS {
                turn.rows_dropped = turn.rows_dropped.saturating_add(1);
                continue;
            }
            let Some(id) = out.id() else { continue };
            turn.items.push(Item::Tool(facts.clone()));
            writes.push(Write::Tool { id, turn: turn.id, facts, arguments, result, error, now: out.clock.now });
        }
    }
    for w in writes {
        out.write(chat, w);
    }
    shell.chat_panel.follow |= shell.chat_panel.at_end;
}
