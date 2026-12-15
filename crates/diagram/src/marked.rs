//! Tags of the shared core that keep a fact about a diagram, so an older release still opens the
//! project: a diagram's type ([`crate::types`]), and what a notation shows one diagram's way. A
//! [`Family`] of them has one mark. Each tag has a key, is held by the Model, is named
//! `<mark>.<key>`, has the mark as its value and lists the elements its key holds for. Every mark
//! starts with `archforge.`, which is Archforge's own, so a person's tag is never taken for one, not
//! even one named and valued the same way, `review.<key>` with the value `review`.
//!
//! Dolt merges two branches row by row. Two rules keep such a merge opening:
//!
//! - A tag is made under an id fixed by its name, so the tag two branches each make is one row once
//!   merged, never two tags of one name. A tag found by its name and mark is used whatever its id.
//! - A tag stays once made, listing nothing or not, so no branch lists an element in a tag another
//!   branch removed. An element leaves the list as it is removed, as it leaves every list, and a
//!   diagram's own tag, one whose key is the diagram's id, is emptied as the diagram is removed.

use archforge_core::{MODEL, TAG, model, tag};
use archforge_mof::{Invalid, Obj, Store, Uuid, Value};

/// The start of every mark. A tag of any other value is no marked tag.
const RESERVED: &str = "archforge.";

/// The tags of one mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Family(&'static str);

impl Family {
    /// The family of `mark`, such as `archforge.diagram-type`, which starts with `archforge.`.
    pub const fn new(mark: &'static str) -> Family {
        Family(mark)
    }

    /// The key of the tag `t`. None for any other object, for a tag the Model does not hold, and for
    /// one that has not the mark as its value.
    pub fn key(&self, store: &Store, t: Obj) -> Option<String> {
        let (mark, name) = marked(store, t)?;
        if mark.as_str() != Some(self.0) {
            return None;
        }
        keyed(&mark, &name).map(str::to_string)
    }

    /// The tags of the family that list `element`, each with its key.
    pub fn listing(&self, store: &Store, element: Obj) -> Vec<(Obj, String)> {
        let tags = store.referring(element).filter(|(_, prop)| *prop == tag::ELEMENT);
        tags.filter_map(|(t, _)| Some((t, self.key(store, t)?))).collect()
    }

    /// The tags of the family, each with its key, in the Model's order.
    pub fn tags(&self, store: &Store) -> Vec<(Obj, String)> {
        let held = model_of(store).and_then(|m| store.list(m, model::TAG).ok()).unwrap_or_default();
        held.iter().filter_map(Value::as_ref).filter_map(|t| Some((t, self.key(store, t)?))).collect()
    }

    /// The elements the tag `t` lists, in its order.
    pub fn listed(&self, store: &Store, t: Obj) -> Vec<Obj> {
        store.list(t, tag::ELEMENT).unwrap_or_default().iter().filter_map(Value::as_ref).collect()
    }

    /// Lists `element` in the tag of `key`, made when there is none; listed there already, nothing
    /// changes.
    pub fn list(&self, store: &mut Store, key: &str, element: Obj) -> Result<(), Invalid> {
        if self.listing(store, element).iter().any(|(_, k)| k == key) {
            return Ok(());
        }
        store.transaction(|st| {
            let t = match self.tags(st).into_iter().find(|(_, k)| k == key) {
                Some((t, _)) => t,
                None => self.make(st, key)?,
            };
            st.push(t, tag::ELEMENT, Value::Ref(element)).map(|_| ())
        })
    }

    /// Takes `element` out of the tag of `key`, which stays.
    pub fn unlist(&self, store: &mut Store, key: &str, element: Obj) -> Result<(), Invalid> {
        let on: Vec<Obj> = self.listing(store, element).into_iter().filter(|(_, k)| k == key).map(|(t, _)| t).collect();
        store.transaction(|st| on.iter().try_for_each(|t| st.remove_value(*t, tag::ELEMENT, &Value::Ref(element)).map(|_| ())))
    }

    /// A new tag of `key`, held by the Model, under the id [`fixed_id`] gives its name. A live object
    /// that holds that id is no tag of `key`, as it was not found as one: it keeps the id, and the
    /// tag takes one from the store's source.
    fn make(&self, store: &mut Store, key: &str) -> Result<Obj, Invalid> {
        let m = model_of(store).ok_or_else(|| Invalid::Refused(format!("the project has no model to hold a tag marked {}", self.0)))?;
        let name = format!("{}.{key}", self.0);
        let id = fixed_id(&name);
        let t = if store.by_uuid(id).is_some() { store.create(TAG)? } else { store.create_with_uuid(TAG, id)? };
        store.set(t, tag::NAME, Value::str(&name))?;
        store.set(t, tag::VALUE, Value::str(self.0))?;
        store.push(m, model::TAG, Value::Ref(t))?;
        Ok(t)
    }
}

/// Empties every marked tag whose key is `diagram`'s id, of whatever family, as the diagram is
/// removed. The tags stay.
pub(crate) fn leave(store: &mut Store, diagram: Obj) -> Result<(), Invalid> {
    let id = store.uuid(diagram)?.to_string();
    let Some(m) = model_of(store) else { return Ok(()) };
    let of_diagram = |t: &Obj| marked(store, *t).is_some_and(|(mark, name)| keyed(&mark, &name) == Some(id.as_str()));
    let own: Vec<Obj> = store.list(m, model::TAG)?.iter().filter_map(Value::as_ref).filter(of_diagram).collect();
    for t in own {
        for element in store.list(t, tag::ELEMENT)? {
            store.remove_value(t, tag::ELEMENT, &element)?;
        }
    }
    Ok(())
}

/// The value and the name of the Model's tag `t` whose value starts with [`RESERVED`]: a mark and a
/// marked name if it is of a family.
fn marked(store: &Store, t: Obj) -> Option<(Value, Value)> {
    if store.class_of(t).ok()? != TAG || store.container(t).ok()??.1 != model::TAG {
        return None;
    }
    let mark = store.get(t, tag::VALUE).ok().filter(|v| v.as_str().is_some_and(|m| m.starts_with(RESERVED)))?;
    Some((mark, store.get(t, tag::NAME).ok()?))
}

/// The key in `name`, which starts with `mark` and a dot; none when it does not, or ends there.
fn keyed<'a>(mark: &Value, name: &'a Value) -> Option<&'a str> {
    name.as_str()?.strip_prefix(mark.as_str()?)?.strip_prefix('.').filter(|key| !key.is_empty())
}

/// The id of the tag named `name`, the same in every project, branch and build: a version 8 UUID
/// (RFC 9562, one of its own making) of two FNV-1a hashes of the name, the second going on from the
/// first. FNV-1a is fixed by its definition, so no change of the toolchain moves the id.
fn fixed_id(name: &str) -> Uuid {
    let fnv = |from: u64| name.bytes().fold(from, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3));
    let first = fnv(0xcbf2_9ce4_8422_2325);
    let second = fnv(first);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A tag's id never moves: projects hold tags made under these ids, and a branch made by an
    /// older build has to meet a newer one's in one row.
    #[test]
    fn a_name_gives_the_id_it_always_gave() {
        assert_eq!(fixed_id("archforge.diagram-type.package").to_string(), "4a536bf0-febc-82c0-baef-ccb8a6ffff11");
    }
}
