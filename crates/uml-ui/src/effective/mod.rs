//! A package's effective contents on UML's screens: the worker that resolves them in the
//! background, one per open project in UML's state ([`worker`]), the results it published kept for
//! the project ([`cache`]), the requests made to it through the narrow context, keyed by what
//! the project shows: its working revision, or the commit of the version shown
//! (`Ctx::shown_commit`), and the agents' requests, status and cancel through the shell's agent
//! hook ([`agent`]).

pub mod agent;
pub mod cache;
pub mod worker;

use archforge_mof::Uuid;
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_uml::effective::{Inspected, ResultContext};
use archforge_uml::limits::Limits;

use crate::uml_state::uml_mut;

/// What the project shows now: its model root's UUID, and the version shown, by its commit, or
/// else the session's working revision; none without a project or a model root.
pub fn shown(cx: &CtxRef<'_>) -> Option<(Uuid, Inspected)> {
    let session = cx.session.as_ref()?;
    let store = session.doc();
    let project = store.uuid(archforge_uml::commands::model(store).ok()?).ok()?;
    let inspected = match cx.shown_commit {
        Some(commit) => Inspected::Version { commit: commit.into() },
        None => session.token().into(),
    };
    Some((project, inspected))
}

/// Asks UML's worker for the effective contents of `package` as the project shows them now,
/// within the design's limits; gives the request's number, none without a project or without UML.
pub fn request(cx: &mut Ctx<'_>, egui: &egui::Context, package: Uuid) -> Option<u64> {
    let (project, inspected) = shown(&cx.cx_ref())?;
    let store = cx.session.as_ref()?.doc();
    let worker = &mut uml_mut(cx.notation_states)?.effective;
    Some(worker.request(egui, ResultContext { project, inspected, package }, store, Limits::DESIGN))
}

/// Has UML's worker publish what has finished for what the project shows now, and check the
/// deadline ([`worker::Worker::poll`]); nothing without a project or without UML.
pub fn poll(cx: &mut Ctx<'_>, egui: &egui::Context) {
    let Some((project, inspected)) = shown(&cx.cx_ref()) else { return };
    if let Some(state) = uml_mut(cx.notation_states) {
        state.effective.poll(egui, project, &inspected);
    }
}
