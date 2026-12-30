use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{AgentError, sys};

pub const MAX_CONVERSATION_ID_BYTES: usize = 64;

const CONVERSATION_PREFIX: &str = "conversation-";
const PROBE_PREFIX: &str = "probe-";
pub(crate) const SCRATCH_TRIES: u32 = 64;
const TEMP_TRIES: u32 = 16;
const HOME: &str = "home";
const CONFIG: &str = "config";
const WORK: &str = "work";
const TMP: &str = "tmp";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ConversationId(String);

impl ConversationId {
    pub fn new(id: &str) -> Result<ConversationId, AgentError> {
        let refuse = |reason: &str| AgentError::InvalidConversationId { bytes: id.len(), reason: reason.to_owned() };
        if id.is_empty() {
            return Err(refuse("it is empty"));
        }
        if id.len() > MAX_CONVERSATION_ID_BYTES {
            return Err(refuse("it is too long"));
        }
        if !id.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit()) {
            return Err(refuse("it does not start with a lowercase letter or a digit"));
        }
        if !id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') {
            return Err(refuse("it holds a character other than a lowercase letter, a digit or a hyphen"));
        }
        Ok(ConversationId(id.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ConversationId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Workspace {
    root: PathBuf,
    uid: u32,
}

impl Workspace {
    pub fn open(root: &Path) -> Result<Workspace, AgentError> {
        if !sys::AVAILABLE {
            return Err(AgentError::NotAvailable);
        }
        let problem = |problem: String| AgentError::Folder { path: root.to_path_buf(), problem };
        if !root.is_absolute() {
            return Err(problem("is not an absolute path".to_owned()));
        }
        let uid = sys::current_uid();
        match std::fs::symlink_metadata(root) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                sys::make_private_folder(root, true).map_err(|e| problem(format!("cannot be made: {e}")))?;
            }
            Err(e) => return Err(problem(format!("cannot be read: {e}"))),
            Ok(_) => {}
        }
        check_private(root, uid)?;
        let root = root.canonicalize().map_err(|e| problem(format!("cannot be resolved: {e}")))?;
        Ok(Workspace { root, uid })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn conversation(&self, id: &ConversationId) -> Result<ConversationFolder, AgentError> {
        let path = self.root.join(format!("{CONVERSATION_PREFIX}{id}"));
        ensure_private(&path, self.uid)?;
        for inner in [HOME, CONFIG, WORK, TMP] {
            ensure_private(&path.join(inner), self.uid)?;
        }
        Ok(ConversationFolder { id: id.clone(), home: path.join(HOME), config: path.join(CONFIG), work: path.join(WORK), tmp: path.join(TMP), path })
    }

    pub fn move_conversation(&self, id: &ConversationId, to: &ConversationId) -> Result<bool, AgentError> {
        let path = self.root.join(format!("{CONVERSATION_PREFIX}{id}"));
        let target = self.root.join(format!("{CONVERSATION_PREFIX}{to}"));
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(AgentError::Folder { path, problem: format!("cannot be read: {e}") }),
            Ok(meta) => {
                if let Some(problem) = sys::private_folder_problem(&meta, self.uid) {
                    return Err(AgentError::Folder { path, problem: format!("{problem}, so it is not moved") });
                }
            }
        }
        match std::fs::symlink_metadata(&target) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Ok(_) => return Err(AgentError::Folder { path: target, problem: "is taken, so nothing is moved there".into() }),
            Err(e) => return Err(AgentError::Folder { path: target, problem: format!("cannot be read: {e}") }),
        }
        std::fs::rename(&path, &target).map_err(|e| AgentError::Folder { path, problem: format!("cannot be moved: {e}") })?;
        Ok(true)
    }

    pub fn remove_conversation(&self, id: &ConversationId) -> Result<bool, AgentError> {
        let path = self.root.join(format!("{CONVERSATION_PREFIX}{id}"));
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(AgentError::Folder { path, problem: format!("cannot be read: {e}") }),
            Ok(meta) => {
                if let Some(problem) = sys::private_folder_problem(&meta, self.uid) {
                    return Err(AgentError::Folder { path, problem: format!("{problem}, so it is not removed") });
                }
            }
        }
        std::fs::remove_dir_all(&path).map_err(|e| AgentError::Folder { path, problem: format!("cannot be removed: {e}") })?;
        Ok(true)
    }

    pub(crate) fn scratch(&self, prefix: &str) -> Result<ScratchFolder, AgentError> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        self.scratch_with(prefix, &[HOME, CONFIG, WORK, TMP], &NEXT)
    }

    fn scratch_with(&self, prefix: &str, inner: &[&str], next: &AtomicU64) -> Result<ScratchFolder, AgentError> {
        let mut last = None;
        for _ in 0..SCRATCH_TRIES {
            let n = next.fetch_add(1, Ordering::Relaxed);
            let name = format!("{prefix}-{}-{n}", std::process::id());
            let path = self.root.join(&name);
            match sys::make_private_folder(&path, false) {
                Ok(()) => {
                    let mut guard = ScratchFolder { path: path.clone(), uid: self.uid, folder: None };
                    check_private(&path, self.uid)?;
                    for folder in inner {
                        let inside = path.join(folder);
                        sys::make_private_folder(&inside, false)
                            .map_err(|e| AgentError::Folder { path: inside.clone(), problem: format!("cannot be made: {e}") })?;
                        check_private(&inside, self.uid)?;
                    }
                    let id = ConversationId::new(&name)?;
                    let folder =
                        ConversationFolder { id, home: path.join(HOME), config: path.join(CONFIG), work: path.join(WORK), tmp: path.join(TMP), path };
                    guard.folder = Some(folder);
                    return Ok(guard);
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => last = Some(e),
                Err(e) => return Err(AgentError::Folder { path, problem: format!("cannot be made: {e}") }),
            }
        }
        let detail = last.map(|e| e.to_string()).unwrap_or_default();
        Err(AgentError::Folder {
            path: self.root.clone(),
            problem: format!("has no free name for a {prefix} folder after {SCRATCH_TRIES} tries: {detail}"),
        })
    }

    pub(crate) fn probe_folder(&self) -> Result<ProbeFolder, AgentError> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let mut last = None;
        for _ in 0..16 {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = self.root.join(format!("{PROBE_PREFIX}{}-{n}", std::process::id()));
            match sys::make_private_folder(&path, false) {
                Ok(()) => {
                    check_private(&path, self.uid)?;
                    return Ok(ProbeFolder { path });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => last = Some(e),
                Err(e) => return Err(AgentError::Folder { path, problem: format!("cannot be made: {e}") }),
            }
        }
        let detail = last.map(|e| e.to_string()).unwrap_or_default();
        Err(AgentError::Folder { path: self.root.clone(), problem: format!("has no free name for a probe folder: {detail}") })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationFolder {
    id: ConversationId,
    path: PathBuf,
    home: PathBuf,
    config: PathBuf,
    work: PathBuf,
    tmp: PathBuf,
}

impl ConversationFolder {
    pub fn id(&self) -> &ConversationId {
        &self.id
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn config(&self) -> &Path {
        &self.config
    }

    pub fn work(&self) -> &Path {
        &self.work
    }

    pub fn tmp(&self) -> &Path {
        &self.tmp
    }
}

#[derive(Debug)]
pub(crate) struct ProbeFolder {
    path: PathBuf,
}

impl ProbeFolder {
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ProbeFolder {
    fn drop(&mut self) {
        if let Err(e) = std::fs::remove_dir_all(&self.path) {
            log::warn!("the probe folder {} stays: {e}", self.path.display());
        }
    }
}

#[derive(Debug)]
pub(crate) struct ScratchFolder {
    path: PathBuf,
    uid: u32,
    folder: Option<ConversationFolder>,
}

impl ScratchFolder {
    pub(crate) fn folder(&self) -> Option<&ConversationFolder> {
        self.folder.as_ref()
    }
}

impl Drop for ScratchFolder {
    fn drop(&mut self) {
        match std::fs::symlink_metadata(&self.path) {
            Ok(meta) => {
                if let Some(problem) = sys::private_folder_problem(&meta, self.uid) {
                    log::warn!("the scratch folder {} {problem}, so it is not removed", self.path.display());
                    return;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => return,
            Err(e) => {
                log::warn!("the scratch folder {} cannot be read, so it stays: {e}", self.path.display());
                return;
            }
        }
        if let Err(e) = std::fs::remove_dir_all(&self.path) {
            log::warn!("the scratch folder {} stays: {e}", self.path.display());
        }
    }
}

pub(crate) fn write_private_file(path: &Path, bytes: &[u8], purpose: &str) -> Result<(), AgentError> {
    let failed = |problem: String| AgentError::Folder { path: path.to_path_buf(), problem };
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(failed(format!("cannot hold {purpose}: it names no file in a folder")));
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut created = None;
    for _ in 0..TEMP_TRIES {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let mut temp_name = std::ffi::OsString::from(".");
        temp_name.push(name);
        temp_name.push(format!(".tmp-{}-{n}", std::process::id()));
        let temp = parent.join(temp_name);
        match sys::create_private_file(&temp) {
            Ok(file) => {
                created = Some((temp, file));
                break;
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(failed(format!("could not hold {purpose}: its temporary file could not be made: {e}"))),
        }
    }
    let Some((temp, mut file)) = created else {
        return Err(failed(format!("could not hold {purpose}: no free name for its temporary file after {TEMP_TRIES} tries")));
    };
    let uid = sys::current_uid();
    let prepared = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .map_err(|e| format!("could not be written: {e}"))
        .and_then(|()| file.metadata().map_err(|e| format!("could not be checked: {e}")))
        .and_then(|handle| match sys::same_private_file(&handle, &temp, uid) {
            Some(problem) => Err(format!("its temporary file {problem}")),
            None => Ok(()),
        })
        .and_then(|()| std::fs::rename(&temp, path).map_err(|e| format!("could not be put in place: {e}")));
    drop(file);
    if let Err(problem) = prepared {
        if let Err(e) = std::fs::remove_file(&temp) {
            log::warn!("the temporary file for {purpose} in {} stays: {e}", parent.display());
        }
        return Err(failed(format!("could not hold {purpose}: {problem}")));
    }
    if let Err(e) = std::fs::File::open(parent).and_then(|dir| dir.sync_all()) {
        log::warn!("the folder {} could not be synchronised after writing {purpose}: {e}", parent.display());
    }
    Ok(())
}

pub(crate) fn ensure_private(path: &Path, uid: u32) -> Result<(), AgentError> {
    match sys::make_private_folder(path, false) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(AgentError::Folder { path: path.to_path_buf(), problem: format!("cannot be made: {e}") }),
    }
    check_private(path, uid)
}

pub(crate) fn check_private(path: &Path, uid: u32) -> Result<(), AgentError> {
    let meta =
        std::fs::symlink_metadata(path).map_err(|e| AgentError::Folder { path: path.to_path_buf(), problem: format!("cannot be read: {e}") })?;
    match sys::private_folder_problem(&meta, uid) {
        Some(problem) => Err(AgentError::Folder { path: path.to_path_buf(), problem }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("archforge-folder-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[cfg(unix)]
    #[test]
    fn a_private_file_is_written_whole_and_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = scratch_dir("private-file");
        let target = dir.join("copy.json");
        write_private_file(&target, b"first", "a test copy").unwrap();
        write_private_file(&target, b"second", "a test copy").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"second");
        assert_eq!(std::fs::symlink_metadata(&target).unwrap().permissions().mode() & 0o7777, 0o600);
        assert_eq!(names(&dir), vec!["copy.json".to_owned()], "no temporary file stays");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_link_at_the_target_never_lets_the_write_reach_its_target() {
        let dir = scratch_dir("private-link");
        let outside = dir.join("outside.txt");
        std::fs::write(&outside, b"keep me").unwrap();
        let inner = dir.join("inner");
        std::fs::create_dir(&inner).unwrap();
        let target = inner.join("copy.json");
        std::os::unix::fs::symlink(&outside, &target).unwrap();
        write_private_file(&target, b"new content", "a test copy").unwrap();
        assert_eq!(std::fs::read(&outside).unwrap(), b"keep me", "the linked file is untouched");
        let meta = std::fs::symlink_metadata(&target).unwrap();
        assert!(meta.file_type().is_file(), "the link was replaced by a regular file");
        assert_eq!(std::fs::read(&target).unwrap(), b"new content");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_write_removes_only_its_temporary_file() {
        let dir = scratch_dir("private-fail");
        let target = dir.join("copy.json");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("inside"), b"x").unwrap();
        let error = write_private_file(&target, b"data", "a test copy").unwrap_err();
        assert!(matches!(&error, AgentError::Folder { problem, .. } if problem.contains("a test copy")), "{error:?}");
        assert!(!error.to_string().contains("data"));
        assert_eq!(names(&dir), vec!["copy.json".to_owned()], "only the temporary file went");
        assert!(target.join("inside").is_file(), "the target is kept");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn scratch_folders_claim_a_free_name_and_go_when_dropped() {
        let base = scratch_dir("scratch");
        let ws = Workspace::open(&base.join("ws")).unwrap();
        let all = [HOME, CONFIG, WORK, TMP];
        let counter = AtomicU64::new(0);
        for n in 0..3 {
            let taken = ws.root().join(format!("codex-{}-{n}", std::process::id()));
            std::fs::create_dir(&taken).unwrap();
            std::fs::write(taken.join("theirs"), b"x").unwrap();
        }
        let folder = ws.scratch_with("codex", &all, &counter).unwrap();
        let path = folder.path.clone();
        assert!(path.ends_with(format!("codex-{}-3", std::process::id())), "{}", path.display());
        let inner = folder.folder().unwrap();
        for dir in [inner.home(), inner.config(), inner.work(), inner.tmp()] {
            assert!(dir.is_dir() && dir.starts_with(&path));
        }
        drop(folder);
        assert!(!path.exists(), "the folder went with its guard");
        for n in 0..3 {
            assert!(ws.root().join(format!("codex-{}-{n}", std::process::id())).join("theirs").is_file(), "a taken name was touched");
        }
        let full = AtomicU64::new(0);
        for n in 0..u64::from(SCRATCH_TRIES) {
            std::fs::create_dir(ws.root().join(format!("full-{}-{n}", std::process::id()))).unwrap();
        }
        let error = ws.scratch_with("full", &all, &full).unwrap_err();
        assert!(matches!(&error, AgentError::Folder { problem, .. } if problem.contains("no free name")), "{error:?}");
        assert_eq!(full.load(Ordering::Relaxed), u64::from(SCRATCH_TRIES), "exactly the tries");
        let made = ws.scratch("codex").unwrap();
        assert!(made.folder().is_some());
        drop(made);
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_scratch_folder_that_fails_to_fill_removes_only_itself() {
        let base = scratch_dir("scratch-fail");
        let ws = Workspace::open(&base.join("ws")).unwrap();
        std::fs::create_dir(ws.root().join("neighbour")).unwrap();
        let error = ws.scratch_with("codex", &["home", "missing/inner"], &AtomicU64::new(0)).unwrap_err();
        assert!(matches!(error, AgentError::Folder { .. }), "{error:?}");
        assert_eq!(names(ws.root()), vec!["neighbour".to_owned()]);
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn conversation_ids_are_checked_and_never_repeated_when_refused() {
        assert!(ConversationId::new("6f1c0a52-9d3e-4b7a-8f00-1234567890ab").is_ok());
        assert!(ConversationId::new("a").is_ok());
        for bad in ["", "-a", "A", "a_b", "a/b", "..", "a b", &"a".repeat(65)] {
            let error = ConversationId::new(bad).unwrap_err();
            assert!(matches!(error, AgentError::InvalidConversationId { .. }), "{bad}");
            if bad.len() > 1 {
                assert!(!error.to_string().contains(bad), "{error}");
            }
        }
    }
}
