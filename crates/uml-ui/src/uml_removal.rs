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

fn naming(line: &str, names: &[String]) -> String {
    fmt(line, &[("names", &names.join(", "))])
}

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
    let goals: Vec<Obj> = along.iter().copied().filter(|o| store.class_of(*o).ok() == Some(archforge_uml::USE_CASE)).collect();
    if !goals.is_empty() {
        let names: Vec<String> = goals.iter().map(|g| nesting::qualified_name(store, *g)).collect();
        let line = match one {
            true => trn("{n} use case goes with it: {names}.", "{n} use cases go with it: {names}.", count(goals.len())),
            false => trn("{n} use case goes with them: {names}.", "{n} use cases go with them: {names}.", count(goals.len())),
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

fn losing_its_default(store: &Store, taken: &Taken, v: Obj) -> Option<Obj> {
    let (p, prop) = store.container(v).ok().flatten()?;
    (prop == archforge_uml::property::DEFAULT_VALUE && !taken.gone.contains(&p)).then_some(p)
}

fn member(store: &Store, p: Obj) -> String {
    let of = store.container(p).ok().flatten().map(|(c, _)| name(store, c)).unwrap_or_default();
    format!("{of}.{}", name(store, p))
}

fn rules_going(store: &Store, taken: &Taken) -> Vec<Obj> {
    let on_its_own = |c: &Obj| match context_going(store, taken, *c) {
        None => true,
        Some(context) => hands_up(store, context) && taken.objs.contains(&context),
    };
    taken.along().filter(|o| constraints::is_constraint(store, *o)).filter(on_its_own).collect()
}

fn context_going(store: &Store, taken: &Taken, c: Obj) -> Option<Obj> {
    store.container(c).ok().flatten().map(|(context, _)| context).filter(|context| taken.gone.contains(context))
}

fn kept_back(store: &Store, taken: &Taken) -> bool {
    rules_going(store, taken).into_iter().any(|c| context_going(store, taken, c).is_some())
}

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

pub(crate) fn hands_up(store: &Store, o: Obj) -> bool {
    store.class_of(o).ok() == Some(archforge_uml::PACKAGE) && archforge_uml::commands::package_of(store, o).is_some()
}

fn called(store: &Store, o: Obj, unnamed: fn(&Store, Obj) -> String) -> String {
    Some(name(store, o)).filter(|n| !n.is_empty()).unwrap_or_else(|| unnamed(store, o))
}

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
