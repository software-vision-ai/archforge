use std::collections::BTreeMap;

use archforge_diagram::marked::Family;
use archforge_mof::{Invalid, Obj, Store, Uuid};

pub const TAG_MARK: &str = "archforge.slot-types";

const TYPES: Family = Family::new(TAG_MARK);

fn key(diagram: Uuid, slot: Uuid) -> String {
    format!("{diagram}.{slot}")
}

fn about(said: &str) -> Option<(Uuid, Uuid)> {
    let (diagram, slot) = said.split_once('.')?;
    Some((Uuid::parse(diagram)?, Uuid::parse(slot)?)).filter(|(d, s)| key(*d, *s) == said)
}

pub fn is_key(said: &str) -> bool {
    about(said).is_some()
}

pub fn is_tag(store: &Store, t: Obj) -> bool {
    TYPES.key(store, t).is_some_and(|key| is_key(&key))
}

pub fn shown_among(store: &Store, diagram: Obj, slots: &[Obj]) -> Vec<Obj> {
    let Ok(d) = store.uuid(diagram) else { return Vec::new() };
    let shown = |s: &Obj| store.uuid(*s).is_ok_and(|id| TYPES.lists(store, &key(d, id), *s));
    slots.iter().copied().filter(shown).collect()
}

pub(crate) fn show(store: &mut Store, diagram: Obj, slot: Obj, on: bool) -> Result<(), Invalid> {
    let key = key(store.uuid(diagram)?, store.uuid(slot)?);
    if on { TYPES.list(store, &key, slot) } else { TYPES.unlist(store, &key, slot) }
}

pub fn by_diagram(store: &Store) -> BTreeMap<Uuid, Vec<Obj>> {
    let mut out: BTreeMap<Uuid, Vec<Obj>> = BTreeMap::new();
    for (t, key) in TYPES.tags(store) {
        let Some((diagram, slot)) = about(&key) else { continue };
        let shown = TYPES.listed(store, t).into_iter().filter(|s| store.uuid(*s) == Ok(slot));
        out.entry(diagram).or_default().extend(shown);
    }
    out
}
