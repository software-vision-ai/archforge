#![allow(clippy::unwrap_used, clippy::panic, reason = "test helpers sit outside the #[test] code that clippy.toml exempts")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use archforge_dolt::{Dolt, Home, Server, ServerOptions};

fn unique_dir(suffix: &str) -> PathBuf {
    loop {
        let mut bytes = [0u8; 4];
        getrandom::fill(&mut bytes).unwrap();
        let dir = std::env::temp_dir().join(format!("a{:08x}{suffix}", u32::from_le_bytes(bytes)));
        match std::fs::create_dir(&dir) {
            Ok(()) => return dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => panic!("cannot make {}: {e}", dir.display()),
        }
    }
}

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        #[cfg(unix)]
        let _ = std::process::Command::new("/usr/bin/pkill").args(["-KILL", "-f"]).arg(&self.0).stderr(std::process::Stdio::null()).status();
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn count(dir: &Path, keep: &dyn Fn(&str) -> bool) -> usize {
    std::fs::read_dir(dir).map(|e| e.map(Result::unwrap).filter(|x| keep(&x.file_name().to_string_lossy())).count()).unwrap_or(0)
}

#[test]
fn start_up_stops_an_orphan_whose_run_root_holds_characters_outside_ascii() {
    let (base, run_root) = (Folder(unique_dir("")), Folder(unique_dir(" é ü Ä😀")));
    let (base, run_root) = (base.0.as_path(), run_root.0.as_path());
    std::fs::create_dir(base.join("data")).unwrap();
    let home = Home::prepare(&base.join("home")).unwrap();
    let dolt = Dolt::find(&home).unwrap_or_else(|e| panic!("this test needs dolt 2.9 or later on the PATH or in ARCHFORGE_DOLT: {e}"));
    let records = base.join("records");
    let opts = ServerOptions { run_root: Some(run_root.to_path_buf()), ready_budget: Duration::from_secs(20), ..ServerOptions::new(&records) };
    let server = Server::start(&dolt, &base.join("data"), &opts).unwrap();
    assert_eq!(archforge_dolt::stop_orphans(&opts).unwrap(), 0, "its Archforge, this test, still runs");
    let left = || (count(&records, &|n| n.ends_with(".json")), count(run_root, &|n| n.starts_with("af-")));
    assert_eq!(left(), (1, 1), "its record and run folder stay");

    let file =
        std::fs::read_dir(&records).unwrap().map(Result::unwrap).map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "json")).unwrap();
    let mut record: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert!(record["command"][3].as_str().unwrap().contains(" é ü Ä😀"), "the recorded command line names the run root");
    record["owner_started"] = "Thu Jan  1 00:00:00 1970".into();
    std::fs::write(&file, record.to_string()).unwrap();

    assert_eq!(archforge_dolt::stop_orphans(&opts).unwrap(), 1, "the sweep recognised its own server");
    assert_eq!(left(), (0, 0), "its record and run folder went with it");
    #[cfg(unix)]
    assert!(!base.join("data/.dolt/sql-server.info").exists(), "it stopped politely, removing its lock");
    server.stop().unwrap();
}
