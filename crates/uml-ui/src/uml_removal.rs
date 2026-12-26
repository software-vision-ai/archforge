//! What UML says of a removal, before it in the delete dialog and after it in the toast. All of it
//! words what the removal took and what it left ([`Taken`]), which the shell reads from the removal
//! itself; nothing here works out what would go, so a kind of element that a removal takes along later
//! needs only its sentence here (AR-992).

use std::collections::BTreeSet;

use archforge_mof::{Obj, Store};
use archforge_shell_api::explorer::{self, Taken};
use archforge_shell_api::i18n::{fmt, tr, trn};
use archforge_shell_api::notation_ui::{NotationUi, Removal, diagram_called};
use archforge_uml::constraints::{self, Dropped};
use archforge_uml::{applications, contexts, generalization_sets as sets, links, nesting, objects, profiles};

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

fn count(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// `line`, a sentence with the names of what it counts, with them in it.
fn naming(line: &str, names: &[String]) -> String {
    fmt(line, &[("names", &names.join(", "))])
}

/// What goes with the elements removed, a sentence for each kind of thing there is, none counting what
/// was removed itself: the relationships of every kind (AR-843); the slots of the objects that go
/// (AR-969) and the links at them (AR-964), and the values that name them on what stays, by their slots,
/// `rex.owner` (AR-955); the attributes that stay and lose their default, `Order.status`, as it names a
/// literal that goes (AR-138); the classifiers nested in one that goes, at any depth, by the names they
/// read by, `Order::Priority` (AR-132); the constraints of a package that hands up all else it holds; the
/// diagrams that belong to what goes, by what the Diagrams list calls each, one with no name too
/// (AR-992); and the stereotype applications, `«Entity» on Order` (AR-135), an element without a name by
/// its kind as the notations of `uis` name it.
pub(crate) fn consequences(uis: &[&'static dyn NotationUi], store: &Store, taken: &Taken) -> Vec<String> {
    let one = taken.one();
    let along: Vec<Obj> = taken.along().collect();
    let mut said = Vec::new();
    let relationships = count(along.iter().filter(|o| archforge_uml::commands::is_a_relationship(store, **o)).count());
    if relationships > 0 {
        said.push(match one {
            true => trn("{n} relationship goes with it.", "{n} relationships go with it.", relationships),
            false => trn("{n} relationship goes with them.", "{n} relationships go with them.", relationships),
        });
    }
    let slots = count(along.iter().filter(|o| objects::object_of(store, **o).is_some_and(|object| taken.gone.contains(&object))).count());
    if slots > 0 {
        said.push(match one {
            true => trn("{n} slot goes with it.", "{n} slots go with it.", slots),
            false => trn("{n} slot goes with them.", "{n} slots go with them.", slots),
        });
    }
    let links = count(along.iter().filter(|o| links::is_link(store, **o)).count());
    if links > 0 {
        said.push(match one {
            true => trn("{n} link goes with it.", "{n} links go with it.", links),
            false => trn("{n} link goes with them.", "{n} links go with them.", links),
        });
    }
    let values = objects::slots_losing_values(store, &taken.gone);
    if !values.is_empty() {
        // Each on its own, so slots that read alike carry no ids, which mean nothing to a person.
        let text = |s: Obj| objects::slot_names(store, &[s].into(), &BTreeSet::default()).into_values();
        let mut names: Vec<String> = values.iter().flat_map(|(s, _)| text(*s)).collect();
        names.sort();
        let n = count(values.iter().map(|(_, n)| n).sum());
        let line = match one {
            true => trn("{n} value goes with it: {names}.", "{n} values go with it: {names}.", n),
            false => trn("{n} value goes with them: {names}.", "{n} values go with them: {names}.", n),
        };
        said.push(naming(&line, &names));
    }
    let mut defaults: Vec<String> = along.iter().filter_map(|v| losing_its_default(store, taken, *v)).map(|p| member(store, p)).collect();
    if !defaults.is_empty() {
        defaults.sort();
        let n = count(defaults.len());
        let line = match one {
            true => trn("{n} default value goes with it: {names}.", "{n} default values go with it: {names}.", n),
            false => trn("{n} default value goes with them: {names}.", "{n} default values go with them: {names}.", n),
        };
        said.push(naming(&line, &defaults));
    }
    let nested: Vec<Obj> = along.iter().copied().filter(|o| nesting::is_nested(store, *o)).collect();
    if !nested.is_empty() {
        let names: Vec<String> = nested.iter().map(|c| nesting::qualified_name(store, *c)).collect();
        let line = match one {
            true => trn("{n} nested classifier goes with it: {names}.", "{n} nested classifiers go with it: {names}.", count(nested.len())),
            false => trn("{n} nested classifier goes with them: {names}.", "{n} nested classifiers go with them: {names}.", count(nested.len())),
        };
        said.push(naming(&line, &names));
    }
    if kept_back(store, taken) {
        said.extend(rules_said(store, taken));
    }
    let diagrams = |of_use_cases: bool| {
        let are = along.iter().filter(|o| store.class_of(**o).ok() == Some(archforge_diagram::DIAGRAM));
        let mut names: Vec<String> =
            are.filter(|d| contexts::is_use_case_diagram(store, **d) == of_use_cases).map(|d| diagram_called(&name(store, *d))).collect();
        names.sort();
        names
    };
    let (structure, use_cases) = (diagrams(false), diagrams(true));
    if !structure.is_empty() {
        let n = count(structure.len());
        let line = match one {
            true => trn("{n} UML structure diagram goes with it: {names}.", "{n} UML structure diagrams go with it: {names}.", n),
            false => trn("{n} UML structure diagram goes with them: {names}.", "{n} UML structure diagrams go with them: {names}.", n),
        };
        said.push(naming(&line, &structure));
    }
    if !use_cases.is_empty() {
        let n = count(use_cases.len());
        let line = match one {
            true => trn("{n} use case diagram goes with it: {names}.", "{n} use case diagrams go with it: {names}.", n),
            false => trn("{n} use case diagram goes with them: {names}.", "{n} use case diagrams go with them: {names}.", n),
        };
        said.push(naming(&line, &use_cases));
    }
    let application = |i: &Obj| {
        let on = crate::uml_profiles::element_text(uis, &profiles::named(store, profiles::element_of(store, *i)?));
        let stereotype = name(store, applications::stereotype_of(store, *i)?);
        Some(fmt(&tr("«{stereotype}» on {elements}"), &[("stereotype", &stereotype), ("elements", &on)]))
    };
    let applications: Vec<String> = along.iter().filter_map(application).collect();
    if !applications.is_empty() {
        let n = count(applications.len());
        let line = match one {
            true => trn("{n} stereotype application goes with it: {names}.", "{n} stereotype applications go with it: {names}.", n),
            false => trn("{n} stereotype application goes with them: {names}.", "{n} stereotype applications go with them: {names}.", n),
        };
        said.push(naming(&line, &applications));
    }
    said
}

/// The attribute that stays and loses the default `v`, which goes.
fn losing_its_default(store: &Store, taken: &Taken, v: Obj) -> Option<Obj> {
    let (p, prop) = store.container(v).ok().flatten()?;
    (prop == archforge_uml::property::DEFAULT_VALUE && !taken.gone.contains(&p)).then_some(p)
}

/// The attribute `p` after what it belongs to, `Order.status`.
fn member(store: &Store, p: Obj) -> String {
    let of = store.container(p).ok().flatten().map(|(c, _)| name(store, c)).unwrap_or_default();
    format!("{of}.{}", name(store, p))
}

/// The constraints that go though nothing says yet that they do: those left with nothing to constrain,
/// and those of a package removed that hands up all else it holds.
fn rules_going(store: &Store, taken: &Taken) -> Vec<Obj> {
    let on_its_own = |c: &Obj| match context_going(store, taken, *c) {
        None => true,
        Some(context) => hands_up(store, context) && taken.objs.contains(&context),
    };
    taken.along().filter(|o| constraints::is_constraint(store, *o)).filter(on_its_own).collect()
}

/// What holds the constraint `c`, when that goes.
fn context_going(store: &Store, taken: &Taken, c: Obj) -> Option<Obj> {
    store.container(c).ok().flatten().map(|(context, _)| context).filter(|context| taken.gone.contains(context))
}

/// Whether a package that hands up what it holds keeps constraints of its own back, which go with it:
/// a reason to ask, as nothing on the package's card or row shows them.
fn kept_back(store: &Store, taken: &Taken) -> bool {
    rules_going(store, taken).into_iter().any(|c| context_going(store, taken, c).is_some())
}

/// The constraints of [`rules_going`] as the dialog names them; none where there is none.
fn rules_said(store: &Store, taken: &Taken) -> Option<String> {
    let names: Vec<String> = rules_going(store, taken).into_iter().map(|c| called(store, c, constraints::braces)).collect();
    let n = count(names.len());
    let line = match taken.one() {
        _ if names.is_empty() => return None,
        true => trn("{n} constraint goes with it: {names}.", "{n} constraints go with it: {names}.", n),
        false => trn("{n} constraint goes with them: {names}.", "{n} constraints go with them: {names}.", n),
    };
    Some(naming(&line, &names))
}

/// Whether the package `o` hands what it holds to the package around it when it is removed; one with
/// none around it takes it along.
pub(crate) fn hands_up(store: &Store, o: Obj) -> bool {
    store.class_of(o).ok() == Some(archforge_uml::PACKAGE) && archforge_uml::commands::package_of(store, o).is_some()
}

/// What `o` is called: its name, or, without one, what `unnamed` writes for it.
fn called(store: &Store, o: Obj, unnamed: fn(&Store, Obj) -> String) -> String {
    Some(name(store, o)).filter(|n| !n.is_empty()).unwrap_or_else(|| unnamed(store, o))
}

/// What else is said of the removal: the generalization sets left with no member, which go with their
/// last one (AR-129), and what it does to the constraints that name what goes (AR-133), both said in the
/// toast after it and, where the dialog asks for another reason, there too; and the diagrams it hands
/// up, a sentence for each package that takes some (AR-677).
pub(crate) fn before_removal(store: &Store, taken: &Taken) -> Removal {
    let one = taken.one();
    let mut along = Vec::new();
    let emptied: Vec<Obj> = taken.beside(store).filter(|o| sets::is_set(store, *o)).collect();
    let went: Vec<String> = emptied.iter().map(|s| called(store, *s, sets::braces)).collect();
    if !went.is_empty() {
        let line = match one {
            true => trn("{n} generalization set goes with it: {names}.", "{n} generalization sets go with it: {names}.", count(went.len())),
            false => trn("{n} generalization set goes with them: {names}.", "{n} generalization sets go with them: {names}.", count(went.len())),
        };
        along.push(naming(&line, &went));
    }
    if !kept_back(store, taken) {
        along.extend(rules_said(store, taken));
    }
    Removal { went, along, after: crate::uml_constraints::dropped_text(store, &dropped(store, taken)), handed_up: diagrams_handed_up(store, taken) }
}

/// The constraints the removal changes though what they are kept in stays: each that goes, left with
/// nothing to constrain, and each that loses an element, with what it keeps.
fn dropped(store: &Store, taken: &Taken) -> Vec<Dropped> {
    let going: BTreeSet<Obj> = taken.beside(store).filter(|o| constraints::is_constraint(store, *o)).collect();
    let changed = |c: Obj| {
        let elements = constraints::constrained(store, c);
        let loses = !taken.gone.contains(&c) && elements.iter().any(|e| taken.gone.contains(e));
        (loses || going.contains(&c))
            .then(|| Dropped { constraint: c, remaining: elements.into_iter().filter(|e| !taken.gone.contains(e)).collect() })
    };
    store.alive().filter(|c| constraints::is_constraint(store, *c)).filter_map(changed).collect()
}

/// The diagrams the removal hands up, a sentence for each package that takes some, in the order they
/// were handed over (AR-677): `2 diagrams move to Commerce.` A package is called as it is where the
/// question says what else moves ([`explorer::called`]).
fn diagrams_handed_up(store: &Store, taken: &Taken) -> Vec<String> {
    let mut to: Vec<(Obj, usize)> = Vec::new();
    for (_, taker) in &taken.diagrams {
        match to.iter_mut().find(|(t, _)| t == taker) {
            Some((_, n)) => *n += 1,
            None => to.push((*taker, 1)),
        }
    }
    let called = explorer::called(&[&crate::uml_ui::UmlUi], store, taken);
    let said = |(taker, n): (Obj, usize)| {
        let line = trn("{n} diagram moves to {parent}.", "{n} diagrams move to {parent}.", count(n));
        fmt(&line, &[("parent", called.get(&taker).map_or("", String::as_str))])
    };
    to.into_iter().map(said).collect()
}
