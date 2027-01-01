use std::collections::BTreeSet;

use archforge_diagram::{DiagramView, ProjectView};
use archforge_engine::{CommandError, CommandSpec, Ctx, Facts, InUse, Named, Params, Reason, Used, always};
use archforge_mof::digest::Digest;
use archforge_mof::{ClassId, Obj, Store, Value};
use serde_json::{Value as Json, json};

use crate::commands::{check_name, fail, name_of, refuse, set_name, short, text, uuid_of};
use crate::{
    ASSOCIATION, CLASS, COMPONENT, DATA_TYPE, ENUMERATION, EXTENSION, EXTENSION_END, GENERALIZATION, INSTANCE_SPECIFICATION, INTERFACE, OPERATION,
    PACKAGE, PROFILE, PROFILE_APPLICATION, PROPERTY, STEREOTYPE, class, extension, extension_end, instance_specification, package,
    profile_application, property, slot, typed_element,
};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

pub const UML_URI: &str = "http://www.omg.org/spec/UML/20161101";

pub const METACLASSES: [(&str, ClassId); 9] = [
    ("Class", CLASS),
    ("Interface", INTERFACE),
    ("Enumeration", ENUMERATION),
    ("DataType", DATA_TYPE),
    ("Property", PROPERTY),
    ("Operation", OPERATION),
    ("Association", ASSOCIATION),
    ("Generalization", GENERALIZATION),
    ("Package", PACKAGE),
];

pub const NOT_EXTENDABLE: [&str; 8] = ["Activity", "Actor", "Artifact", "Component", "Interaction", "Node", "StateMachine", "UseCase"];

pub const BASE: &str = "base_";

pub const APPLICATION_LINK: archforge_core::LinkKind = archforge_core::LinkKind::Trace;

pub const MAX_STEREOTYPES: usize = 256;
const MAX_NAMED: usize = 2;
const MAX_DEPTH: usize = 256;

pub const NO_PROFILES: &str = "There is no profile yet.";
pub const NO_STEREOTYPES: &str = "There is no stereotype yet.";

fn one(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

fn refs(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

fn is<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj, class: ClassId) -> bool {
    store.is_alive(o) && store.class_of(o).ok() == Some(class)
}

pub fn is_profile(store: &Store, o: Obj) -> bool {
    is(store, o, PROFILE)
}

pub fn is_stereotype<S: crate::reads::Reads + ?Sized>(store: &S, o: Obj) -> bool {
    is(store, o, STEREOTYPE)
}

pub fn library(store: &Store) -> Option<Obj> {
    let m = crate::commands::model(store).ok()?;
    refs(store, m, archforge_core::model::MEMBER).into_iter().find(|o| {
        is(store, *o, crate::MODEL) && store.get(*o, package::URI).ok().and_then(|v| v.as_str().map(str::to_string)).as_deref() == Some(UML_URI)
    })
}

pub fn in_library(store: &Store, o: Obj) -> bool {
    library(store).is_some_and(|l| l == o || store.contains(l, o))
}

fn ensure_library(store: &mut Store) -> Result<Obj, CommandError> {
    if let Some(l) = library(store) {
        return Ok(l);
    }
    let m = crate::commands::model(store)?;
    let step = Digest::of("uml library").with(&store.uuid(m).map_err(fail)?.0);
    let l = store.create_once(crate::MODEL, step).map_err(fail)?;
    store.set(l, package::URI, Value::str(UML_URI)).map_err(fail)?;
    store.push(m, archforge_core::model::MEMBER, Value::Ref(l)).map_err(fail)?;
    Ok(l)
}

pub fn is_metaclass(store: &Store, o: Obj) -> bool {
    is(store, o, CLASS) && store.container(o).ok().flatten().is_some_and(|(l, _)| Some(l) == library(store))
}

pub fn metaclass(store: &Store, name: &str) -> Option<Obj> {
    let l = library(store)?;
    refs(store, l, package::PACKAGED_ELEMENT).into_iter().find(|c| is(store, *c, CLASS) && name_of(store, *c) == name)
}

pub fn metaclass_kind(name: &str) -> Option<ClassId> {
    METACLASSES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

fn ensure_metaclass(store: &mut Store, name: &str) -> Result<Obj, CommandError> {
    if let Some(m) = metaclass(store, name) {
        return Ok(m);
    }
    let l = ensure_library(store)?;
    let step = Digest::of("uml metaclass").with(&store.uuid(l).map_err(fail)?.0).with(name.as_bytes());
    let c = store.create_once(CLASS, step).map_err(fail)?;
    set_name(store, c, name)?;
    store.push(l, package::PACKAGED_ELEMENT, Value::Ref(c)).map_err(fail)?;
    Ok(c)
}

pub fn metaclass_problem(name: &str) -> Option<String> {
    if metaclass_kind(name).is_some() {
        return None;
    }
    let offered: Vec<&str> = METACLASSES.iter().map(|(n, _)| *n).collect();
    let what = if NOT_EXTENDABLE.contains(&name) {
        format!("{name} is a UML metaclass stereotypes cannot extend yet")
    } else {
        format!("{:?} is not a metaclass a stereotype can extend", short(name))
    };
    Some(format!("{what}; a stereotype extends {}", offered.join(", ")))
}

fn metaclass_refusal(key: &str, name: &str) -> Option<CommandError> {
    let not_yet = NOT_EXTENDABLE.contains(&name);
    let reason = if not_yet { Reason::MetaclassNotExtendable { name: name.to_string() } } else { Reason::NotAMetaclass { name: short(name) } };
    metaclass_problem(name).map(|why| refuse(key, why).because(reason))
}

pub fn library_problem(store: &Store, o: Obj) -> Option<String> {
    if library(store) == Some(o) {
        return Some("it is the UML library, which holds the metaclasses stereotypes extend and is never changed".into());
    }
    is_metaclass(store, o).then(|| {
        format!(
            "{} is the UML metaclass {}, kept in the UML library, which is never changed",
            uuid_of(store, o).unwrap_or_default(),
            name_of(store, o)
        )
    })
}

pub fn library_refusal(store: &Store, key: &str, o: Obj) -> Option<CommandError> {
    let metaclass = (library(store) != Some(o)).then(|| name_of(store, o));
    library_problem(store, o).map(|why| refuse(key, why).because(Reason::UmlOwn { metaclass }))
}

pub fn profiles(store: &Store, package: Obj) -> Vec<Obj> {
    refs(store, package, package::PACKAGED_ELEMENT).into_iter().filter(|o| is_profile(store, *o)).collect()
}

pub fn profiles_within(store: &Store, package: Obj) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut stack = vec![package];
    let mut seen = BTreeSet::new();
    while let Some(p) = stack.pop() {
        if !seen.insert(p) {
            continue;
        }
        out.extend(profiles(store, p));
        stack.extend(crate::commands::subpackages(store, p));
    }
    out
}

pub fn all_profiles(store: &Store) -> Vec<Obj> {
    crate::commands::all_packages(store).into_iter().flat_map(|p| profiles(store, p)).collect()
}

pub fn package_of(store: &Store, profile: Obj) -> Option<Obj> {
    store.container(profile).ok().flatten().map(|(p, _)| p).filter(|p| is(store, *p, PACKAGE))
}

pub fn stereotypes(store: &Store, profile: Obj) -> Vec<Obj> {
    refs(store, profile, package::PACKAGED_ELEMENT).into_iter().filter(|o| is_stereotype(store, *o)).collect()
}

pub fn profile_of(store: &Store, stereotype: Obj) -> Option<Obj> {
    store.container(stereotype).ok().flatten().map(|(p, _)| p).filter(|p| is_profile(store, *p))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extension {
    pub extension: Obj,
    pub base: Obj,
    pub end: Option<Obj>,
    pub metaclass: Obj,
}

pub fn is_base(store: &Store, p: Obj) -> bool {
    is(store, p, PROPERTY) && one(store, p, property::ASSOCIATION).is_some_and(|a| is(store, a, EXTENSION))
}

pub fn extensions(store: &Store, stereotype: Obj) -> Vec<Extension> {
    refs(store, stereotype, class::OWNED_ATTRIBUTE)
        .into_iter()
        .filter(|p| is_base(store, *p))
        .filter_map(|base| {
            let ext = one(store, base, property::ASSOCIATION)?;
            let metaclass = one(store, base, typed_element::TYPE)?;
            Some(Extension { extension: ext, base, end: one(store, ext, extension::OWNED_END), metaclass })
        })
        .collect()
}

pub fn extended(store: &Store, stereotype: Obj) -> Vec<String> {
    extensions(store, stereotype).into_iter().map(|e| name_of(store, e.metaclass)).collect()
}

pub fn properties(store: &Store, stereotype: Obj) -> Vec<Obj> {
    crate::members::attributes(store, stereotype)
}

pub fn extension_ends(store: &Store, ext: Obj) -> Option<(Obj, Obj)> {
    if !is(store, ext, EXTENSION) {
        return None;
    }
    let end = one(store, ext, extension::OWNED_END)?;
    let stereotype = one(store, end, extension_end::TYPE)?;
    let base = refs(store, stereotype, class::OWNED_ATTRIBUTE).into_iter().find(|p| one(store, *p, property::ASSOCIATION) == Some(ext))?;
    Some((stereotype, one(store, base, typed_element::TYPE)?))
}

pub fn metaclasses_of(store: &Store, profile: Obj) -> Vec<Obj> {
    let mut out = Vec::new();
    for m in stereotypes(store, profile).into_iter().flat_map(|s| extensions(store, s)).map(|e| e.metaclass) {
        if !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

fn no_profile() -> CommandError {
    refuse("stereotype", "it is in no profile").because(Reason::InNoProfile)
}

fn extend(store: &mut Store, stereotype: Obj, name: &str) -> Result<(), CommandError> {
    let profile = profile_of(store, stereotype).ok_or_else(no_profile)?;
    let metaclass = ensure_metaclass(store, name)?;
    let ext = store.create(EXTENSION).map_err(fail)?;
    store.push(profile, package::PACKAGED_ELEMENT, Value::Ref(ext)).map_err(fail)?;
    let base = store.create(PROPERTY).map_err(fail)?;
    set_name(store, base, &format!("{BASE}{name}"))?;
    store.set(base, typed_element::TYPE, Value::Ref(metaclass)).map_err(fail)?;
    store.push(stereotype, class::OWNED_ATTRIBUTE, Value::Ref(base)).map_err(fail)?;
    store.set(base, property::ASSOCIATION, Value::Ref(ext)).map_err(fail)?;
    let end = store.create(EXTENSION_END).map_err(fail)?;
    set_name(store, end, &format!("extension_{}", name_of(store, stereotype)))?;
    store.set(end, extension_end::TYPE, Value::Ref(stereotype)).map_err(fail)?;
    store.set(end, property::AGGREGATION, Value::Enum(2)).map_err(fail)?;
    store.set(ext, extension::OWNED_END, Value::Ref(end)).map_err(fail)?;
    if one(store, end, property::ASSOCIATION) != Some(ext) {
        store.set(end, property::ASSOCIATION, Value::Ref(ext)).map_err(fail)?;
    }
    for e in [base, end] {
        if !refs(store, ext, crate::association::MEMBER_END).contains(&e) {
            store.push(ext, crate::association::MEMBER_END, Value::Ref(e)).map_err(fail)?;
        }
    }
    crate::members::set_multiplicity(store, end, "0..1", "extends")
}

fn unextend(store: &mut Store, e: Extension) -> Result<(), CommandError> {
    let profile = store.container(e.extension).ok().flatten().map(|(p, _)| p);
    archforge_diagram::remove_views_of(store, e.extension).map_err(fail)?;
    store.destroy(e.extension).map_err(fail)?;
    if store.is_alive(e.base) {
        store.destroy(e.base).map_err(fail)?;
    }
    if let Some(profile) = profile.filter(|p| is_profile(store, *p)) {
        drop_unused_cards(store, profile, None)?;
    }
    Ok(())
}

fn drop_unused_cards(store: &mut Store, profile: Obj, leaving: Option<Obj>) -> Result<(), CommandError> {
    let used: BTreeSet<Obj> =
        stereotypes(store, profile).into_iter().filter(|s| Some(*s) != leaving).flat_map(|s| extensions(store, s)).map(|e| e.metaclass).collect();
    for d in diagrams_of(store, profile) {
        let nodes: Vec<Obj> = store
            .alive()
            .filter(|n| archforge_diagram::diagram_of(store, *n) == Some(d))
            .filter(|n| {
                store
                    .get(*n, archforge_diagram::node::ELEMENT)
                    .ok()
                    .and_then(|v| v.as_ref())
                    .is_some_and(|e| is_metaclass(store, e) && !used.contains(&e))
            })
            .collect();
        for n in nodes {
            if store.is_alive(n) {
                archforge_diagram::destroy_node_with_edges(store, n).map_err(fail)?;
            }
        }
    }
    Ok(())
}

pub fn diagrams_of(store: &Store, element: Obj) -> Vec<Obj> {
    store
        .alive()
        .filter(|d| store.class_of(*d).ok() == Some(archforge_diagram::DIAGRAM))
        .filter(|d| store.get(*d, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref()) == Some(element))
        .collect()
}

fn nodes_on(store: &Store, d: Obj, element: Obj) -> Vec<Obj> {
    archforge_diagram::views_of(store, element).2.into_iter().filter(|n| archforge_diagram::diagram_of(store, *n) == Some(d)).collect()
}

pub fn applied(store: &Store, package: Obj) -> Vec<(Obj, Obj)> {
    refs(store, package, package::PROFILE_APPLICATION)
        .into_iter()
        .filter_map(|a| Some((a, one(store, a, profile_application::APPLIED_PROFILE)?)))
        .filter(|(_, p)| is_profile(store, *p))
        .collect()
}

pub fn applying(store: &Store, profile: Obj) -> Vec<Obj> {
    crate::commands::all_packages(store).into_iter().filter(|p| applied(store, *p).iter().any(|(_, a)| *a == profile)).collect()
}

pub fn home_of(store: &Store, element: Obj) -> Option<Obj> {
    let mut at = element;
    for _ in 0..MAX_DEPTH {
        if is(store, at, PACKAGE) {
            return Some(at);
        }
        at = store.container(at).ok().flatten()?.0;
    }
    None
}

fn scopes(store: &Store, element: Obj) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut at = home_of(store, element);
    while let Some(p) = at.filter(|p| out.len() < MAX_DEPTH && !out.contains(p)) {
        out.push(p);
        at = crate::commands::package_of(store, p);
    }
    out
}

pub fn in_scope(store: &Store, profile: Obj, element: Obj) -> bool {
    scopes(store, element).into_iter().any(|p| applied(store, p).iter().any(|(_, a)| *a == profile))
}

pub fn available(store: &Store, element: Obj) -> Vec<Obj> {
    let mut out = Vec::new();
    for p in scopes(store, element) {
        for (_, profile) in applied(store, p) {
            for s in stereotypes(store, profile) {
                if !out.contains(&s) {
                    out.push(s);
                }
            }
        }
    }
    out
}

pub fn is_kind<S: crate::reads::Reads + ?Sized>(store: &S, element: Obj, kind: ClassId) -> bool {
    if kind == INSTANCE_SPECIFICATION {
        return crate::objects::is_object(store, element);
    }
    store.class_of(element).is_ok_and(|class| store.universe().conforms(class, archforge_mof::TypeRef::Class(kind)))
}

pub fn extends_kind(store: &Store, metaclass: Obj, element: Obj) -> bool {
    metaclass_kind(&name_of(store, metaclass)).is_some_and(|kind| extendable_as(store, element, kind))
}

pub fn metaclass_name(store: &Store, element: Obj) -> &'static str {
    METACLASSES.iter().find(|(_, k)| extendable_as(store, element, *k)).map_or("", |(n, _)| n)
}

fn extendable_as(store: &Store, element: Obj, kind: ClassId) -> bool {
    store.class_of(element).ok() != Some(COMPONENT) && is_kind(store, element, kind)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Application {
    pub instance: Obj,
    pub element: Option<Obj>,
}

pub fn element_of(store: &Store, instance: Obj) -> Option<Obj> {
    store
        .referrers(instance)
        .into_iter()
        .filter(|(_, prop)| *prop == archforge_core::link::SOURCE)
        .find_map(|(l, _)| one(store, l, archforge_core::link::TARGET))
}

pub fn applications_of(store: &Store, stereotype: Obj) -> Vec<Application> {
    if !is_stereotype(store, stereotype) {
        return Vec::new();
    }
    store
        .referrers(stereotype)
        .into_iter()
        .filter(|(o, prop)| *prop == instance_specification::CLASSIFIER && crate::applications::sits_as_application(store, *o))
        .map(|(instance, _)| Application { instance, element: element_of(store, instance) })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Uses {
    pub by: Vec<(Obj, Vec<Obj>, usize)>,
}

impl Uses {
    pub fn total(&self) -> usize {
        self.by.iter().map(|(_, e, loose)| e.len().saturating_add(*loose)).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.total() == 0
    }

    pub fn elements(&self) -> Vec<Obj> {
        let mut out: Vec<Obj> = Vec::new();
        for (_, es, _) in &self.by {
            for e in es {
                if !out.contains(e) {
                    out.push(*e);
                }
            }
        }
        out
    }

    fn merge(&mut self, other: Uses) {
        for (s, es, loose) in other.by {
            match self.by.iter_mut().find(|(x, _, _)| *x == s) {
                Some((_, mine, l)) => {
                    mine.extend(es);
                    *l = l.saturating_add(loose);
                }
                None => self.by.push((s, es, loose)),
            }
        }
    }

    fn add(&mut self, stereotype: Obj, a: Application) {
        let at = match self.by.iter().position(|(s, _, _)| *s == stereotype) {
            Some(i) => i,
            None => {
                self.by.push((stereotype, Vec::new(), 0));
                self.by.len() - 1
            }
        };
        if let Some((_, es, loose)) = self.by.get_mut(at) {
            match a.element {
                Some(e) => es.push(e),
                None => *loose = loose.saturating_add(1),
            }
        }
    }
}

fn uses_where(store: &Store, stereotypes: &[Obj], keep: impl Fn(&Application) -> bool) -> Uses {
    let mut uses = Uses::default();
    for s in stereotypes {
        for a in applications_of(store, *s).into_iter().filter(|a| keep(a)) {
            uses.add(*s, a);
        }
    }
    uses
}

pub fn applications_on(store: &Store, objs: &[Obj]) -> Vec<Obj> {
    let profiles = all_profiles(store);
    let mut out = Vec::new();
    for s in profiles.into_iter().flat_map(|p| stereotypes(store, p)) {
        for a in applications_of(store, s) {
            if a.element.is_some_and(|e| objs.iter().any(|o| *o == e || store.contains(*o, e))) && !out.contains(&a.instance) {
                out.push(a.instance);
            }
        }
    }
    out
}

pub fn stereotype_uses(store: &Store, stereotype: Obj) -> Uses {
    uses_where(store, &[stereotype], |_| true)
}

pub fn profile_uses(store: &Store, profile: Obj) -> Uses {
    uses_where(store, &stereotypes(store, profile), |_| true)
}

pub fn unapply_uses(store: &Store, package: Obj, profile: Obj) -> Uses {
    stranded(store, package, profile, |_| false)
}

fn stranded(store: &Store, package: Obj, profile: Obj, goes: impl Fn(Obj) -> bool) -> Uses {
    let applies = |p: Obj| p != package && !goes(p) && applied(store, p).iter().any(|(_, x)| *x == profile);
    uses_where(store, &stereotypes(store, profile), |a| {
        a.element.is_some_and(|e| {
            let around = scopes(store, e);
            !goes(e) && around.contains(&package) && !around.iter().any(|p| applies(*p))
        })
    })
}

fn leaning(store: &Store, moved: Obj) -> Vec<(Obj, Obj, Application)> {
    let mut out = Vec::new();
    for profile in all_profiles(store) {
        for s in stereotypes(store, profile) {
            for a in applications_of(store, s) {
                let Some(e) = a.element.filter(|e| *e == moved || store.contains(moved, *e)) else { continue };
                if !in_scope(store, profile, e) {
                    continue;
                }
                let mut inside = scopes(store, e).into_iter().take_while(|p| *p == moved || store.contains(moved, *p));
                if !inside.any(|p| applied(store, p).iter().any(|(_, x)| *x == profile)) {
                    out.push((profile, s, a));
                }
            }
        }
    }
    out
}

fn reached(store: &Store, to: Obj) -> std::collections::BTreeSet<Obj> {
    std::iter::once(to).chain(scopes(store, to)).flat_map(|p| applied(store, p)).map(|(_, profile)| profile).collect()
}

pub fn leans_on(store: &Store, moved: Obj) -> std::collections::BTreeSet<Obj> {
    leaning(store, moved).into_iter().map(|(profile, _, _)| profile).collect()
}

pub fn reaches(store: &Store, to: Obj, profiles: &std::collections::BTreeSet<Obj>) -> bool {
    profiles.is_empty() || profiles.is_subset(&reached(store, to))
}

pub fn moving_uses(store: &Store, moved: Obj, to: Obj) -> Uses {
    let (mut uses, reached) = (Uses::default(), reached(store, to));
    for (_, s, a) in leaning(store, moved).into_iter().filter(|(profile, _, _)| !reached.contains(profile)) {
        uses.add(s, a);
    }
    uses
}

fn goes_with<'a>(store: &'a Store, package: Obj, going: &'a [Obj]) -> impl Fn(Obj) -> bool + 'a {
    let hands_up = |g: Obj| store.class_of(g).ok() == Some(PACKAGE) && crate::commands::package_of(store, g).is_some();
    let named: std::collections::BTreeSet<Obj> = std::iter::once(package).chain(going.iter().copied()).collect();
    let takes: std::collections::BTreeSet<Obj> = named.iter().copied().filter(|g| !hands_up(*g)).collect();
    move |e| {
        let (mut at, mut seen) = (e, std::collections::BTreeSet::new());
        let mut up = std::iter::from_fn(|| {
            let (c, _) = store.container(at).ok().flatten().filter(|(c, _)| seen.insert(*c))?;
            at = c;
            Some(c)
        });
        named.contains(&e) || up.any(|c| takes.contains(&c))
    }
}

pub fn removal_uses(store: &Store, package: Obj, going: &[Obj]) -> Uses {
    let goes = goes_with(store, package, going);
    let mut uses = Uses::default();
    for (_, profile) in applied(store, package) {
        uses.merge(stranded(store, package, profile, &goes));
    }
    uses
}

fn uses_left(store: &Store, stereotypes: &[Obj], goes: impl Fn(Obj) -> bool) -> Uses {
    uses_where(store, stereotypes, |a| a.element.is_none_or(|e| !goes(e)))
}

fn held_uses(store: &Store, package: Obj, profile: Obj, going: &[Obj]) -> Uses {
    uses_left(store, &stereotypes(store, profile), goes_with(store, package, going))
}

pub fn extension_uses(store: &Store, stereotype: Obj, metaclass: Obj) -> Uses {
    let others: Vec<Obj> = extensions(store, stereotype).into_iter().map(|e| e.metaclass).filter(|m| *m != metaclass).collect();
    uses_where(store, &[stereotype], |a| {
        a.element.is_some_and(|e| extends_kind(store, metaclass, e) && !others.iter().any(|m| extends_kind(store, *m, e)))
    })
}

pub fn values_set(store: &Store, p: Obj) -> usize {
    values_left(store, p, |_| false)
}

fn values_left(store: &Store, p: Obj, goes: impl Fn(Obj) -> bool) -> usize {
    let application =
        |s: Obj| store.container(s).ok().flatten().map(|(instance, _)| instance).filter(|i| crate::applications::is_application(store, *i));
    store
        .referrers(p)
        .into_iter()
        .filter(|(s, prop)| *prop == slot::DEFINING_FEATURE && is(store, *s, crate::SLOT))
        .filter_map(|(s, _)| application(s))
        .filter(|instance| element_of(store, *instance).is_none_or(|e| !goes(e)))
        .count()
}

pub fn named(store: &Store, e: Obj) -> Named {
    let name = name_of(store, e);
    if name.is_empty() { Named::Unnamed { kind: crate::commands::what(store, e) } } else { Named::Name(name) }
}

pub fn uses_named(store: &Store, uses: &Uses) -> Vec<(String, Vec<Named>, usize)> {
    let same = |a: &Named, b: &Named| match (a, b) {
        (Named::Name(a), Named::Name(b)) => archforge_mof::same_name(a, b),
        (Named::Unnamed { kind: a }, Named::Unnamed { kind: b }) => a == b,
        _ => false,
    };
    let told = |(s, es, loose): &(Obj, Vec<Obj>, usize)| {
        let names: Vec<Named> = es.iter().take(MAX_NAMED.saturating_add(1)).map(|e| named(store, *e)).collect();
        let alike = matches!(names.as_slice(), [a, b] if same(a, b));
        let told = *loose == 0 && names.len() <= MAX_NAMED && !alike;
        (name_of(store, *s), if told { names } else { Vec::new() }, es.len().saturating_add(*loose))
    };
    uses.by.iter().map(told).collect()
}

pub fn named_text(named: &Named) -> String {
    match named {
        Named::Name(name) => name.clone(),
        Named::Unnamed { kind } => crate::commands::with_article(kind),
    }
}

pub fn uses_text(store: &Store, uses: &Uses) -> String {
    let said = |(s, names, n): (String, Vec<Named>, usize)| match n {
        _ if !names.is_empty() => format!("«{s}» on {}", names.iter().map(named_text).collect::<Vec<_>>().join(" and ")),
        1 => format!("«{s}» on 1 element"),
        n => format!("«{s}» on {n} elements"),
    };
    uses_named(store, uses).into_iter().map(said).collect::<Vec<_>>().join(", ")
}

fn in_use(store: &Store, key: &str, what: Used, uses: &Uses) -> CommandError {
    let said = match &what {
        Used::Element(name) => format!("{name} is in use"),
        Used::Moved(stereotype) => format!("«{stereotype}» is in use"),
        Used::ProfileIn { profile, package } => format!("{profile} is in use in {package}"),
        Used::Extension { stereotype, metaclass } => format!("«{stereotype}» on {metaclass} is in use"),
        Used::HeldProfile { package, profile } => format!("{package} holds the profile {profile}, which is in use"),
        Used::AppliedProfiles { package } => format!("{package} applies the profiles its elements use"),
        Used::MovedAway(name) => format!("moving {name} there takes stereotypes out of the packages that apply their profiles"),
    };
    let then = if matches!(what, Used::MovedAway(_)) { "; apply the profile there first" } else { ". Remove those first." };
    let reason = Reason::InUse(Box::new(InUse { what, uses: uses_named(store, uses) }));
    refuse(key, format!("{said}: {}{then}", uses_text(store, uses))).because(reason)
}

pub fn stranding(store: &Store, key: &str, moved: Obj, uses: &Uses) -> CommandError {
    in_use(store, key, Used::MovedAway(name_of(store, moved)), uses)
}

pub fn removal_problem(store: &Store, o: Obj) -> Option<CommandError> {
    removal_problem_with(store, o, &crate::commands::going_along(store, &[o]))
}

pub fn removal_problem_with(store: &Store, o: Obj, going: &[Obj]) -> Option<CommandError> {
    if let Some(refused) = library_refusal(store, "ids", o) {
        return Some(refused);
    }
    let uses = match store.class_of(o).ok()? {
        c if c == PROFILE => uses_left(store, &stereotypes(store, o), goes_with(store, o, going)),
        c if c == STEREOTYPE => uses_left(store, &[o], goes_with(store, o, going)),
        c if c == PACKAGE => {
            if crate::commands::package_of(store, o).is_none() {
                for profile in profiles_within(store, o) {
                    let uses = held_uses(store, o, profile, going);
                    if !uses.is_empty() {
                        let held = Used::HeldProfile { package: name_of(store, o), profile: name_of(store, profile) };
                        return Some(in_use(store, "ids", held, &uses));
                    }
                }
            }
            let uses = removal_uses(store, o, going);
            if uses.is_empty() {
                return None;
            }
            return Some(in_use(store, "ids", Used::AppliedProfiles { package: name_of(store, o) }, &uses));
        }
        c if c == PROPERTY => {
            if is_base(store, o) {
                let name = name_of(store, o);
                let said = format!("{name} is a stereotype's extension end; drop the metaclass from what the stereotype extends instead");
                return Some(refuse("ids", said).because(Reason::ExtensionEnd { name }));
            }
            let n = values_left(store, o, goes_with(store, o, going));
            if n == 0 {
                return None;
            }
            let on = if n == 1 { "1 element".to_string() } else { format!("{n} elements") };
            let name = name_of(store, o);
            let said = format!("the values of {name} are set on {on}; remove those first");
            return Some(refuse("ids", said).because(Reason::ValuesSet { name, elements: n }));
        }
        _ => return None,
    };
    (!uses.is_empty()).then(|| in_use(store, "ids", Used::Element(name_of(store, o)), &uses))
}

pub fn before_profile_removal(store: &mut Store, profile: Obj) -> Result<(), CommandError> {
    for p in applying(store, profile) {
        for (a, x) in applied(store, p) {
            if x == profile {
                store.destroy(a).map_err(fail)?;
            }
        }
    }
    Ok(())
}

pub fn before_stereotype_removal(store: &mut Store, stereotype: Obj) -> Result<(), CommandError> {
    let profile = profile_of(store, stereotype);
    if let Some(p) = profile {
        drop_unused_cards(store, p, Some(stereotype))?;
    }
    for e in extensions(store, stereotype) {
        archforge_diagram::remove_views_of(store, e.extension).map_err(fail)?;
        store.destroy(e.extension).map_err(fail)?;
    }
    Ok(())
}

fn element(store: &Store, p: &Params, key: &str, class: ClassId, what: &str) -> Result<Obj, CommandError> {
    crate::commands::id_of(store, p, key, class, what)
}

fn package_param(store: &mut Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    if text(p, key).is_empty() { crate::commands::ensure_root(store) } else { element(store, p, key, PACKAGE, "a package") }
}

fn metaclass_names(p: &Params, key: &str) -> Result<Option<Vec<String>>, CommandError> {
    let Some(v) = p.get(key) else { return Ok(None) };
    let names = || refuse(key, "a list of metaclass names").because(Reason::NamesExpected { kind: "metaclass" });
    let items = v.as_array().ok_or_else(names)?;
    if items.len() > METACLASSES.len() {
        let most = Reason::TooMany { kind: "metaclass", max: METACLASSES.len() };
        return Err(refuse(key, format!("at most {} metaclasses", METACLASSES.len())).because(most));
    }
    let mut out: Vec<String> = Vec::new();
    for item in items {
        let name = item.as_str().ok_or_else(names)?;
        if let Some(refused) = metaclass_refusal(key, name) {
            return Err(refused);
        }
        if out.iter().any(|n| n == name) {
            let twice = Reason::NamedTwice { kind: "metaclass", name: name.to_string() };
            return Err(refuse(key, format!("{name} is named twice")).because(twice));
        }
        out.push(name.to_string());
    }
    Ok(Some(out))
}

fn check_stereotype_name(store: &Store, profile: Obj, name: &str, except: Option<Obj>) -> Result<(), CommandError> {
    check_name(store, Some(profile), STEREOTYPE, name, except)
}

fn profile_add(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = package_param(ctx.doc, p, "package")?;
    let name = text(p, "name");
    check_name(ctx.doc, Some(pkg), PROFILE, name, None)?;
    let profile = ctx.doc.create(PROFILE).map_err(fail)?;
    set_name(ctx.doc, profile, name)?;
    ctx.doc.push(pkg, package::PACKAGED_ELEMENT, Value::Ref(profile)).map_err(fail)?;
    ctx.view.selection = vec![profile];
    Ok(json!({ "id": uuid_of(ctx.doc, profile)? }))
}

fn profile_rename(ctx: &mut C<'_>, p: &Params) -> R {
    let profile = element(ctx.doc, p, "profile", PROFILE, "a profile")?;
    let name = text(p, "name");
    check_name(ctx.doc, package_of(ctx.doc, profile), PROFILE, name, Some(profile))?;
    set_name(ctx.doc, profile, name)?;
    Ok(json!({ "id": uuid_of(ctx.doc, profile)? }))
}

fn full(store: &Store, profile: Obj) -> Option<CommandError> {
    let most = Reason::TooMany { kind: "stereotype", max: MAX_STEREOTYPES };
    (stereotypes(store, profile).len() >= MAX_STEREOTYPES)
        .then(|| refuse("profile", format!("a profile holds at most {MAX_STEREOTYPES} stereotypes")).because(most))
}

fn stereotype_add(ctx: &mut C<'_>, p: &Params) -> R {
    let profile = element(ctx.doc, p, "profile", PROFILE, "a profile")?;
    let name = text(p, "name");
    check_stereotype_name(ctx.doc, profile, name, None)?;
    if let Some(refused) = full(ctx.doc, profile) {
        return Err(refused);
    }
    let extends = metaclass_names(p, "extends")?.unwrap_or_default();
    let s = ctx.doc.create(STEREOTYPE).map_err(fail)?;
    set_name(ctx.doc, s, name)?;
    ctx.doc.push(profile, package::PACKAGED_ELEMENT, Value::Ref(s)).map_err(fail)?;
    for m in &extends {
        extend(ctx.doc, s, m)?;
    }
    ctx.view.selection = vec![s];
    Ok(json!({ "id": uuid_of(ctx.doc, s)? }))
}

fn stereotype_set(ctx: &mut C<'_>, p: &Params) -> R {
    let s = element(ctx.doc, p, "stereotype", STEREOTYPE, "a stereotype")?;
    let from = profile_of(ctx.doc, s).ok_or_else(no_profile)?;
    let to = match p.str("profile") {
        Some(_) => element(ctx.doc, p, "profile", PROFILE, "a profile")?,
        None => from,
    };
    let name = p.str("name").map_or_else(|| name_of(ctx.doc, s), str::to_string);
    check_stereotype_name(ctx.doc, to, &name, Some(s))?;
    let wanted = metaclass_names(p, "extends")?;
    if to != from {
        let uses = stereotype_uses(ctx.doc, s);
        if !uses.is_empty() {
            return Err(in_use(ctx.doc, "profile", Used::Moved(name_of(ctx.doc, s)), &uses));
        }
        if let Some(refused) = full(ctx.doc, to) {
            return Err(refused);
        }
    }
    let had = extensions(ctx.doc, s);
    let dropped: Vec<Extension> = match &wanted {
        Some(names) => had.iter().copied().filter(|e| !names.contains(&name_of(ctx.doc, e.metaclass))).collect(),
        None => Vec::new(),
    };
    for e in &dropped {
        let uses = extension_uses(ctx.doc, s, e.metaclass);
        if !uses.is_empty() {
            let dropped = Used::Extension { stereotype: name_of(ctx.doc, s), metaclass: name_of(ctx.doc, e.metaclass) };
            return Err(in_use(ctx.doc, "extends", dropped, &uses));
        }
    }
    set_name(ctx.doc, s, &name)?;
    for e in had.iter().filter_map(|e| e.end) {
        set_name(ctx.doc, e, &format!("extension_{name}"))?;
    }
    if to != from {
        let exts = extensions(ctx.doc, s);
        ctx.doc.remove_value(from, package::PACKAGED_ELEMENT, &Value::Ref(s)).map_err(fail)?;
        ctx.doc.push(to, package::PACKAGED_ELEMENT, Value::Ref(s)).map_err(fail)?;
        for e in exts {
            ctx.doc.remove_value(from, package::PACKAGED_ELEMENT, &Value::Ref(e.extension)).map_err(fail)?;
            ctx.doc.push(to, package::PACKAGED_ELEMENT, Value::Ref(e.extension)).map_err(fail)?;
        }
        for d in diagrams_of(ctx.doc, from) {
            for n in nodes_on(ctx.doc, d, s) {
                archforge_diagram::destroy_node_with_edges(ctx.doc, n).map_err(fail)?;
            }
        }
        drop_unused_cards(ctx.doc, from, None)?;
    }
    for e in dropped {
        unextend(ctx.doc, e)?;
    }
    if let Some(names) = wanted {
        let now = extended(ctx.doc, s);
        for n in names.iter().filter(|n| !now.contains(n)) {
            extend(ctx.doc, s, n)?;
        }
    }
    ctx.view.selection = vec![s];
    Ok(json!({ "id": uuid_of(ctx.doc, s)? }))
}

fn profile_apply(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = element(ctx.doc, p, "package", PACKAGE, "a package")?;
    let profile = element(ctx.doc, p, "profile", PROFILE, "a profile")?;
    if applied(ctx.doc, pkg).iter().any(|(_, x)| *x == profile) {
        let (package, profile) = (name_of(ctx.doc, pkg), name_of(ctx.doc, profile));
        let applied = Reason::ProfileApplied { package: package.as_str().into(), profile: profile.as_str().into() };
        return Err(refuse("profile", format!("{package} applies {profile} already")).because(applied));
    }
    let a = ctx.doc.create(PROFILE_APPLICATION).map_err(fail)?;
    ctx.doc.set(a, profile_application::APPLIED_PROFILE, Value::Ref(profile)).map_err(fail)?;
    ctx.doc.push(pkg, package::PROFILE_APPLICATION, Value::Ref(a)).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, a)? }))
}

fn profile_unapply(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = element(ctx.doc, p, "package", PACKAGE, "a package")?;
    let profile = element(ctx.doc, p, "profile", PROFILE, "a profile")?;
    let Some((a, _)) = applied(ctx.doc, pkg).into_iter().find(|(_, x)| *x == profile) else {
        let (package, profile) = (name_of(ctx.doc, pkg), name_of(ctx.doc, profile));
        let not_applied = Reason::ProfileNotApplied { package: package.as_str().into(), profile: profile.as_str().into() };
        return Err(refuse("profile", format!("{package} does not apply {profile}")).because(not_applied));
    };
    let uses = unapply_uses(ctx.doc, pkg, profile);
    if !uses.is_empty() {
        let unapplied = Used::ProfileIn { profile: name_of(ctx.doc, profile), package: name_of(ctx.doc, pkg) };
        return Err(in_use(ctx.doc, "profile", unapplied, &uses));
    }
    ctx.doc.destroy(a).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, pkg)? }))
}

fn uses_json(store: &Store, uses: &Uses) -> Json {
    let items: Vec<Json> = uses
        .by
        .iter()
        .map(|(s, es, loose)| {
            let elements: Vec<Json> =
                es.iter().map(|e| json!({ "id": uuid_of(store, *e).unwrap_or_default(), "name": name_of(store, *e) })).collect();
            json!({ "stereotype": uuid_of(store, *s).unwrap_or_default(), "name": name_of(store, *s), "elements": elements, "unplaced": loose })
        })
        .collect();
    json!({ "total": uses.total(), "uses": items })
}

fn stereotype_json(store: &Store, s: Obj) -> Json {
    let props: Vec<Json> = properties(store, s)
        .into_iter()
        .map(|a| json!({ "id": uuid_of(store, a).unwrap_or_default(), "name": name_of(store, a), "text": crate::figures::attribute_text(store, a) }))
        .collect();
    json!({
        "id": uuid_of(store, s).unwrap_or_default(), "name": name_of(store, s),
        "profile": profile_of(store, s).and_then(|p| uuid_of(store, p).ok()),
        "extends": extended(store, s), "properties": props, "uses": stereotype_uses(store, s).total(),
    })
}

fn profile_list(ctx: &mut C<'_>, _: &Params) -> R {
    let store = &*ctx.doc;
    let items: Vec<Json> = all_profiles(store)
        .into_iter()
        .map(|profile| {
            let applied_to: Vec<String> = applying(store, profile).into_iter().filter_map(|p| uuid_of(store, p).ok()).collect();
            json!({
                "id": uuid_of(store, profile).unwrap_or_default(), "name": name_of(store, profile),
                "package": package_of(store, profile).and_then(|p| uuid_of(store, p).ok()),
                "description": crate::descriptions::description_of(store, profile),
                "stereotypes": stereotypes(store, profile).into_iter().map(|s| stereotype_json(store, s)).collect::<Vec<_>>(),
                "applied_to": applied_to,
            })
        })
        .collect();
    Ok(json!({ "profiles": items }))
}

fn stereotype_get(ctx: &mut C<'_>, p: &Params) -> R {
    let s = element(ctx.doc, p, "stereotype", STEREOTYPE, "a stereotype")?;
    Ok(stereotype_json(ctx.doc, s))
}

fn profile_uses_cmd(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let profile = element(store, p, "profile", PROFILE, "a profile")?;
    let uses = if text(p, "package").is_empty() {
        profile_uses(store, profile)
    } else {
        unapply_uses(store, element(store, p, "package", PACKAGE, "a package")?, profile)
    };
    Ok(uses_json(store, &uses))
}

fn package_profiles(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let pkg = element(store, p, "package", PACKAGE, "a package")?;
    let item = |profile: Obj| json!({ "id": uuid_of(store, profile).unwrap_or_default(), "name": name_of(store, profile) });
    let applied: Vec<Json> = applied(store, pkg).into_iter().map(|(_, x)| item(x)).collect();
    let all: Vec<Json> = all_profiles(store).into_iter().map(item).collect();
    Ok(json!({ "package": uuid_of(store, pkg)?, "applied": applied, "profiles": all }))
}

fn metaclass_list(_: &mut C<'_>, _: &Params) -> R {
    let offered: Vec<&str> = METACLASSES.iter().map(|(n, _)| *n).collect();
    Ok(json!({ "offered": offered, "not_extendable": NOT_EXTENDABLE }))
}

const GAP: f64 = 50.0;
const ROW_GAP: f64 = 280.0;
const METACLASS_HEIGHT: f64 = 66.0;
const PROPERTY_ROW: f64 = 20.0;

fn fill_diagram(store: &mut Store, d: Obj, profile: Obj) -> Result<usize, CommandError> {
    use archforge_diagram::{EDGE, NODE, diagram, edge, node};
    let on_d = |st: &Store, e: Obj| archforge_diagram::views_of(st, e).2.into_iter().find(|n| archforge_diagram::diagram_of(st, *n) == Some(d));
    let real = |st: &Store, n: Obj, prop| match st.get(n, prop) {
        Ok(Value::Real(r)) => r,
        _ => 0.0,
    };
    let top_nodes = refs(store, d, diagram::NODE);
    let below = top_nodes
        .iter()
        .map(|n| real(store, *n, node::Y) + real(store, *n, node::HEIGHT))
        .fold(None, |m: Option<f64>, y| Some(m.map_or(y, |m| m.max(y))));
    let top = below.map_or(0.0, |b| b + 80.0);
    let (w, _) = crate::CLASS_SIZE;
    let metaclasses: Vec<Obj> = metaclasses_of(store, profile).into_iter().filter(|m| on_d(store, *m).is_none()).collect();
    let stereotypes: Vec<(Obj, f64)> = stereotypes(store, profile)
        .into_iter()
        .filter(|s| on_d(store, *s).is_none())
        .map(|s| (s, METACLASS_HEIGHT + PROPERTY_ROW * properties(store, s).len().max(1) as f64 + 16.0))
        .collect();
    let mut added = 0;
    let mut place = |st: &mut Store, e: Obj, x: f64, y: f64, h: f64| -> Result<(), CommandError> {
        let n = st.create(NODE).map_err(fail)?;
        st.set(n, node::ELEMENT, Value::Ref(e)).map_err(fail)?;
        st.set(n, node::X, Value::Real(x)).map_err(fail)?;
        st.set(n, node::Y, Value::Real(y)).map_err(fail)?;
        st.set(n, node::WIDTH, Value::Real(w)).map_err(fail)?;
        st.set(n, node::HEIGHT, Value::Real(h)).map_err(fail)?;
        st.push(d, diagram::NODE, Value::Ref(n)).map_err(fail)?;
        added += 1;
        Ok(())
    };
    for (i, m) in metaclasses.iter().enumerate() {
        place(store, *m, i as f64 * (w + GAP), top, METACLASS_HEIGHT)?;
    }
    let row = if metaclasses.is_empty() { top } else { top + ROW_GAP };
    for (i, (s, h)) in stereotypes.iter().enumerate() {
        place(store, *s, i as f64 * (w + GAP), row, *h)?;
    }
    for e in stereotypes_of_extensions(store, profile) {
        let joined = archforge_diagram::views_of(store, e.extension).1.into_iter().any(|x| archforge_diagram::diagram_of(store, x) == Some(d));
        let ends = e.end.and_then(|end| one(store, end, extension_end::TYPE)).and_then(|s| Some((on_d(store, s)?, on_d(store, e.metaclass)?)));
        if let (false, Some((from, to))) = (joined, ends) {
            let x = store.create(EDGE).map_err(fail)?;
            store.set(x, edge::ELEMENT, Value::Ref(e.extension)).map_err(fail)?;
            store.set(x, edge::SOURCE, Value::Ref(from)).map_err(fail)?;
            store.set(x, edge::TARGET, Value::Ref(to)).map_err(fail)?;
            store.push(d, diagram::EDGE, Value::Ref(x)).map_err(fail)?;
            added += 1;
        }
    }
    Ok(added)
}

fn stereotypes_of_extensions(store: &Store, profile: Obj) -> Vec<Extension> {
    stereotypes(store, profile).into_iter().flat_map(|s| extensions(store, s)).collect()
}

fn profile_diagram(ctx: &mut C<'_>, p: &Params) -> R {
    let profile = element(ctx.doc, p, "profile", PROFILE, "a profile")?;
    let (d, made) = match diagrams_of(ctx.doc, profile).first() {
        Some(d) => (*d, false),
        None => {
            let m = crate::commands::model(ctx.doc)?;
            let name: String = format!("{} profile", name_of(ctx.doc, profile)).chars().take(archforge_diagram::rules::MAX_NAME).collect();
            let d = archforge_diagram::commands::new_diagram(
                ctx.doc,
                (crate::STRUCTURE_DIAGRAM, ctx.view.routing(crate::STRUCTURE_DIAGRAM)),
                &name,
                Some(profile),
                Some((m, archforge_core::model::MEMBER)),
            )
            .map_err(fail)?;
            (d, true)
        }
    };
    let added = fill_diagram(ctx.doc, d, profile)?;
    Ok(json!({ "id": uuid_of(ctx.doc, d)?, "made": made, "added": added }))
}

fn has_profiles(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).ok() == Some(PROFILE)) { Ok(()) } else { Err(NO_PROFILES) }
}

fn has_stereotypes(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).ok() == Some(STEREOTYPE)) { Ok(()) } else { Err(NO_STEREOTYPES) }
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.profile.add",
            "Add profile",
            &["Profile"],
            None,
            "name: string; the profile's name, free among what its package holds whatever the case\npackage: string = \"\"; the id of the package it goes into, or nothing for the model's root package",
            always,
            profile_add
        ),
        cmd!(
            "uml.profile.rename",
            "Rename profile",
            &["Profile"],
            None,
            "profile: string; the profile's id\nname: string; the new name, free among what its package holds; the packages that apply it and every application of its stereotypes stay",
            has_profiles,
            profile_rename
        ),
        cmd!(
            "uml.profile.apply",
            "Apply profile",
            &["Profile", "Package"],
            None,
            "package: string; the id of the package that applies it; the elements inside it, at any depth, may then use the profile's stereotypes\nprofile: string; the profile's id, not applied there yet",
            has_profiles,
            profile_apply
        ),
        cmd!(
            "uml.profile.unapply",
            "Unapply profile",
            &["Profile", "Package"],
            None,
            "package: string; the id of the package that applies it\nprofile: string; the profile's id; refused, naming the uses, while elements inside the package use its stereotypes and no package around them applies it too",
            has_profiles,
            profile_unapply
        ),
        cmd!(
            "uml.stereotype.add",
            "Add stereotype",
            &["Stereotype"],
            None,
            "profile: string; the id of the profile that holds it\nname: string; its name, free among what the profile holds whatever the case\nextends: array = []; the metaclasses it extends, by UML's names: Class, Interface, Enumeration, DataType, Property, Operation, Association, Generalization or Package, each once",
            has_profiles,
            stereotype_add
        ),
        cmd!(
            "uml.stereotype.set",
            "Change stereotype",
            &["Stereotype"],
            None,
            concat!(
                "stereotype: string; the stereotype's id\n",
                "name: string?; its new name, free among what its profile holds; every application stays; left out, kept\n",
                "profile: string?; the id of the profile it moves to, with its extensions; refused while elements use it; left out, kept\n",
                "extends: array?; every metaclass it extends, by UML's names (Class, Interface, Enumeration, DataType, Property, Operation, Association, Generalization, Package), replacing those it extended; dropping one whose elements use the stereotype is refused, naming them; left out, kept"
            ),
            has_stereotypes,
            stereotype_set
        ),
        cmd!(
            "uml.profile.diagram",
            "Profile's diagram",
            &["Profile", "Diagram"],
            None,
            "profile: string; the profile's id; its UML structure diagram, made when it has none, filled with every stereotype, every metaclass they extend and the extension lines between them, in rows under what it shows already, which stays",
            has_profiles,
            profile_diagram
        ),
        cmd!(query "uml.profile.list", "List profiles", &["Profile"], None, "", always, profile_list),
        cmd!(
            query "uml.stereotype.get",
            "Get stereotype",
            &["Stereotype"],
            None,
            "stereotype: string; the stereotype's id; its profile, the metaclasses it extends, its properties and how many elements use it",
            has_stereotypes,
            stereotype_get
        ),
        cmd!(
            query "uml.profile.uses",
            "List profile uses",
            &["Profile"],
            None,
            "profile: string; the profile's id\npackage: string = \"\"; a package that applies it: only the uses unapplying it there would strand; nothing for every use",
            has_profiles,
            profile_uses_cmd
        ),
        cmd!(
            query "uml.package.profiles",
            "List applied profiles",
            &["Profile", "Package"],
            None,
            "package: string; the package's id; the profiles it applies, and every profile it could",
            crate::commands::has_packages,
            package_profiles
        ),
        cmd!(query "uml.metaclass.list", "List metaclasses", &["Stereotype"], None, "", always, metaclass_list),
    ]
}
