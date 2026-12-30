use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use archforge_mof::Uuid;
use egui::{Pos2, Rect, Stroke, StrokeKind, pos2, vec2};

use crate::ai_agents::{Awaited, FolderGoes};
use crate::chat_panel::{Panel, TurnState, View, clock};
use crate::chat_store::{Answer, Listed, Refusal, Row, Write};
use crate::i18n::{fmt, tr, trn};
use crate::settings::{Look, button, control, focus_ring};
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

pub const TOAST_SECONDS: u64 = 8;
pub const FOCUS_TRIES: u8 = 4;
const DIALOG_WIDTH: f32 = 440.0;
const TOAST_HEIGHT: f32 = 40.0;
const MENU_WIDTH: f32 = 220.0;
const MENU_ROW: f32 = 30.0;

pub enum Stage {
    Deleting { rx: Receiver<Result<Answer, Refusal>> },
    Deleted { before: String },
    Restoring { rx: Receiver<Result<Answer, Refusal>>, deleting: Option<Receiver<Result<Answer, Refusal>>> },
}

pub struct Deletion {
    pub project: PathBuf,
    pub chat: Uuid,
    pub key: String,
    pub origin: String,
    pub title: String,
    pub stage: Stage,
    pub toast: bool,
    pub until: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    pub chat: Uuid,
    pub row: usize,
    pub summary: String,
    pub running: bool,
    pub focused: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowMenu {
    pub chat: Uuid,
    pub row: usize,
    pub at: Pos2,
    pub reached: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusTo {
    Row(usize),
    Chat(Uuid),
    New,
}

pub fn delete_key(ctx: &egui::Context) -> &'static str {
    if ctx.os() == egui::os::OperatingSystem::Mac { "⌫" } else { "Delete" }
}

fn open_key(ctx: &egui::Context) -> &'static str {
    if ctx.os() == egui::os::OperatingSystem::Mac { "↵" } else { "Enter" }
}

pub fn refusal(panel: &Panel, entry: &Result<Row, String>) -> Option<String> {
    if let Some(why) = &panel.writing_off {
        return Some(fmt(&tr("The conversations in this project cannot be changed: {why}"), &[("why", why)]));
    }
    entry.as_ref().err().map(|_| tr("This conversation cannot be read"))
}

pub fn age(then: u64, clock: crate::chat_words::Clock) -> String {
    let local = |s: u64| {
        let s = i64::try_from(s).unwrap_or(i64::MAX);
        s.saturating_add(i64::from(clock.offset.unwrap_or(0).clamp(-14 * 3_600, 14 * 3_600))).div_euclid(86_400)
    };
    let (today, that) = (local(clock.now), local(then));
    if that == today {
        return tr("today");
    }
    if that.saturating_add(1) == today {
        return tr("yesterday");
    }
    let (y, m, d) = crate::chat_words::civil(that);
    let (this_year, _, _) = crate::chat_words::civil(today);
    if y == this_year {
        fmt(&tr("{day} {month}"), &[("day", &d.to_string()), ("month", &crate::chat_words::month(m))])
    } else {
        fmt(&tr("{day} {month} {year}"), &[("day", &d.to_string()), ("month", &crate::chat_words::month(m)), ("year", &y.to_string())])
    }
}

fn rows(panel: &Panel) -> &[Listed] {
    match &panel.history {
        Some(Ok(rows)) => rows,
        _ => &[],
    }
}

pub fn ask(shell: &mut Shell, chat: Uuid, row: usize) {
    shell.chat_panel.row_menu = None;
    let Some(listed) = rows(&shell.chat_panel).iter().find(|l| l.id == chat).cloned() else { return };
    if refusal(&shell.chat_panel, &listed.entry).is_some() {
        return;
    }
    let Ok(entry) = &listed.entry else { return };
    let clock = clock(shell);
    let summary = fmt(
        &tr("{title} · {messages} with {agent}, {when}"),
        &[
            ("messages", &trn("{n} message", "{n} messages", u64::from(entry.messages))),
            ("agent", entry.provider.name()),
            ("when", &age(entry.updated_at, clock)),
            ("title", &entry.title),
        ],
    );
    let running = shell.chat_panel.chat.as_ref().is_some_and(|c| c.id == chat && c.busy());
    shell.chat_panel.ask = Some(Ask { chat, row, summary, running, focused: false });
}

pub fn cancel(shell: &mut Shell) {
    if let Some(a) = shell.chat_panel.ask.take() {
        shell.chat_panel.focus = Some(FocusTo::Row(a.row));
        shell.chat_panel.focus_tries = FOCUS_TRIES;
    }
}

pub fn confirm(shell: &mut Shell) {
    let Some(ask) = shell.chat_panel.ask.take() else { return };
    if shell.chat_panel.chat.as_ref().is_some_and(|c| c.id == ask.chat && c.step.busy()) {
        shell.chat_panel.delete_after = Some(ask);
        return;
    }
    let Some(project) = shell.project.as_ref().map(|p| p.path.clone()) else { return };
    let listed: Vec<Listed> = rows(&shell.chat_panel).to_vec();
    let Some(Ok(row)) = listed.iter().find(|l| l.id == ask.chat).map(|l| l.entry.clone()) else { return };
    let Some(store) = shell.services.chats.clone() else {
        shell.chat_panel.list_notice = Some(tr("This project keeps no conversations"));
        return;
    };
    let at = listed.iter().position(|l| l.id == ask.chat).unwrap_or(ask.row);
    if shell.chat_panel.chat.as_ref().is_some_and(|c| c.id == ask.chat) {
        crate::chat_panel::end_here(shell, TurnState::Stopped);
        if let Some(c) = shell.chat_panel.chat.as_mut() {
            c.queued = None;
        }
        crate::chat_panel::retire(shell);
        let readable = |l: &&Listed| l.id != ask.chat && l.entry.is_ok();
        let next = listed.iter().skip(at + 1).find(readable).or_else(|| listed.iter().take(at).rev().find(readable)).map(|l| l.id);
        match next {
            Some(id) => {
                shell.chat_panel.loading_stays = true;
                shell.chat_panel.loading = None;
                crate::chat_panel::open(shell, id);
            }
            None => crate::chat_panel::showing(shell),
        }
    }
    let rx = store.write(&project, Write::Delete { chat: ask.chat });
    close_toasts(shell, &project);
    shell.chats.deletions.push(Deletion {
        project,
        chat: ask.chat,
        key: ask.chat.to_string(),
        origin: row.origin.clone(),
        title: row.title.clone(),
        stage: Stage::Deleting { rx },
        toast: true,
        until: None,
    });
    if let Some(Ok(rows)) = shell.chat_panel.history.as_mut() {
        rows.retain(|l| l.id != ask.chat);
    }
    let left = rows(&shell.chat_panel);
    let next = left.iter().skip(at).position(|l| l.entry.is_ok()).map(|i| at + i);
    let above = left.iter().take(at).rposition(|l| l.entry.is_ok());
    shell.chat_panel.focus = Some(next.or(above).map_or(FocusTo::New, FocusTo::Row));
    shell.chat_panel.focus_tries = FOCUS_TRIES;
    shell.chat_panel.list_notice = None;
}

fn close_toasts(shell: &mut Shell, project: &Path) {
    for d in shell.chats.deletions.iter_mut().filter(|d| d.project == project) {
        d.toast = false;
    }
}

pub fn held_labels(shell: &Shell, project: &Path) -> Vec<String> {
    shell.chats.deletions.iter().filter(|d| d.project == project).map(|d| d.origin.clone()).collect()
}

pub fn undo(shell: &mut Shell) {
    let Some(project) = shell.project.as_ref().map(|p| p.path.clone()) else { return };
    let Some(store) = shell.services.chats.clone() else { return };
    let Some(d) = shell.chats.deletions.iter_mut().rev().find(|d| d.toast && d.project == project) else { return };
    d.toast = false;
    let stage = std::mem::replace(&mut d.stage, Stage::Deleted { before: String::new() });
    d.stage = match stage {
        Stage::Deleting { rx } => Stage::Restoring { rx: store.write(&project, Write::Restore { chat: d.chat, from: None }), deleting: Some(rx) },
        Stage::Deleted { before } => {
            Stage::Restoring { rx: store.write(&project, Write::Restore { chat: d.chat, from: Some(before) }), deleting: None }
        }
        restoring @ Stage::Restoring { .. } => restoring,
    };
}

fn panel_of<'a>(shell: &'a mut Shell, project: &Path) -> Option<&'a mut Panel> {
    if shell.project.as_ref().is_some_and(|p| p.path == project) {
        return Some(&mut shell.chat_panel);
    }
    shell.tabs.iter_mut().find(|t| t.path == project).and_then(|t| t.parked.as_mut()).map(|p| &mut p.chat_panel)
}

fn history_shown(shell: &Shell, project: &Path) -> bool {
    shell.project.as_ref().is_some_and(|p| p.path == project) && shell.chat_panel.view == View::History
}

fn reread(shell: &mut Shell, project: &Path) {
    if history_shown(shell, project)
        && let Some(store) = shell.services.chats.clone()
    {
        shell.chat_panel.listing = Some(store.list(project));
    } else if shell.project.as_ref().is_some_and(|p| p.path == project) {
        shell.chat_panel.history = None;
    }
}

fn notice(shell: &mut Shell, project: &Path, words: String) {
    log::warn!("{words}");
    if let Some(panel) = panel_of(shell, project) {
        panel.list_notice = Some(words);
    }
}

fn held_elsewhere(shell: &Shell, key: &str) -> bool {
    let holds = |p: &Panel| p.chat.as_ref().is_some_and(|c| c.key == key);
    holds(&shell.chat_panel) || shell.tabs.iter().filter_map(|t| t.parked.as_ref()).any(|p| holds(&p.chat_panel))
}

fn forget(shell: &mut Shell, key: &str, after: Awaited) {
    if held_elsewhere(shell, key) {
        log::info!("the private folder of the conversation {key:?} is kept as an orphan: a project open here shows that conversation");
        return;
    }
    let Some(host) = shell.services.agents.clone() else { return };
    let rx = if after.is_empty() { host.forget(key) } else { host.forget_after(key, after) };
    shell.chats.forgetting.push((key.to_string(), rx));
}

pub fn delete_branch(shell: &mut Shell, project: &Path, branch: &str) -> Receiver<Result<(), crate::BranchRefused>> {
    let (tell, told) = std::sync::mpsc::channel();
    if let Some(host) = shell.services.projects.clone() {
        shell.chats.branch_deletes.push((host.delete_branch(project, branch), tell));
    }
    told
}

fn branch_answers(shell: &mut Shell) {
    let mut answers = Vec::new();
    shell.chats.branch_deletes.retain(|(rx, tell)| match rx.try_recv() {
        Ok(answer) => {
            let _ = tell.send(answer.clone().map(drop).map_err(crate::BranchRefused::from));
            answers.push(answer);
            false
        }
        Err(TryRecvError::Empty) => true,
        Err(TryRecvError::Disconnected) => false,
    });
    for answer in answers {
        match answer {
            Ok(chats) => chats.iter().for_each(|chat| forget(shell, &chat.to_string(), Vec::new())),
            Err(why) => log::info!("a branch's delete let go of no conversation's folder: {why}"),
        }
    }
}

enum Next {
    Keep(Deletion),
    Done { forget: bool },
}

pub(crate) fn frame(shell: &mut Shell) {
    if shell.chat_panel.delete_after.is_some() && !shell.chat_panel.chat.as_ref().is_some_and(|c| c.step.busy()) {
        shell.chat_panel.ask = shell.chat_panel.delete_after.take();
        confirm(shell);
    }
    let now = clock(shell).now;
    let shown = shell.project.as_ref().map(|p| p.path.clone());
    for d in std::mem::take(&mut shell.chats.deletions) {
        let key = d.key.clone();
        let here = shown.as_deref() == Some(d.project.as_path());
        match step(shell, d, now, here) {
            Next::Keep(d) => shell.chats.deletions.push(d),
            Next::Done { forget: true } => forget(shell, &key, Vec::new()),
            Next::Done { forget: false } => {}
        }
    }
    branch_answers(shell);
    shell.chats.forgetting.retain(|(key, rx)| match rx.try_recv() {
        Ok(Ok(_)) => false,
        Ok(Err(why)) => {
            log::warn!("the private folder of the conversation {key:?} was not removed: {why}");
            false
        }
        Err(TryRecvError::Empty) => true,
        Err(TryRecvError::Disconnected) => false,
    });
}

fn refused_why(r: &Refusal) -> String {
    match r {
        Refusal::Failed(why) => why.clone(),
        Refusal::Listed => tr("it is in the conversation list already"),
        Refusal::BranchChanged => tr("the branch changed while it was on its way"),
        Refusal::ChangedOutside => crate::WriteError::ChangedOutside.words(),
        Refusal::HeldKey { .. } => tr("the project did not answer"),
    }
}

fn step(shell: &mut Shell, mut d: Deletion, now: u64, shown: bool) -> Next {
    let project = d.project.clone();
    let not_deleted = |shell: &mut Shell, why: String| {
        notice(shell, &project, fmt(&tr("This conversation could not be deleted: {why}"), &[("why", &why)]));
        reread(shell, &project);
        Next::Done { forget: false }
    };
    match d.stage {
        Stage::Deleting { rx } => match rx.try_recv() {
            Err(TryRecvError::Empty) => {
                d.stage = Stage::Deleting { rx };
                Next::Keep(d)
            }
            Ok(Ok(Answer::Deleted { before })) => {
                reread(shell, &project);
                d.stage = Stage::Deleted { before };
                if d.toast { Next::Keep(d) } else { Next::Done { forget: true } }
            }
            Ok(Err(r)) => not_deleted(shell, refused_why(&r)),
            Ok(Ok(_)) => not_deleted(shell, tr("the project did not answer")),
            Err(TryRecvError::Disconnected) => not_deleted(shell, tr("the project did not answer")),
        },
        Stage::Deleted { before } => {
            d.stage = Stage::Deleted { before };
            if d.toast && shown {
                let until = *d.until.get_or_insert(now.saturating_add(TOAST_SECONDS));
                if now > until {
                    d.toast = false;
                }
            }
            if d.toast { Next::Keep(d) } else { Next::Done { forget: true } }
        }
        Stage::Restoring { rx, deleting: Some(deleting) } => match deleting.try_recv() {
            Err(TryRecvError::Empty) => {
                d.stage = Stage::Restoring { rx, deleting: Some(deleting) };
                Next::Keep(d)
            }
            Ok(Ok(Answer::Deleted { .. })) => {
                d.stage = Stage::Restoring { rx, deleting: None };
                Next::Keep(d)
            }
            Ok(Err(r)) => not_deleted(shell, refused_why(&r)),
            Ok(Ok(_)) | Err(TryRecvError::Disconnected) => not_deleted(shell, tr("the project did not answer")),
        },
        Stage::Restoring { rx, deleting: None } => match rx.try_recv() {
            Err(TryRecvError::Empty) => {
                d.stage = Stage::Restoring { rx, deleting: None };
                Next::Keep(d)
            }
            Ok(Ok(_)) | Ok(Err(Refusal::Listed)) => {
                if history_shown(shell, &project) {
                    shell.chat_panel.focus = Some(FocusTo::Chat(d.chat));
                    shell.chat_panel.focus_tries = FOCUS_TRIES;
                }
                reread(shell, &project);
                Next::Done { forget: false }
            }
            Ok(Err(r)) => {
                notice(shell, &project, fmt(&tr("This conversation could not be brought back: {why}"), &[("why", &refused_why(&r))]));
                reread(shell, &project);
                Next::Done { forget: FolderGoes::IfNotRestored.decides(&Err(r)) }
            }
            Err(TryRecvError::Disconnected) => {
                notice(
                    shell,
                    &project,
                    fmt(&tr("This conversation could not be brought back: {why}"), &[("why", &tr("the project did not answer"))]),
                );
                reread(shell, &project);
                Next::Done { forget: false }
            }
        },
    }
}

pub(crate) fn waiting(shell: &Shell) -> bool {
    let shown = shell.project.as_ref().map(|p| p.path.as_path());
    shell.chats.deletions.iter().any(|d| !matches!(d.stage, Stage::Deleted { .. }) || (d.toast && shown == Some(d.project.as_path())))
        || !shell.chats.forgetting.is_empty()
        || !shell.chats.branch_deletes.is_empty()
}

pub(crate) fn under_way(shell: &Shell, project: &Path) -> bool {
    shell.chats.deletions.iter().any(|d| d.project == project && !matches!(d.stage, Stage::Deleted { .. }))
}

pub(crate) fn settle(shell: &mut Shell, project: Option<&Path>) {
    if project.is_none() {
        branch_answers(shell);
        if !shell.chats.branch_deletes.is_empty() {
            log::warn!("Archforge quit before a branch's delete answered: its conversations' folders are kept");
        }
    }
    let mut waiting: Vec<(PathBuf, Uuid)> = Vec::new();
    if let Some(open) = shell.project.as_ref().map(|p| p.path.clone())
        && project.is_none_or(|p| p == open)
        && let Some(a) = shell.chat_panel.delete_after.take()
    {
        waiting.push((open, a.chat));
    }
    for tab in shell.tabs.iter_mut().filter(|t| project.is_none_or(|p| p == t.path)) {
        if let Some(a) = tab.parked.as_mut().and_then(|p| p.chat_panel.delete_after.take()) {
            waiting.push((tab.path.clone(), a.chat));
        }
    }
    for (path, chat) in waiting {
        log::warn!("the conversation {chat} of {} is not deleted: its project closed while its question was on its way", path.display());
    }
    let (ours, others): (Vec<Deletion>, Vec<Deletion>) =
        std::mem::take(&mut shell.chats.deletions).into_iter().partition(|d| project.is_none_or(|p| d.project == p));
    shell.chats.deletions = others;
    for d in ours {
        let key = d.key.clone();
        match d.stage {
            Stage::Deleted { .. } => forget(shell, &key, Vec::new()),
            Stage::Deleting { rx } => forget(shell, &key, vec![(rx, FolderGoes::IfDeleted)]),
            Stage::Restoring { rx, deleting: None } => forget(shell, &key, vec![(rx, FolderGoes::IfNotRestored)]),
            Stage::Restoring { rx, deleting: Some(deleting) } => {
                forget(shell, &key, vec![(deleting, FolderGoes::IfDeleted), (rx, FolderGoes::IfNotRestored)]);
            }
        }
    }
}

#[allow(clippy::too_many_arguments, reason = "the bin is drawn for its row, its place and its reason")]
pub(crate) fn bin(shell: &mut Shell, ui: &egui::Ui, p: &Palette, paint: &egui::Painter, id: &str, r: Rect, refused: Option<&str>) -> bool {
    let words = tr("Delete conversation");
    let resp = match refused {
        None => {
            let hint = fmt(&tr("Delete conversation ({key})"), &[("key", delete_key(ui.ctx()))]);
            control(shell, ui, id, "button", r, true).on_hover_text(hint)
        }
        Some(why) => {
            let resp = control(shell, ui, id, "button", r, false);
            let why = why.to_string();
            ui.ctx().accesskit_node_builder(widgets::egui_id(id), |node| {
                node.set_role(egui::accesskit::Role::Button);
                node.set_disabled();
                node.set_description(why.clone());
            });
            resp.on_hover_text(why)
        }
    };
    let _ = resp.clone().accessible_name(&words);
    if refused.is_none() && resp.hovered() {
        paint.rect_filled(r, 6.0, p.border);
    }
    ux::icon_in(
        paint,
        Rect::from_center_size(r.center(), egui::Vec2::splat(14.0)),
        &icons::TRASH,
        if refused.is_none() { p.text_secondary } else { p.text_muted },
    );
    focus_ring(paint, p, r, 6.0, &resp);
    refused.is_none() && resp.clicked()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuPick {
    Open,
    Delete,
}

pub(crate) fn row_menu(shell: &mut Shell, ui: &egui::Ui, p: &Palette) -> Option<(Uuid, MenuPick)> {
    let menu = shell.chat_panel.row_menu.clone()?;
    let entry = rows(&shell.chat_panel).iter().find(|l| l.id == menu.chat).map(|l| l.entry.clone());
    let Some(entry) = entry else {
        shell.chat_panel.row_menu = None;
        return None;
    };
    let refused = refusal(&shell.chat_panel, &entry);
    let window = ui.ctx().content_rect();
    let height = 8.0 + MENU_ROW + 9.0 + MENU_ROW + 8.0;
    let x = if menu.at.x + MENU_WIDTH <= window.right() - 8.0 { menu.at.x } else { (menu.at.x - MENU_WIDTH).max(window.left() + 8.0) };
    let y = menu.at.y.min(window.bottom() - height - 8.0).max(window.top() + 8.0);
    let m = Rect::from_min_size(pos2(x, y), vec2(MENU_WIDTH, height));
    let live: Vec<usize> = if refused.is_none() { vec![0, 1] } else { vec![0] };
    let (down, up, enter, escape) = ui.input_mut(|i| {
        (
            crate::actions::take_alone(i, egui::Key::ArrowDown),
            crate::actions::take_alone(i, egui::Key::ArrowUp),
            crate::actions::take_alone(i, egui::Key::Enter),
            crate::actions::take_alone(i, egui::Key::Escape),
        )
    });
    if escape {
        shell.chat_panel.row_menu = None;
        shell.chat_panel.focus = Some(FocusTo::Row(menu.row));
        shell.chat_panel.focus_tries = FOCUS_TRIES;
        return None;
    }
    let mut reached = menu.reached;
    if down || up {
        let at = reached.and_then(|r| live.iter().position(|l| *l == r));
        let next = match at {
            None => 0,
            Some(i) if down => (i + 1).min(live.len().saturating_sub(1)),
            Some(i) => i.saturating_sub(1),
        };
        reached = live.get(next).copied();
    }
    let (open_key, delete_key) = (open_key(ui.ctx()), delete_key(ui.ctx()));
    let p2 = *p;
    let (clicked, hovered) = ux::overlay(ui, widgets::egui_id("workspace.chat.history.menu.layer"), m, |ui| {
        let paint = ui.painter().clone();
        ux::shadow(&paint, m, 10.0, p2.shadow);
        paint.rect_filled(m, 10.0, p2.surface);
        paint.rect_stroke(m, 10.0, Stroke::new(1.0, p2.border), StrokeKind::Inside);
        let items = [
            ("workspace.chat.history.menu.open", tr("Open"), open_key, None),
            ("workspace.chat.history.menu.delete", tr("Delete conversation"), delete_key, refused.clone()),
        ];
        let (mut clicked, mut hovered) = (None, None);
        let mut top = m.top() + 8.0;
        for (i, (id, label, key, why)) in items.into_iter().enumerate() {
            if i == 1 {
                paint.rect_filled(Rect::from_min_size(pos2(m.left() + 12.0, top + 4.0), vec2(m.width() - 24.0, 1.0)), 0.0, p2.border);
                top += 9.0;
            }
            let row = Rect::from_min_size(pos2(m.left() + 6.0, top), vec2(m.width() - 12.0, MENU_ROW));
            top += MENU_ROW;
            let resp = match &why {
                None => control(shell, ui, id, "menu-item", row, true),
                Some(why) => {
                    let resp = control(shell, ui, id, "menu-item", row, false);
                    let why = why.clone();
                    ui.ctx().accesskit_node_builder(widgets::egui_id(id), |node| {
                        node.set_role(egui::accesskit::Role::MenuItem);
                        node.set_disabled();
                        node.set_description(why.clone());
                    });
                    resp.on_hover_text(why)
                }
            }
            .accessible_name(label.as_str());
            if resp.hovered() {
                hovered = Some(i);
            }
            if why.is_none() && (resp.hovered() || reached == Some(i)) {
                paint.rect_filled(row, 5.0, p2.accent_tint);
            }
            let ink = if why.is_none() { p2.text } else { p2.text_muted };
            let detail = ux::galley(&paint, key, types::CAPTION, p2.text_secondary, None);
            let dw = detail.size().x;
            paint.galley(pos2(row.right() - 10.0 - dw, row.center().y - detail.size().y / 2.0), detail, p2.text_secondary.into());
            ux::text_mid(&paint, row.left() + 10.0, row.center().y, &label, types::SMALL, ink, Some((row.width() - 28.0 - dw).max(0.0)));
            if why.is_none() && resp.clicked() {
                clicked = Some(i);
            }
        }
        (clicked, hovered)
    });
    if let Some(i) = hovered.filter(|i| live.contains(i)) {
        reached = Some(i);
    }
    let picked = clicked.or_else(|| enter.then_some(reached).flatten());
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| m.contains(pos)));
    shell.chat_panel.row_menu = (!outside && picked.is_none()).then_some(RowMenu { reached, ..menu.clone() });
    picked.map(|i| (menu.chat, if i == 0 { MenuPick::Open } else { MenuPick::Delete }))
}

pub(crate) fn dialog(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette) {
    let Some(ask) = shell.chat_panel.ask.clone() else { return };
    let window = ui.ctx().content_rect();
    let p = *p;
    let mut answer: Option<bool> = None;
    let title = tr("Delete this conversation?");
    let area = egui::Area::new(widgets::egui_id("workspace.chat.delete")).role(egui::accesskit::Role::Dialog).accessible_name(title.as_str());
    area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        let paint = ui.painter().clone();
        paint.rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, widgets::egui_id("workspace.chat.delete.veil"));
        let width = DIALOG_WIDTH.min(window.width() - 32.0).max(240.0);
        let inner = width - 40.0;
        let title = ux::galley(&paint, &title, types::DIALOG_TITLE, p.text, Some(inner));
        let mut lines = vec![ux::galley_rows(&paint, &ask.summary, types::SMALL, p.text, Some(inner), 3)];
        let mut said = vec![tr("It is removed from this project's conversation list.")];
        said.push(tr("It stays in the project's saved history: anyone with a copy of the project can still find it there."));
        if ask.running {
            said.push(tr("Its reply in progress stops first."));
        }
        lines.extend(said.iter().map(|l| ux::galley_rows(&paint, l, types::SMALL, p.text_secondary, Some(inner), 4)));
        let body: f32 = lines.iter().map(|g| g.size().y).sum::<f32>() + 6.0 * (lines.len().saturating_sub(1)) as f32;
        let height = 20.0 + title.size().y + 14.0 + body + 14.0 + 28.0 + 20.0;
        let dialog = Rect::from_center_size(window.center(), vec2(width, height));
        ux::shadow(&paint, dialog, 10.0, p.shadow);
        paint.rect_filled(dialog, 10.0, p.surface);
        paint.rect_stroke(dialog, 10.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
        widgets::catch(ui, dialog, widgets::egui_id("workspace.chat.delete.frame"));
        widgets::record_visible(ui, &mut shell.registry, "workspace.chat.delete", "dialog", dialog);
        let mut y = dialog.top() + 20.0;
        let th = title.size().y;
        paint.galley(pos2(dialog.left() + 20.0, y), title, p.text.into());
        y += th + 14.0;
        for (i, g) in lines.into_iter().enumerate() {
            let h = g.size().y;
            let ink = if i == 0 { p.text } else { p.text_secondary };
            paint.galley(pos2(dialog.left() + 20.0, y), g, ink.into());
            y += h + 6.0;
        }
        let top = dialog.bottom() - 20.0 - 28.0;
        let delete_w = ux::galley(&paint, &tr("Delete"), types::UI, p.text, None).size().x + 20.0;
        let delete_at = pos2(dialog.right() - 20.0 - delete_w.ceil(), top);
        let cancel_w = ux::galley(&paint, &tr("Cancel"), types::UI, p.text, None).size().x + 20.0;
        let cancel_at = pos2(delete_at.x - 8.0 - cancel_w.ceil(), top);
        let (_, cancel) = button(shell, ui, &p, "workspace.chat.delete.cancel", cancel_at, &tr("Cancel"), Look::Secondary, true, None);
        let (_, delete) = button(shell, ui, &p, "workspace.chat.delete.confirm", delete_at, &tr("Delete"), Look::DangerFill, true, None);
        if !ask.focused {
            cancel.request_focus();
        }
        if cancel.clicked() {
            answer = Some(false);
        } else if delete.clicked() {
            answer = Some(true);
        }
        if ui.input_mut(|i| crate::actions::take_alone(i, egui::Key::Escape)) {
            answer = Some(false);
        }
    });
    match answer {
        Some(true) => confirm(shell),
        Some(false) => cancel(shell),
        None => {
            if let Some(a) = shell.chat_panel.ask.as_mut() {
                a.focused = true;
            }
        }
    }
}

pub(crate) fn toast_up(shell: &Shell) -> bool {
    shell.project.as_ref().is_some_and(|o| shell.chats.deletions.iter().any(|d| d.toast && d.project == o.path))
}

pub(crate) fn toast(shell: &mut Shell, ui: &egui::Ui, p: &Palette, r: Rect) {
    let Some(project) = shell.project.as_ref().map(|o| o.path.clone()) else { return };
    let Some(title) = shell.chats.deletions.iter().rev().find(|d| d.toast && d.project == project).map(|d| d.title.clone()) else { return };
    let now = clock(shell).now;
    let paint = ui.painter().clone();
    let edge = 16.0;
    let minimap = crate::canvas::minimap_box(shell, r);
    let right = minimap.map_or(r.right() - edge, |m| m.left() - edge);
    let room = (right - r.left() - edge).max(0.0);
    let words = fmt(&tr("{title} deleted · still in the project's saved history"), &[("title", &title)]);
    let label = ux::galley(&paint, &tr("Undo"), types::SMALL_STRONG, p.border_hover, None);
    let undo_w = label.size().x;
    let text = ux::galley_rows(&paint, &words, types::SMALL, p.surface, Some((room - 14.0 - 24.0 - undo_w - 14.0).max(0.0)), 3);
    let width = (14.0 + text.size().x + 24.0 + undo_w + 14.0).min(room.max(0.0));
    let height = (text.size().y + 22.0).max(TOAST_HEIGHT);
    let bottom = r.bottom() - 76.0;
    let left = (r.center().x - width / 2.0).min(right - width).max(r.left() + edge);
    let m = Rect::from_min_size(pos2(left, bottom - height), vec2(width, height));
    let p2 = *p;
    let over = ux::floating(ui, widgets::egui_id("workspace.chat.toast.layer"), m, |ui| {
        let paint = ui.painter().clone();
        ux::shadow(&paint, m, 8.0, p2.shadow);
        paint.rect_filled(m, 8.0, p2.text);
        widgets::record_visible(ui, &mut shell.registry, "workspace.chat.toast", "toast", m);
        let th = text.size().y;
        paint.galley(pos2(m.left() + 14.0, m.center().y - th / 2.0), text, p2.surface.into());
        let b = Rect::from_min_size(pos2(m.right() - 14.0 - undo_w - 6.0, m.center().y - 12.0), vec2(undo_w + 12.0, 24.0));
        let resp = control(shell, ui, "workspace.chat.toast.undo", "button", b, true);
        let _ = resp.clone().accessible_name(tr("Undo"));
        let uh = label.size().y;
        paint.galley(pos2(b.left() + 6.0, b.center().y - uh / 2.0), label, p2.border_hover.into());
        focus_ring(&paint, &p2, b, 6.0, &resp);
        let held = resp.has_focus() || ui.rect_contains_pointer(m);
        (resp.clicked(), held)
    });
    let (clicked, held) = over;
    if clicked {
        undo(shell);
        return;
    }
    if held && let Some(d) = shell.chats.deletions.iter_mut().rev().find(|d| d.toast && d.project == project) {
        d.until = Some(now.saturating_add(TOAST_SECONDS));
    }
}
