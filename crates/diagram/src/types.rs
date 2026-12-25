//! A diagram's type within its kind (AR-956): a UML structure diagram is a class, package or
//! object diagram, one kind with three types (UML Annex A, B.3.2). The kind's notation names its
//! types ([`crate::Notation::types`]), the default first; a kind may have none.
//!
//! The type is kept in marked tags of the shared core ([`crate::marked`]), so a release that knows
//! no types still opens the project: one tag per type, named [`TAG_PREFIX`] and the type's key
//! (`archforge.diagram-type.package`), lists the diagrams of that type. A diagram no type tag lists,
//! as one made without a type or by a release that knows no types, is of its kind's default type.
//!
//! Setting a type lists the diagram in that type's tag alone, the default's included, so a change
//! from a listed type is one listing gone and one added. A merge of two branches that give one
//! diagram different types is refused ([`crate::claims::LISTED`]). A diagram two tags list all the
//! same, as rows edited by hand in the database may have it, [`open_problems`] reports as the project
//! opens.

use archforge_mof::{Invalid, Obj, Store, Uuid};

use crate::marked::Family;
use crate::{DIAGRAM, DiagramView, OpenProblem, ProjectView, diagram};

/// The start of a type tag's name, the type's key after it: `archforge.diagram-type.package`.
pub const TAG_PREFIX: &str = "archforge.diagram-type.";

/// The value of every type tag, which tells it from another tag of the same name.
pub const TAG_MARK: &str = "archforge.diagram-type";

/// The type tags.
const TYPES: Family = Family::new(TAG_MARK);

/// The type's key the type tag `t` stands for: its name after [`TAG_PREFIX`]. None for any other
/// object, for a tag the Model does not hold, and for one whose value is not [`TAG_MARK`].
pub fn tag_key(store: &Store, t: Obj) -> Option<String> {
    TYPES.key(store, t)
}

/// The type of `diagram` among `types`, its kind's types with the default first: the one a type
/// tag lists it under, else the default. Listed under two or more, which no command and no merge
/// leaves, the first of them in the order of `types`, which [`open_problems`] reports. None when its
/// kind has no types.
pub fn type_of(store: &Store, diagram: Obj, types: &[&'static str]) -> Option<&'static str> {
    let keys = TYPES.listing(store, diagram);
    types.iter().copied().find(|ty| keys.iter().any(|(_, key)| key == ty)).or_else(|| types.first().copied())
}

/// Lists `diagram` in the type tag of `key` alone, made in the Model when there is none, the
/// default's included; with none, in no type tag, as a diagram is removed. A tag it leaves stays.
/// Listed as it is to be already, nothing changes. All or nothing.
pub fn set(store: &mut Store, diagram: Obj, key: Option<&str>) -> Result<(), Invalid> {
    let left: Vec<String> = TYPES.listing(store, diagram).into_iter().map(|(_, k)| k).filter(|k| Some(k.as_str()) != key).collect();
    store.transaction(|st| {
        for k in &left {
            TYPES.unlist(st, k, diagram)?;
        }
        key.map_or(Ok(()), |key| TYPES.list(st, key, diagram))
    })
}

/// Each diagram two or more type tags list, as rows edited by hand in the database may have it, as a
/// problem of its kind's notation when a project opens, `diagram_type_conflict`: the diagram, the
/// tags that list it in the order of its kind's types, and its words naming those types. In the
/// order of the diagrams' ids. It reads as [`type_of`] gives until its type is set, which mends it.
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
