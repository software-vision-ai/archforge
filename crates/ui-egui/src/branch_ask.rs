use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

use egui::{Key, Rect, Stroke, StrokeKind, pos2, vec2};

use crate::close_ask::Ask;
use crate::i18n::{fmt, tr, trn};
use crate::settings::{Look, button, control};
use crate::ux::{self, Palette, icons, types};
use crate::{BranchCounts, BranchEntry, BranchRefused, ProjectHost, Shell, whole, widgets};

const MOST: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Naming {
    pub(crate) text: String,
    edited: bool,
    refused: Option<String>,
    waiting: bool,
    after_save: Option<String>,
    focused: bool,
    renaming: Option<String>,
    unsettled: Option<(String, String)>,
    deleting: Option<Doomed>,
    start: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Doomed {
    name: String,
    shown: String,
    counts: Option<Result<BranchCounts, String>>,
}

pub(crate) type Counting = Receiver<Result<BranchCounts, String>>;

pub(crate) struct Making {
    about: (PathBuf, u64),
    name: String,
    renaming: Option<String>,
    deleting: bool,
    answer: Receiver<Result<(), BranchRefused>>,
}

pub(crate) fn offered(shell: &Shell) -> bool {
    let host = shell.services.projects.as_ref().zip(shell.project.as_ref());
    shell.versions.making.is_none() && !shell.is_held() && host.is_some_and(|(h, o)| h.current_branch(&o.path).is_some())
}

pub(crate) fn open(shell: &mut Shell) {
    ask(shell, Naming::default());
}

pub(crate) fn open_at(shell: &mut Shell, commit: String, named: String) {
    ask(shell, Naming { start: Some((commit, named)), ..Naming::default() });
}

pub(crate) fn offered_at(shell: &Shell, commit: &str) -> bool {
    offered(shell) && !shell.versions.unavailable.contains_key(commit)
}

pub(crate) fn open_rename(shell: &mut Shell, b: &BranchEntry) {
    ask(shell, Naming { text: b.shown.clone(), renaming: Some(b.name.clone()), ..Naming::default() });
}

pub(crate) fn open_delete(shell: &mut Shell, b: &BranchEntry) {
    let doomed = Doomed { name: b.name.clone(), shown: b.shown.clone(), counts: None };
    if let (Some(path), Some(host)) = (ask(shell, Naming { deleting: Some(doomed), ..Naming::default() }), shell.services.projects.clone()) {
        shell.versions.counting = Some(host.branch_counts(&path, &b.name));
    }
}

fn ask(shell: &mut Shell, naming: Naming) -> Option<PathBuf> {
    let path = shell.project.as_ref().filter(|_| offered(shell)).map(|o| o.path.clone())?;
    shell.ask = Some(Ask::Branch { path: path.clone(), generation: shell.session_generation(), naming });
    Some(path)
}

fn checked(
    host: &dyn ProjectHost,
    listed: &[BranchEntry],
    (renaming, unsettled): (Option<&String>, Option<&(String, String)>),
    text: &str,
) -> Result<String, String> {
    let name = host.branch_name(text)?;
    if let Some((_, shown)) = unsettled.filter(|(to, _)| *to != name) {
        return Err(pending(shown));
    }
    let mine = renaming == Some(&name) || unsettled.is_some();
    if !mine && listed.iter().any(|b| b.name.eq_ignore_ascii_case(&name)) {
        return Err(words(&BranchRefused::Taken, None));
    }
    Ok(name)
}

fn pending(shown: &str) -> String {
    fmt(&tr("Archforge could not tell whether the branch was renamed to {name}. Rename it to {name} again to find out."), &[("name", shown)])
}

fn words(refused: &BranchRefused, renaming: Option<&str>) -> String {
    match (refused, renaming.is_some()) {
        (BranchRefused::Taken, _) => tr("That name is already in use."),
        (BranchRefused::NotCleanedUp, _) => tr("The last new branch is not cleaned up yet. Opening the project again does that."),
        (BranchRefused::InUse, _) => tr("Another program is using this branch. Close that program, then try again."),
        (BranchRefused::Moved, false) => tr("The project changed before the branch was made, so none was made."),
        (BranchRefused::Moved, true) => tr("The project changed before the branch was renamed, so its name stayed."),
        (BranchRefused::Unclear(_), false) => tr("Archforge could not tell whether the branch was made. Look at Branches before trying again."),
        (BranchRefused::Unclear(_), true) => pending(renaming.unwrap_or_default()),
        (BranchRefused::Failed(why), false) => fmt(&tr("Couldn't make the branch: {why}"), &[("why", why)]),
        (BranchRefused::Failed(why), true) => fmt(&tr("Couldn't rename the branch: {why}"), &[("why", why)]),
    }
}

fn undeleted(refused: &BranchRefused) -> String {
    match refused {
        BranchRefused::Moved => tr("The project changed before the branch was deleted, so it stays."),
        BranchRefused::InUse => tr("Another program is using this branch. Close that program, then try again."),
        BranchRefused::Unclear(_) => tr("Archforge could not tell whether the branch was deleted. Delete it again to find out."),
        other => fmt(&tr("The branch stays: {why}"), &[("why", &other.to_string())]),
    }
}

fn counted(shell: &mut Shell, ctx: &egui::Context) {
    let Some(read) = shell.versions.counting.as_ref() else { return };
    let counts = match read.try_recv() {
        Ok(counts) => counts,
        Err(TryRecvError::Empty) => return ctx.request_repaint_after(std::time::Duration::from_millis(100)),
        Err(TryRecvError::Disconnected) => Err(tr("the host stopped without an answer")),
    };
    shell.versions.counting = None;
    ctx.request_repaint();
    if let Some(Ask::Branch { naming: Naming { deleting: Some(doomed), .. }, .. }) = shell.ask.as_mut() {
        doomed.counts = Some(counts);
    }
}

pub(crate) fn frame(shell: &mut Shell, ctx: &egui::Context) {
    counted(shell, ctx);
    let Some(making) = shell.versions.making.as_ref() else { return };
    let answer = match making.answer.try_recv() {
        Ok(answer) => answer,
        Err(TryRecvError::Empty) => return ctx.request_repaint_after(std::time::Duration::from_millis(100)),
        Err(TryRecvError::Disconnected) => Err(BranchRefused::Unclear("the host stopped without an answer".into())),
    };
    let Some(Making { about, name, renaming, deleting, .. }) = shell.versions.making.take() else { return };
    ctx.request_repaint();
    shell.versions.branches_asked = false;
    if (deleting || renaming.is_some()) && matches!(answer, Ok(()) | Err(BranchRefused::Unclear(_))) {
        shell.forget_ways_back(&about.0);
    }
    let shown = shell.project.as_ref().map(|o| (o.path.clone(), shell.session_generation()));
    let up = matches!(&shell.ask, Some(Ask::Branch { path, generation, .. }) if (path, *generation) == (&about.0, about.1));
    if !up || shown.as_ref() != Some(&about) {
        return;
    }
    match answer {
        Ok(()) if deleting => shell.ask = None,
        Ok(()) => {
            shell.ask = None;
            if let Some(from) = renaming {
                return shell.branch_renamed(&about.0, &from, &name);
            }
            if let Err(why) = crate::switch_ask::to_new_branch(shell, name) {
                let words = crate::version_chip::refused_words(shell, why);
                shell.canvas.say_refused_step(words);
            }
        }
        Err(refused) => {
            shell.failures += 1;
            if let Some(Ask::Branch { naming, .. }) = shell.ask.as_mut() {
                if matches!(refused, BranchRefused::Unclear(_)) && renaming.is_some() {
                    let shown = shell.services.projects.as_ref().map_or_else(|| name.clone(), |h| h.branch_shown(&name));
                    naming.unsettled.get_or_insert((name, shown));
                }
                let to = renaming.as_ref().map(|_| naming.unsettled.as_ref().map_or("", |u| u.1.as_str()));
                let said = if deleting { undeleted(&refused) } else { words(&refused, to) };
                (naming.refused, naming.waiting, naming.focused) = (Some(said), false, false);
            }
        }
    }
}

pub(crate) fn create_after_save(shell: &mut Shell) {
    let (saving, session) = (shell.is_saving(), shell.session_generation());
    let Some(Ask::Branch { generation, naming, .. }) = shell.ask.as_mut().filter(|_| !saving) else { return };
    let Some(name) = naming.after_save.take().filter(|_| *generation == session) else { return };
    naming.waiting = false;
    if let Some(host) = shell.services.projects.clone() {
        create(shell, host.as_ref(), name);
    }
}

fn create(shell: &mut Shell, host: &dyn ProjectHost, name: String) {
    let Some(Ask::Branch { path, naming, .. }) = shell.ask.as_ref() else { return };
    let (renaming, deleting, start) = (naming.renaming.clone(), naming.deleting.is_some(), naming.start.clone());
    let in_use = renaming.as_ref().is_none_or(|from| host.current_branch(path).is_some_and(|now| from.eq_ignore_ascii_case(&now)));
    if deleting {
        let path = path.clone();
        let answer = crate::chat_delete::delete_branch(shell, &path, &name);
        return made(shell, name, None, answer);
    }
    if shell.viewing.is_none() && in_use {
        crate::skill_tab::sync(shell, 0.0, true, None);
        if crate::panels::commit_description(shell) || !crate::skill_tab::unkept(&shell.canvas).is_empty() {
            let why = crate::version_chip::refused_words(shell, crate::hold::HoldRefused::Description);
            if let Some(Ask::Branch { naming, .. }) = shell.ask.as_mut() {
                naming.refused = why;
            }
            return;
        }
        shell.write_changes();
    }
    let mut saved = None;
    if renaming.is_none() && start.is_none() {
        if shell.is_saving() {
            if let Some(Ask::Branch { naming, .. }) = shell.ask.as_mut() {
                (naming.waiting, naming.after_save) = (true, Some(name));
            }
            return;
        }
        saved = shell.hand_over_again();
    }
    let Some(Ask::Branch { path, .. }) = shell.ask.as_ref() else { return };
    let answer = match (&renaming, saved) {
        (Some(from), _) => host.rename_branch(path, from, &name),
        (None, Some(model)) => host.create_branch_from_saved(path, &name, model, shell.notations),
        (None, None) => host.create_branch(path, &name, start.as_ref().map(|s| s.0.as_str())),
    };
    made(shell, name, renaming, answer);
}

fn made(shell: &mut Shell, name: String, renaming: Option<String>, answer: Receiver<Result<(), BranchRefused>>) {
    let Some(Ask::Branch { path, generation, naming }) = shell.ask.as_mut() else { return };
    let deleting = naming.deleting.is_some();
    shell.versions.making = Some(Making { about: (path.clone(), *generation), name, renaming, deleting, answer });
    (naming.waiting, naming.refused) = (true, None);
}

pub(crate) fn show(shell: &mut Shell, ui: &mut egui::Ui, mut naming: Naming) {
    let (Some(host), Some(path)) = (shell.services.projects.clone(), shell.project.as_ref().map(|o| o.path.clone())) else {
        shell.ask = None;
        return;
    };
    let p = *ux::palette(ui.visuals().dark_mode);
    let window = ui.ctx().content_rect();
    let from = host.current_branch(&path).map(|b| host.branch_shown(&b)).unwrap_or_default();
    let listed = shell.versions.branches.clone().unwrap_or_default();
    let before = naming.text.clone();
    let mut asked = None;
    let mut close = false;
    let title = title(&naming);
    let area = egui::Area::new(widgets::egui_id("branch-ask")).role(egui::accesskit::Role::Dialog).accessible_name(title.as_str());
    area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        ui.painter().rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, widgets::egui_id("branch-ask.veil"));
        let (renaming, unsettled) = (naming.renaming.clone(), naming.unsettled.clone());
        let name = |text: &str| checked(host.as_ref(), &listed, (renaming.as_ref(), unsettled.as_ref()), text);
        (asked, close) = match naming.deleting.clone() {
            Some(doomed) => doomed_card(shell, ui, &p, (window, &title), &naming, &doomed),
            None => card(shell, ui, &p, (window, &title, &from), &mut naming, name),
        };
        close |= !naming.waiting && ui.input_mut(|i| crate::actions::take_alone(i, Key::Escape));
    });
    if naming.text != before {
        (naming.edited, naming.refused) = (true, None);
    }
    if let Some(Ask::Branch { naming: kept, .. }) = shell.ask.as_mut() {
        *kept = naming;
    }
    if close {
        shell.ask = None;
    } else if let Some(name) = asked {
        create(shell, host.as_ref(), name);
    }
}

fn title(n: &Naming) -> String {
    match (&n.deleting, &n.renaming, &n.start) {
        (Some(d), ..) if n.refused.is_some() => fmt(&tr("Couldn't delete {branch}"), &[("branch", &d.shown)]),
        (Some(d), ..) => fmt(&tr("Delete {branch}?"), &[("branch", &d.shown)]),
        (None, Some(_), _) => tr("Rename branch"),
        (None, None, Some(_)) => tr("Start a branch here"),
        (None, None, None) => tr("New branch"),
    }
}

fn card(
    shell: &mut Shell,
    ui: &mut egui::Ui,
    p: &Palette,
    (window, title, from): (Rect, &str, &str),
    n: &mut Naming,
    name: impl Fn(&str) -> Result<String, String>,
) -> (Option<String>, bool) {
    let paint = ui.painter().clone();
    let width = 480.0_f32.min(window.width() - 32.0).max(240.0);
    let inner = width - 40.0;
    let start = match &n.start {
        Some((_, named)) => fmt(&starts_at(shell), &[("version", named), ("branch", from)]),
        None if shell.changed_outside() => {
            fmt(&tr("It starts from your work here in Archforge. {branch} stays as it was changed outside Archforge."), &[("branch", from)])
        }
        None if shell.shown_unsaved() => {
            fmt(&tr("It starts from current work on {branch}. Your unsaved changes come along, and {branch} keeps them too."), &[("branch", from)])
        }
        None => fmt(&tr("It starts from current work on {branch}."), &[("branch", from)]),
    };
    let what = tr("A branch keeps its own versions, unsaved work and conversations.");
    let (what, act, act_id) = match &n.renaming {
        Some(_) => (tr("The conversations and versions on this branch are not affected."), tr("Rename"), "branch-ask.rename"),
        None => (what, tr("Create"), "branch-ask.create"),
    };
    let mut lines = vec![(ux::galley_rows(&paint, &what, types::SMALL, p.text_secondary, Some(inner), 3), p.text_secondary, 14.0)];
    if n.renaming.is_none() {
        lines[0].2 = 8.0;
        lines.push((ux::galley_rows(&paint, &start, types::SMALL, p.text, Some(inner), 4), p.text, 14.0));
    }
    let checked = name(&n.text);
    let problem = n.refused.clone().or_else(|| checked.clone().err().filter(|_| n.edited));
    let (said, ink) = problem.map_or_else(|| (fmt(&tr("At most {n} characters."), &[("n", "60")]), p.text_muted), |why| (why, p.danger));
    let hint = ux::galley_rows(&paint, &said, types::CAPTION, ink, Some(inner), usize::MAX);
    let around = 46.0 + lines.iter().map(|(g, _, gap)| g.size().y + gap).sum::<f32>() + 49.0 + 16.0 + 28.0 + 20.0;
    let hint_height = hint.size().y.min((window.height() - 32.0 - around).max(3.0 * types::CAPTION.line));
    let height = around + hint_height;
    let frame = Rect::from_center_size(window.center(), vec2(width, height));
    ux::shadow(&paint, frame, 10.0, p.shadow);
    paint.rect_filled(frame, 10.0, p.surface);
    paint.rect_stroke(frame, 10.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
    widgets::record_visible(ui, &mut shell.registry, "branch-ask", "dialog", frame);
    let left = frame.left() + 20.0;
    ux::text(&paint, pos2(left, frame.top() + 20.0), title, types::DIALOG_TITLE, p.text, Some(inner));
    let mut y = frame.top() + 46.0;
    for (g, ink, gap) in lines {
        let h = g.size().y;
        paint.galley(pos2(left, y), g, ink.into());
        y += h + gap;
    }
    let field = "branch-ask.name";
    if !n.focused && !n.edited {
        widgets::forget_typing(ui.ctx(), widgets::egui_id(field));
    }
    let enter = crate::panels::text_field(shell, ui, p, pos2(left, y), inner, field, &tr("Name"), &mut n.text, MOST, false, false);
    if !n.focused {
        ui.memory_mut(|m| m.request_focus(widgets::egui_id(field)));
    }
    n.focused = !enter;
    y += 49.0;
    let at = Rect::from_min_size(pos2(left, y), vec2(inner.min(hint.size().x), hint_height));
    let _ = control(shell, ui, "branch-ask.hint", "status", at, false).accessible_name(said.as_str());
    if whole::scrolls(hint.size().y, hint_height) {
        whole::scrolled(ui, at.with_max_x(left + inner), (at.min, hint, ink), ("branch-ask", shell.failures, &said), true);
    } else {
        whole::selectable(ui, (at.min, hint, ink), "branch-ask");
    }
    let live = (!n.waiting).then(|| name(&n.text).ok()).flatten().filter(|to| n.renaming.as_ref() != Some(to));
    let top = frame.bottom() - 48.0;
    let width_of = |text: &str| (ux::galley(&paint, text, types::UI, p.text, None).size().x + 20.0).ceil();
    let at = pos2(frame.right() - 20.0 - width_of(&act), top);
    let (_, create) = button(shell, ui, p, act_id, at, &act, Look::Primary, live.is_some(), None);
    let at = pos2(at.x - 8.0 - width_of(&tr("Cancel")), top);
    let (_, cancel) = button(shell, ui, p, "branch-ask.cancel", at, &tr("Cancel"), Look::Secondary, !n.waiting, None);
    (live.filter(|_| create.clicked() || enter), cancel.clicked())
}

fn starts_at(shell: &Shell) -> String {
    let at = tr("It starts from the version of {version}.");
    if shell.viewing.is_some() {
        format!("{at} {}", tr("Viewing ends on the new branch."))
    } else if shell.shown_unsaved() && !shell.changed_outside() {
        format!("{at} {}", tr("Your unsaved changes stay on {branch}."))
    } else {
        at
    }
}

fn goes_with(d: &Doomed) -> String {
    match &d.counts {
        None => tr("Counting what goes with it…"),
        Some(Err(why)) => fmt(&tr("What goes with it couldn't be read: {why}"), &[("why", why)]),
        Some(Ok(c)) => {
            let versions = trn("{n} version only on this branch", "{n} versions only on this branch", c.versions_only_here);
            let chats = trn("{n} conversation", "{n} conversations", c.conversations);
            let line = if c.unsaved { tr("{versions} · {conversations} · unsaved changes") } else { tr("{versions} · {conversations}") };
            fmt(&line, &[("versions", &versions), ("conversations", &chats)])
        }
    }
}

fn doomed_card(shell: &mut Shell, ui: &egui::Ui, p: &Palette, (window, title): (Rect, &str), n: &Naming, d: &Doomed) -> (Option<String>, bool) {
    let paint = ui.painter().clone();
    let width = 480.0_f32.min(window.width() - 32.0).max(240.0);
    let inner = width - 40.0;
    let ink = if n.refused.is_some() { p.danger } else { p.text };
    let counts = goes_with(d);
    let remains = tr("Its contents may remain in the project folder's storage, as a deleted conversation does in the project's saved history.");
    let stays = format!("{} {remains}", tr("It leaves the project's list."));
    let small = |words: &str, ink, wrap: f32| ux::galley_rows(&paint, words, types::SMALL, ink, Some(wrap), 6);
    let lines = [
        (small(&tr("Goes with the branch:"), p.text_secondary, inner), p.text_secondary, 10.0),
        (small(&counts, p.text, inner), p.text, 12.0),
        (small(&stays, p.text_secondary, inner), p.text_secondary, 12.0),
    ];
    let notice = n.refused.clone().unwrap_or_else(|| tr("There is no Undo for deleting a branch."));
    let warn = small(&notice, p.danger, inner - 44.0);
    let tint = warn.size().y + 20.0;
    let height = 46.0 + lines.iter().map(|(g, _, gap)| g.size().y + gap).sum::<f32>() + tint + 16.0 + 28.0 + 20.0;
    let frame = Rect::from_center_size(window.center(), vec2(width, height));
    ux::shadow(&paint, frame, 10.0, p.shadow);
    paint.rect_filled(frame, 10.0, p.surface);
    paint.rect_stroke(frame, 10.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
    widgets::record_visible(ui, &mut shell.registry, "branch-ask", "dialog", frame);
    let left = frame.left() + 20.0;
    ux::text(&paint, pos2(left, frame.top() + 20.0), title, types::DIALOG_TITLE, ink, Some(inner));
    let mut y = frame.top() + 46.0;
    for (i, (g, ink, gap)) in lines.into_iter().enumerate() {
        let at = Rect::from_min_size(pos2(left, y), g.size());
        if i == 1 {
            let _ = control(shell, ui, "branch-ask.counts", "status", at, false).accessible_name(counts.as_str());
        }
        paint.galley(at.min, g, ink.into());
        y = at.bottom() + gap;
    }
    let block = Rect::from_min_size(pos2(left, y), vec2(inner, tint));
    paint.rect_filled(block, 8.0, p.danger_tint);
    ux::icon_in(&paint, Rect::from_center_size(pos2(left + 20.0, y + 18.0), vec2(14.0, 14.0)), &icons::WARNING, p.danger);
    let _ = control(shell, ui, "branch-ask.notice", "status", block, false).accessible_name(notice.as_str());
    paint.galley(pos2(left + 34.0, y + 10.0), warn, p.danger.into());
    let top = frame.bottom() - 48.0;
    let width_of = |text: &str| (ux::galley(&paint, text, types::UI, p.text, None).size().x + 20.0).ceil();
    let act = tr("Delete branch");
    let at = pos2(frame.right() - 20.0 - width_of(&act), top);
    let live = !n.waiting && d.counts.is_some();
    let (_, delete) = button(shell, ui, p, "branch-ask.delete", at, &act, Look::DangerFill, live, None);
    let at = pos2(at.x - 8.0 - width_of(&tr("Cancel")), top);
    let (_, cancel) = button(shell, ui, p, "branch-ask.cancel", at, &tr("Cancel"), Look::Secondary, !n.waiting, None);
    ((live && delete.clicked()).then(|| d.name.clone()), cancel.clicked())
}
