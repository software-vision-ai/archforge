use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use archforge_mof::rows::{Cell, Rows};

use crate::hold::HoldRefused;
use crate::i18n::tr;
use crate::{Shell, VersionRead, VersionReadError};

const MOST_KEPT: usize = 8;
pub(crate) const MOST_KEPT_BYTES: usize = 256 << 20;

type Answer = VersionRead;

enum Then {
    Enter(Sender<Answer>),
    Step(Option<String>),
}

struct Reading {
    project: PathBuf,
    commit: String,
    answer: Receiver<Answer>,
    keep: bool,
}

struct Wanted {
    project: PathBuf,
    commit: String,
    then: Then,
}

struct Kept {
    project: PathBuf,
    commit: String,
    rows: Arc<Rows>,
    bytes: usize,
}

#[derive(Default)]
pub(crate) struct Loads {
    reading: Option<Reading>,
    wanted: Option<Wanted>,
    kept: VecDeque<Kept>,
    bytes: usize,
    pub(crate) skipped: Option<(String, String)>,
}

pub(crate) fn bytes_of(rows: &Rows) -> usize {
    let text = |c: &Cell| if let Cell::Text(t) = c { t.len() + 16 } else { 0 };
    let tables = rows.tables.iter().flatten().map(|row| size_of::<Vec<Cell>>() + row.iter().map(|c| size_of::<Cell>() + text(c)).sum::<usize>());
    let junctions = rows.junctions.iter().flatten().map(|entry| size_of_val(entry) + text(&entry.2));
    tables.chain(junctions).fold(rows.order.bytes(), usize::saturating_add)
}

impl Loads {
    pub(crate) fn waiting(&self) -> bool {
        self.reading.is_some() || self.wanted.is_some()
    }

    pub(crate) fn call_off(&mut self) {
        self.wanted = None;
    }

    pub(crate) fn wanted_commit(&self) -> Option<&str> {
        self.wanted.as_ref().filter(|w| matches!(w.then, Then::Step(_))).map(|w| w.commit.as_str())
    }

    pub(crate) fn clear(&mut self) {
        self.kept.clear();
        self.bytes = 0;
        if let Some(read) = self.reading.as_mut() {
            read.keep = false;
        }
    }

    fn find(&self, project: &Path, commit: &str) -> Option<usize> {
        self.kept.iter().position(|k| k.project == project && k.commit == commit)
    }

    fn keep(&mut self, project: &Path, commit: &str, rows: Arc<Rows>, bytes: usize) {
        if bytes > MOST_KEPT_BYTES {
            return;
        }
        self.kept.push_back(Kept { project: project.to_path_buf(), commit: commit.to_string(), rows, bytes });
        self.bytes = self.bytes.saturating_add(bytes);
        while self.kept.len() > MOST_KEPT || self.bytes > MOST_KEPT_BYTES {
            let Some(gone) = self.kept.pop_front() else { break };
            self.bytes = self.bytes.saturating_sub(gone.bytes);
        }
    }

    fn kept_wanted(&mut self) -> Option<Arc<Rows>> {
        let wanted = self.wanted.as_ref()?;
        let entry = self.kept.remove(self.find(&wanted.project, &wanted.commit)?)?;
        let rows = entry.rows.clone();
        self.kept.push_back(entry);
        Some(rows)
    }

    #[cfg(test)]
    pub(crate) fn kept_commits(&self) -> Vec<&str> {
        self.kept.iter().map(|k| k.commit.as_str()).collect()
    }
}

impl Shell {
    pub(crate) fn step_to(&mut self, commit: &str, label: Option<String>) -> Result<(), HoldRefused> {
        self.versions.load_failed = None;
        if self.viewing() == Some(commit) {
            self.loads.call_off();
            return Ok(());
        }
        let (Some(_), Some(open)) = (&self.services.projects, &self.project) else {
            return Err(HoldRefused::NoProject);
        };
        self.loads.wanted = Some(Wanted { project: open.path.clone(), commit: commit.to_string(), then: Then::Step(label) });
        self.read_wanted();
        Ok(())
    }

    pub(crate) fn read_for_entry(&mut self, project: PathBuf, commit: &str) -> Receiver<Answer> {
        let (to, from) = channel();
        self.versions.load_failed = None;
        self.loads.wanted = Some(Wanted { project, commit: commit.to_string(), then: Then::Enter(to) });
        self.read_wanted();
        from
    }

    fn read_wanted(&mut self) {
        let (None, Some(wanted), Some(host)) = (&self.loads.reading, &self.loads.wanted, &self.services.projects) else {
            return;
        };
        if self.loads.find(&wanted.project, &wanted.commit).is_none() {
            let answer = host.read_version(&wanted.project, wanted.commit.clone());
            self.loads.reading = Some(Reading { project: wanted.project.clone(), commit: wanted.commit.clone(), answer, keep: true });
        }
    }

    pub(crate) fn drive_loads(&mut self) {
        let answer = self.loads.reading.as_ref().and_then(|r| match r.answer.try_recv() {
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(tr("The reading stopped without an answer, so nothing was changed.").into())),
            Ok(answer) => Some(answer),
        });
        if let Some(answer) = answer {
            self.take_answer(answer);
        }
        if let Some(rows) = self.loads.kept_wanted() {
            self.deliver(Ok(rows));
        }
        self.read_wanted();
    }

    fn take_answer(&mut self, answer: Answer) {
        let Some(read) = self.loads.reading.take().filter(|r| r.keep) else { return };
        let shown = self.project.as_ref().is_some_and(|o| o.path == read.project);
        match &answer {
            Ok(rows) => self.loads.keep(&read.project, &read.commit, rows.clone(), bytes_of(rows)),
            Err(why) if shown && !matches!(why, VersionReadError::Failed(_)) => {
                let reason = (*why != VersionReadError::Shape).then(|| why.to_string());
                self.versions.unavailable.insert(read.commit.clone(), reason);
            }
            Err(_) => {}
        }
        if self.loads.wanted.as_ref().is_some_and(|w| w.project == read.project && w.commit == read.commit) {
            self.deliver(answer);
        }
    }

    pub(crate) fn mark_unbuilt(&mut self, commit: String, why: &str) {
        if self.services.ids.is_some() {
            self.versions.unavailable.insert(commit, Some(why.to_string()));
        }
    }

    fn deliver(&mut self, answer: Answer) {
        let Some(Wanted { project, commit, then }) = self.loads.wanted.take() else { return };
        if let Err(VersionReadError::Failed(why)) = &answer
            && self.project.as_ref().is_some_and(|o| o.path == project)
        {
            let label = match &then {
                Then::Step(label) => label.clone(),
                Then::Enter(_) => self.version_list.shown.as_ref().filter(|(c, _)| *c == commit).map(|(_, l)| l.clone()),
            };
            self.versions.load_failed = Some(crate::versions::LoadFailed { commit: commit.clone(), label, why: why.clone() });
        }
        match (then, answer) {
            (Then::Enter(to), answer) => drop(to.send(answer)),
            (Then::Step(_), Err(why)) => self.canvas.say_refused_step(Some(why.to_string())),
            (Then::Step(label), Ok(rows)) => {
                if let Err(why) = self.show_step(&rows, commit.clone(), label) {
                    self.mark_unbuilt(commit, &why);
                    self.canvas.say_refused_step(Some(why));
                }
            }
        }
    }

    pub(crate) fn say_skip(&mut self) {
        let Some((commit, _)) = &self.loads.skipped else { return };
        if self.viewing() == Some(commit) {
            let words = self.loads.skipped.take().map(|(_, words)| match self.canvas.notice.take() {
                Some(refused) => format!("{refused}\n{words}"),
                None => words,
            });
            self.canvas.say_refused_step(words);
        } else if self.loads.wanted_commit() != Some(commit) && self.version_being_read() != Some(commit) {
            self.loads.skipped = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: &str = "/p";

    fn kept(commits: &[&str]) -> Loads {
        let mut loads = Loads::default();
        commits.iter().for_each(|c| loads.keep(Path::new(P), c, Arc::default(), 1));
        loads
    }

    fn hit(loads: &mut Loads, project: &str, commit: &str) -> bool {
        loads.wanted = Some(Wanted { project: project.into(), commit: commit.into(), then: Then::Step(None) });
        loads.kept_wanted().is_some()
    }

    #[test]
    fn the_entry_limit_evicts_the_least_recently_used() {
        let commits: Vec<String> = (0..MOST_KEPT).map(|n| format!("h{n}")).collect();
        let mut loads = kept(&commits.iter().map(String::as_str).collect::<Vec<_>>());
        assert!(hit(&mut loads, P, "h0"), "h0 is used, so h1 is now the oldest");
        loads.keep(Path::new(P), "new", Arc::default(), 1);
        assert_eq!(loads.kept.len(), MOST_KEPT);
        assert!(!hit(&mut loads, P, "h1") && hit(&mut loads, P, "h0") && hit(&mut loads, P, "new"));
    }

    #[test]
    fn the_byte_limit_evicts_the_least_recently_used() {
        let mut loads = Loads::default();
        let half = MOST_KEPT_BYTES / 2;
        loads.keep(Path::new(P), "a", Arc::default(), half);
        loads.keep(Path::new(P), "b", Arc::default(), half);
        assert!(hit(&mut loads, P, "a"), "a is used, so b is now the oldest");
        loads.keep(Path::new(P), "huge", Arc::default(), MOST_KEPT_BYTES + 1);
        assert_eq!(loads.kept_commits(), ["b", "a"], "too big for the cache, and nothing went for it");
        loads.keep(Path::new(P), "c", Arc::default(), 1);
        assert_eq!(loads.kept_commits(), ["a", "c"], "few entries, but over the byte limit");
        assert_eq!(loads.bytes, half + 1);
    }

    #[test]
    fn the_cache_tells_projects_and_hashes_apart() {
        let mut loads = kept(&["h"]);
        assert!(!hit(&mut loads, "/other", "h"), "the same hash in another project");
        assert!(!hit(&mut loads, P, "i"), "another hash in the same project");
        assert!(hit(&mut loads, P, "h"));
    }

    #[test]
    fn clearing_empties_the_cache_and_bars_the_read_under_way() {
        let mut loads = kept(&["h"]);
        loads.reading = Some(Reading { project: P.into(), commit: "r".into(), answer: channel().1, keep: true });
        loads.clear();
        assert!(!hit(&mut loads, P, "h") && loads.bytes == 0 && loads.reading.as_ref().is_some_and(|r| !r.keep));
    }

    #[test]
    fn the_size_of_rows_counts_their_text_and_their_order() {
        let long = || Cell::Text(Arc::from("x".repeat(1000)));
        let table = Rows { tables: vec![vec![vec![long()]]], ..Rows::default() };
        let junction = Rows { junctions: vec![vec![(archforge_mof::Uuid([0; 16]), 0, long())]], ..Rows::default() };
        assert!(bytes_of(&table) > 1000 && bytes_of(&junction) > 1000);
        let ranks = vec![vec![archforge_mof::places::Rank::new(&[1; 1000]).unwrap()]];
        let marks = vec![vec![(archforge_mof::Uuid([0; 16]), archforge_mof::places::Mark([0; 16])); 40]];
        let ranked = Rows { order: archforge_mof::rows::Order { ranks, ..Default::default() }, ..Rows::default() };
        let marked = Rows { order: archforge_mof::rows::Order { marks, ..Default::default() }, ..Rows::default() };
        assert!(bytes_of(&ranked) > 1000 && bytes_of(&marked) > 1000);
        assert_eq!(bytes_of(&Rows::default()), 0);
    }
}
