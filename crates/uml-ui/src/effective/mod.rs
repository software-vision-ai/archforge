pub mod agent;
pub mod cache;
mod clock;
pub mod worker;

use std::sync::Arc;

use archforge_diagram::figure::Row;
use archforge_mof::{Obj, Store, TypeRef, Uuid};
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
use archforge_uml::figures::LineKind;
use archforge_uml::findings::FindingStatus;
use archforge_uml::imports::Unresolved;
use archforge_uml::limits::{Budget, Limits, Resource, Stopped};
use archforge_uml::merge::Rule;
use archforge_uml::merge::types::ResultType;
use archforge_uml::pages::PAGE_MAX;

use crate::uml_state::{uml, uml_mut};
use cache::Published;
use worker::{Failure, Progress, Requester};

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

pub fn poll(cx: &mut Ctx<'_>, egui: &egui::Context) {
    let Some((project, inspected)) = shown(&cx.cx_ref()) else { return };
    if let Some(state) = uml_mut(cx.notation_states) {
        state.effective.poll(egui, project, &inspected);
    }
}

pub struct View;

pub static VIEW: View = View;

impl EffectiveContents for View {
    fn context(&self, store: &Store, d: Obj) -> Option<Uuid> {
        crate::uml_package_nav::package_of_diagram(store, d).and_then(|package| store.uuid(package).ok())
    }

    fn request(&self, cx: &mut Ctx<'_>, egui: &egui::Context, context: Uuid) -> Option<u64> {
        request(cx, egui, Requester::View, context)
    }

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

    fn cancel(&self, cx: &mut Ctx<'_>, request: u64) {
        if let Some(state) = uml_mut(cx.notation_states) {
            state.effective.cancel(request);
        }
    }
}

impl Published {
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
                    kind: line_kind(drawn.kind),
                    origin: origin_words(map.origins),
                })
            })
            .collect()
    }

    fn counterpart(&self, old: &Key) -> Option<Key> {
        let found = archforge_uml::effective::counterpart(old.of::<LocalKey>()?, &self.result)?;
        self.drawn().any(|k| k == found).then(|| Key::new(Arc::clone(found)))
    }

    fn holding(&self, source: Uuid) -> Option<Key> {
        let has = self.result.keys().filter(|k| k.sources().binary_search(&source).is_ok());
        let holders: Vec<&LocalKey> = has.flat_map(|k| std::iter::successors(Some(k), |k| k.parent())).map(|k| &**k).collect();
        self.drawn().find(|k| holders.contains(&k.as_ref())).map(|k| Key::new(Arc::clone(k)))
    }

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
                let rows = card.compartments.iter().flatten().zip(map.rows.iter().flatten());
                (card.title.text().into_owned(), kind, rows.filter(|(_, shown)| *shown.key.local != *local).collect())
            }
            None => {
                let at = rendered.map.lines.iter().position(|m| *m.key.local == *local)?;
                let (from, to) = scene.ends.get(at).copied().flatten()?;
                let name = |end: usize| rendered.cards.get(end).map(|c| c.title.text());
                let name = archforge_shell_api::notation_ui::ends_label(&name(from)?, &name(to)?);
                (name, tr("Effective result · Read only"), Vec::new())
            }
        };
        let wanted = pages.max(1).saturating_mul(PAGE_MAX);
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
            if cursor.is_none() || !read || sources.len() > wanted {
                break;
            }
        }
        let more = sources.len() > wanted;
        sources.truncate(wanted);
        fn by<'a>(refs: &[&SourceRef], shown: &'a Shown) -> Option<&'a SourceRef> {
            shown.sources.iter().find(|s| refs.iter().any(|r| (r.package, r.route) == (s.package, s.route)))
        }
        let unsettled: Vec<&Record> = unsettled(&self.result).collect();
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

    fn source_at(&self, cx: &CtxRef<'_>, source: Uuid) -> SourceAt {
        let read = &self.result.header.context;
        let current = shown(cx).is_some_and(|(project, inspected)| project == read.project && inspected == read.inspected);
        let found = cx.session.as_ref().and_then(|s| Some((s.doc(), s.view(), s.doc().by_uuid(source).filter(|o| s.doc().is_alive(*o))?)));
        let Some((store, notations, o)) = found else {
            return SourceAt { current, ..SourceAt::default() };
        };
        let card = NotationUi::shown(&crate::uml_ui::UmlUi, store, o).unwrap_or(o);
        let cards = archforge_shell_api::editing::figures_showing(store, notations, o, card);
        let figures = cards.into_iter().chain(archforge_diagram::views_of(store, o).1);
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

const OWN_PAGES: u64 = 0;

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

fn line_kind(kind: LineKind) -> Option<String> {
    Some(match kind {
        LineKind::Association => tr("Association"),
        LineKind::AssociationClass => tr("Association class"),
        LineKind::Generalization => tr("Generalization"),
        LineKind::Dependency => tr("Dependency"),
        LineKind::InterfaceRealization => tr("Interface realization"),
        LineKind::PackageImport => tr("Package import"),
        LineKind::PackageAccess => tr("Package access"),
        LineKind::PackageMerge => tr("Package merge"),
        LineKind::Include => tr("Include"),
        LineKind::Leg | LineKind::Extension | LineKind::TemplateBinding | LineKind::Link | LineKind::LinkLeg => return None,
    })
}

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

fn drawing(published: &Arc<Published>) -> Option<Drawing> {
    if published.out_of_time() {
        return None;
    }
    Some(match &published.scene {
        Scene::Arranged(arranged) if arranged.rendered.cards.is_empty() => Drawing::Empty,
        Scene::Arranged(_) => Drawing::Scene(Arc::clone(published) as Arc<dyn Arranged>),
        Scene::CanvasLimit { resource, cards, lines, .. } => {
            let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
            let counts = ((*cards, *lines) != (0, 0)).then(|| (count(*cards), count(*lines)));
            Drawing::CanvasLimit { counts, counted: counted(*resource), cap: published.limits.cap(*resource) }
        }
    })
}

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

fn unsettled(result: &EffectiveResult) -> impl Iterator<Item = &Record> {
    result.elements.iter().chain(&result.members).filter(|r| matches!(r.ty, Some(ResultType::Unresolved(_))))
}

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

fn undecided(open: &[Unresolved]) -> String {
    let first = open.first().map(|u| u.candidate.names.first().map_or_else(|| u.candidate.identity.to_string(), ToString::to_string));
    let n = u64::try_from(open.len()).unwrap_or(u64::MAX);
    #[rustfmt::skip]
    let said = trn("The import cycles this package reaches leave {n} element, {name}, without one stable answer.", "The import cycles this package reaches leave {n} elements, {name} first, without one stable answer.", n);
    fmt(&said, &[("name", &first.unwrap_or_default())])
}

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
