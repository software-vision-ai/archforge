use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use mysql::prelude::Queryable;

use super::{Answer, MOST_BYTES, Stop, read_over};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JudgingFault {
    Refused,
    Lost,
    Empty,
}

static TO_COME: Mutex<BTreeMap<PathBuf, (usize, JudgingFault)>> = Mutex::new(BTreeMap::new());

fn to_come() -> MutexGuard<'static, BTreeMap<PathBuf, (usize, JudgingFault)>> {
    TO_COME.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn named(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

pub fn fail_judging(path: &Path, well: usize, fault: JudgingFault) {
    to_come().insert(named(path), (well, fault));
}

pub fn judging_goes_well(path: &Path) -> bool {
    to_come().remove(&named(path)).is_some()
}

pub(super) fn instead(path: &Path, c: &mut mysql::Conn, query: &str) -> Option<Result<Answer, Stop>> {
    let path = named(path);
    let fault = {
        let mut to_come = to_come();
        let (well, fault) = to_come.get_mut(&path)?;
        if let Some(left) = well.checked_sub(1) {
            *well = left;
            return None;
        }
        let fault = *fault;
        to_come.remove(&path);
        fault
    };
    Some(match fault {
        JudgingFault::Refused => read_over(c, "SELECT * FROM `there_is_no_such_table`", MOST_BYTES),
        JudgingFault::Lost => {
            let id = c.connection_id();
            let _ = c.query_drop(format!("KILL {id}"));
            while c.query_drop("SELECT 1").is_ok() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            read_over(c, query, MOST_BYTES)
        }
        JudgingFault::Empty => read_over(c, query, MOST_BYTES).map(|answer| Answer { rows: Vec::new(), ..answer }),
    })
}
