mod cards;
mod diagram;
mod related;
mod summary;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex, PoisonError};

use archforge_mof::Uuid;
use archforge_notations::differences::{Area, ChangeKind, DiagramSides, Difference, ElementSides, diagram_sides, element_sides};
use egui::{Rect, pos2, vec2};

use crate::Shell;
use crate::explorer::TreeScroll;
use crate::i18n::{fmt, tr};
use crate::settings::{Look, button, control};
use crate::state::Explorer;
use crate::ux::{self, Palette, types};
use crate::version_details::{BAND, MARGIN, about, breadcrumb};
use crate::versions::{Compared, State, base_held, kind_look, last_known, last_version, path_words, when, working_key};

#[derive(Clone)]
pub(crate) enum Sides {
    Element(ElementSides),
    Diagram(Arc<Mutex<DiagramSides>>),
}

pub(crate) struct OpenedElement {
    about: Option<(PathBuf, u64)>,
    pub(crate) row: Difference,
    read_of: Option<Compared>,
    found: Option<Result<Sides, String>>,
    scroll: TreeScroll,
    nav: Option<(f32, egui::Vec2)>,
}

pub(crate) struct ElementReading {
    pub(crate) about: Option<(PathBuf, u64)>,
    pub(crate) id: Uuid,
    pub(crate) key: Compared,
    pub(crate) answer: Receiver<Result<Option<Sides>, String>>,
}

pub(crate) fn open(shell: &mut Shell, row: Difference) {
    (shell.versions.details, shell.versions.selected) = (None, None);
    let about = about(shell);
    let v = &mut shell.versions;
    match v.element.as_mut() {
        Some(o) if o.row.id == row.id => o.nav = None,
        _ => {
            shell.canvas.notice = None;
            v.element = Some(OpenedElement { about, row, read_of: None, found: None, scroll: TreeScroll::default(), nav: None });
        }
    }
}

pub(crate) fn let_go(shell: &mut Shell) {
    let about = about(shell);
    let v = &mut shell.versions;
    if v.element.as_ref().is_some_and(|o| o.about != about) {
        v.element = None;
    }
    if v.element_reading.as_ref().is_some_and(|r| r.about != about) {
        v.element_reading = None;
    }
}

pub(crate) fn keep(shell: &mut Shell, ctx: &egui::Context) {
    let_go(shell);
    take_answer(shell);
    let v = &mut shell.versions;
    if v.compare_failed.is_none() && v.element.as_ref().is_some_and(|o| !v.changes.iter().any(|d| d.id == o.row.id)) {
        v.element = None;
    }
    start_read(shell);
    if shell.versions.element_reading.is_some() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

fn take_answer(shell: &mut Shell) {
    let Some(reading) = &shell.versions.element_reading else { return };
    let answer = match reading.answer.try_recv() {
        Err(TryRecvError::Empty) => return,
        Ok(answer) => answer,
        Err(TryRecvError::Disconnected) => Err(failed_words(shell.versions.element.as_ref().map_or(Area::Model, |o| o.row.area))),
    };
    let (id, key) = (reading.id, reading.key.clone());
    let moved = shell.session.as_ref().map(|s| s.revision()) != Some(key.1);
    let v = &mut shell.versions;
    v.element_reading = None;
    if !last_known(v) || key.0 != last_version(v) || v.element.as_ref().is_none_or(|o| o.row.id != id) {
        return;
    }
    match answer {
        Ok(Some(sides)) => land(v, key, Ok(sides)),
        Ok(None) if !moved => v.element = None,
        Err(why) if !moved => land(v, key, Err(why)),
        _ => {}
    }
}

fn land(v: &mut State, key: Compared, found: Result<Sides, String>) {
    if let Some(o) = v.element.as_mut() {
        (o.read_of, o.found) = (Some(key), Some(found));
    }
}

fn start_read(shell: &mut Shell) {
    let Some(key) = working_key(shell) else { return };
    let v = &shell.versions;
    let Some(o) = v.element.as_ref().filter(|o| v.element_reading.is_none() && o.read_of.as_ref() != Some(&key)) else { return };
    let (id, area) = (o.row.id, o.row.area);
    let (Some(before), Some(session)) = (base_held(shell.notations, v, &key.0), shell.session.as_ref()) else { return };
    let notations = shell.notations;
    let (tables, junctions) = notations.storage();
    let about = about(shell);
    let repair = shell.open_repair();
    let v = &mut shell.versions;
    let frozen = session.doc().freeze();
    let (tx, rx) = channel();
    let read = move || {
        let sides = frozen.rows(&tables, &junctions).map_err(|e| e.to_string()).and_then(|after| {
            match area {
                Area::Model | Area::Skill => element_sides(notations, &before, &after, id, repair).map(|s| s.map(Sides::Element)),
                Area::Diagram => diagram_sides(notations, &before, &after, id, repair).map(|s| s.map(|s| Sides::Diagram(Arc::new(Mutex::new(s))))),
            }
            .map_err(|e| e.to_string())
        });
        let _ = tx.send(sides);
    };
    match std::thread::Builder::new().name("archforge-element-sides".into()).spawn(read) {
        Ok(_) => v.element_reading = Some(ElementReading { about, id, key, answer: rx }),
        Err(e) => land(v, key, Err(e.to_string())),
    }
}

pub(crate) fn draw(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect) -> bool {
    let v = &shell.versions;
    let Some(o) = v.element.as_ref().filter(|_| shell.state.explorer == Explorer::SourceControl) else { return false };
    let row = v.changes.iter().filter(|d| d.id == o.row.id).max_by_key(|d| d.kind != ChangeKind::Removed).unwrap_or(&o.row).clone();
    let retry = matches!(o.found, Some(Err(_)));
    let found = o.found.clone().or_else(|| v.compare_failed.clone().map(Err));
    let clock = crate::chat_panel::clock(shell);
    let listed = |h: &String| v.page.iter().flat_map(|l| &l.versions).find(|e| e.hash == *h);
    let against = o.read_of.as_ref().filter(|_| !retry).and_then(|key| match &key.0 {
        None => Some(tr("There is no version to compare with yet.")),
        Some(hash) => listed(hash).map(|e| fmt(&tr("Compared with the version of {when}"), &[("when", &when(&e.date, clock))])),
    });
    ui.painter().rect_filled(r, 0.0, p.page);
    let (closed, crumb_end) = breadcrumb(shell, ui, p, r, "workspace.change-view.close", &tr("Working changes"));
    if closed {
        shell.versions.element = None;
    }
    if let Some(words) = against {
        let g = ux::galley(ui.painter(), &words, types::SMALL, p.text_secondary, Some((r.right() - MARGIN - crumb_end - 16.0).max(0.0)));
        let at = Rect::from_min_size(pos2(r.right() - MARGIN - g.size().x, r.top() + 34.0 - g.size().y / 2.0), g.size());
        let _ = control(shell, ui, "workspace.change-view.compared", "status", at, false).on_hover_text(&words).accessible_name(&words);
        ui.painter().galley(at.min, g, p.text_secondary.into());
    }
    let (left, width) = (r.left() + MARGIN, (r.width() - 2.0 * MARGIN).max(0.0));
    let said = crate::canvas::notice(shell, ui, p, pos2(left, r.top() + BAND + 6.0), width);
    let (name, path, kind) = heading(&row, found.as_ref().and_then(|f| f.as_ref().ok()));
    let name = name.filter(|n| !n.is_empty()).unwrap_or_else(|| tr("Unnamed"));
    let y = title(shell, ui, p, (r, r.top() + BAND + 20.0 + (said - types::CAPTION.line).max(0.0)), (&name, &path), kind);
    match found {
        Some(Err(why)) => {
            let words = failed_words(row.area);
            let at = Rect::from_min_size(pos2(left, y), vec2((width - 80.0).max(0.0), 28.0));
            let _ = control(shell, ui, "workspace.change-view.failed", "status", at, false).on_hover_text(why).accessible_name(&words);
            ux::text_mid(ui.painter(), left, at.center().y, &words, types::SMALL, p.danger, Some(at.width()));
            let id = "workspace.change-view.retry";
            if retry
                && button(shell, ui, p, id, pos2(at.right() + 8.0, y), &tr("Retry"), Look::Secondary, true, None).1.clicked()
                && let Some(o) = shell.versions.element.as_mut()
            {
                (o.read_of, o.found) = (None, None);
            }
        }
        Some(Ok(Sides::Element(sides))) => cards::draw(shell, ui, p, r, y, &sides),
        Some(Ok(Sides::Diagram(sides))) => diagram::draw(shell, ui, p, r, y, &sides.lock().unwrap_or_else(PoisonError::into_inner)),
        None => {
            let _ = control(shell, ui, "workspace.change-view.loading", "status", Rect::from_min_size(pos2(left, y), vec2(width, 66.0)), false)
                .accessible_name(tr("Loading"));
            for (i, share) in [1.0, 0.78, 0.9].into_iter().enumerate() {
                ui.painter().rect_filled(Rect::from_min_size(pos2(left, y + i as f32 * 22.0), vec2(width * share, 11.0)), 4.0, p.border);
            }
        }
    }
    true
}

fn failed_words(area: Area) -> String {
    if area == Area::Diagram { tr("This diagram couldn't be compared.") } else { tr("This element couldn't be compared.") }
}

fn heading(row: &Difference, sides: Option<&Sides>) -> (Option<String>, String, Option<ChangeKind>) {
    let kind = |before: bool, after: bool| match (before, after) {
        (false, _) => ChangeKind::Added,
        (true, true) => ChangeKind::Changed,
        (true, false) => ChangeKind::Removed,
    };
    match sides {
        Some(Sides::Element(s)) => {
            let card = s.after.as_ref().or(s.before.as_ref());
            (card.map_or(row.name.clone(), |c| c.name.clone()), path_words(row), Some(kind(s.before.is_some(), s.after.is_some())))
        }
        Some(Sides::Diagram(d)) => {
            let d = d.lock().unwrap_or_else(PoisonError::into_inner);
            (d.name.clone(), d.path.join(" / "), Some(kind(d.before.is_some(), d.after.is_some())))
        }
        None => (row.name.clone(), path_words(row), None),
    }
}

fn title(shell: &mut Shell, ui: &egui::Ui, p: &Palette, (r, y): (Rect, f32), (name, path): (&str, &str), kind: Option<ChangeKind>) -> f32 {
    let (left, width, paint) = (r.left() + MARGIN, (r.width() - 2.0 * MARGIN).max(0.0), ui.painter().clone());
    let look = kind.map(|k| kind_look(k, p));
    let pill = look.as_ref().map(|(what, ink, _)| ux::galley(&paint, what, types::CAPTION, *ink, None));
    let g = ux::galley_rows(&paint, name, types::PAGE_TITLE, p.text, Some((width - pill.as_ref().map_or(0.0, |g| g.size().x + 52.0)).max(0.0)), 3);
    let (end, height) = (left + g.size().x, g.size().y);
    paint.galley(pos2(left, y), g, p.text.into());
    if let (Some((_, ink, tint)), Some(g)) = (&look, pill) {
        let area = Rect::from_min_size(pos2(end + 30.0, y + 3.0), vec2(g.size().x + 22.0, 24.0));
        paint.rect_filled(area, 12.0, *tint);
        paint.galley(area.center() - g.size() / 2.0, g, (*ink).into());
    }
    let shown = ux::text(&paint, pos2(left, y + height + 13.0), path, types::SMALL, p.text_secondary, Some(width));
    let whole = look.map_or_else(|| format!("{name}, {path}"), |(what, _, _)| format!("{name}, {path}, {what}"));
    let area = Rect::from_min_max(pos2(left, y), pos2(left + width, shown.bottom()));
    let _ = control(shell, ui, "workspace.change-view.title", "status", area, false).on_hover_text(&whole).accessible_name(whole);
    shown.bottom() + 18.0
}
