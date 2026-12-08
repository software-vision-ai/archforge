//! UML's answers to an agent's calls of its control methods (ADR 0006; the list is
//! `archforge_uml::methods`), through the shell's agent hook: a request for a package's effective
//! contents as the project shows them (the version shown, else current work), how it stands, and
//! its cancel. Each answers at once on the worker the view uses ([`super::worker`]), which it
//! starts, reads or cancels and never waits for; none changes the model, its revision or its undo
//! history. The agents' requests are kept apart from the window's ([`Requester::Agent`]), so
//! neither replaces the other. Each frame the hook looks after a request pending
//! ([`super::poll`]), so its result is published and its deadline falls due when only an agent
//! asked and no input comes.
//!
//! A request answers pending, ready (from the project's cache at once) or failed. A status or a
//! cancel of a request the worker no longer holds (never made there, replaced, or dropped with its
//! session generation) is refused as `expiredResult`. A failure reads with the design's word for
//! it: `resourceLimit`, `deadlineExceeded`, `cancelled`, `unresolvedNamespaceResolution`,
//! `invalidStoredModel` (a request on a model invalid as stored, failed at once with nothing run,
//! as the view's request is: [`super::request`]; or a type reference to no element in what the
//! result would hold) or `expiredResult` (the project came to show another state than the request
//! was made for).
//!
//! A ready request's members, findings and sources are read a page at a time (398-K2), with the
//! cursors of `archforge_uml::effective::pages` (398-G), from its result as the project's cache
//! keeps it ([`kept`]): never from another result, and refused as `expiredResult` once the project
//! no longer holds the request, shows another revision or version, or keeps the result no more.

use std::collections::HashMap;
use std::sync::Arc;

use archforge_engine::{CommandError, InvalidStoredModel, MergeViolation, Reason, ResourceLimit};
use archforge_mof::{Store, TypeRef, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::notation_ui::Agent;
use archforge_uml::effective::pages::{self, List, Page, Refusal, ResultCursor, SourceRoute};
use archforge_uml::effective::{EffectiveResult, Inspected, LocalKey, Record, ResolveError, ResultContext};
use archforge_uml::limits::{Budget, LimitReached, Limits, Stopped};
use archforge_uml::methods::{EFFECTIVE_CANCEL, EFFECTIVE_FINDINGS, EFFECTIVE_MEMBERS, EFFECTIVE_REQUEST, EFFECTIVE_SOURCES, EFFECTIVE_STATUS};
use archforge_uml::pages::PAGE_MAX;
use serde_json::{Value, json};

use super::cache::Published;
use super::worker::{Failure, Progress, Requester, Worker};
use crate::uml_state::{uml, uml_mut};

/// What a call answers.
type Answer = Result<Value, CommandError>;

/// UML's answer to `agent`: a call of one of its methods answered, none for another method; a
/// frame publishes what finished and checks the deadline of each request pending, if any, and
/// answers none.
pub fn answer(cx: &mut Ctx<'_>, egui: &egui::Context, agent: Agent<'_>) -> Option<Answer> {
    let (method, params) = match agent {
        Agent::Frame => {
            if uml(cx.notation_states).is_some_and(|state| Requester::ALL.into_iter().any(|by| state.effective.pending(by).is_some())) {
                super::poll(cx, egui);
            }
            return None;
        }
        Agent::Call { method, params } => (method, params),
    };
    Some(match method {
        EFFECTIVE_REQUEST => request(cx, egui, params),
        EFFECTIVE_STATUS => {
            super::poll(cx, egui);
            held(cx, params).and_then(|(worker, n)| state(worker, n))
        }
        EFFECTIVE_CANCEL => cancel(cx, params),
        EFFECTIVE_MEMBERS => page(cx, egui, params, List::Members),
        EFFECTIVE_FINDINGS => page(cx, egui, params, List::Findings),
        EFFECTIVE_SOURCES => page(cx, egui, params, List::Sources),
        _ => return None,
    })
}

/// `uml.package.effective.request`: the package under `package`, a package of the model shown,
/// asked for as the project shows it; or, with `request`, that earlier request as it stands, while
/// the worker holds it for this package as shown now, starting nothing.
fn request(cx: &mut Ctx<'_>, egui: &egui::Context, params: &Value) -> Answer {
    let store = cx.session.as_ref().ok_or_else(no_project)?.doc();
    let word = params.get("package").and_then(Value::as_str).unwrap_or_default();
    let package = Uuid::parse(word).filter(|id| {
        store.by_uuid(*id).is_some_and(|o| store.class_of(o).is_ok_and(|c| store.universe().conforms(c, TypeRef::Class(archforge_uml::PACKAGE))))
    });
    let package = package
        .ok_or_else(|| CommandError::about("package", "no package of the model shown has this id; uml.package.list gives the packages' ids"))?;
    if let Some(earlier) = params.get("request") {
        let n = earlier.as_u64().unwrap_or_default();
        let shown = super::shown(&cx.cx_ref()).map(|(project, inspected)| ResultContext { project, inspected, package });
        let worker = &uml(cx.notation_states).ok_or_else(no_uml)?.effective;
        if shown.is_none() || worker.context(n) != shown.as_ref() {
            let said = format!("expiredResult: request {n} is not held for this package as the project shows it now; leave request out to ask anew");
            return Err(CommandError::about("request", said).because(Reason::ExpiredResult));
        }
        return state(worker, n);
    }
    let n = super::request(cx, egui, Requester::Agent, package).ok_or_else(no_uml)?;
    state(&uml(cx.notation_states).ok_or_else(no_uml)?.effective, n)
}

/// `uml.package.effective.cancel`: the request under `request` cancelled while it is pending, its
/// job's cancel flag set; one already answered stays as it was. Gives how it stands then.
fn cancel(cx: &mut Ctx<'_>, params: &Value) -> Answer {
    let (_, n) = held(cx, params)?;
    let worker = &mut uml_mut(cx.notation_states).ok_or_else(no_uml)?.effective;
    worker.cancel(n);
    state(worker, n)
}

/// `uml.package.effective.members`, `.findings` and `.sources`: the page of `list` of the result
/// of the request under `request` ([`kept`]) at `cursor`, or the first, of at most `page_size`
/// entries, as `archforge_uml::effective::pages` gives it ([`page_json`]). The sources are those
/// of the result a sources cursor is of, by its place among the result's keys, each page walked
/// within the whole work budget: a page a cap cut short with no route found gives no next cursor,
/// which would only walk to the same cut again.
fn page(cx: &mut Ctx<'_>, egui: &egui::Context, params: &Value, list: List) -> Answer {
    let (n, published) = kept(cx, egui, params)?;
    let store = cx.session.as_ref().ok_or_else(no_project)?.doc();
    let result = &published.result;
    let cursor = params.get("cursor").and_then(Value::as_str);
    let size = params.get("page_size").and_then(Value::as_u64).map_or(0, |size| usize::try_from(size).unwrap_or(usize::MAX));
    match list {
        List::Members => {
            let page = pages::members(result, n, cursor, size).map_err(refused)?;
            let handles = sources_handles(result, n, page.entries.iter().map(|record| &*record.key));
            Ok(page_json(n, "members", page, |record| member_json(store, record, handles.get(&*record.key))))
        }
        List::Findings => Ok(page_json(n, "findings", pages::findings(result, n, cursor, size).map_err(refused)?, |f| f.json())),
        List::Sources => {
            let of = cursor.and_then(ResultCursor::read).and_then(|c| result.keys().nth(usize::try_from(c.subject).ok()?));
            let page = pages::sources(result, n, of.ok_or_else(|| refused(Refusal::ExpiredResult))?, cursor, size, &mut Budget::new());
            let mut page = page.map_err(refused)?;
            if !page.complete && page.entries.is_empty() {
                page.next = None;
            }
            Ok(page_json(n, "sources", page, |route| source_json(&route)))
        }
    }
}

/// The request under `request` and its result, for a page: held and ready, resolved for what the
/// project shows now, and kept by the project's cache as the model is now ([`Worker::kept`]). A
/// request the project no longer holds, one resolved for another revision or version than it
/// shows (an edit since included), and one whose result the cache keeps no more (evicted, or left
/// behind by an Undo and a Redo) are refused as `expiredResult`; one pending has no pages yet, and
/// one failed none, refused with its failure's reason.
fn kept(cx: &mut Ctx<'_>, egui: &egui::Context, params: &Value) -> Result<(u64, Arc<Published>), CommandError> {
    super::poll(cx, egui);
    let (worker, n) = held(cx, params)?;
    let context = match worker.progress(n) {
        Progress::Pending => {
            let said = format!("request {n} is still pending, so it has no pages yet; ask uml.package.effective.status until it is ready");
            return Err(CommandError::about("request", said));
        }
        Progress::Failed(failure) => {
            let (reason, why) = failed(failure);
            let said = match reason.as_ref().and_then(Reason::word) {
                Some(word) => format!("{word}: request {n} failed, so it has no pages: {why}"),
                None => format!("request {n} failed, so it has no pages: {why}"),
            };
            return Err(CommandError { reason, ..CommandError::about("request", said) });
        }
        Progress::Ready(_) | Progress::Unknown => worker.context(n).cloned(),
    };
    let expired = |why: String| {
        CommandError::about("request", format!("expiredResult: {why}; ask uml.package.effective.request again")).because(Reason::ExpiredResult)
    };
    let shown = super::shown(&cx.cx_ref());
    let context = context.filter(|c| shown.is_some_and(|(project, inspected)| (project, inspected) == (c.project, c.inspected.clone())));
    let context = context.ok_or_else(|| expired(format!("request {n} was resolved for another revision or version than the project shows now")))?;
    let store = cx.session.as_ref().ok_or_else(no_project)?.doc();
    let worker = &mut uml_mut(cx.notation_states).ok_or_else(no_uml)?.effective;
    let published = worker.kept(&context, store).ok_or_else(|| expired(format!("the project no longer keeps the result of request {n}")))?;
    Ok((n, published))
}

/// A page refused: a size outside 1 to [`PAGE_MAX`] under `page_size`; a cursor that does not
/// read, or is of another request, revision or result, or points past its list, as
/// `expiredResult`; and one of another list.
fn refused(refusal: Refusal) -> CommandError {
    let said = match refusal {
        Refusal::PageSize => return CommandError::about("page_size", format!("a page holds 1 to {PAGE_MAX} entries")),
        Refusal::ExpiredResult => {
            "expiredResult: this cursor continues no page of this request's result: it does not read, is of another request or revision, or points past the list; start again from the handles uml.package.effective.status gives"
        }
        Refusal::OtherList => "this cursor pages another list of the result; pass it to the method of its list",
    };
    let refused = CommandError::about("cursor", said);
    match refusal.reason() {
        Some(reason) => refused.because(reason),
        None => refused,
    }
}

/// The handle of the first page of the sources of each of `keys` in `result`, resolved for request
/// `n`: a sources cursor at the place among the result's keys of the first key equal to it, where
/// `pages::sources` looks for it.
fn sources_handles<'a>(result: &EffectiveResult, n: u64, keys: impl Iterator<Item = &'a LocalKey>) -> HashMap<&'a LocalKey, String> {
    let mut places: HashMap<&LocalKey, Option<u64>> = keys.map(|key| (key, None)).collect();
    for (at, key) in (0u64..).zip(result.keys()) {
        if let Some(place @ None) = places.get_mut(&**key) {
            *place = Some(at);
        }
    }
    let handle = |subject| ResultCursor { context: result.header.context.clone(), request: n, list: List::Sources, subject, offset: 0 }.word();
    places.into_iter().filter_map(|(key, at)| Some((key, handle(at?)))).collect()
}

/// A page as agents read it, in the shape of a merge's findings: the `request`, the `total`,
/// whether it is `complete`, the page's `offset` and `page_size`, its entries under `name` as
/// `entry` gives each, and `next_cursor` while entries follow or may follow.
fn page_json<T>(n: u64, name: &str, page: Page<T>, entry: impl FnMut(T) -> Value) -> Value {
    let mut out = json!({ "request": n, "total": page.total, "complete": page.complete, "offset": page.offset, "page_size": page.size });
    out[name] = page.entries.into_iter().map(entry).collect();
    if let Some(next) = page.next {
        out["next_cursor"] = json!(next.word());
    }
    out
}

/// A member as agents read it: its `names`, `metatype`, owning `path`, `origins` (`local`,
/// `imported`, `merged`), the ids of its authored `sources` and, as `pages.sources`, the handle of
/// the first page of its sources.
fn member_json(store: &Store, record: &Record, sources: Option<&String>) -> Value {
    let o = record.origins;
    let origins = [(o.local, "local"), (o.imported, "imported"), (o.merged, "merged")].into_iter().filter_map(|(is, word)| is.then_some(word));
    json!({
        "names": &*record.names,
        "metatype": store.universe().class_name(record.key.metatype()),
        "path": record.path.to_string(),
        "origins": origins.collect::<Vec<_>>(),
        "sources": ids(record.key.sources()),
        "pages": { "sources": sources },
    })
}

/// One route of a source as agents read it: the source's id, its `package`'s, its `path`, the
/// revision it was `inspected` at, as a finding gives it, and its `route`, the ids of the imports
/// and merges from the receiving package to its package, in order.
fn source_json(route: &SourceRoute<'_>) -> Value {
    let s = route.source;
    let inspected = match &s.inspected {
        Inspected::Working { history, revision } => json!({ "history": history, "revision": revision }),
        Inspected::Version { commit } => json!({ "commit": &**commit }),
    };
    json!({ "source": s.source.to_string(), "package": s.package.to_string(), "path": s.path.to_string(), "inspected": inspected, "route": ids(&route.route) })
}

/// `ids` as agents read them.
fn ids(ids: &[Uuid]) -> Vec<String> {
    ids.iter().map(ToString::to_string).collect()
}

/// The worker and the request under `request`, while the worker holds it; refused as
/// `expiredResult` when it does not.
fn held<'a>(cx: &'a Ctx<'_>, params: &Value) -> Result<(&'a Worker, u64), CommandError> {
    let n = params.get("request").and_then(Value::as_u64).unwrap_or_default();
    let worker = &uml(cx.notation_states).ok_or_else(no_uml)?.effective;
    if worker.progress(n) == Progress::Unknown {
        let said = format!(
            "expiredResult: the project holds no request {n}: it was never made in this project, a later one replaced it, or the project's session changed since; ask uml.package.effective.request again"
        );
        return Err(CommandError::about("request", said).because(Reason::ExpiredResult));
    }
    Ok((worker, n))
}

/// The refusal when UML's state is not among the shell's.
fn no_uml() -> CommandError {
    CommandError::new("UML's screens are not in this window, so no package's effective contents can be asked for")
}

/// The refusal when no project is open.
fn no_project() -> CommandError {
    CommandError::new("no project is open in Archforge; open one first")
}

/// How request `n` stands on `worker`: its number and context, and `pending`; `ready` with the
/// receiving package's path, the result's status, its counts and the handles of its first pages of
/// members and findings; or `failed` with the reason's word, when it has one, and why.
fn state(worker: &Worker, n: u64) -> Answer {
    let context = worker.context(n).ok_or_else(|| CommandError::new(format!("request {n} is not held")))?;
    let mut out = json!({ "request": n, "context": context_json(context) });
    match worker.progress(n) {
        Progress::Pending => out["state"] = json!("pending"),
        Progress::Ready(published) => {
            let header = &published.result.header;
            let c = published.counts;
            let page = |list| ResultCursor { context: header.context.clone(), request: n, list, subject: 0, offset: 0 }.word();
            out["state"] = json!("ready");
            out["path"] = json!(header.path.to_string());
            out["status"] = json!(header.status.word());
            out["counts"] = json!({
                "elements": c.elements, "members": c.members, "relationships": c.relationships, "findings": c.findings, "sources": c.sources,
            });
            out["pages"] = json!({ "members": page(List::Members), "findings": page(List::Findings) });
        }
        Progress::Failed(failure) => {
            let (reason, message) = failed(failure);
            out["state"] = json!("failed");
            out["reason"] = json!(reason.as_ref().and_then(Reason::word));
            out["message"] = json!(message);
        }
        Progress::Unknown => return Err(CommandError::new(format!("request {n} is not held"))),
    }
    Ok(out)
}

/// A request's context as agents read it: the project's and the package's ids, and the working
/// revision (`history`, `revision`) or the version shown (`version`, its commit).
fn context_json(context: &ResultContext) -> Value {
    let mut out = json!({ "project": context.project.to_string(), "package": context.package.to_string() });
    match &context.inspected {
        Inspected::Working { history, revision } => (out["history"], out["revision"]) = (json!(history), json!(revision)),
        Inspected::Version { commit } => out["version"] = json!(commit),
    }
    out
}

/// The typed reason of `failure`, when the design has a word for it, and why it gave no result, in
/// a sentence.
fn failed(failure: &Failure) -> (Option<Reason>, String) {
    let limit = |l: &LimitReached| {
        let LimitReached { resource, attempted, cap } = *l;
        let said = format!(
            "the work would reach {attempted} {}, past its cap of {cap}, so it gives no result; asking again unchanged reaches the same cap",
            resource.counted()
        );
        (Some(Reason::ResourceLimit(Box::new(ResourceLimit { resource: resource.word(), attempted, cap }))), said)
    };
    let cancelled = || (Some(Reason::Cancelled), "the request was cancelled before it finished; nothing in the model changed".to_string());
    match failure {
        Failure::Limit(l) | Failure::Resolve(ResolveError::Stopped(Stopped::Limit(l))) => limit(l),
        Failure::Cancelled | Failure::Resolve(ResolveError::Stopped(Stopped::Cancelled)) => cancelled(),
        Failure::Resolve(ResolveError::UnresolvedNamespaceResolution(open)) => (
            Some(Reason::UnresolvedNamespaceResolution),
            format!(
                "the imports the package reaches give {} of its candidate members no one stable answer, so it has no effective contents",
                open.len()
            ),
        ),
        Failure::Resolve(ResolveError::NoPackage(id)) => (None, format!("the model copied for the request has no package {id}")),
        Failure::Resolve(ResolveError::Store(why)) => (None, format!("the model copied for the request could not be read: {why}")),
        Failure::Resolve(ResolveError::Unknown(id)) => {
            (None, format!("the merges in the model copied for the request name an element {id} it does not hold"))
        }
        Failure::Resolve(ResolveError::DanglingType(found)) => {
            let first = found.first().and_then(|f| f.paths.first()).map(ToString::to_string).unwrap_or_default();
            let said = format!(
                "{} typed elements of the model copied for the request refer to a type it does not hold, the first {first} (merge.integrity.dangling-type), so it has no effective contents; give each a type that exists, or none",
                found.len()
            );
            let violations = found.iter().take(InvalidStoredModel::KEPT).map(|f| MergeViolation {
                rule: f.rule,
                route: f.paths.iter().map(|p| p.to_string().into()).collect(),
                omitted: 0,
            });
            (Some(Reason::InvalidStoredModel(Box::new(InvalidStoredModel { violations: violations.collect(), total: found.len() }))), said)
        }
        Failure::DeadlineExceeded => (
            Some(Reason::DeadlineExceeded),
            format!(
                "the work was unfinished after {} seconds and was stopped, so it gives no result; asking again may finish",
                Limits::DESIGN.deadline.as_secs()
            ),
        ),
        Failure::Expired => (
            Some(Reason::ExpiredResult),
            "the project came to show another revision or version than the request was made for; ask again for what it shows now".to_string(),
        ),
        Failure::InvalidStoredModel(why) => (
            Some(Reason::InvalidStoredModel(why.clone())),
            format!(
                "the model as stored breaks merge rules no edit can break, in {} of its merges, so its effective contents are unavailable and nothing ran; document.inspect names them under invalid_stored_model, and once they are corrected asking again runs",
                why.total
            ),
        ),
        Failure::Unbuildable(why) => {
            (None, format!("the model copied for the request could not be built again: {why}; asking again unchanged fails the same way"))
        }
        Failure::Unavailable(why) => (None, format!("the work could not run: {why}")),
    }
}
