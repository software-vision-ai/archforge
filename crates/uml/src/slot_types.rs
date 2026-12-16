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

/// The key of the tag of one slot's type on one diagram.
fn key(diagram: Uuid, slot: Uuid) -> String {
    format!("{diagram}.{slot}")
}

/// The ids of the diagram and the slot that `key` is the [`key`] of; none when it is no such key.
fn about(said: &str) -> Option<(Uuid, Uuid)> {
    let (diagram, slot) = said.split_once('.')?;
    Some((Uuid::parse(diagram)?, Uuid::parse(slot)?)).filter(|(d, s)| key(*d, *s) == said)
}

/// Whether `said` is the key of a tag of a slot's type: a diagram's id, a dot and a slot's.
pub fn is_key(said: &str) -> bool {
    about(said).is_some()
}

/// Whether `t` is a tag of a slot's type on a diagram: one of the mark, named for the two.
pub fn is_tag(store: &Store, t: Obj) -> bool {
    TYPES.key(store, t).is_some_and(|key| is_key(&key))
}

/// The slots among `slots` whose type `diagram` shows, in their order. A tag that lists another slot
/// than its name says, as only a file may have one, says nothing.
pub fn shown_among(store: &Store, diagram: Obj, slots: &[Obj]) -> Vec<Obj> {
    let Ok(d) = store.uuid(diagram) else { return Vec::new() };
    let shown = |s: &Obj| store.uuid(*s).is_ok_and(|id| TYPES.lists(store, &key(d, id), *s));
    slots.iter().copied().filter(shown).collect()
}

/// Has `diagram` show the type of `slot`, or not. Shown or not already, nothing changes.
pub(crate) fn show(store: &mut Store, diagram: Obj, slot: Obj, on: bool) -> Result<(), Invalid> {
    let key = key(store.uuid(diagram)?, store.uuid(slot)?);
    if on { TYPES.list(store, &key, slot) } else { TYPES.unlist(store, &key, slot) }
}

/// Each diagram that shows a slot's type, by its id, one since removed among them, with those slots.
pub fn by_diagram(store: &Store) -> BTreeMap<Uuid, Vec<Obj>> {
    let mut out: BTreeMap<Uuid, Vec<Obj>> = BTreeMap::new();
    for (t, key) in TYPES.tags(store) {
        let Some((diagram, slot)) = about(&key) else { continue };
        let shown = TYPES.listed(store, t).into_iter().filter(|s| store.uuid(*s) == Ok(slot));
        out.entry(diagram).or_default().extend(shown);
    }
    out
}
