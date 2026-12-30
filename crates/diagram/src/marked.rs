use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use archforge_core::{MODEL, TAG, model, tag};
use archforge_mof::rows::{Cell, Rows};
use archforge_mof::schema::{Junction, Table};
use archforge_mof::{Invalid, Obj, Store, Uuid, Value};

pub type Mark = (&'static str, fn(&str) -> bool);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Family(&'static str);

impl Family {
    pub const fn new(mark: &'static str) -> Family {
        Family(mark)
    }

    pub fn key(&self, store: &Store, t: Obj) -> Option<String> {
        let (mark, name) = marked(store, t)?;
        if mark.as_str() != Some(self.0) {
            return None;
        }
        keyed(mark.as_str()?, name.as_str()?).map(str::to_string)
    }

    pub fn listing(&self, store: &Store, element: Obj) -> Vec<(Obj, String)> {
        let tags = store.referring(element).filter(|(_, prop)| *prop == tag::ELEMENT);
        tags.filter_map(|(t, _)| Some((t, self.key(store, t)?))).collect()
    }

    pub fn tags(&self, store: &Store) -> Vec<(Obj, String)> {
        let held = model_of(store).and_then(|m| store.list(m, model::TAG).ok()).unwrap_or_default();
        held.iter().filter_map(Value::as_ref).filter_map(|t| Some((t, self.key(store, t)?))).collect()
    }

    pub fn listed(&self, store: &Store, t: Obj) -> Vec<Obj> {
        store.list(t, tag::ELEMENT).unwrap_or_default().iter().filter_map(Value::as_ref).collect()
    }

    pub fn lists(&self, store: &Store, key: &str, element: Obj) -> bool {
        self.of_key(store, key).is_some_and(|t| store.listed(t, tag::ELEMENT).is_ok_and(|on| on.contains(&Value::Ref(element))))
    }

    pub fn list(&self, store: &mut Store, key: &str, element: Obj) -> Result<(), Invalid> {
        if self.lists(store, key, element) {
            return Ok(());
        }
        store.transaction(|st| {
            let t = match self.of_key(st, key) {
                Some(t) => t,
                None => self.make(st, key)?,
            };
            st.push(t, tag::ELEMENT, Value::Ref(element)).map(|_| ())
        })
    }

    pub fn unlist(&self, store: &mut Store, key: &str, element: Obj) -> Result<(), Invalid> {
        let on: Vec<Obj> = self.listing(store, element).into_iter().filter(|(_, k)| k == key).map(|(t, _)| t).collect();
        store.transaction(|st| on.iter().try_for_each(|t| st.remove_value(*t, tag::ELEMENT, &Value::Ref(element)).map(|_| ())))
    }

    fn of_key(&self, store: &Store, key: &str) -> Option<Obj> {
        let named = store.by_name(tag::NAME, &format!("{}.{key}", self.0));
        named.into_iter().find(|t| self.key(store, *t).as_deref() == Some(key))
    }

    fn make(&self, store: &mut Store, key: &str) -> Result<Obj, Invalid> {
        let m = model_of(store).ok_or_else(|| Invalid::Refused(format!("the project has no model to hold a tag marked {}", self.0)))?;
        let name = format!("{}.{key}", self.0);
        if store.by_name(tag::NAME, &name).into_iter().any(|t| marked(store, t).is_some()) {
            return Err(Invalid::Refused(format!(
                "the project has a tag named {name} with another value, so its name is taken; rename that tag first"
            )));
        }
        let id = fixed_id(&name);
        let t = if store.by_uuid(id).is_some() { store.create(TAG)? } else { store.create_with_uuid(TAG, id)? };
        store.set(t, tag::NAME, Value::str(&name))?;
        store.set(t, tag::VALUE, Value::str(self.0))?;
        store.push(m, model::TAG, Value::Ref(t))?;
        Ok(t)
    }
}

pub fn mended<'a>(rows: &'a Rows, tables: &[Table], junctions: &[Junction], marks: &[Mark]) -> Cow<'a, Rows> {
    let lists = junctions.iter().position(|j| j.class == TAG && j.prop == tag::ELEMENT);
    let Some((at, listed)) = lists.and_then(|at| Some((at, rows.junctions.get(at)?))) else { return Cow::Borrowed(rows) };
    let marked: HashSet<Uuid> =
        tables.iter().zip(&rows.tables).filter(|(t, _)| t.class == TAG).flat_map(|(t, tags)| marked_rows(t, tags, marks)).collect();
    let mut lost: HashSet<Uuid> = listed.iter().filter(|(t, ..)| marked.contains(t)).filter_map(|(_, _, e)| id_in(e)).collect();
    if lost.is_empty() {
        return Cow::Borrowed(rows);
    }
    for (t, held) in tables.iter().zip(&rows.tables) {
        let Some(id) = t.columns.iter().position(|c| c.prop.is_none()) else { continue };
        for element in held.iter().filter_map(|row| id_in(row.get(id)?)) {
            lost.remove(&element);
        }
    }
    let mut whole: Vec<_> = listed.iter().filter(|(t, ..)| marked.contains(t)).cloned().collect();
    whole.sort_by_key(|(t, place, _)| (*t, *place));
    let read = whole.clone();
    let mut seen = HashSet::new();
    whole.retain(|(t, _, e)| id_in(e).is_none_or(|e| !lost.contains(&e) && seen.insert((*t, e))));
    let mut next: HashMap<Uuid, u32> = HashMap::new();
    for (t, place, _) in &mut whole {
        let free = next.entry(*t).or_default();
        *place = *free;
        *free = free.saturating_add(1);
    }
    if whole == read {
        return Cow::Borrowed(rows);
    }
    let mut kept = rows.clone();
    if let Some(listed) = kept.junctions.get_mut(at) {
        listed.retain(|(t, ..)| !marked.contains(t));
        listed.append(&mut whole);
    }
    Cow::Owned(kept)
}

fn marked_rows(t: &Table, tags: &[Vec<Cell>], marks: &[Mark]) -> impl Iterator<Item = Uuid> {
    let column = |prop| t.columns.iter().position(|c| c.prop == prop);
    let (id, name, value) = (column(None), column(Some(tag::NAME)), column(Some(tag::VALUE)));
    tags.iter().filter_map(move |row| {
        let text = |at: Option<usize>| match row.get(at?)? {
            Cell::Text(t) => Some(&**t),
            _ => None,
        };
        let (mark, is_key) = marks.iter().find(|(m, _)| text(value) == Some(*m))?;
        keyed(mark, text(name)?).filter(|key| is_key(key))?;
        id_in(row.get(id?)?)
    })
}

fn id_in(cell: &Cell) -> Option<Uuid> {
    match cell {
        Cell::Id(u) => Some(*u),
        _ => None,
    }
}

fn marked(store: &Store, t: Obj) -> Option<(Value, Value)> {
    if store.class_of(t).ok()? != TAG || store.container(t).ok()??.1 != model::TAG {
        return None;
    }
    Some((store.get(t, tag::VALUE).ok()?, store.get(t, tag::NAME).ok()?))
}

fn keyed<'a>(mark: &str, name: &'a str) -> Option<&'a str> {
    name.strip_prefix(mark)?.strip_prefix('.').filter(|key| !key.is_empty())
}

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

fn model_of(store: &Store) -> Option<Obj> {
    store.alive().find(|o| store.class_of(*o).ok() == Some(MODEL))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_gives_the_id_it_always_gave() {
        assert_eq!(fixed_id("archforge.diagram-type.package").to_string(), "4a536bf0-febc-82c0-baef-ccb8a6ffff11");
    }
}
