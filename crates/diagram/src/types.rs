//! A diagram's type within its kind (AR-956): a UML structure diagram is a class, package or
//! object diagram, one kind with three types (UML Annex A, B.3.2). The kind's notation names its
//! types ([`crate::Notation::types`]), the default first; a kind may have none.
//!
//! The type is kept in the shared core's tags, so a release that knows no types still opens the
//! project: one tag per type, held by the Model and named [`TAG_PREFIX`] and the type's key
//! (`archforge.diagram-type.package`), lists the diagrams of that type. A diagram no type tag lists,
//! as one made without a type or by a release that knows no types, is of its kind's default type. A
//! type tag's value is [`TAG_MARK`], so a tag someone else named alike is never taken for one:
//! never listed under or left out of a comparison.
//!
//! The rules keep a merge of two branches, row by row as Dolt merges, from losing a type change
//! unseen:
//!
//! - Setting a type lists the diagram in that type's tag alone, the default's included, so a change
//!   from a listed type is one listing gone and one added. Two branches changing one diagram's type
//!   apart merge into a diagram two tags list, which [`open_problems`] reports as the project opens.
//! - A type tag stays once made, listing nothing or not: a diagram leaves its tag as its type
//!   changes and as it is removed, and that is all, so no branch lists a diagram in a tag another
//!   branch removed.
//! - A type tag is made under an id fixed by its key ([`set`]), so the tag two branches each make
//!   is one row once merged, never two tags of one name, which no project opens with. A tag found
//!   by its name and mark is used whatever its id, as one an earlier build made.

use archforge_core::{MODEL, TAG, model, tag};
use archforge_mof::{Invalid, Obj, Store, Uuid, Value};

use crate::{DIAGRAM, DiagramView, OpenProblem, ProjectView, diagram};

/// The start of a type tag's name, the type's key after it: `archforge.diagram-type.package`.
pub const TAG_PREFIX: &str = "archforge.diagram-type.";

/// The value of every type tag, which tells it from another tag of the same name.
pub const TAG_MARK: &str = "archforge.diagram-type";

/// The type's key the type tag `t` stands for: its name after [`TAG_PREFIX`]. None for any other
/// object, for a tag the Model does not hold, and for one whose value is not [`TAG_MARK`].
pub fn tag_key(store: &Store, t: Obj) -> Option<String> {
    if store.class_of(t).ok()? != TAG || store.container(t).ok()??.1 != model::TAG {
        return None;
    }
    if store.get(t, tag::VALUE).ok()?.as_str()? != TAG_MARK {
        return None;
    }
    let name = store.get(t, tag::NAME).ok()?;
    name.as_str()?.strip_prefix(TAG_PREFIX).filter(|key| !key.is_empty()).map(str::to_string)
}

/// The type tags that list `diagram`, with their keys.
fn listing(store: &Store, diagram: Obj) -> Vec<(Obj, String)> {
    store.referrers(diagram).into_iter().filter(|(_, prop)| *prop == tag::ELEMENT).filter_map(|(t, _)| Some((t, tag_key(store, t)?))).collect()
}

/// The type of `diagram` among `types`, its kind's types with the default first: the one a type
/// tag lists it under, else the default. Listed under two or more, as a merge of two type changes
/// leaves it, the first of them in the order of `types`, which [`open_problems`] reports. None when
/// its kind has no types.
pub fn type_of(store: &Store, diagram: Obj, types: &[&'static str]) -> Option<&'static str> {
    let keys = listing(store, diagram);
    types.iter().copied().find(|ty| keys.iter().any(|(_, key)| key == ty)).or_else(|| types.first().copied())
}

/// Lists `diagram` in the type tag of `key` alone, made in the Model when there is none, the
/// default's included; with none, in no type tag, as a diagram is removed. A tag it leaves stays.
/// Listed as it is to be already, nothing changes. All or nothing.
pub fn set(store: &mut Store, diagram: Obj, key: Option<&str>) -> Result<(), Invalid> {
    let on = listing(store, diagram);
    let kept = on.iter().find(|(_, k)| Some(k.as_str()) == key).map(|(t, _)| *t);
    store.transaction(|st| {
        for (t, _) in on.iter().filter(|(t, _)| Some(*t) != kept) {
            st.remove_value(*t, tag::ELEMENT, &Value::Ref(diagram))?;
        }
        if let (Some(key), None) = (key, kept) {
            let t = match model_tag(st, key) {
                Some(t) => t,
                None => new_tag(st, key)?,
            };
            st.push(t, tag::ELEMENT, Value::Ref(diagram))?;
        }
        Ok(())
    })
}

/// Each diagram two or more type tags list, as a merge of two type changes leaves it, as a problem
/// of its kind's notation when a project opens, `diagram_type_conflict`: the diagram, the tags
/// that list it in the order of its kind's types, and its words naming those types. In the order of
/// the diagrams' ids. It reads as [`type_of`] gives until its type is set, which mends it.
pub fn open_problems(store: &Store, view: &ProjectView) -> Vec<OpenProblem> {
    let mut found: Vec<(Uuid, OpenProblem)> = Vec::new();
    for d in store.alive().filter(|o| store.class_of(*o).ok() == Some(DIAGRAM)) {
        let mut on = listing(store, d);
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

/// The Model's type tag of `key`.
fn model_tag(store: &Store, key: &str) -> Option<Obj> {
    let m = model_of(store)?;
    let tags = store.list(m, model::TAG).ok()?;
    tags.iter().filter_map(Value::as_ref).find(|t| tag_key(store, *t).as_deref() == Some(key))
}

/// A new type tag of `key`, held by the Model, under the id [`tag_id`] gives. A live object that
/// holds that id is no tag of `key`, as it was not found as one: it keeps the id, and the tag takes
/// one from the store's source.
fn new_tag(store: &mut Store, key: &str) -> Result<Obj, Invalid> {
    let m = model_of(store).ok_or_else(|| Invalid::Refused("the project has no model to hold a diagram's type".into()))?;
    let id = tag_id(key);
    let t = if store.by_uuid(id).is_some() { store.create(TAG)? } else { store.create_with_uuid(TAG, id)? };
    store.set(t, tag::NAME, Value::str(&format!("{TAG_PREFIX}{key}")))?;
    store.set(t, tag::VALUE, Value::str(TAG_MARK))?;
    store.push(m, model::TAG, Value::Ref(t))?;
    Ok(t)
}

/// The id of the type tag of `key`, the same in every project, branch and build: a version 8 UUID
/// (RFC 9562, one of its own making) of two FNV-1a hashes of the tag's name, the second going on
/// from the first. FNV-1a is fixed by its definition, so no change of the toolchain moves the id.
fn tag_id(key: &str) -> Uuid {
    let fnv = |from: u64, bytes: &[u8]| bytes.iter().fold(from, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3));
    let name = format!("{TAG_PREFIX}{key}");
    let first = fnv(0xcbf2_9ce4_8422_2325, name.as_bytes());
    let second = fnv(first, name.as_bytes());
    let mut b = [0u8; 16];
    b[..8].copy_from_slice(&first.to_be_bytes());
    b[8..].copy_from_slice(&second.to_be_bytes());
    b[6] = (b[6] & 0x0f) | 0x80;
    b[8] = (b[8] & 0x3f) | 0x80;
    Uuid(b)
}

/// The project's Model.
fn model_of(store: &Store) -> Option<Obj> {
    store.alive().find(|o| store.class_of(*o).ok() == Some(MODEL))
}
