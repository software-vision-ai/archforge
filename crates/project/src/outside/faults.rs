//! Where a test changes the project from outside in the middle of what the project does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::Moment;

type Act = Box<dyn FnOnce() + Send>;

/// What is to be done, by the project's folder and the moment.
static TO_COME: Mutex<BTreeMap<(PathBuf, Moment), Act>> = Mutex::new(BTreeMap::new());

fn to_come() -> MutexGuard<'static, BTreeMap<(PathBuf, Moment), Act>> {
    TO_COME.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The folder at `path` under the one name it has.
fn named(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// Runs `act` once when the project at `path` comes to `moment`.
pub fn meanwhile(path: &Path, moment: Moment, act: impl FnOnce() + Send + 'static) {
    to_come().insert((named(path), moment), Box::new(act));
}

/// Takes back what has not been done; true when there was something.
pub fn nothing_meanwhile(path: &Path, moment: Moment) -> bool {
    to_come().remove(&(named(path), moment)).is_some()
}

pub(super) fn reached(path: &Path, moment: Moment) {
    let act = to_come().remove(&(named(path), moment));
    if let Some(act) = act {
        act();
    }
}
