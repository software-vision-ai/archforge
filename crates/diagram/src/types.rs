use archforge_mof::{Invalid, Obj, Store, Uuid};

use crate::marked::Family;
use crate::{DIAGRAM, DiagramView, OpenProblem, ProjectView, diagram};

pub const TAG_PREFIX: &str = "archforge.diagram-type.";

pub const TAG_MARK: &str = "archforge.diagram-type";

const TYPES: Family = Family::new(TAG_MARK);

pub fn tag_key(store: &Store, t: Obj) -> Option<String> {
    TYPES.key(store, t)
}

pub fn type_of(store: &Store, diagram: Obj, types: &[&'static str]) -> Option<&'static str> {
    let keys = TYPES.listing(store, diagram);
    types.iter().copied().find(|ty| keys.iter().any(|(_, key)| key == ty)).or_else(|| types.first().copied())
}

pub fn set(store: &mut Store, diagram: Obj, key: Option<&str>) -> Result<(), Invalid> {
    let left: Vec<String> = TYPES.listing(store, diagram).into_iter().map(|(_, k)| k).filter(|k| Some(k.as_str()) != key).collect();
    store.transaction(|st| {
        for k in &left {
            TYPES.unlist(st, k, diagram)?;
        }
        key.map_or(Ok(()), |key| TYPES.list(st, key, diagram))
    })
}

pub fn open_problems(store: &Store, view: &ProjectView) -> Vec<OpenProblem> {
    let mut found: Vec<(Uuid, OpenProblem)> = Vec::new();
    for d in store.alive().filter(|o| store.class_of(*o).ok() == Some(DIAGRAM)) {
        let mut on = TYPES.listing(store, d);
        if on.len() < 2 {
            continue;
        }
        let kind = store.get(d, diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        let (Some(notation), Ok(id)) = (view.of_kind(&kind), store.uuid(d)) else { continue };
        let types = view.types(&kind);
        on.sort_by_key(|(_, key)| (types.iter().position(|ty| ty == key).unwrap_or(types.len()), key.clone()));
        let keys: Vec<&str> = on.iter().map(|(_, key)| key.as_str()).collect();
        let message = format!("the diagram has more than one type: {}", keys.join(", "));
        let objects = on.iter().map(|(t, _)| *t).collect();
        found.push((id, OpenProblem { notation: notation.name(), owner: Some(d), code: "diagram_type_conflict", objects, message }));
    }
    found.sort_by_key(|(id, _)| *id);
    found.into_iter().map(|(_, problem)| problem).collect()
}
