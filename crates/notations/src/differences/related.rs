use std::collections::BTreeSet;

use archforge_mof::{Invalid, Obj, Store, Uuid, Value};

use super::{ClassifyError, link_of};

pub(super) fn connected_to(id: Uuid, sides: [(&'static str, &Store); 2]) -> Result<Vec<Uuid>, ClassifyError> {
    let (mut seen, mut all) = (BTreeSet::new(), Vec::new());
    for (side, store) in sides {
        let Some(obj) = store.by_uuid(id) else { continue };
        let found = on_side(store, obj).map_err(|e| ClassifyError::Unreadable { side, why: e.to_string() })?;
        all.extend(found.into_iter().filter(|other| seen.insert(*other)));
    }
    Ok(all)
}

fn on_side(store: &Store, root: Obj) -> Result<Vec<Uuid>, Invalid> {
    let inside = within(store, root)?;
    let mut linked: BTreeSet<Obj> = store.container(root)?.map(|(owner, _)| owner).into_iter().collect();
    for obj in &inside {
        linked.extend(store.referrers(*obj).into_iter().map(|(from, _)| from));
        linked.extend(refers_to(store, *obj)?);
    }
    let linked: BTreeSet<Obj> = linked.into_iter().map(|obj| link_of(store, obj).unwrap_or(obj)).collect();
    Ok(linked.difference(&inside).filter_map(|obj| store.uuid(*obj).ok()).collect())
}

fn within(store: &Store, root: Obj) -> Result<BTreeSet<Obj>, Invalid> {
    let (mut inside, mut todo) = (BTreeSet::from([root]), vec![root]);
    while let Some(obj) = todo.pop() {
        for child in store.owned_elements(obj)? {
            if inside.insert(child) {
                todo.push(child);
            }
        }
    }
    Ok(inside)
}

fn refers_to(store: &Store, obj: Obj) -> Result<Vec<Obj>, Invalid> {
    let class = store.class_of(obj)?;
    let universe = store.universe();
    let info = universe.info(class).ok_or_else(|| Invalid::Internal(format!("there is no class {}", class.0)))?;
    let mut targets = Vec::new();
    for id in &info.stored {
        let Some(prop) = universe.prop(*id) else { continue };
        let values = if prop.is_many() { store.list(obj, *id)? } else { vec![store.get(obj, *id)?] };
        targets.extend(values.iter().filter_map(Value::as_ref));
    }
    Ok(targets)
}
