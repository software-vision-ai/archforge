//! A package's effective contents on UML's screens: the worker that resolves them in the
//! background, one per open project in UML's state ([`worker`]), the results it published kept for
//! the project ([`cache`]), the requests made to it through the narrow context, keyed by what
//! the project shows: its working revision, or the commit of the version shown
//! (`Ctx::shown_commit`), refused while that is a model invalid as stored ([`request`]), the
//! agents' requests, status and cancel through the shell's agent hook ([`agent`]), and what a UML
//! structure diagram's tab shows as Effective contents through the canvas's toggle and band
//! ([`View`], 399-A), with the cards of the scene the worker arranged (399-C1).

pub mod agent;
pub mod cache;
mod clock;
pub mod worker;

use std::sync::Arc;

use archforge_diagram::figure::Card;
use archforge_mof::{Obj, Store, TypeRef, Uuid};
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::effective::{Arranged, EffectiveContents, Reading};
use archforge_uml::effective::scene::Scene;
use archforge_uml::effective::{Inspected, ResultContext};
use archforge_uml::limits::Limits;

use crate::uml_state::{uml, uml_mut};
use cache::Published;
use worker::{Failure, Progress};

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
/// While the session was opened on a model invalid as stored and the model still breaks those
/// rules ([`worker::Worker::invalid_stored`], checked once for each state shown), the request fails
/// at once as [`Failure::InvalidStoredModel`], naming what it breaks, and nothing runs (ADR 0006;
/// design E14, "effective results unavailable"); once they are corrected, the next request runs.
pub fn request(cx: &mut Ctx<'_>, egui: &egui::Context, package: Uuid) -> Option<u64> {
    let (project, inspected) = shown(&cx.cx_ref())?;
    let session = cx.session.as_ref()?;
    let store = session.doc();
    let worker = &mut uml_mut(cx.notation_states)?.effective;
    let invalid = session.invalid().and_then(|_| worker.invalid_stored(&inspected, store));
    let context = ResultContext { project, inspected, package };
    Some(match invalid {
        Some(why) => worker.refuse(context, Failure::InvalidStoredModel(why)),
        None => worker.request(egui, context, store, Limits::DESIGN),
    })
}

/// Has UML's worker publish what has finished for what the project shows now, and check the
/// deadline ([`worker::Worker::poll`]); nothing without a project or without UML.
pub fn poll(cx: &mut Ctx<'_>, egui: &egui::Context) {
    let Some((project, inspected)) = shown(&cx.cx_ref()) else { return };
    if let Some(state) = uml_mut(cx.notation_states) {
        state.effective.poll(egui, project, &inspected);
    }
}

/// A UML structure diagram's Effective contents (399-A): a diagram a package owns shows that
/// package's, asked of the worker as the project shows it ([`request`]) and read as it stands.
pub struct View;

/// The one [`View`], which UML's diagram kind gives the canvas.
pub static VIEW: View = View;

impl EffectiveContents for View {
    /// The package that owns `d`, when `d` is a UML structure diagram of one.
    fn context(&self, store: &Store, d: Obj) -> Option<Uuid> {
        crate::uml_package_nav::package_of_diagram(store, d).and_then(|package| store.uuid(package).ok())
    }

    /// The package's effective contents asked of the worker ([`request`]).
    fn request(&self, cx: &mut Ctx<'_>, egui: &egui::Context, context: Uuid) -> Option<u64> {
        request(cx, egui, context)
    }

    /// What finished published ([`poll`]), then `request` as the worker holds it: a result by its
    /// receiving package's path as the result read it, never as the model has it now, with the
    /// scene the worker arranged for it, none past the canvas's limits.
    fn read(&self, cx: &mut Ctx<'_>, egui: &egui::Context, request: u64) -> Reading {
        poll(cx, egui);
        match uml(cx.notation_states).map(|state| state.effective.progress(request)) {
            Some(Progress::Pending) => Reading::Updating,
            Some(Progress::Ready(published)) => {
                let scene = matches!(published.scene, Scene::Arranged(_)).then(|| Arc::clone(published) as Arc<dyn Arranged>);
                Reading::Published { path: published.result.header.path.to_string(), scene }
            }
            Some(Progress::Failed(_)) => Reading::Failed,
            Some(Progress::Unknown) | None => Reading::Gone,
        }
    }

    /// The path of the element `touched` is, or that the node or line it lies in shows, as the band's
    /// path reads (the resolver's `package_path`): the names of the namespaces it sits in and its
    /// own, an unnamed one by its id, outermost first, joined by `::`; none for a diagram, a note,
    /// or what shows no element.
    fn source_path(&self, store: &Store, touched: Obj) -> Option<String> {
        let up = |o: &Obj| store.container(*o).ok().flatten().map(|(holder, _)| holder);
        let element = match archforge_diagram::diagram_of(store, touched) {
            None => touched,
            Some(_) => std::iter::successors(Some(touched), up).find_map(|o| {
                [archforge_diagram::node::ELEMENT, archforge_diagram::edge::ELEMENT].iter().find_map(|p| store.get(o, *p).ok()?.as_ref())
            })?,
        };
        let namespace = |o: &Obj| store.class_of(*o).is_ok_and(|c| store.universe().conforms(c, TypeRef::Class(archforge_uml::NAMESPACE)));
        let shown = |o: Obj| Some(archforge_core::name_of(store, o)).filter(|n| !n.is_empty()).or_else(|| Some(store.uuid(o).ok()?.to_string()));
        let mut names: Vec<String> = std::iter::successors(Some(element), |o| up(o).filter(namespace)).filter_map(shown).collect();
        names.reverse();
        Some(names.join("::"))
    }

    /// The worker's job for `request` cancelled while it is pending.
    fn cancel(&self, cx: &mut Ctx<'_>, request: u64) {
        if let Some(state) = uml_mut(cx.notation_states) {
            state.effective.cancel(request);
        }
    }
}

/// A published result's temporary scene as UML's worker arranged it (398-M): each card the render
/// gave with its place, in the order its render map names their results by; none past the
/// canvas's limits.
impl Arranged for Published {
    fn cards(&self) -> Vec<(&Card, archforge_diagram::Rect)> {
        let Scene::Arranged(scene) = &self.scene else { return Vec::new() };
        let places = scene.places.iter().map(|p| archforge_diagram::Rect::new(p.x, p.y, p.width, p.height));
        scene.rendered.cards.iter().zip(places).collect()
    }
}
