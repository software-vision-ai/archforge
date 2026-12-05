//! Relating packages: a package imports another (AR-589), UML's PackageImport, which makes the
//! imported package's members available in the importing one. A public import, written
//! «import», passes them onward to what imports the importing package; a private one, written
//! «access», keeps them to it. The visibility is one of the two, always given: UML's protected and
//! package visibilities are no import's.
//!
//! The import is held by its importing package (UML's `Namespace::packageImport`) and names the
//! imported package. Both ends are packages of the project's model: a classifier, a profile, a
//! package outside the model and UML's own library are refused, as a dependency's ends are, and a
//! package does not import itself. Imports are not among the classifier relationships
//! ([`crate::RELATIONSHIPS`]) but among [`crate::PACKAGE_RELATIONSHIPS`].
//!
//! An import is changed in place (AR-590): its visibility, and either end onto another package,
//! keeping its id. A new importing package holds it in the old one's place, and its lines follow
//! its ends on every diagram. Moved onto the two packages another import joins in the same
//! direction, it is refused: the two are never merged into one, as a dependency's are not.
//!
//! An import added between two packages that one joins already in that direction is reused
//! rather than repeated (AR-602), matched as a dependency is ([`crate::matches`]), as Archforge's
//! rule, not UML's: its visibility is never changed by it. Given a diagram and two of its nodes, the
//! import new or reused gets its line there unless the diagram shows it already, through the same
//! reuse step as a dependency ([`crate::matches`]'s `reuse`).
//!
//! A package merges another (AR-610), UML's PackageMerge: the receiving package holds the merge
//! (`Package::packageMerge`) and names the merged package, whose contents its own take in as UML's
//! merge rules say. Its ends are checked as an import's are, and the merge rules that concern the
//! two packages alone refuse it: no cycle of merges (`merge.general.C1`), and neither package
//! holding the other, however deep (`C2`, `C3`). Then every other merge rule is checked over the
//! receiving package's merges with the new one among them (AR-627, [`crate::merge::check`]). Such a
//! rule never refuses an edit (owner, 2026-12-03): a merge that breaks one, or that a broken one
//! already stored in the package stands beside, is stored, answered with its violations and its
//! findings, as one that leaves a check unresolved is, not fully verified. Only a check that
//! reaches its limits refuses it, since a merge is never stored unchecked.
//!
//! A merge is changed in place (AR-611): either package, keeping its id, a new receiving package
//! holding it in the old one's place, checked as a new merge is, the merge itself left out of the
//! cycle it is checked for. A merge between two packages that one joins already is reused rather
//! than repeated, matched as an import is ([`crate::matches`]), each candidate with its stored
//! validation status ([`merge_status`]). Given a diagram and two of its nodes, the merge new or
//! reused gets its line there unless the diagram shows it already, as an import does (AR-870).
//!
//! A merge's answer lists the first page of its findings; every finding is listed by
//! `uml.package-merge.findings` (AR-628), a page at a time, each page continued by the cursor the
//! one before it, or the merge's answer, gave ([`crate::pages`]).
//!
//! A project whose stored merges break C1–C3, which no edit makes, as one from an earlier version
//! or edited by hand may hold, is an invalid stored model as it opens ([`invalid_stored`], AR-631).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use archforge_diagram::{KeptResult, ProjectView};
use archforge_engine::{
    CommandError, CommandSpec, Ctx, End, InvalidStoredModel, MergeViolation, Params, Reason, ResourceLimit, Revision, cmd, expected_revision,
};
use archforge_mof::{Obj, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::commands::{a_what, fail, has_packages, id_of, name_of, refuse, text, uuid_of, what};
use crate::findings::{Finding, order};
use crate::limits::{Budget, LimitReached};
use crate::matches::{Kind, Reuse, existing_matches};
use crate::merge::matching::MatchingError;
use crate::merge::{Checked, Checking, Evaluation, Failed};
use crate::pages::{Cursor, PAGE_MAX};
use crate::{DEPENDENCY, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, VisibilityKind, dependency, namespace, package, package_import, package_merge};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

/// The visibilities a package import takes: public, «import», and private, «access».
pub const IMPORT_VISIBILITIES: [VisibilityKind; 2] = [VisibilityKind::Public, VisibilityKind::Private];

/// The import's end under `key`: a package of the project's model, never UML's own library;
/// anything else is refused as the wrong `end`, and one outside the model as a dependency's is.
fn import_end(store: &Store, p: &Params, key: &str, end: End) -> Result<Obj, CommandError> {
    crate::relations::model_end(store, p, key, end, "package import", |c| c == PACKAGE, "packages")
}

/// The visibility the import `i` has, when it holds one of an import's two.
pub fn visibility_of(store: &Store, i: Obj) -> Option<VisibilityKind> {
    let Ok(Value::Enum(v)) = store.get(i, package_import::VISIBILITY) else { return None };
    VisibilityKind::from_index(v).filter(|v| IMPORT_VISIBILITIES.contains(v))
}

/// The visibility under `visibility`, public or private, an import's, a package's or a
/// classifier's (AR-607); a word outside them, which the
/// parameter's choices refuse before the handler runs, is still refused here rather than read as
/// another visibility.
pub(crate) fn visibility(p: &Params) -> Result<VisibilityKind, CommandError> {
    let word = text(p, "visibility");
    IMPORT_VISIBILITIES.into_iter().find(|v| v.literal() == word).ok_or_else(|| refuse("visibility", format!("{word:?} is not public or private")))
}

/// The live relationships that touch the package `pkg`, each once and in a stable order: the
/// imports it holds, the imports of it, and the dependencies it is the client or the supplier of
/// (AR-590); the merges it holds and the merges of it (AR-611).
pub fn relationships_of(store: &Store, pkg: Obj) -> Vec<Obj> {
    let by = |(r, prop): &(Obj, archforge_mof::PropId)| match store.class_of(*r) {
        Ok(c) if c == PACKAGE_IMPORT => *prop == package_import::IMPORTED_PACKAGE,
        Ok(c) if c == PACKAGE_MERGE => *prop == package_merge::MERGED_PACKAGE,
        Ok(c) if c == DEPENDENCY => *prop == dependency::CLIENT || *prop == dependency::SUPPLIER,
        _ => false,
    };
    let mut out: Vec<Obj> = store.referrers(pkg).into_iter().filter(by).map(|(r, _)| r).collect();
    out.extend(store.list(pkg, namespace::PACKAGE_IMPORT).unwrap_or_default().iter().filter_map(Value::as_ref));
    out.extend(store.list(pkg, package::PACKAGE_MERGE).unwrap_or_default().iter().filter_map(Value::as_ref));
    out.retain(|r| store.is_alive(*r));
    out.sort();
    out.dedup();
    out
}

/// The import's answer: its id, its two packages and its visibility as it holds it, null for one no
/// import takes, as only a project edited by hand holds.
fn answer(store: &Store, i: Obj, importing: Obj, imported: Obj) -> R {
    Ok(json!({
        "id": uuid_of(store, i)?,
        "importing_package": uuid_of(store, importing)?,
        "imported_package": uuid_of(store, imported)?,
        "visibility": visibility_of(store, i).map(VisibilityKind::literal),
    }))
}

/// [`answer`] for the import `i`, with how the call came to it, its `outcome`, and its
/// `candidates` (AR-602).
fn answer_with(store: &Store, i: Obj, (importing, imported): (Obj, Obj), outcome: &str, candidates: Vec<Json>) -> R {
    let mut out = answer(store, i, importing, imported)?;
    if let Some(fields) = out.as_object_mut() {
        fields.insert("outcome".into(), outcome.into());
        fields.insert("candidates".into(), candidates.into());
    }
    Ok(out)
}

/// Refuses under `relationship` a package relationship whose end in `ends`, each with its
/// parameter and which end it is, is no package of the model, as a loaded document may hold one:
/// that is the relationship's fault, said with the end's parameter to give as well, the
/// relationship named as `kind` (`package import`) and, in the message, `short` (`import`). An
/// end given passed the same check already.
fn kept_ends(store: &Store, (kind, short): (&'static str, &str), ends: [(Obj, &str, End); 2]) -> Result<(), CommandError> {
    for (o, given, at) in ends {
        if store.class_of(o).ok() != Some(PACKAGE) || !crate::constraints::in_model(store, o) {
            let why = Reason::WrongEnd { relationship: kind, end: at, kind: what(store, o) };
            let message = format!("the {short}'s {given} is {}, no package of this model; give its {given} as well", a_what(store, o));
            return Err(refuse("relationship", message).because(why));
        }
    }
    Ok(())
}

/// `uml.package-import.add`: the importing package imports the imported package, publicly or
/// privately, on the revision its caller read. The import is one undo step, held by the importing
/// package and selected; the answer gives its id, its two packages and its visibility.
///
/// An import that joins the two packages in that order already is reused rather than repeated
/// (AR-602), as Archforge's rule, not UML's, once every check a new one meets has passed: one is
/// selected as it is, its visibility kept though another is asked, changing nothing in the model
/// and leaving no undo step; several make the caller choose one, under `existing`, with nothing
/// changed. A choice that no longer joins the two is refused, naming those that do. Every result
/// has `id`, null only while a choice is needed, its `outcome` and its `candidates`, as
/// `uml.dependency.add`'s: every import that joins the two while a choice is needed, the one
/// selected after a selection, none after one is added; an import selected or added is answered
/// as before besides.
///
/// With a diagram and two of its nodes, `source` showing the importing package and `target` the
/// imported one, the import is shown there too, as a dependency is: a new one gets its line, in
/// the same undo step; one reused that the diagram shows is selected with nothing changed
/// (`selected`), and one it does not show gets its line and nothing else (`appearanceAdded`), its
/// visibility kept. Each candidate then says whether the diagram showed it (`shown`). Nodes that do
/// not show the two packages are refused as `diagram.connect` refuses them, with nothing changed.
fn package_import_add(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let importing = import_end(ctx.doc, p, "importing_package", End::Source)?;
    let imported = import_end(ctx.doc, p, "imported_package", End::Target)?;
    if importing == imported {
        let why = Reason::Itself { relationship: "package import", kind: "package" };
        return Err(refuse("imported_package", "a package cannot import itself").because(why));
    }
    let visibility = visibility(p)?;
    let ends = (importing, imported);
    let at = match crate::matches::reuse(ctx, Kind::PackageImport, p, ends, ["importing_package", "imported_package"])? {
        Reuse::Reused { relationship, outcome, candidate } => return answer_with(ctx.doc, relationship, ends, outcome, vec![candidate]),
        Reuse::Choice(candidates) => return Ok(json!({ "id": Json::Null, "outcome": "choiceRequired", "candidates": candidates })),
        Reuse::New(at) => at,
    };
    let i = new_import(ctx.doc, ends, visibility)?;
    // The line's check needs the import; a line refused fails the call, which the engine rolls
    // back whole, the new import with it.
    if let Some(at) = at {
        archforge_diagram::commands::draw_line(&*ctx.view, ctx.doc, at, i)?;
    }
    ctx.view.selection = vec![i];
    answer_with(ctx.doc, i, ends, "created", Vec::new())
}

/// A new import of `imported` held by `importing`, of `visibility`: the one place an import is
/// made, by `uml.package-import.add` and by a conversion applied (AR-712). Its ends are checked by
/// the caller.
pub(crate) fn new_import(store: &mut Store, (importing, imported): (Obj, Obj), visibility: VisibilityKind) -> Result<Obj, CommandError> {
    let i = store.create(PACKAGE_IMPORT).map_err(fail)?;
    store.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(imported)).map_err(fail)?;
    store.set(i, package_import::VISIBILITY, Value::Enum(visibility.index())).map_err(fail)?;
    store.push(importing, namespace::PACKAGE_IMPORT, Value::Ref(i)).map_err(fail)?;
    Ok(i)
}

/// `uml.package-import.set`: the import under `relationship` changed on the revision its caller
/// read, keeping its id: its visibility, its importing package, which then holds it in the old
/// one's place, and its imported package, each left out kept. Its lines follow its ends; a diagram
/// that does not show a new end loses the line. Moved onto the two packages another import joins
/// in the same direction, it is refused, naming that one. The import is selected; a change of
/// nothing leaves no undo step. The answer gives its id, its two packages and its visibility, as
/// `uml.package-import.add`'s does.
fn package_import_set(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let key = "relationship";
    let i = id_of(ctx.doc, p, key, PACKAGE_IMPORT, "a package import")?;
    let (importing, imported) = crate::figures::ends(ctx.doc, i).ok_or_else(|| refuse(key, "the package import joins no two packages"))?;
    let end = |doc: &Store, k, e, kept| if p.str(k).is_some() { import_end(doc, p, k, e) } else { Ok(kept) };
    let to_importing = end(ctx.doc, "importing_package", End::Source, importing)?;
    let to_imported = end(ctx.doc, "imported_package", End::Target, imported)?;
    let moved = (to_importing, to_imported) != (importing, imported);
    // A loaded document may hold an import whose end that stays is no package of the model: it is
    // not changed at all, its visibility alone neither, until that end is.
    let ends = [(to_importing, "importing_package", End::Source), (to_imported, "imported_package", End::Target)];
    kept_ends(ctx.doc, ("package import", "import"), ends)?;
    if moved && to_importing == to_imported {
        let at = if to_imported == imported { "importing_package" } else { "imported_package" };
        let why = Reason::Itself { relationship: "package import", kind: "package" };
        return Err(refuse(at, "a package cannot import itself").because(why));
    }
    // A visibility left out is kept; one a loaded document gives that is no import's is never
    // read as another.
    let visibility = match (p.str("visibility"), visibility_of(ctx.doc, i)) {
        (Some(_), _) => visibility(p)?,
        (None, Some(kept)) => kept,
        (None, None) => return Err(refuse("visibility", "the import's visibility is neither public nor private; give one of the two")),
    };
    // Another import of the same two packages, the same way round, would be repeated by the move.
    if moved && let Some(&other) = existing_matches(ctx.doc, Kind::PackageImport, to_importing, to_imported).first() {
        // A private import is a package access, a public one a package import, as the user reads it.
        let relationship = if visibility_of(ctx.doc, other) == Some(VisibilityKind::Private) { "package access" } else { "package import" };
        let message = format!("the {relationship} {} joins these two packages this way already; select that one instead", uuid_of(ctx.doc, other)?);
        // An import has no name: the refusal's words give its packages as its line runs, its
        // message its id.
        let existing = format!("{} → {}", name_of(ctx.doc, to_importing), name_of(ctx.doc, to_imported)).into();
        return Err(refuse(key, message).because(Reason::ConnectionExists { relationship, existing }));
    }
    if to_importing != importing {
        ctx.doc.remove_value(importing, namespace::PACKAGE_IMPORT, &Value::Ref(i)).map_err(fail)?;
        ctx.doc.push(to_importing, namespace::PACKAGE_IMPORT, Value::Ref(i)).map_err(fail)?;
    }
    ctx.doc.set(i, package_import::IMPORTED_PACKAGE, Value::Ref(to_imported)).map_err(fail)?;
    ctx.doc.set(i, package_import::VISIBILITY, Value::Enum(visibility.index())).map_err(fail)?;
    // Only a move redraws: a loaded document may draw a line elsewhere, which a change of nothing
    // or of the visibility alone leaves as it is.
    if moved {
        crate::relations::follow_ends(ctx.doc, i)?;
    }
    ctx.view.selection = vec![i];
    answer(ctx.doc, i, to_importing, to_imported)
}

/// The merge rule against cycles of merges: no package merges itself through others.
pub const MERGE_CYCLE: &str = "merge.general.C1";
/// The merge rule against merging a package that holds the receiving package, however deep.
pub const MERGE_ANCESTOR: &str = "merge.general.C2";
/// The merge rule against merging a package the receiving package holds, however deep.
pub const MERGE_DESCENDANT: &str = "merge.general.C3";

/// The merge's end under `key`: a package of the project's model, checked as an import's end is.
fn merge_end(store: &Store, p: &Params, key: &str, end: End) -> Result<Obj, CommandError> {
    crate::relations::model_end(store, p, key, end, "package merge", |c| c == PACKAGE, "packages")
}

/// The packages `pkg` merges, through the merges it holds but `except`, in the order it holds
/// them; a merge that names none names nothing here.
fn merged_by(store: &Store, pkg: Obj, except: Option<Obj>) -> Vec<Obj> {
    let merges = store.list(pkg, package::PACKAGE_MERGE).unwrap_or_default();
    let merges = merges.iter().filter_map(Value::as_ref).filter(|m| Some(*m) != except);
    merges.filter_map(|m| store.get(m, package_merge::MERGED_PACKAGE).ok()?.as_ref()).collect()
}

/// The shortest route of merges from `from` to `to`, both included, found breadth first over the
/// merges each package holds but `except`, in the order it holds them; none when no route leads
/// there. Each package is visited once, so a cycle elsewhere ends the walk all the same.
fn merge_route(store: &Store, from: Obj, to: Obj, except: Option<Obj>) -> Option<Vec<Obj>> {
    let mut came: BTreeMap<Obj, Obj> = BTreeMap::new();
    let mut queue = VecDeque::from([from]);
    while let Some(at) = queue.pop_front() {
        if at == to {
            let mut route = vec![to];
            while let Some(&before) = route.last().and_then(|o| came.get(o)) {
                route.push(before);
            }
            route.reverse();
            return Some(route);
        }
        for next in merged_by(store, at, except) {
            if next != from && !came.contains_key(&next) {
                came.insert(next, at);
                queue.push_back(next);
            }
        }
    }
    None
}

/// What a merge refusal writes between two packages of its route.
const ARROW: &str = " → ";

/// The most bytes one package's path takes in a merge refusal: a longer one keeps its end, the
/// package's own name, after `…`.
pub const MERGE_PATH_BYTES: usize = 256;
/// The most bytes the paths of a merge refusal's route take together: a longer route keeps its
/// first packages and its last, the receiving package, and counts those left out between.
pub const MERGE_ROUTE_BYTES: usize = 2048;

/// `path` in at most [`MERGE_PATH_BYTES`] bytes: whole when it fits, else its end at a character
/// boundary after `…`, so the package's own name stays.
fn bounded_path(path: String) -> Box<str> {
    if path.len() <= MERGE_PATH_BYTES {
        return path.into_boxed_str();
    }
    let keep = MERGE_PATH_BYTES - '…'.len_utf8();
    let at = (path.len() - keep..path.len()).find(|i| path.is_char_boundary(*i)).unwrap_or(path.len());
    format!("…{}", &path[at..]).into_boxed_str()
}

/// The path of `leaf` in at most [`MERGE_PATH_BYTES`] bytes, its names joined by `::`, outermost
/// first, as a merge refusal and a merge's finding give it: read from `leaf` upward, each name by
/// `name` and each next package up by `up`, only until the names read fill the budget, so a deep
/// package costs no more than a shallow one. A path that fits is whole; a longer one keeps its
/// end after `…`, as cutting the whole path would.
pub fn bounded_path_up(leaf: Obj, mut name: impl FnMut(Obj) -> String, mut up: impl FnMut(Obj) -> Option<Obj>) -> Box<str> {
    let (mut names, mut bytes, mut at) = (Vec::new(), 0usize, Some(leaf));
    while let Some(o) = at {
        let n = name(o);
        bytes += n.len() + if names.is_empty() { 0 } else { "::".len() };
        names.push(n);
        if bytes > MERGE_PATH_BYTES {
            break;
        }
        at = up(o);
    }
    names.reverse();
    bounded_path(names.join("::"))
}

/// The path of the package `o` in `store`, bounded ([`bounded_path_up`]): the names of the
/// packages it sits in and its own, each without a name by its id.
pub(crate) fn bounded_path_of(store: &Store, o: Obj) -> Box<str> {
    bounded_path_up(o, |p| crate::applications::name_or_id(store, p), |p| crate::commands::package_of(store, p))
}

/// The paths of `route`, each bounded ([`bounded_path_of`]), in at most [`MERGE_ROUTE_BYTES`] bytes
/// together with the arrows between them: its first packages while they fit beside its last, then
/// its last, and how many were left out between. A path is worked out only while there is room.
fn bounded_route(store: &Store, route: &[Obj]) -> (Box<[Box<str>]>, usize) {
    let path = |o: &Obj| bounded_path_of(store, *o);
    let Some((last, before)) = route.split_last() else { return (Box::default(), 0) };
    let last = path(last);
    let mut room = MERGE_ROUTE_BYTES.saturating_sub(last.len());
    let mut kept: Vec<Box<str>> = Vec::new();
    for o in before {
        let p = path(o);
        let needs = p.len() + ARROW.len();
        if needs > room {
            break;
        }
        room -= needs;
        kept.push(p);
    }
    let omitted = before.len() - kept.len();
    kept.push(last);
    (kept.into_boxed_slice(), omitted)
}

/// A merge refused under `key` for breaking `rule`, the packages of `route` named by their paths,
/// bounded ([`bounded_route`]), in the reason and, after the rule's id, in the sentence `message`
/// makes of them, which says how many were left out.
fn merge_violation(store: &Store, (key, rule): (&str, &'static str), route: &[Obj], message: impl FnOnce(&str) -> String) -> CommandError {
    let (route, omitted) = bounded_route(store, route);
    let mut said: Vec<String> = route.iter().map(ToString::to_string).collect();
    if omitted > 0 {
        let packages = if omitted == 1 { "package" } else { "packages" };
        said.insert(said.len() - 1, format!("… and {omitted} more {packages}"));
    }
    let said = message(&said.join(ARROW));
    let why = archforge_engine::MergeViolation { rule, route, omitted };
    refuse(key, format!("{rule}: {said}")).because(Reason::MergeViolation(Box::new(why)))
}

/// A merge refused under `key` because checking its rules reached `limit` (the design's
/// resourceLimit): which limit, the value the check would have reached and the cap. A merge is
/// never stored unchecked, and the same merge reaches the limit again.
fn resource_limit(key: &str, limit: LimitReached) -> CommandError {
    let LimitReached { resource, attempted, cap } = limit;
    let what = resource.counted();
    let message = format!(
        "the merge rules could not all be checked: the check would reach {attempted} {what}, past its cap of {cap}; a merge is never stored unchecked, and trying again reaches the same cap"
    );
    refuse(key, message).because(Reason::ResourceLimit(Box::new(ResourceLimit { resource: resource.word(), attempted, cap })))
}

/// The most findings a merge's answer lists, its first page; its `total` counts them all.
pub const MERGE_PAGE: usize = PAGE_MAX;

/// Every merge rule checked over the merges of `receiving` ([`crate::merge::check`]) as the model
/// stores them once the edit is made, read at `at`, on a budget of its own, with its findings in
/// the findings' order. A broken rule never refuses an edit (owner, 2026-12-03): it is the check's
/// status, `violations`, and its findings. A check that reaches its limits is refused under `key`,
/// and a store that cannot be read fails. A conversion into a merge is checked by it too (AR-871).
pub(crate) fn validated(store: &Store, receiving: Obj, at: Revision, key: &str) -> Result<Checked, CommandError> {
    let mut budget = Budget::new();
    let mut evaluation = Evaluation::new(Checking::StoredModel, at.into(), &mut budget);
    let checked = crate::merge::check(store, receiving, &mut evaluation).and_then(|()| Ok(evaluation.finish()?));
    let mut checked = match checked {
        Ok(checked) => checked,
        Err(MatchingError::Failed(Failed::Limit(limit))) => return Err(resource_limit(key, limit)),
        // Its own budget is never cancelled.
        Err(MatchingError::Failed(Failed::Cancelled)) => return Err(CommandError::new("the merge rules' check was cancelled")),
        Err(MatchingError::Store(invalid)) => return Err(fail(invalid)),
        Err(MatchingError::Unknown(uuid)) => return Err(CommandError::new(format!("the merge rules read {uuid}, which the model does not hold"))),
    };
    order(&mut checked.findings);
    Ok(checked)
}

/// What a merge from `receiving` to `merged` would break of the merge rules about the two packages
/// alone, refused under `key`: a cycle of merges it would close (C1), named by the shortest one,
/// over every merge but `except`, the one checked when it is stored already; else either package
/// holding the other ([`merge_containment`]).
pub(crate) fn merge_problem(store: &Store, (receiving, merged): (Obj, Obj), except: Option<Obj>, key: &str) -> Option<CommandError> {
    if let Some(back) = merge_route(store, merged, receiving, except) {
        let route: Vec<Obj> = std::iter::once(receiving).chain(back).collect();
        let said = |r: &str| format!("the merge would close a cycle of merges, {r}; a package never merges itself, directly or through others");
        return Some(merge_violation(store, (key, MERGE_CYCLE), &route, said));
    }
    merge_containment(store, (receiving, merged), key)
}

/// What a merge from `receiving` to `merged` breaks of the merge rules about where its two packages
/// sit, refused under `key`: the merged package holding the receiving one (C2), or the receiving
/// package holding the merged one (C3), at any depth ([`Store::contains`]).
pub(crate) fn merge_containment(store: &Store, (receiving, merged): (Obj, Obj), key: &str) -> Option<CommandError> {
    if store.contains(merged, receiving) {
        let said = |r: &str| format!("the merged package holds the receiving package ({r}); a package cannot merge a package that holds it");
        return Some(merge_violation(store, (key, MERGE_ANCESTOR), &[receiving, merged], said));
    }
    if store.contains(receiving, merged) {
        let said = |r: &str| format!("the receiving package holds the merged package ({r}); a package cannot merge a package it holds");
        return Some(merge_violation(store, (key, MERGE_DESCENDANT), &[receiving, merged], said));
    }
    None
}

/// The component of each package of `edges`, receiving packages each with the packages it merges,
/// in the graph of merges, by a number of its own: two packages share one exactly when each reaches
/// the other through merges, as two in a cycle of merges do. Tarjan's walk without recursion, each
/// package and each merge taken once, so it costs no more than the merges.
fn components(edges: &BTreeMap<Obj, Vec<Obj>>) -> BTreeMap<Obj, usize> {
    // Each package reached with the order it was reached in and the lowest order it reaches back to.
    let mut low: BTreeMap<Obj, (usize, usize)> = BTreeMap::new();
    let (mut component, mut held, mut open) = (BTreeMap::new(), Vec::new(), BTreeSet::new());
    let reach = |p: Obj, low: &mut BTreeMap<Obj, (usize, usize)>, held: &mut Vec<Obj>, open: &mut BTreeSet<Obj>| {
        let order = low.len();
        low.insert(p, (order, order));
        held.push(p);
        open.insert(p);
    };
    for &start in edges.keys() {
        if low.contains_key(&start) {
            continue;
        }
        reach(start, &mut low, &mut held, &mut open);
        let mut walk = vec![(start, 0usize)];
        while let Some((at, next)) = walk.last_mut() {
            let at = *at;
            if let Some(&to) = edges.get(&at).and_then(|out| out.get(*next)) {
                *next += 1;
                match low.get(&to).copied() {
                    None => {
                        reach(to, &mut low, &mut held, &mut open);
                        walk.push((to, 0));
                    }
                    Some((order, _)) if open.contains(&to) => lower(&mut low, at, order),
                    Some(_) => {}
                }
                continue;
            }
            walk.pop();
            let Some(&(order, reached)) = low.get(&at) else { continue };
            if let Some(&(above, _)) = walk.last() {
                lower(&mut low, above, reached);
            }
            if order == reached {
                let id = component.len();
                while let Some(p) = held.pop() {
                    open.remove(&p);
                    component.insert(p, id);
                    if p == at {
                        break;
                    }
                }
            }
        }
    }
    component
}

/// Lowers the lowest order `p` reaches back to in `low` to `order`, when that is lower.
fn lower(low: &mut BTreeMap<Obj, (usize, usize)>, p: Obj, order: usize) {
    if let Some((_, reached)) = low.get_mut(&p) {
        *reached = (*reached).min(order);
    }
}

/// Where each of some objects sits in the ownership tree, read once, so whether either of two holds
/// the other at any depth ([`Store::contains`]) is answered without walking up again: the moments a
/// walk down the tree of the objects and everything above them enters and leaves each one.
struct Holding(BTreeMap<Obj, (usize, usize)>);

impl Holding {
    /// The places of `objects` and of every object above them, each owner read once however many
    /// objects sit below it, then one walk down from the topmost, without recursion.
    fn of(store: &Store, objects: impl IntoIterator<Item = Obj>) -> Holding {
        let mut owner: BTreeMap<Obj, Option<Obj>> = BTreeMap::new();
        for o in objects {
            let mut at = Some(o);
            // Each object is read once: a chain stops at the first object read before it.
            while let Some(o) = at.filter(|o| !owner.contains_key(o)) {
                at = store.container(o).ok().flatten().map(|(up, _)| up);
                owner.insert(o, at);
            }
        }
        let mut below: BTreeMap<Obj, Vec<Obj>> = BTreeMap::new();
        for (&o, &up) in &owner {
            below.entry(up.unwrap_or(o)).or_default().extend(up.map(|_| o));
        }
        let (mut span, mut clock) = (BTreeMap::new(), 0usize);
        for top in owner.iter().filter(|(_, up)| up.is_none()).map(|(o, _)| *o) {
            let mut walk = vec![(top, 0usize)];
            span.insert(top, (clock, clock));
            while let Some((at, next)) = walk.last_mut() {
                let at = *at;
                clock += 1;
                if let Some(&child) = below.get(&at).and_then(|b| b.get(*next)) {
                    *next += 1;
                    span.insert(child, (clock, clock));
                    walk.push((child, 0));
                } else {
                    walk.pop();
                    if let Some((_, left)) = span.get_mut(&at) {
                        *left = clock;
                    }
                }
            }
        }
        Holding(span)
    }

    /// Whether either of `a` and `b` holds the other at any depth, as [`Store::contains`] says: the
    /// one entered later is left before the other, where one beside the other is left after it. An
    /// object without a place, which only owners that hold one another would leave, as the store
    /// never lets them, holds nothing.
    fn nested(&self, a: Obj, b: Obj) -> bool {
        let (Some(&a), Some(&b)) = (self.0.get(&a), self.0.get(&b)) else { return false };
        let ((_, leave), (_, inner_leave)) = if a.0 <= b.0 { (a, b) } else { (b, a) };
        inner_leave < leave
    }
}

/// What makes `store` an invalid stored model (AR-631): the stored merges [`broken_stored`] finds,
/// the first [`InvalidStoredModel::KEPT`] of them by the rules they break, with how many in all;
/// none when no merge breaks one. The rules about their content never mark a model.
pub fn invalid_stored(store: &Store) -> Option<Box<InvalidStoredModel>> {
    let (broken, total) = broken_stored(store, InvalidStoredModel::KEPT);
    let violations = broken.into_iter().map(|(_, v)| v).collect();
    (total > 0).then(|| Box::new(InvalidStoredModel { violations, total }))
}

/// Every stored merge that breaks a merge rule about its two packages alone, which no edit can make
/// ([`crate::revalidation`]), as a project from an earlier version or edited by hand may hold: a
/// merge in a cycle of merges (C1), or one between two packages of which either holds the other
/// (C2, C3). The first `kept` of them, in the order of their ids, each with the rule it breaks as
/// [`merge_problem`] refuses it with the merge itself left out, as [`merge_status`] reads it, and
/// how many in all, so the invalid-model banner reaches each merge (AR-632) by the one check
/// [`invalid_stored`] marks a model with. A merge that joins no two packages is not checked, as its
/// status is not. The cycles are found in one walk of the merges ([`components`]), and which
/// package holds which in one walk of the packages and their owners ([`Holding`]).
pub fn broken_stored(store: &Store, kept: usize) -> (Vec<(Obj, MergeViolation)>, usize) {
    let merges = store.alive().filter(|m| store.class_of(*m).ok() == Some(PACKAGE_MERGE));
    let merges: Vec<(Obj, (Obj, Obj))> = merges.filter_map(|m| Some((m, crate::figures::ends(store, m)?))).collect();
    let mut edges: BTreeMap<Obj, Vec<Obj>> = BTreeMap::new();
    for &(_, (receiving, merged)) in &merges {
        edges.entry(receiving).or_default().push(merged);
        edges.entry(merged).or_default();
    }
    let component = components(&edges);
    let cycle = |r: Obj, m: Obj| component.get(&r).is_some_and(|c| component.get(&m) == Some(c));
    let holding = Holding::of(store, edges.keys().copied());
    let broken = merges.into_iter().filter(|&(_, (r, m))| cycle(r, m) || holding.nested(r, m));
    let mut broken: Vec<(Option<Uuid>, Obj, (Obj, Obj))> = broken.map(|(m, ends)| (store.uuid(m).ok(), m, ends)).collect();
    broken.sort_unstable();
    let violation = |&(_, m, ends): &(Option<Uuid>, Obj, (Obj, Obj))| match merge_problem(store, ends, Some(m), "")?.reason? {
        Reason::MergeViolation(v) => Some((m, *v)),
        _ => None,
    };
    (broken.iter().take(kept).filter_map(violation).collect(), broken.len())
}

/// The status of a merge whose rules about what its packages hold are not checked: not fully
/// verified, as agents read [`crate::effective::Status::NotFullyVerified`].
pub(crate) const UNVERIFIED: &str = "notFullyVerified";

/// The revision a check whose findings are not kept reads, none of a session's: such a check
/// answers only a status, or whether it finishes, never a finding.
pub(crate) const UNKEPT: Revision = Revision { history: 0, revision: 0 };

/// What a stored merge's status is read with ([`merge_status`]): the checks the view keeps for the
/// model ([`archforge_diagram::KeptResult`]), the revision the call reads, and the parameter a
/// check that reaches its limits is refused under.
pub(crate) struct Checks<'k> {
    kept: &'k mut KeptResult,
    at: Revision,
    key: &'static str,
}

impl<'k> Checks<'k> {
    /// Statuses read from `kept` at `at`, a check past its limits refused under `key`.
    pub(crate) fn new(kept: &'k mut KeptResult, at: Revision, key: &'static str) -> Checks<'k> {
        Checks { kept, at, key }
    }

    /// The merge rules checked over the merges of `receiving` ([`validated`]) as `kept` holds them
    /// for the model as it is now, or checked now and kept beside those of other receiving
    /// packages, so one model's package is checked once, however many reads ask (AR-628).
    pub(crate) fn of(&mut self, store: &Store, receiving: Obj) -> Result<Arc<Checked>, CommandError> {
        let at = (self.at.history, store.changes(), receiving);
        if let Some(checked) = self.kept.get::<Checked>(at) {
            return Ok(checked);
        }
        let checked = Arc::new(validated(store, receiving, self.at, self.key)?);
        self.kept.keep(at, Arc::clone(&checked));
        Ok(checked)
    }
}

/// The validation status of the stored merge `m`, as agents read it ([`crate::effective::Status`]):
/// `violations` when it breaks a merge rule about its two packages alone ([`merge_problem`]), the
/// merge itself left out of the cycle it is checked for, as a project from an earlier version or
/// edited by hand may hold; else the status of every merge rule checked over its receiving
/// package's merges as the model stores them now ([`Checks::of`]), as `uml.package-merge.add`
/// answers it, never one kept from another model. A merge that joins no two packages is not
/// checked, [`UNVERIFIED`]; a check that reaches its limits is refused.
pub(crate) fn merge_status(store: &Store, checks: &mut Checks<'_>, m: Obj) -> Result<&'static str, CommandError> {
    let Some(ends) = crate::figures::ends(store, m) else { return Ok(UNVERIFIED) };
    if merge_problem(store, ends, Some(m), checks.key).is_some() {
        return Ok("violations");
    }
    Ok(checks.of(store, ends.0)?.outcome.status().word())
}

/// A merge's finding as agents read it: [`crate::findings::Finding::json`] without `inspected`,
/// the revision it was read at, which a merge's answer cannot name ([`merge_validation`]); its pages
/// give it alike, so one listing continues the other.
fn finding_json(f: &Finding) -> Json {
    let mut finding = f.json();
    finding.as_object_mut().map(|fields| fields.remove("inspected"));
    finding
}

/// The validation `checked` gives a merge: its status ([`crate::effective::Status`] as agents read
/// it), the `total` of its findings and the first [`MERGE_PAGE`] of them, `findings`, in the
/// findings' order, as a merge's answer and a conversion into a merge (AR-871) give it. Each
/// finding gives its rule, status, subjects and paths; the revision it was read at is the one the
/// call makes, which no token names before the call ends, so it is left out.
pub(crate) fn merge_validation(checked: &Checked) -> Json {
    let page = checked.findings.iter().take(MERGE_PAGE).map(finding_json);
    json!({ "status": checked.outcome.status().word(), "total": checked.findings.len(), "findings": page.collect::<Vec<Json>>() })
}

/// [`merge_validation`] of the merge `m` as `store` holds it at the end of the call, in the
/// session's `history`, with `next_cursor` when its findings pass the first page (AR-628): the
/// cursor `uml.package-merge.findings` continues from, bound to the model as the call leaves it.
pub(crate) fn merge_validation_of(store: &Store, history: u64, m: Obj, checked: &Checked) -> Result<Json, CommandError> {
    let mut validation = merge_validation(checked);
    if checked.findings.len() > MERGE_PAGE
        && let Some(fields) = validation.as_object_mut()
    {
        let id = store.uuid(m).map_err(fail)?;
        fields.insert("next_cursor".into(), Cursor::at(store, history, id, MERGE_PAGE).word().into());
    }
    Ok(validation)
}

/// The merge's answer: its id, its two packages and its validation as `checked` gives it, read in
/// the session's `history` ([`merge_validation_of`]).
fn merge_answer(store: &Store, history: u64, m: Obj, (receiving, merged): (Obj, Obj), checked: &Checked) -> R {
    let mut out = json!({
        "id": uuid_of(store, m)?,
        "receiving_package": uuid_of(store, receiving)?,
        "merged_package": uuid_of(store, merged)?,
    });
    if let (Some(fields), Json::Object(validation)) = (out.as_object_mut(), merge_validation_of(store, history, m, checked)?) {
        fields.extend(validation);
    }
    Ok(out)
}

/// [`merge_answer`] for the merge `m`, with how the call came to it, its `outcome`, and its
/// `candidates` (AR-611), as [`answer_with`] gives an import's.
fn merge_answer_with(store: &Store, (history, m): (u64, Obj), ends: (Obj, Obj), checked: &Checked, outcome: &str, candidates: Vec<Json>) -> R {
    let mut out = merge_answer(store, history, m, ends, checked)?;
    if let Some(fields) = out.as_object_mut() {
        fields.insert("outcome".into(), outcome.into());
        fields.insert("candidates".into(), candidates.into());
    }
    Ok(out)
}

/// `uml.package-merge.add`: the receiving package merges the merged package, on the revision its
/// caller read. Its ends are checked as an import's are, a package merging itself refused as
/// [`Reason::Itself`]; a cycle of merges it would close, or either package holding the other, is
/// refused as [`Reason::MergeViolation`], naming the rule and the packages that show it. Then every
/// other merge rule is checked with the new merge stored ([`validated`]), and none of them refuses
/// it (owner, 2026-12-03): only a check that reaches its limits is refused, as
/// [`Reason::ResourceLimit`], with nothing stored and no undo step. The merge is one undo step,
/// held by the receiving package and selected; the answer gives its id, its two packages, its
/// status, no violations, not fully verified or violations, and its findings ([`merge_answer`]),
/// with `next_cursor` past the first page, which `uml.package-merge.findings` continues (AR-628).
///
/// A merge that joins the two packages in that order already is reused rather than repeated
/// (AR-611), as an import is and as Archforge's rule, not UML's, once every check a new one meets
/// has passed: one is selected with nothing changed and no undo step, answered with its rules
/// checked as the model stores it; several make the caller choose one, under `existing`, with nothing changed, each
/// candidate with its stored validation status ([`merge_status`]) as its detail; a choice that no longer joins the two is refused,
/// naming those that do. Every result has `id`, null only while a choice is needed, its `outcome`
/// and its `candidates`, as `uml.package-import.add`'s.
///
/// With a diagram and two of its nodes, `source` showing the receiving package and `target` the
/// merged one, the merge is shown there too, as an import is (AR-870): a new one gets its line, in
/// the same undo step; one reused that the diagram shows is selected with nothing changed
/// (`selected`), and one it does not show gets its line and nothing else (`appearanceAdded`). Each
/// candidate then says whether the diagram showed it (`shown`). Nodes that do not show the two
/// packages are refused as `diagram.connect` refuses them, with nothing changed. A line is no part
/// of what the merge rules read, so the answer's validation is the same with a diagram or without.
fn package_merge_add(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let receiving = merge_end(ctx.doc, p, "receiving_package", End::Source)?;
    let merged = merge_end(ctx.doc, p, "merged_package", End::Target)?;
    if receiving == merged {
        let why = Reason::Itself { relationship: "package merge", kind: "package" };
        return Err(refuse("merged_package", "a package cannot merge itself").because(why));
    }
    let ends = (receiving, merged);
    if let Some(refused) = merge_problem(ctx.doc, ends, None, "merged_package") {
        return Err(refused);
    }
    let at = match crate::matches::reuse(ctx, Kind::PackageMerge, p, ends, ["receiving_package", "merged_package"])? {
        Reuse::Reused { relationship, outcome, candidate } => {
            let checked = kept_check(ctx, receiving, "merged_package")?;
            return merge_answer_with(ctx.doc, (ctx.revision().history, relationship), ends, &checked, outcome, vec![candidate]);
        }
        Reuse::Choice(candidates) => return Ok(json!({ "id": Json::Null, "outcome": "choiceRequired", "candidates": candidates })),
        Reuse::New(at) => at,
    };
    let m = new_merge(ctx.doc, ends)?;
    // The line's check needs the merge; a line refused fails the call, which the engine rolls
    // back whole, the new merge with it. A line is no part of the model the merge rules read.
    if let Some(at) = at {
        archforge_diagram::commands::draw_line(&*ctx.view, ctx.doc, at, m)?;
    }
    let checked = validated(ctx.doc, receiving, ctx.revision(), "merged_package")?;
    ctx.view.selection = vec![m];
    merge_answer_with(ctx.doc, (ctx.revision().history, m), ends, &checked, "created", Vec::new())
}

/// A new merge of `merged` held by `receiving`: the one place a merge is made, by
/// `uml.package-merge.add` and by a conversion applied (AR-712). Its ends and the merge rules are
/// checked by the caller.
pub(crate) fn new_merge(store: &mut Store, (receiving, merged): (Obj, Obj)) -> Result<Obj, CommandError> {
    let m = store.create(PACKAGE_MERGE).map_err(fail)?;
    store.set(m, package_merge::MERGED_PACKAGE, Value::Ref(merged)).map_err(fail)?;
    store.push(receiving, package::PACKAGE_MERGE, Value::Ref(m)).map_err(fail)?;
    Ok(m)
}

/// `uml.package-merge.set`: the merge under `relationship` changed on the revision its caller
/// read, keeping its id (AR-611): its receiving package, which then holds it in the old one's
/// place, and its merged package, each left out kept. Its ends are checked as a new merge's are,
/// the merge itself left out of the cycle it is checked for, so a merge a project holds that
/// breaks C1, C2 or C3 is refused until a change mends it; a loaded merge's end that stays and is
/// no package of the model is refused under `relationship`, as an import's is. Moved onto the two
/// packages another merge joins in the same direction, it is refused, naming that one. Every other
/// merge rule is then checked with the change made, as for a merge added ([`validated`]), a change
/// of nothing too: a broken one is answered, never refused, and a check that reaches its limits is
/// refused under the parameter that names a refusal. Its lines follow its
/// ends. The merge is selected; a change of nothing leaves no undo step. The answer is
/// `uml.package-merge.add`'s for a merge added, without `outcome` and `candidates`.
fn package_merge_set(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let key = "relationship";
    let m = id_of(ctx.doc, p, key, PACKAGE_MERGE, "a package merge")?;
    let (receiving, merged) = crate::figures::ends(ctx.doc, m).ok_or_else(|| refuse(key, "the package merge joins no two packages"))?;
    let end = |doc: &Store, k, e, kept| if p.str(k).is_some() { merge_end(doc, p, k, e) } else { Ok(kept) };
    let to_receiving = end(ctx.doc, "receiving_package", End::Source, receiving)?;
    let to_merged = end(ctx.doc, "merged_package", End::Target, merged)?;
    let ends = [(to_receiving, "receiving_package", End::Source), (to_merged, "merged_package", End::Target)];
    kept_ends(ctx.doc, ("package merge", "merge"), ends)?;
    // The parameter of the end that moved names a refusal; with none moved, the merge does.
    let at = if to_merged != merged {
        "merged_package"
    } else if to_receiving != receiving {
        "receiving_package"
    } else {
        key
    };
    if to_receiving == to_merged {
        let why = Reason::Itself { relationship: "package merge", kind: "package" };
        return Err(refuse(at, "a package cannot merge itself").because(why));
    }
    if let Some(refused) = merge_problem(ctx.doc, (to_receiving, to_merged), Some(m), at) {
        return Err(refused);
    }
    let moved = (to_receiving, to_merged) != (receiving, merged);
    // Another merge of the same two packages, the same way round, would be repeated by the move.
    if moved && let Some(&other) = existing_matches(ctx.doc, Kind::PackageMerge, to_receiving, to_merged).first() {
        let message = format!("the package merge {} joins these two packages this way already; select that one instead", uuid_of(ctx.doc, other)?);
        // A merge has no name: the refusal's words give its packages as its line runs.
        let existing = format!("{} → {}", name_of(ctx.doc, to_receiving), name_of(ctx.doc, to_merged)).into();
        return Err(refuse(key, message).because(Reason::ConnectionExists { relationship: "package merge", existing }));
    }
    if to_receiving != receiving {
        ctx.doc.remove_value(receiving, package::PACKAGE_MERGE, &Value::Ref(m)).map_err(fail)?;
        ctx.doc.push(to_receiving, package::PACKAGE_MERGE, Value::Ref(m)).map_err(fail)?;
    }
    ctx.doc.set(m, package_merge::MERGED_PACKAGE, Value::Ref(to_merged)).map_err(fail)?;
    // Only a move redraws, as an import's does.
    if moved {
        crate::relations::follow_ends(ctx.doc, m)?;
    }
    let checked = validated(ctx.doc, to_receiving, ctx.revision(), at)?;
    ctx.view.selection = vec![m];
    merge_answer(ctx.doc, ctx.revision().history, m, (to_receiving, to_merged), &checked)
}

/// The cursor under `cursor`, read in the session's `history` (AR-628): refused when it is no
/// cursor's, and as [`Reason::ExpiredResult`] when the model changed since it was given, or it was
/// given in another session, whatever the change did, the merge it pages removed among it; so no
/// page of what the model holds now is answered under it.
fn current_cursor(store: &Store, history: u64, word: &str) -> Result<Cursor, CommandError> {
    let key = "cursor";
    let cursor = Cursor::read(word)
        .ok_or_else(|| refuse(key, "this is no cursor a merge's findings gave; pass one back as it was given, or leave it out for the first page"))?;
    if !cursor.current(store, history) {
        let said = "expiredResult: the model has changed since this cursor was given, so the pages it continued are gone; list the findings again without a cursor";
        return Err(refuse(key, said).because(Reason::ExpiredResult));
    }
    Ok(cursor)
}

/// The merge rules checked over the merges of `receiving` ([`validated`], refused under `key`), as
/// the view kept them for the model as it is now, or checked now and kept ([`Checks::of`]), so the
/// pages of one model check each package once, however their pages interleave (AR-628).
fn kept_check(ctx: &mut C<'_>, receiving: Obj, key: &'static str) -> Result<Arc<Checked>, CommandError> {
    let at = ctx.revision();
    Checks::new(&mut ctx.view.kept, at, key).of(ctx.doc, receiving)
}

/// `uml.package-merge.findings`: a page of the findings of the merge under `relationship`
/// (AR-628), every merge rule checked over its receiving package's merges as the model stores
/// them, as `uml.package-merge.add` checks them ([`validated`]), once for every page of the same
/// model ([`kept_check`]); it changes no model. The page starts at the first finding, or where
/// `cursor` says, a cursor that a merge's answer or an earlier page gave, checked before the merge
/// is looked up ([`current_cursor`]) and refused when it pages another merge; it holds at most
/// `page_size` findings, in the findings' order, each as a merge's answer gives it. The answer
/// gives the merge's id, its `status`, the `total` of its findings, the page's `offset` in that
/// order and `page_size`, the page, and `next_cursor` while findings follow it. A cursor that
/// points past the findings is no cursor a page gave.
fn package_merge_findings(ctx: &mut C<'_>, p: &Params) -> R {
    let key = "relationship";
    let history = ctx.revision().history;
    let cursor = p.str("cursor").map(|word| current_cursor(ctx.doc, history, word)).transpose()?;
    let m = id_of(ctx.doc, p, key, PACKAGE_MERGE, "a package merge")?;
    let id = ctx.doc.uuid(m).map_err(fail)?;
    let offset = match cursor {
        Some(cursor) if cursor.subject != id => {
            let said = "this cursor pages the findings of another merge; pass it with that merge, or leave it out for this merge's first page";
            return Err(refuse("cursor", said));
        }
        Some(cursor) => cursor.offset,
        None => 0,
    };
    let (receiving, _) = crate::figures::ends(ctx.doc, m).ok_or_else(|| refuse(key, "the package merge joins no two packages"))?;
    let checked = kept_check(ctx, receiving, key)?;
    let size = p.integer("page_size").and_then(|n| usize::try_from(n).ok());
    let size = size.ok_or_else(|| refuse("page_size", format!("a page holds 1 to {PAGE_MAX} findings")))?;
    let rest = match checked.findings.get(offset..) {
        Some(rest) if offset == 0 || !rest.is_empty() => rest,
        _ => return Err(refuse("cursor", "this cursor points past the merge's findings, which no page gave; leave it out for the first page")),
    };
    let page: Vec<Json> = rest.iter().take(size).map(finding_json).collect();
    let mut out = json!({
        "relationship": id.to_string(),
        "status": checked.outcome.status().word(),
        "total": checked.findings.len(),
        "offset": offset,
        "page_size": size,
        "findings": page,
    });
    let next = offset.saturating_add(size);
    if next < checked.findings.len()
        && let Some(fields) = out.as_object_mut()
    {
        fields.insert("next_cursor".into(), Cursor::at(ctx.doc, history, id, next).word().into());
    }
    Ok(out)
}

/// Relating packages' commands.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.package-import.add",
            "Add package import",
            &["Package import"],
            None,
            concat!(
                "importing_package: string; the id of the package that imports, which holds the import; a package of the model, never a classifier, a profile or UML's own library\n",
                "imported_package: string; the id of the package whose members it imports; a package of the model, never the importing package itself\n",
                "visibility: string, public|private; public («import») passes the imported members onward to what imports the importing package, private («access») keeps them to it; an import reused keeps its own\n",
                "existing: string?; the id of the package import to reuse among the candidates a call gave, one that joins the importing package to the imported package in that order; refused when it no longer does (removed or changed since), naming the ones that do; left out or null, a single import that joins them already is reused, several give outcome choiceRequired, with nothing changed, and none adds one\n",
                "diagram: string?; the id of a diagram to show the import on as well, between the nodes source and target: an import added gets its line there, in the same undo step; one reused that the diagram shows is selected with nothing changed (outcome selected), and one it does not show gets its line there and nothing else (outcome appearanceAdded), its visibility kept; with it, each candidate has shown, whether the diagram showed it before the call; left out or null, no line is drawn\n",
                "source: string?; with diagram, the id of the diagram's node that shows the importing package; refused as diagram.connect refuses it, with nothing changed\n",
                "target: string?; with diagram, the id of the diagram's node that shows the imported package; refused as diagram.connect refuses it, with nothing changed\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
            ),
            has_packages,
            package_import_add
        ),
        cmd!(
            "uml.package-import.set",
            "Set package import",
            &["Package import"],
            None,
            concat!(
                "relationship: string; the package import's id, which it keeps; every field left out keeps its value\n",
                "visibility: string?, public|private; public («import») passes the imported members onward, private («access») keeps them to the importing package; left out, kept\n",
                "importing_package: string?; the package that imports instead, which then holds the import; a package of the model, never a classifier, a profile or UML's own library; left out, kept\n",
                "imported_package: string?; the package imported instead; a package of the model, never the importing package itself; left out, kept; the two never the importing and imported package of another import, refused naming that one\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
            ),
            has_packages,
            package_import_set
        ),
        cmd!(
            "uml.package-merge.add",
            "Add package merge",
            &["Package merge"],
            None,
            concat!(
                "receiving_package: string; the id of the package that merges, which holds the merge; a package of the model, never a classifier, a profile or UML's own library\n",
                "merged_package: string; the id of the package it merges; a package of the model, never the receiving package itself, one that merges the receiving package directly or through other merges (merge.general.C1), one that holds it (C2) or one it holds (C3), however deep; another merge rule broken is answered in status and findings, never refused, but a check that reaches its limits is refused (ResourceLimit)\n",
                "existing: string?; the id of the package merge to reuse among the candidates a call gave, one that merges the merged package into the receiving package; refused when it no longer does (removed or changed since), naming the ones that do; left out or null, a single merge that joins them already is reused, several give outcome choiceRequired, with nothing changed, and none adds one; each candidate's detail gives its status\n",
                "diagram: string?; the id of a diagram to show the merge on as well, between the nodes source and target: a merge added gets its line there, in the same undo step; one reused that the diagram shows is selected with nothing changed (outcome selected), and one it does not show gets its line there and nothing else (outcome appearanceAdded); with it, each candidate has shown, whether the diagram showed it before the call; the merge's status and findings are the same with it or without; left out or null, no line is drawn\n",
                "source: string?; with diagram, the id of the diagram's node that shows the receiving package; refused as diagram.connect refuses it, with nothing changed\n",
                "target: string?; with diagram, the id of the diagram's node that shows the merged package; refused as diagram.connect refuses it, with nothing changed\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
            ),
            has_packages,
            package_merge_add
        ),
        cmd!(
            "uml.package-merge.set",
            "Set package merge",
            &["Package merge"],
            None,
            concat!(
                "relationship: string; the package merge's id, which it keeps; every field left out keeps its value; refused while the merge breaks merge.general.C1, C2 or C3 after the change, or checking the other merge rules reaches its limits (ResourceLimit); another merge rule broken is answered, never refused\n",
                "receiving_package: string?; the package that merges instead, which then holds the merge; a package of the model, never a classifier, a profile or UML's own library; left out, kept\n",
                "merged_package: string?; the package merged instead; a package of the model, never the receiving package itself, one that merges the receiving package directly or through other merges (merge.general.C1), one that holds it (C2) or one it holds (C3), however deep; left out, kept; the two never the receiving and merged package of another merge, refused naming that one\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
            ),
            has_packages,
            package_merge_set
        ),
        cmd!(
            query "uml.package-merge.findings",
            "List package merge findings",
            &["Package merge"],
            None,
            concat!(
                "relationship: string; the package merge's id; its findings are those of every merge rule checked over its receiving package's merges as the model stores them, as uml.package-merge.add checks them, in the findings' order: by their first path, then by their subjects\n",
                "cursor: string?; the next_cursor a merge's answer or an earlier page gave, passed back as it was given, to continue from there; refused when it is no such cursor or one of another merge, and as ExpiredResult when the model changed since it was given (an undo or a redo included) or it was given in another session; left out or null, the first page\n",
                "page_size: integer = 100, 1..100; the most findings the page holds"
            ),
            has_packages,
            package_merge_findings
        ),
    ]
}
