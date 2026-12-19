//! What the crate's tests, and the tests of the crates over it, have with the feature `testing`
//! (AR-946): every undoable UML command and every UML element's removal checked against a full scan
//! of the link objects' cards, which sizes every card as a change's reach must, so a card or a line
//! the reach misses fails whatever test runs the change. [`unchecked`] leaves the scan out.

use std::cell::Cell;

thread_local! {
    static UNCHECKED: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` with no change on this thread checked against the full scan: for a test that times
/// commands over many link objects, whose cost the scan, a pass over the whole model for each
/// command, would swamp.
pub fn unchecked<T>(f: impl FnOnce() -> T) -> T {
    struct Again(bool);
    impl Drop for Again {
        fn drop(&mut self) {
            UNCHECKED.set(self.0);
        }
    }
    let _again = Again(UNCHECKED.replace(true));
    f()
}

/// Whether a change on this thread is checked against the full scan.
pub(crate) fn checked() -> bool {
    !UNCHECKED.get()
}
