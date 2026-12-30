use std::fmt;
use std::path::PathBuf;

use archforge_names::Problem;

#[derive(Debug)]
pub enum Error {
    BranchUnclear { path: PathBuf },
    BadName { name: String, problem: Problem },
    NameTaken { path: PathBuf },
    Unfinished { path: PathBuf },
    Cancelled,
    Kept { path: PathBuf, cause: String },
    FolderUnusable { path: PathBuf, why: String },
    NotAProject { path: PathBuf, why: String },
    NotPrivate { path: PathBuf, mode: u32 },
    NotYours { path: PathBuf },
    Foreign { path: PathBuf, entry: String },
    NewerFormat { found: u32, supported: u32 },
    OtherModel { path: PathBuf, found: String, expected: String },
    Damaged { path: PathBuf, why: String },
    ModelTooLarge { why: String },
    NotAVersion { commit: String },
    VersionShape { commit: String, why: String },
    BadMerge { why: String },
    MergeUnfinished { branch: String },
    HistoryCut,
    Dangling { kind: String },
    ChangedOutside,
    NotTaken,
    Unanswered { why: String },
    MergesUnchecked { why: String },
    Scripted { path: PathBuf, what: &'static str },
    TooLarge { what: &'static str, size: usize, max: usize, unit: &'static str },
    Full { what: &'static str, max: usize },
    HeldKey { name: String },
    KeyCheck(archforge_secrets::SecretError),
    ChatValue { what: &'static str, why: String },
    ChatMissing { what: &'static str, id: String },
    ChatsUnreadable { path: PathBuf, why: String },
    ChatUnreadable { id: String, why: String },
    ChatNotDeleted { id: String, why: String },
    ChatNotRestored { id: String, why: String },
    ChatListed { id: String },
    ChatsNotKept { path: PathBuf, why: String },

    Server(archforge_dolt::Error),
    Sql { what: &'static str, source: mysql::Error },
    Io { what: String, path: PathBuf, source: std::io::Error },
}

impl Error {
    pub(crate) fn io(what: impl Into<String>, path: impl Into<PathBuf>, source: std::io::Error) -> Error {
        Error::Io { what: what.into(), path: path.into(), source }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadName { name, problem } => write!(f, "{name:?} cannot name a project file: {problem:?}"),
            Error::NameTaken { path } => write!(f, "{} is already there", path.display()),
            Error::Unfinished { path } => write!(f, "the project {} was not finished; the folder can be deleted", path.display()),
            Error::Cancelled => write!(f, "creating the project was cancelled"),
            Error::Kept { path, cause } => write!(f, "{cause}; {} changed meanwhile and was left in place", path.display()),
            Error::FolderUnusable { path, why } => write!(f, "the folder {} cannot hold projects: {why}", path.display()),
            Error::NotAProject { path, why } => write!(f, "{} is not an Archforge project: {why}", path.display()),
            Error::NotPrivate { path, mode } => write!(
                f,
                "others may change the project folder {} (mode {mode:o}); this happens on drives that keep no permissions, such as FAT, exFAT or network drives",
                path.display()
            ),
            Error::NotYours { path } => write!(f, "the project folder {} belongs to another user", path.display()),
            Error::Foreign { path, entry } => {
                write!(f, "the project {} is refused, because its .dolt is not as Dolt leaves it ({entry})", path.display())
            }
            Error::NewerFormat { found, supported } => write!(f, "the project is in format {found}; this Archforge reads up to format {supported}"),
            Error::OtherModel { path, found, expected } => {
                write!(f, "it was made by another version of Archforge; {} holds model tables {found} where this one has {expected}", path.display())
            }
            Error::Damaged { path, why } => write!(f, "the project {} is damaged: {why}", path.display()),
            Error::ModelTooLarge { why } => write!(f, "the model is larger than Archforge reads: {why}"),
            Error::NotAVersion { commit } => write!(f, "{commit:?} is not a version of this project"),
            Error::VersionShape { commit, why } => write!(f, "the version {commit} cannot be read by this Archforge: {why}"),
            Error::BranchUnclear { path } => write!(f, "whether a branch of {} was renamed cannot be told", path.display()),
            Error::BadMerge { why } => f.write_str(why),
            Error::MergeUnfinished { branch } => {
                write!(
                    f,
                    "a merge in it is not finished. Finish it, or give it up with this command in the project's database folder:\ndolt --branch={branch} merge --abort"
                )
            }
            Error::HistoryCut => f.write_str("its history was cut, so its merges cannot be checked. Make a full copy with `dolt clone`."),
            Error::Dangling { kind } => {
                write!(f, "{kind} refers to something that is gone. A merge has removed it. Go back to before the last merge. The manual says how.")
            }
            Error::ChangedOutside => f.write_str("the project was changed outside Archforge, so nothing was written over it"),
            Error::NotTaken => f.write_str("the branch was not read before it was written"),
            Error::Unanswered { why } => write!(f, "whether an earlier write arrived cannot be told yet: {why}"),
            Error::MergesUnchecked { why } => write!(f, "its merges could not be checked: {why}"),
            Error::Scripted { path, what } => write!(f, "the project {} holds {what}, which Archforge does not run", path.display()),
            Error::TooLarge { what, size, max, unit } => write!(f, "{what} of {size} {unit} is longer than the {max} {unit} allowed"),
            Error::Full { what, max } => write!(f, "{what} already holds {max}, the most it may"),
            Error::HeldKey { name } => write!(f, "the message holds the API key kept as {name}; it is neither sent nor stored"),
            Error::KeyCheck(e) => write!(f, "the message cannot be checked against the API keys Archforge keeps: {e}"),
            Error::ChatValue { what, why } => write!(f, "{what} cannot be stored: {why}"),
            Error::ChatMissing { what, id } => write!(f, "no {what} {id} is in the project"),
            Error::ChatsUnreadable { path, why } => write!(f, "the conversations in the project {} cannot be read: {why}", path.display()),
            Error::ChatUnreadable { id, why } => write!(f, "the conversation {id} cannot be read: {why}"),
            Error::ChatNotDeleted { id, why } => write!(f, "the conversation {id} is not deleted: {why}"),
            Error::ChatListed { id } => write!(f, "the conversation {id} cannot be brought back: it is in the conversation list already"),
            Error::ChatNotRestored { id, why } => write!(f, "the conversation {id} cannot be brought back: {why}"),
            Error::ChatsNotKept { path, why } => {
                write!(f, "the conversations in the project {} could not be kept, so it is not put back to its last save: {why}", path.display())
            }

            Error::Server(e) => write!(f, "{e}"),
            Error::Sql { what, source } => write!(f, "{what}: {source}"),
            Error::Io { what, path, source } => write!(f, "{what} {}: {source}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Server(e) => Some(e),
            Error::KeyCheck(e) => Some(e),
            Error::Sql { source, .. } => Some(source),
            Error::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}
