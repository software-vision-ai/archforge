//! Where a test changes the project from outside in the middle of what the project does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use mysql::prelude::Queryable;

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

/// What becomes of a write whose answer is lost.
pub enum Unheard {
    /// It arrives.
    Arrives,
    /// It never does.
    Goes,
    /// It is still on its way: [`on_its_way`] gives the connection it goes over, with its transaction open.
    /// The write that sent it has this one instead.
    OnItsWay(Box<mysql::Conn>),
}

static UNHEARD: Mutex<BTreeMap<PathBuf, Unheard>> = Mutex::new(BTreeMap::new());
static ON_ITS_WAY: Mutex<BTreeMap<PathBuf, mysql::Conn>> = Mutex::new(BTreeMap::new());

/// Loses the answer to the next statement that finishes a write in the project at `path`.
pub fn lose_the_answer(path: &Path, how: Unheard) {
    UNHEARD.lock().unwrap_or_else(PoisonError::into_inner).insert(named(path), how);
}

/// The connection of the write that is [`Unheard::OnItsWay`] in the project at `path`.
pub fn on_its_way(path: &Path) -> Option<mysql::Conn> {
    ON_ITS_WAY.lock().unwrap_or_else(PoisonError::into_inner).remove(&named(path))
}

pub(super) fn answer(path: &Path, c: &mut mysql::Conn, last: &str) -> Option<mysql::Error> {
    let path = named(path);
    let how = UNHEARD.lock().unwrap_or_else(PoisonError::into_inner).remove(&path)?;
    match how {
        Unheard::Arrives => _ = c.query_drop(last).map_err(|e| log::warn!("it was refused: {e}")),
        Unheard::Goes => {}
        Unheard::OnItsWay(other) => {
            let own = std::mem::replace(c, *other);
            ON_ITS_WAY.lock().unwrap_or_else(PoisonError::into_inner).insert(path, own);
        }
    }
    Some(mysql::Error::IoError(std::io::ErrorKind::TimedOut.into()))
}
