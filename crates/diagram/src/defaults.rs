use archforge_engine::{BindingFault, CommandError, Reason};
use archforge_mof::{Invalid, Obj, PropId, Store, Value};

use crate::Routing;
use crate::commands::name_or_id;
use crate::default_diagram_binding::{DEFAULT_DIAGRAM, OWNER_ELEMENT};

pub fn bindings_of(store: &Store, owner: Obj) -> Vec<Obj> {
    referring(store, owner, OWNER_ELEMENT)
}

pub fn bindings_to(store: &Store, diagram: Obj) -> Vec<Obj> {
    referring(store, diagram, DEFAULT_DIAGRAM)
}

pub fn is_first(store: &Store, kind: &str, element: Obj) -> bool {
    let of_kind = |d: &Obj| store.get(*d, crate::diagram::KIND).ok().and_then(|v| v.as_str().map(|k| k == kind)).unwrap_or(false);
    bindings_of(store, element).is_empty() && !crate::views_of(store, element).0.iter().any(of_kind)
}

pub fn new_diagram_bound(
    store: &mut Store,
    (kind, routing): (&str, Routing),
    name: &str,
    element: Option<Obj>,
    home: Option<(Obj, PropId)>,
    binds: bool,
) -> Result<Obj, Invalid> {
    let first = element.filter(|e| binds && is_first(store, kind, *e));
    store.transaction(|st| {
        let d = crate::commands::new_diagram(st, (kind, routing), name, element, home)?;
        if let Some(owner) = first {
            let binding = st.create(crate::DEFAULT_DIAGRAM_BINDING)?;
            st.set(binding, OWNER_ELEMENT, Value::Ref(owner))?;
            st.set(binding, DEFAULT_DIAGRAM, Value::Ref(d))?;
            if let Some((container, prop)) = home {
                st.push(container, prop, Value::Ref(binding))?;
            }
        }
        Ok(d)
    })
}

pub fn replacements(store: &Store, d: Obj) -> Vec<Obj> {
    let Some(element) = store.get(d, crate::diagram::ELEMENT).ok().and_then(|v| v.as_ref()) else { return Vec::new() };
    others_of(store, element, d)
}

fn others_of(store: &Store, element: Obj, d: Obj) -> Vec<Obj> {
    let of = |o: Obj| store.get(o, crate::diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
    let kind = of(d);
    let mut found = crate::views_of(store, element).0;
    found.retain(|r| *r != d && store.is_alive(*r) && store.class_of(*r).ok() == Some(crate::DIAGRAM) && of(*r) == kind);
    found.sort();
    found.dedup();
    found
}

pub fn bindings(store: &Store) -> Vec<Obj> {
    store.alive().filter(|o| store.class_of(*o).ok() == Some(crate::DEFAULT_DIAGRAM_BINDING)).collect()
}

fn referring(store: &Store, target: Obj, prop: PropId) -> Vec<Obj> {
    store.referrers(target).into_iter().filter(|(_, p)| *p == prop).map(|(src, _)| src).collect()
}

pub fn diagram_removal_problem(store: &Store, d: Obj, key: &str, going: impl Fn(Obj) -> bool) -> Option<CommandError> {
    let of = |o: Obj, prop: PropId| store.get(o, prop).ok().and_then(|v| v.as_ref());
    let element = of(d, crate::diagram::ELEMENT);
    let named: Vec<(Obj, Obj)> =
        bindings_to(store, d).into_iter().filter_map(|b| of(b, OWNER_ELEMENT).filter(|o| !going(*o)).map(|o| (b, o))).collect();
    let (binding, owner) = named.iter().find(|(_, o)| Some(*o) != element).or(named.first()).copied()?;
    let id = |o: Obj| store.uuid(o).map(|u| u.to_string()).unwrap_or_default();
    let (package, fault) = (name_or_id(store, owner), (element != Some(owner)).then_some(BindingFault::WrongOwner));
    let own = !others_of(store, owner, d).is_empty();
    let message = match fault {
        None => format!("the diagram {} is the default diagram of {package}; choose another default diagram for it first", id(d)),
        Some(_) => format!(
            "the default-diagram binding {} of {package} names the diagram {}, which is another element's; {}",
            id(binding),
            id(d),
            if own {
                "choose a diagram of its own as its default first"
            } else {
                "it has no diagram of its own to choose; make one for it with diagram.add first, then choose that one as its default with uml.package.default.set"
            }
        ),
    };
    Some(CommandError::about(key, message).because(Reason::DefaultDiagramOf { package: package.into(), fault, own }))
}

pub fn views_removal_problem(store: &Store, elements: impl IntoIterator<Item = Obj>, key: &str, going: impl Fn(Obj) -> bool) -> Option<CommandError> {
    let diagrams = elements.into_iter().flat_map(|e| crate::views_of(store, e).0);
    diagrams.into_iter().find_map(|d| diagram_removal_problem(store, d, key, &going))
}

pub fn remove_bindings_of(store: &mut Store, elements: impl IntoIterator<Item = Obj>) -> Result<usize, Invalid> {
    let bindings: Vec<Obj> = elements.into_iter().filter(|e| store.is_alive(*e)).flat_map(|e| bindings_of(store, e)).collect();
    store.transaction(|st| {
        let mut gone = 0;
        for b in bindings {
            if st.is_alive(b) {
                gone += st.destroy(b)?;
            }
        }
        Ok(gone)
    })
}
