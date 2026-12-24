//! What the judging remembers: the file `judged` in the project folder, outside the database, so it
//! is never merged. It names the newest commits whose whole history is good. A commit never changes,
//! so an entry never becomes wrong. A file that is lost, damaged or of another rule is as none: the
//! history is judged again, to the same answer.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Read as _, Write as _};
use std::path::Path;
use std::sync::Mutex;

use crate::chat::is_commit;

/// The file, and the name it is written under before it takes the file's place.
const FILE: &str = "judged";
const TEMPORARY: &str = ".judged.new";
/// The number of the rule the merges are judged by, the file's first line. A rule that would refuse
/// what this one takes has another number.
const RULE: &str = "2";
/// The most commits remembered.
pub(super) const MOST: usize = 64;
/// The most bytes read of the file: more than the rule and as many commits take.
const MAX_BYTES: u64 = 4096;

/// Held while the file is read and written again, as a reader of the project judges on a thread of
/// its own.
static WRITING: Mutex<()> = Mutex::new(());

/// The commits the file in `folder` names, the last judged first; none when it does not read.
pub(super) fn read(folder: &Path) -> Vec<String> {
    let path = folder.join(FILE);
    // A link or a folder of that name is not the file Archforge writes.
    if !fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file()) {
        return Vec::new();
    }
    let mut text = String::new();
    match File::open(&path).and_then(|file| file.take(MAX_BYTES + 1).read_to_string(&mut text)) {
        Ok(_) => parse(&text).unwrap_or_default(),
        Err(e) => {
            log::warn!("{} does not read, so the history is judged again: {e}", path.display());
            Vec::new()
        }
    }
}

/// The commits `text` names, when it is whole and of this rule.
fn parse(text: &str) -> Option<Vec<String>> {
    let mut lines = text.strip_suffix('\n')?.split('\n');
    if text.len() as u64 > MAX_BYTES || lines.next()? != RULE {
        return None;
    }
    let commits: Vec<String> = lines.map(str::to_string).collect();
    (commits.len() <= MOST && commits.iter().all(|commit| is_commit(commit))).then_some(commits)
}

/// Remembers in `folder` that all of the history of `commit` is good, in the place of `older`, from
/// which it comes. The commit remembered longest goes when there are too many. A file that cannot be
/// written costs time at the next judging and nothing else.
pub(super) fn remember(folder: &Path, commit: &str, older: &[String]) {
    let _writing = WRITING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let kept = read(folder).into_iter().filter(|known| known != commit && !older.contains(known));
    let commits: Vec<String> = std::iter::once(commit.to_string()).chain(kept).take(MOST).collect();
    let text = format!("{RULE}\n{}\n", commits.join("\n"));
    let (path, temporary) = (folder.join(FILE), folder.join(TEMPORARY));
    if let Err(e) = write(&temporary, &path, &text) {
        log::warn!("what was judged is not remembered in {}: {e}", path.display());
    }
}

/// Puts `text` at `path`, whole or not at all. What has the temporary name is removed and never
/// written through, as it could be a link.
fn write(temporary: &Path, path: &Path, text: &str) -> io::Result<()> {
    fs::remove_file(temporary).or_else(|e| if e.kind() == ErrorKind::NotFound { Ok(()) } else { Err(e) })?;
    File::create_new(temporary)?.write_all(text.as_bytes())?;
    fs::rename(temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `n`th of some commits.
    fn commit(n: usize) -> String {
        format!("{n:0>32}")
    }

    /// A folder of its own, removed at the end.
    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let path = std::env::temp_dir().join(format!("af-judged-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Folder(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_newest_commits_are_remembered_each_in_the_place_of_those_it_comes_from() {
        let folder = Folder::new("newest");
        assert_eq!(read(&folder.0), Vec::<String>::new());
        for n in 0..MOST + 6 {
            remember(&folder.0, &commit(n), &[]);
        }
        let last: Vec<String> = (6..MOST + 6).rev().map(commit).collect();
        assert_eq!(read(&folder.0), last, "as many as it may, the last first");
        remember(&folder.0, &commit(900), &[commit(8), commit(20)]);
        let kept = read(&folder.0);
        assert_eq!((kept.len(), &kept[0]), (MOST - 1, &commit(900)));
        assert!(!kept.contains(&commit(8)) && !kept.contains(&commit(20)) && kept.contains(&commit(9)));
        remember(&folder.0, &commit(9), &[]);
        assert_eq!((read(&folder.0).len(), read(&folder.0)[0].clone()), (MOST - 1, commit(9)), "one it has moves to the front");
        assert!(!folder.0.join(TEMPORARY).exists());
    }

    #[test]
    fn a_file_that_is_not_whole_or_of_another_rule_is_as_none() {
        let (one, two) = (commit(1), commit(2));
        assert_eq!(parse(&format!("{RULE}\n{one}\n{two}\n")), Some(vec![one.clone(), two.clone()]));
        assert_eq!(parse(&format!("{RULE}\n")), Some(Vec::new()));
        let many: Vec<String> = (0..=MOST).map(commit).collect();
        for damaged in [
            String::new(),
            "\n".into(),
            format!("1\n{one}\n"),
            format!("{one}\n"),
            format!("{RULE}\n{one}"),
            format!("{RULE}\n{one}\n{}\n", &two[..20]),
            format!("{RULE}\n{one}\n\n"),
            format!("{RULE}\n{}\n", one.replace('1', "z")),
            format!("{RULE}\n{}\n", many.join("\n")),
        ] {
            assert_eq!(parse(&damaged), None, "{damaged:?}");
        }
        let folder = Folder::new("damaged");
        fs::write(folder.0.join(FILE), [0xff, 0xfe, b'\n']).unwrap();
        assert_eq!(read(&folder.0), Vec::<String>::new(), "bytes that are no text");
        remember(&folder.0, &one, &[]);
        assert_eq!(read(&folder.0), [one], "a damaged file is written anew");
    }

    /// A folder from elsewhere may hold a link where Archforge writes.
    #[cfg(unix)]
    #[test]
    fn nothing_is_read_or_written_through_a_link() {
        let folder = Folder::new("link");
        let (elsewhere, one) = (folder.0.join("elsewhere"), commit(1));
        let text = format!("{RULE}\n{}\n", commit(7));
        fs::write(&elsewhere, &text).unwrap();
        for name in [FILE, TEMPORARY] {
            std::os::unix::fs::symlink(&elsewhere, folder.0.join(name)).unwrap();
        }
        assert_eq!(read(&folder.0), Vec::<String>::new());
        remember(&folder.0, &one, &[]);
        assert_eq!(read(&folder.0), [one]);
        assert_eq!(fs::read_to_string(&elsewhere).unwrap(), text);
    }
}
