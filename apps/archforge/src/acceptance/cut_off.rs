//! Work that is cut off: Archforge or its project's database server is killed at a random moment, also in the
//! middle of a write, and the project is opened again. It opens without help, with what it held before or after
//! the step that was cut off and nothing in between, and with all that was reported as written.
//!
//! The work is done by this test program run once more, as an Archforge of its own. It notes in a file what the
//! project may hold before anything can come of it, and what is written for certain once the window and the host
//! say so. It cuts itself off. The test then opens the project as the next start of Archforge does, and compares.
//! A run whose cut did not happen as it was to fails too.
#![cfg(unix)]

use std::collections::BTreeMap;
use std::fs::File;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use archforge_mof::rows::Rows;
use archforge_project::{Moment, meanwhile};
use archforge_ui_egui::{ProjectHost, Writing, close_ask::Ask};
use serde_json::{Value as Json, json};

use super::notes::{Branches, Notes, named, words};
use super::{H, Held, Ordinary, roll, rows, settle, sorted, wait, window};
use crate::projects::Projects;
use crate::test_host::Sandbox;

/// What makes this test program do the work that is cut off: the seed and the folder.
const WORK: &str = "ARCHFORGE_TEST_WORK_CUT_OFF";
/// How the run that works ends when one of its own checks fails, or its cut.
const FAILED: i32 = 3;
/// A write's moments, in their order.
const OF_A_WRITE: [Moment; 3] = [Moment::WriteLooked, Moment::TablesMade, Moment::RowsWritten];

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

/// How a run is cut off. It follows from the seed alone, whatever the work comes to.
struct Cut {
    how: Kill,
    /// The moment in what the project does, or none for any time.
    at: Option<Moment>,
    /// Whether the work until then is one edit at a time, so that the write cut off is of the last one.
    one_at_a_time: bool,
    /// Where no such moment comes, or none is asked for: so long after a step began.
    after: Duration,
}

impl Cut {
    fn of(seed: u64) -> Cut {
        let mut dice = seed.wrapping_mul(0xbf58_476d_1ce4_e5b9) | 1;
        let mut roll = |n| roll(&mut dice, n);
        let later = Duration::from_millis(roll(500) as u64);
        let how = [Kill::Archforge, Kill::ArchforgeAndWatchdog, Kill::Both, Kill::ServerThenArchforge(later), Kill::ServerThenQuit(later)][roll(5)];
        use Moment::{BackLooked, ChatsKept, SaveListed, SaveLooked, SaveStaged, SaveUnstaged, VersionMade, WentBack};
        let kind = roll(8);
        let at = match kind {
            0..3 => Some(OF_A_WRITE[roll(3)]),
            3 | 4 => Some([SaveLooked, SaveUnstaged, SaveListed, SaveStaged, VersionMade][roll(5)]),
            5 => Some([ChatsKept, BackLooked, WentBack][roll(3)]),
            _ => None,
        };
        Cut { how, at, one_at_a_time: kind < 2, after: Duration::from_millis(roll(700) as u64) }
    }
}

/// Whether the run was cut off: from then on its threads only wait for the end.
static CUT: AtomicBool = AtomicBool::new(false);

fn wait_for_the_end() -> ! {
    loop {
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Kills `processes`, each once the one before it was, and says whether all were there to be killed.
fn kill(processes: &[u32]) -> bool {
    let ids = processes.iter().map(u32::to_string);
    let each = "for id; do kill -KILL \"$id\" || exit 1; done";
    Command::new("/bin/sh").args(["-c", each, "kill"]).args(ids).status().is_ok_and(|done| done.success())
}

/// Whether the process `id` is a database server that runs.
fn serves(id: u32) -> bool {
    let command = Command::new("/bin/ps").args(["-ww", "-o", "args=", "-p", &id.to_string()]).output();
    command.is_ok_and(|command| String::from_utf8_lossy(&command.stdout).contains(" sql-server "))
}

/// The process of the database server that has the project at `path` open, as the server itself says in the file it
/// keeps while it runs.
fn server(path: &Path) -> Option<u32> {
    let says = std::fs::read_to_string(path.join(".dolt/sql-server.info")).ok()?;
    says.split(':').next()?.parse().ok().filter(|id| serves(*id))
}

/// Ends a run whose cut does not happen as it is to.
fn not_cut_off(why: &str) -> ! {
    eprintln!("the cut did not happen: {why}");
    std::process::exit(FAILED)
}

fn kill_archforge() -> ! {
    kill(&[std::process::id()]);
    std::thread::sleep(Duration::from_secs(10));
    not_cut_off("Archforge goes on after its kill")
}

/// Kills what `how` says, now, `at` the moment asked for or at any other time. What the project was said to have
/// written by now is noted first.
fn cut_off(notes: &Notes, host: &Arc<Projects>, path: &Path, how: Kill, at: Option<Moment>) {
    let mut page = notes.page();
    CUT.store(true, Ordering::SeqCst);
    if page.handed_over && host.writing(path) == Writing::default() {
        page.stands();
    }
    let server = server(path);
    // Only a closed project may have no server: one that closes is let go of before its server stops, and one that
    // opens has a server before it is open.
    let must_be_closed = || {
        if host.current_branch(path).is_some() {
            not_cut_off("the project is open, and what was to be killed with Archforge is not there");
        }
    };
    if server.is_none() {
        must_be_closed();
    }
    page.line(&json!({ "cut off": at.map(|at| format!("{at:?}")), "open": server.is_some() }));
    std::mem::forget(page);
    let later = match (how, server) {
        (Kill::ServerThenArchforge(later) | Kill::ServerThenQuit(later), _) => later,
        (Kill::ArchforgeAndWatchdog, Some(server)) => {
            let watchdog = format!("archforge-server-watchdog {server}$");
            if !Command::new("/usr/bin/pkill").args(["-KILL", "-f", &watchdog]).status().is_ok_and(|done| done.success()) {
                must_be_closed();
            }
            kill_archforge()
        }
        (Kill::Both, Some(server)) => {
            if !kill(&[server, std::process::id()]) {
                must_be_closed();
            }
            kill_archforge()
        }
        (Kill::Archforge | Kill::ArchforgeAndWatchdog | Kill::Both, _) => kill_archforge(),
    };
    if server.is_some_and(|server| !kill(&[server])) {
        must_be_closed();
    }
    let host = host.clone();
    std::thread::spawn(move || {
        std::thread::sleep(later);
        let started = Instant::now();
        while server.is_some_and(serves) {
            if started.elapsed() > Duration::from_secs(10) {
                not_cut_off("the server goes on after its kill");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        if matches!(how, Kill::ServerThenQuit(_)) {
            host.shutdown();
            std::process::exit(0);
        }
        kill_archforge()
    });
}

impl Ordinary {
    /// One step of any kind, each as likely as the others.
    fn any_step(&mut self) {
        match self.roll(7) {
            0 => self.edit(),
            1 => self.step_back(egui::Modifiers::NONE),
            2 => {
                self.edit();
                self.save();
            }
            // The list of branches has room for so many.
            3 if self.held.len() < 5 => self.new_branch(),
            4 => self.restore(),
            5 => _ = self.close_and_open(),
            _ => {
                let others = self.others();
                if !others.is_empty() {
                    let target = self.one(&others);
                    self.switch(&target);
                }
            }
        }
        self.rests();
    }
}

/// Run only by the tests below, as a process of its own: ordinary work in a project of its own, until it cuts itself
/// off.
#[test]
#[ignore = "run by the tests of work cut off as a separate process"]
fn work_to_cut_off() {
    let Ok(work) = std::env::var(WORK) else { return };
    let (seed, base) = work.split_once(' ').unwrap();
    let (seed, base): (u64, PathBuf) = (seed.parse().unwrap(), base.into());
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
    let mut user = Ordinary::in_window(window(&sandbox), sandbox, seed);
    settle(&mut user.h, "the first version");
    let notes = Arc::new(Notes::new(&base));
    notes.page().line(&json!({ "path": user.path }));
    user.notes = Some(notes.clone());
    user.noted(|_| ());
    (0..user.roll(12)).for_each(|_| user.step());

    let Cut { how, at, one_at_a_time, after } = Cut::of(seed);
    let path = user.path.clone();
    let written = |user: &mut Ordinary| {
        user.wait("the write", |h| !h.state().is_saving() && !h.state().is_held() && host.writing(&path) == Writing::default());
        user.rests();
    };
    if one_at_a_time {
        written(&mut user);
    }
    let now = {
        let (host, path) = (host.clone(), path.clone());
        move |at| cut_off(&notes, &host, &path, how, at)
    };
    if let Some(moment) = at {
        let now = now.clone();
        meanwhile(&path, moment, move || now(at));
        for _ in 0..25 {
            if one_at_a_time {
                user.edit();
                written(&mut user);
            } else {
                user.any_step();
            }
        }
    }
    std::thread::spawn(move || {
        std::thread::sleep(after);
        now(None);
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
    /// The moment it was cut off at, or none for any other time.
    at: Option<String>,
    /// Whether the project was open then.
    open: bool,
}

impl Noted {
    /// None where the run ended without a cut.
    fn read(base: &Path) -> Option<Noted> {
        let mut cut_off = false;
        let mut noted = Noted { path: PathBuf::new(), on: String::new(), may_be: Vec::new(), at: None, open: false };
        for line in std::fs::read_to_string(base.join("notes")).ok()?.lines() {
            let line: Json = serde_json::from_str(line).unwrap();
            if let Some(path) = line["path"].as_str() {
                noted.path = path.into();
            } else if line == "stands" {
                noted.may_be.drain(..noted.may_be.len() - 1);
            } else if let Some(open) = line["open"].as_bool() {
                (cut_off, noted.at, noted.open) = (true, line["cut off"].as_str().map(str::to_string), open);
            } else {
                noted.on = line["on"].as_str().unwrap().into();
                noted.may_be.push(line["may be"].clone());
            }
        }
        cut_off.then_some(noted)
    }
}

/// The run that works on the project at a path. When the test fails, it is killed with the server it has or left,
/// unless they are gone.
struct Working {
    run: std::process::Child,
    path: PathBuf,
    /// The server it left, looked for as it ended, while its folder is there for certain.
    left: Option<u32>,
}

impl Drop for Working {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let server = self.left.filter(|server| serves(*server)).or_else(|| server(&self.path));
            _ = self.run.kill();
            _ = self.run.wait();
            _ = server.is_some_and(|server| kill(&[server]));
        }
    }
}

impl Working {
    fn ended(&mut self) -> ExitStatus {
        let started = Instant::now();
        loop {
            if let Some(status) = self.run.try_wait().unwrap() {
                self.left = server(&self.path);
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
/// goes on working in it. Gives whether it was cut off at the moment that its seed says.
fn cut_off_and_open_again(seed: u64) -> bool {
    let cut = Cut::of(seed);
    let mut sandbox = Sandbox::named("cut-off", None);
    let base = sandbox.base.clone();
    let log = File::create(base.join("log")).unwrap();
    let run = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "acceptance::cut_off::work_to_cut_off", "--ignored", "--nocapture", "--test-threads=1"])
        .env(WORK, format!("{seed} {}", base.display()))
        .stdout(log.try_clone().unwrap())
        .stderr(log)
        .spawn()
        .unwrap();
    let mut work = Working { run, path: base.join("Documents/Archforge/Shop.archforge"), left: None };
    let status = work.ended();
    let log = std::fs::read_to_string(base.join("log")).unwrap();
    let as_it_was_to = if matches!(cut.how, Kill::ServerThenQuit(_)) { status.success() } else { status.signal() == Some(9) };
    let noted = Noted::read(&base).filter(|_| as_it_was_to);
    let noted = noted.unwrap_or_else(|| panic!("the work itself failed, or its cut, {:?}: {status}\n{log}", cut.how));
    let (at, open) = (noted.at.as_deref().unwrap_or("any time"), if noted.open { "open" } else { "closed" });
    println!("{log}  cut off: {:?} at {at}, the project {open}", cut.how);
    if cut.one_at_a_time && noted.at.is_some() {
        assert_eq!(noted.may_be.len(), 2, "what the project held before the edit whose write is cut off, and what after it");
    }

    sandbox.host = Arc::new(Projects::new(&base.join("settings"), "Archforge test".into()));
    _ = sandbox.host.stop_orphans();
    let mut user = Ordinary {
        h: window(&sandbox),
        sandbox,
        path: noted.path.clone(),
        branch: noted.on.clone(),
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
    noted.at.is_some()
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

fn round(seed: u64) -> bool {
    println!("seed {seed}");
    let _said = Seed(seed);
    cut_off_and_open_again(seed)
}

/// Two rounds, each cut off within a write: one loses the server while Archforge goes on, the other both.
#[test]
fn work_cut_off_is_still_there() {
    for (seed, both) in [(243, false), (152, true)] {
        let cut = Cut::of(seed);
        assert_eq!(matches!(cut.how, Kill::Both), both, "{:?}", cut.how);
        assert!(both || matches!(cut.how, Kill::ServerThenArchforge(_)), "{:?}", cut.how);
        assert!(cut.at.is_some_and(|at| OF_A_WRITE.contains(&at)) && round(seed), "the run of seed {seed} is not cut off within a write");
    }
}

/// The rounds of [`work_cut_off_is_still_there`], more of them and others every night.
#[test]
#[ignore = "a long run"]
fn long_run_work_cut_off_is_still_there() {
    let given = |name: &str| std::env::var(name).ok().and_then(|v| v.parse::<u64>().ok());
    let first = given("LONG_SEED").unwrap_or(1064);
    (first..first + given("LONG_ROUNDS").unwrap_or(30)).for_each(|seed| _ = round(seed));
}
