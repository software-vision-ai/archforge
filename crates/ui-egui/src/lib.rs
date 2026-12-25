//! The user interface: with its interfaces (`archforge-shell-api`), the only library crates that may
//! use the toolkit.
//!
//! `Shell` owns the host's injected `Services`, the serialisable `UiState` and what Home lists.
//! Each frame `logic` takes in the installed fonts and applies the appearance; `ui` draws Home,
//! the start screen, and the New project dialog over it while it is open. The shell never touches the file system or the operating system: the host
//! supplies `Services`.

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

/// The automation registry, from the shell's interfaces, under the path the shell's code names it by.
pub use archforge_shell_api::widgets;
pub use fonts::{FontEntry, FontSource};
pub use state::UiState;

/// Host functions the shell may call; each is optional, and a missing one degrades rather than
/// failing.
#[derive(Default)]
pub struct Services {
    /// The installed fonts: a language whose script the bundled faces do not draw is drawn in an
    /// installed family that does; without them its text shows as boxes.
    pub fonts: Option<std::sync::Arc<dyn FontSource>>,
    /// Where new projects go unless the user picks another folder; none leaves the choice open.
    pub projects_folder: Option<Folder>,
    /// Creates projects; none keeps Create project unavailable.
    pub projects: Option<std::sync::Arc<dyn ProjectHost>>,
    /// Mints ids for the elements of an open project's model (version 7, from the host's clock
    /// and randomness); none keeps a project's model from opening, and the status bar says so.
    pub ids: Option<std::sync::Arc<dyn Fn() -> archforge_mof::Uuid + Send + Sync>>,
    /// Asks the user for a project to open (the native folder picker), starting in the folder
    /// given or else in the projects folder; the answer comes on a later frame. None, or none
    /// chosen, opens nothing.
    pub pick_project: Option<std::sync::Arc<dyn Fn(Option<&std::path::Path>) -> std::sync::mpsc::Receiver<Picked> + Send + Sync>>,
    /// Finds the projects in the folders given (Home's pinned folders) on the host's own thread,
    /// sends them once and then calls the wake it was given; none leaves Home's search to the
    /// recent projects.
    pub find_projects: Option<std::sync::Arc<FindProjects>>,
    /// Asks the user for a folder (the native folder picker), headed with the title given, which
    /// says what the folder is for (Pin a folder on Home, Choose project location in New project);
    /// the answer comes on a later frame. None keeps both unavailable.
    pub pick_folder: Option<std::sync::Arc<dyn Fn(&str) -> std::sync::mpsc::Receiver<Picked> + Send + Sync>>,
    /// Why the native folder picker cannot appear, when the platform can tell (Linux without a
    /// desktop portal answers nothing, as a cancel does); asked when a pick comes back with
    /// [`Picked::Nothing`].
    pub picker_unavailable: Option<std::sync::Arc<dyn Fn() -> Option<String> + Send + Sync>>,
    /// Withdraws the folder pick asked for last, which the shell has let go of before its answer
    /// (its New project closed, a quit going ahead): a host whose picker for it has not appeared yet
    /// never shows it. None: a pick let go of may still show a picker, whose answer does nothing.
    pub withdraw_pick: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    /// Where About Archforge sends support: the provider pages the host has set up; a
    /// destination left out says it is not set up yet.
    pub support: support::Destinations,
    /// AI Agents and Chat: finding the agent programs, keeping their API keys in the system's secure
    /// store, the test message, Codex's ChatGPT sign-in, and Chat's conversations with their agent
    /// access; none leaves the page saying it is not available and runs no conversation.
    pub agents: Option<std::sync::Arc<dyn ai_agents::AgentHost>>,
    /// Keeps Chat's conversations in the open projects, on the project's writer; none keeps none
    /// and the Chat panel says so when a question would be kept.
    pub chats: Option<std::sync::Arc<dyn chat_store::ChatStore>>,
    /// The time now and the local offset from UTC, for the times Chat shows; none says them in
    /// UTC from the system's clock.
    pub clock: Option<std::sync::Arc<dyn Fn() -> chat_words::Clock + Send + Sync>>,
}

/// How a folder pick the shell asked of the host ended, sent once on the pick's channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Picked {
    /// The folder chosen.
    Folder(std::path::PathBuf),
    /// Nothing chosen: a cancel, or a picker that could not appear without saying so (Linux
    /// without a desktop portal), which `Services::picker_unavailable` is then asked about.
    Nothing,
    /// No picker could appear; the text says why, in the user's language.
    Unavailable(String),
}

impl Picked {
    /// The channel of a pick already answered, as a stand-in host hands it back: the folder chosen,
    /// or nothing.
    pub fn at_once(folder: Option<std::path::PathBuf>) -> std::sync::mpsc::Receiver<Picked> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(folder.map_or(Picked::Nothing, Picked::Folder));
        rx
    }
}

/// What a folder pick the shell waits for is for (AR-737): its answer, taken on a later frame,
/// goes there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    /// Open project: the project chosen opens.
    Open,
    /// Pin a folder on Home: the folder chosen is pinned.
    Pin,
    /// New project's Change…: the folder chosen is where the project is made.
    Location,
}

/// The host's search for projects in folders: the folders and a wake in, the projects found sent
/// once.
pub type FindProjects = dyn Fn(Vec<std::path::PathBuf>, Box<dyn Fn() + Send>) -> std::sync::mpsc::Receiver<Vec<FoundProject>> + Send + Sync;

/// A project the host found in one of the folders it was given: where it is (made canonical where
/// the host could), which of the folders holds it, and the folders between that one and it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundProject {
    pub path: std::path::PathBuf,
    pub folder: usize,
    pub within: Vec<String>,
}

/// How writing the open project's model stands: rows waiting to be written, and why the last
/// write failed, if it did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Writing {
    pub pending: bool,
    pub error: Option<WriteError>,
}

/// Why the host does not write or save a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// Something other than Archforge changed the project while it is open, so nothing is written over it.
    /// The window words it ([`WriteError::changed_outside`]).
    ChangedOutside,
    /// Anything else, in the host's words.
    Failed(String),
}

impl WriteError {
    /// What a person is told of [`WriteError::ChangedOutside`], and what they can do about it, in the
    /// language shown now.
    pub fn changed_outside() -> [String; 2] {
        [
            i18n::tr("Archforge stopped saving, because the project was changed outside it."),
            i18n::tr("New branch… keeps your work. To go on with the changed project, close it and open it again."),
        ]
    }

    /// The reason in the user's words, in the language shown now.
    pub fn words(&self) -> String {
        match self {
            WriteError::ChangedOutside => Self::changed_outside().join(" "),
            WriteError::Failed(why) => why.clone(),
        }
    }
}

impl std::fmt::Display for WriteError {
    /// The reason for the log.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::ChangedOutside => f.write_str("the project was changed outside Archforge"),
            WriteError::Failed(why) => f.write_str(why),
        }
    }
}

/// The host's part in making projects. The shell never touches a project's files or its database:
/// it asks, and draws the answer.
/// Why a version could not be read, which decides what is said of its row from then on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VersionReadError {
    /// It is no version of the branch shown, and asking again cannot change that.
    Unavailable,
    /// Its model tables are another or a newer Archforge's.
    Shape,
    /// Its model is past what Archforge reads: too large to show or compare, however often asked.
    TooLarge,
    /// Anything else, in words for a person: asking again may well work.
    Failed(String),
}

impl std::fmt::Display for VersionReadError {
    /// Says why in the language shown, which only the interface thread knows.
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
    /// Words alone say nothing lasting of the version, so they are a failure to read it.
    fn from(why: String) -> Self {
        Self::Failed(why)
    }
}

/// What an opening does to a model, as a shell hands it to the host for a restore
/// ([`Shell::open_repair`]).
pub type Repair = Box<dyn Fn(&mut archforge_mof::Store) + Send>;

/// A version's model, or why it could not be read.
pub type VersionRead = Result<std::sync::Arc<archforge_mof::rows::Rows>, VersionReadError>;

/// A branch switch the host has started: its check under way, and its move still to run.
pub struct BranchSwitch {
    /// The target's model, once checked; or, in words for a person, why the project stayed.
    pub read: std::sync::mpsc::Receiver<VersionRead>,
    /// Set before `read` answers: the target holds work not saved as a version.
    pub unsaved: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub job: replace::Job,
}

/// One branch of a project, as the Branches section lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchEntry {
    /// The name as stored, which a switch asks for, and as shown.
    pub name: String,
    pub shown: String,
    pub current: bool,
    /// It holds changes to the model not saved as a version; conversations don't count.
    pub unsaved: bool,
    /// When its latest version was saved, as the project stores it; none before the first.
    pub latest: Option<String>,
    /// That version's hash, which Compare reads.
    pub latest_version: Option<String>,
}

pub trait ProjectHost: Send + Sync {
    /// Starts creating the project `name` in `folder` and returns at once; the host works on its
    /// own thread and sends one answer. The project created is open afterwards.
    fn create(&self, folder: &std::path::Path, name: &str) -> std::sync::mpsc::Receiver<Result<Opened, CreateError>>;

    /// [`ProjectHost::open`] on the branch the project was left on, as Dolt stores the name; the
    /// answer's notice says why when it could not be, and the project is then on `main`.
    fn open_on(&self, path: &std::path::Path, _branch: Option<&str>) -> std::sync::mpsc::Receiver<Result<Opened, CreateError>> {
        self.open(path)
    }

    /// Starts deleting the branch `branch`, as Dolt stores the name, of the open project at `path`
    /// and returns at once. The answer names the conversations that were only on it, once the
    /// branch is seen gone; any other answer names none.
    fn delete_branch(&self, _path: &std::path::Path, _branch: &str) -> std::sync::mpsc::Receiver<Result<Vec<archforge_mof::Uuid>, BranchNotDeleted>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(BranchNotDeleted::Failed("this host deletes no branches".into())));
        rx
    }

    /// Starts opening the project at `path` and returns at once, with its model's rows in the
    /// answer; the project opened shows in a tab of its own. Without it, opening is not available.
    fn open(&self, _path: &std::path::Path) -> std::sync::mpsc::Receiver<Result<Opened, CreateError>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(CreateError::Failed { detail: "this host opens no projects".into() }));
        rx
    }

    /// Writes the model of the project at `project` as these rows a moment from now; newer rows
    /// replace ones not yet written (owner decision: every edit reaches the
    /// project). Rows for a project that is no longer open are dropped.
    fn write(&self, _project: &std::path::Path, _rows: archforge_mof::rows::Rows) {}

    /// [`ProjectHost::write`] of the model as `model` froze it, in the tables of the composition
    /// `notations` it was made from, its rows built off the interface thread by the host's writer; a
    /// model that cannot be turned into rows is that write's failure, which [`ProjectHost::writing`]
    /// tells. This default, for a host with no writer of its own, builds them where it is called and
    /// only logs a model it cannot turn into rows, so every host that writes overrides it.
    fn write_model(&self, project: &std::path::Path, model: archforge_mof::Frozen, notations: &'static archforge_notations::Notations) {
        let (tables, junctions) = notations.storage();
        match model.rows(&tables, &junctions) {
            Ok(rows) => self.write(project, rows),
            Err(e) => log::error!("the model could not be turned into rows to save: {e}"),
        }
    }

    /// Save: writes what waits, then commits it in the project at `project`, and says what that
    /// did to the history, or, when it failed, whether a version exists. The commit carries `description`, or the automatic `Saved <time>`
    /// when there is none. A description that is empty, more than one line or too long, or that
    /// holds a kept API key, is refused and nothing is committed. A described save commits only
    /// what had been handed over when it was asked: rows handed over before it is carried out
    /// answer [`SaveError::Changed`]. A save for a project that is no longer open fails.
    fn save(&self, _project: &std::path::Path, _description: Option<String>, _by: SavedBy) -> std::sync::mpsc::Receiver<Result<Saved, SaveError>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(SaveError::Failed("this host saves no projects".into())));
        rx
    }

    /// Reads a page of the versions of the project at `project`, at most `limit`, starting after
    /// the version `after`, and returns at once. The read holds up neither the writing of any
    /// project nor the interface. A project that is not open fails.
    fn versions(&self, _project: &std::path::Path, _after: Option<String>, _limit: usize) -> std::sync::mpsc::Receiver<Result<VersionsPage, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err("this host keeps no versions".into()));
        rx
    }

    /// The job that restores the version `commit` of the project at `project` as a new version
    /// recorded as `by`, for [`Shell::begin_replacement`]. `dates` are when the version was saved,
    /// which names the new version, and when the restore was asked for, which names the version
    /// unsaved work is kept as first, both as the list says them. `repair` is what an opening does
    /// to a model. Its callbacks only hand the work over.
    fn restore_job(&self, _project: &std::path::Path, _commit: String, _dates: (String, String), _by: SavedBy, _repair: Repair) -> replace::Job {
        let (failed, answer) = std::sync::mpsc::channel();
        let _ = failed.send(Err(replace::JobFailure::Failed("this host keeps no versions".into())));
        let (unread, read) = std::sync::mpsc::channel();
        let _ = unread.send(Err("this host keeps no versions".to_string()));
        replace::Job { run: Box::new(move || answer), read_back: Box::new(move || read) }
    }

    /// The branch the project at `project` is on, as Dolt stores the name; none when it is not open
    /// or the host keeps no branches. Taken from what the project holds now: it waits for no write.
    fn current_branch(&self, _project: &std::path::Path) -> Option<String> {
        None
    }

    /// Starts a switch of the project at `project` to `branch`, and returns at once; an error says
    /// why it could not be asked for, in words for a person.
    fn begin_branch_switch(&self, _project: &std::path::Path, _branch: String) -> Result<BranchSwitch, String> {
        Err("this host keeps no branches".to_string())
    }

    /// Reads the branches of the project at `project`, by name, and whether more exist than were
    /// listed, and returns at once, as [`ProjectHost::versions`] does. A host that keeps no
    /// branches lists none.
    fn branches(&self, _project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(Vec<BranchEntry>, bool), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Ok((Vec::new(), false)));
        rx
    }

    /// How the branch stored as `stored` is shown to a person: as it was typed, where it can be told.
    fn branch_shown(&self, stored: &str) -> String {
        stored.to_string()
    }

    /// The name stored for a branch named `typed`, or why `typed` can't name one, in words for a
    /// person. A host that keeps no branches takes none.
    fn branch_name(&self, _typed: &str) -> Result<String, String> {
        Err("this host keeps no branches".to_string())
    }

    /// Starts making the branch stored as `name` of the open project at `path`, from its version
    /// `start` or with none from its current work, without switching to it, and returns at once.
    fn create_branch(&self, _path: &std::path::Path, _name: &str, _start: Option<&str>) -> std::sync::mpsc::Receiver<Result<(), BranchRefused>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(BranchRefused::Failed("this host keeps no branches".into())));
        rx
    }

    /// [`ProjectHost::create_branch`] from current work of which nothing is unsaved, `model` being all of it. It is
    /// there for the new branch alone, for when the project holds something else than that: it never waits to be
    /// written to the project, whatever becomes of the branch.
    fn create_branch_from_saved(
        &self,
        path: &std::path::Path,
        name: &str,
        _model: archforge_mof::Frozen,
        _notations: &'static archforge_notations::Notations,
    ) -> std::sync::mpsc::Receiver<Result<(), BranchRefused>> {
        self.create_branch(path, name, None)
    }

    /// Starts renaming the branch stored as `from` of the open project at `path` to the name stored
    /// as `to`, and returns at once.
    fn rename_branch(&self, _path: &std::path::Path, _from: &str, _to: &str) -> std::sync::mpsc::Receiver<Result<(), BranchRefused>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(BranchRefused::Failed("this host keeps no branches".into())));
        rx
    }

    /// Reads what deleting the branch stored as `branch` of the open project at `path` would take
    /// with it, and returns at once, as [`ProjectHost::versions`] does.
    fn branch_counts(&self, _path: &std::path::Path, _branch: &str) -> std::sync::mpsc::Receiver<Result<BranchCounts, String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err("this host keeps no branches".into()));
        rx
    }

    /// Reads the model the version `commit` of the project at `project` holds, and returns at once.
    /// Like [`ProjectHost::versions`], the read holds up neither the writing of any project nor the
    /// interface, and a project that is not open fails.
    fn read_version(&self, _project: &std::path::Path, _commit: String) -> std::sync::mpsc::Receiver<VersionRead> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err("this host keeps no versions".to_string().into()));
        rx
    }

    /// [`ProjectHost::read_version`] of a version on the line of the branch stored as `branch`,
    /// whichever branch the project is on. A host that keeps no branches has none to read.
    fn read_branch_version(&self, _project: &std::path::Path, _branch: &str, _commit: String) -> std::sync::mpsc::Receiver<VersionRead> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Err(VersionReadError::Unavailable));
        rx
    }

    /// How writing the project at `project` stands now.
    fn writing(&self, _project: &std::path::Path) -> Writing {
        Writing::default()
    }

    /// Starts closing the project at `project` without writing what waits for it, and returns at
    /// once: its changes since the last save are thrown away, the project put back to that save
    /// (Don't save); a project that cannot be reached any more closes all the same. The answer
    /// says why when it stays open.
    fn discard_and_close(&self, _project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Ok(()));
        rx
    }

    /// Starts closing the project at `project` without writing what waits for it, and returns at
    /// once: what was written stays, unsaved, for the next opening (Close without writing).
    fn close_without_writing(&self, _project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Ok(()));
        rx
    }

    /// Starts looking for a Dolt Archforge can keep projects in, and returns at once: the answer
    /// is nothing when there is one, else why not, in the host's own words. Without it, Dolt is
    /// taken as there.
    fn find_dolt(&self) -> std::sync::mpsc::Receiver<Result<(), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Ok(()));
        rx
    }

    /// Starts closing the project at `project` and returns at once: what waits for it is written,
    /// then it closes. The answer says why when it stays open (its changes could not be written).
    fn close(&self, _project: &std::path::Path) -> std::sync::mpsc::Receiver<Result<(), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = tx.send(Ok(()));
        rx
    }
}

/// The most projects open at once, one tab each (the host runs a database server for each).
pub const MAX_TABS: usize = 8;

/// An open project's tab in the bar: its folder and name, and its window state while another tab
/// is shown.
pub struct Tab {
    pub path: std::path::PathBuf,
    pub name: String,
    parked: Option<Box<Parked>>,
    /// The host's answer to closing it, while it closes; the tab stays until it has closed, and
    /// cannot be shown meanwhile, so nothing is changed in a project that is closing.
    closing: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    /// Why its project could not be closed, until its next change is handed over.
    pub close_error: Option<CloseError>,
    /// What the card for words the status bar has no room for said when it was closed; the bar still says it.
    notice_read: Option<String>,
    /// Why its last switch or restore left it where it was, to tell that from a save that failed.
    stayed: Option<String>,
    /// What the person gave up of its work, while quitting.
    given_up: Option<GivenUp>,
}

/// What **Close without writing** gave up while quitting, so that quitting does not ask about it again when the
/// closing fails. New work is not given up, and calling the quit off forgets it.
struct GivenUp {
    /// When, in seconds: the closing is waited for from then on.
    at: u64,
    /// The work then ([`Shell::work_of`]).
    work: (Option<u64>, bool),
}

/// Why a project could not be closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseError {
    /// A value typed in Properties is not in the model, refused or not entered yet: unsaved work, and
    /// nothing that could not be written.
    ValueUnkept,
    /// Anything else, in words.
    Said(String),
}

impl CloseError {
    /// The reason in the user's words, in the language shown now.
    pub fn words(&self) -> String {
        match self {
            CloseError::ValueUnkept => i18n::tr("A value typed in Properties is not kept yet. Enter or correct it, or press Escape in its field."),
            CloseError::Said(why) => why.clone(),
        }
    }
}

impl Tab {
    /// Whether its project is closing.
    pub fn closing(&self) -> bool {
        self.closing.is_some()
    }
}

/// One version of a project, as History lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VersionEntry {
    pub hash: String,
    /// What the person typed; none for an automatic save.
    pub description: Option<String>,
    /// Who to show; none when nobody is recorded.
    pub author: Option<String>,
    pub by_agent: bool,
    /// When it was saved: RFC 3339 in UTC.
    pub date: String,
    /// The nearest earlier version; none for the first.
    pub previous: Option<String>,
    /// Whether `main` has it too; never on `main` itself. History marks where these start.
    pub shared: bool,
}

/// A page of a project's versions, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VersionsPage {
    pub versions: Vec<VersionEntry>,
    /// Whether older versions follow this page.
    pub more: bool,
}

/// Who asked for a save, recorded with its version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SavedBy {
    /// The person at the window, by the name from Settings (empty when none is set).
    Person(String),
    /// An agent over the control channel, by its origin label when the request gave one.
    Agent(Option<String>),
}

/// A save that finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saved {
    /// A new version; its hash, unless it could not be read back.
    Version { hash: Option<String> },
    /// Nothing had changed, so no version was made. A retry whose version already exists ends here.
    NothingNew,
}

/// Whether a version exists after a commit that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionAfter {
    /// None was made.
    None,
    /// One was made, with this hash, though the commit reported a failure.
    Made(String),
    /// It cannot be told: the project's history could not be read, or the reply was lost.
    Unknown,
}

/// Why a save did not simply finish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// The model moved after the state being saved was reviewed: nothing was saved, and the work
    /// stands as it was.
    Changed,
    /// The project's branch changed after the save was asked for: nothing was saved.
    BranchChanged,
    /// Something other than Archforge changed the project, so the work is not saved. When that came in during
    /// the save there may be a version, which then holds more than the work.
    ChangedOutside,
    /// A failure before any commit was tried, in words: no version was made.
    Failed(String),
    /// The commit failed, and whether a version exists all the same.
    Commit { why: String, version: VersionAfter },
}

impl std::fmt::Display for SaveError {
    /// The reason in words, for the log; the shell shows [`SaveError::Changed`] from its catalogue.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::Changed => f.write_str("the model changed after it was reviewed"),
            SaveError::BranchChanged => f.write_str("the branch changed before the save ran"),
            SaveError::ChangedOutside => WriteError::ChangedOutside.fmt(f),
            SaveError::Failed(why) | SaveError::Commit { why, .. } => f.write_str(why),
        }
    }
}

/// A save the host works on: its answer, the model's revision it writes, and its ticket.
type Saving = (std::sync::mpsc::Receiver<Result<Saved, SaveError>>, u64, u64);

/// How many finished saves the shell remembers for the agent asking how its save went.
const SAVES_KEPT: usize = 16;

/// The most seconds that quitting waits for the host to write what is on its way to a project. The host's own
/// closing waits as long.
const WRITER_WAIT: u64 = 10;

/// How a save asked for by its ticket stands.
#[derive(Clone, Debug, PartialEq)]
pub enum SaveState {
    Running,
    /// Done: the model's revision it wrote.
    Saved(u64),
    Failed(String),
    /// Its project was closed before the host answered, so whether it was saved is not known.
    Unknown,
    /// No such save is remembered.
    Forgotten,
}

/// A save's failure in the language shown, saying whether a version exists.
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

/// Looks whether the host has answered `saving`; when it has, marks what it wrote saved (or keeps
/// why not) and gives the save's ticket and outcome.
fn poll_save(
    saving: &mut Option<Saving>,
    session: Option<&mut archforge_notations::Session>,
    save_error: &mut Option<String>,
) -> Option<(u64, SaveState)> {
    let (rx, revision, ticket) = saving.as_ref()?;
    let (revision, ticket) = (*revision, *ticket);
    let outcome = match rx.try_recv() {
        Ok(Ok(_)) => {
            // What the save wrote is saved; an edit made while it ran is not.
            if let Some(s) = session
                && let Err(e) = s.mark_saved_at(revision)
            {
                log::warn!("the session could not be marked saved: {e}");
            }
            SaveState::Saved(revision)
        }
        Ok(Err(e)) => {
            // The host says that itself for as long as it holds ([`ProjectHost::writing`]).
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

/// Everything the window keeps for a project whose tab is not the one shown.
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
    /// The project's Chat panel: its conversation, draft and history.
    pub(crate) chat_panel: chat_panel::Panel,
}

/// An open project as the shell shows it: its model's rows when it was opened from disk (none for
/// a new one), and whether it held changes not yet saved.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Opened {
    pub name: String,
    pub path: std::path::PathBuf,
    pub model: Option<std::sync::Arc<archforge_mof::rows::Rows>>,
    pub unsaved: bool,
    /// Why it opened on `main` and not on the branch it was left on.
    pub notice: Option<BranchNotice>,
}

/// Why a project did not open on the branch it was left on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchNotice {
    /// The project no longer has it.
    Gone { name: String },
    /// It could not be opened; `why` is the host's own technical text.
    CannotOpen { name: String, why: String },
}

impl BranchNotice {
    /// What the status bar says.
    pub fn words(&self) -> String {
        match self {
            BranchNotice::Gone { name } => crate::i18n::fmt(&crate::i18n::tr("The branch {name} is no longer in this project"), &[("name", name)]),
            BranchNotice::CannotOpen { name, why } => {
                crate::i18n::fmt(&crate::i18n::tr("The branch {name} could not be opened: {why}"), &[("name", name), ("why", why)])
            }
        }
    }
}

/// Why a branch's delete let go of nothing. No variant holds conversations: only a branch seen
/// gone has any to give up. Its `Display` text is English, for logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchNotDeleted {
    /// Whether it went could not be told; asking again settles it.
    Unclear(String),
    /// The project moved, closed or reopened after this was asked for: nothing was tried.
    Moved,
    /// Another program is connected to the project on the branch, so it stays.
    InUse,
    /// It was refused or failed, and the branch stays; `why` is the host's own technical text.
    Failed(String),
}

impl std::fmt::Display for BranchNotDeleted {
    /// The reason in English; a screen words each variant itself.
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
    /// A delete's answer as the branch dialog takes it, each reason as itself.
    fn from(not: BranchNotDeleted) -> Self {
        match not {
            BranchNotDeleted::Unclear(why) => BranchRefused::Unclear(why),
            BranchNotDeleted::Moved => BranchRefused::Moved,
            BranchNotDeleted::InUse => BranchRefused::InUse,
            BranchNotDeleted::Failed(why) => BranchRefused::Failed(why),
        }
    }
}

/// What deleting a branch would take with it, as its confirmation says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchCounts {
    /// The versions no other branch has. Chat commits are not versions.
    pub versions_only_here: u64,
    /// The conversations on the branch, committed or not.
    pub conversations: u64,
    /// Whether it holds unsaved changes to the model, as the branch row's dot says.
    pub unsaved: bool,
}

/// Why a branch was not made or renamed. Its `Display` text is English, for logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BranchRefused {
    /// A branch has that name, in any case.
    Taken,
    /// The last new branch is not cleaned up yet; the next opening does that.
    NotCleanedUp,
    /// The project moved, closed or reopened after this was asked for: nothing was tried.
    Moved,
    /// Another program is connected to the project on the branch, so it was left as it was.
    InUse,
    /// Whether it happened could not be told; asking again settles it.
    Unclear(String),
    /// It was refused or failed; `why` is the host's own technical text.
    Failed(String),
}

impl std::fmt::Display for BranchRefused {
    /// The reason in English; a screen words each variant itself.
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

/// Why a project could not be created, in the kinds the dialog explains; a detail is the host's
/// own technical text, shown small and untranslated under the translated sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateError {
    BadName,
    NameTaken,
    /// A creation that did not finish left a folder of that name.
    Unfinished,
    FolderUnusable {
        detail: String,
    },
    DoltMissing {
        detail: String,
    },
    Failed {
        detail: String,
    },
    /// The project holds diagrams of kinds Archforge does not support, such as an earlier version
    /// stored: their `kinds`, as stored, in the order found. A host that checks the kinds before it
    /// opens anything sends it; then nothing opened, so the projects shown stay as they were, and
    /// the window says it with `unsupported_kinds`. A host that hands the rows over unchecked
    /// leaves the refusal to the session build instead, as [`SessionError::UnsupportedKinds`],
    /// worded the same way in the status bar once the project's tab is open.
    UnsupportedKinds {
        kinds: Vec<String>,
    },
}

/// Why an open project's model could not be made: the host gave no id source, the model holds
/// diagrams of kinds no notation knows (the first few kinds, as [`CreateError::UnsupportedKinds`]
/// holds them, which the status bar words), or the engine refused with its own words, which the
/// status bar shows small and untranslated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    NoIdSource,
    UnsupportedKinds { kinds: Vec<String> },
    Engine(String),
}

impl From<archforge_notations::OpenError> for SessionError {
    /// The notations' refusal of a model's rows, its diagrams of unknown kinds by their kinds; broken
    /// default-diagram bindings in the store's English words, as every other reason.
    fn from(e: archforge_notations::OpenError) -> SessionError {
        match e {
            archforge_notations::OpenError::UnknownKinds(refused) => SessionError::UnsupportedKinds { kinds: kinds_of(&refused) },
            broken @ archforge_notations::OpenError::BrokenBindings(_) => SessionError::Engine(broken.to_string()),
            archforge_notations::OpenError::Unreadable(why) => SessionError::Engine(why),
        }
    }
}

/// The most kinds the refusal of diagrams of unknown kinds names, and the most bytes of each.
const KINDS_NAMED: usize = 3;
const KIND_BYTES: usize = 64;

/// The first of `kinds` that are not empty, each once, in their order: one more than
/// [`KINDS_NAMED`] at most, which is enough to say that more were found.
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

/// The kinds of the diagrams `refused` names, as [`named_kinds`] keeps them.
fn kinds_of(refused: &archforge_notations::UnknownKinds) -> Vec<String> {
    named_kinds(refused.diagrams.iter().map(|d| d.kind.as_str())).into_iter().map(String::from).collect()
}

/// Why a project, a branch or a version does not open when it holds diagrams of `kinds` Archforge
/// does not support: one sentence that names the first few, each once and as stored, and says to
/// create a new project. A kind left empty is not named.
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

/// The notations' refusal of a model's rows as a sentence: diagrams of unknown kinds in the
/// user's words, any other reason (broken default-diagram bindings among them) in the store's own.
pub(crate) fn open_refusal(e: archforge_notations::OpenError) -> String {
    match e {
        archforge_notations::OpenError::UnknownKinds(refused) => unsupported_kinds(&kinds_of(&refused)),
        broken @ archforge_notations::OpenError::BrokenBindings(_) => broken.to_string(),
        archforge_notations::OpenError::Unreadable(why) => why,
    }
}

/// A folder as the shell shows it: where it is, and how the interface names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub path: std::path::PathBuf,
    /// Its name for people, such as `Documents / Archforge`.
    pub label: String,
}

pub struct Shell {
    pub services: Services,
    pub state: UiState,
    /// Frames run so far.
    pub frames: u64,
    pub(crate) registry: widgets::Registry,
    /// The notations a project holds, composed: what every session the shell makes, opens, writes and
    /// compares is made of, as the app registered them (ADR 0003).
    pub(crate) notations: &'static archforge_notations::Notations,
    /// The diagram kinds whose tools and gestures the canvas offers.
    pub(crate) kinds: &'static [&'static dyn kinds::DiagramKind],
    /// The notations whose elements the explorers, the search, the problems and Properties show.
    pub(crate) notation_uis: &'static [&'static dyn notation_ui::NotationUi],
    /// The installed fonts as this window knows them.
    pub(crate) fonts: fonts::FontState,
    /// The font notices logged so far, oldest first (tests only).
    #[cfg(test)]
    pub(crate) font_notices: Vec<String>,
    applied_theme: Option<theme::ThemeKind>,
    /// The window title last sent to the host, so it is sent again only when it changes.
    last_title: String,
    /// Logical pixels at the top the host draws over (a full-size-content title bar).
    pub top_inset: f32,
    /// Whether the window draws its own menu bar: on systems with no native one. Set by the application.
    pub in_window_menu: bool,
    /// The in-window menu bar: the menu open and a row chosen.
    pub(crate) menu_bar: menu_bar::Bar,
    /// Home's search field and its list.
    pub home_search: home_search::Search,
    /// The New project dialog, while it is open over Home.
    pub new_project: Option<new_project::Dialog>,
    /// The Settings dialog while it is open.
    pub settings: Option<settings::Dialog>,
    /// Who has the keyboard and what the Edit menu asked of a field.
    pub(crate) edit: edit_menu::Edit,
    /// About Archforge, with how to support it, while it is open.
    pub about: Option<support::Dialog>,
    /// AI Agents as this run knows it: the programs and keys found, the sign-in, what is under way.
    pub agents: ai_agents::State,
    /// Chat's conversations as this window knows them, and whether one holds agent access.
    pub chats: chat::State,
    /// The Chat panel of the project shown: its conversation, draft and history.
    pub chat_panel: chat_panel::Panel,
    /// The open projects, one tab each, in the bar's order; the one shown has its state in the
    /// fields below, the others keep theirs parked in their tab.
    pub tabs: Vec<Tab>,
    /// The tab shown; none while Home is.
    pub active: Option<usize>,
    /// The project shown, when a tab is.
    pub project: Option<Opened>,
    /// The open project's model: the notations' session over a store with the project's Model root,
    /// made once when the project opens and dropped when it closes. Nothing reaches the project's
    /// database yet; the status bar says so.
    pub session: Option<archforge_notations::Session>,
    /// Why the session could not be made, when it could not.
    pub session_error: Option<SessionError>,
    /// The project the session was made for, so it is made once.
    adopted: Option<std::path::PathBuf>,
    /// The model's revision last handed to the host to write.
    written: Option<u64>,
    /// A save the host works on, and the state it writes.
    saving: Option<Saving>,
    /// The last save's ticket, and how the latest finished ones went (the revision written, or
    /// why not), whichever project they saved.
    save_ticket: u64,
    saves: std::collections::VecDeque<(u64, SaveState)>,
    /// The replacement of the session under way, if any.
    replacing: Option<replace::Replacing>,
    /// Set while Stop and go on replays what its question held; see [`leaving`].
    chat_answered: bool,
    /// The read of a version under way, the newest one asked for, and those kept for viewing again.
    loads: version_load::Loads,
    /// The version shown read-only, and the real work set aside for going back.
    viewing: Option<Box<viewing::Viewing>>,
    /// The hold under way, and what waits for it to end.
    holding: hold::Holding,
    /// An opening the host works on.
    opening: Option<std::sync::mpsc::Receiver<Result<Opened, CreateError>>>,
    /// The look for Dolt the host works on: started at the first frame and by Home's Look again.
    dolt_check: Option<std::sync::mpsc::Receiver<Result<(), String>>>,
    dolt_asked: bool,
    /// Why there is no Dolt Archforge can use, in the host's words, while there is none: Home
    /// says so, with the way to install it.
    pub dolt_missing: Option<String>,
    /// Closing and quitting with unsaved changes: the question open, whether quitting is under way
    /// and since when it waits for the host's writer, the save a closing waits for (its project and
    /// ticket), and whether quitting was answered for every project, so the window may close.
    pub ask: Option<close_ask::Ask>,
    /// File → Generate…'s handoff to an agent, while it is open.
    pub generate: Option<generate::Generate>,
    pub version_list: version_chip::List,
    quitting: bool,
    quit_waits: Option<u64>,
    /// The frame in which quitting last had a field let go of the keyboard.
    quit_let_go: Option<u64>,
    close_after_save: Vec<(std::path::PathBuf, u64)>,
    quit_confirmed: bool,
    /// Why the last save or the last opening failed, for the status bar and Home.
    pub save_error: Option<String>,
    pub open_error: Option<String>,
    /// Why the last folder pick showed no picker, for Home and the status bar; gone with
    /// the next pick that shows one and with the next opening the person asks for.
    pub picker_error: Option<String>,
    /// Counts the openings, folder picks, switches and changes of a branch that failed, so each is said
    /// anew, from its first row, though its words are those of the one before.
    failures: u64,
    /// In the last frame, where the card over the centre's foot had words that scroll (`workspace`).
    card_scrolls: Option<egui::Rect>,
    /// The folder pick asked of the host and not yet answered, with what it is for: one at a time.
    picking: Option<(Pick, std::sync::mpsc::Receiver<Picked>)>,
    /// The Models explorer's own state: folds, filter, a name being typed, the dialogs.
    pub explorer: explorer::State,
    /// The Diagrams explorer's own state: folds, filter, the New diagram dialog.
    pub diagrams: diagrams::State,
    /// The Versions explorer: what it read and how it is folded.
    pub versions: versions::State,
    /// The centre's own state: the open tabs, the view, the tool and the toggles.
    pub canvas: canvas::State,
    /// The scene of Effective contents last drawn, its cards where the canvas shows them, its lines
    /// and their routes, kept until another scene, width of the canvas or language reads it again
    /// ([`effective_view::flowed`]).
    pub(crate) flowed: Option<std::sync::Arc<effective_view::Flowed>>,
    /// The right panels' own state: the open menu, the body's scroll and the last refusal.
    pub panels: panels::State,
    /// Where the rows of the sources Properties lists sit, kept until another reading, width, fonts
    /// or scale lays them out again ([`effective_sources::Rows`]).
    pub(crate) source_rows: Option<std::sync::Arc<effective_sources::Rows>>,
    /// Each notation's own state: its editors, menus, drawings and tools, one per notation of
    /// `notation_uis`, kept with the project as the panels and the canvas are.
    pub(crate) notation_states: notation_ui::NotationStates,
    /// The rendered Markdown pages' cache, for a skill's Preview.
    pub(crate) markdown: egui_commonmark::CommonMarkCache,
    /// The problems the rules find in the open session's model, by element, found again only once it
    /// or the language changed.
    pub(crate) problems: problems::Kept,
    /// What makes the open model invalid as stored, as the notations found it at a revision of a
    /// session opened on such a model, for its banner (`invalid_model`).
    pub(crate) invalid_model: Option<invalid_model::Kept>,
    /// Set by `request_quit`; the next frame closes the window.
    quit_requested: bool,
    /// The control channel's requests, from every opening of agent access.
    pub(crate) control: Option<std::sync::mpsc::Receiver<control::ControlRequest>>,
    /// The session generation, shared with the channel ([`Shell::attach_control`]).
    generation: control::SessionGeneration,
    /// Whether the person turned agent access on for this start. The queue above says nothing about
    /// it: the app attaches that on every start, for Chat's access too.
    pub(crate) own_agent_access: bool,
    /// The window's egui context, as the last frame ran it: what a notation's agent hook reads the
    /// input time from and asks repaints of ([`control::frame`]); a context of its own before the
    /// first frame.
    pub(crate) egui: egui::Context,
}

/// Whether `panels`, `canvas` and `notations` hold text typed that the work doesn't have yet: a
/// description draft, being typed or refused, a skill's text not yet kept, waiting for its typing to
/// pause or refused by the store, or a value in a notation's field that the model of `session`
/// hasn't got ([`notation_ui::NotationStates::unkept`]). It is unsaved work like a change to the
/// model, so nothing calls the work saved or unchanged, and a close or a quit asks, while it waits
/// (AR-381).
pub(crate) fn typing_unkept(
    session: Option<&archforge_notations::Session>,
    panels: &panels::State,
    canvas: &canvas::State,
    notations: &notation_ui::NotationStates,
) -> bool {
    panels::description_pending(panels) || !skill_tab::unkept(canvas).is_empty() || session.is_some_and(|s| notations.unkept(s.doc()))
}

impl Shell {
    /// A shell over the host's `services`, on Home, making its projects of the notations the app
    /// composed (`notations`), with the notations and the diagram kinds of the screens parts the app
    /// registered (`screens`), each notation's state made from them, and their catalogues and its
    /// own registered.
    pub fn new(
        services: Services,
        notations: &'static archforge_notations::Notations,
        screens: &'static archforge_shell_api::screens::ScreensRegistry,
    ) -> Self {
        let notation_uis = screens.notation_uis();
        // The catalogues go in with the notations the shell knows, before anything is said.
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
            quit_waits: None,
            quit_let_go: None,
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

    /// Opens a project in a new tab and shows it: the workspace replaces Home at the next frame. A
    /// project already open in a tab is shown in it instead.
    pub fn open_project(&mut self, opened: Opened) {
        if self.is_held() {
            self.remember(hold::Waiting::Opened(Box::new(opened)));
            return;
        }
        self.open_error = None;
        // A project made or opened is kept in Dolt: Home no longer asks to install it.
        self.dolt_missing = None;
        // Home's recent list puts it first.
        let now = crate::clock::now();
        self.state.remember(&opened.name, &opened.path, now);
        // It is on `main` now, and the notice has said why just this once.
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
            stayed: None,
            given_up: None,
        });
        self.active = Some(self.tabs.len() - 1);
        self.clear_workspace();
        self.project = Some(opened);
    }

    /// Shows Home; the open projects stay open in their tabs.
    pub fn go_home(&mut self) {
        if self.remember(hold::Waiting::Home) {
            return;
        }
        self.park();
    }

    /// Shows the project of tab `i`, parking the one shown.
    pub fn activate(&mut self, i: usize) {
        if i >= self.tabs.len() || self.tabs[i].closing.is_some() {
            return;
        }
        // Before the check of what is shown: going back to the held tab is the latest choice too.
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

    /// Closes tab `i`'s project, asking first when it holds unsaved changes (Save, Don't save,
    /// Cancel) or when its changes could not be written (Close without writing, confirmed). A
    /// description being typed is written first; one refused counts as unsaved.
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
        // A value refused in its field is unsaved work, and nothing that could not be written.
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

    /// The question for a tab whose work is not in its project, as something else changed that: saving and
    /// not saving are both refused then, so neither is offered.
    fn stopped_outside(&self, i: usize) -> Option<close_ask::Ask> {
        let path = &self.tabs.get(i)?.path;
        let Writing { pending, error } = self.writing(i);
        let why = error.filter(|e| *e == WriteError::ChangedOutside && (pending || self.tab_unsaved(i)))?.words();
        Some(close_ask::Ask::CannotWrite { path: path.clone(), why })
    }

    /// Whether quitting now would leave work of tab `i` behind: its project holds changes not yet saved, or the
    /// host has something of it that it has not written, as after an undo back to the last save.
    fn leaves_work(&self, i: usize) -> bool {
        (self.tab_unsaved(i) || self.writing(i).pending) && !self.given_up(i)
    }

    /// The state of tab `i`'s work: its model's revision, and whether there is text typed that it has not got.
    fn work_of(&self, i: usize) -> (Option<u64>, bool) {
        if self.active == Some(i) {
            return (self.session.as_ref().map(|s| s.revision()), self.typing_unkept());
        }
        self.tabs.get(i).and_then(|t| t.parked.as_ref()).map_or((None, false), |p| {
            let unkept = typing_unkept(p.session.as_ref(), &p.panels, &p.canvas, &p.notation_states);
            (p.session.as_ref().map(|s| s.revision()), unkept)
        })
    }

    /// Whether the person gave up the work of tab `i` as it is now, while quitting.
    fn given_up(&self, i: usize) -> bool {
        self.tabs.get(i).and_then(|t| t.given_up.as_ref()).is_some_and(|g| g.work == self.work_of(i))
    }

    /// Whether quitting waits for a closing. For one without the work that was given up it does so for
    /// [`WRITER_WAIT`] at most.
    fn quit_waits_for_a_closing(&self) -> bool {
        let long = |g: &GivenUp| chat_panel::clock(self).now.saturating_sub(g.at) >= WRITER_WAIT;
        self.tabs.iter().any(|t| t.closing.is_some() && !t.given_up.as_ref().is_some_and(long))
    }

    /// The question that quitting has about the work of tab `i`. None while there is no such work, or all of it
    /// is on its way to the project.
    fn quit_question(&self, i: usize) -> Option<close_ask::Ask> {
        let path = self.tabs.get(i)?.path.clone();
        if let Some(ask) = self.stopped_outside(i) {
            return Some(ask);
        }
        if self.tab_unsaved(i) {
            return Some(close_ask::Ask::Unsaved { path });
        }
        let Writing { pending, error } = self.writing(i);
        error.filter(|_| pending).map(|e| close_ask::Ask::CannotWrite { path, why: e.words() })
    }

    /// What the host says of its writing to tab `i`'s project.
    fn writing(&self, i: usize) -> Writing {
        self.services.projects.as_ref().zip(self.tabs.get(i)).map(|(host, tab)| host.writing(&tab.path)).unwrap_or_default()
    }

    /// Whether tab `i`'s project holds changes not yet saved, text typed that it doesn't have yet
    /// among them (`crate::typing_unkept`; AR-186, AR-381), whether it is shown or parked.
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

    /// Takes back what the project shown says of a closing that a value in a notation's field stopped,
    /// once that value is kept or given up. While a version shows, the value waits with the work set
    /// aside, so this waits too.
    fn settle_value_unkept(&mut self) {
        if self.viewing.is_some() || self.session.as_ref().is_some_and(|s| self.notation_states.unkept(s.doc())) {
            return;
        }
        if let Some(tab) = self.active.and_then(|i| self.tabs.get_mut(i)) {
            tab.close_error.take_if(|why| *why == CloseError::ValueUnkept);
        }
    }

    /// Whether a value in a notation's field is all that tab `i`'s project holds unsaved, which no save
    /// takes: the person corrects it or gives it up.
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

    /// The tab of the project at `path`.
    pub(crate) fn tab_of(&self, path: &std::path::Path) -> Option<usize> {
        self.tabs.iter().position(|t| t.path == path)
    }

    /// Save, then close: the tab's project shows, its save starts, and the tab closes when the
    /// save is done; a project with nothing to write closes at once.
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
        // A save already under way is waited for; what it did not take is asked about again.
        if let Some((_, _, running)) = &self.saving {
            self.close_after_save.push((path, *running));
            return;
        }
        let before = self.save_ticket;
        self.save();
        if self.saving.is_some() && self.save_ticket != before {
            self.close_after_save.push((path, self.save_ticket));
        } else if let Some(why) = self.save_error.clone() {
            // The save could not start: quitting stops, and the question says why.
            self.cancel_quit();
            self.ask = Some(close_ask::Ask::CannotWrite { path, why });
        } else {
            self.close_tab_now(i);
        }
    }

    /// Don't save (`reset`: put back to its last save) or Close without writing (what was written
    /// stays, unsaved): tab `i`'s project closes without its last changes being written.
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
        if self.quitting && !reset {
            self.tabs[i].given_up = Some(GivenUp { at: chat_panel::clock(self).now, work: self.work_of(i) });
        }
        let path = &self.tabs[i].path;
        let Some(rx) =
            self.services.projects.as_ref().map(|host| if reset { host.discard_and_close(path) } else { host.close_without_writing(path) })
        else {
            self.closed(i);
            return;
        };
        self.tabs[i].closing = Some(rx);
        if self.active == Some(i) {
            // Nothing is handed over: what the project held since its last save goes.
            self.stash();
            if let Some(next) = self.neighbour(i) {
                self.activate(next);
            }
        }
    }

    /// Quitting: asks about each project whose work it would leave behind in turn, then lets the window close
    /// ([`Shell::continue_quit`]). The description being typed is written first; one refused counts as unsaved.
    fn start_quit(&mut self, ctx: &egui::Context) {
        if self.remember(hold::Waiting::Quit) {
            // Held until closed: the closing's question comes first, and the quit follows it.
            if let Some(i) = self.active.filter(|_| self.holding.until_closed()) {
                self.close_tab(i);
            }
            return;
        }
        self.leave_version();
        if self.active.is_some() {
            panels::commit_description(self);
        }
        (self.quitting, self.quit_waits) = (true, None);
        self.continue_quit(ctx);
    }

    /// The next step of quitting, once the last question is answered and its closing or save is done: the next
    /// project to ask about, or the window closing. Every project is looked at anew each time, as one may get
    /// work, or fail to be written, while another is asked about; only what the person gave up is not asked about
    /// again. Work on its way to a project that is saved needs no question: it is waited for, [`WRITER_WAIT`] at most.
    fn continue_quit(&mut self, ctx: &egui::Context) {
        let busy = self.is_held() || self.ask.is_some() || !self.close_after_save.is_empty() || self.quit_waits_for_a_closing();
        if !self.quitting || busy {
            return;
        }
        // What the host has not been handed yet it cannot tell of.
        self.write_changes();
        for i in 0..self.tabs.len() {
            // A text that keeps it from going counts as unsaved.
            let _ = self.hand_over_parked(i);
        }
        let left: Vec<usize> = (0..self.tabs.len()).filter(|i| self.leaves_work(*i)).collect();
        let question = left.iter().find_map(|i| self.quit_question(*i).map(|ask| (*i, ask)));
        if question.is_none() && !left.is_empty() {
            let now = chat_panel::clock(self).now;
            if now.saturating_sub(*self.quit_waits.get_or_insert(now)) < WRITER_WAIT {
                return ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        // As at the start, what was typed while quitting waited is work too, once its field lets go: before the
        // window closes, and before a question or another project takes the field away. Then all is looked at anew.
        // A field that has the keyboard back by then, as a list's filter does, holds nothing up.
        let frame = ctx.cumulative_frame_nr();
        if edit_menu::on_field(self) && self.quit_let_go.is_none_or(|then| then + 1 != frame) {
            self.quit_let_go = Some(frame);
            ctx.memory_mut(egui::Memory::stop_text_input);
            return ctx.request_repaint();
        }
        let Some(first) = left.first().copied() else {
            self.quitting = false;
            return self.confirm_quit(ctx);
        };
        let (i, ask) = question.unwrap_or_else(|| {
            let why = i18n::fmt(&i18n::tr("Writing them takes longer than {n} seconds."), &[("n", &WRITER_WAIT.to_string())]);
            (first, close_ask::Ask::CannotWrite { path: self.tabs[first].path.clone(), why })
        });
        self.quit_waits = None;
        if self.active != Some(i) {
            self.activate(i);
        }
        self.ask = Some(ask);
    }

    /// Quitting goes ahead: the window closes, and a folder pick still waiting is let go, so an
    /// answer that comes after all opens, pins or changes nothing (AR-759).
    fn confirm_quit(&mut self, ctx: &egui::Context) {
        self.quit_confirmed = true;
        self.let_go_of_pick();
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    /// Whether a quit asked for has neither gone ahead nor been called off, once the frame has looked
    /// at it: on a field letting go of the keyboard first, waiting for a hold, or asking about unsaved
    /// projects. A folder pick's answer waits meanwhile, for what the quit comes to (AR-759).
    fn quit_asked(&self) -> bool {
        use actions::{Closing, Then};
        matches!(self.edit.closing, Some(Closing::Asked(Then::Quit) | Closing::LetGo(Then::Quit))) || self.holding.quit_waits() || self.quitting
    }

    /// Whether quitting was answered for every unsaved project, so the window closes.
    pub fn quit_confirmed(&self) -> bool {
        self.quit_confirmed
    }

    /// Whether quitting is under way, asking about projects or waiting for what is on its way to them.
    pub fn quitting(&self) -> bool {
        self.quitting
    }

    /// Stops quitting: Cancel on its question, or a save that failed. Nothing is given up any more.
    pub(crate) fn cancel_quit(&mut self) {
        self.quitting = false;
        self.tabs.iter_mut().for_each(|tab| tab.given_up = None);
    }

    /// Closes tab `i`'s project without asking: its last changes are handed over and written, then
    /// it closes.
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
            // The skill text still being typed goes with the last changes, before the host closes;
            // a text the store refused keeps the project open on its tab, which says why.
            skill_tab::sync(self, 0.0, true, None);
            if let Some((skill, _)) = skill_tab::unkept(&self.canvas).first().copied() {
                canvas::open(self, skill);
                self.tabs[i].close_error = Some(CloseError::Said(skill_tab::unkept_reason()));
                return;
            }
            // So does the description being typed; one refused keeps the project open, its
            // refusal shown in Properties and on the tab.
            if panels::commit_description(self) {
                self.tabs[i].close_error = self.panels.notice.clone().map(CloseError::Said);
                self.cancel_quit();
                return;
            }
            // A value still in a notation's field keeps it open too, its reason under the field.
            if self.session.as_ref().is_some_and(|s| self.notation_states.unkept(s.doc())) {
                self.tabs[i].close_error = Some(CloseError::ValueUnkept);
                self.cancel_quit();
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
        // While it closes it steps aside: the tab beside it shows, or Home.
        if self.active == Some(i) {
            self.park();
            if let Some(next) = self.neighbour(i) {
                self.activate(next);
            }
        }
    }

    /// Tab `i`'s project closes: its Chat conversation's program ends, a running turn with it. The
    /// turn is ended here as stopped, its reply so far kept, and written to its own project before
    /// it closes: once the conversation is let go of, the program's own end is not taken any more.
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
        // Its deleted conversations' toasts close and their folders are settled with the host.
        if let Some(path) = self.tabs.get(i).map(|t| t.path.clone()) {
            chat_delete::settle(self, Some(&path));
        }
    }

    /// The open tab nearest `i`, after it first, that is not closing.
    fn neighbour(&self, i: usize) -> Option<usize> {
        let open = |j: &usize| *j != i && self.tabs.get(*j).is_some_and(|t| t.closing.is_none());
        (i + 1..self.tabs.len()).find(open).or_else(|| (0..i).rev().find(open))
    }

    /// The model of parked tab `i`, handed to the host when it changed since its last hand-over.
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

    /// Tab `i`'s project has closed: the tab goes, and the one beside it shows when it was shown
    /// (only a tab closed without a host is still shown here).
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

    /// Closes the project shown, as its tab's close button does.
    pub fn close_project(&mut self) {
        if let Some(i) = self.active {
            self.close_tab(i);
        }
    }

    /// Parks the project shown in its tab, its last changes handed to the host first, the
    /// description being typed among them; Home shows.
    fn park(&mut self) {
        if self.active.is_none() {
            return;
        }
        self.leave_version();
        // A turn running in Chat is stopped: its agent access would reach the next project shown.
        chat_panel::leaving(self);
        skill_tab::sync(self, 0.0, true, None);
        panels::commit_description(self);
        self.write_changes();
        self.stash();
    }

    /// Parks the project shown in its tab as it is, handing nothing over; Home shows.
    fn stash(&mut self) {
        let Some(i) = self.active else { return };
        let Some(project) = self.project.take() else { return };
        self.holding.let_go(&project.path);
        // A drawing under way never outlives the project it was on (AR-128).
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

    /// Empties the fields of the project shown.
    fn clear_workspace(&mut self) {
        // What was set aside belongs to the project going, and never passes to the next one shown.
        self.viewing = None;
        self.loads.call_off();
        // A later opening of the project may be on another branch.
        self.versions.unavailable.clear();
        self.versions.load_failed = None;
        self.session = None;
        self.session_error = None;
        self.adopted = None;
        self.written = None;
        // A save of another project answers for that one, never for this.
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

    /// Where the open project lives, as the status bar says it: the label of the folder new
    /// projects go in when the project is inside it, else its parent folder's name.
    pub fn location(&self) -> Option<String> {
        self.location_of(&self.project.as_ref()?.path)
    }

    /// Where a project lives, as the status bar and Home's recent list say it.
    pub fn location_of(&self, path: &std::path::Path) -> Option<String> {
        if let Some(folder) = &self.services.projects_folder
            && path.starts_with(&folder.path)
        {
            return Some(folder.label.clone());
        }
        path.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned())
    }

    /// What an opening does to a model with the shell's notations
    /// (`notation_ui::open_repair`), for the threads that open, restore and compare models and
    /// for the host's restore.
    pub fn open_repair(&self) -> impl Fn(&mut archforge_mof::Store) + Copy + Send + use<> {
        notation_ui::open_repair(self.notation_uis)
    }

    /// The session of the open project, made once per project from its notations, with the
    /// host's ids. Without an id source, or when the engine refuses, the reason is kept for the
    /// status bar and said once in the log.
    pub(crate) fn adopt_project(&mut self) {
        let Some(project) = &self.project else { return };
        if self.adopted.as_ref() == Some(&project.path) {
            return;
        }
        self.adopted = Some(project.path.clone());
        // A project opened from disk is its rows read back; a new one starts with its Model root,
        // and so does one whose tables hold no row at all (made before projects were saved, or
        // closed before its first change was written): it never held a model.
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
        // The rows read are not kept beside the model built from them.
        if let Some(p) = self.project.as_mut() {
            p.model = None;
        }
        match built {
            Ok(mut s) => {
                // What was read is what the project holds: nothing to write yet.
                if read {
                    self.written = Some(s.revision());
                }
                // A shape an earlier version saved is brought up to date by its notation, each
                // change one step that is written and can be undone.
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

    /// Opens the tabs the project was left with, in their order, the one it showed, panned and
    /// zoomed as it was. A tab whose diagram or skill is gone is left out; with none left,
    /// the project opens on no tab, as a new one does. Opening a diagram is a view command, so
    /// nothing is changed and nothing joins the history.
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

    /// Keeps the view the open project shows as the one to resume it in, once its canvas has
    /// settled (a diagram just opened is fitted first).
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

    /// Hands the model to the host when it changed since the last hand-over, frozen as it is now:
    /// the host's writer builds its rows and writes them a moment later, and says through
    /// [`ProjectHost::writing`] when they could not be. Nothing is handed over in the middle of a drag.
    fn write_changes(&mut self) {
        let (Some(session), Some(host), Some(project)) = (&self.session, &self.services.projects, &self.project) else { return };
        let revision = session.revision();
        if self.written == Some(revision) || session.interacting() || self.holding.writes_stopped() || self.viewing.is_some() {
            return;
        }
        host.write_model(&project.path, session.doc().freeze(), self.notations);
        // A failed opening or closing is old news once the open project changes. The first hand-over, of the
        // model it was shown with, or again after a refused closing, is no change and keeps it said (AR-748).
        if self.written.replace(revision).is_some() {
            self.open_error = None;
            if let Some(tab) = self.active.and_then(|i| self.tabs.get_mut(i)) {
                tab.close_error = None;
            }
        }
    }

    /// Save: the host writes what waits and commits it, a skill's text and a description being
    /// typed included. A description whose write is refused stops the save before the host is
    /// asked: it stays in its field with the refusal, and the project stays unsaved.
    pub fn save(&mut self) {
        self.start_save(None, SavedBy::Person(self.state.user_name.clone()));
    }

    /// Save, asked for over the control channel and recorded as `by`, under `description` when one
    /// is given. Nobody reviewed anything first, so only the host's own check can answer "changed".
    pub fn save_as(&mut self, by: SavedBy, description: Option<String>) {
        self.start_save(description.map(|text| (text, None)), by);
    }

    /// Save version: a save under `description` of the state reviewed at session revision
    /// `reviewed`. When the model has moved since, the host is not asked and the save answers
    /// [`SaveError::Changed`], so nothing unreviewed becomes a version.
    pub fn save_reviewed(&mut self, description: String, reviewed: u64) {
        self.start_save(Some((description, Some(reviewed))), SavedBy::Person(self.state.user_name.clone()));
    }

    /// Whether the status bar says Saved: no change and no text typed that the work hasn't got, and
    /// no save or write failed, which a save tries again. A switch or a restore that left the project where it was
    /// is neither. Save without a description then makes no version, not even an untouched new project's first one.
    pub(crate) fn nothing_to_save(&self) -> bool {
        let stayed = self.active.and_then(|i| self.tabs.get(i)).and_then(|t| t.stayed.as_ref());
        let failed = self.save_error.is_some() && self.save_error.as_ref() != stayed;
        !self.session.as_ref().is_some_and(|s| s.is_dirty()) && !self.typing_unkept() && !failed && !self.write_failed()
    }

    /// Whether the host's last write of the open project failed, its rows not built or not written.
    pub(crate) fn write_failed(&self) -> bool {
        self.write_error().is_some()
    }

    /// Why the host's last write or save of the open project failed, as it says.
    fn write_error(&self) -> Option<WriteError> {
        let (host, project) = self.services.projects.as_ref().zip(self.project.as_ref())?;
        host.writing(&project.path).error
    }

    /// Whether the host writes nothing to the open project, as something else changed it.
    pub(crate) fn changed_outside(&self) -> bool {
        self.write_error() == Some(WriteError::ChangedOutside)
    }

    /// Why the last operation on the open project failed: what it said itself, else that something else has
    /// changed the project, for as long as the host says so.
    pub(crate) fn failure_words(&self) -> Option<String> {
        self.save_error.clone().or_else(|| self.write_error().filter(|e| *e == WriteError::ChangedOutside).map(|e| e.words()))
    }

    /// Hands unsaved work to the host once more, changed since or not: a new branch starts from this, whatever became
    /// of what was handed over before. Its caller waits for a save under way, which takes what had been handed over.
    ///
    /// A model with nothing unsaved is given back instead, for the new branch alone. Handed over, it would wait as
    /// work beside a change from outside, and stop a switch and a closing later. An undo that was refused waits
    /// already: it went over as any change does.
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

    /// Starts a save recorded as `by`: under the description in `review` when there is one, and
    /// only if the model still stands at the revision `review` names when it names one.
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
        // After the writes above, which made typed text a change: no version of nothing (AR-383).
        if review.is_none() && self.nothing_to_save() {
            self.save_error = None;
            return;
        }
        // After the writes above: text still being typed counts as a move, since it was not reviewed.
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

    /// Open project: asks the user for a project, then the host opens the one chosen.
    pub fn open_from_picker(&mut self) {
        self.open_from_picker_in(None);
    }

    /// [`Shell::open_from_picker`] with the picker starting in `folder` (a pinned folder).
    pub fn open_from_picker_in(&mut self, folder: Option<&std::path::Path>) {
        // One opening at a time, and none behind the New project dialog.
        if !self.can_open_project() {
            return;
        }
        let Some(pick) = self.services.pick_project.clone() else { return };
        self.ask_pick(Pick::Open, || pick(folder));
    }

    /// Pin a folder: asks the user for a folder and pins it on Home.
    pub fn pin_from_picker(&mut self) {
        let Some(pick) = self.services.pick_folder.clone() else { return };
        self.ask_pick(Pick::Pin, || pick(&crate::i18n::tr("Pin a folder")));
    }

    /// Asks the host's folder picker through `ask` for `pick`'s folder, unless an opening waits for
    /// the hold, which a pick would turn away. One pick at a time: a pick waiting is let go of
    /// first, so its answer, if it ever comes, does nothing, and asking again is the way past a
    /// picker that never answers (AR-760). `logic` takes the answer.
    pub(crate) fn ask_pick(&mut self, pick: Pick, ask: impl FnOnce() -> std::sync::mpsc::Receiver<Picked>) {
        if !self.open_waits() {
            self.let_go_of_pick();
            self.picking = Some((pick, ask()));
        }
    }

    /// Lets go of the folder pick waiting, without its answer, and withdraws it from the host, so a
    /// picker for it that has not appeared yet never does.
    pub(crate) fn let_go_of_pick(&mut self) {
        if self.picking.take().is_some()
            && let Some(withdraw) = &self.services.withdraw_pick
        {
            withdraw();
        }
    }

    /// Takes the folder pick's answer once it has come, for what it was asked for: Open opens the
    /// project, Pin a folder pins the folder, Change… makes it the new project's folder. A pick
    /// that chose nothing says why when the picker could not appear and nothing on a cancel; a
    /// host gone without answering counts as a cancel, without asking why no picker appeared. While
    /// a quit is asked for, the answer waits: taken once the quit is called off, let go with the
    /// window once it goes ahead.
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
                    // The newest failure is the one said.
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

    /// Opens the project at `path` (from the picker or Home's recent list): a project open in a
    /// tab shows there without asking the host; another opens in a tab of its own while one is free.
    /// One whose tab is closing waits for the closing: it opens afresh once closed, and its tab
    /// shows when the closing is refused (AR-748).
    pub fn open_path(&mut self, path: &std::path::Path) {
        // A folder pick waiting opens its own answer: no other opening starts until it is in.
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
        // The shown model's newest state goes to the host first, as before every change of tab.
        self.write_changes();
        let Some(host) = &self.services.projects else { return };
        self.opening = Some(host.open_on(path, self.state.branch_of(path)));
        self.open_error = None;
        self.picker_error = None;
    }

    /// The answers of a save, of an opening and of closings the host was working on.
    fn poll_host(&mut self) {
        // Closings: a closed tab goes (from the last, so the others keep their places); a refused
        // one stays, and says why.
        for i in (0..self.tabs.len()).rev() {
            let Some(rx) = &self.tabs[i].closing else { continue };
            match rx.try_recv() {
                Ok(Ok(())) => self.closed(i),
                // A project that stays open comes back to the front, saying why.
                Ok(Err(e)) => self.refused_close(i, e),
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.refused_close(i, crate::i18n::tr("The closing stopped without an answer"));
                }
            }
        }
        // Saves, the shown project's and those of projects parked in their tabs. Once one has worked, why an
        // earlier closing failed is old news.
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
            self.finished_save(ticket, outcome);
        }
        if let Some(rx) = &self.dolt_check {
            match rx.try_recv() {
                Ok(answer) => {
                    self.dolt_missing = answer.err();
                    self.dolt_check = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                // No answer: Home keeps what it said, and Look again asks again.
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.dolt_check = None,
            }
        }
        // An answer waits in its channel for the hold to end.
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
                    // Home says so with the way to install it, as after the first look.
                    if let CreateError::DoltMissing { detail } = &e {
                        self.dolt_missing = Some(detail.clone());
                    }
                    self.opened(Some(match e {
                        CreateError::Failed { detail } | CreateError::FolderUnusable { detail } | CreateError::DoltMissing { detail } => detail,
                        // Refused before a tab opened: the projects shown and parked stay as they were.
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

    /// Asks the host to look for Dolt, unless it is looking already; Home shows the answer.
    pub fn look_for_dolt(&mut self) {
        self.dolt_asked = true;
        if self.dolt_check.is_some() {
            return;
        }
        if let Some(host) = &self.services.projects {
            self.dolt_check = Some(host.find_dolt());
        }
    }

    /// Whether Home is looking for Dolt now.
    pub fn looking_for_dolt(&self) -> bool {
        self.dolt_check.is_some()
    }

    /// Whether Save can act now: a model is open, no save is under way, it is not held, no version shows and the Save version dialog is shut.
    pub fn can_save(&self) -> bool {
        self.session.is_some() && self.saving.is_none() && !self.is_held() && self.viewing.is_none() && self.versions.dialog.is_none()
    }

    /// Whether the project shown holds unsaved work.
    pub(crate) fn shown_unsaved(&self) -> bool {
        self.active.is_some_and(|i| self.tab_unsaved(i))
    }

    /// Whether current work holds text typed that it doesn't have yet (`crate::typing_unkept`).
    pub(crate) fn typing_unkept(&self) -> bool {
        typing_unkept(self.session.as_ref(), &self.panels, &self.canvas, &self.notation_states)
    }

    /// Whether File → Generate… can open: a project is open and the dialog is not.
    pub fn can_generate(&self) -> bool {
        self.session.is_some() && self.generate.is_none() && self.about.is_none() && self.versions.dialog.is_none()
    }

    /// Opens About Archforge, with how to support its development.
    pub fn open_about(&mut self) {
        support::open(self);
    }

    /// Opens File → Generate…'s handoff to an agent.
    pub fn open_generate(&mut self) {
        generate::open(self);
    }

    /// Whether Open can act now: the host opens projects, no opening is under way or waits for the
    /// hold, the New project dialog is closed and a tab is free. A folder pick waiting leaves it on:
    /// Open asks anew in its place (AR-760).
    pub fn can_open_project(&self) -> bool {
        home::can_open(self)
            && self.opening.is_none()
            && !self.open_waits()
            && self.new_project.is_none()
            && self.about.is_none()
            && self.versions.dialog.is_none()
    }

    /// Tab `i`'s project stays open: it shows again, its status bar saying why.
    fn refused_close(&mut self, i: usize, why: String) {
        self.tabs[i].closing = None;
        // The host says a change from outside itself, for as long as it holds.
        let said = self.services.projects.as_ref().is_some_and(|h| h.writing(&self.tabs[i].path).error == Some(WriteError::ChangedOutside));
        self.tabs[i].close_error = (!said).then_some(CloseError::Said(why));
        // What became of the work handed over before is not known: the closing may have dropped it, or have put
        // the project back to its last save. So it is handed over again, behind whatever the closing left to do,
        // as soon as the project shows.
        if let Some(parked) = self.tabs[i].parked.as_mut() {
            parked.written = None;
        }
        // Quitting goes on without what was given up, and leaves the project that shows where it is.
        if self.given_up(i) {
            return;
        }
        self.activate(i);
        // Still not known what happened: read-only and held, as before the closing was asked for.
        self.holding.hold_again(&self.tabs[i].path.clone());
    }

    /// Why the project shown could not be closed, when it could not.
    pub fn close_error(&self) -> Option<&CloseError> {
        self.active.and_then(|i| self.tabs.get(i)).and_then(|t| t.close_error.as_ref())
    }

    /// Whether an opening is under way.
    pub fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    /// Whether a save is under way.
    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    /// Keeps how a save went, the latest few, for the agent that asked for it.
    fn finished_save(&mut self, ticket: u64, outcome: SaveState) {
        // Any ending may have made a version, one that failed or went unanswered too: History reads again.
        self.versions.stale = true;
        // A closing that waited for this save goes on, asks again when edits came in meanwhile,
        // or stops with the save's error: asking to close without writing when the host could
        // not write the project's changes, a model it could not turn into rows among them.
        let waiting: Vec<std::path::PathBuf> = self.close_after_save.iter().filter(|(_, t)| *t == ticket).map(|(p, _)| p.clone()).collect();
        self.close_after_save.retain(|(_, t)| *t != ticket);
        for path in waiting {
            let unwritten = self.services.projects.as_ref().is_some_and(|h| h.writing(&path).error.is_some());
            match (&outcome, self.tab_of(&path)) {
                // Asking again would only save again: the tab stays, saying what keeps it open.
                (SaveState::Saved(_), Some(i)) if self.only_value_unkept(i) => {
                    self.cancel_quit();
                    self.close_tab_now(i);
                }
                (SaveState::Saved(_), Some(i)) if self.tab_unsaved(i) => self.ask = Some(close_ask::Ask::Unsaved { path }),
                (SaveState::Saved(_), Some(i)) => self.close_tab_now(i),
                (SaveState::Failed(why), Some(_)) if unwritten => {
                    self.cancel_quit();
                    self.ask = Some(close_ask::Ask::CannotWrite { path, why: why.clone() });
                }
                _ => self.cancel_quit(),
            }
        }
        if self.saves.len() == SAVES_KEPT {
            self.saves.pop_front();
        }
        self.saves.push_back((ticket, outcome));
    }

    /// How the save with `ticket` stands, whichever tab its project is in.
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

    /// At exit, before the host writes what waits: the skill text still being typed is kept and
    /// handed over with the rest, and Chat's deleted conversations of every project are settled
    /// with the agents host, which waits a bounded time for the projects' answers before it stops.
    pub fn before_exit(&mut self) {
        chat_delete::settle(self, None);
        skill_tab::sync(self, 0.0, true, None);
        let parked = self.tabs.iter().filter_map(|t| t.parked.as_ref()).map(|p| &p.canvas);
        for (skill, chars) in std::iter::once(&self.canvas).chain(parked).flat_map(skill_tab::unkept) {
            log::warn!("at exit: the text of skill {skill} ({chars} characters) was refused and is not kept");
        }
        self.write_changes();
    }

    /// Gives the shell the control channel's requests, from every opening (the person's own access
    /// and Chat's): it answers what `requests` brings once per frame, as each request's token
    /// allows.
    pub fn attach_control(&mut self, requests: std::sync::mpsc::Receiver<control::ControlRequest>, generation: control::SessionGeneration) {
        self.control = Some(requests);
        self.generation = generation;
    }

    /// The session generation the channel's requests are checked against.
    pub fn session_generation(&self) -> u64 {
        self.generation.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Another session takes the place of the one shown, or none does: a control request accepted
    /// before this is refused, so it cannot land on a session it was not sent to, and the problems
    /// found in the one before go, so none is shown on an element of this one.
    pub fn session_replaced(&mut self) {
        self.problems = Default::default();
        self.generation.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }

    /// Tells the shell whether the person turned agent access on for this start (its port is
    /// listening), which File ▸ Generate… reports. Attaching the queue or a Chat conversation
    /// holding access doesn't change this.
    pub fn set_own_agent_access(&mut self, on: bool) {
        self.own_agent_access = on;
    }

    /// Asks the window to quit through the normal close path at the next frame.
    pub fn request_quit(&mut self) {
        self.quit_requested = true;
    }

    /// The widgets registered in the most recent frame, with their automation identifiers.
    pub fn widgets(&self) -> &[widgets::Entry] {
        self.registry.entries()
    }

    /// Once per frame, before `ui`: the language, the fonts, the appearance and the exit.
    pub fn logic(&mut self, ctx: &egui::Context) {
        self.frames = self.frames.wrapping_add(1);
        self.egui = ctx.clone();
        // First, so a row acts on the project it was chosen on: polling below can show another.
        menu_bar::keep_valid(self, ctx);
        settings::note_keyboard(ctx);
        // The stored language, once registered, is the one drawn.
        if crate::i18n::language() != self.state.language && !crate::i18n::set_language(&self.state.language) {
            log::warn!("{:?} is not a registered language; {} is used", self.state.language, crate::i18n::language());
            self.state.language = crate::i18n::language().to_string();
        }
        self.fonts.frame(self.services.fonts.as_ref(), ctx);
        // Started in a language whose script no face draws: said once in the log.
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
        // Home and a project closed draw no rail: what the versions' pages hold of another goes here.
        version_details::let_go(self);
        change_view::let_go(self);
        version_details::compare::results::let_go(self);
        // The agent programs and keys are looked for once at start, never by opening Settings.
        ai_agents::start(self);
        ai_agents::poll(self, ctx);
        // Chat's conversations: the host's events.
        chat::frame(self, ctx);
        control::drain(self);
        // The work the agents' calls started on a notation: a result to publish, a deadline due.
        control::frame(self);
        // The Chat panels' conversations: the agent's events, the project's answers, undo's moves.
        chat_panel::frame(self);
        // Deleted conversations: the project's answers, the toast's time, the folders let go.
        chat_delete::frame(self);
        save_version::frame(self);
        branch_ask::frame(self, ctx);
        // While the host works on an opening, a save or a write, the window looks again soon, so
        // its answer shows without waiting for the pointer to move.
        // A write that failed waits for the next change or Save, and the status bar already says
        // why: nothing to look for until then.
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
        // The table's keys, while each action is available; on macOS the menu bar takes an enabled
        // item's keys first.
        let now = ctx.input(|i| i.time);
        edit_menu::deliver(self, ctx);
        version_details::compare::keep(self);
        // An open menu or select list holds the keys, as a native one does; so does a menu a click on
        // its title opens in this frame (AR-518).
        if self.menu_bar.open.is_none() && !menu_bar::clicked(ctx) && version_details::compare::highlight(self).is_none() {
            actions::run_shortcuts(self, ctx);
        }
        actions::follow_close(self, ctx);
        // A skill's text is kept once its typing pauses, and all of it before quitting.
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
        // Quitting, by the menu or the window's close button, asks about unsaved projects first;
        // once each is answered the window closes through the normal path, so the exit hook runs.
        let closing_window = ctx.input(|i| i.viewport().close_requested());
        if closing_window && !self.quit_confirmed {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        if (std::mem::take(&mut self.quit_requested) || closing_window) && !self.quit_confirmed && !self.quitting && self.ask.is_none() {
            // A field with the keyboard lets go first, so a name typed in place is committed and
            // asked about; the quit is asked again in the next frame (`actions::follow_close`).
            if edit_menu::on_field(self) {
                actions::let_go(self, ctx, actions::Then::Quit);
            } else {
                self.start_quit(ctx);
            }
        }
        self.continue_quit(ctx);
        // After the quit, by any way, is asked for in this frame: one going ahead lets the pick go.
        self.take_pick();
        self.drive_loads();
        self.drive_replacement();
        self.run_after_hold(ctx);
        self.reopen_after_closing();
        self.say_skip();
        // Last: a version, a branch or a restore read above may have taken the session's place, and
        // the frame drawn next shows what is found in the model it shows.
        if let Some(session) = &self.session {
            self.problems.refresh(self.notation_uis, session);
        }
        invalid_model::refresh(self);
    }

    /// The window title: the open project's name and the application's, or the application's alone.
    pub fn title(&self) -> String {
        match &self.project {
            // Unsaved changes mark the title with a dot before the name, as they mark its tab: text
            // typed and not yet kept among them.
            Some(p) => {
                let name = if self.shown_unsaved() { format!("• {}", p.name) } else { p.name.clone() };
                crate::i18n::fmt(&crate::i18n::tr("{name} — Archforge"), &[("name", &name)])
            }
            None => "Archforge".to_string(),
        }
    }

    /// Draws the window: the workspace when a project is open, otherwise Home, and the New project
    /// dialog over either while it is open.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.registry.begin_frame();
        field_keys::install(ui.ctx());
        open_requests::install(ui.ctx());
        // Escape closes About before the window behind it is drawn, so no editor there reads it.
        support::dismiss_key(self, ui.ctx());
        let menu_was_open = self.menu_bar.open.is_some();
        let choosing = version_details::compare::keys(self, ui.ctx());
        if !choosing {
            menu_bar::keys(self, ui.ctx());
        }
        // The OS window title follows the in-app title; on a host with a native title bar it is
        // the only title the user sees.
        let title = self.title();
        if self.last_title != title {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        // While a dialog or question, or a menu of the bar, is over the window, the one behind takes no
        // keys: its tree, canvas and editors read keys directly, so the
        // frame's keys are held back while it is drawn and given back for the dialogs. A menu the keys
        // closed this frame counts: Space's typed text arrives beside the key that ran the row. So does
        // one a click on its title opens: the strip reads that click only as it is drawn, after the
        // keys were let through to whatever draws below it (AR-518).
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
        // Before the Edit menu notes which field has the keyboard, so Undo is that field's at once.
        widgets::unveiled(ui.ctx(), self.session.as_ref().map(|s| s.token()));
        edit_menu::note(self, ui.ctx());
        edit_menu::keep_text_selected(self, ui.ctx());
        menu_bar::say_row(self, ui.ctx());
        widgets::place_recorded(ui.ctx(), &self.registry);
        // A project shown in this frame (made, opened or recalled from its tab) gets its model on
        // the next: that frame is asked for now, not left to the pointer's next move.
        if self.project.as_ref().is_some_and(|p| self.adopted.as_ref() != Some(&p.path)) {
            ui.ctx().request_repaint();
        }
        // A quit called off in this frame lets a waiting reopen go on in the next (AR-748).
        if self.reopen_due() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

/// Takes the frame's keyboard events out of the input (keys, typed text, clipboard and
/// composition), leaving pointer and window events, and gives them back.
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
