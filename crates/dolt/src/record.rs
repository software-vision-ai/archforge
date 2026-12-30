use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::Error;
use crate::recovery::valid_pid;

const CAP: u64 = 4096;

fn fits(len: usize) -> bool {
    u64::try_from(len).is_ok_and(|n| n <= CAP)
}

pub(crate) const LOCK_WAIT: Duration = Duration::from_millis(if cfg!(test) { 100 } else { 2000 });

#[derive(Debug)]
pub(crate) struct Held {
    lock: std::fs::File,
    record: PathBuf,
}

impl Drop for Held {
    fn drop(&mut self) {
        let _ = self.lock.unlock();
    }
}

pub(crate) fn hold(file: &Path, wait: Duration) -> Result<Held, Error> {
    let path = file.with_extension("lock");
    if std::fs::symlink_metadata(&path).is_ok_and(|m| !m.is_file()) {
        return Err(Error::io("cannot lock", &path, std::io::Error::other("it is not a plain file")));
    }
    let lock = std::fs::File::options().read(true).append(true).create(true).open(&path).map_err(|e| Error::io("cannot open", &path, e))?;
    let asked = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => return Ok(Held { lock, record: file.to_path_buf() }),
            Err(std::fs::TryLockError::WouldBlock) if asked.elapsed() < wait => {
                #[cfg(test)]
                tests::waiting();
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(std::fs::TryLockError::WouldBlock) => {
                let stalled = std::io::Error::new(std::io::ErrorKind::TimedOut, format!("another change of the server record took over {wait:?}"));
                return Err(Error::io("cannot lock", &path, stalled));
            }
            Err(std::fs::TryLockError::Error(e)) => return Err(Error::io("cannot lock", &path, e)),
        }
    }
}

fn locked<T>(file: &Path, wait: Duration, change: impl FnOnce() -> T) -> Result<T, Error> {
    let _held = hold(file, wait)?;
    Ok(change())
}

enum Found {
    Absent,
    Bad(&'static str),
    Good(Record),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Record {
    pub data_dir: String,
    pub server_pid: Option<u32>,
    pub run_root: String,
    pub run_dir: String,
    pub command: Vec<String>,
    pub owner_pid: u32,
    pub owner_started: String,
}

pub(crate) fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn name(data_dir: &str) -> String {
    format!("{:016x}", fnv1a64(data_dir.as_bytes()))
}

pub(crate) fn path(records: &Path, data_dir: &str) -> PathBuf {
    records.join(format!("{}.json", name(data_dir)))
}

pub(crate) fn read(records: &Path, data_dir: &str) -> Result<Option<Record>, Error> {
    read_file(&path(records, data_dir), Some(data_dir))
}

pub(crate) fn all(records: &Path) -> Result<Vec<(PathBuf, Record)>, Error> {
    let entries = match std::fs::read_dir(records) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(Error::io("cannot list", records, e)),
    };
    Ok(listed(records, entries.map(|e| e.map(|e| e.path()))))
}

fn listed(records: &Path, files: impl IntoIterator<Item = std::io::Result<PathBuf>>) -> Vec<(PathBuf, Record)> {
    let mut out = Vec::new();
    for file in files {
        let p = match file {
            Ok(p) => p,
            Err(e) => {
                log::warn!("the server records in {} were not all listed, so the sweep leaves out the rest: {e}", records.display());
                break;
            }
        };
        if p.extension().is_some_and(|x| x == "json") {
            match read_file(&p, None) {
                Ok(Some(r)) => out.push((p, r)),
                Ok(None) => {}
                Err(e) => log::warn!("the server record {} is left out of the sweep: {e}", p.display()),
            }
        }
    }
    out
}

fn read_file(file: &Path, project: Option<&str>) -> Result<Option<Record>, Error> {
    let found = match load(file, project)? {
        Found::Bad(_) => locked(file, LOCK_WAIT, || {
            #[cfg(test)]
            tests::in_change(file);
            let again = load(file, project)?;
            if let Found::Bad(why) = &again {
                set_aside(file, why)?;
            }
            Ok(again)
        })??,
        found => found,
    };
    Ok(if let Found::Good(r) = found { Some(r) } else { None })
}

fn load(file: &Path, project: Option<&str>) -> Result<Found, Error> {
    let f = match std::fs::File::open(file) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Found::Absent),
        Err(e) => return Err(Error::io("cannot read", file, e)),
    };
    let mut bytes = Vec::new();
    f.take(CAP + 1).read_to_end(&mut bytes).map_err(|e| Error::io("cannot read", file, e))?;
    if !fits(bytes.len()) {
        return Ok(Found::Bad("it is too large"));
    }
    Ok(match serde_json::from_slice::<Record>(&bytes) {
        Ok(r) if project.is_some_and(|p| p != r.data_dir) => Found::Bad("it names another project"),
        Ok(r) if r.server_pid.is_none_or(valid_pid) && valid_pid(r.owner_pid) && Path::new(&r.run_root).is_absolute() => Found::Good(r),
        _ => Found::Bad("it cannot be read"),
    })
}

fn set_aside(file: &Path, why: &str) -> Result<(), Error> {
    let Some(target) = (1..100).map(|n| file.with_extension(format!("json.damaged-{n}"))).find(|t| !t.exists()) else {
        return Err(Error::io("cannot set aside", file, std::io::Error::other(format!("{why}, and too many were set aside before it"))));
    };
    std::fs::rename(file, &target).map_err(|e| Error::io("cannot set aside", file, e))?;
    log::warn!("the server record {} was set aside as {}: {why}", file.display(), target.display());
    Ok(())
}

fn own_folder<'a>(held: &'a Held, r: &Record) -> Result<&'a Path, Error> {
    let file = &held.record;
    let own = file.parent().filter(|d| path(d, &r.data_dir) == *file);
    own.ok_or_else(|| Error::io("cannot write", file, std::io::Error::other("the lock held is another record's")))
}

fn write_tmp(held: &Held, r: &Record) -> Result<PathBuf, Error> {
    use std::io::Write;
    let records = own_folder(held, r)?;
    let json = |r: &Record| serde_json::to_vec_pretty(r).map_err(|e| Error::io("cannot write", records, std::io::Error::other(e)));
    let largest = json(&Record { server_pid: Some(u32::MAX), ..r.clone() })?.len();
    if !fits(largest) {
        return Err(Error::RecordTooLarge { project: r.data_dir.clone(), len: largest, max: CAP });
    }
    let bytes = json(r)?;
    let tmp = records.join(format!(".record-{}-{}.tmp", name(&r.data_dir), crate::secret::random_name(8)?));
    let mut f = std::fs::File::create_new(&tmp).map_err(|e| Error::io("cannot write", &tmp, e))?;
    match f.write_all(&bytes).and_then(|()| f.sync_all()) {
        Ok(()) => Ok(tmp),
        Err(e) => {
            remove(&tmp);
            Err(Error::io("cannot write", &tmp, e))
        }
    }
}

pub(crate) fn write_new(held: &Held, r: &Record) -> Result<bool, Error> {
    let file = &held.record;
    let tmp = write_tmp(held, r)?;
    #[cfg(test)]
    tests::in_change(file);
    let linked = std::fs::hard_link(&tmp, file);
    remove(&tmp);
    match linked {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(Error::io("cannot write", file, e)),
    }
}

pub(crate) fn complete(held: &Held, pending: &Record, server_pid: u32) -> Result<(), Error> {
    let file = &held.record;
    if !matches!(load(file, Some(&pending.data_dir))?, Found::Good(r) if r == *pending) {
        return Err(Error::io("cannot complete", file, std::io::Error::other("it is no longer this start's record")));
    }
    let done = Record { server_pid: Some(server_pid), ..pending.clone() };
    let tmp = write_tmp(held, &done)?;
    std::fs::rename(&tmp, file).map_err(|e| {
        remove(&tmp);
        Error::io("cannot write", file, e)
    })
}

pub(crate) fn look(held: &Held, data_dir: &str) -> Result<Option<Record>, Error> {
    match load(&held.record, Some(data_dir))? {
        Found::Absent => Ok(None),
        Found::Good(r) => Ok(Some(r)),
        Found::Bad(why) => Err(Error::io("cannot read", &held.record, std::io::Error::other(why))),
    }
}

pub(crate) fn remove_if(records: &Path, data_dir: &str, server_pid: u32) -> bool {
    remove_while(&path(records, data_dir), |r| r.data_dir == data_dir && r.server_pid == Some(server_pid))
}

pub(crate) fn remove_while(file: &Path, is_it: impl Fn(&Record) -> bool) -> bool {
    let gone = locked(file, LOCK_WAIT, || remove_looked(file, &is_it));
    gone.and_then(|looked| looked).unwrap_or_else(|e| {
        log::warn!("the server record {} stays: {e}", file.display());
        false
    })
}

pub(crate) fn remove_held(held: &Held, is_it: impl Fn(&Record) -> bool) -> bool {
    remove_looked(&held.record, &is_it).unwrap_or_else(|e| {
        log::warn!("the server record {} stays: {e}", held.record.display());
        false
    })
}

fn remove_looked(file: &Path, is_it: &impl Fn(&Record) -> bool) -> Result<bool, Error> {
    match load(file, None)? {
        Found::Good(r) if is_it(&r) => {
            #[cfg(test)]
            tests::in_change(file);
            remove(file);
            Ok(!file.exists())
        }
        found => Ok(matches!(found, Found::Absent)),
    }
}

pub(crate) fn remove(file: &Path) {
    if let Err(e) = std::fs::remove_file(file)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("the server record {} could not be removed: {e}", file.display());
    }
}

fn temporary_of(file: &std::ffi::OsStr) -> Option<&str> {
    let (record, random) = file.to_str()?.strip_prefix(".record-")?.strip_suffix(".tmp")?.split_once('-')?;
    let hex = record.len() == 16 && record.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    (hex && random.len() == 8 && random.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())).then_some(record)
}

pub(crate) fn clear_temporaries(records: &Path) {
    let entries = match std::fs::read_dir(records) {
        Ok(entries) => entries,
        Err(e) => {
            log::warn!("the temporary server records in {} stay: {e}", records.display());
            return;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => {
                log::warn!("the temporary server records in {} were not all looked at: {e}", records.display());
                break;
            }
        };
        let (tmp, file) = (entry.path(), entry.file_name());
        let Some(record) = temporary_of(&file) else { continue };
        let left = match hold(&records.join(format!("{record}.json")), Duration::ZERO) {
            Ok(_held) => match std::fs::symlink_metadata(&tmp) {
                Ok(m) if m.is_file() => std::fs::remove_file(&tmp).err(),
                Ok(_) => Some(std::io::Error::other("it is not a plain file")),
                Err(e) => Some(e),
            },
            Err(Error::Io { source, .. }) if source.kind() == std::io::ErrorKind::TimedOut => {
                Some(std::io::Error::other("its record's lock is held, so a change of it may be under way"))
            }
            Err(e) => Some(std::io::Error::other(e.to_string())),
        };
        match left {
            None => log::info!("the temporary server record {} was removed: no write of its record was under way", tmp.display()),
            Some(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Some(e) => log::warn!("the temporary server record {} stays: {e}", tmp.display()),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        pub(crate) static IN_CHANGE: RefCell<Option<Box<dyn FnOnce(&Path)>>> = const { RefCell::new(None) };
        pub(crate) static WAITING: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
    }

    pub(crate) fn waiting() {
        if let Some(hook) = WAITING.with(|h| h.borrow_mut().take()) {
            hook();
        }
    }

    pub(crate) fn in_change(file: &Path) {
        if let Some(hook) = IN_CHANGE.with(|h| h.borrow_mut().take()) {
            hook(file);
        }
    }

    pub(crate) fn write_new(records: &Path, r: &Record) -> Result<bool, Error> {
        super::write_new(&hold(&path(records, &r.data_dir), LOCK_WAIT)?, r)
    }

    pub(crate) fn temporary(records: &Path, data_dir: &str, random: &str) -> PathBuf {
        records.join(format!(".record-{}-{random}.tmp", name(data_dir)))
    }

    fn another_change_tries(refused: &std::rc::Rc<std::cell::Cell<bool>>) {
        let refused = refused.clone();
        IN_CHANGE.with(|h| *h.borrow_mut() = Some(Box::new(move |file: &Path| refused.set(locked(file, Duration::ZERO, || ()).is_err()))));
    }

    pub(crate) fn rec(data_dir: &str) -> Record {
        Record {
            data_dir: data_dir.into(),
            server_pid: Some(7),
            run_root: "/t".into(),
            run_dir: "/t/af-abcdefgh".into(),
            command: vec!["dolt".into()],
            owner_pid: 8,
            owner_started: "x".into(),
        }
    }

    #[test]
    fn fnv_matches_its_published_vectors() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(fnv1a64(b"foobar"), 0x8594_4171_f739_67e8);
    }

    #[test]
    fn records_round_trip_and_bad_ones_are_set_aside() {
        let dir = crate::home::tests::scratch("records");
        assert!(write_new(&dir, &rec("/p/a")).unwrap());
        assert_eq!(read(&dir, "/p/a").unwrap(), Some(rec("/p/a")));
        let mut other = rec("/p/a");
        other.server_pid = Some(99);
        assert!(!write_new(&dir, &other).unwrap());
        remove_if(&dir, "/p/a", 99);
        assert_eq!(read(&dir, "/p/a").unwrap(), Some(rec("/p/a")));
        assert_eq!(all(&dir).unwrap().len(), 1);
        std::fs::write(path(&dir, "/p/b"), "{ damaged").unwrap();
        assert_eq!(read(&dir, "/p/b").unwrap(), None);
        std::fs::write(path(&dir, "/p/c"), serde_json::to_vec(&rec("/p/other")).unwrap()).unwrap();
        assert_eq!(read(&dir, "/p/c").unwrap(), None);
        std::fs::write(path(&dir, "/p/d"), vec![b' '; 5000]).unwrap();
        assert_eq!(read(&dir, "/p/d").unwrap(), None);
        let mut bad = rec("/p/e");
        bad.server_pid = Some(0);
        std::fs::write(path(&dir, "/p/e"), serde_json::to_vec(&bad).unwrap()).unwrap();
        assert_eq!(read(&dir, "/p/e").unwrap(), None);
        let aside = std::fs::read_dir(&dir).unwrap().map(Result::unwrap).filter(|e| e.file_name().to_string_lossy().contains(".damaged-")).count();
        assert_eq!(aside, 4);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn no_other_change_gets_into_the_middle_of_a_change() {
        let dir = crate::home::tests::Scratch::new("lock");
        let refused = std::rc::Rc::new(std::cell::Cell::new(false));
        another_change_tries(&refused);
        assert!(write_new(&dir.0, &rec("/p/a")).unwrap());
        assert!(refused.replace(false), "a change during a write waits");
        another_change_tries(&refused);
        remove_if(&dir.0, "/p/a", 7);
        assert!(refused.get(), "a change during a removal waits");
        assert_eq!(read(&dir.0, "/p/a").unwrap(), None);
        assert!(write_new(&dir.0, &rec("/p/a")).unwrap());
    }

    #[test]
    fn a_record_not_meant_stays_under_its_name() {
        let dir = crate::home::tests::Scratch::new("forget-back");
        assert!(write_new(&dir.0, &rec("/p/a")).unwrap());
        IN_CHANGE.with(|h| *h.borrow_mut() = Some(Box::new(|_: &Path| {})));
        remove_if(&dir.0, "/p/a", 99);
        assert!(IN_CHANGE.with(|h| h.borrow_mut().take()).is_some(), "nothing was removed");
        assert_eq!(read(&dir.0, "/p/a").unwrap(), Some(rec("/p/a")));
        let names: Vec<String> =
            std::fs::read_dir(&dir.0).unwrap().map(Result::unwrap).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names.len(), 2, "the record and the lock file: {names:?}");
    }

    #[test]
    fn a_change_that_cannot_have_the_lock_changes_nothing() {
        let dir = crate::home::tests::Scratch::new("lock-held");
        assert!(write_new(&dir.0, &rec("/p/a")).unwrap());
        std::fs::write(path(&dir.0, "/p/b"), "{ damaged").unwrap();
        let (a, b) = (hold(&path(&dir.0, "/p/a"), LOCK_WAIT).unwrap(), hold(&path(&dir.0, "/p/b"), LOCK_WAIT).unwrap());
        let before = std::fs::read_dir(&dir.0).unwrap().map(Result::unwrap).count();
        assert!(matches!(hold(&path(&dir.0, "/p/a"), LOCK_WAIT), Err(Error::Io { .. })));
        assert!(!remove_if(&dir.0, "/p/a", 7));
        assert!(read(&dir.0, "/p/b").is_err(), "the damaged record is not moved");
        assert_eq!(all(&dir.0).unwrap(), vec![(path(&dir.0, "/p/a"), rec("/p/a"))]);
        assert!(write_new(&dir.0, &rec("/p/c")).unwrap() && remove_if(&dir.0, "/p/c", 7), "another project's goes on");
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().map(Result::unwrap).count(), before + 1, "nothing was added but the other project's lock");
        WAITING.with(|h| *h.borrow_mut() = Some(Box::new(move || drop(a))));
        assert!(remove_if(&dir.0, "/p/a", 7));
        assert!(WAITING.with(|h| h.borrow().is_none()), "the removal waited");
        assert_eq!(read(&dir.0, "/p/a").unwrap(), None);
        drop(b);
    }

    #[test]
    fn a_lock_that_is_not_a_plain_file_or_not_the_records_is_refused() {
        let dir = crate::home::tests::Scratch::new("lock-odd");
        std::fs::create_dir(path(&dir.0, "/p/a").with_extension("lock")).unwrap();
        let refused = write_new(&dir.0, &rec("/p/a"));
        assert!(matches!(&refused, Err(Error::Io { source, .. }) if source.to_string() == "it is not a plain file"), "{refused:?}");
        let other = super::write_new(&hold(&path(&dir.0, "/p/b"), LOCK_WAIT).unwrap(), &rec("/p/c"));
        assert!(matches!(&other, Err(Error::Io { source, .. }) if source.to_string() == "the lock held is another record's"), "{other:?}");
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().map(Result::unwrap).count(), 2, "the two locks: no record, no temporary file");
    }

    #[test]
    fn a_record_that_cannot_be_set_aside_or_looked_at_is_not_passed_over() {
        let dir = crate::home::tests::Scratch::new("stuck");
        let file = path(&dir.0, "/p/a");
        std::fs::write(&file, "{ damaged").unwrap();
        for n in 1..100 {
            std::fs::write(file.with_extension(format!("json.damaged-{n}")), "").unwrap();
        }
        assert!(matches!(read(&dir.0, "/p/a"), Err(Error::Io { what, .. }) if what == "cannot set aside"));
        assert!(file.exists());
        assert!(!remove_if(&dir.0, "/p/a", 7), "the damaged file still holds the name");
        std::fs::create_dir(path(&dir.0, "/p/b")).unwrap();
        assert!(!remove_if(&dir.0, "/p/b", 7));
    }

    #[test]
    fn a_record_is_completed_by_a_new_file_and_only_its_own() {
        let dir = crate::home::tests::Scratch::new("complete");
        let pending = Record { server_pid: None, ..rec("/p/a") };
        let held = hold(&path(&dir.0, "/p/a"), LOCK_WAIT).unwrap();
        assert!(super::write_new(&held, &pending).unwrap());
        std::fs::hard_link(path(&dir.0, "/p/a"), dir.0.join("first")).unwrap();
        complete(&held, &pending, 7).unwrap();
        assert_eq!((look(&held, "/p/a").unwrap(), read_file(&dir.0.join("first"), None).unwrap()), (Some(rec("/p/a")), Some(pending.clone())));
        let again = complete(&held, &pending, 9);
        assert!(matches!(&again, Err(Error::Io { what, .. }) if what == "cannot complete"), "{again:?}");
        assert!(!remove_held(&held, |r| *r == pending), "the name holds another record");
        assert_eq!(look(&held, "/p/a").unwrap(), Some(rec("/p/a")));
        assert!(remove_held(&held, |r| *r == rec("/p/a")) && look(&held, "/p/a").unwrap().is_none());
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().map(Result::unwrap).count(), 2, "the lock and the second name: no temporary file");
    }

    #[test]
    fn a_record_at_the_limit_is_written_completed_read_and_removed_and_a_byte_more_is_refused() {
        let (dir, deep) = (crate::home::tests::Scratch::new("size"), crate::home::tests::Scratch::new("deep"));
        let root = deep.0.canonicalize().unwrap();
        let pending =
            Record { data_dir: String::new(), server_pid: None, run_root: root.to_str().unwrap().into(), owner_started: String::new(), ..rec("") };
        let largest = |r: &Record| serde_json::to_vec_pretty(&Record { server_pid: Some(u32::MAX), ..r.clone() }).unwrap().len();
        let room = |data_dir: &str| usize::try_from(CAP).unwrap().checked_sub(largest(&Record { data_dir: data_dir.into(), ..pending.clone() }));
        assert_eq!(room(&"\"".repeat(room("").unwrap())), None, "a path is measured as the record holds it");
        let (mut project, mut name) = (root.join("q\"\\"), 255);
        if std::fs::create_dir(&project).is_err() {
            project = root.clone();
        }
        while name > 0 {
            let next = project.join("d".repeat(name));
            let made = next.to_str().is_some_and(|t| room(t).is_some()) && std::fs::create_dir(&next).is_ok();
            if made && next.canonicalize().is_ok_and(|c| c == next) {
                project = next;
            } else {
                if made {
                    let _ = std::fs::remove_dir(&next);
                }
                name -= 1;
            }
        }
        let data_dir = project.to_str().unwrap().to_string();
        assert!(cfg!(windows) || data_dir.contains("q\"\\"), "a name JSON escapes is in the path: {data_dir}");
        let at =
            |extra: usize| Record { owner_started: "x".repeat(room(&data_dir).unwrap_or(0) + extra), data_dir: data_dir.clone(), ..pending.clone() };
        let (edge, pid) = (at(0), u32::try_from(i32::MAX).unwrap());
        assert_eq!(largest(&edge), 4096, "{} bytes of the path are a real folder's", data_dir.len());
        let (file, done) = (path(&dir.0, &data_dir), Record { server_pid: Some(pid), ..edge.clone() });
        let held = hold(&file, LOCK_WAIT).unwrap();
        assert!(super::write_new(&held, &edge).unwrap());
        assert_eq!(look(&held, &data_dir).unwrap(), Some(edge.clone()));
        complete(&held, &edge, pid).unwrap();
        assert_eq!((std::fs::metadata(&file).unwrap().len(), look(&held, &data_dir).unwrap()), (CAP, Some(done.clone())));
        assert_eq!(read(&dir.0, &data_dir).unwrap(), Some(done.clone()));
        assert!(remove_held(&held, |r| *r == done) && !file.exists(), "the record at the limit is removed");
        let refused = super::write_new(&held, &at(1));
        assert!(matches!(&refused, Err(Error::RecordTooLarge { len, max: CAP, .. }) if *len == 4097), "{refused:?}");
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().map(Result::unwrap).count(), 1, "the lock alone: nothing of the longer record");
    }

    #[test]
    fn a_record_of_the_earlier_format_is_a_complete_record() {
        let dir = crate::home::tests::Scratch::new("format");
        let old =
            r#"{"data_dir":"/p/a","server_pid":7,"run_root":"/t","run_dir":"/t/af-abcdefgh","command":["dolt"],"owner_pid":8,"owner_started":"x"}"#;
        std::fs::write(path(&dir.0, "/p/a"), old).unwrap();
        assert_eq!(read(&dir.0, "/p/a").unwrap(), Some(rec("/p/a")));
        let held = hold(&path(&dir.0, "/p/a"), LOCK_WAIT).unwrap();
        assert_eq!(look(&held, "/p/a").unwrap(), Some(rec("/p/a")));
        assert!(look(&held, "/p/b").is_err(), "a record of another project is none of this one's");
        drop(held);
        for pid in ["", r#""server_pid":null,"#] {
            std::fs::write(path(&dir.0, "/p/a"), old.replace(r#""server_pid":7,"#, pid)).unwrap();
            assert_eq!(read(&dir.0, "/p/a").unwrap(), Some(Record { server_pid: None, ..rec("/p/a") }));
        }
    }

    #[test]
    fn a_temporary_file_is_named_for_its_record_and_a_second_name_goes() {
        let dir = crate::home::tests::Scratch::new("tmp-name");
        let (seen, records) = (std::rc::Rc::new(RefCell::new(Vec::new())), dir.0.clone());
        let names = seen.clone();
        IN_CHANGE.with(|h| {
            *h.borrow_mut() = Some(Box::new(move |_: &Path| {
                let all = std::fs::read_dir(&records).unwrap().map(Result::unwrap).map(|e| e.file_name().into_string().unwrap());
                names.borrow_mut().extend(all.filter(|n| n.starts_with(".record-")));
                std::fs::hard_link(records.join(&names.borrow()[0]), temporary(&records, "/p/a", "zzzzzzzz")).unwrap();
            }))
        });
        assert!(write_new(&dir.0, &rec("/p/a")).unwrap());
        let seen = seen.take();
        let random = seen.first().and_then(|n| n.strip_prefix(&format!(".record-{}-", name("/p/a")))?.strip_suffix(".tmp"));
        assert!(seen.len() == 1 && random.is_some_and(|r| r.len() == 8), "{seen:?}");
        assert_eq!(seen.first().and_then(|n| temporary_of(n.as_ref())), Some(name("/p/a").as_str()), "the sweep knows the name");
        assert_eq!(std::fs::read(temporary(&dir.0, "/p/a", "zzzzzzzz")).unwrap(), std::fs::read(path(&dir.0, "/p/a")).unwrap());
        clear_temporaries(&dir.0);
        assert_eq!(read(&dir.0, "/p/a").unwrap(), Some(rec("/p/a")));
        assert_eq!(std::fs::read_dir(&dir.0).unwrap().map(Result::unwrap).count(), 2, "the record and its lock: no temporary file");
    }

    #[test]
    fn a_temporary_file_goes_only_while_its_records_lock_is_free() {
        let dir = crate::home::tests::Scratch::new("tmp-clear");
        let (free, busy, folder) =
            (temporary(&dir.0, "/p/a", "aaaaaaaa"), temporary(&dir.0, "/p/b", "bbbbbbbb"), temporary(&dir.0, "/p/d", "folder00"));
        let (unlockable, other) = (temporary(&dir.0, "/p/x", "xxxxxxxx"), [".record-abcd1234.tmp", "foo.tmp"].map(|n| dir.0.join(n)));
        let (lock, damaged) = (path(&dir.0, "/p/e").with_extension("lock"), path(&dir.0, "/p/e").with_extension("json.damaged-1"));
        let kept = [&busy, &unlockable, &other[0], &other[1], &lock, &damaged];
        for file in [&free].into_iter().chain(kept) {
            std::fs::write(file, "{}").unwrap();
        }
        std::fs::create_dir(&folder).unwrap();
        std::fs::create_dir(path(&dir.0, "/p/x").with_extension("lock")).unwrap();
        #[cfg(unix)]
        let link = temporary(&dir.0, "/p/c", "linklink");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&other[1], &link).unwrap();
        let held = hold(&path(&dir.0, "/p/b"), LOCK_WAIT).unwrap();
        WAITING.with(|h| *h.borrow_mut() = Some(Box::new(move || drop(held))));
        clear_temporaries(&dir.0);
        assert!(WAITING.with(|h| h.borrow_mut().take()).is_some(), "the lock was not waited for");
        assert!(!free.exists() && folder.is_dir(), "the file under a free lock went, and the folder stays");
        for file in kept {
            assert!(file.is_file(), "{} stays", file.display());
        }
        #[cfg(unix)]
        assert!(link.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()), "the link stays");
    }

    #[test]
    fn a_record_written_over_a_damaged_one_is_not_set_aside() {
        let dir = crate::home::tests::Scratch::new("second-look");
        std::fs::write(path(&dir.0, "/p/a"), "{ damaged").unwrap();
        IN_CHANGE.with(|h| *h.borrow_mut() = Some(Box::new(|file: &Path| std::fs::write(file, serde_json::to_vec(&rec("/p/a")).unwrap()).unwrap())));
        assert_eq!(read(&dir.0, "/p/a").unwrap(), Some(rec("/p/a")));
        assert_eq!(all(&dir.0).unwrap().len(), 1);
    }

    #[test]
    fn a_listing_that_fails_part_way_ends_at_the_failure() {
        let dir = crate::home::tests::Scratch::new("listing");
        for project in ["/p/a", "/p/b"] {
            assert!(write_new(&dir.0, &rec(project)).unwrap());
        }
        let (a, b) = ((path(&dir.0, "/p/a"), rec("/p/a")), (path(&dir.0, "/p/b"), rec("/p/b")));
        assert_eq!(listed(&dir.0, [Ok(a.0.clone()), Ok(b.0.clone())]), vec![a.clone(), b.clone()], "a listing that does not fail reads both");
        let listing = [Ok(a.0.clone()), Err(std::io::Error::other("the listing failed")), Ok(b.0)];
        assert_eq!(listed(&dir.0, listing), vec![a]);
    }
}
