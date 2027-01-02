use std::cell::Cell;

thread_local! {
    static UNCHECKED: Cell<bool> = const { Cell::new(false) };
    static REACHED: Cell<usize> = const { Cell::new(0) };
    static VISITED: Cell<usize> = const { Cell::new(0) };
    static SIZED: Cell<usize> = const { Cell::new(0) };
    static MEASURED: Cell<usize> = const { Cell::new(0) };
    static OUTLINED: Cell<usize> = const { Cell::new(0) };
}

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

pub(crate) fn checked() -> bool {
    !UNCHECKED.get()
}

pub fn cards_reached() -> usize {
    REACHED.get()
}

pub(crate) fn count(cards: usize) {
    REACHED.set(REACHED.get().saturating_add(cards));
}

pub fn objects_visited() -> usize {
    VISITED.get()
}

pub(crate) fn visit(objects: usize) {
    VISITED.set(VISITED.get().saturating_add(objects));
}

pub fn cards_sized() -> usize {
    SIZED.get()
}

pub(crate) fn size() {
    SIZED.set(SIZED.get().saturating_add(1));
}

pub fn measured() -> usize {
    MEASURED.get()
}

pub(crate) fn measure() {
    MEASURED.set(MEASURED.get().saturating_add(1));
}

pub fn outlined() -> usize {
    OUTLINED.get()
}

pub(crate) fn outline() {
    OUTLINED.set(OUTLINED.get().saturating_add(1));
}
