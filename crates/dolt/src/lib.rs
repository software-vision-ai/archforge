mod binary;
mod config;
mod error;
mod home;
mod identity;
mod paths;
mod record;
mod recovery;
mod run_dir;
mod runner;
mod secret;
mod server;
mod watchdog;

pub use binary::Dolt;
pub use config::MAX_PACKET;
pub use error::Error;
pub use home::Home;
pub use secret::Secret;
pub use server::{Connector, Server, ServerOptions, recover_only as recover, stop_orphans};

#[cfg(unix)]
pub fn user_id() -> std::io::Result<u32> {
    home::current_uid(&std::env::temp_dir())
}
