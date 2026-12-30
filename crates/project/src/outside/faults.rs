use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::Moment;

type Act = Box<dyn FnOnce() + Send>;

static TO_COME: Mutex<BTreeMap<(PathBuf, Moment), Act>> = Mutex::new(BTreeMap::new());

fn to_come() -> MutexGuard<'static, BTreeMap<(PathBuf, Moment), Act>> {
    TO_COME.lock().unwrap_or_else(PoisonError::into_inner)
}

fn named(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

pub fn meanwhile(path: &Path, moment: Moment, act: impl FnOnce() + Send + 'static) {
    to_come().insert((named(path), moment), Box::new(act));
}

pub(super) fn reached(path: &Path, moment: Moment) {
    let act = to_come().remove(&(named(path), moment));
    if let Some(act) = act {
        act();
    }
}

pub enum Unheard {
    Arrives,
    Goes,
    OnItsWay(Box<mysql::Conn>),
}

static UNHEARD: Mutex<BTreeMap<PathBuf, Unheard>> = Mutex::new(BTreeMap::new());
static ON_ITS_WAY: Mutex<BTreeMap<PathBuf, mysql::Conn>> = Mutex::new(BTreeMap::new());

pub fn lose_the_answer(path: &Path, how: Unheard) {
    UNHEARD.lock().unwrap_or_else(PoisonError::into_inner).insert(named(path), how);
}

pub fn on_its_way(path: &Path) -> Option<mysql::Conn> {
    ON_ITS_WAY.lock().unwrap_or_else(PoisonError::into_inner).remove(&named(path))
}

pub(super) fn answer<S: FnOnce(&mut mysql::Conn) -> Result<(), mysql::Error>>(path: &Path, c: &mut mysql::Conn, send: S) -> Result<mysql::Error, S> {
    let path = named(path);
    let Some(how) = UNHEARD.lock().unwrap_or_else(PoisonError::into_inner).remove(&path) else { return Err(send) };
    match how {
        Unheard::Arrives => _ = send(c).map_err(|e| log::warn!("it was refused: {e}")),
        Unheard::Goes => {}
        Unheard::OnItsWay(other) => {
            let own = std::mem::replace(c, *other);
            ON_ITS_WAY.lock().unwrap_or_else(PoisonError::into_inner).insert(path, own);
        }
    }
    Ok(mysql::Error::IoError(std::io::ErrorKind::TimedOut.into()))
}
