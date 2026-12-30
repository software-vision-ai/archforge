use std::time::Instant;

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn started() -> Option<Instant> {
    Some(Instant::now())
}

#[cfg(target_arch = "wasm32")]
pub(super) fn started() -> Option<Instant> {
    None
}
