//! What a UML use case diagram may be of, its context (UML 2.5.1, 18; AR-992): a package, or a
//! classifier that the diagram's use cases and subjects can belong to. The one rule stands here:
//! `diagram.add` refuses what [`problem`] names, New diagram lists what [`all`] gives, and both ask the
//! same of an element's metaclass ([`takes`]) and of what holds it.
//!
//! An element is a context by its exact metaclass ([`KINDS`]), wherever the model holds it: nested
//! in a class, in a component or in a profile. The model's own elements alone are: neither the hidden
//! UML library's metaclasses nor what a template parameter owns, which are classes too.
//!
//! Creating a diagram names its context in the diagram alone. It changes neither the owner nor the
//! subjects of anything.

use std::collections::{BTreeSet, HashSet};

use archforge_mof::{ClassId, Obj, Store, TypeRef};

use crate::commands::{model, name_of, uuid_of, with_article};
use crate::{
    ACTIVITY, ASSOCIATION_CLASS, CLASS, COMPONENT, INTERACTION, INTERFACE, MODEL, PACKAGE, PROFILE, STATE_MACHINE, TEMPLATE_PARAMETER, USE_CASE,
};

/// The kinds of element a use case diagram may be of, each with its word: a package and a UML model,
/// a class, an association class, an interface and a component, a use case, and an activity, an
/// interaction and a state machine. Every other kind is none, an enumeration, a data type, a primitive
/// type and an actor among them.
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

/// What a use case diagram is of, for an agent to read: `a package, a model, …, an interaction or a
/// state machine`. The refusal, the agents' instructions and the manual say the same words.
pub fn kinds_said() -> String {
    let words: Vec<String> = KINDS.iter().map(|(_, word)| with_article(word)).collect();
    words.split_last().map(|(last, first)| format!("{} or {last}", first.join(", "))).unwrap_or_default()
}

/// Whether an element of `class` may be a use case diagram's context, as far as its metaclass says:
/// one of [`KINDS`], never one that merely specializes it, as a profile does a package.
pub fn takes(class: ClassId) -> bool {
    KINDS.iter().any(|(kind, _)| *kind == class)
}

/// Whether `o`, and with it all it holds, is none of the model's own elements to draw a diagram of:
/// UML's own `library`, and a template parameter, whose element is its template's alone.
fn shut(store: &Store, library: Option<Obj>, o: Obj) -> bool {
    library == Some(o) || store.class_of(o).is_ok_and(|c| store.universe().conforms(c, TypeRef::Class(TEMPLATE_PARAMETER)))
}

/// Whether the model holds `o` as an element of its own, with nothing [`shut`] above it. A loop of
/// holders, which only a damaged store has, ends the walk with false.
fn held(store: &Store, o: Obj) -> bool {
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

/// Whether a use case diagram may be of `o`.
pub fn is_context(store: &Store, o: Obj) -> bool {
    store.class_of(o).is_ok_and(takes) && held(store, o)
}

/// Why a use case diagram cannot be of `o`, for an agent to read: what it is and what a diagram may
/// be of instead. None when it can.
pub fn problem(store: &Store, o: Obj) -> Option<String> {
    if is_context(store, o) {
        return None;
    }
    let why = crate::profiles::library_problem(store, o).or_else(|| crate::templates::parameter_element_problem(store, o)).unwrap_or_else(|| {
        let name = Some(name_of(store, o)).filter(|n| !n.trim().is_empty()).or_else(|| uuid_of(store, o).ok()).unwrap_or_default();
        match store.class_of(o) {
            Ok(class) if !takes(class) => format!("{name} is {}", with_article(&kind_word(store, o, class))),
            _ => format!("{name} is no element of the model's own"),
        }
    });
    Some(format!("a UML use case diagram is of {} of the model; {why}", kinds_said()))
}

/// What `o`, of `class`, is in a sentence: the word refusals have for it, else its metaclass's name in
/// words of its own, `Actor` as `actor` and `UseCase` as `use case`.
fn kind_word(store: &Store, o: Obj, class: ClassId) -> String {
    let known = crate::commands::what(store, o);
    if known != "element" {
        return known.to_string();
    }
    let mut out = String::new();
    for c in store.universe().class_name(class).chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
    }
    out
}

/// Every element of the model a use case diagram may be of, in the order Models shows them: a
/// package, then the packages it holds, each with what is in it, then its profiles, then its own
/// elements, each before what it holds. What Models does not show yet, such as a component, comes
/// where its owner lists it.
pub fn all(store: &Store) -> Vec<Obj> {
    let Ok(model) = model(store) else { return Vec::new() };
    let library = crate::profiles::library(store);
    let class = |o: Obj| store.class_of(o).ok();
    // Most of a model holds nothing. Asking each element what it holds costs far more than this, as every
    // property that could hold something is looked at.
    let holders: HashSet<Obj> = store.alive().filter_map(|o| store.container(o).ok().flatten()).map(|(holder, _)| holder).collect();
    let mut out = Vec::new();
    let (mut stack, mut seen) = (vec![model], HashSet::new());
    while let Some(o) = stack.pop() {
        // A diagram holds only what draws it.
        if !store.is_alive(o) || !seen.insert(o) || shut(store, library, o) || class(o) == Some(archforge_diagram::DIAGRAM) {
            continue;
        }
        if class(o).is_some_and(takes) {
            out.push(o);
        }
        if !holders.contains(&o) {
            continue;
        }
        let mut within = store.owned_elements(o).unwrap_or_default();
        within.sort_by_key(|x| match class(*x) {
            Some(c) if c == PACKAGE || c == MODEL => 0,
            Some(c) if c == PROFILE => 1,
            _ => 2,
        });
        stack.extend(within.into_iter().rev());
    }
    out
}

/// The context `o` leads to: itself when a use case diagram may be of it, else the nearest element
/// holding it that one may be of. None for an element nothing of the model holds.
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

/// Whether `o` is a UML use case diagram, for what is said of those that go with their context.
pub fn is_use_case_diagram(store: &Store, o: Obj) -> bool {
    let of_kind = || store.get(o, archforge_diagram::diagram::KIND).is_ok_and(|v| v.as_str() == Some(crate::USE_CASE_DIAGRAM));
    store.class_of(o).ok() == Some(archforge_diagram::DIAGRAM) && of_kind()
}
