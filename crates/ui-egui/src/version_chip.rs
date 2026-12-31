use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

use egui::{Key, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};

use crate::chat_words::{Clock, civil, clock_time, local, month};
use crate::explorer::{TreeScroll, scroll_tree};
use crate::hold::HoldRefused;
use crate::home::{SEARCH_MIN, control};
use crate::i18n::{fmt, tr, tr_ctx};
use crate::settings::{Look, button};
use crate::ux::{self, Palette, icons, types};
use crate::widgets;
use crate::{BranchEntry, Shell, VersionEntry, VersionsPage};

const PAGE: usize = 50;
const MOST_ROWS: usize = 10;
const ROW: f32 = 30.0;
const WIDTH: f32 = 360.0;
const FIELD: f32 = 28.0;
const NEW_ROW: f32 = ROW + 6.0;
const ID: &str = "workspace.header.version";
pub(crate) const NARROWEST: f32 = 32.0;
const SEARCH_GAP: f32 = 12.0;
const BRANCH_GAP: f32 = 16.0;
const NAME_MIN: f32 = 40.0;

#[derive(Default)]
pub struct List {
    project: Option<PathBuf>,
    highlight: usize,
    filter: String,
    scroll: TreeScroll,
    pub(crate) branches: bool,
    on_new: bool,
    pub(crate) shown: Option<(String, String)>,
    pub(crate) steps: Steps,
}

#[derive(Default)]
pub struct Steps {
    project: Option<PathBuf>,
    pub(crate) history: Vec<VersionEntry>,
    more: bool,
    pub(crate) reading: Option<Receiver<Result<VersionsPage, String>>>,
    failed: bool,
    pub(crate) waiting: Option<Waiting>,
}

type Waiting = (bool, Option<String>);

type Row = (Pick, String, String);

#[derive(Clone)]
enum Pick {
    Work,
    Version(String),
    Branches,
    Branch(Option<String>),
    NewBranch,
}

pub(crate) fn dialog_open(shell: &Shell) -> bool {
    let dialog = shell.ask.is_some() || shell.about.is_some() || shell.generate.is_some() || shell.new_project.is_some() || shell.settings.is_some();
    dialog || shell.explorer.delete.is_some() || shell.chat_panel.ask.is_some() || shell.diagrams.dialog_open() || shell.versions.dialog.is_some()
}

pub(crate) fn available(shell: &Shell) -> bool {
    shell.session.is_some() && shell.project.is_some() && !shell.is_held() && !dialog_open(shell) && !shell.notation_states.dialog_open()
}

pub(crate) fn open(shell: &mut Shell) {
    if available(shell) && shell.version_list.project.is_none() {
        let path = shell.project.as_ref().map(|p| p.path.clone());
        shell.version_list.project.clone_from(&path);
        let steps = &mut shell.version_list.steps;
        steps.failed = false;
        if steps.project != path || (steps.history.is_empty() && steps.reading.is_none()) {
            read_steps(shell, None);
        }
    }
}

pub(crate) fn keep_valid(shell: &mut Shell) {
    let path = shell.project.as_ref().map(|o| o.path.clone());
    let steps = &shell.version_list.steps;
    if steps.project.is_some() && (steps.project != path || (steps.reading.is_some() && shell.is_held())) {
        shell.version_list.steps = Steps::default();
    }
    if shell.viewing().is_some() && !shell.is_held() && shell.version_list.steps.project.is_none() {
        read_steps(shell, None);
    }
    take_steps(shell);
    if shell.version_list.project.is_some() && (shell.version_list.project != shell.project.as_ref().map(|o| o.path.clone()) || !available(shell)) {
        close(shell);
    }
}

pub(crate) fn close(shell: &mut Shell) {
    let steps = std::mem::take(&mut shell.version_list.steps);
    shell.version_list = List { shown: shell.version_list.shown.take(), steps, ..List::default() };
}

pub(crate) fn saved(shell: &mut Shell) {
    close(shell);
    shell.version_list.steps = Steps::default();
    end_failure_said(shell);
}

fn branches(shell: &Shell) -> Option<(String, &[BranchEntry])> {
    let path = &shell.project.as_ref()?.path;
    let about = shell.versions.about.as_ref().is_some_and(|(about, _)| about == path);
    let listed = shell.versions.branches.as_deref().filter(|b| about && b.len() > 1)?;
    Some((shell.services.projects.as_ref()?.current_branch(path)?, listed))
}

pub(crate) fn branch_name(shell: &Shell) -> Option<String> {
    let (now, listed) = branches(shell)?;
    let named = listed.iter().find(|b| b.name.eq_ignore_ascii_case(&now)).map(|b| b.shown.clone());
    named.or_else(|| shell.services.projects.as_ref().map(|host| host.branch_shown(&now)))
}

pub(crate) fn open_branches(shell: &mut Shell) {
    open(shell);
    if shell.version_list.project.is_some() {
        show_branches(shell);
    }
}

fn show_branches(shell: &mut Shell) {
    let l = &mut shell.version_list;
    (l.branches, l.highlight, l.on_new, l.filter, l.scroll) = (true, 0, false, String::new(), TreeScroll::default());
}

pub(crate) fn older(shell: &mut Shell) {
    ask_step(shell, true);
}

pub(crate) fn newer(shell: &mut Shell) {
    ask_step(shell, false);
}

fn ask_step(shell: &mut Shell, older: bool) {
    let steps = &shell.version_list.steps;
    let (first, reading) = (steps.history.is_empty(), steps.reading.is_some());
    if !first && !beyond_read(shell, older) {
        return step(shell, older);
    }
    let waiting = Some((older, shell.stepping_from().map(str::to_string)));
    if reading {
        shell.version_list.steps.waiting = waiting;
    } else if first {
        read_steps(shell, waiting);
    } else {
        read_on(shell, waiting);
    }
}

fn read_steps(shell: &mut Shell, waiting: Option<Waiting>) {
    if let (Some(host), Some(path)) = (shell.services.projects.clone(), shell.project.as_ref().map(|p| p.path.clone())) {
        let reading = Some(host.versions(&path, None, PAGE));
        shell.version_list.steps = Steps { project: Some(path), reading, waiting, ..Steps::default() };
        end_failure_said(shell);
    }
}

fn read_on(shell: &mut Shell, waiting: Option<Waiting>) {
    let steps = &mut shell.version_list.steps;
    if let (Some(host), Some(path), Some(after)) =
        (shell.services.projects.clone(), steps.project.clone(), steps.history.last().map(|v| v.hash.clone()))
    {
        (steps.failed, steps.waiting) = (false, waiting);
        steps.reading = Some(host.versions(&path, Some(after), PAGE));
        end_failure_said(shell);
    }
}

pub(crate) fn failure_words(first: bool) -> String {
    if first { tr("The versions couldn't be read.") } else { tr("The next versions couldn't be read.") }
}

fn end_failure_said(shell: &mut Shell) {
    let canvas = &shell.canvas;
    if canvas.notice == canvas.refused_step && canvas.notice.as_ref().is_some_and(|said| [true, false].map(failure_words).contains(said)) {
        shell.canvas.say_refused_step(None);
    }
}

fn take_steps(shell: &mut Shell) {
    let steps = &mut shell.version_list.steps;
    match steps.reading.as_ref().map(Receiver::try_recv) {
        None | Some(Err(TryRecvError::Empty)) => return,
        Some(Ok(Ok(page))) => {
            steps.more = page.more && !page.versions.is_empty();
            steps.history.extend(page.versions);
        }
        Some(failed) => {
            log::warn!("the versions could not be read: {failed:?}");
            steps.failed = true;
        }
    }
    steps.reading = None;
    let (failed, first) = (steps.failed, steps.history.is_empty());
    let Some((older, from)) = steps.waiting.take().filter(|(_, from)| shell.stepping_from() == from.as_deref()) else { return };
    if failed {
        shell.canvas.say_refused_step(Some(failure_words(first)));
    } else if beyond_read(shell, older) {
        read_on(shell, Some((older, from)));
    } else {
        step(shell, older);
    }
}

fn beyond_read(shell: &Shell, older: bool) -> bool {
    let steps = &shell.version_list.steps;
    let from_unread = shell.stepping_from().is_some_and(|commit| !steps.history.iter().any(|v| v.hash == commit));
    steps.more && (older || from_unread) && target(shell, older).is_none()
}

fn target(shell: &Shell, older: bool) -> Option<(&VersionEntry, Option<&VersionEntry>)> {
    let history = &shell.version_list.steps.history;
    let mut to = match shell.stepping_from() {
        Some(commit) => {
            let at = history.iter().position(|v| v.hash == commit)?;
            if older { at + 1 } else { at.checked_sub(1)? }
        }
        None if older => usize::from(!shell.shown_unsaved()),
        None => return None,
    };
    let mut passed = None;
    loop {
        let version = history.get(to)?;
        if !shell.versions.unavailable.contains_key(&version.hash) {
            return Some((version, passed));
        }
        passed.get_or_insert(version);
        to = if older { to + 1 } else { to.checked_sub(1)? };
    }
}

fn step(shell: &mut Shell, older: bool) {
    let clock = crate::chat_panel::clock(shell);
    let Some((version, passed)) = target(shell, older) else { return };
    let (hash, label, passed) = (version.hash.clone(), when(&version.date, clock), passed.map(|v| when(&v.date, clock)));
    let words = tr("{from} can't be shown. Skipped to {to}.");
    let said = passed.map(|from| (hash.clone(), fmt(&words, &[("from", &from), ("to", &label)])));
    if view(shell, hash, label) {
        shell.loads.skipped = said;
    }
}

pub(crate) fn view(shell: &mut Shell, hash: String, label: String) -> bool {
    let done = shell.move_to_version(&hash, Some(label));
    say_refused(shell, done.err());
    done.is_ok()
}

pub(crate) fn say_refused(shell: &mut Shell, why: Option<HoldRefused>) {
    let words = why.and_then(|why| refused_words(shell, why));
    shell.canvas.say_refused_step(words);
    shell.canvas.refused_by_edit = why == Some(HoldRefused::Editing);
}

pub(crate) fn refused_words(shell: &Shell, why: HoldRefused) -> Option<String> {
    Some(match why {
        HoldRefused::ChatRunning => return None,
        HoldRefused::Gesture | HoldRefused::Editing => tr("Finish or cancel your edit first."),
        HoldRefused::Another => tr("Wait for the change under way to finish."),
        HoldRefused::NoProject => tr("There is no model to show a version of."),
        HoldRefused::Description if crate::panels::refused_description(&shell.panels) => shell.panels.notice.clone().unwrap_or_default(),
        HoldRefused::Description => crate::skill_tab::unkept_reason(),
    })
}

pub(crate) fn when(date: &str, clock: Clock) -> String {
    let parts: Vec<i64> = date.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
    let [y, m, d, hh, mm, ss] = parts[..] else { return date.to_string() };
    let (era_year, shifted) = if m > 2 { (y, m - 3) } else { (y - 1, m + 9) };
    let (era, yoe) = (era_year.div_euclid(400), era_year.rem_euclid(400));
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + (153 * shifted + 2) / 5 + d - 1 - 719_468;
    let secs = u64::try_from(days * 86_400 + hh * 3_600 + mm * 60 + ss).unwrap_or(0);
    let (_, month_at, day) = civil(local(secs, clock.offset).div_euclid(86_400));
    fmt(&tr("{day} {month} {time}"), &[("day", &day.to_string()), ("month", &month(month_at)), ("time", &clock_time(secs, clock.offset))])
}

fn rows(shell: &Shell) -> Vec<Row> {
    let (clock, unsaved) = (crate::chat_panel::clock(shell), shell.shown_unsaved());
    let mut out = Vec::new();
    if shell.version_list.branches {
        let (now, listed) = branches(shell).unwrap_or_default();
        for b in listed {
            let current = b.name.eq_ignore_ascii_case(&now);
            let detail = if current { tr_ctx("branch", "Current") } else { b.latest.as_deref().map(|d| when(d, clock)).unwrap_or_default() };
            out.push((Pick::Branch((!current).then(|| b.name.clone())), b.shown.clone(), detail));
        }
    } else {
        out.extend(branch_name(shell).map(|name| (Pick::Branches, name, tr("Branches"))));
        out.push((Pick::Work, tr("Current work"), if unsaved { tr("Unsaved changes") } else { tr("No unsaved changes") }));
    }
    let history = if shell.version_list.branches { &[][..] } else { &shell.version_list.steps.history[..] };
    for (i, v) in history.iter().enumerate() {
        let detail = match crate::versions::told(v, clock) {
            _ if i == 0 && !unsaved => tr("Same as current work"),
            Some(d) => d,
            None if v.by_agent => tr("Saved by an agent"),
            None => String::new(),
        };
        out.push((Pick::Version(v.hash.clone()), when(&v.date, clock), detail));
    }
    let typed = crate::home_search::Typed::trimmed(&shell.version_list.filter);
    out.retain(|(_, name, detail)| typed.in_any(&[name.as_str(), detail.as_str()]));
    out
}

fn pick(shell: &mut Shell, (pick, label, _): Row) {
    match pick {
        Pick::Version(hash) => {
            if view(shell, hash, label) {
                close(shell);
            }
        }
        Pick::Work => {
            close(shell);
            shell.back_to_current_work();
        }
        Pick::Branches => show_branches(shell),
        Pick::Branch(Some(name)) if !crate::versions::switch_to(shell, name.clone()) => {}
        Pick::Branch(_) => close(shell),
        Pick::NewBranch => {
            crate::branch_ask::open(shell);
            if shell.ask.is_some() {
                close(shell);
            }
        }
    }
}

pub(crate) fn shown(shell: &Shell) -> Option<&String> {
    let (commit, date) = shell.version_list.shown.as_ref()?;
    (shell.version_in_view() == Some(commit.as_str())).then_some(date)
}

pub(crate) fn read_only_words(shell: &Shell) -> String {
    match shown(shell) {
        Some(date) => fmt(&tr("Viewing the version of {date} · Read only"), &[("date", date)]),
        None => tr("Viewing an earlier version · Read only"),
    }
}

fn on_branch(shell: &Shell, words: String) -> String {
    match branch_name(shell) {
        Some(branch) => fmt(&tr("{branch} · {status}"), &[("branch", &branch), ("status", &words)]),
        None => words,
    }
}

fn chip_words(shell: &Shell) -> (String, String) {
    let (whole, face) = match (shell.version_in_view(), shown(shell)) {
        (Some(_), Some(date)) => (fmt(&tr("Viewing the version of {date}"), &[("date", date)]), date.clone()),
        (Some(_), None) => (tr("Viewing a version"), tr("Viewing a version")),
        (None, _) if shell.shown_unsaved() => (tr("Current work · unsaved changes"), tr("Current work")),
        (None, _) => (tr("Current work"), tr("Current work")),
    };
    (on_branch(shell, whole), face)
}

pub(crate) fn bar(shell: &mut Shell, ui: &egui::Ui, p: &Palette, mid: f32, start: f32, end: f32) -> f32 {
    let width = match (shell.version_in_view(), shell.shown_unsaved()) {
        (Some(_), _) => 282.0,
        (None, true) => 147.0,
        (None, false) => 135.0,
    };
    let (whole, room) = (width, end - start - SEARCH_GAP - SEARCH_MIN);
    let fit = |n: &str, limit: f32| ux::galley(ui.painter(), n, types::SMALL, p.text, Some(limit)).size().x.min(limit);
    let bare = 31.0 + if shell.shown_unsaved() { 41.0 } else { 29.0 };
    let (width, branch, label) = match branch_name(shell) {
        Some(n) if room >= whole + BRANCH_GAP + NAME_MIN => {
            let shown = fit(&n, room - whole - BRANCH_GAP);
            (whole + BRANCH_GAP + shown, Some((n, shown)), true)
        }
        Some(n) if shell.version_in_view().is_none() && room >= bare + NAME_MIN => {
            let shown = fit(&n, room - bare);
            (bare + shown, Some((n, shown)), false)
        }
        _ => (whole, None, true),
    };
    let narrow = room < width;
    let width = if narrow { NARROWEST } else { width };
    let search = (end - 300.0).max(start + width + SEARCH_GAP);
    let right = if end - search < SEARCH_MIN { end } else { search - SEARCH_GAP };
    let r = Rect::from_min_size(pos2(right - width, mid - 16.0), vec2(width, 32.0));
    if narrow {
        icon_chip(shell, ui, p, r);
    } else {
        chip(shell, ui, p, r, branch, label);
    }
    if shell.version_list.project.is_some() {
        list(shell, ui, p, r);
    }
    search
}

fn toggle_list(shell: &mut Shell) {
    if shell.version_list.project.is_some() { close(shell) } else { open(shell) }
}

fn chip_icon(shell: &Shell, paint: &egui::Painter, p: &Palette, at: egui::Pos2) {
    match branch_name(shell) {
        Some(_) => ux::icon_in(paint, Rect::from_center_size(at, Vec2::splat(14.0)), &icons::BRANCH, p.text_secondary),
        None => ux::icon_mid(paint, at, &icons::VERSION_CLOCK, p.text_secondary),
    }
}

fn icon_chip(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect) {
    let paint = ui.painter().clone();
    paint.rect_filled(r, 8.0, p.surface);
    paint.rect_stroke(r, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let label = if shell.version_in_view().is_some() { on_branch(shell, read_only_words(shell)) } else { chip_words(shell).0 };
    let resp = control(shell, ui, ID, "button", r, true).on_hover_text(&label);
    let _ = resp.clone().accessible_name(&label);
    chip_icon(shell, &paint, p, r.center());
    if shell.shown_unsaved() {
        paint.circle_filled(pos2(r.left() + 24.0, r.top() + 8.0), 3.0, p.amber);
    }
    if resp.clicked() {
        toggle_list(shell);
    }
}

fn chip(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect, branch: Option<(String, f32)>, label: bool) {
    let ((whole, text), viewing, mid, paint) = (chip_words(shell), shell.version_in_view().is_some(), r.center().y, ui.painter().clone());
    paint.rect_filled(r, 8.0, if viewing { p.accent_tint } else { p.surface });
    paint.rect_stroke(r, 8.0, Stroke::new(1.0, if viewing { p.border_hover } else { p.border }), StrokeKind::Inside);
    if viewing {
        return viewing_chip(shell, ui, p, r, (&whole, &text), branch);
    }
    let resp = control(shell, ui, ID, "button", r, true).on_hover_text(&whole);
    let _ = resp.clone().accessible_name(&whole);
    chip_icon(shell, &paint, p, pos2(r.left() + 18.0, mid));
    let mut x = r.left() + 31.0;
    let mut name = Rect::from_min_max(pos2(x, mid), pos2(x, mid));
    if let Some((branch, shown)) = &branch {
        name = ux::text_mid(&paint, x, mid, branch, types::SMALL, p.text, Some(shown + 1.0));
        x += shown + BRANCH_GAP;
    }
    if label {
        if branch.is_some() {
            ux::text_mid(&paint, x - 10.0, mid, "·", types::SMALL, p.text_muted, None);
        }
        name = ux::text_mid(&paint, x, mid, &text, types::SMALL, p.text, Some(84.0));
    }
    if shell.shown_unsaved() {
        paint.circle_filled(pos2(name.right() + 9.0, mid), 3.0, p.amber);
    }
    ux::icon_mid(&paint, pos2(r.right() - 15.0, mid), &icons::CHEVRON_DOWN, p.text_secondary);
    if resp.clicked() {
        toggle_list(shell);
    }
}

fn viewing_chip(shell: &mut Shell, ui: &egui::Ui, p: &Palette, mut r: Rect, (label, date): (&str, &str), branch: Option<(String, f32)>) {
    let (mid, paint) = (r.center().y, ui.painter().clone());
    if let Some((branch, shown)) = branch {
        ux::text_mid(&paint, r.left() + 10.0, mid, &branch, types::SMALL, p.accent, Some(shown + 1.0));
        ux::text_mid(&paint, r.left() + shown + 14.0, mid, "·", types::SMALL, p.accent, None);
        r.min.x += shown + BRANCH_GAP;
    }
    step_button(shell, ui, p, r.left() + 20.0, mid, true);
    step_button(shell, ui, p, r.left() + 121.0, mid, false);
    let face = Rect::from_min_max(pos2(r.left() + 34.0, r.top()), pos2(r.left() + 108.0, r.bottom()));
    let resp = control(shell, ui, ID, "button", face, true).on_hover_text(label);
    let _ = resp.clone().accessible_name(label);
    ux::text_mid(&paint, face.left() + 3.0, mid, date, types::SMALL, p.accent, Some(face.width() - 4.0));
    if resp.clicked() {
        toggle_list(shell);
    }
    paint.rect_filled(Rect::from_center_size(pos2(r.left() + 137.0, mid), vec2(1.0, 18.0)), 0.0, p.border_hover);
    let back = Rect::from_min_max(pos2(r.left() + 138.0, r.top()), r.max);
    let words = tr("Back to current work");
    let resp = control(shell, ui, &format!("{ID}.back"), "button", back, true).accessible_name(words.as_str());
    ux::text_mid(&paint, back.left() + 12.0, mid, &words, types::SMALL, p.accent, Some(back.width() - 16.0));
    if resp.clicked() {
        shell.back_to_current_work();
    }
}

fn step_button(shell: &mut Shell, ui: &egui::Ui, p: &Palette, x: f32, mid: f32, older: bool) {
    let (key, icon, name, none) = if older {
        ("older", &icons::CHEVRON_LEFT, tr("Older version"), tr("No older version"))
    } else {
        ("newer", &icons::CHEVRON_RIGHT, tr("Newer version"), tr("No newer version"))
    };
    let at = Rect::from_center_size(pos2(x, mid), vec2(24.0, 24.0));
    let steps = &shell.version_list.steps;
    let unread = steps.history.is_empty() && (steps.failed || steps.reading.is_some());
    let (live, id) = ((target(shell, older).is_some() || unread || beyond_read(shell, older)) && available(shell), format!("{ID}.{key}"));
    widgets::record_visible(ui, &mut shell.registry, &id, "button", at);
    let resp = ui.interact(at, widgets::egui_id(&id), if live { egui::Sense::click() } else { egui::Sense::hover() });
    ui.ctx().accesskit_node_builder(widgets::egui_id(&id), |node| {
        node.set_role(egui::accesskit::Role::Button);
        node.set_label(name.clone());
        if !live {
            node.set_disabled();
        }
    });
    ux::icon_mid(ui.painter(), at.center(), icon, if live { p.text_secondary } else { p.text_muted });
    if resp.on_hover_text(if live { name } else { none }).clicked() {
        ask_step(shell, older);
    }
}

fn keys(shell: &mut Shell, ui: &egui::Ui, rows: &[Row], new: bool) -> bool {
    let press = |key| ui.input_mut(|i| crate::actions::take_alone(i, key));
    let enter = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Enter));
    let (down, up, esc) = (press(Key::ArrowDown), press(Key::ArrowUp), press(Key::Escape));
    if esc {
        close(shell);
        return true;
    }
    let last = rows.len().saturating_sub(1);
    let l = &mut shell.version_list;
    l.on_new &= new;
    if l.on_new {
        l.on_new = !up;
        if up {
            l.highlight = last;
        }
    } else if down && new && (rows.is_empty() || l.highlight >= last) {
        l.on_new = true;
    } else {
        l.highlight = (l.highlight + usize::from(down)).min(last).saturating_sub(usize::from(up));
    }
    let row = if l.on_new { Some(new_row()) } else { rows.get(l.highlight).cloned() };
    match row.filter(|_| enter) {
        Some(row) => {
            pick(shell, row);
            true
        }
        None => false,
    }
}

fn filter_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, field: Rect) {
    let paint = ui.painter().clone();
    paint.rect_filled(field, 14.0, p.page);
    paint.rect_stroke(field, 14.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_mid(&paint, pos2(field.left() + 17.0, field.center().y), &icons::SEARCH, p.text_secondary);
    let id = format!("{ID}.filter");
    widgets::record_visible(ui, &mut shell.registry, &id, "field", field);
    let inner = crate::panels::field_inner(ui, field.with_min_x(field.left() + 22.0));
    let words = if shell.version_list.branches { tr("Filter branches…") } else { tr("Filter versions…") };
    let edit = egui::TextEdit::singleline(&mut shell.version_list.filter)
        .id(widgets::egui_id(&id))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .hint_text(egui::RichText::new(words.clone()).color(p.text_secondary).font(types::SMALL.font()))
        .char_limit(256)
        .desired_width(inner.width());
    let resp = ui.put(inner, edit);
    resp.request_focus();
    if resp.changed() {
        let l = &mut shell.version_list;
        (l.highlight, l.on_new, l.scroll) = (0, false, TreeScroll::default());
    }
    let _ = resp.accessible_name(words);
}

fn failure_row(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect) {
    let first = shell.version_list.steps.history.is_empty();
    let words = failure_words(first);
    let label = tr("Retry");
    let width = (ux::galley(ui.painter(), &label, types::UI, p.text, None).size().x + 20.0).ceil();
    let area = Rect::from_min_max(r.min, pos2(r.right() - width - 6.0, r.bottom()));
    let _ = control(shell, ui, &format!("{ID}.failed"), "status", area, false).accessible_name(words.as_str());
    ux::text_mid(ui.painter(), r.left() + 10.0, r.center().y, &words, types::SMALL, p.danger, Some((area.width() - 16.0).max(0.0)));
    if button(shell, ui, p, &format!("{ID}.retry"), pos2(r.right() - width, r.top() + 1.0), &label, Look::Secondary, true, None).1.clicked() {
        if first { read_steps(shell, None) } else { read_on(shell, None) }
    }
}

fn new_row() -> Row {
    (Pick::NewBranch, tr("New branch…"), String::new())
}

fn new_branch_row(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect) -> bool {
    let at = Rect::from_min_size(pos2(r.left() + 6.0, r.bottom() - 6.0 - ROW), vec2(WIDTH - 12.0, ROW));
    ui.painter().rect_filled(Rect::from_min_max(pos2(r.left() + 1.0, at.top() - 4.0), pos2(r.right() - 1.0, at.top() - 3.0)), 0.0, p.border);
    let words = tr("New branch…");
    let resp = control(shell, ui, &format!("{ID}.new-branch"), "menu-item", at, true);
    let resp = resp.accessible_name(words.as_str());
    if shell.version_list.on_new || resp.hovered() {
        ui.painter().rect_filled(at, 6.0, p.accent_tint);
    }
    ux::icon_in(ui.painter(), Rect::from_center_size(pos2(at.left() + 17.0, at.center().y), vec2(14.0, 14.0)), &icons::PLUS, p.text_secondary);
    ux::text_mid(ui.painter(), at.left() + 32.0, at.center().y, &words, types::UI, p.text, Some(at.width() - 42.0));
    resp.clicked()
}

pub(crate) fn list_open(shell: &Shell) -> bool {
    shell.version_list.project.is_some()
}

pub(crate) fn list_box(shell: &Shell) -> Option<Rect> {
    shell.version_list.project.as_ref()?;
    shell.egui.memory(|m| m.area_rect(widgets::egui_id(&format!("{ID}.list"))))
}

fn list(shell: &mut Shell, ui: &egui::Ui, p: &Palette, chip: Rect) {
    let rows = rows(shell);
    let new = crate::branch_ask::offered(shell);
    if keys(shell, ui, &rows, new) {
        return;
    }
    let failed = shell.version_list.steps.failed && !shell.version_list.branches;
    let cut = (shell.version_list.branches && shell.versions.branches_cut).then(|| branches(shell).map_or(0, |(_, l)| l.len()).to_string());
    let under = if failed || cut.is_some() { ROW } else { 0.0 };
    let footer = under + if new { NEW_ROW } else { 0.0 };
    let top = chip.bottom() + 4.0;
    let wanted = 6.0 + FIELD + 6.0 + rows.len().clamp(1, MOST_ROWS) as f32 * ROW + footer + 8.0;
    let room = (ui.ctx().content_rect().bottom() - 8.0 - top).max(6.0 + FIELD + 6.0 + ROW + footer + 8.0);
    let r = Rect::from_min_size(pos2(chip.right() - WIDTH, top), vec2(WIDTH, wanted.min(room)));
    let highlight = (!shell.version_list.on_new).then_some(shell.version_list.highlight);
    let picked = ux::overlay(ui, widgets::egui_id(&format!("{ID}.list")), r, |ui| {
        let paint = ui.painter().clone();
        ux::shadow(&paint, r, 10.0, p.shadow);
        paint.rect_filled(r, 10.0, p.surface);
        paint.rect_stroke(r, 10.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        filter_field(shell, ui, p, Rect::from_min_size(r.min + vec2(6.0, 6.0), vec2(WIDTH - 12.0, FIELD)));
        let first = r.top() + 6.0 + FIELD + 6.0;
        let bottom = r.bottom() - 8.0 - footer;
        let follow = highlight.map(|n| (n, archforge_mof::Uuid((n as u128).to_be_bytes())));
        let tree = Rect::from_min_max(pos2(r.left(), first), pos2(r.right() - 1.0, bottom + 8.0));
        let offset = scroll_tree(ui, p, tree, first, rows.len(), ROW, 0.0, true, follow, &mut shell.version_list.scroll);
        let mut clip = ui.new_child(egui::UiBuilder::new().max_rect(tree));
        clip.set_clip_rect(Rect::from_min_max(pos2(r.left(), first), pos2(r.right(), bottom)));
        let mut picked = None;
        for (n, row @ (_, label, detail)) in rows.iter().enumerate() {
            let y = first + n as f32 * ROW - offset;
            if y + ROW <= first || y >= bottom {
                continue;
            }
            let at = Rect::from_min_size(pos2(r.left() + 6.0, y), vec2(WIDTH - 12.0, ROW));
            let resp = control(shell, &clip, &format!("{ID}.row.{n}"), "menu-item", at, true);
            let _ = resp.clone().accessible_name(format!("{label}, {detail}"));
            if Some(n) == highlight || resp.hovered() {
                clip.painter().rect_filled(at, 6.0, p.accent_tint);
            }
            let name = ux::text_mid(clip.painter(), at.left() + 10.0, at.center().y, label, types::UI, p.text, Some(WIDTH * 0.45));
            let room = (at.right() - 10.0 - (name.right() + 12.0)).max(0.0);
            let g = ux::galley(clip.painter(), detail, types::CAPTION, p.text_secondary, Some(room));
            clip.painter().galley(pos2(at.right() - 10.0 - g.size().x, at.center().y - g.size().y / 2.0), g, p.text_secondary.into());
            if resp.clicked() {
                picked = Some(row.clone());
            }
        }
        if new && new_branch_row(shell, ui, p, r) {
            picked = Some(new_row());
        }
        let steps = &shell.version_list.steps;
        let reading_on = steps.more && !steps.failed && !shell.version_list.branches;
        if rows.is_empty() && !failed {
            let loading = (steps.reading.is_some() && !shell.version_list.branches) || reading_on;
            let words = if loading { tr("Loading") } else { tr("Nothing matches the filter") };
            ux::text_mid(&paint, r.left() + 16.0, first + ROW / 2.0, &words, types::SMALL, p.text_muted, Some(WIDTH - 32.0));
        }
        if failed {
            failure_row(shell, ui, p, Rect::from_min_size(pos2(r.left() + 6.0, bottom), vec2(WIDTH - 12.0, ROW)));
        } else if let Some(n) = &cut {
            let words = fmt(&tr("Only the first {n} branches are listed."), &[("n", n)]);
            let area = Rect::from_min_size(pos2(r.left() + 6.0, bottom), vec2(WIDTH - 12.0, ROW));
            let _ = control(shell, ui, &format!("{ID}.cut"), "status", area, false).accessible_name(words.as_str());
            ux::text_mid(&paint, r.left() + 16.0, bottom + ROW / 2.0, &words, types::SMALL, p.text_muted, Some(WIDTH - 32.0));
        } else if reading_on && steps.reading.is_none() && offset + (bottom - first) + ROW >= rows.len() as f32 * ROW {
            read_on(shell, None);
        }
        picked
    });
    if let Some(row) = picked {
        pick(shell, row);
    } else if ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|at| r.contains(at) || chip.contains(at))) {
        close(shell);
    }
}
