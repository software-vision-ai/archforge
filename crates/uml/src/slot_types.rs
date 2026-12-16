//! Which slots' types a diagram shows (AR-953): a slot's row on an object's card reads `age = 42`,
//! or `age : Integer = 42` where its diagram shows the type. The choice is the diagram's layout,
//! never a property of the slot, so it is kept in a marked tag of the shared core
//! ([`archforge_diagram::marked`]), named [`TAG_MARK`], the diagram's id and the slot's id, which
//! lists the slot while the diagram shows its type. Each choice has a tag of its own, so what two
//! branches choose for two slots is kept as Dolt merges them row by row: in one list, the slots
//! after one taken out move up, and that undoes what the other branch took out.
//!
//! A slot leaves every tag as it is cleared, as its object or its feature is removed, or as the last
//! object it names is, and undo brings it back. An object taken off a diagram keeps its slots listed,
//! so it shows the same types when it is placed there again. The tags of a diagram that is removed
//! stay and say nothing.

use std::collections::BTreeMap;

use archforge_diagram::marked::Family;
use archforge_mof::{Invalid, Obj, Store, Uuid};

/// The value of every such tag, and the start of its name: a dot, the diagram's id, a dot and the
/// slot's id after it.
pub const TAG_MARK: &str = "archforge.slot-types";

/// The tags.
const TYPES: Family = Family::new(TAG_MARK);

/// The diagram the tag of `key` is about.
fn diagram_in(key: &str) -> &str {
    key.split_once('.').map_or(key, |(diagram, _)| diagram)
}

/// Whether `t` is a tag of a slot's type on a diagram.
pub fn is_tag(store: &Store, t: Obj) -> bool {
    TYPES.key(store, t).is_some()
}

/// The slots among `slots` whose type `diagram` shows, in their order.
pub fn shown_among(store: &Store, diagram: Obj, slots: &[Obj]) -> Vec<Obj> {
    let Ok(id) = store.uuid(diagram) else { return Vec::new() };
    let id = id.to_string();
    slots.iter().copied().filter(|s| TYPES.listing(store, *s).iter().any(|(_, key)| diagram_in(key) == id)).collect()
}

/// Has `diagram` show the type of `slot`, or not. Shown or not already, nothing changes.
pub(crate) fn show(store: &mut Store, diagram: Obj, slot: Obj, on: bool) -> Result<(), Invalid> {
    let key = format!("{}.{}", store.uuid(diagram)?, store.uuid(slot)?);
    if on { TYPES.list(store, &key, slot) } else { TYPES.unlist(store, &key, slot) }
}

/// Each diagram that has shown a slot's type, by its id, one since removed among them, with the slots
/// whose type it shows.
pub fn by_diagram(store: &Store) -> BTreeMap<Uuid, Vec<Obj>> {
    let mut out: BTreeMap<Uuid, Vec<Obj>> = BTreeMap::new();
    for (t, key) in TYPES.tags(store) {
        if let Some(diagram) = Uuid::parse(diagram_in(&key)) {
            out.entry(diagram).or_default().extend(TYPES.listed(store, t));
        }
    }
    out
}
