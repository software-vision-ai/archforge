//! UML's answers to an agent's calls of its control methods (ADR 0006; the list is
//! `archforge_uml::methods`), through the shell's agent hook: a request for a package's effective
//! contents as the project shows them (the version shown, else current work), how it stands, and
//! its cancel. Each answers at once on the worker the view uses ([`super::worker`]), which it
//! starts, reads or cancels and never waits for; none changes the model, its revision or its undo
//! history. Each frame the hook looks after a request pending ([`super::poll`]), so its result is
//! published and its deadline falls due when only an agent asked and no input comes.
//!
//! A request answers pending, ready (from the project's cache at once) or failed. A status or a
//! cancel of a request the worker no longer holds (never made there, replaced, or dropped with its
//! session generation) is refused as `expiredResult`. A failure reads with the design's word for
//! it: `resourceLimit`, `deadlineExceeded`, `cancelled`, `unresolvedNamespaceResolution` or
//! `expiredResult` (the project came to show another state than the request was made for).

use archforge_engine::{CommandError, Reason, ResourceLimit};
use archforge_mof::{TypeRef, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::notation_ui::Agent;
use archforge_uml::effective::pages::{List, ResultCursor};
use archforge_uml::effective::{Inspected, ResolveError, ResultContext};
use archforge_uml::limits::{LimitReached, Limits, Stopped};
use archforge_uml::methods::{EFFECTIVE_CANCEL, EFFECTIVE_REQUEST, EFFECTIVE_STATUS};
use serde_json::{Value, json};

use super::worker::{Failure, Progress, Worker};
use crate::uml_state::{uml, uml_mut};

/// What a call answers.
type Answer = Result<Value, CommandError>;

/// UML's answer to `agent`: a call of one of its methods answered, none for another method; a
/// frame publishes what finished and checks the deadline of the request pending, if any, and
/// answers none.
pub fn answer(cx: &mut Ctx<'_>, egui: &egui::Context, agent: Agent<'_>) -> Option<Answer> {
    let (method, params) = match agent {
        Agent::Frame => {
            if uml(cx.notation_states).is_some_and(|state| state.effective.pending().is_some()) {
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
        _ => return None,
    })
}

/// `uml.package.effective.request`: the package under `package`, a package of the model shown,
/// asked for as the project shows it; or, with `request`, that earlier request as it stands, while
/// the worker holds it for this package as shown now, starting nothing.
fn request(cx: &mut Ctx<'_>, egui: &egui::Context, params: &Value) -> Answer {
    let session = cx.session.as_ref().ok_or_else(|| CommandError::new("no project is open in Archforge; open one first"))?;
    let store = session.doc();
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
    let n = super::request(cx, egui, package).ok_or_else(no_uml)?;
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
            out["path"] = json!(header.path);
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
        Failure::Unavailable(why) => (None, format!("the work could not run: {why}")),
    }
}
