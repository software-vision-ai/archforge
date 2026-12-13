//! A diagram's type within its kind (AR-956): a UML structure diagram is a class, package or
//! object diagram, one kind with three types (UML Annex A, B.3.2). The kind's notation names its
//! types ([`crate::Notation::types`]), the default first; a kind may have none.
//!
//! The type is kept in the shared core's tags, so a release that knows no types still opens the
//! project: one tag per type, held by the Model and named [`TAG_PREFIX`] and the type's key
//! (`archforge.diagram-type.package`), lists the diagrams of that type. A diagram no type tag lists
//! is of its kind's default type. Each state has one form: a diagram is listed by one type tag at
//! most and never by its default's, and a type tag that lists nothing is gone. A type tag's value
//! is [`TAG_MARK`], so a tag someone else named alike is never taken for one: never listed under,
//! emptied away, or left out of a comparison.

use archforge_core::{MODEL, TAG, model, tag};
use archforge_mof::{Invalid, Obj, Store, Value};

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

/// The type of `diagram` among `types`, its kind's types with the default first: the first of them
/// a type tag lists it under, else the default. None when its kind has no types.
pub fn type_of(store: &Store, diagram: Obj, types: &[&'static str]) -> Option<&'static str> {
    let keys = listing(store, diagram);
    types.iter().copied().find(|ty| keys.iter().any(|(_, key)| key == ty)).or_else(|| types.first().copied())
}

/// Gives `diagram` the type `key`, or its kind's default with none: listed by the type tag of
/// `key` alone, made in the Model when there is none, or by no type tag. A tag it leaves listing
/// nothing goes. A diagram of that type already changes nothing. All or nothing. Gives how many
/// tags went.
pub fn set(store: &mut Store, diagram: Obj, key: Option<&str>) -> Result<usize, Invalid> {
    let on = listing(store, diagram);
    let kept = on.iter().find(|(_, k)| Some(k.as_str()) == key).map(|(t, _)| *t);
    store.transaction(|st| {
        let mut gone = 0;
        for (t, _) in on.iter().filter(|(t, _)| Some(*t) != kept) {
            st.remove_value(*t, tag::ELEMENT, &Value::Ref(diagram))?;
            if st.list(*t, tag::ELEMENT)?.is_empty() {
                gone += st.destroy(*t)?;
            }
        }
        if let (Some(key), None) = (key, kept) {
            let t = match model_tag(st, key) {
                Some(t) => t,
                None => new_tag(st, key)?,
            };
            st.push(t, tag::ELEMENT, Value::Ref(diagram))?;
        }
        Ok(gone)
    })
}

/// The Model's type tag of `key`.
fn model_tag(store: &Store, key: &str) -> Option<Obj> {
    let m = model_of(store)?;
    let tags = store.list(m, model::TAG).ok()?;
    tags.iter().filter_map(Value::as_ref).find(|t| tag_key(store, *t).as_deref() == Some(key))
}

/// A new type tag of `key`, held by the Model.
fn new_tag(store: &mut Store, key: &str) -> Result<Obj, Invalid> {
    let m = model_of(store).ok_or_else(|| Invalid::Refused("the project has no model to hold a diagram's type".into()))?;
    let t = store.create(TAG)?;
    store.set(t, tag::NAME, Value::str(&format!("{TAG_PREFIX}{key}")))?;
    store.set(t, tag::VALUE, Value::str(TAG_MARK))?;
    store.push(m, model::TAG, Value::Ref(t))?;
    Ok(t)
}

/// The project's Model.
fn model_of(store: &Store) -> Option<Obj> {
    store.alive().find(|o| store.class_of(*o).ok() == Some(MODEL))
}
