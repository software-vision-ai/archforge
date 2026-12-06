//! The effective worker's one reading of the clock, and so its platform seam for the time (the
//! gate's portable check lists this file in `xtask/src/wasm.rs`): a request notes when it is made,
//! and its job's scene stops drawing a set time after (`worker::drawing_time`). The web build runs
//! no job, having no thread, and its clock would stop the window, so there no time is noted and the
//! drawing has none.

use std::time::Instant;

/// Now, by the system's monotonic clock: when a request is made.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn started() -> Option<Instant> {
    Some(Instant::now())
}

/// Now on the web, which reads no clock: none.
#[cfg(target_arch = "wasm32")]
pub(super) fn started() -> Option<Instant> {
    None
}
