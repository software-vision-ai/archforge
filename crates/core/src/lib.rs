mod generated;
pub mod lists;
pub mod skills;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use archforge_mof::{Invalid, MetaError, Metamodel, Obj, Store, Universe, Value, name_key, same_name};

pub use generated::classes::*;
pub use generated::meta::*;
pub use generated::schema::{JUNCTIONS, TABLES};
pub use generated::slabs::CoreSlabs;

pub fn name_of(store: &Store, obj: Obj) -> String {
    let Ok(class) = store.class_of(obj) else { return String::new() };
    let Some(prop) = store.universe().info(class).and_then(|i| i.name_prop) else { return String::new() };
    store.get(obj, prop).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

pub fn universe_with(others: Vec<Arc<Metamodel>>) -> Result<Arc<Universe>, MetaError> {
    let mut all = vec![metamodel()?];
    all.extend(others);
    Ok(Arc::new(Universe::new(all)?))
}

#[derive(Debug, Clone, PartialEq)]
pub enum CoreProblem {
    DuplicateTag { element: Obj, name: String, tags: [Obj; 2] },
    SelfLink(Obj),
    Roots(Vec<Obj>),
    NestedModel(Obj),
}

pub fn problems(store: &Store) -> Vec<CoreProblem> {
    let mut out = Vec::new();
    let mut tags_on: BTreeMap<(Obj, String), Obj> = BTreeMap::new();
    let mut roots = Vec::new();
    for o in store.alive() {
        let Ok(class) = store.class_of(o) else { continue };
        match store.container(o).ok().flatten() {
            None => roots.push(o),
            Some(_) if class == MODEL => out.push(CoreProblem::NestedModel(o)),
            Some(_) => {}
        }
        if class == TAG {
            let name = store.get(o, tag::NAME).ok().and_then(|v| v.as_str().map(name_key)).unwrap_or_default();
            for e in store.list(o, tag::ELEMENT).unwrap_or_default().iter().filter_map(Value::as_ref) {
                if let Some(first) = tags_on.insert((e, name.clone()), o) {
                    out.push(CoreProblem::DuplicateTag { element: e, name: name.clone(), tags: [first, o] });
                }
            }
        }
        if class == LINK {
            let (s, t) = (store.get(o, link::SOURCE).ok().and_then(|v| v.as_ref()), store.get(o, link::TARGET).ok().and_then(|v| v.as_ref()));
            if s.is_some() && s == t {
                out.push(CoreProblem::SelfLink(o));
            }
        }
    }
    let one_model = roots.len() == 1 && roots.first().and_then(|r| store.class_of(*r).ok()) == Some(MODEL);
    if !roots.is_empty() && !one_model {
        out.push(CoreProblem::Roots(roots));
    }
    out
}

pub fn tag_name_free(store: &Store, element: Obj, name: &str, except: Option<Obj>) -> bool {
    !store.referrers(element).into_iter().any(|(tag, prop)| {
        prop == tag::ELEMENT
            && Some(tag) != except
            && store.get(tag, tag::NAME).ok().and_then(|v| v.as_str().map(|n| same_name(n, name))) == Some(true)
    })
}

pub fn link(store: &mut Store, owner: Obj, kind: LinkKind, source: Obj, target: Obj, note: Option<&str>) -> Result<Obj, Invalid> {
    if source == target {
        return Err(Invalid::Refused("a link cannot go from an element to itself".into()));
    }
    for end in [source, target] {
        if store.class_of(end)? == LINK {
            return Err(Invalid::Refused("a link cannot have a link as an end".into()));
        }
    }
    store.transaction(|st| {
        let l = st.create(LINK)?;
        st.set(l, link::KIND, Value::Enum(kind.index()))?;
        st.set(l, link::SOURCE, Value::Ref(source))?;
        st.set(l, link::TARGET, Value::Ref(target))?;
        if let Some(n) = note {
            st.set(l, link::NOTE, Value::str(n))?;
        }
        st.push(owner, model::LINK, Value::Ref(l))?;
        Ok(l)
    })
}

pub fn links_of(store: &Store, obj: Obj) -> Result<Vec<Obj>, Invalid> {
    let mut links = Vec::new();
    let mut found = BTreeSet::new();
    let mut stack = vec![obj];
    let mut seen = BTreeSet::new();
    while let Some(o) = stack.pop() {
        if !seen.insert(o) {
            continue;
        }
        for (src, prop) in store.referrers(o) {
            if (prop == link::SOURCE || prop == link::TARGET || prop == skill::SUBJECT) && found.insert(src) {
                links.push(src);
                stack.push(src);
            }
        }
        stack.extend(store.owned_elements(o)?);
    }
    links.reverse();
    Ok(links)
}

pub fn destroy_with_links(store: &mut Store, obj: Obj) -> Result<usize, Invalid> {
    let links = links_of(store, obj)?;
    store.transaction(|st| {
        let mut gone = 0;
        for l in links {
            if st.is_alive(l) && l != obj && !st.contains(obj, l) {
                gone += st.destroy(l)?;
            }
        }
        gone += st.destroy(obj)?;
        Ok(gone)
    })
}
