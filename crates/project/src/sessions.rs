use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use mysql::prelude::Queryable;

use crate::Error;

const LET_GO_BUDGET: Duration = Duration::from_secs(10);
const LOOK_AGAIN: Duration = Duration::from_millis(5);
const NO_BRANCH: &str = "information_schema";
const NO_SUCH_SESSION: u16 = 1094;
const LATE: &str = "the server did not let go of this Archforge's own sessions on the branch in time";

#[derive(Debug, Default)]
struct Known {
    sessions: HashMap<u32, BTreeSet<String>>,
    holding: Option<String>,
    entered: bool,
}

#[derive(Debug, Default)]
struct Register {
    known: Mutex<Known>,
    done: Condvar,
}

impl Register {
    fn lock(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Sessions {
    connector: archforge_dolt::Connector,
    register: Arc<Register>,
}

#[derive(Debug)]
pub(crate) struct Session {
    conn: mysql::Conn,
    id: u32,
    register: Arc<Register>,
    closing: bool,
}

pub(crate) struct Hold {
    register: Arc<Register>,
}

impl Hold {
    pub(crate) fn entered(&self) -> bool {
        self.register.lock().entered
    }
}

type Answer = Result<Vec<Option<u64>>, String>;

struct Release {
    asks: std::sync::mpsc::Sender<String>,
    answers: std::sync::mpsc::Receiver<Answer>,
    until: Instant,
    answered: Box<dyn Fn()>,
}

pub(crate) struct Watch {
    pub(crate) received: Box<dyn Fn() + Send>,
    pub(crate) started: Box<dyn Fn() + Send>,
    pub(crate) answered: Box<dyn Fn()>,
}

impl Watch {
    pub(crate) fn none() -> Watch {
        Watch { received: Box::new(|| {}), started: Box::new(|| {}), answered: Box::new(|| {}) }
    }
}

impl Release {
    fn start(connector: archforge_dolt::Connector, until: Instant, watch: Watch) -> Result<Release, String> {
        let (asks, asked) = std::sync::mpsc::channel::<String>();
        let (answer, answers) = std::sync::mpsc::channel::<Answer>();
        let Watch { received, started, answered } = watch;
        let work = move || {
            let mut conn = connector.connect().map_err(|e| e.to_string());
            for query in asked {
                received();
                if Instant::now() >= until {
                    break;
                }
                started();
                let rows = match conn.as_mut() {
                    Ok(c) => match c.query::<mysql::Row, _>(query) {
                        Err(mysql::Error::MySqlError(e)) if e.code == NO_SUCH_SESSION => Ok(Vec::new()),
                        answer => answer
                            .map(|rows| rows.iter().map(|r| r.get_opt::<u64, usize>(0).and_then(Result::ok)).collect())
                            .map_err(|e| e.to_string()),
                    },
                    Err(e) => Err(e.clone()),
                };
                if answer.send(rows).is_err() {
                    break;
                }
            }
        };
        let spawned = std::thread::Builder::new().name("archforge-release".into()).spawn(work);
        spawned.map_err(|e| format!("no thread could end this Archforge's own sessions: {e}"))?;
        Ok(Release { asks, answers, until, answered })
    }

    fn ask(&self, query: String) -> Answer {
        let ended = || if Instant::now() >= self.until { LATE.to_string() } else { "the release's connection has ended".to_string() };
        if Instant::now() >= self.until {
            return Err(LATE.into());
        }
        self.asks.send(query).map_err(|_| ended())?;
        let answer = match self.answers.recv_timeout(self.until.saturating_duration_since(Instant::now())) {
            Ok(answer) => answer,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Err(LATE.into()),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(ended()),
        };
        (self.answered)();
        answer
    }
}

impl Sessions {
    pub(crate) fn new(connector: archforge_dolt::Connector) -> Sessions {
        Sessions { connector, register: Arc::default() }
    }

    pub(crate) fn open(&self) -> Result<Session, Error> {
        let conn = self.connector.connect().map_err(Error::Server)?;
        let id = conn.connection_id();
        self.register.lock().sessions.insert(id, BTreeSet::new());
        Ok(Session { conn, id, register: self.register.clone(), closing: false })
    }

    pub(crate) fn let_go(&self, database: &str) -> Result<Hold, String> {
        self.let_go_within(database, LET_GO_BUDGET, Watch::none())
    }

    pub(crate) fn let_go_within(&self, database: &str, budget: Duration, watch: Watch) -> Result<Hold, String> {
        let until = Instant::now() + budget;
        let database = database.to_ascii_lowercase();
        let ended: Vec<u32> = {
            let mut known = self.register.lock();
            known.holding = Some(database.clone());
            known.entered = false;
            known.sessions.iter().filter(|(_, dbs)| dbs.contains(&database)).map(|(id, _)| *id).collect()
        };
        let held = Hold { register: self.register.clone() };
        if !ended.is_empty() {
            self.end_all(&ended, until, watch)?;
        }
        Ok(held)
    }

    pub(crate) fn end(&self, id: u32) -> Result<(), String> {
        self.end_all(&[id], Instant::now() + LET_GO_BUDGET, Watch::none())
    }

    fn end_all(&self, ended: &[u32], until: Instant, watch: Watch) -> Result<(), String> {
        self.register.end_over(&Release::start(self.connector.clone(), until, watch)?, ended)
    }

    #[cfg(feature = "testing")]
    pub(crate) fn known(&self) -> usize {
        self.register.lock().sessions.len()
    }
}

impl Register {
    fn end_over(&self, release: &Release, ended: &[u32]) -> Result<(), String> {
        for id in ended {
            release.ask(format!("KILL {id}")).map_err(|e| format!("this Archforge's own session on the branch could not be ended: {e}"))?;
        }
        loop {
            let unlisted = |why: String| format!("the server's sessions cannot be listed: {why}");
            let rows = release.ask("SELECT ID FROM information_schema.processlist".into()).map_err(unlisted)?;
            let listed =
                rows.into_iter().map(|id| id.ok_or_else(|| unlisted("an id is not a number".into()))).collect::<Result<BTreeSet<u64>, String>>()?;
            let gone = |id: &u32| ended.contains(id) && !listed.contains(&u64::from(*id));
            self.lock().sessions.retain(|id, _| !gone(id));
            if ended.iter().all(gone) {
                return Ok(());
            }
            let left = release.until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(LATE.into());
            }
            std::thread::sleep(LOOK_AGAIN.min(left));
        }
    }
}

impl Session {
    fn leave(&mut self) {
        if !std::mem::replace(&mut self.closing, true) && self.conn.query_drop(format!("USE `{NO_BRANCH}`")).is_ok() {
            self.register.lock().sessions.remove(&self.id);
        }
    }

    pub(crate) fn id(&self) -> u32 {
        self.id
    }

    pub(crate) fn give_up(&mut self) {
        self.closing = true;
    }

    #[cfg(feature = "testing")]
    pub(crate) fn closed(mut self) -> Session {
        self.leave();
        self
    }

    pub(crate) fn use_database(&mut self, database: &str) -> Result<(), mysql::Error> {
        let name = database.to_ascii_lowercase();
        {
            let until = Instant::now() + LET_GO_BUDGET;
            let mut known = self.register.lock();
            while known.holding.as_ref() == Some(&name) {
                let left = until.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                known = self.register.done.wait_timeout(known, left).map(|(k, _)| k).unwrap_or_else(|poisoned| poisoned.into_inner().0);
            }
            if known.holding.as_ref() == Some(&name) {
                known.entered = true;
            }
            known.sessions.entry(self.id).or_default().insert(name.clone());
        }
        self.conn.query_drop(format!("USE `{database}`"))?;
        if let Some(dbs) = self.register.lock().sessions.get_mut(&self.id) {
            dbs.retain(|db| *db == name);
        }
        Ok(())
    }
}

impl std::ops::Deref for Session {
    type Target = mysql::Conn;

    fn deref(&self) -> &mysql::Conn {
        &self.conn
    }
}

impl std::ops::DerefMut for Session {
    fn deref_mut(&mut self) -> &mut mysql::Conn {
        &mut self.conn
    }
}

impl Queryable for Session {
    fn query_iter<Q: AsRef<str>>(&mut self, query: Q) -> mysql::Result<mysql::QueryResult<'_, '_, '_, mysql::Text>> {
        self.conn.query_iter(query)
    }

    fn prep<Q: AsRef<str>>(&mut self, query: Q) -> mysql::Result<mysql::Statement> {
        self.conn.prep(query)
    }

    fn close(&mut self, stmt: mysql::Statement) -> mysql::Result<()> {
        self.conn.close(stmt)
    }

    fn exec_iter<S, P>(&mut self, stmt: S, params: P) -> mysql::Result<mysql::QueryResult<'_, '_, '_, mysql::Binary>>
    where
        S: mysql::prelude::AsStatement,
        P: Into<mysql::Params>,
    {
        self.conn.exec_iter(stmt, params)
    }

    fn exec_batch<S, P, I>(&mut self, stmt: S, params: I) -> mysql::Result<()>
    where
        S: mysql::prelude::AsStatement,
        P: Into<mysql::Params>,
        I: IntoIterator<Item = P>,
    {
        self.conn.exec_batch(stmt, params)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.leave();
    }
}

impl Drop for Hold {
    fn drop(&mut self) {
        self.register.lock().holding = None;
        self.register.done.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_counts_as_ended_only_once_the_server_no_longer_lists_it() {
        let (asks, asked) = std::sync::mpsc::channel::<String>();
        let (answer, answers) = std::sync::mpsc::channel::<Answer>();
        let server = std::thread::spawn(move || {
            let mut listed = [vec![7, 8, 9], vec![8, 9], vec![9]].into_iter();
            let mut told = Vec::new();
            for query in asked {
                let ids = if query.starts_with("KILL") { Vec::new() } else { listed.next().expect("asked once too often") };
                told.push(query);
                answer.send(Ok(ids.into_iter().map(Some).collect())).unwrap();
            }
            told
        });
        let register = Register::default();
        register.lock().sessions.extend([7, 8, 9].map(|id| (id, BTreeSet::new())));
        let release = Release { asks, answers, until: Instant::now() + LET_GO_BUDGET, answered: Box::new(|| {}) };
        register.end_over(&release, &[7, 8]).unwrap();
        drop(release);
        let told = server.join().unwrap();
        assert_eq!(told[..2], ["KILL 7", "KILL 8"]);
        assert_eq!(told.len(), 2 + 3, "it is asked until neither is listed");
        assert!(register.lock().sessions.keys().eq(&[9]), "the others stay known");
    }
}
