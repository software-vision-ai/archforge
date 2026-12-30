use std::process::Child;

#[cfg(unix)]
const NAME: &str = "archforge-server-watchdog";

#[cfg(unix)]
const SERVER: &str = "ARCHFORGE_SERVER";

#[cfg(unix)]
const SCRIPT: &str = r#"trap '' HUP INT
while read -r line; do :; done
[ "$(/bin/ps -ww -o args= -p "$1")" = "$ARCHFORGE_SERVER" ] && exec /bin/kill -TERM "$1""#;

#[derive(Debug)]
pub(crate) struct Watchdog(Option<Child>);

impl Watchdog {
    #[cfg(unix)]
    pub(crate) fn tie(server: u32, command: &[String]) -> Watchdog {
        use std::process::Stdio;

        let sh = std::path::Path::new("/bin/sh");
        let mut env = crate::runner::base_env();
        env.push((SERVER.into(), command.join(" ").into()));
        env.push(("LC_ALL".into(), "C.UTF-8".into()));
        let mut c = crate::runner::command(sh, &env);
        c.args(["-c", SCRIPT, NAME]).arg(server.to_string());
        c.current_dir("/").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        match crate::runner::spawn(&mut c, true) {
            Ok(child) => Watchdog(Some(child)),
            Err(e) => {
                log::warn!("the database server {server} has no watchdog, so only the next start-up stops it if Archforge is killed: {e}");
                Watchdog(None)
            }
        }
    }

    #[cfg(not(unix))]
    pub(crate) fn tie(_server: u32, _command: &[String]) -> Watchdog {
        Watchdog(None)
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        if let Some(child) = &mut self.0 {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Command, Stdio};

    use super::*;

    struct StandIn(Child);

    fn command(last: &str) -> Vec<String> {
        ["/bin/sh", "-c", "read x", last].map(String::from).to_vec()
    }

    impl StandIn {
        fn start() -> std::io::Result<StandIn> {
            Command::new("/bin/sh").args(&command("é ü")[1..]).stdin(Stdio::piped()).spawn().map(StandIn)
        }
    }

    impl Drop for StandIn {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn archforge_dies(mut w: Watchdog) {
        if let Some(child) = &mut w.0 {
            drop(child.stdin.take());
            let _ = child.wait();
        }
    }

    #[test]
    fn once_archforge_is_gone_the_process_it_was_tied_to_is_stopped_politely() {
        let mut s = StandIn::start().unwrap();
        archforge_dies(Watchdog::tie(s.0.id(), &command("é ü")));
        assert_eq!(s.0.wait().unwrap().signal(), Some(15));
    }

    #[test]
    fn a_process_that_took_the_servers_id_gets_no_signal() {
        let mut s = StandIn::start().unwrap();
        archforge_dies(Watchdog::tie(s.0.id(), &command("é u")));
        assert_eq!(s.0.wait().unwrap().signal(), None);
    }

    #[test]
    fn dropping_it_ends_it_and_leaves_the_server_alone() {
        let mut s = StandIn::start().unwrap();
        let w = Watchdog::tie(s.0.id(), &command("é ü"));
        let pid = w.0.as_ref().unwrap().id().to_string();
        drop(w);
        let there = Command::new("/bin/kill").args(["-0", &pid]).stderr(Stdio::null()).status().unwrap();
        assert!(!there.success(), "the watchdog is gone, not even a zombie");
        assert_eq!(s.0.wait().unwrap().signal(), None);
    }

    #[test]
    fn a_watchdog_does_not_read_as_a_server() {
        let s = StandIn::start().unwrap();
        let w = Watchdog::tie(s.0.id(), &["/opt/dolt", "sql-server", "--config", "/run/server.yaml"].map(String::from));
        let pid = w.0.as_ref().unwrap().id();
        assert!(!crate::identity::identity(pid).unwrap().unwrap().is_dolt_server());
    }
}
