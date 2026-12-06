//! The effective worker's one reading of the clock, and so its platform seam for the time (the
//! gate's portable check lists this file in `xtask/src/wasm.rs`): a job notes when it starts, and
//! its scene's drawing stops a set time after (`worker::drawing_time`). The web build runs no job,
//! having no thread, and its clock would stop the window, so there no time is noted and the
//! drawing has none.

use std::time::Instant;

/// When a job starts, by the system's monotonic clock.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn started() -> Option<Instant> {
    Some(Instant::now())
}

/// When a job starts on the web, which reads no clock: none.
#[cfg(target_arch = "wasm32")]
pub(super) fn started() -> Option<Instant> {
    None
}
