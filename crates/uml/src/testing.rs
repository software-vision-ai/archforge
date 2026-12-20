//! What the crate's tests, and the tests of the crates over it, have with the feature `testing`
//! (AR-946): every undoable UML command and every UML element's removal checked against a full scan
//! of the link objects' cards, which sizes every card as a change's reach must, so a card or a line
//! the reach misses fails whatever test runs the change. [`unchecked`] leaves the scan out. What a
//! change's fit costs is counted, a measure no clock sways: [`cards_reached`] the cards its reach
//! found, [`objects_visited`] the objects the reach read to find them, and [`cards_sized`] each time a
//! link object's card was sized by its own rows, which a pass over the model's cards, wherever it
//! runs, does once a card. [`measured`] counts each time a card was measured where it is drawn, as
//! a frame that reads its index measures none.

use std::cell::Cell;

thread_local! {
    static UNCHECKED: Cell<bool> = const { Cell::new(false) };
    static REACHED: Cell<usize> = const { Cell::new(0) };
    static VISITED: Cell<usize> = const { Cell::new(0) };
    static SIZED: Cell<usize> = const { Cell::new(0) };
    static MEASURED: Cell<usize> = const { Cell::new(0) };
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

/// How many cards the changes run on this thread have reached since it began, each change's
/// counted once whether or not the full scan checks it: what a change's fit costs, in cards, read
/// before and after a command to tell what that command's reached.
pub fn cards_reached() -> usize {
    REACHED.get()
}

/// Counts `cards` more reached by a change on this thread.
pub(crate) fn count(cards: usize) {
    REACHED.set(REACHED.get().saturating_add(cards));
}

/// How many objects the reach of the changes run on this thread has read since it began, in the state
/// after each change and in the state before it: each object a reach was asked about and each it
/// went through to find the cards that read it, scanned or not.
pub fn objects_visited() -> usize {
    VISITED.get()
}

/// Counts `objects` more read by a change's reach on this thread.
pub(crate) fn visit(objects: usize) {
    VISITED.set(VISITED.get().saturating_add(objects));
}

/// How many times a link object's card has been sized by its own rows on this thread
/// ([`crate::figures::fitted_size`]), by a change's fit or by anything else.
pub fn cards_sized() -> usize {
    SIZED.get()
}

/// Counts one more link object's card sized by its own rows on this thread.
pub(crate) fn size() {
    SIZED.set(SIZED.get().saturating_add(1));
}

/// How many times a UML card has been measured where it is drawn on this thread
/// (`archforge_diagram::grid::drawn_bounds` asks its rows given back each time): what a screen's test
/// reads to tell a frame that reads its index from one that measures its cards again (AR-946).
pub fn measured() -> usize {
    MEASURED.get()
}

/// Counts one more UML card measured where it is drawn on this thread.
pub(crate) fn measure() {
    MEASURED.set(MEASURED.get().saturating_add(1));
}
