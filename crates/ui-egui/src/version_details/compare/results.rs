use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use archforge_mof::Frozen;
use archforge_mof::compare::CompareError;
use archforge_mof::rows::Rows;
use archforge_notations::differences::{Area, ClassifyError, Difference, classified};
use egui::{Rect, Stroke, StrokeKind, pos2, vec2};

use super::Side;
use crate::explorer::{TreeScroll, scroll_tree};
use crate::i18n::{tr, trn};
use crate::settings::{Look, button, control};
use crate::ux::{self, Palette, types};
use crate::version_details::{Found, MARGIN, about, not_compared, scroll_keys};
use crate::version_load::{MOST_KEPT_BYTES, bytes_of};
use crate::{Shell, VersionRead, VersionReadError};

const CARD: f32 = 50.0;
const PITCH: f32 = 56.0;
const GROUP: f32 = 34.0;
const HEADING: f32 = 20.0;
const LIST_TOP: f32 = 64.0;
const SAID: f32 = 96.0;
const SKELETON_CARDS: usize = 3;
const STOP: &str = "workspace.version-compare.stop";
const STOP_ROW: f32 = 36.0;

pub(crate) type Sides = (Option<String>, Option<String>);

#[derive(Clone, PartialEq)]
pub(crate) struct Key {
    pub(crate) sides: Sides,
    pub(crate) revision: u64,
}

pub(crate) struct Held {
    pub(crate) version: String,
    pub(crate) rows: Arc<Rows>,
    pub(crate) keep: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Origin {
    Read,
    Comparison,
    Unavailable,
    TooLarge,
    Stopped,
}

impl Origin {
    fn settled(self) -> bool {
        matches!(self, Origin::Read | Origin::Unavailable | Origin::TooLarge | Origin::Stopped)
    }
}

pub(crate) struct Failure {
    pub(crate) why: String,
    pub(crate) origin: Origin,
}

impl From<String> for Failure {
    fn from(why: String) -> Self {
        Self { why, origin: Origin::Comparison }
    }
}

pub(crate) type Answer = Result<Arc<Vec<Difference>>, Failure>;

pub(crate) struct Reading {
    pub(crate) of: (PathBuf, u64),
    pub(crate) version: String,
    pub(crate) answer: Receiver<VersionRead>,
    pub(crate) outdated: bool,
}

#[derive(Default)]
pub(crate) struct Results {
    about: Option<(PathBuf, u64)>,
    pub(crate) held: Vec<Held>,
    pub(crate) reading: Option<Reading>,
    pub(crate) comparing: Option<(Key, Receiver<Answer>)>,
    pub(crate) found: Option<(Key, Found, Origin)>,
    pub(crate) scroll: TreeScroll,
}

fn sides(shell: &Shell) -> Option<Sides> {
    let pair = shell.versions.details.as_ref()?.compare.as_ref()?;
    Some((pair.before.version().cloned(), pair.after.version().cloned())).filter(|(before, after)| before != after)
}

fn two_versions(sides: &Sides) -> bool {
    sides.0.is_some() && sides.1.is_some()
}

fn revision_of(sides: &Sides, work: Option<u64>) -> Option<u64> {
    if two_versions(sides) { Some(0) } else { work }
}

pub(crate) fn let_go(shell: &mut Shell) {
    let about = about(shell);
    let r = &mut shell.versions.compare_results;
    if r.about != about {
        *r = Results { about, reading: r.reading.take(), ..Results::default() };
    }
    take_answers(shell);
}

pub(crate) fn keep(shell: &mut Shell, ctx: &egui::Context) {
    let_go(shell);
    let Some(now) = sides(shell) else {
        let r = &mut shell.versions.compare_results;
        (r.held, r.found) = (Vec::new(), None);
        return;
    };
    let waits = shell.versions.details_comparing.is_some() || shell.versions.details_reading.is_some();
    next(shell, now);
    let r = &shell.versions.compare_results;
    if waits || r.reading.is_some() || r.comparing.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

fn answered<T, E: From<String>>(rx: &Receiver<Result<T, E>>) -> Option<Result<T, E>> {
    match rx.try_recv() {
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err(not_compared().into())),
        Ok(answer) => Some(answer),
    }
}

fn take_answers(shell: &mut Shell) {
    let (now, work) = (sides(shell), shell.current_work().map(|s| s.revision()));
    let r = &mut shell.versions.compare_results;
    if let Some(answer) = r.reading.as_ref().and_then(|read| answered(&read.answer))
        && let Some(Reading { of, version, outdated, .. }) = r.reading.take()
        && let Some(sides) = now.clone().filter(|s| s.0.as_ref() == Some(&version) || s.1.as_ref() == Some(&version))
        && r.about.as_ref() == Some(&of)
    {
        match answer {
            Ok(rows) => {
                r.held.retain(|h| [&sides.0, &sides.1].contains(&&Some(h.version.clone())));
                let kept = r.held.iter().filter(|h| h.keep).map(|h| bytes_of(&h.rows)).fold(bytes_of(&rows), usize::saturating_add);
                r.held.push(Held { version, keep: kept <= MOST_KEPT_BYTES, rows });
            }
            Err(_) if outdated || stopped(r, &sides) => {}
            Err(why) => {
                let origin = match why {
                    VersionReadError::Failed(_) => Origin::Read,
                    VersionReadError::TooLarge => Origin::TooLarge,
                    VersionReadError::Unavailable | VersionReadError::Shape => Origin::Unavailable,
                };
                r.found = revision_of(&sides, work).map(|revision| (Key { sides, revision }, Err(why.to_string()), origin));
            }
        }
    }
    if let Some(answer) = r.comparing.as_ref().and_then(|(_, rx)| answered(rx))
        && let Some((key, _)) = r.comparing.take()
        && now.as_ref() == Some(&key.sides)
        && !stopped(r, &key.sides)
        && (answer.is_ok() || revision_of(&key.sides, work) == Some(key.revision))
    {
        if r.found.as_ref().is_none_or(|(shown, ..)| shown.sides != key.sides) {
            r.scroll = TreeScroll::default();
        }
        r.found = Some(match answer {
            Ok(items) => (key, Ok(items), Origin::Comparison),
            Err(Failure { why, origin }) => (key, Err(why), origin),
        });
    }
}

fn stopped(r: &Results, sides: &Sides) -> bool {
    r.found.as_ref().is_some_and(|(shown, _, origin)| shown.sides == *sides && *origin == Origin::Stopped)
}

fn next(shell: &mut Shell, sides: Sides) {
    let work = shell.current_work().filter(|s| !s.interacting()).map(|s| s.revision());
    let Some(revision) = revision_of(&sides, work) else { return };
    let key = Key { sides, revision };
    let r = &shell.versions.compare_results;
    let known = r.found.as_ref().is_some_and(|(shown, _, origin)| *shown == key || (shown.sides == key.sides && origin.settled()));
    if known || r.comparing.is_some() {
        return;
    }
    let held = |v: &String| r.held.iter().find(|h| h.version == *v).map(|h| Got::Rows(h.rows.clone()));
    if let Some(unread) = [&key.sides.0, &key.sides.1].into_iter().flatten().find(|v| held(v).is_none()) {
        return read_side(shell, unread.clone());
    }
    let got = |side: &Option<String>| side.as_ref().map_or_else(|| shell.current_work().map(|s| Got::Live(Box::new(s.doc().freeze()))), held);
    let (Some(before), Some(after)) = (got(&key.sides.0), got(&key.sides.1)) else { return };
    let started = compare(shell.notations, before, after, shell.open_repair());
    let r = &mut shell.versions.compare_results;
    match started {
        Ok(answer) => r.comparing = Some((key, answer)),
        Err(why) => r.found = Some((key, Err(why.to_string()), Origin::Comparison)),
    }
    r.held.retain(|h| h.keep);
}

fn read_side(shell: &mut Shell, version: String) {
    let v = &shell.versions;
    if v.compare_results.reading.is_some() || v.details_comparing.is_some() || v.details_reading.is_some() {
        return;
    }
    let (Some(host), Some(of)) = (shell.services.projects.clone(), v.compare_results.about.clone()) else { return };
    let pair = v.details.as_ref().and_then(|d| d.compare.as_ref());
    let branch = pair.into_iter().flat_map(|p| [&p.before, &p.after]).find_map(|side| match side {
        Side::Branch(b) if b.latest_version.as_ref() == Some(&version) => Some(b.name.clone()),
        _ => None,
    });
    if branch.is_some() && !crate::versions::branches_known(v) {
        return;
    }
    let listed = v.branches.iter().filter(|_| v.branches_failed.is_none()).flatten();
    let mut with_it = listed.filter(|b| !b.current && b.latest_version.as_ref() == Some(&version));
    let branch = branch.map(|held| if with_it.clone().any(|b| b.name == held) { held } else { with_it.next().map_or(held, |b| b.name.clone()) });
    let answer = match branch {
        Some(branch) => host.read_branch_version(&of.0, &branch, version.clone()),
        None => host.read_version(&of.0, version.clone()),
    };
    shell.versions.compare_results.reading = Some(Reading { of, version, answer, outdated: false });
}

enum Got {
    Rows(Arc<Rows>),
    Live(Box<Frozen>),
}

fn compare(
    notations: &'static archforge_notations::Notations,
    before: Got,
    after: Got,
    repair: impl Fn(&mut archforge_mof::Store) + Send + 'static,
) -> std::io::Result<Receiver<Answer>> {
    let (tx, rx) = channel();
    let (tables, junctions) = notations.storage();
    let work = move || {
        let rows = |side| match side {
            Got::Rows(rows) => Ok(rows),
            Got::Live(live) => live.rows(&tables, &junctions).map(Arc::new).map_err(|e| Failure::from(e.to_string())),
        };
        let found = rows(before)
            .and_then(|before| Ok((before, rows(after)?)))
            .and_then(|(before, after)| classified(notations, &before, &after, repair).map_err(failure));
        let _ = tx.send(found.map(|mut items| {
            items.retain(|d| d.class != archforge_core::MODEL);
            items.sort_by_key(|d| d.area);
            Arc::new(items)
        }));
    };
    std::thread::Builder::new().name("archforge-version-compare".into()).spawn(work).map(|_| rx)
}

pub(crate) fn failure(e: ClassifyError) -> Failure {
    let origin = if matches!(e, ClassifyError::Compare(CompareError::TooLarge { .. })) { Origin::TooLarge } else { Origin::Comparison };
    Failure { why: e.to_string(), origin }
}

pub(super) fn draw(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect) {
    let Some(pair) = shell.versions.details.as_ref().and_then(|d| d.compare.clone()) else { return };
    let Some(now) = sides(shell) else {
        let head = if pair.before == Side::CurrentWork { tr("Both sides are your current work.") } else { tr("These two versions are the same.") };
        return say(shell, ui, p, r, &head, &tr("Choose another pair above."));
    };
    let results = &shell.versions.compare_results;
    let found = results.found.as_ref().filter(|(key, ..)| key.sides == now).map(|(_, found, origin)| (found.clone(), *origin));
    let running = results.comparing.as_ref().is_some_and(|(key, _)| key.sides == now) && !stopped(results, &now);
    let r = if running && found.is_some() {
        if button(shell, ui, p, STOP, pos2(column(r).0, r.top()), &tr("Stop"), Look::Secondary, true, None).1.clicked() {
            stop(shell, now.clone());
        }
        Rect::from_min_max(pos2(r.left(), r.top() + STOP_ROW), r.max)
    } else {
        r
    };
    match found {
        None => loading(shell, ui, p, r, now),
        Some((Err(why), Origin::Unavailable)) => say(shell, ui, p, r, &tr("This version can't be shown"), &why),
        Some((Err(_), Origin::TooLarge)) => say(shell, ui, p, r, &tr("Too large to compare"), &tr("Choose another pair above.")),
        Some((Err(why), Origin::Stopped)) => failed(shell, ui, p, r, (&tr("The comparison was stopped."), &why)),
        Some((Err(why), _)) => failed(shell, ui, p, r, (&not_compared(), &why)),
        Some((Ok(items), _)) if items.is_empty() => {
            let head = if two_versions(&now) { tr("These two versions are the same.") } else { tr("This version is the same as your current work.") };
            say(shell, ui, p, r, &head, &tr("Choose another pair above."))
        }
        Some((Ok(items), _)) => list(shell, ui, p, r, &items),
    }
}

fn column(r: Rect) -> (f32, f32) {
    (r.left() + MARGIN, (r.width() - 2.0 * MARGIN).max(0.0))
}

fn say(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, head: &str, body: &str) {
    let (left, width) = column(r);
    let card = Rect::from_min_size(pos2(left, r.top()), vec2(width, SAID));
    let paint = ui.painter();
    paint.rect_filled(card, 8.0, p.surface);
    paint.rect_stroke(card, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let room = Some((width - 40.0).max(0.0));
    ux::text_mid(paint, left + 20.0, card.center().y - if body.is_empty() { 0.0 } else { 11.0 }, head, types::BODY_STRONG, p.text, room);
    ux::text_mid(paint, left + 20.0, card.center().y + 12.0, body, types::SMALL, p.text_secondary, room);
    let _ = control(shell, ui, "workspace.version-compare.said", "status", card, false).accessible_name(format!("{head} {body}").trim_end());
}

fn loading(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, sides: Sides) {
    let (left, width) = column(r);
    let area = Rect::from_min_size(pos2(left, r.top()), vec2(width, SKELETON_CARDS as f32 * PITCH));
    let _ = control(shell, ui, "workspace.version-compare.loading", "status", area, false).accessible_name(tr("Loading"));
    for i in 0..SKELETON_CARDS {
        ui.painter().rect_filled(Rect::from_min_size(pos2(left, r.top() + i as f32 * PITCH), vec2(width, CARD)), 8.0, p.border);
    }
    if button(shell, ui, p, STOP, pos2(left, area.bottom() + 2.0), &tr("Stop"), Look::Secondary, true, None).1.clicked() {
        stop(shell, sides);
    }
}

fn stop(shell: &mut Shell, sides: Sides) {
    let Some(revision) = revision_of(&sides, shell.current_work().map(|s| s.revision())) else { return };
    shell.versions.compare_results.found = Some((Key { sides, revision }, Err(String::new()), Origin::Stopped));
}

pub(crate) fn forget_reads(shell: &mut Shell) {
    let r = &mut shell.versions.compare_results;
    if let Some(read) = r.reading.as_mut() {
        read.outdated = true;
    }
    if matches!(r.found, Some((.., Origin::Read | Origin::Unavailable))) {
        r.found = None;
    }
}

fn failed(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, (words, why): (&str, &str)) {
    let (left, width) = column(r);
    let at = Rect::from_min_size(pos2(left, r.top()), vec2((width - 80.0).max(0.0), 28.0));
    let said = control(shell, ui, "workspace.version-compare.failed", "status", at, false);
    let _ = if why.is_empty() { said } else { said.on_hover_text(why) }.accessible_name(words);
    ux::text_mid(ui.painter(), left, at.center().y, words, types::SMALL, p.danger, Some(at.width()));
    if button(shell, ui, p, "workspace.version-compare.retry", pos2(at.right() + 8.0, r.top()), &tr("Retry"), Look::Secondary, true, None).1.clicked()
    {
        shell.versions.compare_results.found = None;
    }
}

fn list(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect, items: &[Difference]) {
    let (left, width) = column(r);
    let count = |area| items.iter().filter(|d| d.area == area).count();
    let (model, diagrams, skills) = (count(Area::Model), count(Area::Diagram), count(Area::Skill));
    let head = trn("{n} difference", "{n} differences", items.len() as u64);
    let shown = ux::text(ui.painter(), r.min + vec2(MARGIN, 0.0), &head, types::SECTION, p.text, Some(width));
    let _ = control(shell, ui, "workspace.version-compare.count", "status", shown, false).accessible_name(&head);
    let parts = [
        (model > 0).then(|| trn("{n} model element", "{n} model elements", model as u64)),
        (diagrams > 0).then(|| trn("{n} diagram", "{n} diagrams", diagrams as u64)),
        (skills > 0).then(|| trn("{n} skill", "{n} skills", skills as u64)),
    ];
    let breakdown = parts.into_iter().flatten().collect::<Vec<_>>().join(" · ");
    ux::text(ui.painter(), pos2(left, r.top() + 32.0), &breakdown, types::SMALL, p.text_secondary, Some(width));
    let groups = [(tr("Model elements"), Area::Model, model), (tr("Diagrams"), Area::Diagram, diagrams), (tr("Skills"), Area::Skill, skills)];
    let content: f32 = groups.iter().filter(|g| g.2 > 0).map(|g| GROUP + g.2 as f32 * PITCH).sum();
    let top = r.top() + LIST_TOP;
    let tree = Rect::from_min_max(pos2(r.left(), top), pos2(r.right() - 1.0, r.bottom().max(top)));
    if shell.panels.menu.is_none() && crate::actions::free(shell) {
        let explorer = shell.explorer.focused;
        scroll_keys(ui, explorer, &mut shell.versions.compare_results.scroll, PITCH, (tree.bottom() - top - 8.0).max(1.0));
    }
    let offset = scroll_tree(ui, p, tree, top, content as usize, 1.0, 0.0, true, None, &mut shell.versions.compare_results.scroll);
    let mut clip = ui.new_child(egui::UiBuilder::new().max_rect(tree));
    clip.set_clip_rect(tree);
    let mut y = top - offset;
    for (label, area, n) in groups.iter().filter(|g| g.2 > 0) {
        ux::text(clip.painter(), pos2(left, y), &label.to_uppercase(), types::EYEBROW_SMALL, p.text_secondary, None);
        let g = ux::galley(clip.painter(), &n.to_string(), types::EYEBROW_SMALL, p.text_muted, None);
        clip.painter().galley(pos2(r.right() - MARGIN - g.size().x, y), g, p.text_muted.into());
        y += HEADING;
        for d in items.iter().filter(|d| d.area == *area) {
            let card = Rect::from_min_size(pos2(left, y), vec2(width, CARD));
            if card.intersects(tree) {
                clip.painter().rect_filled(card, 8.0, p.surface);
                clip.painter().rect_stroke(card, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
                crate::versions::change_row(shell, &clip, p, card, &format!("workspace.version-compare.change.{}.{}", d.id, d.class.0), d, false);
            }
            y += PITCH;
        }
        y += GROUP - HEADING;
    }
}
