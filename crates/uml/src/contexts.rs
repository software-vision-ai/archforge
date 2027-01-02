use std::collections::{BTreeSet, HashSet};

use archforge_diagram::Notation;
use archforge_mof::{ClassId, Obj, Store, TypeRef};

use crate::commands::{model, name_of, uuid_of, with_article};
use crate::{
    ACTIVITY, ASSOCIATION_CLASS, CLASS, COMPONENT, INTERACTION, INTERFACE, MODEL, PACKAGE, STATE_MACHINE, TEMPLATE_PARAMETER, USE_CASE, UmlNotation,
};

pub const KINDS: [(ClassId, &str); 10] = [
    (PACKAGE, "package"),
    (MODEL, "model"),
    (CLASS, "class"),
    (ASSOCIATION_CLASS, "association class"),
    (INTERFACE, "interface"),
    (COMPONENT, "component"),
    (USE_CASE, "use case"),
    (ACTIVITY, "activity"),
    (INTERACTION, "interaction"),
    (STATE_MACHINE, "state machine"),
];

pub fn kinds_said() -> String {
    let words: Vec<String> = KINDS.iter().map(|(_, word)| with_article(word)).collect();
    words.split_last().map(|(last, first)| format!("{} or {last}", first.join(", "))).unwrap_or_default()
}

pub fn takes(class: ClassId) -> bool {
    KINDS.iter().any(|(kind, _)| *kind == class)
}

fn shut(store: &Store, library: Option<Obj>, o: Obj) -> bool {
    library == Some(o) || store.class_of(o).is_ok_and(|c| store.universe().conforms(c, TypeRef::Class(TEMPLATE_PARAMETER)))
}

pub(crate) fn held(store: &Store, o: Obj) -> bool {
    let Ok(model) = model(store) else { return false };
    let library = crate::profiles::library(store);
    let (mut at, mut seen) = (o, BTreeSet::new());
    while store.is_alive(at) && seen.insert(at) && !shut(store, library, at) {
        match store.container(at).ok().flatten() {
            Some((holder, _)) if holder == model => return true,
            Some((holder, _)) => at = holder,
            None => return false,
        }
    }
    false
}

pub fn is_context(store: &Store, o: Obj) -> bool {
    store.class_of(o).is_ok_and(takes) && held(store, o)
}

pub fn problem(store: &Store, o: Obj) -> Option<String> {
    if is_context(store, o) {
        return None;
    }
    let why = crate::profiles::library_problem(store, o).or_else(|| crate::templates::parameter_element_problem(store, o)).unwrap_or_else(|| {
        let name = Some(name_of(store, o)).filter(|n| !n.trim().is_empty()).or_else(|| uuid_of(store, o).ok()).unwrap_or_default();
        match store.class_of(o) {
            Ok(class) if !takes(class) => format!("{name} is {}", with_article(&kind_word(store, o))),
            _ => format!("{name} is no element of the model's own"),
        }
    });
    Some(format!("a UML use case diagram is of {} of the model; {why}", kinds_said()))
}

pub(crate) fn kind_word(store: &Store, o: Obj) -> String {
    match (crate::commands::what(store, o), store.class_of(o)) {
        ("element", Ok(class)) => archforge_diagram::class_words(store, class),
        (known, _) => known.to_string(),
    }
}

pub fn all(store: &Store) -> Vec<Obj> {
    let Ok(model) = model(store) else { return Vec::new() };
    let library = crate::profiles::library(store);
    let class = |o: Obj| store.class_of(o).ok();
    let holders: HashSet<Obj> = store.alive().filter_map(|o| store.container(o).ok().flatten()).map(|(holder, _)| holder).collect();
    let mut out = Vec::new();
    let (mut stack, mut seen) = (vec![model], HashSet::new());
    while let Some(o) = stack.pop() {
        if !store.is_alive(o) || !seen.insert(o) || shut(store, library, o) || class(o) == Some(archforge_diagram::DIAGRAM) {
            continue;
        }
        if class(o).is_some_and(takes) {
            out.push(o);
        }
        if !holders.contains(&o) {
            continue;
        }
        stack.extend(crate::order::in_models(store, o).into_iter().rev());
    }
    out
}

pub fn is_system(store: &Store, diagram: Obj, o: Obj) -> bool {
    crate::figures::is_boundary(store, o, diagram) && UmlNotation.may_show(store, diagram, o)
}

pub fn systems(store: &Store, diagram: Obj) -> Vec<Obj> {
    if !is_use_case_diagram(store, diagram) {
        return Vec::new();
    }
    all_systems(store)
}

pub fn all_systems(store: &Store) -> Vec<Obj> {
    all(store).into_iter().filter(|o| crate::figures::boundary_word(store, *o).is_some()).collect()
}

pub fn nearest(store: &Store, o: Obj) -> Option<Obj> {
    let (mut at, mut seen) = (o, BTreeSet::new());
    while seen.insert(at) {
        if is_context(store, at) {
            return Some(at);
        }
        at = store.container(at).ok().flatten()?.0;
    }
    None
}

pub fn is_use_case_diagram(store: &Store, o: Obj) -> bool {
    let of_kind = || store.get(o, archforge_diagram::diagram::KIND).is_ok_and(|v| v.as_str() == Some(crate::USE_CASE_DIAGRAM));
    store.class_of(o).ok() == Some(archforge_diagram::DIAGRAM) && of_kind()
}
