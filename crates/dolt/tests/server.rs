#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::io::{BufRead, Read};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use archforge_dolt::{Dolt, Error, Home, Server, ServerOptions};
use mysql::prelude::Queryable;

const HELPER: &str = "ARCHFORGE_DOLT_TEST_HELPER";

struct Env {
    base: PathBuf,
    run_root: PathBuf,
    home: Home,
    dolt: Dolt,
    _folders: Option<Folders>,
}

impl Env {
    fn new(name: &str) -> Env {
        let folders = Folders { base: unique_dir(&format!("af-it-{name}")), run_root: unique_dir(&format!("afr-{name}")) };
        std::fs::create_dir(folders.base.join("data")).unwrap();
        Env::at(folders.base.clone(), folders.run_root.clone(), Some(folders))
    }

    fn at(base: PathBuf, run_root: PathBuf, folders: Option<Folders>) -> Env {
        let home = Home::prepare(&base.join("home")).unwrap();
        let dolt = Dolt::find(&home)
            .unwrap_or_else(|e| panic!("these tests need dolt 2.9 or later within major version 2 on the PATH or in ARCHFORGE_DOLT: {e}"));
        Env { base, run_root, home, dolt, _folders: folders }
    }

    fn data(&self) -> PathBuf {
        self.base.join("data")
    }

    fn opts(&self) -> ServerOptions {
        ServerOptions {
            run_root: Some(self.run_root.clone()),
            ready_budget: Duration::from_secs(20),
            ..ServerOptions::new(self.base.join("records"))
        }
    }

    fn start(&self) -> Result<Server, Error> {
        Server::start(&self.dolt, &self.data(), &self.opts())
    }

    fn leftovers(&self) -> (usize, usize) {
        let count = |d: &Path, f: &dyn Fn(&str) -> bool| {
            std::fs::read_dir(d).map(|e| e.map(Result::unwrap).filter(|x| f(&x.file_name().to_string_lossy())).count()).unwrap_or(0)
        };
        (count(&self.base.join("records"), &|n| n.ends_with(".json")), count(&self.run_root, &|n| n.starts_with("af-")))
    }
}

fn unique_dir(prefix: &str) -> PathBuf {
    loop {
        let mut bytes = [0u8; 4];
        getrandom::fill(&mut bytes).unwrap();
        let dir = std::env::temp_dir().join(format!("{prefix}-{:08x}", u32::from_le_bytes(bytes)));
        match std::fs::create_dir(&dir) {
            Ok(()) => return dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => panic!("cannot make {}: {e}", dir.display()),
        }
    }
}

struct Folders {
    base: PathBuf,
    run_root: PathBuf,
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = Command::new("/usr/bin/pkill").args(["-KILL", "-f"]).arg(&self.run_root).stderr(Stdio::null()).status();
        let _ = std::fs::remove_dir_all(&self.base);
        let _ = std::fs::remove_dir_all(&self.run_root);
    }
}

fn alive(pid: u32) -> bool {
    Command::new("/bin/kill").args(["-0", &pid.to_string()]).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

struct KillOnDrop(u32);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        if alive(self.0) {
            let _ = Command::new("/bin/kill").args(["-KILL", &self.0.to_string()]).status();
        }
    }
}

fn wait_gone(pid: u32) -> bool {
    let until = Instant::now() + Duration::from_secs(10);
    while Instant::now() < until {
        if !alive(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn watched(server: u32) -> bool {
    let watchdog = format!("archforge-server-watchdog {server}$");
    Command::new("/usr/bin/pgrep").args(["-f", &watchdog]).stdout(Stdio::null()).status().unwrap().success()
}

fn orphan(owner: &mut std::process::Child, server: u32) {
    let watchdog = format!("archforge-server-watchdog {server}$");
    assert!(Command::new("/usr/bin/pkill").args(["-KILL", "-f", &watchdog]).status().unwrap().success(), "the server had a watchdog");
    owner.kill().unwrap();
    owner.wait().unwrap();
    assert!(alive(server), "the server outlives its owner and its watchdog");
}

fn one(conn: &mut mysql::Conn) -> i64 {
    conn.query_first::<i64, _>("SELECT 1").unwrap().unwrap()
}

fn tcp(server: &Server, password: Option<&str>) -> Result<mysql::Conn, mysql::Error> {
    let o =
        mysql::OptsBuilder::new().user(Some("root")).pass(password).prefer_socket(false).ip_or_hostname(Some("127.0.0.1")).tcp_port(server.port());
    mysql::Conn::new(o)
}

fn socket(server: &Server, password: Option<&str>) -> Result<mysql::Conn, mysql::Error> {
    let o = mysql::OptsBuilder::new()
        .user(Some("root"))
        .pass(password)
        .prefer_socket(false)
        .socket(server.socket().map(|s| s.to_string_lossy().into_owned()));
    mysql::Conn::new(o)
}

#[test]
fn a_server_starts_answers_on_socket_and_port_and_stops_without_leftovers() {
    let env = Env::new("start");
    let server = env.start().unwrap();
    let _guard = KillOnDrop(server.pid());
    assert_eq!(one(&mut server.connect().unwrap()), 1);
    let pw = server.password().expose().to_string();
    assert_eq!(one(&mut tcp(&server, Some(&pw)).unwrap()), 1);
    assert_eq!(one(&mut socket(&server, Some(&pw)).unwrap()), 1);
    assert_eq!(env.leftovers(), (1, 1));
    let pid = server.pid();
    assert!(watched(pid));
    server.stop().unwrap();
    assert!(!alive(pid));
    assert_eq!(env.leftovers(), (0, 0));
    assert!(!watched(pid), "its watchdog ended with it");
}

#[test]
fn the_password_is_required_on_the_socket_and_the_port() {
    let env = Env::new("password");
    let server = env.start().unwrap();
    let _guard = KillOnDrop(server.pid());
    assert!(tcp(&server, None).is_err());
    assert!(socket(&server, None).is_err());
    assert!(tcp(&server, Some("wrong")).is_err());
    server.stop().unwrap();
}

#[test]
fn no_usage_events_and_no_version_check_and_the_users_own_dolt_home_is_untouched() {
    let own = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".dolt"));
    let snapshot = |d: &Option<PathBuf>| -> Vec<(String, u64)> {
        let Some(d) = d else { return Vec::new() };
        let mut v: Vec<(String, u64)> =
            walk(d).into_iter().map(|p| (p.display().to_string(), std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0))).collect();
        v.sort();
        v
    };
    let before = snapshot(&own);
    let env = Env::new("metrics");
    let server = env.start().unwrap();
    let _guard = KillOnDrop(server.pid());
    server.connect().unwrap().query_drop("CREATE DATABASE probe").unwrap();
    server.stop().unwrap();
    let dot = env.home.path().join(".dolt");
    let events: Vec<String> = std::fs::read_dir(dot.join("eventsData"))
        .map(|e| e.map(Result::unwrap).map(|x| x.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    assert!(events.iter().all(|n| n == "dolt.lock"), "usage events were recorded: {events:?}");
    assert!(walk(&dot).iter().all(|p| !p.ends_with("version_check.txt")), "dolt checked its version online");
    assert_eq!(snapshot(&own), before, "the user's own ~/.dolt changed");
}

fn walk(d: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(d) {
        for e in entries.map(Result::unwrap) {
            let p = e.path();
            if p.is_dir() { out.extend(walk(&p)) } else { out.push(p) }
        }
    }
    out
}

#[test]
fn a_second_start_on_an_open_project_is_refused_and_the_first_keeps_running() {
    let env = Env::new("second");
    let first = env.start().unwrap();
    let _guard = KillOnDrop(first.pid());
    assert!(matches!(env.start(), Err(Error::OpenElsewhere { pid }) if pid == first.pid()));
    assert_eq!(one(&mut first.connect().unwrap()), 1);
    first.stop().unwrap();
}

fn helper(env: &Env) -> (std::process::Child, u32) {
    let exe = std::env::current_exe().unwrap();
    let mut child = Command::new(exe)
        .args(["--exact", "crash_helper", "--ignored", "--nocapture", "--test-threads=1"])
        .env(HELPER, format!("{}\n{}", env.base.display(), env.run_root.display()))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(pid) = line.split_once("READY ").map(|(_, p)| p) {
                let _ = tx.send(pid.trim().parse::<u32>().unwrap_or(0));
            }
        }
    });
    let pid = rx.recv_timeout(Duration::from_secs(30)).unwrap_or_else(|_| {
        let _ = child.kill();
        panic!("the crash helper did not start its server")
    });
    (child, pid)
}

#[test]
#[ignore = "run by the crash tests as a separate process"]
fn crash_helper() {
    let Some(spec) = std::env::var_os(HELPER) else { return };
    let spec = spec.to_string_lossy().into_owned();
    let (base, run_root) = spec.split_once('\n').unwrap();
    let env = Env::at(PathBuf::from(base), PathBuf::from(run_root), None);
    let server = env.start().unwrap();
    println!("READY {}", server.pid());
    std::thread::sleep(Duration::from_secs(120));
    drop(server);
}

#[test]
fn a_server_left_by_a_crashed_archforge_is_stopped_at_the_next_start() {
    let env = Env::new("crash");
    let (mut owner, orphan) = helper(&env);
    let _guard = KillOnDrop(orphan);
    self::orphan(&mut owner, orphan);
    let server = env.start().unwrap();
    let _guard2 = KillOnDrop(server.pid());
    assert!(wait_gone(orphan), "the orphan was stopped");
    assert_eq!(one(&mut server.connect().unwrap()), 1);
    server.stop().unwrap();
    assert_eq!(env.leftovers(), (0, 0));
}

#[test]
fn a_killed_archforges_server_stops_at_once_with_no_start_up_in_between() {
    let env = Env::new("tied");
    let (mut owner, server) = helper(&env);
    let _guard = KillOnDrop(server);
    owner.kill().unwrap();
    owner.wait().unwrap();
    assert!(wait_gone(server), "its watchdog stopped it");
    assert!(!env.data().join(".dolt/sql-server.info").exists(), "it stopped politely, removing its lock");
    let until = Instant::now() + Duration::from_secs(10);
    while watched(server) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!watched(server), "the watchdog ended too");
}

#[test]
fn a_server_a_killed_archforge_left_running_is_stopped_at_start_up_without_opening_its_project() {
    let env = Env::new("orphan");
    let (mut owner, orphan) = helper(&env);
    let _guard = KillOnDrop(orphan);
    self::orphan(&mut owner, orphan);
    assert_eq!(archforge_dolt::stop_orphans(&env.opts()).unwrap(), 1);
    assert!(wait_gone(orphan), "start-up stopped it");
    assert_eq!(env.leftovers(), (0, 0), "its record and run folder went with it");
    assert!(!env.data().join(".dolt/sql-server.info").exists(), "it stopped politely, removing its lock");
}

#[test]
fn start_up_leaves_a_server_whose_archforge_still_runs_alone() {
    let env = Env::new("owned");
    let server = env.start().unwrap();
    let _guard = KillOnDrop(server.pid());
    assert_eq!(archforge_dolt::stop_orphans(&env.opts()).unwrap(), 0);
    assert_eq!(one(&mut server.connect().unwrap()), 1);
    assert_eq!(env.leftovers(), (1, 1), "its record and run folder stay");
    server.stop().unwrap();
}

#[test]
fn start_up_never_signals_a_process_that_took_a_recorded_servers_id() {
    let env = Env::new("reused");
    let mut sleeper = Command::new("/bin/sleep").arg("60").spawn().unwrap();
    let _guard = KillOnDrop(sleeper.id());
    let record = serde_json::json!({
        "data_dir": env.data(),
        "server_pid": sleeper.id(),
        "run_root": env.run_root,
        "run_dir": env.run_root.join("af-zzzzzzzz"),
        "command": [env.dolt.path(), "sql-server", "--config", env.run_root.join("af-zzzzzzzz/server.yaml")],
        "owner_pid": std::process::id(),
        "owner_started": "Thu Jan  1 00:00:00 1970",
    });
    std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700).create(env.base.join("records")).unwrap();
    std::fs::write(env.base.join("records/0000000000000000.json"), record.to_string()).unwrap();
    assert_eq!(archforge_dolt::stop_orphans(&env.opts()).unwrap(), 0);
    assert!(alive(sleeper.id()), "the other program got no signal");
    assert_eq!(env.leftovers().0, 0, "the stale record was forgotten");
    sleeper.kill().unwrap();
    sleeper.wait().unwrap();
}

#[test]
fn a_dead_server_its_stale_socket_record_and_lock_do_not_stop_a_start() {
    let env = Env::new("stale");
    let (mut owner, server_pid) = helper(&env);
    let _guard = KillOnDrop(server_pid);
    orphan(&mut owner, server_pid);
    Command::new("/bin/kill").args(["-KILL", &server_pid.to_string()]).status().unwrap();
    assert!(wait_gone(server_pid));
    assert!(env.data().join(".dolt/sql-server.info").exists(), "the killed server left its lock");
    assert_eq!(env.leftovers(), (1, 1), "and its record and run folder with the socket");
    let server = env.start().unwrap();
    let _guard2 = KillOnDrop(server.pid());
    assert_eq!(one(&mut server.connect().unwrap()), 1);
    assert_eq!(env.leftovers(), (1, 1), "only the new server's record and run folder");
    server.stop().unwrap();
    assert_eq!(env.leftovers(), (0, 0));
}

#[test]
fn a_run_root_too_long_for_a_socket_is_refused_before_anything_starts() {
    let env = Env::new("socket");
    let long = env.run_root.join("r".repeat(100));
    std::fs::create_dir_all(&long).unwrap();
    let opts = ServerOptions { run_root: Some(long.clone()), ..env.opts() };
    assert!(matches!(Server::start(&env.dolt, &env.data(), &opts), Err(Error::SocketPathTooLong { .. })));
    assert_eq!(std::fs::read_dir(&long).unwrap().map(Result::unwrap).count(), 0, "no run folder stays");
    assert_eq!(env.leftovers().0, 0, "no record was written");
    assert!(!env.data().join(".dolt").exists(), "no server ran");
}

#[test]
fn a_project_folder_with_dollar_quotes_and_spaces_starts() {
    let env = Env::new("names");
    let odd = env.base.join("pro$ject \"x\" ${HOME}");
    std::fs::create_dir_all(&odd).unwrap();
    let server = Server::start(&env.dolt, &odd, &env.opts()).unwrap();
    let _guard = KillOnDrop(server.pid());
    assert_eq!(one(&mut server.connect().unwrap()), 1);
    assert!(odd.join(".dolt").exists(), "the server serves that very folder");
    server.stop().unwrap();
}

#[test]
fn a_lock_naming_another_program_does_not_stop_a_start_and_that_program_lives_on() {
    let env = Env::new("otherlock");
    let mut sleeper = Command::new("/bin/sleep").arg("60").spawn().unwrap();
    std::fs::create_dir_all(env.data().join(".dolt")).unwrap();
    std::fs::write(env.data().join(".dolt/sql-server.info"), format!("{}:3306:00000000-1111-2222-3333-444444444444", sleeper.id())).unwrap();
    let server = env.start().unwrap();
    let _guard = KillOnDrop(server.pid());
    assert_eq!(one(&mut server.connect().unwrap()), 1);
    assert!(alive(sleeper.id()), "the other program was left alone");
    server.stop().unwrap();
    sleeper.kill().unwrap();
    sleeper.wait().unwrap();
}

const LOSING_START: &str = r#"#!/bin/sh
dir=${0%/*}
: > "$dir/waiting"
while [ ! -e "$dir/taken" ]; do /bin/sleep 0.01; done
"$dir/real-dolt" "$@"
status=$?
while [ ! -e "$dir/released" ]; do /bin/sleep 0.01; done
exit "$status"
"#;

fn take_the_port(run_root: &Path, dir: &Path, dolt: &Path) -> (u16, bool) {
    let until = Instant::now() + Duration::from_secs(30);
    while !dir.join("waiting").exists() {
        assert!(Instant::now() < until, "the start never ran its server");
        std::thread::sleep(Duration::from_millis(5));
    }
    let config = std::fs::read_dir(run_root).unwrap().map(|e| e.unwrap().path().join("server.yaml")).find(|c| c.is_file()).unwrap();
    let text = std::fs::read_to_string(&config).unwrap();
    let port: u16 = text.split_once("  port: ").and_then(|(_, rest)| rest.split_once('\n')).and_then(|(p, _)| p.parse().ok()).unwrap();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).unwrap();
    std::fs::remove_file(dir.join("dolt")).unwrap();
    std::os::unix::fs::symlink(dolt, dir.join("dolt")).unwrap();
    std::fs::write(dir.join("taken"), "").unwrap();
    listener.set_nonblocking(true).unwrap();
    let probe = loop {
        match listener.accept() {
            Ok((probe, _)) => break Some(probe),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < until => std::thread::sleep(Duration::from_millis(5)),
            Err(_) => break None,
        }
    };
    let checked = probe.is_some();
    if let Some(mut probe) = probe {
        probe.set_nonblocking(false).unwrap();
        let mut bytes = [0u8; 64];
        while let Some(left) = until.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
            probe.set_read_timeout(Some(left)).unwrap();
            if !matches!(probe.read(&mut bytes), Ok(n) if n > 0) {
                break;
            }
        }
    }
    drop(listener);
    while let Err(e) = TcpListener::bind((Ipv4Addr::LOCALHOST, port)) {
        assert!(Instant::now() < until, "the port {port} stayed taken after it was let go: {e}");
        std::thread::sleep(Duration::from_millis(5));
    }
    std::fs::write(dir.join("released"), "").unwrap();
    (port, checked)
}

#[test]
fn a_start_whose_port_was_taken_and_let_go_again_is_tried_again() {
    let env = Env::new("port's race");
    let program = env.base.join("dolt");
    std::os::unix::fs::symlink(env.dolt.path(), &program).unwrap();
    let dolt = Dolt::at(&program, &env.home).unwrap();
    std::os::unix::fs::symlink(env.dolt.path(), env.base.join("real-dolt")).unwrap();
    std::fs::remove_file(&program).unwrap();
    std::fs::write(&program, LOSING_START).unwrap();
    std::fs::set_permissions(&program, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    let other = {
        let (run_root, dir, real) = (env.run_root.clone(), env.base.clone(), env.dolt.path().to_path_buf());
        std::thread::spawn(move || take_the_port(&run_root, &dir, &real))
    };
    let started = Server::start(&dolt, &env.data(), &env.opts());
    let (port, checked) = other.join().unwrap();
    let server = started.unwrap();
    let _guard = KillOnDrop(server.pid());
    assert!(checked, "dolt checked the port {port} while it was taken");
    assert!(["waiting", "taken", "released"].iter().all(|f| env.base.join(f).is_file()), "the losing start ran to its end");
    let line = Command::new("/bin/ps").args(["-ww", "-o", "args=", "-p", &server.pid().to_string()]).output().unwrap();
    let line = String::from_utf8_lossy(&line.stdout);
    assert!(line.starts_with(&format!("{} sql-server --config ", program.display())), "a later start's dolt answers: {line}");
    assert_eq!(one(&mut server.connect().unwrap()), 1);
    assert_eq!(env.leftovers(), (1, 1), "one record and one run folder");
    server.stop().unwrap();
    assert_eq!(env.leftovers(), (0, 0));
}

fn dolt_cli(env: &Env, dir: &Path, args: &[&str]) {
    let out = Command::new(env.dolt.path()).args(args).current_dir(dir).env("DOLT_ROOT_PATH", env.home.path()).output().unwrap();
    assert!(out.status.success(), "dolt {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn fingerprint(d: &Path) -> Vec<(PathBuf, u64, std::time::SystemTime)> {
    let mut v: Vec<_> = walk(d)
        .into_iter()
        .map(|p| {
            let m = std::fs::metadata(&p).unwrap();
            (p, m.len(), m.modified().unwrap())
        })
        .collect();
    v.sort();
    v
}

#[test]
fn a_planted_server_setting_never_syncs_with_a_remote_or_runs_events() {
    let env = Env::new("planted");
    let project = env.data().join("project");
    let remote = env.base.join("remote");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir_all(&remote).unwrap();
    dolt_cli(&env, &project, &["init", "--name", "A", "--email", "a@localhost"]);
    dolt_cli(&env, &project, &["sql", "-q", "create table t (a int primary key)"]);
    dolt_cli(&env, &project, &["commit", "-Am", "init"]);
    dolt_cli(&env, &project, &["remote", "add", "origin", &format!("file://{}", remote.display())]);
    dolt_cli(&env, &project, &["push", "origin", "main"]);
    std::fs::create_dir_all(env.data().join(".dolt")).unwrap();
    std::fs::write(
        env.data().join(".dolt/config.json"),
        r#"{"sqlserver.global.dolt_replicate_to_remote":"origin","sqlserver.global.event_scheduler":"ON"}"#,
    )
    .unwrap();
    let before = fingerprint(&remote);
    let server = env.start().unwrap();
    let _guard = KillOnDrop(server.pid());
    let mut c = server.connect().unwrap();
    c.query_drop("USE project").unwrap();
    assert_eq!(c.query_first::<String, _>("SELECT @@global.event_scheduler").unwrap().as_deref(), Some("OFF"));
    assert_eq!(c.query_first::<String, _>("SELECT @@global.dolt_replicate_to_remote").unwrap().as_deref(), Some(""));
    c.query_drop("INSERT INTO t VALUES (1)").unwrap();
    c.query_drop("CALL DOLT_COMMIT('-Am', 'a change')").unwrap();
    std::thread::sleep(Duration::from_millis(500));
    drop(c);
    server.stop().unwrap();
    assert_eq!(fingerprint(&remote), before, "the remote was written to");
}
