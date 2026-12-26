//! Work that is cut off: Archforge or its project's database server is killed at a random moment, also in the
//! middle of a write, and the project is opened again. It opens without help, with what it held before or after
//! the step that was cut off and nothing in between, and with all that was reported as written.
//!
//! The work is done by this test program run once more, as an Archforge of its own. It notes in a file what the
//! project may hold before anything can come of it, and what is written for certain once the window and the host
//! say so. It cuts itself off. The test then opens the project as the next start of Archforge does, and compares.

use std::collections::BTreeMap;
use std::fs::File;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use archforge_mof::rows::Rows;
use archforge_project::{Moment, meanwhile};
use archforge_ui_egui::{ProjectHost, Writing, close_ask::Ask};
use serde_json::{Value as Json, json};

use super::{H, Held, Ordinary, rows, settle, sorted, wait, window};
use crate::projects::Projects;
use crate::test_host::Sandbox;

/// What makes this test program do the work that is cut off: the seed and the folder.
const WORK: &str = "ARCHFORGE_TEST_WORK_CUT_OFF";
/// How the run that works ends when one of its own checks fails.
const FAILED: i32 = 3;

/// What the branches hold, by their names.
type Branches = BTreeMap<String, Held>;

/// `rows` in words, a line for each row, for a person to compare and to tell two models apart.
fn words(rows: &Rows) -> String {
    let (tables, lists) = archforge_notations::NOTATIONS.storage();
    let mut out = String::new();
    for (table, rows) in tables.iter().zip(&rows.tables) {
        out.extend(rows.iter().map(|row| format!("{} {row:?}\n", table.name)));
    }
    for (n, list) in lists.iter().enumerate() {
        out.extend(rows.junctions[n].iter().map(|entry| format!("{} {entry:?}\n", list.name)));
        out.extend(rows.order.ranks.get(n).into_iter().flatten().map(|rank| format!("{} {rank:?}\n", list.name)));
        out.extend(rows.order.marks.get(n).into_iter().flatten().map(|mark| format!("{} {mark:?}\n", list.name)));
    }
    out + &format!("the tree {:?}\n", rows.order.tree)
}

/// The notes of a run that is cut off.
pub(super) struct Notes(Mutex<Page>);

/// The file with the notes, and the texts they mean beside it. Whoever has it keeps the cut waiting, and the cut
/// keeps it.
pub(super) struct Page {
    file: File,
    texts: PathBuf,
    /// Whether the window has handed the last work noted over to the project and does nothing else.
    handed_over: bool,
}

impl Notes {
    fn new(base: &Path) -> Notes {
        let texts = base.join("texts");
        std::fs::create_dir(&texts).unwrap();
        Notes(Mutex::new(Page { file: File::create(base.join("notes")).unwrap(), texts, handed_over: false }))
    }

    pub(super) fn page(&self) -> MutexGuard<'_, Page> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Page {
    fn line(&mut self, line: &Json) {
        self.file.write_all(format!("{line}\n").as_bytes()).unwrap();
    }

    fn text(&self, rows: &Rows) -> String {
        let words = words(rows);
        let name = named(&words);
        let file = self.texts.join(&name);
        if !file.exists() {
            std::fs::write(file, words).unwrap();
        }
        name
    }

    /// From now on the project may hold `held`, or still what it held before; `branch` is the one shown.
    pub(super) fn may_be(&mut self, branch: &str, held: &Branches) {
        let held: Json = held
            .iter()
            .map(|(name, held)| {
                let versions: Vec<String> = held.versions.iter().map(|v| self.text(v)).collect();
                (name.clone(), json!([versions, self.text(&held.work)]))
            })
            .collect::<serde_json::Map<_, _>>()
            .into();
        self.line(&json!({ "may be": held, "on": branch }));
        self.handed_over = false;
    }

    pub(super) fn handed_over(&mut self) {
        self.handed_over = true;
    }

    /// What was noted last is written: nothing from before it may come back.
    pub(super) fn stands(&mut self) {
        self.line(&json!("stands"));
    }
}

/// The name of a text.
fn named(words: &str) -> String {
    let mut hasher = DefaultHasher::new();
    words.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// What is killed, and in which order.
#[derive(Debug, Clone, Copy)]
enum Kill {
    /// Archforge. The server's watchdog then stops the server.
    Archforge,
    /// Archforge and the watchdog, so that the server is left running.
    ArchforgeAndWatchdog,
    Both,
    /// The server, and Archforge so much later, which until then goes on without one.
    ServerThenArchforge(Duration),
    /// The server, and so much later Archforge is quit.
    ServerThenQuit(Duration),
}

/// Whether the run was cut off: from then on its threads only wait for the end.
static CUT: AtomicBool = AtomicBool::new(false);

fn wait_for_the_end() -> ! {
    loop {
        std::thread::sleep(Duration::from_secs(1));
    }
}

fn kill(processes: &[u32]) {
    if processes.is_empty() {
        return;
    }
    let ids = processes.iter().map(u32::to_string);
    _ = Command::new("/bin/kill").arg("-KILL").args(ids).stderr(Stdio::null()).status();
}

/// The process of the database server that has the project at `path` open, as the server itself says in the file it
/// keeps while it runs. None while the project is closed.
fn server(path: &Path) -> Option<u32> {
    let says = std::fs::read_to_string(path.join(".dolt/sql-server.info")).ok()?;
    let id: u32 = says.split(':').next()?.parse().ok()?;
    let command = Command::new("/bin/ps").args(["-ww", "-o", "args=", "-p", &id.to_string()]).output().ok()?.stdout;
    String::from_utf8_lossy(&command).contains(" sql-server ").then_some(id)
}

/// Kills what `how` says, now. What the project was said to have written by now is noted first.
fn cut_off(notes: &Notes, host: &Arc<Projects>, path: &Path, how: Kill, when: &str) {
    let mut page = notes.page();
    CUT.store(true, Ordering::SeqCst);
    if page.handed_over && host.writing(path) == Writing::default() {
        page.stands();
    }
    let (server, me) = (server(path), std::process::id());
    let open = if server.is_some() { "open" } else { "closed" };
    page.line(&json!({ "cut off": format!("{how:?} {when}, the project {open}") }));
    std::mem::forget(page);
    let later: Duration = match how {
        Kill::Archforge => {
            kill(&[me]);
            wait_for_the_end();
        }
        Kill::ArchforgeAndWatchdog => {
            if let Some(server) = server {
                let watchdog = format!("archforge-server-watchdog {server}$");
                _ = Command::new("/usr/bin/pkill").args(["-KILL", "-f", &watchdog]).status();
            }
            kill(&[me]);
            wait_for_the_end();
        }
        Kill::Both => {
            kill(&server.into_iter().chain([me]).collect::<Vec<_>>());
            wait_for_the_end();
        }
        Kill::ServerThenArchforge(later) | Kill::ServerThenQuit(later) => later,
    };
    kill(&server.into_iter().collect::<Vec<_>>());
    let host = host.clone();
    std::thread::spawn(move || {
        std::thread::sleep(later);
        if matches!(how, Kill::ServerThenQuit(_)) {
            host.shutdown();
            std::process::exit(0);
        }
        kill(&[me]);
    });
}

/// Run only by the tests below, as a process of its own: ordinary work in a project of its own, until it cuts itself
/// off.
#[test]
#[ignore = "run by the tests of work cut off as a separate process"]
fn work_to_cut_off() {
    let Ok(work) = std::env::var(WORK) else { return };
    let (seed, base) = work.split_once(' ').unwrap();
    let base = PathBuf::from(base);
    let said = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |why| {
        if CUT.load(Ordering::SeqCst) {
            wait_for_the_end();
        }
        said(why);
        // Nothing is put away as at the end of a test, so what is wrong stays to be looked at.
        std::process::exit(FAILED);
    }));
    let host = Arc::new(Projects::new(&base.join("settings"), "Archforge test".into()));
    let sandbox = Sandbox { base: base.clone(), host: host.clone(), agents: None };
    let mut user = Ordinary::in_window(window(&sandbox), sandbox, seed.parse().unwrap());
    settle(&mut user.h, "the first version");
    let notes = Arc::new(Notes::new(&base));
    notes.page().line(&json!({ "path": user.path }));
    user.notes = Some(notes.clone());
    user.noted(|_| ());
    (0..user.roll(12)).for_each(|_| user.step());

    let later = Duration::from_millis(user.roll(500) as u64);
    let how = [Kill::Archforge, Kill::ArchforgeAndWatchdog, Kill::Both, Kill::ServerThenArchforge(later), Kill::ServerThenQuit(later)][user.roll(5)];
    use Moment::{
        BackLooked, ChatsKept, RowsWritten, SaveListed, SaveLooked, SaveStaged, SaveUnstaged, TablesMade, VersionMade, WentBack, WriteLooked,
    };
    let of_a_write = [WriteLooked, TablesMade, RowsWritten];
    let of_a_save = [SaveLooked, SaveUnstaged, SaveListed, SaveStaged, VersionMade];
    let of_going_back = [ChatsKept, BackLooked, WentBack];
    let kind = user.roll(8);
    let moment = match kind {
        0..3 => Some(of_a_write[user.roll(3)]),
        3 | 4 => Some(of_a_save[user.roll(5)]),
        5 => Some(of_going_back[user.roll(3)]),
        _ => None,
    };
    let path = user.path.clone();
    let now = {
        let (host, path) = (host.clone(), path.clone());
        move |when: &str| cut_off(&notes, &host, &path, how, when)
    };
    let steps = if let Some(moment) = moment {
        let now = now.clone();
        meanwhile(&user.path, moment, move || now(&format!("at {moment:?}")));
        25
    } else {
        0
    };
    for _ in 0..steps {
        if kind < 2 {
            // One edit at a time, so that the write cut off is of the last one.
            user.edit();
            user.wait("the write", |_| host.writing(&path) == Writing::default());
        } else {
            user.any_step();
        }
    }
    // No such moment came, or none was asked for.
    let after = user.roll(700);
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(after as u64));
        now(&format!("{after} ms after a step began"));
    });
    loop {
        user.any_step();
    }
}

/// What a run that was cut off noted.
struct Noted {
    path: PathBuf,
    /// The branch shown last.
    on: String,
    /// What the project may hold, the oldest first, as the names of its texts.
    may_be: Vec<Json>,
    cut_off: String,
}

impl Noted {
    fn read(base: &Path) -> Option<Noted> {
        let mut noted = Noted { path: PathBuf::new(), on: String::new(), may_be: Vec::new(), cut_off: String::new() };
        for line in std::fs::read_to_string(base.join("notes")).ok()?.lines() {
            let line: Json = serde_json::from_str(line).unwrap();
            if let Some(path) = line["path"].as_str() {
                noted.path = path.into();
            } else if line == "stands" {
                noted.may_be.drain(..noted.may_be.len() - 1);
            } else if let Some(cut_off) = line["cut off"].as_str() {
                noted.cut_off = cut_off.into();
            } else {
                noted.on = line["on"].as_str().unwrap().into();
                noted.may_be.push(line["may be"].clone());
            }
        }
        (!noted.cut_off.is_empty()).then_some(noted)
    }
}

/// Kills the run that works on the project at a path and, when the test fails, the server it left, unless they are
/// gone.
struct Working(std::process::Child, PathBuf);

impl Drop for Working {
    fn drop(&mut self) {
        _ = self.0.kill();
        _ = self.0.wait();
        if std::thread::panicking() {
            kill(&server(&self.1).into_iter().collect::<Vec<_>>());
        }
    }
}

impl Working {
    fn ended(&mut self) -> ExitStatus {
        let started = Instant::now();
        loop {
            if let Some(status) = self.0.try_wait().unwrap() {
                return status;
            }
            assert!(started.elapsed() < Duration::from_secs(300), "the run that works did not end");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The host's answer, which comes within a minute.
fn answer<T>(from: &Receiver<T>) -> T {
    from.recv_timeout(Duration::from_secs(60)).expect("the host answers")
}

/// What the branch shown holds, and that its work is shown as unsaved exactly when it differs from the last version.
fn shown(user: &Ordinary) -> Held {
    let (host, h) = (&user.sandbox.host, &user.h);
    let page = answer(&host.versions(&user.path, None, 200)).unwrap();
    assert!(!page.more, "too many versions to look at");
    let read = |hash: String| answer(&host.read_version(&user.path, hash)).unwrap();
    let versions: Vec<Rows> = page.versions.into_iter().rev().map(|v| sorted((*read(v.hash)).clone())).collect();
    let work = sorted(rows(h));
    let unsaved = h.state().session.as_ref().unwrap().is_dirty();
    assert_eq!(unsaved, versions.last() != Some(&work), "whether {} is shown as unsaved", user.branch);
    Held { versions, work }
}

/// Goes to `branch` with whatever is unsaved left where it is.
fn go(user: &mut Ordinary, branch: &str) {
    let (host, path) = (user.sandbox.host.clone(), user.path.clone());
    let there = |h: &H| !h.state().is_held() && h.state().ask.is_none() && host.current_branch(&path).as_deref() == Some(branch);
    user.press(&format!("workspace.versions.branch.row.{branch}"));
    user.wait(branch, |h| matches!(h.state().ask, Some(Ask::Switch { .. })) || there(h));
    if user.h.state().ask.is_some() {
        user.press("switch-ask.switch");
        user.wait(branch, there);
    }
    user.branch = branch.into();
    settle(&mut user.h, "the branch's reads");
}

/// Lets a run of ordinary work cut itself off, opens its project again and compares it with the run's notes. Then
/// goes on working in it.
fn cut_off_and_open_again(seed: u64) {
    let mut sandbox = Sandbox::named("cut-off", None);
    let base = sandbox.base.clone();
    let log = File::create(base.join("log")).unwrap();
    let mut work = Working(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "acceptance::cut_off::work_to_cut_off", "--ignored", "--nocapture", "--test-threads=1"])
            .env(WORK, format!("{seed} {}", base.display()))
            .stdout(log.try_clone().unwrap())
            .stderr(log)
            .spawn()
            .unwrap(),
        base.join("Documents/Archforge/Shop.archforge"),
    );
    let status = work.ended();
    let log = std::fs::read_to_string(base.join("log")).unwrap();
    let noted = Noted::read(&base).unwrap_or_else(|| panic!("the work itself failed, before it was cut off: {status}\n{log}"));
    assert_ne!(status.code(), Some(FAILED), "the work itself failed\n{log}");
    println!("{log}  cut off: {}", noted.cut_off);

    sandbox.host = Arc::new(Projects::new(&base.join("settings"), "Archforge test".into()));
    _ = sandbox.host.stop_orphans();
    let mut user = Ordinary {
        h: window(&sandbox),
        sandbox,
        path: noted.path,
        branch: noted.on,
        held: BTreeMap::new(),
        dice: seed | 1,
        // Past every name of the run before.
        names: 1000,
        newest_save: 0,
        notes: None,
        noting: false,
    };
    let state = &mut user.h.state_mut().state;
    state.remember("Shop", &user.path, 0);
    state.keep_branch(&user.path, Some(user.branch.clone()));
    user.h.step();
    user.press("home.recent.0");
    wait(&mut user.h, "the opening", |h| {
        let state = h.state();
        !state.is_opening() && (state.session.is_some() || state.open_error.is_some() || state.session_error.is_some())
    });
    let state = user.h.state();
    assert!(state.session.is_some() && state.open_error.is_none(), "it does not open: {:?} {:?}", state.open_error, state.session_error);
    settle(&mut user.h, "the opened project's reads");
    assert_eq!(user.sandbox.host.current_branch(&user.path).as_ref(), Some(&user.branch), "the branch it opens on");

    user.press("workspace.explorers.source-control");
    settle(&mut user.h, "the branches");
    let (branches, _) = answer(&user.sandbox.host.branches(&user.path)).unwrap();
    let first = user.branch.clone();
    let here = shown(&user);
    user.held.insert(first.clone(), here);
    for branch in branches.iter().filter(|b| b.name != first) {
        go(&mut user, &branch.name);
        let here = shown(&user);
        user.held.insert(branch.name.clone(), here);
    }
    for branch in branches {
        let held = &user.held[&branch.name];
        assert_eq!(branch.unsaved, held.versions.last() != Some(&held.work), "whether the list shows {} as unsaved", branch.name);
    }
    compare(&user.held, &noted.may_be, &base.join("texts"));

    // What is there is all somebody needs to go on.
    let held = user.held.clone();
    user.look_at_all();
    println!("  {} branches, {} versions", held.len(), held.values().map(|h| h.versions.len()).sum::<usize>());
}

/// Checks that `found` is one of `may_be`, whose texts are in the folder `texts`.
fn compare(found: &Branches, may_be: &[Json], texts: &Path) {
    let names = |held: &Held| json!([held.versions.iter().map(|v| named(&words(v))).collect::<Vec<_>>(), named(&words(&held.work))]);
    let there: Json = found.iter().map(|(name, held)| (name.clone(), names(held))).collect::<serde_json::Map<_, _>>().into();
    if let Some(at) = may_be.iter().position(|one| *one == there) {
        println!("  holds number {} of {} it may hold", at + 1, may_be.len());
        return;
    }
    let mut why = String::new();
    // The work of each branch beside the last one that may be there.
    for (name, held) in found {
        let text = may_be.last().unwrap()[name][1].as_str().map(|text| std::fs::read_to_string(texts.join(text)).unwrap()).unwrap_or_default();
        let there = words(&held.work);
        why.extend(there.lines().filter(|l| !text.lines().any(|t| t == *l)).map(|l| format!("{name} has {l}\n")));
        why.extend(text.lines().filter(|l| !there.lines().any(|t| t == *l)).map(|l| format!("{name} lacks {l}\n")));
    }
    for one in may_be {
        why += &format!("it may hold {one}\n");
    }
    panic!("the project holds nothing it may hold\n{why}it holds {there}");
}

/// Says the seed of a round that fails, whichever check it fails.
struct Seed(u64);

impl Drop for Seed {
    fn drop(&mut self) {
        if std::thread::panicking() {
            println!("again with LONG_SEED={} LONG_ROUNDS=1", self.0);
        }
    }
}

fn rounds(seeds: impl IntoIterator<Item = u64>) {
    for seed in seeds {
        println!("seed {seed}");
        let _said = Seed(seed);
        cut_off_and_open_again(seed);
    }
}

/// Two rounds, each cut off within a write: one loses the server while Archforge goes on, the other both.
#[test]
fn work_cut_off_is_still_there() {
    rounds([3, 5]);
}

/// The rounds of [`work_cut_off_is_still_there`], more of them and others every night.
#[test]
#[ignore = "a long run"]
fn long_run_work_cut_off_is_still_there() {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let first = given("LONG_SEED").unwrap_or(1064);
    rounds(first..first + given("LONG_ROUNDS").unwrap_or(30));
}
