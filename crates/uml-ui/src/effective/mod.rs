//! A package's effective contents on UML's screens: the worker that resolves them in the
//! background, one per open project in UML's state ([`worker`]), the results it published kept for
//! the project ([`cache`]), the requests made to it through the narrow context, keyed by what
//! the project shows: its working revision, or the commit of the version shown
//! (`Ctx::shown_commit`), refused while that is a model invalid as stored ([`request`]), the
//! agents' requests, status and cancel through the shell's agent hook ([`agent`]), and what a UML
//! structure diagram's tab shows as Effective contents through the canvas's toggle and band
//! ([`View`], 399-A), with the cards and lines of the scene the worker arranged, each by its
//! result's key and each card with where its result comes from (399-C1, 399-C2), what its scene
//! draws and why a request gave none (399-E1), how far a result is verified: its findings' status
//! and count, and each type no rule gives with what its sources give (399-E2), the counterpart
//! there of a result of an earlier scene (399-F), and what Properties shows of the one selected:
//! its sources, each with what it contributes (399-D) and, for a row no rule settles, what it alone
//! gives (399-E2), and where each shows in the live model as Open editable source is taken on it
//! (399-H).

pub mod agent;
pub mod cache;
mod clock;
pub mod worker;

use std::sync::Arc;

use archforge_diagram::figure::Row;
use archforge_mof::{ClassId, Obj, Store, TypeRef, Uuid};
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::effective::{
    Arranged, Bounded, Checks, Contribution, Drawing, EffectiveContents, Failed, Inspection, Key, Reading, ResultCard, ResultLine, Source, Sources,
    Verification,
};
use archforge_shell_api::i18n::{fmt, tr, tr_ctx, trn};
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::panels::PATH_SEP;
use archforge_shell_api::source_destination::SourceAt;
use archforge_uml::defaults::DefaultDiagram;
use archforge_uml::effective::pages::{ResultCursor, Routes, SourceRoute};
use archforge_uml::effective::render::{Shown, has_kind, has_row};
use archforge_uml::effective::scene::Scene;
use archforge_uml::effective::{
    EffectiveResult, Inspected, LocalKey, Origins, Path, Record, ResolveError, ResultContext, RouteKind, SourceRef, Status,
};
use archforge_uml::findings::FindingStatus;
use archforge_uml::imports::Unresolved;
use archforge_uml::limits::{Budget, Limits, Resource, Stopped};
use archforge_uml::merge::Rule;
use archforge_uml::merge::types::ResultType;
use archforge_uml::pages::PAGE_MAX;

use crate::uml_state::{uml, uml_mut};
use cache::Published;
use worker::{Failure, Progress, Requester};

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

/// Asks UML's worker for the effective contents of `package` as the project shows them now, for
/// `by`, within the design's limits; gives the request's number, none without a project or without
/// UML.
/// While the session was opened on a model invalid as stored and the model still breaks those
/// rules ([`worker::Worker::invalid_stored`], checked once for each state shown), the request fails
/// at once as [`Failure::InvalidStoredModel`], naming what it breaks, and nothing runs (ADR 0006;
/// design E14, "effective results unavailable"); once they are corrected, the next request runs.
pub fn request(cx: &mut Ctx<'_>, egui: &egui::Context, by: Requester, package: Uuid) -> Option<u64> {
    let (project, inspected) = shown(&cx.cx_ref())?;
    let session = cx.session.as_ref()?;
    let store = session.doc();
    let worker = &mut uml_mut(cx.notation_states)?.effective;
    let invalid = session.invalid().and_then(|_| worker.invalid_stored(&inspected, store));
    let context = ResultContext { project, inspected, package };
    Some(match invalid {
        Some(why) => worker.refuse(by, context, Failure::InvalidStoredModel(why)),
        None => worker.request(egui, by, context, store, Limits::DESIGN),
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

    /// The package's effective contents asked of the worker for the window's tabs ([`request`]).
    fn request(&self, cx: &mut Ctx<'_>, egui: &egui::Context, context: Uuid) -> Option<u64> {
        request(cx, egui, Requester::View, context)
    }

    /// What finished published ([`poll`]), then `request` as the worker holds it: a result by its
    /// receiving package's path as the result read it, never as the model has it now, what its
    /// scene draws (`drawing`): the cards and lines the worker arranged for it, shared, and how
    /// far it is verified (`verification`); a failure by what asking again can do (`failed`).
    fn read(&self, cx: &mut Ctx<'_>, egui: &egui::Context, request: u64) -> Reading {
        poll(cx, egui);
        match uml(cx.notation_states).map(|state| state.effective.progress(request)) {
            Some(Progress::Pending) => Reading::Updating,
            Some(Progress::Ready(published)) => match drawing(published) {
                Some(drawing) => {
                    let path = published.result.header.path.parts().iter().map(ToString::to_string).collect();
                    let verification = verification(&published.result);
                    Reading::Published { path, drawing, verification }
                }
                None => Reading::Failed(Failed::Transient),
            },
            Some(Progress::Failed(failure)) => Reading::Failed(failed(failure)),
            Some(Progress::Unknown) | None => Reading::Gone,
        }
    }

    /// The path of the element `touched` is, or that the node or line it lies in shows, as the band's
    /// path reads (the resolver's `package_path`): the names of the namespaces it sits in and its
    /// own, an unnamed one by its id, outermost first; none for a diagram, a note, or what shows no
    /// element.
    fn source_path(&self, store: &Store, touched: Obj) -> Option<Vec<String>> {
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
        Some(names)
    }

    /// The worker's job for `request` cancelled while it is pending.
    fn cancel(&self, cx: &mut Ctx<'_>, request: u64) {
        if let Some(state) = uml_mut(cx.notation_states) {
            state.effective.cancel(request);
        }
    }
}

impl Published {
    /// The keys of the results its scene draws, as [`Arranged::cards`] and then [`Arranged::lines`]
    /// give them, without copying a card or a line.
    fn drawn(&self) -> impl Iterator<Item = &Arc<LocalKey>> {
        let scene = match &self.scene {
            Scene::Arranged(scene) => Some(scene),
            Scene::CanvasLimit { .. } => None,
        };
        let cards = scene
            .into_iter()
            .flat_map(|s| s.rendered.cards.iter().zip(&s.rendered.map.cards).zip(&s.places).map(|((_, map), _)| &map.card.key.local));
        let lines = scene.into_iter().flat_map(|s| {
            let lines = s.rendered.lines.iter().zip(&s.rendered.map.lines).zip(&s.ends);
            lines.filter(|(_, ends)| ends.is_some()).map(|((_, map), _)| &map.key.local)
        });
        cards.chain(lines)
    }
}

/// A published result's temporary scene as UML's worker arranged it (398-M), none past the
/// canvas's limits: each card and line the render gave, in its render map's order, keyed by the
/// result it shows ([`LocalKey`], shared, not copied), which stays that result's in each result of
/// the package; each card with its result's metatype, its place and the words of its result's
/// origins, and each line between the cards its first and last ends are, none for a line with an
/// end that has no card, with its name, its relationship's kind (`line_kind`) and the words of
/// its origins. A result of an earlier scene is followed into this one by its counterpart in the
/// result ([`archforge_uml::effective::counterpart`]: the one of the same role, metatype, parent
/// chain and sources), once that is drawn here (399-F).
impl Arranged for Published {
    fn cards(&self) -> Vec<ResultCard> {
        let Scene::Arranged(scene) = &self.scene else { return Vec::new() };
        let cards = scene.rendered.cards.iter().zip(&scene.rendered.map.cards).zip(&scene.places);
        cards
            .map(|((card, map), p)| ResultCard {
                key: Key::new(Arc::clone(&map.card.key.local)),
                class: map.card.key.local.metatype(),
                card: card.clone(),
                place: archforge_diagram::Rect::new(p.x, p.y, p.width, p.height),
                origin: origin_words(map.card.origins),
            })
            .collect()
    }

    fn lines(&self) -> Vec<ResultLine> {
        let Scene::Arranged(scene) = &self.scene else { return Vec::new() };
        let lines = scene.rendered.lines.iter().zip(&scene.rendered.map.lines).zip(&scene.ends);
        lines
            .filter_map(|((drawn, map), ends)| {
                Some(ResultLine {
                    key: Key::new(Arc::clone(&map.key.local)),
                    line: drawn.line.clone(),
                    ends: (*ends)?.into(),
                    name: drawn.name.clone(),
                    kind: line_kind(map.key.local.metatype(), drawn.kind),
                    origin: origin_words(map.origins),
                })
            })
            .collect()
    }

    fn counterpart(&self, old: &Key) -> Option<Key> {
        let found = archforge_uml::effective::counterpart(old.of::<LocalKey>()?, &self.result)?;
        self.drawn().any(|k| k == found).then(|| Key::new(Arc::clone(found)))
    }

    /// The card drawn here whose result has `source` among its sources, or holds one that has, its
    /// key their parent ([`LocalKey::parent`]: a member's card), else the line whose result has it.
    fn holding(&self, source: Uuid) -> Option<Key> {
        let has = self.result.keys().filter(|k| k.sources().binary_search(&source).is_ok());
        let holders: Vec<&LocalKey> = has.flat_map(|k| std::iter::successors(Some(k), |k| k.parent())).map(|k| &**k).collect();
        self.drawn().find(|k| holders.contains(&k.as_ref())).map(|k| Key::new(Arc::clone(k)))
    }

    /// The card's or line's result `key` as this result has it (FigCraft E2): its card's name, or
    /// the names of its line's cards, "Effective result · Read only", after its metatype when its
    /// card is generic, and its first `pages` hundreds of sources (`PAGE_MAX` each) of the
    /// `LocalKey::sources` it counts. 398-G's pages of routes are read in turn through one
    /// `Routes`, each the most it holds, by the cursor the page before gives, so each resumes where
    /// that one ended (AR-878), until a source past those begins or none follows; a
    /// source's routes are consecutive there and make one row, by where they come from, its path as
    /// resolved and the card's rows it gives the result, each without the visibility written
    /// before it, a generic one naming the source's own owner (`contributed`), and with the type
    /// the source alone gives a row whose type no rule settles, or none, said apart from a row that
    /// has no type (399-E2); none for a line's.
    fn inspect(&self, key: &Key, pages: usize) -> Option<Inspection> {
        let Scene::Arranged(scene) = &self.scene else { return None };
        let local = key.of::<LocalKey>()?;
        let rendered = &scene.rendered;
        let (name, kind, rows) = match rendered.map.cards.iter().position(|m| *m.card.key.local == *local) {
            Some(at) => {
                let (card, map) = (rendered.cards.get(at)?, rendered.map.cards.get(at)?);
                let kind = match has_kind(local) {
                    true => tr("Effective result · Read only"),
                    false => fmt(&tr("{metatype} · Effective result · Read only"), &[("metatype", &archforge_shell_api::canvas::say(&card.eyebrow))]),
                };
                // A generic card's path is its first row, the card's own.
                let rows = card.compartments.iter().flatten().zip(map.rows.iter().flatten());
                (card.name.clone(), kind, rows.filter(|(_, shown)| *shown.key.local != *local).collect())
            }
            None => {
                let at = rendered.map.lines.iter().position(|m| *m.key.local == *local)?;
                let (from, to) = scene.ends.get(at).copied().flatten()?;
                let name = |end: usize| rendered.cards.get(end).map(|c| c.name.as_str());
                let name = archforge_shell_api::notation_ui::ends_label(name(from)?, name(to)?);
                (name, tr("Effective result · Read only"), Vec::new())
            }
        };
        let wanted = pages.max(1).saturating_mul(PAGE_MAX);
        // The relationships of the result's imports and of its merges, sorted, so a route's origins
        // cost a search of each for each of its edges, not a scan of every edge (AR-878).
        let edges = |kind: RouteKind| {
            let mut edges: Vec<Uuid> = self.result.provenance.routes.iter().filter(|e| e.kind == kind).map(|e| e.relationship).collect();
            edges.sort_unstable();
            edges
        };
        let (imports, merges) = (edges(RouteKind::Import), edges(RouteKind::Merge));
        let (mut sources, mut cursor): (Vec<(Origins, Vec<&SourceRef>)>, _) = (Vec::new(), None);
        let mut routes = Routes::new(&self.result, OWN_PAGES, local, &mut Budget::new());
        loop {
            let page = routes.page(cursor.as_deref(), PAGE_MAX, &mut Budget::new()).ok()?;
            let read = !page.entries.is_empty();
            for SourceRoute { source, route } in page.entries {
                let by = |edges: &[Uuid]| route.iter().any(|r| edges.binary_search(r).is_ok());
                let origins = Origins { local: route.is_empty(), imported: by(&imports), merged: by(&merges) };
                match sources.last_mut() {
                    Some((was, refs)) if refs.first().is_some_and(|r| r.source == source.source) => {
                        *was = Origins {
                            local: was.local || origins.local,
                            imported: was.imported || origins.imported,
                            merged: was.merged || origins.merged,
                        };
                        refs.push(source);
                    }
                    _ => sources.push((origins, vec![source])),
                }
            }
            cursor = page.next.as_ref().map(ResultCursor::word);
            // A page a cap cut short with no route found would be read again at the same cut.
            if cursor.is_none() || !read || sources.len() > wanted {
                break;
            }
        }
        let more = sources.len() > wanted;
        sources.truncate(wanted);
        // A row is a source's when it is by the package and the way in of one of the source's own:
        // the row's source by them is the source's.
        fn by<'a>(refs: &[&SourceRef], shown: &'a Shown) -> Option<&'a SourceRef> {
            shown.sources.iter().find(|s| refs.iter().any(|r| (r.package, r.route) == (s.package, s.route)))
        }
        let unsettled: Vec<&Record> = unsettled(&self.result).collect();
        // The path a generic row ends with: its result's owner's, looked up once.
        let owners: Vec<Option<&Path>> = rows
            .iter()
            .map(|(_, shown)| {
                let local = &*shown.key.local;
                if has_row(local) { None } else { self.result.members.iter().find(|m| *m.key == *local).map(|m| &m.path) }
            })
            .collect();
        let sources = sources.into_iter().filter_map(|(origins, refs)| {
            let first = refs.first()?;
            let contributions = rows.iter().zip(&owners).filter_map(|((row, shown), owner)| {
                let source = by(&refs, shown)?;
                let unsettled = unsettled.iter().find(|r| *r.key == *shown.key.local);
                let alternative = unsettled.and_then(|record| self.result.given(record, source.source)).map(|given| match given {
                    Some(ty) => fmt(&tr("This source gives {type}"), &[("type", &ty.parts().join(PATH_SEP))]),
                    None => tr("This source gives no type"),
                });
                Some(Contribution { text: contributed(row, owner.map(|owner| (owner, &source.path))), alternative })
            });
            let (id, path) = (first.source, first.path.parts().iter().map(ToString::to_string).collect());
            Some(Source { id, origin: origin_words(origins).unwrap_or_default(), path, contributions: contributions.collect() })
        });
        let sources = Sources { total: local.sources().len(), more, sources: sources.collect() };
        Some(Inspection { name, kind, sources })
    }

    /// Where `source` shows now (399-H): the diagrams with a card of it, or of the classifier it
    /// is a member of, as the search brings it into view, or a line of it, each once in the order
    /// the model holds them; the default diagram of the first package above it, as its binding
    /// names it; and whether the project shows the model and revision this result read ([`shown`]).
    fn source_at(&self, cx: &CtxRef<'_>, source: Uuid) -> SourceAt {
        let read = &self.result.header.context;
        let current = shown(cx).is_some_and(|(project, inspected)| project == read.project && inspected == read.inspected);
        let store = cx.session.as_ref().map(|s| s.doc());
        let Some((store, o)) = store.and_then(|store| Some((store, store.by_uuid(source).filter(|o| store.is_alive(*o))?))) else {
            return SourceAt { current, ..SourceAt::default() };
        };
        let card = NotationUi::shown(&crate::uml_ui::UmlUi, store, o).unwrap_or(o);
        let figures = archforge_diagram::views_of(store, card).2.into_iter().chain(archforge_diagram::views_of(store, o).1);
        let mut appearances = Vec::new();
        for d in figures.filter(|f| store.is_alive(*f)).filter_map(|f| store.uuid(archforge_diagram::diagram_of(store, f)?).ok()) {
            if !appearances.contains(&d) {
                appearances.push(d);
            }
        }
        let up = |o: &Obj| store.container(*o).ok().flatten().map(|(holder, _)| holder);
        let package = std::iter::successors(up(&o), up).find(|p| store.class_of(*p).ok() == Some(archforge_uml::PACKAGE));
        let default = match package.map(|p| archforge_uml::defaults::resolve(store, p)) {
            Some(Ok(DefaultDiagram::Bound(d))) => store.uuid(d).ok(),
            _ => None,
        };
        SourceAt { current, default, appearances }
    }
}

/// The request the pages of sources Properties lists are bound to: their cursors are made and read
/// here and handed to no one, so they are bound to no request of an agent's.
const OWN_PAGES: u64 = 0;

/// A card's row as Properties lists it under the source it comes from (FigCraft E2,
/// "placedAt : Date"): without the visibility the card writes before it. A generic row ends with
/// its result's owner's path, `paths`' first, in the receiving package; under the source, whose own
/// path is `paths`' second, it ends with that source's owner's instead, its real ownership: each
/// source lists what it gives under its own path (Decision 7).
fn contributed(row: &Row, paths: Option<(&Path, &Path)>) -> String {
    let generic = paths.and_then(|(result, source)| {
        let (_, owner) = source.parts().split_last()?;
        Some(format!("{}{}", row.text.strip_suffix(&result.parts().join(PATH_SEP))?, owner.join(PATH_SEP)))
    });
    generic.unwrap_or_else(|| {
        (0..4)
            .filter_map(archforge_uml::VisibilityKind::from_index)
            .map(archforge_uml::figures::visibility_mark)
            .find_map(|mark| row.text.strip_prefix(mark)?.strip_prefix(' '))
            .unwrap_or(&row.text)
            .to_string()
    })
}

/// The word for a line's relationship of the metatype `class` in the language shown, as the authored
/// canvas and Properties name an authored one's kind: a package import whose line `keyword` (its
/// kind's, [`NamedLine::kind`](archforge_uml::effective::render::NamedLine::kind)) is «access», a
/// private one, is a Package access; none for a metatype no line draws.
fn line_kind(class: ClassId, keyword: Option<&str>) -> Option<String> {
    Some(match class {
        c if c == archforge_uml::PACKAGE_IMPORT && keyword == Some("«access»") => tr("Package access"),
        c if c == archforge_uml::ASSOCIATION => tr("Association"),
        c if c == archforge_uml::ASSOCIATION_CLASS => tr("Association class"),
        c if c == archforge_uml::GENERALIZATION => tr("Generalization"),
        c if c == archforge_uml::DEPENDENCY => tr("Dependency"),
        c if c == archforge_uml::INTERFACE_REALIZATION => tr("Interface realization"),
        c if c == archforge_uml::PACKAGE_IMPORT => tr("Package import"),
        c if c == archforge_uml::PACKAGE_MERGE => tr("Package merge"),
        _ => return None,
    })
}

/// The words that say where a result of `origins` comes from, in the language shown (FigCraft E2's
/// captions over the cards): each origin it has, Local, Imported then Merged, joined by `+`; none
/// for none. Their rows are their own (context `origin`), so in each language every one agrees with
/// the others, never borrowing a metamodel word's gender.
pub(crate) fn origin_words(origins: Origins) -> Option<String> {
    Some(match (origins.local, origins.imported, origins.merged) {
        (true, false, false) => tr_ctx("origin", "Local"),
        (false, true, false) => tr_ctx("origin", "Imported"),
        (false, false, true) => tr_ctx("origin", "Merged"),
        (true, true, false) => tr_ctx("origin", "Local + Imported"),
        (true, false, true) => tr_ctx("origin", "Local + Merged"),
        (false, true, true) => tr_ctx("origin", "Imported + Merged"),
        (true, true, true) => tr_ctx("origin", "Local + Imported + Merged"),
        (false, false, false) => return None,
    })
}

/// What the canvas can draw of `published`: its scene, shared as the worker arranged it, nothing
/// for a package with no effective contents, or the counts and the cap a scene past the canvas's
/// limits passed (the result stays whole, its members paged). None for a scene stopped at the
/// request's deadline, which ran out on the machine's load, not on the model, and is drawn again
/// when asked again ([`Published::out_of_time`]).
fn drawing(published: &Arc<Published>) -> Option<Drawing> {
    if published.out_of_time() {
        return None;
    }
    Some(match &published.scene {
        Scene::Arranged(arranged) if arranged.rendered.cards.is_empty() => Drawing::Empty,
        Scene::Arranged(_) => Drawing::Scene(Arc::clone(published) as Arc<dyn Arranged>),
        Scene::CanvasLimit { resource, cards, lines, .. } => {
            let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
            // Counted only once planned: none before.
            let counts = ((*cards, *lines) != (0, 0)).then(|| (count(*cards), count(*lines)));
            Drawing::CanvasLimit { counts, counted: counted(*resource), cap: published.limits.cap(*resource) }
        }
    })
}

/// How far `result` is verified, as UML's checks found it (398-E2): its status, with the count of
/// its unresolved findings, or of its known violations, which dominate them; the first of the
/// unresolved ones in the words the Problems section and a merge's Properties say them with, which
/// Properties lists under the result (FigCraft E2); and the first of its records whose type no
/// rule gives ([`unsettled`]), each with what its sources give ([`type_unresolved`]), with how many
/// there are in all. `merge.general.C5`, a merge valid only when every other rule holds, takes the
/// worst status of the others and says nothing of its own, so it is not counted: each check that
/// could not be evaluated or found a violation counts once. A result's unresolved findings are its
/// merges': an import cycle without one stable answer fails the request instead.
fn verification(result: &EffectiveResult) -> Verification {
    let checks = result.findings.iter().filter(|f| f.rule != Rule::GeneralC5.id());
    let count = |status| u64::try_from(checks.clone().filter(|f| f.status == status).count()).unwrap_or(u64::MAX);
    let (checks, unresolved) = match result.header.status {
        Status::NotChecked => (Checks::NotChecked, Vec::new()),
        Status::NoViolations => (Checks::NoViolations, Vec::new()),
        Status::NotFullyVerified => {
            let unresolved = checks.clone().filter(|f| f.status == FindingStatus::Unresolved).take(Verification::CHECKS);
            let said = unresolved.map(|f| crate::uml_findings::merge_said(f.rule, f.status.word(), &f.paths));
            (Checks::NotFullyVerified { unresolved: count(FindingStatus::Unresolved) }, said.collect())
        }
        Status::Violations => (Checks::Violations { violations: count(FindingStatus::Violation) }, Vec::new()),
    };
    let mut unsettled = unsettled(result);
    let listed = unsettled.by_ref().take(Verification::LISTED).filter_map(|r| Some(type_unresolved(r, &result.alternatives(r)?)));
    let listed: Vec<String> = listed.collect();
    let unsettled_total = u64::try_from(listed.len().saturating_add(unsettled.count())).unwrap_or(u64::MAX);
    Verification { checks, unresolved, unsettled: listed, unsettled_total }
}

/// The records of `result` whose type no rule settles ("Type unresolved",
/// [`ResultType::Unresolved`]), its elements' then its members', as the band lists them and
/// Properties gives each source's alternative for them: the same records for both.
fn unsettled(result: &EffectiveResult) -> impl Iterator<Item = &Record> {
    result.elements.iter().chain(&result.members).filter(|r| matches!(r.ty, Some(ResultType::Unresolved(_))))
}

/// `record`, whose type no rule gives, in the words of the language shown: its path and name, then
/// what each source gives, by the classifier that owns it, the receiving one first: a type by its
/// path, or none, never read as one another. Each path reads as every path does ([`PATH_SEP`]).
fn type_unresolved(record: &Record, each: &[(&Path, Option<&Path>)]) -> String {
    let given: Vec<String> = each
        .iter()
        .map(|(owner, ty)| {
            let owner = owner.parts().join(PATH_SEP);
            match ty {
                Some(ty) => fmt(&tr("{type} in {owner}"), &[("type", &ty.parts().join(PATH_SEP)), ("owner", &owner)]),
                None => fmt(&tr("none in {owner}"), &[("owner", &owner)]),
            }
        })
        .collect();
    let result = record.path.parts().iter().map(|name| &**name).chain(record.names.first().map(|name| &**name)).collect::<Vec<_>>().join(PATH_SEP);
    fmt(&tr("Type unresolved for {result}: {alternatives}"), &[("result", &result), ("alternatives", &given.join("; "))])
}

/// What the import cycles a package reaches leave without one stable answer, in the words of the
/// language shown: how many of its candidate members, the first by its name, or its id when it has
/// none.
fn undecided(open: &[Unresolved]) -> String {
    let first = open.first().map(|u| u.candidate.names.first().map_or_else(|| u.candidate.identity.to_string(), ToString::to_string));
    let n = u64::try_from(open.len()).unwrap_or(u64::MAX);
    #[rustfmt::skip]
    let said = trn("The import cycles this package reaches leave {n} element, {name}, without one stable answer.", "The import cycles this package reaches leave {n} elements, {name} first, without one stable answer.", n);
    fmt(&said, &[("name", &first.unwrap_or_default())])
}

/// What asking again after `failure` can do: a limit reached is reached again unchanged, and so is
/// a model the resolver refuses, saying which when the import cycles leave no stable answer, a
/// model invalid as stored, saying what it breaks, or a model whose copy did not build; time run
/// out, a cancel, another revision shown or work that could not run may finish when asked again.
fn failed(failure: &Failure) -> Failed {
    match failure {
        Failure::Limit(l) | Failure::Resolve(ResolveError::Stopped(Stopped::Limit(l))) if l.resource != Resource::Deadline => {
            Failed::Limit { of: bounded(l.resource), counted: counted(l.resource), attempted: l.attempted, cap: l.cap }
        }
        Failure::Limit(_)
        | Failure::Resolve(ResolveError::Stopped(_))
        | Failure::DeadlineExceeded
        | Failure::Cancelled
        | Failure::Expired
        | Failure::Unavailable(_) => Failed::Transient,
        Failure::Unbuildable(_) => Failed::Unbuildable,
        Failure::InvalidStoredModel(why) => Failed::InvalidModel { found: crate::uml_said::found(why.violations.iter()) },
        Failure::Resolve(ResolveError::UnresolvedNamespaceResolution(open)) => Failed::Undecided { said: undecided(open) },
        Failure::Resolve(_) => Failed::Unresolvable,
    }
}

/// What `resource` bounds: reading the model, its ownership or nesting, the calculation's work, or
/// the result, which a view's caps and drawing time, reached only as its scene is drawn, bound too.
fn bounded(resource: Resource) -> Bounded {
    match resource {
        Resource::SnapshotBytes | Resource::SnapshotRecords | Resource::SnapshotReferences => Bounded::Read,
        Resource::Depth => Bounded::Depth,
        Resource::Work => Bounded::Work,
        Resource::ResultBytes
        | Resource::ResultRecords
        | Resource::ResultEdges
        | Resource::CanvasCards
        | Resource::CanvasLines
        | Resource::CanvasBytes
        | Resource::Deadline => Bounded::Result,
    }
}

/// What `resource` counts, in the words of the language shown, after a number.
fn counted(resource: Resource) -> String {
    match resource {
        Resource::Depth => tr("levels of ownership or nesting"),
        Resource::Work => tr("units of work"),
        Resource::SnapshotBytes => tr("bytes of the model read"),
        Resource::SnapshotRecords => tr("records of the model read"),
        Resource::SnapshotReferences => tr("references of the model read"),
        Resource::ResultBytes => tr("bytes of the result"),
        Resource::ResultRecords => tr("records of the result"),
        Resource::ResultEdges => tr("links of the result"),
        Resource::CanvasCards => tr("cards in one view"),
        Resource::CanvasLines => tr("lines in one view"),
        Resource::CanvasBytes => tr("bytes in one view"),
        Resource::Deadline => tr("milliseconds of drawing time"),
    }
}
