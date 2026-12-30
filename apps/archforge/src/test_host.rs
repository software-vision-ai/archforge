use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::projects::Projects;

pub(crate) struct Sandbox {
    pub(crate) base: PathBuf,
    pub(crate) host: Arc<Projects>,
    pub(crate) agents: Option<Arc<crate::agents::Agents>>,
}

impl Sandbox {
    pub(crate) fn new(keys: Option<Box<dyn archforge_secrets::SecretStore>>) -> Sandbox {
        Sandbox::named("d", keys)
    }

    pub(crate) fn named(name: &str, keys: Option<Box<dyn archforge_secrets::SecretStore>>) -> Sandbox {
        let base = (0..1000)
            .map(|n| std::env::temp_dir().join(format!("af-{name}-{}-{n}", std::process::id())))
            .find(|p| std::fs::create_dir(p).is_ok())
            .expect("a folder of the test's own");
        let host = Arc::new(Projects::new(&base.join("settings"), "Archforge test".into()));
        let agents = keys.map(|k| Arc::new(crate::agents::Agents::with(&base.join("settings"), k, archforge_agents::HostEnv::default())));
        if let Some(a) = &agents {
            host.check_descriptions_with(a.clone());
        }
        Sandbox { base, host, agents }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.host.shutdown();
            if let Some(a) = &self.agents {
                a.shutdown();
            }
        }));
        if stopped.is_err() {
            eprintln!("the test host in {} did not shut down cleanly", self.base.display());
        }
        for _ in 0..50 {
            match std::fs::remove_dir_all(&self.base) {
                Ok(()) => return,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
                Err(_) => std::thread::sleep(Duration::from_millis(100)),
            }
        }
        eprintln!("the test folder {} could not be removed", self.base.display());
    }
}
