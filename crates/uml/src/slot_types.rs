//! Which slots' types a diagram shows (AR-953): a slot's row on an object's card reads `age = 42`,
//! or `age : Integer = 42` where its diagram shows the type. The choice is the diagram's layout,
//! never a property of the slot, so it is kept in a marked tag of the shared core
//! ([`archforge_diagram::marked`]): one per diagram, named [`TAG_MARK`] and the diagram's id, which
//! lists the slots whose type the diagram shows.
//!
//! A slot leaves every list as it is cleared, as its object or its feature is removed, or as the
//! last object it names is, and a diagram's tag is emptied as the diagram is removed; undo brings
//! each back. An object taken off a
//! diagram keeps its slots listed, so it shows the same types when it is placed there again.

use archforge_diagram::marked::Family;
use archforge_mof::{Invalid, Obj, Store, Uuid};

/// The value of every such tag, and the start of its name, a dot and the diagram's id after it.
pub const TAG_MARK: &str = "archforge.slot-types";

/// The tags.
const TYPES: Family = Family::new(TAG_MARK);

/// Whether `t` is the tag of a diagram's slot types.
pub fn is_tag(store: &Store, t: Obj) -> bool {
    TYPES.key(store, t).is_some()
}

/// The slots among `slots` whose type `diagram` shows, in their order.
pub fn shown_among(store: &Store, diagram: Obj, slots: &[Obj]) -> Vec<Obj> {
    let Ok(id) = store.uuid(diagram) else { return Vec::new() };
    let id = id.to_string();
    slots.iter().copied().filter(|s| TYPES.listing(store, *s).iter().any(|(_, key)| *key == id)).collect()
}

/// Has `diagram` show the type of `slot`, or not. Shown or not already, nothing changes.
pub(crate) fn show(store: &mut Store, diagram: Obj, slot: Obj, on: bool) -> Result<(), Invalid> {
    let id = store.uuid(diagram)?.to_string();
    if on { TYPES.list(store, &id, slot) } else { TYPES.unlist(store, &id, slot) }
}

/// Each diagram that has shown a slot's type, by its id, with the slots whose type it shows.
pub fn by_diagram(store: &Store) -> Vec<(Uuid, Vec<Obj>)> {
    TYPES.tags(store).into_iter().filter_map(|(t, key)| Some((Uuid::parse(&key)?, TYPES.listed(store, t)))).collect()
}
