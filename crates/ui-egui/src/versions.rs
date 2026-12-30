use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};

use archforge_mof::rows::Rows;
use archforge_notations::differences::{Area, ChangeKind, Converted, Difference, ValueTypes};
use egui::{Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use ux::Colour;

use crate::chat_words::{Clock, date_and_time, seconds_of};
use crate::explorer::{TreeScroll, scroll_tree};
use crate::i18n::{fmt, tr, tr_ctx, trn};
use crate::panels::MenuId;
use crate::settings::{Look, button, control, focus_ring};
use crate::ux::{self, Palette, icons, types};
use crate::{BranchEntry, Shell, VersionEntry, VersionRead, VersionsPage, widgets};

const PAGE: usize = 50;

pub(crate) const BRANCH_MENU: MenuId = MenuId::shell("branch");
const HEADER: f32 = 40.0;
const ROW: f32 = 48.0;
const PITCH: f32 = 50.0;
const SHARED: f32 = 16.0;
const SHARED_PITCH: f32 = 18.0;
const BRANCH: f32 = 36.0;
const BRANCH_PITCH: f32 = 42.0;
const UNDER_BRANCHES: f32 = 3.0 * HEADER + 2.0 * PITCH;
const UNDER_CHANGES: f32 = 8.0 + HEADER + 2.0 * PITCH;
const LEAST_BRANCHES: f32 = BRANCH + 4.0;
const CHANGE: f32 = 44.0;
const CHANGE_PITCH: f32 = 46.0;
const GROUP: f32 = 24.0;
const FILTER_FROM: usize = 12;
const MOST_OF_COLUMN: f32 = 0.5;
pub(crate) type Compared = (Option<String>, u64);
const SKELETON_ROWS: usize = 6;

#[derive(Default)]
pub struct State {
    pub(crate) about: Option<(PathBuf, u64)>,
    asked: bool,
    pub(crate) reading: Option<Receiver<Result<VersionsPage, String>>>,
    pub(crate) page: Option<VersionsPage>,
    pub(crate) branches: Option<Vec<BranchEntry>>,
    pub(crate) branches_cut: bool,
    branches_reading: Option<Receiver<Result<(Vec<BranchEntry>, bool), String>>>,
    pub(crate) branches_failed: Option<String>,
    pub(crate) branches_asked: bool,
    branches_open: Option<bool>,
    pub(crate) failed: Option<String>,
    pub(crate) stale: bool,
    pub(crate) switching: Option<crate::switch_ask::Switching>,
    pub(crate) making: Option<crate::branch_ask::Making>,
    pub(crate) counting: Option<crate::branch_ask::Counting>,
    last_unsure: bool,
    pub(crate) working: usize,
    pub(crate) unavailable: BTreeMap<String, Option<String>>,
    pub(crate) load_failed: Option<LoadFailed>,
    base: Option<(Option<String>, Arc<Rows>)>,
    reading_base: Option<(String, Receiver<VersionRead>)>,
    pub(crate) comparing: Option<(Compared, Receiver<Result<Vec<Difference>, String>>)>,
    pub(crate) compared: Option<Compared>,
    pub(crate) changes: Vec<Difference>,
    pub(crate) compare_failed: Option<String>,
    pub(crate) filter: String,
    changes_scroll: TreeScroll,
    pub(crate) more_reading: Option<Receiver<Result<VersionsPage, String>>>,
    pub(crate) more_failed: Option<String>,
    pub(crate) selected: Option<String>,
    described_only: bool,
    pub(crate) dialog: Option<crate::save_version::Dialog>,
    pub(crate) restoring: Option<crate::restore_ask::Restoring>,
    pub(crate) details: Option<crate::version_details::Details>,
    pub(crate) details_comparing: Option<crate::version_details::Running<Arc<Vec<Difference>>>>,
    pub(crate) details_reading: Option<crate::version_details::Running<VersionsPage>>,
    pub(crate) compare_results: crate::version_details::compare::results::Results,
    pub(crate) element: Option<crate::change_view::OpenedElement>,
    pub(crate) element_reading: Option<crate::change_view::ElementReading>,
    pub(crate) focus_save: bool,
    working_folded: bool,
    history_folded: bool,
    scroll: TreeScroll,
    branches_scroll: TreeScroll,
    held: Option<egui::Id>,
    follow: Option<egui::Id>,
}

#[derive(Clone)]
pub(crate) struct LoadFailed {
    pub(crate) commit: String,
    pub(crate) label: Option<String>,
    pub(crate) why: String,
}

pub(crate) fn refresh(shell: &mut Shell, ctx: &egui::Context) {
    let about = shell.project.as_ref().map(|o| (o.path.clone(), shell.session_generation()));
    let v = &mut shell.versions;
    if about != v.about {
        if about.as_ref().map(|a| &a.0) != v.about.as_ref().map(|a| &a.0) {
            v.unavailable.clear();
            (v.load_failed, v.branches, v.branches_open, v.branches_cut) = (None, None, None, false);
        }
        (v.branches_reading, v.branches_failed, v.branches_asked) = (None, None, false);
        if shell.panels.menu.is_some_and(|m| m.index_in(BRANCH_MENU).is_some()) {
            shell.panels.menu = None;
        }
        (v.about, v.page, v.failed, v.reading, v.asked) = (about, None, None, None, false);
        v.scroll = TreeScroll::default();
        (v.working, v.changes, v.compare_failed) = (0, Vec::new(), None);
        (v.base, v.reading_base, v.comparing, v.compared) = (None, None, None, None);
        (v.filter, v.changes_scroll) = (String::new(), TreeScroll::default());
        (v.more_reading, v.more_failed, v.selected, v.described_only, v.last_unsure) = (None, None, None, false, false);
        (v.element, v.element_reading) = (None, None);
    }
    let answer = match v.reading.as_ref().map(Receiver::try_recv) {
        Some(Ok(answer)) => Some(answer),
        Some(Err(TryRecvError::Disconnected)) => Some(Err("the read stopped without an answer".to_string())),
        _ => None,
    };
    match answer {
        Some(Ok(page)) => (v.reading, v.page, v.last_unsure) = (None, Some(page), false),
        Some(Err(why)) => {
            if v.last_unsure {
                (v.working, v.changes, v.compared, v.comparing) = (0, Vec::new(), None, None);
                v.compare_failed = Some(why.clone());
            }
            (v.reading, v.failed) = (None, Some(why));
        }
        None => {}
    }
    take_more(v);
    let waiting = v.branches_reading.is_some();
    if take_branches(v) && shell.panels.menu.is_some_and(|m| m.index_in(BRANCH_MENU).is_some()) {
        shell.panels.menu = None;
    }
    if waiting && v.branches_reading.is_none() {
        ctx.request_repaint();
    }
    if (!v.asked || v.stale) && v.reading.is_none() {
        read(shell);
    }
    let v = &mut shell.versions;
    let reads = (&v.reading, &v.branches_reading);
    if let (false, (None, None), Some(host), Some((path, _))) = (v.branches_asked, reads, &shell.services.projects, &v.about) {
        (v.branches_asked, v.branches_reading) = (true, Some(host.branches(path)));
    }
    keep_changes(shell);
    let v = &shell.versions;
    if v.reading.is_some() || v.more_reading.is_some() || v.reading_base.is_some() || v.comparing.is_some() || v.branches_reading.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

fn keep_changes(shell: &mut Shell) {
    take_change_answers(shell);
    let (Some(key), Some(session)) = (working_key(shell), shell.session.as_ref()) else { return };
    if shell.versions.compared.as_ref() == Some(&key) || shell.versions.comparing.is_some() {
        return;
    }
    let notations = shell.notations;
    let (tables, junctions) = notations.storage();
    let repair = shell.open_repair();
    let v = &mut shell.versions;
    let Some(before) = base_held(notations, v, &key.0) else {
        if let Some(hash) = key.0.as_ref().filter(|hash| v.reading_base.as_ref().is_none_or(|(h, _)| h != *hash))
            && let Some((host, (path, _))) = shell.services.projects.as_ref().zip(v.about.as_ref())
        {
            v.reading_base = Some((hash.clone(), host.read_version(path, hash.clone())));
        }
        return;
    };
    let frozen = session.doc().freeze();
    let (tx, rx) = std::sync::mpsc::channel();
    let compare = move || {
        let after = frozen.rows(&tables, &junctions).map_err(|e| e.to_string());
        let found =
            after.and_then(|after| archforge_notations::differences::classified(notations, &before, &after, repair).map_err(|e| e.to_string()));
        let _ = tx.send(found);
    };
    match std::thread::Builder::new().name("archforge-working-changes".into()).spawn(compare) {
        Ok(_) => v.comparing = Some((key, rx)),
        Err(e) => settle_changes(shell, key, Err(e.to_string())),
    }
}

pub(crate) fn working_key(shell: &Shell) -> Option<Compared> {
    let v = &shell.versions;
    let comparable = shell.viewing.is_none() && v.page.is_some() && last_known(v);
    let session = shell.session.as_ref().filter(|s| comparable && !s.interacting())?;
    Some((last_version(v), session.revision()))
}

pub(crate) fn base_held(notations: &archforge_notations::Notations, v: &State, last: &Option<String>) -> Option<Arc<Rows>> {
    match (&v.base, last) {
        (Some((hash, rows)), _) if hash == last => Some(rows.clone()),
        (_, Some(_)) => None,
        (_, None) => {
            let (tables, junctions) = notations.storage();
            Some(Arc::new(Rows { tables: vec![Vec::new(); tables.len()], junctions: vec![Vec::new(); junctions.len()], ..Rows::default() }))
        }
    }
}

fn take_change_answers(shell: &mut Shell) {
    let v = &mut shell.versions;
    if let Some((hash, rx)) = &v.reading_base {
        let answer = match rx.try_recv() {
            Err(TryRecvError::Empty) => None,
            Ok(answer) => Some(answer),
            Err(TryRecvError::Disconnected) => Some(Err("the read stopped without an answer".to_string().into())),
        };
        let hash = hash.clone();
        match answer {
            None => {}
            Some(Ok(rows)) => (v.reading_base, v.base) = (None, Some((Some(hash), rows))),
            Some(Err(why)) => {
                let revision = shell.session.as_ref().map_or(0, |s| s.revision());
                shell.versions.reading_base = None;
                if last_known(&shell.versions) && last_version(&shell.versions).as_ref() == Some(&hash) {
                    settle_changes(shell, (Some(hash), revision), Err(why.to_string()));
                }
            }
        }
    }
    let Some((key, rx)) = &shell.versions.comparing else { return };
    let answer = match rx.try_recv() {
        Err(TryRecvError::Empty) => return,
        Ok(answer) => answer,
        Err(TryRecvError::Disconnected) => Err("the comparison stopped without an answer".to_string()),
    };
    let key = key.clone();
    shell.versions.comparing = None;
    let moved = shell.session.as_ref().map(|s| s.revision()) != Some(key.1);
    if last_known(&shell.versions) && key.0 == last_version(&shell.versions) && (!moved || answer.is_ok()) {
        settle_changes(shell, key, answer);
    }
}

pub(crate) fn settle_changes(shell: &mut Shell, key: Compared, answer: Result<Vec<Difference>, String>) {
    let v = &mut shell.versions;
    v.compared = Some(key);
    let (found, failed) = match answer {
        Ok(found) => (found.into_iter().filter(|d| d.class != archforge_core::MODEL).collect::<Vec<_>>(), None),
        Err(why) => (Vec::new(), Some(why)),
    };
    (v.working, v.changes, v.compare_failed) = (found.len(), found, failed);
}

fn take_more(v: &mut State) {
    let answer = match v.more_reading.as_ref().map(Receiver::try_recv) {
        Some(Ok(answer)) => answer,
        Some(Err(TryRecvError::Disconnected)) => Err("the read stopped without an answer".to_string()),
        _ => return,
    };
    v.more_reading = None;
    match (answer, v.page.as_mut()) {
        (Ok(next), Some(page)) => {
            page.more = next.more && !next.versions.is_empty();
            page.versions.extend(next.versions);
        }
        (Ok(_), None) => {}
        (Err(why), _) => v.more_failed = Some(why),
    }
}

fn take_branches(v: &mut State) -> bool {
    let answer = match v.branches_reading.as_ref().map(Receiver::try_recv) {
        Some(Ok(answer)) => answer,
        Some(Err(TryRecvError::Disconnected)) => Err("the read stopped without an answer".to_string()),
        _ => return false,
    };
    v.branches_reading = None;
    let Ok((listed, cut)) = answer.map_err(|why| v.branches_failed = Some(why)) else { return false };
    let moved = v.branches.as_ref().is_none_or(|old| old.iter().map(|b| &b.name).ne(listed.iter().map(|b| &b.name)));
    (v.branches, v.branches_cut, v.branches_failed) = (Some(listed), cut, None);
    moved
}

pub(crate) fn branches_known(v: &State) -> bool {
    v.branches_asked && v.branches_reading.is_none()
}

pub(crate) fn read_more(shell: &mut Shell) {
    let v = &shell.versions;
    let after = v.page.as_ref().and_then(|page| page.versions.last()).map(|last| last.hash.clone());
    let (Some(host), Some((path, _)), Some(after)) = (shell.services.projects.clone(), v.about.clone(), after) else { return };
    let v = &mut shell.versions;
    (v.more_failed, v.more_reading) = (None, Some(host.versions(&path, Some(after), PAGE)));
}

fn read(shell: &mut Shell) {
    let (Some(host), Some((path, _))) = (shell.services.projects.clone(), shell.versions.about.clone()) else { return };
    let v = &mut shell.versions;
    v.last_unsure |= v.stale;
    (v.failed, v.stale, v.asked, v.more_reading, v.more_failed, v.branches_asked) = (None, false, true, None, None, false);
    v.reading = Some(host.versions(&path, None, PAGE));
}

pub(crate) fn last_saved(v: &State, clock: Clock) -> Option<String> {
    v.page.as_ref()?.versions.first().map(|version| when(&version.date, clock))
}

pub(crate) fn last_version(v: &State) -> Option<String> {
    v.page.as_ref().and_then(|page| page.versions.first()).map(|version| version.hash.clone())
}

pub(crate) fn last_known(v: &State) -> bool {
    !v.stale && !v.last_unsure
}

pub(crate) fn settled(shell: &Shell) -> bool {
    let v = &shell.versions;
    let now = shell.session.as_ref().map(|s| (last_version(v), s.revision()));
    last_known(v) && v.compared.is_some() && v.compared == now && v.comparing.is_none() && v.reading_base.is_none()
}

fn working_words(shell: &Shell) -> Option<String> {
    let page = shell.versions.page.as_ref()?;
    let untouched = shell.session.as_ref().is_some_and(|s| !s.is_dirty()) && !shell.typing_unkept();
    if page.versions.is_empty() {
        Some(tr("No versions yet. Save version records your first one."))
    } else if !settled(shell) {
        shell.viewing.is_none().then(|| tr("Loading"))
    } else if untouched && shell.versions.working == 0 {
        Some(tr("No changes since the last version."))
    } else {
        None
    }
}

fn header(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, section: (&str, &str, Option<bool>, Option<String>)) -> bool {
    let (id, label, open, count) = section;
    let row = Rect::from_min_max(pos2(r.left() + 12.0, y + 6.0), pos2(r.right() - 12.0, y + HEADER - 6.0));
    let resp = control(shell, ui, &format!("workspace.versions.{id}"), "button", row, open.is_some());
    let _ = resp.clone().accessible_name(label);
    let paint = ui.painter();
    focus_ring(paint, p, row, 6.0, &resp);
    if let Some(open) = open {
        let chevron = Rect::from_center_size(pos2(r.left() + 24.0, row.center().y), Vec2::splat(12.0));
        ux::icon_in(paint, chevron, if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT }, p.text_secondary);
    }
    let beside = if id == "working" { 150.0 } else { 80.0 };
    ux::text(paint, pos2(r.left() + 38.0, row.center().y - 9.5), label, types::UI, p.text, Some((r.width() - beside).max(0.0)));
    if let Some(n) = count {
        let g = ux::galley(paint, &n, types::CAPTION, p.text_muted, None);
        paint.galley(pos2(r.right() - 16.0 - g.size().x, row.center().y - g.size().y / 2.0), g, p.text_muted.into());
    }
    resp.clicked() && open.is_some()
}

fn rule(ui: &egui::Ui, p: &Palette, r: Rect, y: f32) {
    ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), y), vec2(r.width() - 1.0, 1.0)), 0.0, p.border);
}

pub(crate) fn draw(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect) {
    ux::text(ui.painter(), r.min + vec2(20.0, 21.0), &tr("Versions").to_uppercase(), types::EYEBROW, p.text, Some((r.width() - 40.0).max(0.0)));
    let mut y = r.top() + 56.0;
    rule(ui, p, r, y);
    y = branches(shell, ui, p, r, y);
    rule(ui, p, r, y);
    y = working(shell, ui, p, r, y);
    rule(ui, p, r, y);
    history(shell, ui, p, r, y);
    follow_keys(shell, ui);
}

fn follow_keys(shell: &mut Shell, ui: &egui::Ui) {
    let now = ui.memory(|m| m.focused());
    let was = std::mem::replace(&mut shell.versions.held, now);
    shell.versions.follow = now.filter(|id| Some(*id) != was);
    if shell.versions.follow.is_some() {
        ui.ctx().request_repaint();
    }
}

fn branches(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32) -> f32 {
    let mut listed = shell.versions.branches.clone().unwrap_or_default();
    let host = shell.services.projects.as_ref().zip(shell.versions.about.as_ref());
    if let Some(now) = host.and_then(|(host, (path, _))| host.current_branch(path)) {
        listed.iter_mut().for_each(|b| b.current = b.name.eq_ignore_ascii_case(&now));
    }
    let open = shell.versions.branches_open.unwrap_or(listed.len() > 1 || shell.versions.branches_failed.is_some());
    let count = (!listed.is_empty()).then(|| listed.len().to_string());
    if header(shell, ui, p, r, y, ("branches", &tr("Branches"), Some(open), count)) {
        shell.versions.branches_open = Some(!open);
    }
    if crate::branch_ask::offered(shell) {
        let plus = Rect::from_center_size(pos2(r.right() - 48.0, y + HEADER / 2.0), Vec2::splat(24.0));
        let resp = control(shell, ui, "workspace.versions.branches.new", "button", plus, true).on_hover_text(tr("New branch…"));
        focus_ring(ui.painter(), p, plus, 6.0, &resp);
        ux::icon_in(ui.painter(), Rect::from_center_size(plus.center(), Vec2::splat(14.0)), &icons::PLUS, p.text_secondary);
        if resp.accessible_name(tr("New branch…")).clicked() {
            crate::branch_ask::open(shell);
        }
    }
    let y = y + HEADER;
    if !open {
        return y;
    }
    let failed = shell.versions.branches_failed.clone();
    let above = if failed.is_some() { 52.0 } else { 0.0 };
    let merged = tr("Branches can't be merged yet.");
    let n = listed.len().to_string();
    let cut = fmt(&tr("Only the first {n} branches are listed."), &[("n", &n)]);
    let words = if shell.versions.branches_cut { format!("{cut}\n{merged}") } else { merged };
    let g = ux::galley_rows(ui.painter(), &words, types::CAPTION, p.text_muted, Some((r.width() - 40.0).max(1.0)), 4);
    let (tail, rows) = (g.size().y + 12.0, listed.len() as f32 * BRANCH_PITCH);
    let least = LEAST_BRANCHES.min(above + rows);
    let height = (above + rows + tail + 8.0).min(r.height() * 0.3).min((r.bottom() - y - UNDER_BRANCHES).max(least));
    let tree = Rect::from_min_size(pos2(r.left(), y), vec2(r.width() - 1.0, height));
    let span = |i: usize| (above + i as f32 * BRANCH_PITCH, above + i as f32 * BRANCH_PITCH + BRANCH);
    let ids = |part: &'static str| {
        listed.iter().enumerate().map(move |(i, b)| (widgets::egui_id(&format!("workspace.versions.branch.{part}.{}", b.name)), span(i)))
    };
    let retry = widgets::egui_id("workspace.versions.branches.retry");
    let parts = ids("more").chain([(retry, (0.0, 44.0))]).collect::<Vec<_>>();
    if let Some(span) = key_rows(shell, ui, &ids("row").collect::<Vec<_>>(), &parts, Some(retry), (height - BRANCH).max(BRANCH_PITCH)) {
        bring(&mut shell.versions.branches_scroll, span, height);
    }
    let offset = scroll_tree(ui, p, tree, y, listed.len(), BRANCH_PITCH, above + tail, true, None, &mut shell.versions.branches_scroll);
    let mut clip = ui.new_child(egui::UiBuilder::new().max_rect(tree));
    clip.set_clip_rect(tree);
    if let Some(why) = failed {
        let ids = ["workspace.versions.branches.failed", "workspace.versions.branches.retry"];
        banner(shell, &clip, p, (r, y - offset), ids, (&tr("The branches couldn't be read."), &why), |s| s.versions.branches_asked = false);
    }
    for (i, b) in listed.iter().enumerate() {
        let area = Rect::from_min_size(pos2(r.left() + 8.0, y + above + i as f32 * BRANCH_PITCH - offset), vec2(r.width() - 16.0, BRANCH));
        if area.intersects(tree.expand2(vec2(0.0, BRANCH_PITCH))) {
            branch_row(shell, &clip, p, (area, i), b);
        }
    }
    let note = Rect::from_min_size(pos2(r.left() + 20.0, y + above + rows - offset + 4.0), g.size());
    let _ = control(shell, &clip, "workspace.versions.branches.note", "status", note, false).accessible_name(words.as_str());
    clip.painter().galley(note.min, g, p.text_muted.into());
    tree.bottom() + 8.0
}

type Span = (f32, f32);

fn key_rows(shell: &Shell, ui: &egui::Ui, rows: &[(egui::Id, Span)], parts: &[(egui::Id, Span)], entry: Option<egui::Id>, page: f32) -> Option<Span> {
    let on_entry = entry.filter(|&id| ui.memory(|m| m.has_focus(id)));
    let at = rows.iter().position(|&(id, _)| ui.memory(|m| m.has_focus(id)));
    let pressed = |key| ui.input_mut(|i| crate::actions::take_alone(i, key));
    let next = match at {
        _ if shell.panels.menu.is_some() => None,
        _ if on_entry.is_some() && pressed(egui::Key::ArrowDown) => (!rows.is_empty()).then_some(0),
        Some(at) if pressed(egui::Key::ArrowDown) => (at + 1 < rows.len()).then_some(at + 1),
        Some(at) if pressed(egui::Key::ArrowUp) => at.checked_sub(1),
        Some(at) => paged(ui, rows, at, page),
        _ => None,
    };
    if let Some(i) = next {
        ui.memory_mut(|m| m.request_focus(rows[i].0));
    }
    let arrows = egui::EventFilter { vertical_arrows: true, ..Default::default() };
    if let Some(id) = next.or(at).map(|i| rows[i].0).or(on_entry) {
        ui.memory_mut(|m| m.set_focus_lock_filter(id, arrows));
    }
    let followed = rows.iter().chain(parts).find(|(id, _)| shell.versions.follow == Some(*id));
    next.map(|i| rows[i].1).or(followed.map(|(_, span)| *span))
}

fn paged(ui: &egui::Ui, rows: &[(egui::Id, Span)], at: usize, page: f32) -> Option<usize> {
    let from = rows.get(at)?.1.0;
    let mut to = from;
    crate::version_details::page_keys(ui, &mut to, page);
    if to > from {
        rows.iter().rposition(|(_, (top, _))| *top <= to).map(|i| i.max((at + 1).min(rows.len() - 1)))
    } else if to < from {
        rows.iter().position(|(_, (top, _))| *top >= to).map(|i| i.min(at.saturating_sub(1)))
    } else {
        None
    }
}

fn bring(scroll: &mut TreeScroll, (from, to): (f32, f32), view: f32) {
    scroll.offset = scroll.offset.max(to - view).min(from);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Switch,
    Rename,
    Delete,
}

fn branch_row(shell: &mut Shell, ui: &egui::Ui, p: &Palette, (area, i): (Rect, usize), b: &BranchEntry) {
    let unsaved = if b.current { shell.shown_unsaved() } else { b.unsaved };
    let date = b.latest.as_deref().map(|d| when(d, crate::chat_panel::clock(shell)));
    let current = tr_ctx("branch", "Current");
    let said = [Some(b.shown.clone()), b.current.then(|| current.clone()), unsaved.then(|| tr("Unsaved changes")), date.clone()];
    let id = |part: &str| format!("workspace.versions.branch.{part}.{}", b.name);
    let resp = if b.current {
        widgets::record_visible(ui, &mut shell.registry, &id("row"), "row", area);
        ui.interact(area, widgets::egui_id(&id("row")), egui::Sense::focusable_noninteractive())
    } else {
        control(shell, ui, &id("row"), "row", area, true)
    };
    let _ = resp.clone().accessible_name(said.into_iter().flatten().collect::<Vec<_>>().join(", "));
    let menu = BRANCH_MENU.at(i);
    let renames = !b.name.eq_ignore_ascii_case("main") && crate::branch_ask::offered(shell);
    let entries = [(Entry::Switch, !b.current), (Entry::Rename, renames), (Entry::Delete, renames && !b.current)]
        .into_iter()
        .filter_map(|(e, on)| on.then_some(e))
        .collect::<Vec<_>>();
    let paint = ui.painter();
    if b.current {
        paint.rect_filled(area, 8.0, p.accent_tint);
    }
    focus_ring(paint, p, area, 8.0, &resp);
    let mid = area.center().y;
    ux::icon_in(paint, Rect::from_center_size(pos2(area.left() + 16.0, mid), Vec2::splat(14.0)), &icons::BRANCH, p.text_secondary);
    let mut right = area.right() - if entries.is_empty() { 10.0 } else { 36.0 };
    if let Some(date) = &date {
        let g = ux::galley(paint, date, types::CAPTION, p.text_muted, None);
        right -= g.size().x;
        paint.galley(pos2(right, mid - g.size().y / 2.0), g, p.text_muted.into());
        right -= 10.0;
    }
    if unsaved {
        paint.circle_filled(pos2(right - 3.0, mid), 3.0, p.amber);
        right -= 14.0;
    }
    let ink = if b.current { p.accent } else { p.text };
    let name = ux::text(paint, pos2(area.left() + 32.0, mid - 9.5), &b.shown, types::UI, ink, Some((right - area.left() - 32.0).max(0.0)));
    if b.current {
        let room = (right - name.right() - 8.0).max(0.0);
        ux::text(paint, pos2(name.right() + 8.0, mid - 8.0), &current, types::CAPTION, p.text_muted, Some(room));
    } else if resp.clicked() {
        switch_to(shell, b.name.clone());
    }
    if entries.is_empty() {
        if shell.panels.menu == Some(menu) {
            shell.panels.menu = None;
        }
        return;
    }
    let more = Rect::from_center_size(pos2(area.right() - 18.0, mid), Vec2::splat(28.0));
    let open = shell.panels.menu == Some(menu);
    let more_resp = control(shell, ui, &id("more"), "button", more, true).on_hover_text(tr("More"));
    if more_resp.hovered() || open {
        ui.painter().rect_filled(more, 6.0, p.page);
    }
    ux::icon_mid(ui.painter(), more.center(), &icons::MORE, if more_resp.hovered() || open { p.text_secondary } else { p.text_muted });
    if more_resp.clicked() {
        shell.panels.menu = if open { None } else { Some(menu) };
    }
    let anchor = Rect::from_min_max(pos2(more.right() - 180.0, more.top()), more.max);
    let items = entries
        .iter()
        .map(|e| match e {
            Entry::Switch => tr("Switch"),
            Entry::Rename => tr("Rename…"),
            Entry::Delete => tr("Delete…"),
        })
        .collect::<Vec<_>>();
    let chosen = if shell.panels.menu == Some(menu) { crate::panels::menu(shell, ui, p, anchor, &id("menu"), &items) } else { None };
    match chosen.and_then(|at| entries.get(at)) {
        Some(Entry::Switch) => _ = switch_to(shell, b.name.clone()),
        Some(Entry::Rename) => crate::branch_ask::open_rename(shell, b),
        Some(Entry::Delete) => crate::branch_ask::open_delete(shell, b),
        None => {}
    }
}

pub(crate) fn switch_to(shell: &mut Shell, name: String) -> bool {
    if let Err(why) = shell.ask_switch_branch(name) {
        let words = crate::version_chip::refused_words(shell, why);
        shell.canvas.say_refused_step(words);
        return false;
    }
    true
}

fn working(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32) -> f32 {
    let open = !shell.versions.working_folded;
    if header(shell, ui, p, r, y, ("working", &tr("Working changes"), Some(open), None)) {
        shell.versions.working_folded = open;
    }
    let label = tr("Save version…");
    let width = (ux::galley(ui.painter(), &label, types::UI, p.text, None).size().x + 20.0).ceil();
    let off = crate::save_version::off_because(shell);
    let at = pos2(r.right() - 16.0 - width, y + 6.0);
    let look = if off.is_none() { Look::Primary } else { Look::Secondary };
    let (_, resp) = button(shell, ui, p, "workspace.versions.save", at, &label, look, off.is_none(), off.as_deref());
    if resp.clicked() {
        crate::save_version::open(shell);
    }
    if shell.versions.focus_save && !crate::save_version::waiting(shell) {
        shell.versions.focus_save = false;
        resp.request_focus();
    }
    let next = y + HEADER;
    if !open {
        return next;
    }
    if !shell.versions.changes.is_empty() || shell.versions.compare_failed.is_some() {
        return changes(shell, ui, p, r, next);
    }
    let Some(words) = working_words(shell) else { return next };
    let g = ux::galley_rows(ui.painter(), &words, types::SMALL, p.text_secondary, Some((r.width() - 40.0).max(1.0)), 3);
    let h = g.size().y;
    if r.bottom() - next - h - 21.0 < UNDER_CHANGES {
        return next;
    }
    ui.painter().galley(pos2(r.left() + 20.0, next), g, p.text_secondary.into());
    next + h + 21.0
}

fn changes(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32) -> f32 {
    if let Some(why) = shell.versions.compare_failed.clone() {
        let words = tr("The changes couldn't be compared.");
        let area = Rect::from_min_size(pos2(r.left() + 20.0, y), vec2((r.width() - 40.0).max(0.0), 21.0));
        let _ = control(shell, ui, "workspace.versions.changes.failed", "status", area, false).on_hover_text(why).accessible_name(&words);
        ux::text(ui.painter(), area.min, &words, types::SMALL, p.danger, Some(area.width()));
        return y + 29.0;
    }
    let filter = if shell.versions.changes.len() > FILTER_FROM { 38.0 } else { 0.0 };
    if r.bottom() - y - UNDER_CHANGES < filter + GROUP + CHANGE_PITCH {
        return y;
    }
    let mut top = y;
    if shell.versions.changes.len() > FILTER_FROM {
        filter_field(shell, ui, p, Rect::from_min_size(pos2(r.left() + 16.0, y), vec2((r.width() - 32.0).max(0.0), 30.0)));
        top += 38.0;
    }
    let needle = crate::home_search::Typed::phrase(if shell.versions.changes.len() > FILTER_FROM { &shell.versions.filter } else { "" });
    let holds = |d: &&Difference| needle.in_any(&[d.name.as_deref().unwrap_or("")]);
    let group = |area: Area| shell.versions.changes.iter().filter(|d| d.area == area).filter(holds).cloned().collect::<Vec<_>>();
    let groups = [(tr("Model elements"), group(Area::Model)), (tr("Diagrams"), group(Area::Diagram)), (tr("Skills"), group(Area::Skill))];
    let content: f32 = groups.iter().filter(|(_, g)| !g.is_empty()).map(|(_, g)| GROUP + g.len() as f32 * CHANGE_PITCH).sum();
    let height = (content + 8.0).min(r.height() * MOST_OF_COLUMN).min((r.bottom() - top - UNDER_CHANGES).max(0.0));
    let tree = Rect::from_min_size(pos2(r.left(), top), vec2(r.width() - 1.0, height));
    let mut spans = Vec::new();
    let mut below = 0.0;
    for (_, group) in groups.iter().filter(|(_, g)| !g.is_empty()) {
        for (n, d) in group.iter().enumerate() {
            let from = below + GROUP + n as f32 * CHANGE_PITCH;
            spans.push((change_id(d), if n == 0 { below } else { from }, from + CHANGE));
        }
        below += GROUP + group.len() as f32 * CHANGE_PITCH;
    }
    let rows = spans.iter().map(|(id, from, to)| (widgets::egui_id(id), (*from, *to))).collect::<Vec<_>>();
    if let Some(span) = key_rows(shell, ui, &rows, &[], None, (height - 8.0 - CHANGE).max(CHANGE_PITCH)) {
        bring(&mut shell.versions.changes_scroll, span, height - 8.0);
    }
    let offset = scroll_tree(ui, p, tree, top, content as usize, 1.0, 0.0, true, None, &mut shell.versions.changes_scroll);
    let mut clip = ui.new_child(egui::UiBuilder::new().max_rect(tree));
    clip.set_clip_rect(tree);
    let mut at = top - offset;
    for (label, group) in groups.iter().filter(|(_, g)| !g.is_empty()) {
        ux::text(clip.painter(), pos2(r.left() + 20.0, at), &label.to_uppercase(), types::EYEBROW, p.text_secondary, None);
        let g = ux::galley(clip.painter(), &group.len().to_string(), types::CAPTION, p.text_muted, None);
        clip.painter().galley(pos2(r.right() - 16.0 - g.size().x, at), g, p.text_muted.into());
        at += GROUP;
        for d in group {
            let area = Rect::from_min_max(pos2(r.left() + 8.0, at), pos2(r.right() - 8.0, at + CHANGE));
            change_row(shell, &clip, p, area, &change_id(d), d, true);
            at += CHANGE_PITCH;
        }
    }
    tree.bottom() + 8.0
}

fn change_id(d: &Difference) -> String {
    format!("workspace.versions.change.{}.{}", d.id, d.class.0)
}

fn filter_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, field: Rect) {
    let paint = ui.painter().clone();
    paint.rect_filled(field, 8.0, p.page);
    paint.rect_stroke(field, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_mid(&paint, pos2(field.left() + 17.0, field.center().y), &icons::SEARCH, p.text_secondary);
    widgets::record_visible(ui, &mut shell.registry, "workspace.versions.filter", "field", field);
    let inner = crate::panels::field_inner(ui, field.with_min_x(field.left() + 22.0));
    let words = tr("Filter changes…");
    let hint = egui::RichText::new(words.clone()).color(p.text_secondary).font(types::SMALL.font());
    let edit = egui::TextEdit::singleline(&mut shell.versions.filter)
        .id(widgets::egui_id("workspace.versions.filter"))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .hint_text(hint)
        .char_limit(256)
        .desired_width(inner.width());
    let _ = ui.put(inner, edit).accessible_name(words);
}

pub(crate) fn kind_look(kind: ChangeKind, p: &Palette) -> (String, Colour, Colour) {
    match kind {
        ChangeKind::Added => (tr("Added"), p.green, p.green_tint),
        ChangeKind::Changed => (tr("Changed"), p.accent, p.accent_tint),
        ChangeKind::Removed => (tr("Removed"), p.danger, p.danger_tint),
    }
}

pub(crate) fn path_words(d: &Difference) -> String {
    if d.area == Area::Skill { tr("Skills") } else { d.path.join(" / ") }
}

#[rustfmt::skip]
fn became(uis: &[&'static dyn crate::notation_ui::NotationUi], universe: &archforge_mof::Universe, d: &Difference, was: &Converted, name: &str) -> String {
    let kind = |class, by| crate::model_words::kind_label_by(uis, universe, class, by);
    let (from, to) = (kind(was.class, was.worded_by), kind(d.class, was.now_worded_by));
    match &was.keyword {
        Some(keyword) => fmt(&tr("{was} {name} became {now} {keyword}"), &[("was", &from), ("name", name), ("now", &to), ("keyword", keyword)]),
        None => fmt(&tr("{was} {name} became {now}"), &[("was", &from), ("name", name), ("now", &to)]),
    }
}

fn value_types_said(types: &ValueTypes) -> String {
    let said = |values: &[String], one: String, many: String| match values {
        [] => None,
        [value] => Some(fmt(&one, &[("value", value)])),
        _ => Some(many),
    };
    let shown =
        said(&types.shown, tr("type of {value} shown"), trn("type of {n} value shown", "types of {n} values shown", types.shown.len() as u64));
    let hidden =
        said(&types.hidden, tr("type of {value} hidden"), trn("type of {n} value hidden", "types of {n} values hidden", types.hidden.len() as u64));
    match (shown, hidden) {
        (Some(first), Some(then)) => fmt(&tr("{first}, {then}"), &[("first", &first), ("then", &then)]),
        (first, then) => first.or(then).unwrap_or_default(),
    }
}

pub(crate) fn change_row(shell: &mut Shell, ui: &egui::Ui, p: &Palette, area: Rect, id: &str, d: &Difference, live: bool) {
    if !area.intersects(ui.clip_rect().expand2(vec2(0.0, CHANGE_PITCH))) {
        return;
    }
    let name = d.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| tr("Unnamed"));
    let name = match (&d.converted, shell.session.as_ref()) {
        (Some(was), Some(session)) => became(shell.notation_uis, session.doc().universe(), d, was, &name),
        _ => name,
    };
    let name = match d.retyped {
        Some(r) => {
            let word = |key: &str| shell.kinds.iter().flat_map(|k| k.types()).find(|t| t.key == key).map_or_else(|| key.to_string(), |t| (t.word)());
            fmt(&tr("{name}: type {was} → {now}"), &[("name", &name), ("was", &word(r.from)), ("now", &word(r.to))])
        }
        None => name,
    };
    let name = match &d.value_types {
        Some(types) => fmt(&tr("{name}: {what}"), &[("name", &name), ("what", &value_types_said(types))]),
        None => name,
    };
    let (what, ink, tint) = kind_look(d.kind, p);
    let path = path_words(d);
    let selected = live && shell.versions.element.as_ref().is_some_and(|o| o.row.id == d.id);
    let words = format!("{name}, {path}, {what}");
    let resp = control(shell, ui, id, "row", area, live);
    let words = if selected { fmt(&tr("{name}, selected"), &[("name", &words)]) } else { words };
    let resp = if live { resp.accessible_name(words) } else { widgets::name_text(resp, &words) };
    if resp.clicked() && live {
        crate::change_view::open(shell, d.clone());
    }
    let paint = ui.painter();
    if selected {
        paint.rect_filled(area, 8.0, p.accent_tint);
    }
    focus_ring(paint, p, area, 8.0, &resp);
    let room = (area.width() - 76.0).max(0.0);
    let icon = match d.area {
        Area::Model => &icons::CUBE,
        Area::Diagram => &icons::DIAGRAM,
        Area::Skill => &icons::SKILL,
    };
    ux::icon_in(paint, Rect::from_center_size(pos2(area.left() + 20.0, area.center().y), Vec2::splat(16.0)), icon, p.text_secondary);
    let mid = area.center().y;
    ux::text(paint, pos2(area.left() + 38.0, mid - 17.0), &name, types::UI, if selected { p.accent } else { p.text }, Some(room));
    ux::text(paint, pos2(area.left() + 38.0, mid + 1.0), &path, types::CAPTION, p.text_muted, Some(room));
    let letter = what.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    let mark = Rect::from_center_size(pos2(area.right() - 20.0, area.center().y), Vec2::splat(20.0));
    paint.rect_filled(mark, 5.0, if selected { p.surface } else { tint });
    let g = ux::galley(paint, &letter, types::CAPTION_STRONG, ink, None);
    paint.galley(mark.center() - g.size() / 2.0, g, ink.into());
}

fn history(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32) {
    let count = shell.versions.page.as_ref().filter(|page| !page.versions.is_empty()).map(|page| {
        let more = if page.more { "+" } else { "" };
        format!("{}{more}", page.versions.len())
    });
    let open = !shell.versions.history_folded;
    if header(shell, ui, p, r, y, ("history", &tr("History"), Some(open), count)) {
        shell.versions.history_folded = open;
    }
    if !open {
        return;
    }
    let mut top = y + HEADER;
    if let Some(why) = shell.versions.failed.clone() {
        let ids = ["workspace.versions.failed", "workspace.versions.retry"];
        top = banner(shell, ui, p, (r, top), ids, (&tr("The versions couldn't be read."), &why), read);
    }
    if let Some(failed) = shell.versions.load_failed.clone() {
        let (ids, why) = (["workspace.versions.load.failed", "workspace.versions.load.retry"], failed.why.clone());
        top = banner(shell, ui, p, (r, top), ids, (&tr("This version couldn't be read."), &why), |s| retry_load(s, failed));
    }
    match shell.versions.page.as_ref().map(|page| page.versions.clone()) {
        None if shell.versions.reading.is_some() => skeleton(shell, ui, p, r, top),
        None => {}
        Some(rows) if rows.is_empty() => {
            ux::text(
                ui.painter(),
                pos2(r.left() + 20.0, top),
                &tr("No versions yet."),
                types::SMALL,
                p.text_muted,
                Some((r.width() - 40.0).max(0.0)),
            );
        }
        Some(rows) => list(shell, ui, p, r, top, &rows),
    }
}

fn retry_load(shell: &mut Shell, failed: LoadFailed) {
    let done = shell.move_to_version(&failed.commit, failed.label);
    let words = done.err().and_then(|why| crate::version_chip::refused_words(shell, why));
    shell.canvas.say_refused_step(words);
}

fn banner(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    (r, y): (Rect, f32),
    ids: [&str; 2],
    (words, why): (&str, &str),
    retry: impl FnOnce(&mut Shell),
) -> f32 {
    let area = Rect::from_min_max(pos2(r.left() + 8.0, y), pos2(r.right() - 8.0, y + 44.0));
    let paint = ui.painter();
    paint.rect_filled(area, 8.0, p.danger_tint);
    ux::icon_in(paint, Rect::from_center_size(pos2(area.left() + 18.0, area.center().y), Vec2::splat(14.0)), &icons::WARNING, p.danger);
    let label = tr("Retry");
    let width = (ux::galley(paint, &label, types::UI, p.text, None).size().x + 20.0).ceil();
    ux::text(paint, pos2(area.left() + 34.0, area.center().y - 9.5), words, types::UI, p.danger, Some((area.width() - 52.0 - width).max(0.0)));
    let _ = control(shell, ui, ids[0], "status", area, false).on_hover_text(why).accessible_name(words);
    let at = pos2(area.right() - 8.0 - width, area.top() + 8.0);
    if button(shell, ui, p, ids[1], at, &label, Look::Secondary, true, None).1.clicked() {
        retry(shell);
    }
    y + 52.0
}

fn skeleton(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, y: f32) {
    let width = (r.width() - 36.0).max(0.0);
    let area = Rect::from_min_size(pos2(r.left() + 8.0, y), vec2(r.width() - 16.0, SKELETON_ROWS as f32 * PITCH));
    let _ = control(shell, ui, "workspace.versions.loading", "status", area, false).accessible_name(tr("Loading"));
    for i in 0..SKELETON_ROWS {
        let top = y + i as f32 * PITCH + 10.0;
        ui.painter().rect_filled(Rect::from_min_size(pos2(r.left() + 18.0, top), vec2(width * 0.6, 10.0)), 4.0, p.border);
        ui.painter().rect_filled(Rect::from_min_size(pos2(r.left() + 18.0, top + 17.0), vec2(width * 0.36, 8.0)), 4.0, p.border);
    }
}

fn list(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect, top: f32, rows: &[VersionEntry]) {
    let more = shell.versions.page.as_ref().is_some_and(|page| page.more);
    let mut top = top;
    if more || rows.len() >= PAGE || shell.versions.described_only {
        let (ids, chosen) = (["workspace.versions.all", "workspace.versions.described"], usize::from(shell.versions.described_only));
        let labels = [tr("All"), tr("With a description")];
        if let Some(pick) =
            crate::settings_agents::segmented(shell, ui, p, ids, pos2(r.left() + 16.0, top), labels, chosen, [true, true], [None, None])
        {
            (shell.versions.described_only, shell.versions.scroll) = (pick == 1, TreeScroll::default());
        }
        top += 38.0;
    }
    let described_only = shell.versions.described_only;
    let shown: Vec<&VersionEntry> = rows.iter().filter(|v| !described_only || described(v).is_some()).collect();
    let footer = if more || shell.versions.more_failed.is_some() { 52.0 } else { 8.0 };
    let split = shown.iter().position(|v| v.shared);
    let divider = if split.is_some() { SHARED_PITCH } else { 0.0 };
    let tree = Rect::from_min_max(pos2(r.left(), top), pos2(r.right() - 1.0, r.bottom()));
    let below = |i: usize| i as f32 * PITCH + if split.is_some_and(|s| i >= s) { SHARED_PITCH } else { 0.0 };
    let ids = |part: &'static str| {
        shown
            .iter()
            .enumerate()
            .map(move |(i, v)| (widgets::egui_id(&format!("workspace.versions.row.{}{part}", v.hash)), (below(i), below(i) + ROW)))
    };
    let end = shown.len().max(1) as f32 * PITCH + divider;
    let under = ["workspace.versions.more", "workspace.versions.more.retry"].map(|id| (widgets::egui_id(id), (end, end + 36.0)));
    let parts = ids(".why").chain(under).collect::<Vec<_>>();
    if let Some(span) = key_rows(shell, ui, &ids("").collect::<Vec<_>>(), &parts, None, (tree.height() - 8.0 - ROW).max(PITCH)) {
        bring(&mut shell.versions.scroll, span, tree.height() - 8.0);
    }
    let offset = scroll_tree(ui, p, tree, top, shown.len(), PITCH, footer + divider, true, None, &mut shell.versions.scroll);
    let mut clip = ui.new_child(egui::UiBuilder::new().max_rect(tree));
    clip.set_clip_rect(tree);
    let clock = crate::chat_panel::clock(shell);
    let at = |i: usize| top + below(i) - offset;
    if let Some(s) = split {
        shared_divider(shell, &clip, p, r, at(s) - SHARED_PITCH);
    }
    for (i, v) in shown.iter().enumerate() {
        let y = at(i);
        if y + ROW + PITCH >= tree.top() && y - PITCH <= tree.bottom() {
            row(shell, &clip, p, (r, y), v, clock);
        }
    }
    if shown.is_empty() {
        let words = tr("None of these versions has a description.");
        ux::text(clip.painter(), pos2(r.left() + 20.0, top + 6.0), &words, types::SMALL, p.text_muted, Some((r.width() - 40.0).max(0.0)));
    }
    let y = top + shown.len().max(1) as f32 * PITCH + divider - offset;
    footer_row(shell, &clip, p, r, y, more);
}

fn shared_divider(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, y: f32) {
    if y + SHARED < ui.clip_rect().top() || y > ui.clip_rect().bottom() {
        return;
    }
    let words = tr("Shared with main up to here");
    let at = pos2(r.left() + 20.0, y + 1.5);
    let text = ux::text(ui.painter(), at, &words, types::CAPTION, p.text_muted, Some((r.width() - 48.0).max(0.0)));
    let area = Rect::from_min_max(pos2(at.x, y), pos2(r.right() - 20.0, y + SHARED));
    let _ = control(shell, ui, "workspace.versions.shared", "status", area, false).accessible_name(words.as_str());
    if text.right() + 8.0 < area.right() {
        let line = Rect::from_min_max(pos2(text.right() + 8.0, y + SHARED / 2.0 - 0.5), pos2(area.right(), y + SHARED / 2.0 + 0.5));
        ui.painter().rect_filled(line, 0.0, p.border);
    }
}

fn footer_row(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, more: bool) {
    let at = pos2(r.left() + 18.0, y + 4.0);
    if let Some(why) = shell.versions.more_failed.clone() {
        let (words, label) = (tr("The next versions couldn't be read."), tr("Retry"));
        let width = (ux::galley(ui.painter(), &label, types::UI, p.text, None).size().x + 20.0).ceil();
        let area = Rect::from_min_size(at, vec2((r.width() - 44.0 - width).max(0.0), 28.0));
        control(shell, ui, "workspace.versions.more.failed", "status", area, false).on_hover_text(why);
        ux::text(ui.painter(), at + vec2(0.0, 5.0), &words, types::SMALL, p.danger, Some(area.width()));
        if button(shell, ui, p, "workspace.versions.more.retry", pos2(r.right() - 18.0 - width, at.y), &label, Look::Secondary, true, None)
            .1
            .clicked()
        {
            read_more(shell);
        }
    } else if more {
        let live = shell.versions.more_reading.is_none() && shell.versions.reading.is_none();
        if button(shell, ui, p, "workspace.versions.more", at, &tr("Show more"), Look::Secondary, live, None).1.clicked() && live {
            read_more(shell);
        }
    }
}

pub(crate) fn when(date: &str, clock: Clock) -> String {
    seconds_of(date).map_or_else(|| tr("Date not known"), |secs| date_and_time(secs, clock))
}

pub(crate) fn described(v: &VersionEntry) -> Option<&str> {
    v.description.as_deref().filter(|d| !d.trim().is_empty())
}

pub(crate) fn told(v: &VersionEntry, clock: Clock) -> Option<String> {
    let d = described(v)?;
    let stored = d.strip_prefix("Before restoring ").filter(|at| seconds_of(at).is_some());
    Some(stored.map_or_else(|| d.to_string(), |at| format!("Before restoring {}", when(at, clock))))
}

pub(crate) fn dated(v: &VersionEntry, clock: Clock) -> String {
    let date = when(&v.date, clock);
    told(v, clock).map_or(date.clone(), |d| fmt(&tr("{when} · {who}"), &[("when", &date), ("who", &d)]))
}

pub(crate) fn lines(v: &VersionEntry, clock: Clock) -> (String, String) {
    let date = when(&v.date, clock);
    let who = if v.by_agent { Some(tr("Saved by an agent")) } else { v.author.clone().filter(|a| !a.is_empty()) };
    match told(v, clock) {
        Some(d) => (d, who.map_or(date.clone(), |w| fmt(&tr("{when} · {who}"), &[("when", &date), ("who", &w)]))),
        None if v.by_agent => (date, tr("Saved by an agent")),
        None => (date, tr("No description")),
    }
}

fn row(shell: &mut Shell, ui: &egui::Ui, p: &Palette, (r, y): (Rect, f32), v: &VersionEntry, clock: Clock) {
    let area = Rect::from_min_max(pos2(r.left() + 8.0, y), pos2(r.right() - 8.0, y + ROW));
    let why = shell.versions.unavailable.get(&v.hash).cloned();
    let (title, meta) = match &why {
        Some(Some(_)) => {
            (tr("This version can't be shown"), fmt(&tr("{when} · {who}"), &[("when", &when(&v.date, clock)), ("who", "")]).trim_end().to_string())
        }
        Some(None) => (tr("Made with a newer Archforge."), when(&v.date, clock)),
        None => lines(v, clock),
    };
    let room = (area.width() - 20.0 - if why.is_some() { 26.0 } else { 0.0 }).max(0.0);
    let name = why.as_ref().and_then(Option::as_ref).map_or_else(|| format!("{title}, {meta}"), |why| format!("{title}, {meta} {why}"));
    let id = format!("workspace.versions.row.{}", v.hash);
    let selected = shell.versions.selected.as_deref() == Some(v.hash.as_str());
    let name = if selected { fmt(&tr("{name}, selected"), &[("name", &name)]) } else { name };
    let resp = control(shell, ui, &id, "row", area, true);
    let _ = resp.clone().accessible_name(name);
    if resp.clicked() {
        crate::version_details::open(shell, v.clone());
    }
    let paint = ui.painter();
    if selected {
        paint.rect_filled(area, 8.0, p.accent_tint);
    }
    focus_ring(paint, p, area, 8.0, &resp);
    let ink = if why.is_some() {
        p.text_muted
    } else if selected {
        p.accent
    } else {
        p.text
    };
    ux::text(paint, pos2(area.left() + 10.0, y + 7.0), &title, types::UI, ink, Some(room));
    let g = ux::galley(paint, &meta, types::CAPTION, p.text_muted, Some(room));
    let after = pos2(area.left() + 10.0 + g.size().x, y + 25.0);
    paint.galley(pos2(area.left() + 10.0, y + 25.0), g, p.text_muted.into());
    let Some(why) = why else { return };
    ux::icon_in(paint, Rect::from_center_size(pos2(area.right() - 18.0, area.center().y), Vec2::splat(14.0)), &icons::WARNING, p.text_secondary);
    let Some(why) = why else { return };
    let word = tr("Why?");
    let g = ux::galley(paint, &word, types::CAPTION, p.text_secondary, None);
    let hit = Rect::from_min_size(after + vec2(4.0, 0.0), g.size());
    let resp = control(shell, ui, &format!("{id}.why"), "button", hit, true).on_hover_text(&why);
    let _ = resp.clone().accessible_name(format!("{word} {why}"));
    if resp.has_focus() {
        resp.show_tooltip_text(&why);
    }
    focus_ring(ui.painter(), p, hit, 3.0, &resp);
    ui.painter().galley(hit.min, g, p.text_secondary.into());
}

pub(crate) fn rail_words(working: usize) -> String {
    match working {
        0 => tr("Versions"),
        n => trn("Versions · {n} change", "Versions · {n} changes", n as u64),
    }
}

pub(crate) fn rail_badge(shell: &mut Shell, ui: &egui::Ui, p: &Palette, button: Rect) {
    let n = shell.versions.working;
    if n == 0 {
        return;
    }
    let text = if n > 99 { "99+".to_string() } else { n.to_string() };
    let paint = ui.painter();
    let g = ux::galley(paint, &text, types::CAPTION_STRONG, p.on_accent, None);
    let badge = Rect::from_center_size(pos2(button.right() - 8.0, button.top() + 6.0), vec2((g.size().x + 8.0).max(16.0), 16.0));
    paint.rect_filled(badge, 8.0, p.accent_fill);
    paint.galley(badge.center() - g.size() / 2.0, g, p.on_accent.into());
    crate::widgets::record_visible(ui, &mut shell.registry, "workspace.explorers.source-control.badge", "badge", badge);
}
