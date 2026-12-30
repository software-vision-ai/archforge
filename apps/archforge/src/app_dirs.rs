use std::path::PathBuf;

pub struct AppDirs {
    pub settings: PathBuf,
}

impl AppDirs {
    pub fn discover() -> Self {
        let settings = archforge_control::settings_folder();
        if let Err(e) = std::fs::create_dir_all(&settings) {
            log::warn!("cannot create the settings directory {}: {e}", settings.display());
        }
        Self { settings }
    }

    pub fn logs(&self) -> PathBuf {
        self.settings.join("logs")
    }

    pub fn gpu_marker(&self) -> PathBuf {
        self.settings.join("gpu-starting")
    }
}
