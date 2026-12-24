//! Failures of the judging's reads, for a test to see what becomes of them: each happens on the
//! server or in its answer, where a real one would.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use mysql::prelude::Queryable;

use super::{Answer, MOST_BYTES, Stop, read_over};

/// How a read fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JudgingFault {
    /// The server refuses the query.
    Refused,
    /// The server ends the connection.
    Lost,
    /// The answer comes without a row.
    Empty,
}

/// The faults to come, by the project's folder, each with how many reads go well before it.
static TO_COME: Mutex<BTreeMap<PathBuf, (usize, JudgingFault)>> = Mutex::new(BTreeMap::new());

fn to_come() -> MutexGuard<'static, BTreeMap<PathBuf, (usize, JudgingFault)>> {
    TO_COME.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The folder at `path` under the one name it has.
fn named(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Lets a read of the judging fail once in the project at `path`, after `well` that go well.
pub fn fail_judging(path: &Path, well: usize, fault: JudgingFault) {
    to_come().insert(named(path), (well, fault));
}

/// Takes back a fault that has not happened; true when there was one.
pub fn judging_goes_well(path: &Path) -> bool {
    to_come().remove(&named(path)).is_some()
}

/// The answer in place of the one to `query`, when a fault is due.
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
            // The server ends it a little later than it answers.
            while c.query_drop("SELECT 1").is_ok() {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            read_over(c, query, MOST_BYTES)
        }
        JudgingFault::Empty => read_over(c, query, MOST_BYTES).map(|answer| Answer { rows: Vec::new(), ..answer }),
    })
}
