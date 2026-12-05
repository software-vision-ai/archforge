//! The imports' findings for UML's one findings source (400-10a2): what is wrong with a stored
//! import, a packaged element's visibility, and the imported members a namespace leaves out.
//!
//! - `ns.import.endpoint`, a violation: an import held by no namespace of the model or naming
//!   nothing; a package import whose either end is no package of the model, as
//!   `uml.package-import.add` and `.set` refuse it.
//! - `ns.import.self`, a violation: a package that imports itself.
//! - `ns.import.visibility`, a violation: an import neither public nor private (UML's
//!   PackageImport and ElementImport `visibility_public_or_private`).
//! - `pkg.visibility`, a violation: an element a package owns that is protected or package (UML's
//!   Package `elements_public_or_private`).
//! - `ns.members-distinguishable` and `ns.shadowing`, diagnostics: an imported candidate a
//!   namespace excludes ([`crate::imports::members`]) because another imported identity cannot be
//!   told apart from it, or an owned member cannot. Each is about the namespace first, then the
//!   candidate, the identities that keep it out and the imports it enters by. A namespace whose
//!   members cannot be resolved (the request's work budget or depth runs out, or the store cannot
//!   be read) gets one unresolved finding of each of the two rules
//!   instead, never a result that passes for checked. Namespaces are resolved by path, then UUID,
//!   so which ones the budget leaves unresolved does not depend on the store's order.
//!
//! - `ns.unresolved`, unresolved: a candidate whose admission no stable answer of the import cycles
//!   its namespace reaches settles ([`crate::imports::Members::unresolved`]). It is about the
//!   namespace, then the candidate, the packages of those cycles and the imports it may enter by,
//!   which tell apart two namespaces of one cycle. The rule cannot be decided
//!   for it, which is what an unresolved finding says; a namespace past a limit gets the two
//!   exclusion rules' unresolved findings above instead, as a limit says nothing about a cycle.

use archforge_mof::{ClassId, Obj, PropId, Store, Uuid, Value};

use crate::defaults::path_of;
use crate::effective::Inspected;
use crate::findings::{Finding, FindingStatus};
use crate::imports::{Excluded, Members, Unresolved, members};
use crate::limits::{Budget, Stopped};
use crate::{ELEMENT_IMPORT, PACKAGE, PACKAGE_IMPORT, VisibilityKind, element_import, namespace, package, package_import, packageable_element};

/// A kind of stored import: its metaclass, the properties naming what it imports and its
/// visibility, and whether both its ends are packages of the model.
struct ImportKind {
    class: ClassId,
    target: PropId,
    visibility: PropId,
    packages: bool,
}

/// The two kinds of stored import: a package import, joining two packages of the model, and an
/// element import, which may name any element alive, UML's own library's included.
const IMPORT_KINDS: [ImportKind; 2] = [
    ImportKind { class: PACKAGE_IMPORT, target: package_import::IMPORTED_PACKAGE, visibility: package_import::VISIBILITY, packages: true },
    ImportKind { class: ELEMENT_IMPORT, target: element_import::IMPORTED_ELEMENT, visibility: element_import::VISIBILITY, packages: false },
];

/// The imports' findings in `store` read at `at`, the members spending from one request's budget.
pub fn findings(store: &Store, at: &Inspected) -> Vec<Finding> {
    findings_within(store, at, &mut Budget::new())
}

/// The imports' findings in `store` read at `at`, admitting each namespace's members from `budget`
/// in the order findings are listed in, by the namespace's path, then its UUID, so the namespaces
/// the budget does not reach, which get unresolved findings, are the same whatever order the store
/// holds its objects in.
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
            // An element import may name any element, UML's own library's included.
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
            // Out of budget, a store that cannot be read, or any other refusal: unchecked.
            None => out.extend(EXCLUSION_RULES.iter().filter_map(|rule| finding(rule, FindingStatus::Unresolved, &[ns]))),
        }
    }
    out
}

/// The findings of the members `found` of the namespace `ns` in `store` read at `at`: a diagnostic
/// for each reason that keeps a candidate out, and an unresolved finding for each candidate no
/// stable answer settles, in the order of `found`, each a unit of `budget` and each name in its
/// paths one, which a cancel stops too. The effective resolver reports a package's exclusions by
/// it, with the paths of the store it resolves over.
pub(crate) fn of_members(store: &Store, at: &Inspected, ns: Obj, found: &Members, budget: &mut Budget) -> Result<Vec<Finding>, Stopped> {
    let excluded = found.excluded.iter().flat_map(|x| excluded(store, ns, x)).map(|(rule, objs)| (rule, FindingStatus::Diagnostic, objs));
    let unsettled = found.unresolved.iter().map(|u| ("ns.unresolved", FindingStatus::Unresolved, unsettled(store, ns, u)));
    let mut out = Vec::new();
    for (rule, status, objs) in excluded.chain(unsettled) {
        let Some(made) = finding(store, at, rule, status, &objs) else { continue };
        let names = made.paths.iter().flat_map(|p| p.split(" → ")).map(|p| p.split("::").count()).fold(1usize, usize::saturating_add);
        budget.tick(u64::try_from(names).unwrap_or(u64::MAX))?;
        out.push(made);
    }
    Ok(out)
}

/// The finding of `rule` with `status` about `objs` in `store` read at `at`, their UUIDs and paths
/// in that order; none when one of them has no UUID.
fn finding(store: &Store, at: &Inspected, rule: &'static str, status: FindingStatus, objs: &[Obj]) -> Option<Finding> {
    let subjects = objs.iter().map(|o| store.uuid(*o).ok()).collect::<Option<Box<[Uuid]>>>()?;
    let paths = objs.iter().map(|o| path(store, *o).into_boxed_str()).collect();
    Some(Finding { rule, status, subjects, paths, inspected: at.clone() })
}

/// The rules of a namespace's exclusions: a collision between imported identities, and shadowing.
const EXCLUSION_RULES: [&str; 2] = ["ns.members-distinguishable", "ns.shadowing"];

/// The findings of a candidate the namespace `ns` excludes, a rule and the objects it is about for
/// each reason that keeps it out: the namespace, the candidate (and the package whose merges make
/// it, for a merged result), the identities that keep it out (a merged result by that package)
/// and the imports it enters by.
fn excluded(store: &Store, ns: Obj, x: &Excluded) -> Vec<(&'static str, Vec<Obj>)> {
    let routes = x.candidate.routes.iter().map(|r| r.relationship);
    let objs = |by: &[Uuid]| -> Vec<Obj> {
        // Another package's result of the same first source names it once.
        let by = by.iter().copied().filter(|&u| u != x.candidate.identity);
        let named = std::iter::once(x.candidate.identity).chain(x.candidate.made_by).chain(by).chain(routes.clone());
        std::iter::once(ns).chain(named.filter_map(|u| store.by_uuid(u))).collect()
    };
    let reasons = [(EXCLUSION_RULES[0], &*x.colliding), (EXCLUSION_RULES[1], &*x.shadowing)];
    reasons.into_iter().filter(|(_, by)| !by.is_empty()).map(|(rule, by)| (rule, objs(by))).collect()
}

/// What an unsettled candidate of the namespace `ns` is about: the namespace, the candidate (and
/// the package whose merges make it, for a merged result), the
/// packages of the cycles that leave it unsettled and the imports it may enter by. The imports
/// tell apart two namespaces of one cycle, whose findings would otherwise name the same sources.
fn unsettled(store: &Store, ns: Obj, u: &Unresolved) -> Vec<Obj> {
    let routes = u.candidate.routes.iter().map(|r| r.relationship);
    let named = std::iter::once(u.candidate.identity).chain(u.candidate.made_by).chain(u.cycles.iter().copied()).chain(routes);
    std::iter::once(ns).chain(named.filter_map(|id| store.by_uuid(id))).collect()
}

/// Whether `o` is a namespace holding an import, the only kind whose members can leave an imported
/// candidate out; anything else holds none.
fn importing(store: &Store, o: Obj) -> bool {
    let holds = |prop| store.list(o, prop).is_ok_and(|imports| !imports.is_empty());
    holds(namespace::PACKAGE_IMPORT) || holds(namespace::ELEMENT_IMPORT)
}

/// The namespace holding the import `i` and what it imports, each when there is one; the store
/// drops a reference to what it destroys.
fn ends(store: &Store, i: Obj, kind: &ImportKind) -> (Option<Obj>, Option<Obj>) {
    let holder = store.container(i).ok().flatten().map(|(h, _)| h);
    let target = store.get(i, kind.target).ok().and_then(|v| v.as_ref());
    (holder, target)
}

/// Whether the visibility `o` holds under `prop` is public or private.
fn public_or_private(store: &Store, o: Obj, prop: PropId) -> bool {
    let allowed = [VisibilityKind::Public, VisibilityKind::Private].map(|v| Value::Enum(v.index()));
    store.get(o, prop).is_ok_and(|v| allowed.contains(&v))
}

/// The display path of `o`: an import's runs from its namespace's path to its target's, as its
/// line does, `Model::Sales → Model::Shared`; anything else's is [`path_of`]'s.
fn path(store: &Store, o: Obj) -> String {
    let kind = store.class_of(o).ok().and_then(|c| IMPORT_KINDS.iter().find(|k| k.class == c));
    match kind.map(|k| ends(store, o, k)) {
        Some((Some(holder), Some(target))) => format!("{} → {}", path_of(store, holder), path_of(store, target)),
        _ => path_of(store, o),
    }
}
