use archforge_mof::{ClassId, Obj, PropId, Store, Uuid, Value};

use crate::defaults::path_of;
use crate::effective::Inspected;
use crate::findings::{Finding, FindingStatus, Site};
use crate::imports::{Excluded, Members, Unresolved, members};
use crate::limits::{Budget, Stopped};
use crate::{ELEMENT_IMPORT, PACKAGE, PACKAGE_IMPORT, VisibilityKind, element_import, namespace, package, package_import, packageable_element};

struct ImportKind {
    class: ClassId,
    target: PropId,
    visibility: PropId,
    packages: bool,
}

const IMPORT_KINDS: [ImportKind; 2] = [
    ImportKind { class: PACKAGE_IMPORT, target: package_import::IMPORTED_PACKAGE, visibility: package_import::VISIBILITY, packages: true },
    ImportKind { class: ELEMENT_IMPORT, target: element_import::IMPORTED_ELEMENT, visibility: element_import::VISIBILITY, packages: false },
];

pub fn findings(store: &Store, at: &Inspected) -> Vec<Finding> {
    findings_within(store, at, &mut Budget::new())
}

pub fn findings_within(store: &Store, at: &Inspected, budget: &mut Budget) -> Vec<Finding> {
    let finding = |rule, status, objs: &[Obj]| finding(store, at, rule, status, objs);
    let (mut out, mut namespaces) = (Vec::new(), Vec::new());
    for o in store.alive() {
        let Ok(class) = store.class_of(o) else { continue };
        if let Some(kind) = IMPORT_KINDS.iter().find(|k| k.class == class) {
            let (holder, target) = ends(store, o, kind);
            let mut objs = vec![o];
            objs.extend(holder);
            objs.extend(target.filter(|t| Some(*t) != holder));
            let model_package =
                |end: Option<Obj>| end.is_some_and(|e| store.class_of(e).ok() == Some(PACKAGE) && crate::constraints::in_model(store, e));
            let in_model = holder.is_some_and(|h| crate::constraints::in_model(store, h));
            let sound = if kind.packages { model_package(holder) && model_package(target) } else { in_model && target.is_some() };
            if !sound {
                out.extend(finding("ns.import.endpoint", FindingStatus::Violation, &objs));
            }
            if kind.packages && holder.is_some() && holder == target {
                out.extend(finding("ns.import.self", FindingStatus::Violation, &objs));
            }
            if !public_or_private(store, o, kind.visibility) {
                out.extend(finding("ns.import.visibility", FindingStatus::Violation, &objs));
            }
        }
        let owner = store.container(o).ok().flatten().filter(|(_, prop)| *prop == package::PACKAGED_ELEMENT).map(|(p, _)| p);
        if let Some(owner) = owner
            && !public_or_private(store, o, packageable_element::VISIBILITY)
        {
            out.extend(finding("pkg.visibility", FindingStatus::Violation, &[o, owner]));
        }
        if importing(store, o) {
            namespaces.push((path(store, o), store.uuid(o).ok(), o));
        }
    }
    namespaces.sort();
    for (_, _, ns) in namespaces {
        match members(store, ns, budget).ok().and_then(|found| of_members(store, at, ns, &found, budget).ok()) {
            Some(found) => out.extend(found),
            None => out.extend(EXCLUSION_RULES.iter().filter_map(|rule| finding(rule, FindingStatus::Unresolved, &[ns]))),
        }
    }
    out
}

pub(crate) fn of_members(store: &Store, at: &Inspected, ns: Obj, found: &Members, budget: &mut Budget) -> Result<Vec<Finding>, Stopped> {
    let excluded = found.excluded.iter().flat_map(|x| excluded(store, ns, x)).map(|(rule, objs)| (rule, FindingStatus::Diagnostic, objs));
    let unsettled = found.unresolved.iter().map(|u| ("ns.unresolved", FindingStatus::Unresolved, unsettled(store, ns, u)));
    let mut out = Vec::new();
    for (rule, status, objs) in excluded.chain(unsettled) {
        let Some(made) = finding(store, at, rule, status, &objs) else { continue };
        let names = made.paths.iter().map(Site::names).fold(1usize, usize::saturating_add);
        budget.tick(u64::try_from(names).unwrap_or(u64::MAX))?;
        out.push(made);
    }
    Ok(out)
}

fn finding(store: &Store, at: &Inspected, rule: &'static str, status: FindingStatus, objs: &[Obj]) -> Option<Finding> {
    let subjects = objs.iter().map(|o| store.uuid(*o).ok()).collect::<Option<Box<[Uuid]>>>()?;
    let paths = objs.iter().map(|o| path(store, *o)).collect();
    Some(Finding { rule, status, subjects, paths, inspected: at.clone() })
}

const EXCLUSION_RULES: [&str; 2] = ["ns.members-distinguishable", "ns.shadowing"];

fn excluded(store: &Store, ns: Obj, x: &Excluded) -> Vec<(&'static str, Vec<Obj>)> {
    let routes = x.candidate.routes.iter().map(|r| r.relationship);
    let objs = |by: &[Uuid]| -> Vec<Obj> {
        let by = by.iter().copied().filter(|&u| u != x.candidate.identity);
        let named = std::iter::once(x.candidate.identity).chain(x.candidate.made_by).chain(by).chain(routes.clone());
        std::iter::once(ns).chain(named.filter_map(|u| store.by_uuid(u))).collect()
    };
    let reasons = [(EXCLUSION_RULES[0], &*x.colliding), (EXCLUSION_RULES[1], &*x.shadowing)];
    reasons.into_iter().filter(|(_, by)| !by.is_empty()).map(|(rule, by)| (rule, objs(by))).collect()
}

fn unsettled(store: &Store, ns: Obj, u: &Unresolved) -> Vec<Obj> {
    let routes = u.candidate.routes.iter().map(|r| r.relationship);
    let named = std::iter::once(u.candidate.identity).chain(u.candidate.made_by).chain(u.cycles.iter().copied()).chain(routes);
    std::iter::once(ns).chain(named.filter_map(|id| store.by_uuid(id))).collect()
}

fn importing(store: &Store, o: Obj) -> bool {
    let holds = |prop| store.list(o, prop).is_ok_and(|imports| !imports.is_empty());
    holds(namespace::PACKAGE_IMPORT) || holds(namespace::ELEMENT_IMPORT)
}

fn ends(store: &Store, i: Obj, kind: &ImportKind) -> (Option<Obj>, Option<Obj>) {
    let holder = store.container(i).ok().flatten().map(|(h, _)| h);
    let target = store.get(i, kind.target).ok().and_then(|v| v.as_ref());
    (holder, target)
}

fn public_or_private(store: &Store, o: Obj, prop: PropId) -> bool {
    let allowed = [VisibilityKind::Public, VisibilityKind::Private].map(|v| Value::Enum(v.index()));
    store.get(o, prop).is_ok_and(|v| allowed.contains(&v))
}

fn path(store: &Store, o: Obj) -> Site {
    let kind = store.class_of(o).ok().and_then(|c| IMPORT_KINDS.iter().find(|k| k.class == c));
    match kind.map(|k| ends(store, o, k)) {
        Some((Some(holder), Some(target))) => Site::Between([path_of(store, holder), path_of(store, target)]),
        _ => path_of(store, o).into(),
    }
}
