pub mod actions;
pub mod ai_agents;
pub mod appearance;
mod branch_ask;
pub mod canvas;
mod change_view;
pub mod chat;
pub mod chat_delete;
#[cfg(any(test, feature = "testing"))]
pub mod chat_fixture;
pub mod chat_markdown;
pub mod chat_panel;
pub mod chat_store;
mod chat_view;
pub mod chat_words;
mod clock;
pub mod close_ask;
pub mod control;
mod cx;
mod diagram_context;
pub mod diagram_delete;
pub mod diagrams;
mod edit_menu;
pub mod editing;
mod effective_open;
mod effective_sources;
mod effective_view;
pub mod explorer;
mod field_keys;
pub mod fonts;
pub mod generate;
pub mod hold;
pub mod home;
pub mod home_search;
pub mod i18n;
mod invalid_model;
mod kinds;
mod leaving;
pub mod markdown;
mod menu_bar;
pub mod model_menu;
pub mod model_words;
pub mod new_diagram_owner;
pub mod new_project;
mod notation_ui;
mod open_requests;
pub mod panels;
pub mod problems;
mod project_search;
pub mod replace;
mod restore_ask;
pub mod save_version;
pub mod settings;
mod settings_agents;
pub mod skill_tab;
pub mod state;
pub mod support;
mod switch_ask;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod theme;
pub mod ux;
pub mod version_chip;
mod version_details;
mod version_load;
pub mod versions;
pub mod view_menu;
mod viewing;
mod whole;
pub mod workspace;

pub use archforge_shell_api::widgets;
pub use fonts::{FontEntry, FontSource};
pub use state::UiState;

#[derive(Default)]
pub struct Services {
    pub fonts: Option<std::sync::Arc<dyn FontSource>>,
    pub projects_folder: Option<Folder>,
    pub projects: Option<std::sync::Arc<dyn ProjectHost>>,
    pub ids: Option<std::sync::Arc<dyn Fn() -> archforge_mof::Uuid + Send + Sync>>,
    pub pick_project: Option<std::sync::Arc<dyn Fn(Option<&std::path::Path>) -> std::sync::mpsc::Receiver<Picked> + Send + Sync>>,
    pub find_projects: Option<std::sync::Arc<FindProjects>>,
    pub pick_folder: Option<std::sync::Arc<dyn Fn(&str) -> std::sync::mpsc::Receiver<Picked> + Send + Sync>>,
    pub picker_unavailable: Option<std::sync::Arc<dyn Fn() -> Option<String> + Send + Sync>>,
    pub withdraw_pick: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    pub support: support::Destinations,
    pub agents: Option<std::sync::Arc<dyn ai_agents::AgentHost>>,
    pub chats: Option<std::sync::Arc<dyn chat_store::ChatStore>>,
    pub clock: Option<std::sync::Arc<dyn Fn() -> chat_words::Clock + Send + Sync>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    Folder(std::path::PathBuf),
    Nothing,
    Unavailable(String),
}

impl Picked {
    pub fn at_once(folder: Option<std::path::PathBuf>) -> std::sync::mpsc::Receiver<Picked> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(folder.map_or(Picked::Nothing, Picked::Folder));
        rx
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    Open,
    Pin,
    Location,
}

pub type FindProjects = dyn Fn(Vec<std::path::PathBuf>, Box<dyn Fn() + Send>) -> std::sync::mpsc::Receiver<Vec<FoundProject>> + Send + Sync;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundProject {
    pub path: std::path::PathBuf,
    pub folder: usize,
    pub within: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Writing {
    pub pending: bool,
    pub error: Option<WriteError>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    ChangedOutside,
    Failed(String),
}

impl WriteError {
    pub fn changed_outside() -> [String; 2] {
        [
            i18n::tr("Archforge stopped saving, because the project was changed outside it."),
            i18n::tr("New branch… keeps your work. To go on with the changed project, close it and open it again."),
        ]
    }

    pub fn words(&self) -> String {
        match self {
            WriteError::ChangedOutside => Self::changed_outside().join(" "),
            WriteError::Failed(why) => why.clone(),
        }
    }
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::ChangedOutside => f.write_str("the project was changed outside Archforge"),
            WriteError::Failed(why) => f.write_str(why),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionReadError {
    Unavailable,
    Shape,
    TooLarge,
    Failed(String),
}

impl std::fmt::Display for VersionReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unavailable => f.write_str(&i18n::tr("It isn't a version of this branch.")),
            Self::Shape => f.write_str(&i18n::tr("Made with a newer Archforge.")),
            Self::TooLarge => f.write_str(&i18n::tr("Its model is larger than Archforge reads.")),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for VersionReadError {}

impl From<String> for VersionReadError {
    fn from(why: String) -> Self {
        Self::Failed(why)
    }
}

pub type Repair = Box<dyn Fn(&mut archforge_mof::Store) + Send>;

pub type VersionRead = Result<std::sync::Arc<archforge_mof::rows::Rows>, VersionReadError>;

pub struct BranchSwitch {
    pub read: std::sync::mpsc::Receiver<VersionRead>,
    pub unsaved: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub job: replace::Job,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchEntry {
    pub name: String,
    pub shown: String,
    pub current: bool,
    pub unsaved: bool,
    pub latest: Option<String>,
    pub latest_version: Option<String>,
}

pub trait ProjectHost: Send + Sync {
    fn create(&self, folder: &std::path::Path, name: &str) -> std::sync::mpsc::Receiver<Result<Opened, CreateError>>;

    fn open_on(&self, path: &std::path::Path, _branch: Option<&str>) -> std::sync::mpsc::Receiver<Result<Opened, CreateError>> {
        self.open(path)
    }

    fn delete_branch(&self, _path: &std::path::Path, _branch: &str) -> std::sync::mpsc::Receiver<Result<Vec<archforge_mof::Uuid>, BranchNotDeleted>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(BranchNotDeleted::Failed("this host deletes no branches".into())));
        rx
    }

    fn open(&self, _path: &std::path::Path) -> std::sync::mpsc::Receiver<Result<Opened, CreateError>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(CreateError::Failed { detail: "this host opens no projects".into() }));
        rx
    }

    fn write(&self, _project: &std::path::Path, _rows: archforge_mof::rows::Rows) {}

    fn write_model(&self, project: &std::path::Path, model: archforge_mof::Frozen, notations: &'static archforge_notations::Notations) {
        let (tables, junctions) = notations.storage();
        match model.rows(&tables, &junctions) {
            Ok(rows) => self.write(project, rows),
            Err(e) => log::error!("the model could not be turned into rows to save: {e}"),
        }
    }

    fn save(&self, _project: &std::path::Path, _description: Option<String>, _by: SavedBy) -> std::sync::mpsc::Receiver<Result<Saved, SaveError>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(SaveError::Failed("this host saves no projects".into())));
        rx
    }

    fn versions(&self, _project: &std::path::Path, _after: Option<String>, _limit: usize) -> std::sync::mpsc::Receiver<Result<VersionsPage, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err("this host keeps no versions".into()));
        rx
    }

    fn restore_job(&self, _project: &std::path::Path, _commit: String, _dates: (String, String), _by: SavedBy, _repair: Repair) -> replace::Job {
        let (failed, answer) = std::sync::mpsc::channel();
        let _ = failed.send(Err(replace::JobFailure::Failed("this host keeps no versions".into())));
        let (unread, read) = std::sync::mpsc::channel();
        let _ = unread.send(Err("this host keeps no versions".to_string()));
        replace::Job { run: Box::new(move || answer), read_back: Box::new(move || read) }
    }

    fn current_branch(&self, _project: &std::path::Path) -> Option<String> {
        None
    }

    fn begin_branch_switch(&self, _project: &std::path::Path, _branch: String) -> Result<BranchSwitch, String> {
        Err("this host keeps no branches".to_string())
    }

    fn branches(&self, _project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(Vec<BranchEntry>, bool), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Ok((Vec::new(), false)));
        rx
    }

    fn branch_shown(&self, stored: &str) -> String {
        stored.to_string()
    }

    fn branch_name(&self, _typed: &str) -> Result<String, String> {
        Err("this host keeps no branches".to_string())
    }

    fn create_branch(&self, _path: &std::path::Path, _name: &str, _start: Option<&str>) -> std::sync::mpsc::Receiver<Result<(), BranchRefused>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(BranchRefused::Failed("this host keeps no branches".into())));
        rx
    }

    fn create_branch_from_saved(
        &self,
        path: &std::path::Path,
        name: &str,
        _model: archforge_mof::Frozen,
        _notations: &'static archforge_notations::Notations,
    ) -> std::sync::mpsc::Receiver<Result<(), BranchRefused>> {
        self.create_branch(path, name, None)
    }

    fn rename_branch(&self, _path: &std::path::Path, _from: &str, _to: &str) -> std::sync::mpsc::Receiver<Result<(), BranchRefused>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(BranchRefused::Failed("this host keeps no branches".into())));
        rx
    }

    fn branch_counts(&self, _path: &std::path::Path, _branch: &str) -> std::sync::mpsc::Receiver<Result<BranchCounts, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err("this host keeps no branches".into()));
        rx
    }

    fn read_version(&self, _project: &std::path::Path, _commit: String) -> std::sync::mpsc::Receiver<VersionRead> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err("this host keeps no versions".to_string().into()));
        rx
    }

    fn read_branch_version(&self, _project: &std::path::Path, _branch: &str, _commit: String) -> std::sync::mpsc::Receiver<VersionRead> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(VersionReadError::Unavailable));
        rx
    }

    fn writing(&self, _project: &std::path::Path) -> Writing {
        Writing::default()
    }

    fn discard_and_close(&self, _project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Ok(()));
        rx
    }

    fn close_without_writing(&self, _project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Ok(()));
        rx
    }

    fn find_dolt(&self) -> std::sync::mpsc::Receiver<Result<(), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Ok(()));
        rx
    }

    fn close(&self, _project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Ok(()));
        rx
    }
}

pub const MAX_TABS: usize = 8;

pub struct Tab {
    pub path: std::path::PathBuf,
    pub name: String,
    parked: Option<Box<Parked>>,
    closing: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    pub close_error: Option<CloseError>,
    notice_read: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseError {
    ValueUnkept,
    Said(String),
}

impl CloseError {
    pub fn words(&self) -> String {
        match self {
            CloseError::ValueUnkept => i18n::tr("A value typed in Properties is not kept yet. Enter or correct it, or press Escape in its field."),
            CloseError::Said(why) => why.clone(),
        }
    }
}

impl Tab {
    pub fn closing(&self) -> bool {
        self.closing.is_some()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VersionEntry {
    pub hash: String,
    pub description: Option<String>,
    pub author: Option<String>,
    pub by_agent: bool,
    pub date: String,
    pub previous: Option<String>,
    pub shared: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VersionsPage {
    pub versions: Vec<VersionEntry>,
    pub more: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedBy {
    Person(String),
    Agent(Option<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    Version { hash: Option<String> },
    NothingNew,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionAfter {
    None,
    Made(String),
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    Changed,
    BranchChanged,
    ChangedOutside,
    Failed(String),
    Commit { why: String, version: VersionAfter },
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Changed => f.write_str("the model changed after it was reviewed"),
            SaveError::BranchChanged => f.write_str("the branch changed before the save ran"),
            SaveError::ChangedOutside => WriteError::ChangedOutside.fmt(f),
            SaveError::Failed(why) | SaveError::Commit { why, .. } => f.write_str(why),
        }
    }
}

type Saving = (std::sync::mpsc::Receiver<Result<Saved, SaveError>>, u64, u64);

const SAVES_KEPT: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub enum SaveState {
    Running,
    Saved(u64),
    Failed(String),
    Unknown,
    Forgotten,
}

fn save_error_words(e: SaveError) -> String {
    use crate::i18n::{fmt, tr};
    match e {
        SaveError::Changed => tr("The project changed after you reviewed it, so nothing was saved. Review the changes and save again."),
        SaveError::BranchChanged => tr("The branch changed before this save could run, so nothing was saved."),
        SaveError::ChangedOutside => WriteError::ChangedOutside.words(),
        SaveError::Failed(why) => why,
        SaveError::Commit { why, version: VersionAfter::None } => fmt(&tr("No version was made: {why}"), &[("why", &why)]),
        SaveError::Commit { why, version: VersionAfter::Made(_) } => {
            fmt(&tr("A version was made, even though saving reported an error: {why}"), &[("why", &why)])
        }
        SaveError::Commit { why, version: VersionAfter::Unknown } => {
            fmt(&tr("Archforge can't tell whether a version was made: {why}. It is safe to save again."), &[("why", &why)])
        }
    }
}

fn poll_save(
    saving: &mut Option<Saving>,
    session: Option<&mut archforge_notations::Session>,
    save_error: &mut Option<String>,
) -> Option<(u64, SaveState)> {
    let (rx, revision, ticket) = saving.as_ref()?;
    let (revision, ticket) = (*revision, *ticket);
    let outcome = match rx.try_recv() {
        Ok(Ok(_)) => {
            if let Some(s) = session
                && let Err(e) = s.mark_saved_at(revision)
            {
                log::warn!("the session could not be marked saved: {e}");
            }
            SaveState::Saved(revision)
        }
        Ok(Err(e)) => {
            let told = e != SaveError::ChangedOutside;
            let e = save_error_words(e);
            *save_error = told.then(|| e.clone());
            SaveState::Failed(e)
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => return None,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            let e =
                crate::i18n::tr("The save stopped without an answer, so Archforge can't tell whether a version was made. It is safe to save again.");
            *save_error = Some(e.clone());
            SaveState::Failed(e)
        }
    };
    *saving = None;
    Some((ticket, outcome))
}

pub(crate) struct Parked {
    project: Opened,
    session: Option<archforge_notations::Session>,
    session_error: Option<SessionError>,
    adopted: Option<std::path::PathBuf>,
    written: Option<u64>,
    saving: Option<Saving>,
    save_error: Option<String>,
    explorer: explorer::State,
    diagrams: diagrams::State,
    canvas: canvas::State,
    panels: panels::State,
    notation_states: notation_ui::NotationStates,
    problems: problems::Kept,
    pub(crate) chat_panel: chat_panel::Panel,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Opened {
    pub name: String,
    pub path: std::path::PathBuf,
    pub model: Option<std::sync::Arc<archforge_mof::rows::Rows>>,
    pub unsaved: bool,
    pub notice: Option<BranchNotice>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchNotice {
    Gone { name: String },
    CannotOpen { name: String, why: String },
}

impl BranchNotice {
    pub fn words(&self) -> String {
        match self {
            BranchNotice::Gone { name } => crate::i18n::fmt(&crate::i18n::tr("The branch {name} is no longer in this project"), &[("name", name)]),
            BranchNotice::CannotOpen { name, why } => {
                crate::i18n::fmt(&crate::i18n::tr("The branch {name} could not be opened: {why}"), &[("name", name), ("why", why)])
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchNotDeleted {
    Unclear(String),
    Moved,
    InUse,
    Failed(String),
}

impl std::fmt::Display for BranchNotDeleted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BranchNotDeleted::Unclear(why) => write!(f, "whether the branch went cannot be told: {why}"),
            BranchNotDeleted::Moved => f.write_str("the project moved or closed after this was asked for"),
            BranchNotDeleted::InUse => f.write_str("another program is using the branch"),
            BranchNotDeleted::Failed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for BranchNotDeleted {}

impl From<BranchNotDeleted> for BranchRefused {
    fn from(not: BranchNotDeleted) -> Self {
        match not {
            BranchNotDeleted::Unclear(why) => BranchRefused::Unclear(why),
            BranchNotDeleted::Moved => BranchRefused::Moved,
            BranchNotDeleted::InUse => BranchRefused::InUse,
            BranchNotDeleted::Failed(why) => BranchRefused::Failed(why),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchCounts {
    pub versions_only_here: u64,
    pub conversations: u64,
    pub unsaved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchRefused {
    Taken,
    NotCleanedUp,
    Moved,
    InUse,
    Unclear(String),
    Failed(String),
}

impl std::fmt::Display for BranchRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BranchRefused::Taken => f.write_str("a branch of that name exists"),
            BranchRefused::NotCleanedUp => f.write_str("the last new branch is not cleaned up yet"),
            BranchRefused::Moved => f.write_str("the project moved or closed after this was asked for"),
            BranchRefused::InUse => f.write_str("another program is using the branch"),
            BranchRefused::Unclear(why) => write!(f, "whether it happened cannot be told: {why}"),
            BranchRefused::Failed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for BranchRefused {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateError {
    BadName,
    NameTaken,
    Unfinished,
    FolderUnusable { detail: String },
    DoltMissing { detail: String },
    Failed { detail: String },
    UnsupportedKinds { kinds: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    NoIdSource,
    UnsupportedKinds { kinds: Vec<String> },
    Engine(String),
}

impl From<archforge_notations::OpenError> for SessionError {
    fn from(e: archforge_notations::OpenError) -> SessionError {
        match e {
            archforge_notations::OpenError::UnknownKinds(refused) => SessionError::UnsupportedKinds { kinds: kinds_of(&refused) },
            broken @ archforge_notations::OpenError::BrokenBindings(_) => SessionError::Engine(broken.to_string()),
            archforge_notations::OpenError::Unreadable(why) => SessionError::Engine(why),
        }
    }
}

const KINDS_NAMED: usize = 3;
const KIND_BYTES: usize = 64;

fn named_kinds<'a>(kinds: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut named = Vec::new();
    for kind in kinds.filter(|k| !k.is_empty()) {
        if named.len() > KINDS_NAMED {
            break;
        }
        if !named.contains(&kind) {
            named.push(kind);
        }
    }
    named
}

fn kinds_of(refused: &archforge_notations::UnknownKinds) -> Vec<String> {
    named_kinds(refused.diagrams.iter().map(|d| d.kind.as_str())).into_iter().map(String::from).collect()
}

pub fn unsupported_kinds(kinds: &[String]) -> String {
    let named = named_kinds(kinds.iter().map(String::as_str));
    if named.is_empty() {
        return crate::i18n::tr("It holds diagrams whose kind Archforge does not support; create a new project to carry on.");
    }
    let mut list = named.iter().take(KINDS_NAMED).map(|k| crate::chat_panel::cut(k, KIND_BYTES)).collect::<Vec<_>>().join(", ");
    if named.len() > KINDS_NAMED {
        list.push_str(", …");
    }
    let sentence = crate::i18n::tr("It holds diagrams whose kind Archforge does not support ({kinds}); create a new project to carry on.");
    crate::i18n::fmt(&sentence, &[("kinds", &list)])
}

pub(crate) fn open_refusal(e: archforge_notations::OpenError) -> String {
    match e {
        archforge_notations::OpenError::UnknownKinds(refused) => unsupported_kinds(&kinds_of(&refused)),
        broken @ archforge_notations::OpenError::BrokenBindings(_) => broken.to_string(),
        archforge_notations::OpenError::Unreadable(why) => why,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub path: std::path::PathBuf,
    pub names: Vec<String>,
}

pub(crate) const FOLDER_SEP: &str = " / ";

pub struct Shell {
    pub services: Services,
    pub state: UiState,
    pub frames: u64,
    pub(crate) registry: widgets::Registry,
    pub(crate) notations: &'static archforge_notations::Notations,
    pub(crate) kinds: &'static [&'static dyn kinds::DiagramKind],
    pub(crate) notation_uis: &'static [&'static dyn notation_ui::NotationUi],
    pub(crate) fonts: fonts::FontState,
    #[cfg(test)]
    pub(crate) font_notices: Vec<String>,
    applied_theme: Option<theme::ThemeKind>,
    last_title: String,
    pub top_inset: f32,
    pub in_window_menu: bool,
    pub(crate) menu_bar: menu_bar::Bar,
    pub home_search: home_search::Search,
    pub new_project: Option<new_project::Dialog>,
    pub settings: Option<settings::Dialog>,
    pub(crate) edit: edit_menu::Edit,
    pub about: Option<support::Dialog>,
    pub agents: ai_agents::State,
    pub chats: chat::State,
    pub chat_panel: chat_panel::Panel,
    pub tabs: Vec<Tab>,
    pub active: Option<usize>,
    pub project: Option<Opened>,
    pub session: Option<archforge_notations::Session>,
    pub session_error: Option<SessionError>,
    adopted: Option<std::path::PathBuf>,
    written: Option<u64>,
    saving: Option<Saving>,
    save_ticket: u64,
    saves: std::collections::VecDeque<(u64, SaveState)>,
    replacing: Option<replace::Replacing>,
    chat_answered: bool,
    loads: version_load::Loads,
    viewing: Option<Box<viewing::Viewing>>,
    holding: hold::Holding,
    opening: Option<std::sync::mpsc::Receiver<Result<Opened, CreateError>>>,
    dolt_check: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    dolt_asked: bool,
    pub dolt_missing: Option<String>,
    pub ask: Option<close_ask::Ask>,
    pub generate: Option<generate::Generate>,
    pub version_list: version_chip::List,
    quitting: bool,
    close_after_save: Vec<(std::path::PathBuf, u64)>,
    quit_confirmed: bool,
    pub save_error: Option<String>,
    pub open_error: Option<String>,
    pub picker_error: Option<String>,
    failures: u64,
    card_scrolls: Option<egui::Rect>,
    picking: Option<(Pick, std::sync::mpsc::Receiver<Picked>)>,
    pub explorer: explorer::State,
    pub diagrams: diagrams::State,
    pub versions: versions::State,
    pub canvas: canvas::State,
    pub(crate) flowed: Option<std::sync::Arc<effective_view::Flowed>>,
    pub panels: panels::State,
    pub(crate) panel_needs_room: bool,
    pub(crate) drawn_diagram: Option<archforge_mof::Uuid>,
    pub(crate) name_in_place: Option<editing::NameInPlace>,
    pub(crate) field_to_show: bool,
    pub(crate) edit_to_show: bool,
    pub(crate) source_rows: Option<std::sync::Arc<effective_sources::Rows>>,
    pub(crate) notation_states: notation_ui::NotationStates,
    pub(crate) markdown: egui_commonmark::CommonMarkCache,
    pub(crate) problems: problems::Kept,
    pub(crate) invalid_model: Option<invalid_model::Kept>,
    quit_requested: bool,
    pub(crate) control: Option<std::sync::mpsc::Receiver<control::ControlRequest>>,
    generation: control::SessionGeneration,
    pub(crate) own_agent_access: bool,
    pub(crate) egui: egui::Context,
}

pub(crate) fn typing_unkept(
    session: Option<&archforge_notations::Session>,
    panels: &panels::State,
    canvas: &canvas::State,
    notations: &notation_ui::NotationStates,
) -> bool {
    panels::description_pending(panels) || !skill_tab::unkept(canvas).is_empty() || session.is_some_and(|s| notations.unkept(s.doc()))
}

impl Shell {
    pub fn new(
        services: Services,
        notations: &'static archforge_notations::Notations,
        screens: &'static archforge_shell_api::screens::ScreensRegistry,
    ) -> Self {
        let notation_uis = screens.notation_uis();
        i18n::register_notations(screens.catalogues());
        Self {
            services,
            state: UiState::default(),
            frames: 0,
            registry: widgets::Registry::default(),
            notations,
            kinds: screens.kinds(),
            notation_uis,
            fonts: fonts::FontState::default(),
            #[cfg(test)]
            font_notices: Vec::new(),
            version_list: version_chip::List::default(),
            applied_theme: None,
            last_title: String::new(),
            top_inset: 0.0,
            in_window_menu: false,
            menu_bar: menu_bar::Bar::default(),
            home_search: home_search::Search::default(),
            new_project: None,
            settings: None,
            edit: edit_menu::Edit::default(),
            about: None,
            agents: ai_agents::State::default(),
            chats: chat::State::default(),
            chat_panel: chat_panel::Panel::default(),
            tabs: Vec::new(),
            active: None,
            project: None,
            session: None,
            session_error: None,
            adopted: None,
            written: None,
            saving: None,
            save_ticket: 0,
            saves: std::collections::VecDeque::new(),
            replacing: None,
            chat_answered: false,
            loads: Default::default(),
            viewing: None,
            holding: hold::Holding::default(),
            opening: None,
            dolt_check: None,
            dolt_asked: false,
            dolt_missing: None,
            ask: None,
            generate: None,
            quitting: false,
            close_after_save: Vec::new(),
            quit_confirmed: false,
            save_error: None,
            open_error: None,
            picker_error: None,
            failures: 0,
            card_scrolls: None,
            picking: None,
            explorer: explorer::State::default(),
            diagrams: diagrams::State::default(),
            versions: versions::State::default(),
            canvas: canvas::State::default(),
            panels: panels::State::default(),
            panel_needs_room: false,
            drawn_diagram: None,
            name_in_place: None,
            field_to_show: false,
            edit_to_show: false,
            notation_states: notation_ui::NotationStates::new(notation_uis),
            markdown: Default::default(),
            flowed: None,
            source_rows: None,
            problems: Default::default(),
            invalid_model: None,
            quit_requested: false,
            control: None,
            generation: control::SessionGeneration::default(),
            own_agent_access: false,
            egui: egui::Context::default(),
        }
    }

    pub fn open_project(&mut self, opened: Opened) {
        if self.is_held() {
            self.remember(hold::Waiting::Opened(Box::new(opened)));
            return;
        }
        self.open_error = None;
        self.dolt_missing = None;
        let now = crate::clock::now();
        self.state.remember(&opened.name, &opened.path, now);
        if opened.notice.is_some() {
            self.state.keep_branch(&opened.path, None);
        }
        if let Some(i) = self.tabs.iter().position(|t| t.path == opened.path) {
            self.activate(i);
            return;
        }
        self.park();
        self.tabs.push(Tab {
            path: opened.path.clone(),
            name: opened.name.clone(),
            parked: None,
            closing: None,
            close_error: None,
            notice_read: None,
        });
        self.active = Some(self.tabs.len() - 1);
        self.clear_workspace();
        self.project = Some(opened);
    }

    pub fn go_home(&mut self) {
        if self.remember(hold::Waiting::Home) {
            return;
        }
        self.park();
    }

    pub fn activate(&mut self, i: usize) {
        if i >= self.tabs.len() || self.tabs[i].closing.is_some() {
            return;
        }
        if self.remember(hold::Waiting::Show(self.tabs[i].path.clone())) || self.active == Some(i) {
            return;
        }
        self.park();
        if let Some(parked) = self.tabs[i].parked.take() {
            let p = *parked;
            self.project = Some(p.project);
            self.session = p.session;
            self.session_replaced();
            self.session_error = p.session_error;
            self.adopted = p.adopted;
            self.written = p.written;
            self.saving = p.saving;
            self.save_error = p.save_error;
            self.explorer = p.explorer;
            self.diagrams = p.diagrams;
            self.canvas = p.canvas;
            self.panels = p.panels;
            self.notation_states = p.notation_states;
            self.problems = p.problems;
            self.chat_panel = p.chat_panel;
            self.active = Some(i);
        }
    }

    pub fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() || self.tabs[i].closing.is_some() {
            return;
        }
        if self.remember(hold::Waiting::Close(self.tabs[i].path.clone())) {
            return;
        }
        if self.active == Some(i) {
            self.leave_version();
            panels::commit_description(self);
        }
        let path = self.tabs[i].path.clone();
        if let Some(CloseError::Said(why)) = self.tabs[i].close_error.clone() {
            self.ask = Some(close_ask::Ask::CannotWrite { path, why });
        } else if let Some(ask) = self.stopped_outside(i) {
            self.ask = Some(ask);
        } else if self.tab_unsaved(i) {
            self.ask = Some(close_ask::Ask::Unsaved { path });
        } else {
            self.close_tab_now(i);
        }
    }

    fn stopped_outside(&self, i: usize) -> Option<close_ask::Ask> {
        let path = &self.tabs.get(i)?.path;
        let Writing { pending, error } = self.writing(i);
        let why = error.filter(|e| *e == WriteError::ChangedOutside && (pending || self.tab_unsaved(i)))?.words();
        Some(close_ask::Ask::CannotWrite { path: path.clone(), why })
    }

    fn quit_asks(&self, i: usize) -> bool {
        self.tab_unsaved(i) || self.stopped_outside(i).is_some()
    }

    fn writing(&self, i: usize) -> Writing {
        self.services.projects.as_ref().zip(self.tabs.get(i)).map(|(host, tab)| host.writing(&tab.path)).unwrap_or_default()
    }

    pub fn tab_unsaved(&self, i: usize) -> bool {
        if self.active == Some(i) {
            if let Some(viewing) = &self.viewing {
                return viewing.unsaved();
            }
            return self.session.as_ref().is_some_and(|s| s.is_dirty()) || self.typing_unkept();
        }
        self.tabs.get(i).and_then(|t| t.parked.as_ref()).is_some_and(|p| {
            p.session.as_ref().is_some_and(|s| s.is_dirty()) || typing_unkept(p.session.as_ref(), &p.panels, &p.canvas, &p.notation_states)
        })
    }

    fn settle_value_unkept(&mut self) {
        if self.viewing.is_some() || self.session.as_ref().is_some_and(|s| self.notation_states.unkept(s.doc())) {
            return;
        }
        if let Some(tab) = self.active.and_then(|i| self.tabs.get_mut(i)) {
            tab.close_error.take_if(|why| *why == CloseError::ValueUnkept);
        }
    }

    fn only_value_unkept(&self, i: usize) -> bool {
        let only = |session: &Option<archforge_notations::Session>,
                    panels: &panels::State,
                    canvas: &canvas::State,
                    notations: &notation_ui::NotationStates| {
            let text = panels::description_pending(panels) || !skill_tab::unkept(canvas).is_empty();
            !text && session.as_ref().is_some_and(|s| !s.is_dirty() && notations.unkept(s.doc()))
        };
        if self.active == Some(i) {
            return self.viewing.is_none() && only(&self.session, &self.panels, &self.canvas, &self.notation_states);
        }
        self.tabs.get(i).and_then(|t| t.parked.as_ref()).is_some_and(|p| only(&p.session, &p.panels, &p.canvas, &p.notation_states))
    }

    pub(crate) fn tab_of(&self, path: &std::path::Path) -> Option<usize> {
        self.tabs.iter().position(|t| t.path == path)
    }

    pub(crate) fn save_and_close(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.remember(hold::Waiting::SaveAndClose(self.tabs[i].path.clone())) {
            return;
        }
        self.leave_version();
        if self.active != Some(i) {
            self.activate(i);
        }
        let path = self.tabs[i].path.clone();
        if let Some((_, _, running)) = &self.saving {
            self.close_after_save.push((path, *running));
            return;
        }
        let before = self.save_ticket;
        self.save();
        if self.saving.is_some() && self.save_ticket != before {
            self.close_after_save.push((path, self.save_ticket));
        } else if let Some(why) = self.save_error.clone() {
            self.quitting = false;
            self.ask = Some(close_ask::Ask::CannotWrite { path, why });
        } else {
            self.close_tab_now(i);
        }
    }

    pub(crate) fn discard_tab(&mut self, i: usize, reset: bool) {
        if i >= self.tabs.len() || self.tabs[i].closing.is_some() {
            return;
        }
        if self.remember(hold::Waiting::Discard(self.tabs[i].path.clone(), reset)) {
            return;
        }
        if self.active == Some(i) {
            self.leave_version();
        }
        self.tabs[i].close_error = None;
        self.end_chats(i);
        let path = &self.tabs[i].path;
        let Some(rx) =
            self.services.projects.as_ref().map(|host| if reset { host.discard_and_close(path) } else { host.close_without_writing(path) })
        else {
            self.closed(i);
            return;
        };
        self.tabs[i].closing = Some(rx);
        if self.active == Some(i) {
            self.stash();
            if let Some(next) = self.neighbour(i) {
                self.activate(next);
            }
        }
    }

    fn start_quit(&mut self, ctx: &egui::Context) {
        if self.remember(hold::Waiting::Quit) {
            if let Some(i) = self.active.filter(|_| self.holding.until_closed()) {
                self.close_tab(i);
            }
            return;
        }
        self.leave_version();
        if self.active.is_some() {
            panels::commit_description(self);
        }
        if (0..self.tabs.len()).any(|i| self.quit_asks(i)) {
            self.quitting = true;
        } else {
            self.confirm_quit(ctx);
        }
    }

    fn continue_quit(&mut self, ctx: &egui::Context) {
        if self.is_held() || self.ask.is_some() || !self.close_after_save.is_empty() || self.tabs.iter().any(|t| t.closing.is_some()) {
            return;
        }
        if !std::mem::take(&mut self.quitting) {
            return;
        }
        let Some(i) = (0..self.tabs.len()).find(|i| self.quit_asks(*i)) else { return self.confirm_quit(ctx) };
        if self.active != Some(i) {
            self.activate(i);
        }
        let ask = self.stopped_outside(i).unwrap_or_else(|| close_ask::Ask::Unsaved { path: self.tabs[i].path.clone() });
        self.ask = Some(ask);
        self.quitting = true;
    }

    fn confirm_quit(&mut self, ctx: &egui::Context) {
        self.quit_confirmed = true;
        self.let_go_of_pick();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn quit_asked(&self) -> bool {
        use actions::{Closing, Then};
        matches!(self.edit.closing, Some(Closing::Asked(Then::Quit) | Closing::LetGo(Then::Quit))) || self.holding.quit_waits() || self.quitting
    }

    pub fn quit_confirmed(&self) -> bool {
        self.quit_confirmed
    }

    pub fn quitting(&self) -> bool {
        self.quitting
    }

    pub(crate) fn cancel_quit(&mut self) {
        self.quitting = false;
    }

    fn close_tab_now(&mut self, i: usize) {
        if i >= self.tabs.len() || self.tabs[i].closing.is_some() {
            return;
        }
        if self.remember(hold::Waiting::Close(self.tabs[i].path.clone())) {
            return;
        }
        self.tabs[i].close_error = None;
        if self.active == Some(i) {
            self.leave_version();
        }
        let handed = if self.active == Some(i) {
            skill_tab::sync(self, 0.0, true, None);
            if let Some((skill, _)) = skill_tab::unkept(&self.canvas).first().copied() {
                canvas::open(self, skill);
                self.tabs[i].close_error = Some(CloseError::Said(skill_tab::unkept_reason()));
                return;
            }
            if panels::commit_description(self) {
                self.tabs[i].close_error = self.panels.notice.clone().map(CloseError::Said);
                self.quitting = false;
                return;
            }
            if self.session.as_ref().is_some_and(|s| self.notation_states.unkept(s.doc())) {
                self.tabs[i].close_error = Some(CloseError::ValueUnkept);
                self.quitting = false;
                return;
            }
            self.write_changes();
            Ok(())
        } else {
            self.hand_over_parked(i)
        };
        if let Err(e) = handed {
            self.tabs[i].close_error = Some(e);
            return;
        }
        self.end_chats(i);
        let Some(rx) = self.services.projects.as_ref().map(|host| host.close(&self.tabs[i].path)) else {
            self.closed(i);
            return;
        };
        self.tabs[i].closing = Some(rx);
        if self.active == Some(i) {
            self.park();
            if let Some(next) = self.neighbour(i) {
                self.activate(next);
            }
        }
    }

    fn end_chats(&mut self, i: usize) {
        let chat = |p: &chat_panel::Panel| p.chat.as_ref().map(|c| (c.key.clone(), c.origin.clone()));
        let shown = if self.active == Some(i) {
            chat_panel::leaving(self);
            chat_panel::end_here(self, chat_panel::TurnState::Stopped);
            chat(&self.chat_panel)
        } else {
            let out = self.tabs.get(i).map(|t| chat_panel::Out::of(self, t.path.clone(), false));
            if let (Some(out), Some(parked)) = (out, self.tabs.get_mut(i).and_then(|t| t.parked.as_mut())) {
                let Parked { chat_panel: panel, session, .. } = &mut **parked;
                if let Some(c) = panel.chat.as_mut() {
                    chat_panel::finish(c, session.as_mut(), &out, chat_panel::TurnState::Stopped);
                }
            }
            self.tabs.get(i).and_then(|t| t.parked.as_ref()).and_then(|p| chat(&p.chat_panel))
        };
        chat_panel::closing(self, shown);
        if let Some(path) = self.tabs.get(i).map(|t| t.path.clone()) {
            chat_delete::settle(self, Some(&path));
        }
    }

    fn neighbour(&self, i: usize) -> Option<usize> {
        let open = |j: &usize| *j != i && self.tabs.get(*j).is_some_and(|t| t.closing.is_none());
        (i + 1..self.tabs.len()).find(open).or_else(|| (0..i).rev().find(open))
    }

    fn hand_over_parked(&mut self, i: usize) -> Result<(), CloseError> {
        let path = self.tabs[i].path.clone();
        if self.tabs[i].parked.as_ref().is_some_and(|p| !skill_tab::unkept(&p.canvas).is_empty()) {
            return Err(CloseError::Said(skill_tab::unkept_reason()));
        }
        if self.tabs[i].parked.as_ref().is_some_and(|p| p.session.as_ref().is_some_and(|s| p.notation_states.unkept(s.doc()))) {
            return Err(CloseError::ValueUnkept);
        }
        let (Some(host), Some(parked)) = (&self.services.projects, self.tabs[i].parked.as_mut()) else { return Ok(()) };
        let Some(session) = &parked.session else { return Ok(()) };
        let revision = session.revision();
        if parked.written == Some(revision) {
            return Ok(());
        }
        host.write_model(&path, session.doc().freeze(), self.notations);
        parked.written = Some(revision);
        Ok(())
    }

    fn closed(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        if self.holding.closed(&self.tabs[i].path.clone(), self.active == Some(i)) {
            self.replacing = None;
        }
        if self.active == Some(i) {
            self.clear_workspace();
            self.project = None;
            self.active = None;
            let next = self.neighbour(i);
            self.tabs.remove(i);
            if let Some(next) = next {
                self.activate(if next > i { next - 1 } else { next });
            }
        } else {
            let tab = self.tabs.remove(i);
            if let Some((_, _, ticket)) = tab.parked.and_then(|p| p.saving) {
                self.finished_save(ticket, SaveState::Unknown);
            }
            if let Some(a) = self.active
                && a > i
            {
                self.active = Some(a - 1);
            }
        }
    }

    pub fn close_project(&mut self) {
        if let Some(i) = self.active {
            self.close_tab(i);
        }
    }

    fn park(&mut self) {
        if self.active.is_none() {
            return;
        }
        self.leave_version();
        editing::end_away_from(self, None);
        chat_panel::leaving(self);
        skill_tab::sync(self, 0.0, true, None);
        panels::commit_description(self);
        self.write_changes();
        self.stash();
    }

    fn stash(&mut self) {
        let Some(i) = self.active else { return };
        let Some(project) = self.project.take() else { return };
        self.holding.let_go(&project.path);
        self.notation_states.set_aside();
        effective_view::set_aside(self);
        let parked = Parked {
            project,
            session: self.session.take(),
            session_error: self.session_error.take(),
            adopted: self.adopted.take(),
            written: self.written.take(),
            saving: self.saving.take(),
            save_error: self.save_error.take(),
            explorer: std::mem::take(&mut self.explorer),
            diagrams: std::mem::take(&mut self.diagrams),
            canvas: std::mem::take(&mut self.canvas),
            panels: std::mem::take(&mut self.panels),
            notation_states: std::mem::replace(&mut self.notation_states, notation_ui::NotationStates::new(self.notation_uis)),
            problems: std::mem::take(&mut self.problems),
            chat_panel: std::mem::take(&mut self.chat_panel),
        };
        if let Some(tab) = self.tabs.get_mut(i) {
            tab.parked = Some(Box::new(parked));
        }
        self.active = None;
        self.session_replaced();
    }

    fn clear_workspace(&mut self) {
        self.viewing = None;
        self.loads.call_off();
        self.versions.unavailable.clear();
        self.versions.load_failed = None;
        self.session = None;
        self.session_error = None;
        self.adopted = None;
        self.written = None;
        if let Some((_, _, ticket)) = self.saving.take() {
            self.finished_save(ticket, SaveState::Unknown);
        }
        self.save_error = None;
        self.explorer = explorer::State::default();
        self.diagrams = diagrams::State::default();
        self.canvas = canvas::State::default();
        self.panels = panels::State::default();
        self.notation_states = notation_ui::NotationStates::new(self.notation_uis);
        self.problems = Default::default();
        self.chat_panel = chat_panel::Panel::default();
    }

    pub fn location(&self) -> Option<String> {
        self.location_of(&self.project.as_ref()?.path)
    }

    pub fn location_of(&self, path: &std::path::Path) -> Option<String> {
        Some(self.folders_of(path).join(FOLDER_SEP)).filter(|place| !place.is_empty())
    }

    pub(crate) fn folders_of(&self, path: &std::path::Path) -> Vec<String> {
        if let Some(folder) = &self.services.projects_folder
            && path.starts_with(&folder.path)
        {
            return folder.names.clone();
        }
        path.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).into_iter().collect()
    }

    pub fn open_repair(&self) -> impl Fn(&mut archforge_mof::Store) + Copy + Send + use<> {
        notation_ui::open_repair(self.notation_uis)
    }

    pub(crate) fn adopt_project(&mut self) {
        let Some(project) = &self.project else { return };
        if self.adopted.as_ref() == Some(&project.path) {
            return;
        }
        self.adopted = Some(project.path.clone());
        let rows = project.model.as_deref().filter(|rows| !rows.is_empty());
        let built = match &self.services.ids {
            Some(source) => {
                let source = source.clone();
                let ids = Box::new(move || source());
                match rows {
                    Some(rows) => self.notations.session_from_rows_repaired(rows, ids, self.open_repair()).map(|mut s| {
                        if project.unsaved {
                            s.mark_unsaved();
                        }
                        s
                    }),
                    None => self.notations.new_project_session(&project.name, ids).map_err(archforge_notations::OpenError::from),
                }
                .map_err(SessionError::from)
            }
            None => Err(SessionError::NoIdSource),
        };
        let read = rows.is_some();
        if let Some(p) = self.project.as_mut() {
            p.model = None;
        }
        match built {
            Ok(mut s) => {
                if read {
                    self.written = Some(s.revision());
                }
                for failed in self.notations.open_steps(&mut s) {
                    log::warn!("{failed}");
                }
                self.session = Some(s);
                self.session_replaced();
                self.resume_view();
            }
            Err(e) => {
                log::error!("the project's model could not be opened: {e:?}");
                self.session_error = Some(e);
            }
        }
    }

    fn resume_view(&mut self) {
        let (Some(project), Some(session)) = (&self.project, &self.session) else { return };
        let Some(view) = self.state.view_of(&project.path).cloned() else { return };
        let store = session.doc();
        let opens = |id: &archforge_mof::Uuid| {
            store.by_uuid(*id).is_some_and(|o| store.class_of(o).ok() == Some(archforge_diagram::DIAGRAM) || skill_tab::is_skill(store, *id))
        };
        let tabs: Vec<archforge_mof::Uuid> = view.tabs.iter().filter_map(|t| archforge_mof::Uuid::parse(t)).filter(opens).collect();
        let active = view.active.as_deref().and_then(archforge_mof::Uuid::parse).filter(|a| tabs.contains(a)).or_else(|| tabs.first().copied());
        let Some(active) = active else { return };
        canvas::open(self, active);
        self.canvas.tabs = tabs;
        self.canvas.active = Some(active);
        self.canvas.pan = egui::vec2(view.pan[0], view.pan[1]);
        self.canvas.zoom = view.zoom;
        self.canvas.fit_pending = false;
    }

    fn keep_view(&mut self) {
        let Some(project) = &self.project else { return };
        if self.session.is_none() || self.adopted.as_ref() != Some(&project.path) || self.canvas.fit_pending || self.viewing.is_some() {
            return;
        }
        let label = self
            .session
            .as_ref()
            .and_then(|s| self.canvas.active.and_then(|a| s.doc().by_uuid(a)).map(|d| settings::clean(&archforge_core::name_of(s.doc(), d))))
            .unwrap_or_default();
        let view = state::SavedView {
            tabs: self.canvas.tabs.iter().take(state::MAX_VIEW_TABS).map(|t| t.to_string()).collect(),
            active: self.canvas.active.map(|a| a.to_string()),
            pan: [self.canvas.pan.x, self.canvas.pan.y],
            zoom: self.canvas.zoom,
            label,
        };
        let path = project.path.clone();
        self.state.keep_view(&path, view);
    }

    fn write_changes(&mut self) {
        let (Some(session), Some(host), Some(project)) = (&self.session, &self.services.projects, &self.project) else { return };
        let revision = session.revision();
        if self.written == Some(revision) || session.interacting() || self.holding.writes_stopped() || self.viewing.is_some() {
            return;
        }
        host.write_model(&project.path, session.doc().freeze(), self.notations);
        if self.written.replace(revision).is_some() {
            self.open_error = None;
            if let Some(tab) = self.active.and_then(|i| self.tabs.get_mut(i)) {
                tab.close_error = None;
            }
        }
    }

    pub fn save(&mut self) {
        self.start_save(None, SavedBy::Person(self.state.user_name.clone()));
    }

    pub fn save_as(&mut self, by: SavedBy, description: Option<String>) {
        self.start_save(description.map(|text| (text, None)), by);
    }

    pub fn save_reviewed(&mut self, description: String, reviewed: u64) {
        self.start_save(Some((description, Some(reviewed))), SavedBy::Person(self.state.user_name.clone()));
    }

    fn nothing_to_save(&self) -> bool {
        !self.session.as_ref().is_some_and(|s| s.is_dirty()) && !self.typing_unkept() && self.save_error.is_none() && !self.write_failed()
    }

    pub(crate) fn write_failed(&self) -> bool {
        self.write_error().is_some()
    }

    fn write_error(&self) -> Option<WriteError> {
        let (host, project) = self.services.projects.as_ref().zip(self.project.as_ref())?;
        host.writing(&project.path).error
    }

    pub(crate) fn changed_outside(&self) -> bool {
        self.write_error() == Some(WriteError::ChangedOutside)
    }

    pub(crate) fn failure_words(&self) -> Option<String> {
        self.save_error.clone().or_else(|| self.write_error().filter(|e| *e == WriteError::ChangedOutside).map(|e| e.words()))
    }

    pub(crate) fn hand_over_again(&self) -> Option<archforge_mof::Frozen> {
        let (work, host, project) = (self.current_work()?, self.services.projects.as_ref()?, self.project.as_ref()?);
        if self.holding.writes_stopped() || work.interacting() {
            return None;
        }
        let model = work.doc().freeze();
        if !work.is_dirty() {
            return Some(model);
        }
        host.write_model(&project.path, model, self.notations);
        None
    }

    fn start_save(&mut self, review: Option<(String, Option<u64>)>, by: SavedBy) {
        if self.saving.is_some() || self.session.is_none() || self.is_held() || self.viewing.is_some() {
            return;
        }
        skill_tab::sync(self, 0.0, true, None);
        let refused = panels::commit_description(self);
        self.write_changes();
        if refused {
            return;
        }
        let current = self.session.as_ref().map(|s| s.revision());
        let Some(revision) = self.written else { return };
        if review.is_none() && self.nothing_to_save() {
            return;
        }
        let moved = review.as_ref().and_then(|(_, reviewed)| *reviewed).is_some_and(|reviewed| current != Some(reviewed) || revision != reviewed);
        if let (Some(host), Some(project)) = (&self.services.projects, &self.project) {
            self.save_ticket += 1;
            let answer = if moved {
                let (tx, rx) = std::sync::mpsc::channel();
                let _ = tx.send(Err(SaveError::Changed));
                rx
            } else {
                host.save(&project.path, review.map(|(description, _)| description), by)
            };
            self.saving = Some((answer, revision, self.save_ticket));
            self.save_error = None;
            self.open_error = None;
        }
    }

    pub fn open_from_picker(&mut self) {
        self.open_from_picker_in(None);
    }

    pub fn open_from_picker_in(&mut self, folder: Option<&std::path::Path>) {
        if !self.can_open_project() {
            return;
        }
        let Some(pick) = self.services.pick_project.clone() else { return };
        self.ask_pick(Pick::Open, || pick(folder));
    }

    pub fn pin_from_picker(&mut self) {
        let Some(pick) = self.services.pick_folder.clone() else { return };
        self.ask_pick(Pick::Pin, || pick(&crate::i18n::tr("Pin a folder")));
    }

    pub(crate) fn ask_pick(&mut self, pick: Pick, ask: impl FnOnce() -> std::sync::mpsc::Receiver<Picked>) {
        if !self.open_waits() {
            self.let_go_of_pick();
            self.picking = Some((pick, ask()));
        }
    }

    pub(crate) fn let_go_of_pick(&mut self) {
        if self.picking.take().is_some()
            && let Some(withdraw) = &self.services.withdraw_pick
        {
            withdraw();
        }
    }

    fn take_pick(&mut self) {
        if self.quit_asked() {
            return;
        }
        let Some((_, answer)) = &self.picking else { return };
        let chosen = match answer.try_recv() {
            Ok(Picked::Folder(path)) => Ok(path),
            Ok(Picked::Nothing) => Err(self.services.picker_unavailable.as_ref().and_then(|probe| probe())),
            Ok(Picked::Unavailable(why)) => Err(Some(why)),
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err(None),
        };
        let Some((pick, _)) = self.picking.take() else { return };
        match (pick, chosen) {
            (Pick::Location, chosen) => new_project::take_location(self, chosen),
            (_, Err(why)) => {
                if why.is_some() {
                    self.failures += 1;
                    self.open_error = None;
                }
                self.picker_error = why;
            }
            (Pick::Open, Ok(path)) => {
                self.picker_error = None;
                self.open_path(&path);
            }
            (Pick::Pin, Ok(path)) => {
                self.picker_error = None;
                self.state.pin(&path);
            }
        }
    }

    pub fn open_path(&mut self, path: &std::path::Path) {
        if self.picking.is_some() {
            return;
        }
        if self.remember(hold::Waiting::Open(path.to_path_buf())) {
            return;
        }
        if let Some(i) = self.tabs.iter().position(|t| t.path == path) {
            let now = crate::clock::now();
            let name = self.tabs[i].name.clone();
            self.state.remember(&name, path, now);
            self.activate(i);
            return;
        }
        if self.opening.is_some() || self.new_project.is_some() {
            return;
        }
        if self.tabs.len() >= MAX_TABS {
            self.failures += 1;
            self.open_error = Some(crate::i18n::tr("Close a project to open another"));
            return;
        }
        self.write_changes();
        let Some(host) = &self.services.projects else { return };
        self.opening = Some(host.open_on(path, self.state.branch_of(path)));
        self.open_error = None;
        self.picker_error = None;
    }

    fn poll_host(&mut self) {
        for i in (0..self.tabs.len()).rev() {
            let Some(rx) = &self.tabs[i].closing else { continue };
            match rx.try_recv() {
                Ok(Ok(())) => self.closed(i),
                Ok(Err(e)) => self.refused_close(i, e),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.refused_close(i, crate::i18n::tr("The closing stopped without an answer"));
                }
            }
        }
        let mut shown = poll_save(&mut self.saving, self.session.as_mut(), &mut self.save_error);
        let mut done = Vec::new();
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            let ended = match tab.parked.as_deref_mut() {
                Some(p) => poll_save(&mut p.saving, p.session.as_mut(), &mut p.save_error),
                None => shown.take_if(|_| self.active == Some(i)),
            };
            if matches!(ended, Some((_, SaveState::Saved(_)))) {
                tab.close_error.take_if(|why| matches!(why, CloseError::Said(_)));
            }
            done.extend(ended);
        }
        for (ticket, outcome) in done.into_iter().chain(shown) {
            version_chip::saved(self);
            branch_ask::create_after_save(self);
            self.finished_save(ticket, outcome);
        }
        if let Some(rx) = &self.dolt_check {
            match rx.try_recv() {
                Ok(answer) => {
                    self.dolt_missing = answer.err();
                    self.dolt_check = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.dolt_check = None,
            }
        }
        if !self.is_held()
            && let Some(rx) = &self.opening
        {
            match rx.try_recv() {
                Ok(Ok(opened)) => {
                    self.opening = None;
                    let kept = self.open_error.take();
                    self.open_project(opened);
                    self.open_error = kept;
                    self.opened(None);
                }
                Ok(Err(e)) => {
                    self.opening = None;
                    if let CreateError::DoltMissing { detail } = &e {
                        self.dolt_missing = Some(detail.clone());
                    }
                    self.opened(Some(match e {
                        CreateError::Failed { detail } | CreateError::FolderUnusable { detail } | CreateError::DoltMissing { detail } => detail,
                        CreateError::UnsupportedKinds { kinds } => unsupported_kinds(&kinds),
                        other => format!("{other:?}"),
                    }));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.opening = None;
                    self.opened(Some(crate::i18n::tr("The opening stopped without an answer")));
                }
            }
        }
    }

    pub fn look_for_dolt(&mut self) {
        self.dolt_asked = true;
        if self.dolt_check.is_some() {
            return;
        }
        if let Some(host) = &self.services.projects {
            self.dolt_check = Some(host.find_dolt());
        }
    }

    pub fn looking_for_dolt(&self) -> bool {
        self.dolt_check.is_some()
    }

    pub fn can_save(&self) -> bool {
        self.session.is_some() && self.saving.is_none() && !self.is_held() && self.viewing.is_none() && self.versions.dialog.is_none()
    }

    pub(crate) fn shown_unsaved(&self) -> bool {
        self.active.is_some_and(|i| self.tab_unsaved(i))
    }

    pub(crate) fn typing_unkept(&self) -> bool {
        typing_unkept(self.session.as_ref(), &self.panels, &self.canvas, &self.notation_states)
    }

    pub fn can_generate(&self) -> bool {
        self.session.is_some() && self.generate.is_none() && self.about.is_none() && self.versions.dialog.is_none()
    }

    pub fn open_about(&mut self) {
        support::open(self);
    }

    pub fn open_generate(&mut self) {
        generate::open(self);
    }

    pub fn can_open_project(&self) -> bool {
        home::can_open(self)
            && self.opening.is_none()
            && !self.open_waits()
            && self.new_project.is_none()
            && self.about.is_none()
            && self.versions.dialog.is_none()
    }

    fn refused_close(&mut self, i: usize, why: String) {
        self.tabs[i].closing = None;
        let said = self.services.projects.as_ref().is_some_and(|h| h.writing(&self.tabs[i].path).error == Some(WriteError::ChangedOutside));
        self.tabs[i].close_error = (!said).then_some(CloseError::Said(why));
        if let Some(parked) = self.tabs[i].parked.as_mut() {
            parked.written = None;
        }
        self.activate(i);
        self.holding.hold_again(&self.tabs[i].path.clone());
    }

    pub fn close_error(&self) -> Option<&CloseError> {
        self.active.and_then(|i| self.tabs.get(i)).and_then(|t| t.close_error.as_ref())
    }

    pub fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    fn finished_save(&mut self, ticket: u64, outcome: SaveState) {
        self.versions.stale = true;
        let waiting: Vec<std::path::PathBuf> = self.close_after_save.iter().filter(|(_, t)| *t == ticket).map(|(p, _)| p.clone()).collect();
        self.close_after_save.retain(|(_, t)| *t != ticket);
        for path in waiting {
            let unwritten = self.services.projects.as_ref().is_some_and(|h| h.writing(&path).error.is_some());
            match (&outcome, self.tab_of(&path)) {
                (SaveState::Saved(_), Some(i)) if self.only_value_unkept(i) => {
                    self.quitting = false;
                    self.close_tab_now(i);
                }
                (SaveState::Saved(_), Some(i)) if self.tab_unsaved(i) => self.ask = Some(close_ask::Ask::Unsaved { path }),
                (SaveState::Saved(_), Some(i)) => self.close_tab_now(i),
                (SaveState::Failed(why), Some(_)) if unwritten => {
                    self.quitting = false;
                    self.ask = Some(close_ask::Ask::CannotWrite { path, why: why.clone() });
                }
                _ => self.quitting = false,
            }
        }
        if self.saves.len() == SAVES_KEPT {
            self.saves.pop_front();
        }
        self.saves.push_back((ticket, outcome));
    }

    pub fn save_state(&self, ticket: u64) -> SaveState {
        if let Some((_, outcome)) = self.saves.iter().find(|(t, _)| *t == ticket) {
            return outcome.clone();
        }
        let running = |s: &Option<Saving>| s.as_ref().is_some_and(|(_, _, t)| *t == ticket);
        if running(&self.saving) || self.tabs.iter().any(|tab| tab.parked.as_ref().is_some_and(|p| running(&p.saving))) {
            return SaveState::Running;
        }
        SaveState::Forgotten
    }

    pub fn before_exit(&mut self) {
        chat_delete::settle(self, None);
        skill_tab::sync(self, 0.0, true, None);
        let parked = self.tabs.iter().filter_map(|t| t.parked.as_ref()).map(|p| &p.canvas);
        for (skill, chars) in std::iter::once(&self.canvas).chain(parked).flat_map(skill_tab::unkept) {
            log::warn!("at exit: the text of skill {skill} ({chars} characters) was refused and is not kept");
        }
        self.write_changes();
    }

    pub fn attach_control(&mut self, requests: std::sync::mpsc::Receiver<control::ControlRequest>, generation: control::SessionGeneration) {
        self.control = Some(requests);
        self.generation = generation;
    }

    pub fn session_generation(&self) -> u64 {
        self.generation.load(std::sync::atomic::Ordering::SeqCst)
    }

    pub fn session_replaced(&mut self) {
        self.problems = Default::default();
        self.generation.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    pub fn set_own_agent_access(&mut self, on: bool) {
        self.own_agent_access = on;
    }

    pub fn request_quit(&mut self) {
        self.quit_requested = true;
    }

    pub fn widgets(&self) -> &[widgets::Entry] {
        self.registry.entries()
    }

    pub fn logic(&mut self, ctx: &egui::Context) {
        self.frames = self.frames.wrapping_add(1);
        self.egui = ctx.clone();
        menu_bar::keep_valid(self, ctx);
        settings::note_keyboard(ctx);
        if crate::i18n::language() != self.state.language && !crate::i18n::set_language(&self.state.language) {
            log::warn!("{:?} is not a registered language; {} is used", self.state.language, crate::i18n::language());
            self.state.language = crate::i18n::language().to_string();
        }
        self.fonts.frame(self.services.fonts.as_ref(), ctx);
        if let Some(code) = self.fonts.take_notice() {
            let notice = fonts::unserved_message(code);
            log::warn!("{notice}");
            #[cfg(test)]
            self.font_notices.push(notice);
        }
        if self.applied_theme != Some(self.state.theme) {
            theme::apply(ctx, self.state.theme);
            self.applied_theme = Some(self.state.theme);
        }
        self.adopt_project();
        self.keep_view();
        if !self.dolt_asked {
            self.look_for_dolt();
        }
        self.poll_host();
        self.settle_value_unkept();
        version_chip::keep_valid(self);
        version_details::let_go(self);
        change_view::let_go(self);
        version_details::compare::results::let_go(self);
        ai_agents::start(self);
        ai_agents::poll(self, ctx);
        chat::frame(self, ctx);
        control::drain(self);
        control::frame(self);
        chat_panel::frame(self);
        chat_delete::frame(self);
        save_version::frame(self);
        branch_ask::frame(self, ctx);
        let writing = match (&self.services.projects, &self.project) {
            (Some(h), Some(p)) => {
                let w = h.writing(&p.path);
                w.pending && w.error.is_none()
            }
            _ => false,
        };
        let closing = self.tabs.iter().any(Tab::closing);
        if self.opening.is_some()
            || self.picking.is_some()
            || self.dolt_check.is_some()
            || self.saving.is_some()
            || writing
            || closing
            || self.holding.pending()
            || self.reopen_due()
            || self.agents.busy()
            || chat_panel::waiting(self)
            || chat_delete::waiting(self)
            || self.version_list.steps.reading.is_some()
            || self.loads.waiting()
        {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let now = ctx.input(|i| i.time);
        edit_menu::deliver(self, ctx);
        version_details::compare::keep(self);
        if self.menu_bar.open.is_none() && !menu_bar::clicked(ctx) && version_details::compare::highlight(self).is_none() {
            actions::run_shortcuts(self, ctx);
        }
        actions::follow_close(self, ctx);
        skill_tab::sync(self, now, self.quit_requested, None);
        if skill_tab::waiting(self) {
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
        self.write_changes();
        effective_view::retain_valid(self);
        if let Some(session) = &self.session {
            explorer::retain_valid(&mut self.explorer, session.doc());
            diagrams::retain_valid(&mut self.diagrams, session.doc());
            canvas::retain_valid(&mut self.canvas, session.doc());
            skill_tab::retain_valid(&mut self.canvas);
            panels::retain_valid(&mut self.panels, session.doc());
            self.notation_states.retain_valid(session.doc(), &self.canvas);
        }
        let closing_window = ctx.input(|i| i.viewport().close_requested());
        if closing_window && !self.quit_confirmed {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if (std::mem::take(&mut self.quit_requested) || closing_window) && !self.quit_confirmed && !self.quitting && self.ask.is_none() {
            if edit_menu::on_field(self) {
                actions::let_go(self, ctx, actions::Then::Quit);
            } else {
                self.start_quit(ctx);
            }
        }
        self.continue_quit(ctx);
        self.take_pick();
        self.drive_loads();
        self.drive_replacement();
        self.run_after_hold(ctx);
        self.reopen_after_closing();
        self.say_skip();
        if let Some(session) = &self.session {
            self.problems.refresh(self.notation_uis, session);
        }
        invalid_model::refresh(self);
    }

    pub fn title(&self) -> String {
        match &self.project {
            Some(p) => {
                let name = if self.shown_unsaved() { format!("• {}", p.name) } else { p.name.clone() };
                crate::i18n::fmt(&crate::i18n::tr("{name} — Archforge"), &[("name", &name)])
            }
            None => "Archforge".to_string(),
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.registry.begin_frame();
        archforge_shell_api::dialog::install(ui.ctx());
        field_keys::install(ui.ctx());
        open_requests::install(ui.ctx());
        support::dismiss_key(self, ui.ctx());
        let menu_was_open = self.menu_bar.open.is_some();
        let choosing = version_details::compare::keys(self, ui.ctx());
        if !choosing {
            menu_bar::keys(self, ui.ctx());
        }
        let title = self.title();
        if self.last_title != title {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        let menu = menu_was_open || self.menu_bar.open.is_some() || menu_bar::clicked(ui.ctx());
        let dialog = actions::over_window(self) || menu || choosing;
        let held = if dialog { hold_keys(ui.ctx()) } else { Vec::new() };
        if self.project.is_some() {
            workspace::show(self, ui);
        } else {
            home::show(self, ui);
        }
        if !held.is_empty() {
            ui.ctx().input_mut(|i| i.events.extend(held));
        }
        save_version::dialog(self, ui);
        new_project::show(self, ui);
        settings::show(self, ui);
        support::show(self, ui);
        generate::show(self, ui);
        close_ask::show(self, ui);
        self.end_refusal_with_its_edit();
        widgets::unveiled(ui.ctx(), self.session.as_ref().map(|s| s.token()));
        edit_menu::note(self, ui.ctx());
        edit_menu::keep_text_selected(self, ui.ctx());
        menu_bar::say_row(self, ui.ctx());
        widgets::place_recorded(ui.ctx(), &self.registry);
        if self.project.as_ref().is_some_and(|p| self.adopted.as_ref() != Some(&p.path)) {
            ui.ctx().request_repaint();
        }
        if self.reopen_due() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

fn hold_keys(ctx: &egui::Context) -> Vec<egui::Event> {
    ctx.input_mut(|i| {
        let (keys, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut i.events).into_iter().partition(|e| {
            matches!(
                e,
                egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_) | egui::Event::Ime(_)
            )
        });
        i.events = rest;
        keys
    })
}

#[cfg(test)]
mod tests;
