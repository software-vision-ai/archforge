use std::cell::Cell;
use std::collections::BTreeSet;
use std::sync::Arc;

use archforge_mof::{Obj, Store, Uuid, Value};
use egui::{Rect, Sense, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::json;

pub use archforge_shell_api::explorer::{Delete, HandsTo, fresh_name};
pub use archforge_shell_api::notation_ui::Row;
pub(crate) use archforge_shell_api::notation_ui::Tree;

use crate::home::control;
use crate::home_search::Typed;
use crate::i18n::{fmt, tr, trn};
use crate::notation_ui::{Added, EndedText, NotationUi, Offer};
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

const FILTER: &str = "workspace.explorer.filter";
const FIRST_ROW: f32 = 119.0;
const ROW: f32 = 34.0;
const ROW_HEIGHT: f32 = 32.0;
const INDENT: f32 = 13.0;
const MAX_ROWS: usize = 2000;

#[derive(Debug, Clone, PartialEq)]
struct Asked {
    question: Delete,
    since: u64,
    last: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    pub expanded: BTreeSet<Uuid>,
    pub revealed: Option<Uuid>,
    pub filter: String,
    pub rename: Option<Rename>,
    pub menu: Option<Menu>,
    pub delete: Option<Delete>,
    asked: Option<Asked>,
    pub focused: bool,
    pub(crate) used_last: bool,
    taken_off_diagram: BTreeSet<Uuid>,
    pub(crate) pressed: widgets::HeldPress,
    pub notice: Option<String>,
    pub(crate) drawn: bool,
    pub dragging: Option<Uuid>,
    pub dropped: Option<(Uuid, egui::Pos2)>,
    pub scroll: TreeScroll,
    listed: Option<Arc<Listed>>,
    row_known: Cell<Option<(At, Obj, bool)>>,
}

type At = ((usize, usize), archforge_engine::Revision, u64, &'static str);

#[derive(Debug, PartialEq)]
struct Listed {
    at: At,
    expanded: BTreeSet<Uuid>,
    filter: String,
    rows: Vec<Row>,
    folds: Vec<Uuid>,
    all_open: bool,
}

impl State {
    pub(crate) fn takers(&self) -> (bool, Option<Uuid>) {
        (self.menu.is_some(), self.rename.as_ref().map(|name| name.target))
    }

    pub fn adding(&self) -> bool {
        self.menu.as_ref().is_some_and(|menu| menu.of == MenuOf::Add)
    }

    pub fn row_menu(&self) -> Option<Uuid> {
        match self.menu.as_ref()?.of {
            MenuOf::Row { target, .. } => Some(target),
            MenuOf::Add => None,
        }
    }
}

fn at(uis: &[&'static dyn NotationUi], s: &archforge_notations::Session) -> At {
    ((uis.as_ptr().addr(), uis.len()), s.token(), s.doc().changes(), crate::i18n::language())
}

fn listed(shell: &mut Shell) -> Option<Arc<Listed>> {
    let s = shell.session.as_ref()?;
    let (state, uis) = (&shell.explorer, shell.notation_uis);
    let at = at(uis, s);
    if let Some(kept) = state.listed.as_ref().filter(|l| l.at == at && l.expanded == state.expanded && l.filter == state.filter) {
        return Some(Arc::clone(kept));
    }
    let store = s.doc();
    let folds = foldable(uis, store);
    let all_open = !folds.is_empty() && folds.iter().all(|id| state.expanded.contains(id));
    let (expanded, filter) = (state.expanded.clone(), state.filter.clone());
    let listed = Arc::new(Listed { at, expanded, filter, rows: rows(uis, store, state), folds, all_open });
    shell.explorer.listed = Some(Arc::clone(&listed));
    Some(listed)
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TreeScroll {
    pub offset: f32,
    view: f32,
    pub followed: Option<Uuid>,
    pub held: Option<egui::Id>,
}

fn tree_view(tree: Rect, first: f32, pitch: f32) -> f32 {
    (tree.bottom() - first - 8.0).max(pitch)
}

fn into_view(state: &mut TreeScroll, i: usize, pitch: f32, view: f32) {
    let top = i as f32 * pitch;
    if top < state.offset {
        state.offset = top;
    } else if top + pitch > state.offset + view {
        state.offset = top + pitch - view;
    }
}

fn paged(ui: &egui::Ui, at: usize, rows: usize, pitch: f32, view: f32) -> Option<usize> {
    let top = |i: usize| i as f32 * pitch;
    let (mut to, events) = (top(at), ui.input(|i| i.events.len()));
    crate::version_details::page_keys(ui, &mut to, (view - pitch).max(pitch));
    if ui.input(|i| i.events.len()) == events {
        None
    } else if to > top(at) {
        (0..rows).rposition(|i| top(i) <= to)
    } else if to < top(at) {
        (0..rows).position(|i| top(i) >= to)
    } else {
        Some(at)
    }
}

fn first_or_last(ui: &egui::Ui, rows: usize) -> Option<usize> {
    let last = rows.checked_sub(1)?;
    let mut to = 1.0;
    crate::version_details::page_keys(ui, &mut to, 1.0);
    (to != 1.0).then_some(if to == f32::MAX { last } else { 0 })
}

pub(crate) fn follow_keys(ui: &egui::Ui, rows: usize, ids: impl Fn(usize) -> Vec<egui::Id>, place: (Rect, f32, f32), state: &mut TreeScroll) {
    let ((tree, first, pitch), mut now) = (place, ui.memory(|m| m.focused()));
    let view = tree_view(tree, first, pitch);
    let holding = |within: std::ops::Range<usize>| {
        let now = now?;
        within.into_iter().find_map(|i| ids(i).iter().position(|id| *id == now).map(|part| (i, part == 0)))
    };
    let drawn = ((state.offset / pitch).floor() as usize).saturating_sub(3)..(((state.offset + view) / pitch).ceil() as usize + 3).min(rows);
    let held = holding(drawn).or_else(|| if now == state.held { None } else { holding(0..rows) });
    let to = held.filter(|(_, row)| *row).and_then(|(at, _)| paged(ui, at, rows, pitch, view));
    if let Some(to) = to {
        let id = ids(to)[0];
        ui.memory_mut(|m| m.request_focus(id));
        now = Some(id);
    }
    let moved = now != std::mem::replace(&mut state.held, now);
    if let Some(i) = to.or(held.map(|(i, _)| i).filter(|_| moved)) {
        into_view(state, i, pitch, view);
    }
}

pub(crate) fn keys_moved(ui: &egui::Ui, state: &TreeScroll) {
    if ui.memory(|m| m.focused()) != state.held {
        ui.ctx().request_repaint();
    }
}

pub(crate) fn scroll_tree(
    ui: &egui::Ui,
    p: &Palette,
    tree: Rect,
    first: f32,
    rows: usize,
    pitch: f32,
    tail: f32,
    wheel: bool,
    follow: Option<(usize, Uuid)>,
    state: &mut TreeScroll,
) -> f32 {
    let view = tree_view(tree, first, pitch);
    let was = std::mem::replace(&mut state.view, view);
    let content = rows as f32 * pitch + tail;
    let room = (content - view).max(0.0);
    if wheel && ui.rect_contains_pointer(tree) {
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        state.offset -= dy;
    }
    match follow {
        Some((i, id)) if state.followed != Some(id) => {
            state.followed = Some(id);
            into_view(state, i, pitch, view);
        }
        Some((i, _)) if view < was && i as f32 * pitch < state.offset + was && (i + 1) as f32 * pitch > state.offset => {
            into_view(state, i, pitch, view);
        }
        Some(_) => {}
        None => state.followed = None,
    }
    state.offset = state.offset.clamp(0.0, room);
    if room > 0.0 {
        let track = Rect::from_min_max(pos2(tree.right() - 6.0, first - 6.0), pos2(tree.right() - 2.0, tree.bottom() - 6.0));
        let h = (track.height() * view / content).max(24.0).min(track.height());
        let thumb = Rect::from_min_size(pos2(track.left(), track.top() + state.offset / room * (track.height() - h)), vec2(4.0, h));
        ui.painter().rect_filled(thumb, 2.0, p.scroll_thumb);
    }
    state.offset
}

#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    of: MenuOf,
    list: bool,
    mark: Mark,
    fresh: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuOf {
    Add,
    Row { target: Uuid, at: egui::Pos2 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Mark {
    Nowhere,
    First,
    On(String),
}

impl Menu {
    pub(crate) fn new(of: MenuOf, by_keys: bool) -> Self {
        Self { of, list: false, mark: if by_keys { Mark::First } else { Mark::Nowhere }, fresh: true }
    }

    fn marks(&self, id: &str) -> bool {
        matches!(&self.mark, Mark::On(on) if on == id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rename {
    pub target: Uuid,
    was: String,
    pub text: String,
    pub fresh: bool,
    pub refused: Option<String>,
    pub opened: bool,
    pub focus: bool,
}

impl Rename {
    fn new(target: Uuid, text: String, fresh: bool) -> Self {
        Self { target, was: text.clone(), text, fresh, refused: None, opened: true, focus: true }
    }

    pub(crate) fn fresh(target: Uuid, text: String) -> Self {
        Self::new(target, text, true)
    }
}

fn uuid_of(store: &Store, obj: Obj) -> Option<Uuid> {
    store.uuid(obj).ok()
}

fn name_of(store: &Store, obj: Obj) -> String {
    archforge_core::name_of(store, obj)
}

fn rename_of(shell: &Shell, row: &Row) -> Rename {
    let name = shell.session.as_ref().map(|s| name_of(s.doc(), row.obj)).unwrap_or_default();
    Rename::new(row.id, name, false)
}

fn tops(uis: &[&'static dyn NotationUi], store: &Store) -> Vec<(Obj, &'static dyn NotationUi)> {
    let Some(model) = archforge_core::skills::model_of(store) else { return Vec::new() };
    children_of(store, model, archforge_core::model::MEMBER)
        .into_iter()
        .filter_map(|m| uis.iter().copied().find(|u| u.is_top(store, m)).map(|u| (m, u)))
        .collect()
}

fn children_of(store: &Store, obj: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(obj, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|o| store.is_alive(*o)).collect()
}

pub(crate) fn rows(uis: &[&'static dyn NotationUi], store: &Store, state: &State) -> Vec<Row> {
    let t = Tree::new(store, &state.filter, &state.expanded);
    let mut out = Vec::new();
    for (top, ui) in tops(uis, store) {
        out.extend(ui.tree(store, top, &t));
        if out.len() >= MAX_ROWS {
            out.truncate(MAX_ROWS);
            break;
        }
    }
    out
}

fn offers(uis: &[&'static dyn NotationUi], store: &Store, selection: Option<Obj>) -> Vec<(&'static dyn NotationUi, Offer)> {
    match selection.and_then(|o| crate::notation_ui::of(uis, store, o)) {
        Some(ui) => ui.offers(store, selection).into_iter().map(|o| (ui, o)).collect(),
        None => uis.iter().flat_map(|ui| ui.offers(store, None).into_iter().map(move |o| (*ui, o))).collect(),
    }
}

fn addable(shell: &Shell) -> Vec<Offer> {
    let Some(session) = shell.session.as_ref() else { return Vec::new() };
    offers(shell.notation_uis, session.doc(), selected(shell)).into_iter().map(|(_, offer)| offer).collect()
}

pub(crate) fn run(shell: &mut Shell, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    crate::panels::run(shell, id, params)
}

fn selected(shell: &Shell) -> Option<Obj> {
    shell.session.as_ref().and_then(|s| s.view().selection.first().copied())
}

fn row_selected(shell: &Shell) -> Option<Uuid> {
    let listed = shell.explorer.listed.as_ref().filter(|_| shell.explorer.drawn)?;
    let session = shell.session.as_ref()?;
    let [one] = session.view().selection.as_slice() else { return None };
    let listed = |id: &Uuid| listed.rows.iter().any(|row| row.id == *id);
    uuid_of(session.doc(), *one).filter(|id| listed(id) || folded_away(shell, session, *one))
}

fn folded_away(shell: &Shell, session: &archforge_notations::Session, o: Obj) -> bool {
    let (state, uis, store) = (&shell.explorer, shell.notation_uis, session.doc());
    let subject = archforge_core::skills::subject_of(store, o);
    let row = subject.unwrap_or(o);
    let above = crate::notation_ui::of(uis, store, row).map(|ui| ui.parents(store, row)).unwrap_or_default();
    let closed = |p: Obj| uuid_of(store, p).is_some_and(|id| !state.expanded.contains(&id));
    Typed::trimmed(&state.filter).is_empty() && above.into_iter().chain(subject).any(closed) && has_row(shell, session, row)
}

fn has_row(shell: &Shell, session: &archforge_notations::Session, o: Obj) -> bool {
    let (known, uis) = (&shell.explorer.row_known, shell.notation_uis);
    let at = at(uis, session);
    if let Some((.., has)) = known.get().filter(|(then, of, _)| (*then, *of) == (at, o)) {
        return has;
    }
    let has = way_to(uis, session.doc(), o).is_some();
    known.set(Some((at, o, has)));
    has
}

pub(crate) fn has_keys(shell: &Shell) -> bool {
    shell.explorer.menu.is_some() || ((shell.explorer.focused || !claimed(shell)) && row_selected(shell).is_some())
}

fn claimed(shell: &Shell) -> bool {
    let clicked = shell.canvas.focused && !shell.explorer.used_last;
    clicked || left_its_diagram(shell) || crate::canvas::shows_selected(shell) || crate::editing::waits_on_the_diagram(shell)
}

pub(crate) fn chosen_in(shell: &mut Shell) {
    shell.explorer.used_last = true;
    shell.explorer.focused |= !crate::editing::waits_on_the_diagram(shell);
}

fn selected_ids(shell: &Shell) -> BTreeSet<Uuid> {
    let session = shell.session.as_ref();
    session.map_or_else(BTreeSet::new, |s| s.view().selection.iter().filter_map(|o| uuid_of(s.doc(), *o)).collect())
}

fn left_its_diagram(shell: &Shell) -> bool {
    let selected = selected_ids(shell);
    !selected.is_empty() && selected.is_subset(&shell.explorer.taken_off_diagram)
}

pub(crate) fn leaves_its_diagram(shell: &mut Shell) {
    shell.explorer.taken_off_diagram = selected_ids(shell);
    shell.explorer.focused = false;
}

pub(crate) fn begin_frame(shell: &mut Shell) {
    let focused = shell.explorer.focused;
    shell.explorer.used_last |= focused;
    if focused || !left_its_diagram(shell) || crate::canvas::shows_selected(shell) {
        shell.explorer.taken_off_diagram.clear();
    }
}

fn select(shell: &mut Shell, id: Option<Uuid>) {
    shell.explorer.focused = true;
    let ids: Vec<String> = id.into_iter().map(|u| u.to_string()).collect();
    let _ = run(shell, "view.select", json!({ "ids": ids }));
}

fn refuse(shell: &mut Shell, why: String) {
    if shell.explorer.drawn {
        shell.explorer.notice = Some(why);
    } else {
        shell.canvas.notice = Some(why);
    }
}

fn hush(shell: &mut Shell) {
    shell.explorer.notice = None;
    shell.canvas.notice = None;
}

pub(crate) fn refusal_at_foot(
    ui: &egui::Ui,
    p: &Palette,
    reg: &mut widgets::Registry,
    id: &str,
    words: Option<&str>,
    tree: Rect,
    pitch: f32,
) -> Rect {
    let Some(words) = words else { return tree };
    let lines = |n: usize| refusal_lines(ui, p, words, tree, n);
    let whole = lines(usize::MAX);
    let room = refusal_room(tree, pitch);
    let line = whole.size().y / whole.rows.len().max(1) as f32;
    let words_drawn = if whole.size().y > room { lines(((room / line).floor() as usize).max(1)) } else { whole };
    let area = Rect::from_min_size(pos2(tree.left() + 16.0, tree.bottom() - 12.0 - words_drawn.size().y), words_drawn.size());
    ui.painter().galley(area.min, words_drawn, p.amber.into());
    widgets::announce(ui, reg, id, area, words);
    tree.with_max_y(area.top() - 8.0)
}

pub(crate) fn refusal_fits(ui: &egui::Ui, p: &Palette, words: &str, tree: Rect, pitch: f32, rows: f32) -> bool {
    refusal_lines(ui, p, words, tree, usize::MAX).size().y <= refusal_room(tree, pitch * rows)
}

fn refusal_lines(ui: &egui::Ui, p: &Palette, words: &str, tree: Rect, n: usize) -> std::sync::Arc<egui::Galley> {
    ux::galley_rows(ui.painter(), words, types::CAPTION, p.amber, Some((tree.width() - 32.0).max(0.0)), n)
}

fn refusal_room(tree: Rect, rows: f32) -> f32 {
    tree.height() - (12.0 + rows + 8.0) - 20.0
}

pub fn add(shell: &mut Shell, key: &str) {
    if shell.explorer.rename.is_some() {
        commit_rename(shell);
    }
    hush(shell);
    let Some(session) = shell.session.as_ref() else { return };
    let sel = selected(shell);
    let Some(ui) = offers(shell.notation_uis, session.doc(), sel).into_iter().find(|(_, o)| o.key == key).map(|(ui, _)| ui) else { return };
    match shell.cx(|cx| ui.add(cx, key, sel)) {
        None => {}
        Some(Ok(Added { id, parents })) => {
            shell.explorer.expanded.extend(parents);
            shell.explorer.filter.clear();
            let name = shell.session.as_ref().and_then(|s| s.doc().by_uuid(id).map(|o| name_of(s.doc(), o))).unwrap_or_default();
            shell.explorer.rename = Some(Rename::new(id, name, true));
            shell.explorer.focused = true;
        }
        Some(Err(e)) => refuse(shell, e),
    }
}

fn commit_rename(shell: &mut Shell) {
    let Some(r) = shell.explorer.rename.clone() else { return };
    let Some(session) = shell.session.as_ref() else { return };
    let store = session.doc();
    let Some(obj) = store.by_uuid(r.target) else {
        shell.explorer.rename = None;
        return;
    };
    let name = r.text.trim().to_string();
    if !archforge_shell_api::editing::retyped(&r.was, &name, &name_of(store, obj)) {
        shell.explorer.rename = None;
        return;
    }
    let ui = crate::notation_ui::of(shell.notation_uis, store, obj);
    let Some((cmd, key)) = ui.and_then(|ui| ui.rename(store, obj)) else {
        shell.explorer.rename = None;
        return;
    };
    if let Some(why) = ui.and_then(|ui| ui.rename_refusal(store, obj, &name)) {
        if let Some(r) = shell.explorer.rename.as_mut() {
            r.refused = Some(why);
        }
        return;
    }
    match run(shell, cmd, json!({ key: r.target.to_string(), "name": name })) {
        Ok(_) => shell.explorer.rename = None,
        Err(e) => {
            if let Some(r) = shell.explorer.rename.as_mut() {
                r.refused = Some(e);
            }
        }
    }
}

pub(crate) fn end_typing(shell: &mut Shell) -> Option<EndedText> {
    let name = shell.explorer.rename.take()?;
    let store = shell.session.as_ref()?.doc();
    let now = name_of(store, store.by_uuid(name.target)?);
    let typed = archforge_shell_api::editing::retyped(&name.was, &name.text, &now);
    typed.then(|| EndedText { text: name.text.trim().to_string(), take: Box::new(|_| Ok(())) })
}

fn renames(shell: &Shell, obj: Obj) -> bool {
    !shell.looking_only()
        && shell.session.as_ref().is_some_and(|s| {
            let store = s.doc();
            crate::notation_ui::of(shell.notation_uis, store, obj).is_some_and(|ui| ui.rename(store, obj).is_some())
        })
}

pub fn remove_selection(shell: &mut Shell) {
    if shell.looking_only() {
        return;
    }
    hush(shell);
    let Some(obj) = selected(shell) else { return };
    let uis = shell.notation_uis;
    let Some(session) = shell.session.as_mut() else { return };
    if session.doc().class_of(obj).ok() == Some(archforge_core::SKILL) {
        return;
    }
    let asked = match Delete::of(uis, session, &[obj], Vec::new()) {
        Ok(asked) => asked,
        Err(why) => return refuse(shell, why),
    };
    let store = session.doc();
    let alone = asked.diagrams == 0 && !crate::notation_ui::of(uis, store, obj).is_some_and(|u| u.has_children(store, obj));
    if asked.consequences.is_empty() && (!asked.takes || alone) {
        carry_out(shell, &asked);
    } else {
        shell.explorer.delete = Some(asked);
    }
}

fn confirm(shell: &mut Shell, d: &Delete) {
    let uis = shell.notation_uis;
    let Some(session) = shell.session.as_mut() else { return };
    if d.at == Delete::state(session) {
        return carry_out(shell, d);
    }
    let store = session.doc();
    let objs: Vec<Obj> = d.ids.iter().filter_map(|i| store.by_uuid(*i)).collect();
    let nodes = d.nodes.iter().copied().filter(|n| store.by_uuid(*n).is_some()).collect();
    match Delete::of(uis, session, &objs, nodes) {
        Ok(now) if *d == (Delete { at: d.at, ..now.clone() }) => carry_out(shell, d),
        Ok(now) => shell.explorer.delete = Some(now),
        Err(why) => refuse(shell, why),
    }
}

fn carry_out(shell: &mut Shell, d: &Delete) {
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return };
    let ui = d.ids.first().and_then(|i| store.by_uuid(*i)).and_then(|o| crate::notation_ui::of(shell.notation_uis, store, o));
    let ids: Vec<String> = d.ids.iter().map(Uuid::to_string).collect();
    let answer = match run(shell, "element.remove", json!({ "ids": ids })) {
        Ok(answer) => answer,
        Err(e) => return refuse(shell, e),
    };
    let one = d.ids.len() == 1;
    let said = if one && !d.takes {
        Some(handed_up_text(&d.name, d.hands_to.first(), &answer))
    } else if one && d.removal.went.is_empty() {
        None
    } else {
        let what = fmt(&tr("{what} removed"), &[("what", &d.name)]);
        Some(ui.map_or(what, |ui| ui.removed_text(&d.name, &d.removal)))
    };
    let lead = match said {
        Some(text) => {
            removal_toast(shell, text);
            d.name.clone()
        }
        None => fmt(&tr("{name} deleted"), &[("name", &d.name)]),
    };
    crate::notation_ui::say_after(shell, d.removal.after.clone(), &lead);
}

fn handed_up_text(name: &str, moved: Option<&HandsTo>, answer: &serde_json::Value) -> String {
    let count = |key: &str| answer[key].as_u64().unwrap_or_default();
    let parent = moved.map_or("", |m| m.to.as_str());
    let mut said = vec![if moved.is_some_and(|m| m.held) {
        fmt(&tr("{name} removed; what it held moved to {parent}"), &[("name", name), ("parent", parent)])
    } else {
        fmt(&tr("{name} removed"), &[("name", name)])
    }];
    let diagrams = count("moved_diagrams");
    if diagrams > 0 {
        said.push(fmt(&trn("{n} diagram moved to {parent}", "{n} diagrams moved to {parent}", diagrams), &[("parent", parent)]));
    }
    let relationships = count("relationships");
    if relationships > 0 {
        said.push(trn("{n} relationship removed", "{n} relationships removed", relationships));
    }
    said.join(" · ")
}

fn removal_toast(shell: &mut Shell, text: String) {
    let undo_label = shell.session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
    shell.canvas.toast = Some(crate::canvas::Toast { text, until: shell.frames.saturating_add(300), undo_label });
}

pub fn retain_valid(state: &mut State, store: &Store) {
    if state.rename.as_ref().is_some_and(|r| store.by_uuid(r.target).is_none()) {
        state.rename = None;
    }
    if state.delete.as_ref().is_some_and(|d| d.ids.iter().any(|i| store.by_uuid(*i).is_none())) {
        state.delete = None;
    }
    state.expanded.retain(|id| store.by_uuid(*id).is_some());
}

fn toggle(state: &mut State, row: &Row) {
    if row.expanded {
        state.expanded.remove(&row.id);
    } else {
        state.expanded.insert(row.id);
    }
}

fn foldable(uis: &[&'static dyn NotationUi], store: &Store) -> Vec<Uuid> {
    tops(uis, store).into_iter().flat_map(|(top, ui)| ui.foldable(store, top)).filter_map(|o| uuid_of(store, o)).collect()
}

fn reveal(uis: &[&'static dyn NotationUi], state: &mut State, store: &Store, selected: Option<Obj>) {
    let id = selected.and_then(|o| uuid_of(store, o));
    if id == state.revealed {
        return;
    }
    state.revealed = id;
    if let Some(o) = selected
        && let Some(ui) = crate::notation_ui::of(uis, store, o)
    {
        state.expanded.extend(ui.parents(store, o).into_iter().filter_map(|p| uuid_of(store, p)));
    }
}

pub(crate) fn way_to(uis: &[&'static dyn NotationUi], store: &Store, o: Obj) -> Option<BTreeSet<Uuid>> {
    let above = crate::notation_ui::of(uis, store, o)?.parents(store, o);
    let state = State { expanded: above.into_iter().filter_map(|x| uuid_of(store, x)).collect(), ..State::default() };
    rows(uis, store, &state).iter().any(|row| row.obj == o).then_some(state.expanded)
}

pub(crate) fn show(shell: &mut Shell, id: Uuid) {
    commit_rename(shell);
    shell.explorer.rename = None;
    shell.state.show_explorer(crate::state::Explorer::Models);
    crate::editing::select(shell, vec![id]);
    if bring(shell, id, false) {
        shell.explorer.menu = None;
    }
}

pub(crate) fn show_rename(shell: &mut Shell) {
    let Some(target) = shell.explorer.rename.as_ref().map(|r| r.target) else { return };
    shell.state.show_explorer(crate::state::Explorer::Models);
    crate::editing::select(shell, vec![target]);
    if bring(shell, target, true)
        && let Some(r) = shell.explorer.rename.as_mut()
    {
        r.focus = true;
    }
}

pub(crate) fn reveal_again(shell: &mut Shell) {
    shell.explorer.revealed = None;
    shell.explorer.scroll.followed = None;
}

pub(crate) fn to_row(shell: &mut Shell, id: Uuid) -> bool {
    bring(shell, id, true)
}

fn bring(shell: &mut Shell, id: Uuid, filtered: bool) -> bool {
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return false };
    let Some((o, way)) = store.by_uuid(id).and_then(|o| Some((o, way_to(shell.notation_uis, store, o)?))) else { return false };
    let state = &mut shell.explorer;
    let listed = |state: &State| rows(shell.notation_uis, store, state).iter().any(|row| row.obj == o);
    state.expanded.extend(way.iter().copied());
    if !filtered || !listed(state) {
        state.filter.clear();
    }
    if !listed(state) {
        state.expanded = way;
    }
    state.scroll.followed = None;
    true
}

pub(crate) fn take_keys(shell: &mut Shell, ui: &egui::Ui, control: egui::Id) {
    ui.memory_mut(|m| m.surrender_focus(control));
    shell.explorer.focused = true;
}

pub fn draw(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect) {
    let paint = ui.painter().clone();
    let at = |x: f32, y: f32| r.min + vec2(x, y);
    shell.explorer.dropped = None;
    ux::text(&paint, at(20.0, 25.0), &tr("Models").to_uppercase(), types::EYEBROW, p.text, Some((r.width() - 80.0).max(0.0)));
    let add = Rect::from_min_size(pos2(r.right() - 40.0, r.top() + 20.0), Vec2::splat(24.0));
    let (was_open, adding) = (shell.explorer.menu.is_some(), shell.explorer.adding());
    if adding {
        paint.rect_filled(add, 6.0, p.accent_tint);
    }
    ux::icon_in(&paint, Rect::from_center_size(add.center(), Vec2::splat(16.0)), &icons::PLUS, if adding { p.accent } else { p.text_secondary });
    let live = shell.session.is_some() && !shell.looking_only();
    let plus = control(shell, ui, ADD, "button", add, live).on_hover_text(tr("Add"));
    let (enter, space) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Space)));
    let repeats = space && !ui.input(|i| anew(i, egui::Key::Space));
    if plus.clicked() && !(adding && (enter || repeats)) {
        shell.explorer.menu = (!adding).then(|| Menu::new(MenuOf::Add, enter || space));
    }
    let kept = egui::EventFilter { escape: adding, horizontal_arrows: adding, vertical_arrows: adding, tab: false };
    ui.memory_mut(|m| m.set_focus_lock_filter(plus.id, kept));
    let selected_obj = selected(shell);
    if let Some(store) = shell.session.as_ref().map(|s| s.doc()) {
        reveal(shell.notation_uis, &mut shell.explorer, store, selected_obj);
    }
    let before = listed(shell);
    let folds = before.as_deref().map_or(&[][..], |l| &l.folds);
    let all_open = before.as_ref().is_some_and(|l| l.all_open);
    let unfiltered = Typed::trimmed(&shell.explorer.filter).is_empty();
    let fold_all = Rect::from_min_size(pos2(r.right() - 68.0, r.top() + 20.0), Vec2::splat(24.0));
    let can_fold = live && unfiltered && !folds.is_empty();
    let icon = if all_open { &icons::COLLAPSE_ALL } else { &icons::EXPAND_ALL };
    ux::icon_mid(&paint, fold_all.center(), icon, if can_fold { p.text_secondary } else { p.text_muted });
    let hint = if all_open { tr("Collapse all") } else { tr("Expand all") };
    if control(shell, ui, "workspace.explorer.fold-all", "button", fold_all, can_fold).on_hover_text(hint).clicked() {
        if all_open {
            shell.explorer.expanded.clear();
        } else {
            shell.explorer.expanded.extend(folds.iter().copied());
        }
    }
    filter_field(shell, ui, p, Rect::from_min_max(at(16.0, 65.0), pos2(r.right() - 16.0, r.top() + 97.0)));
    let typing_at_start = shell.explorer.rename.is_some();
    let notice = shell.explorer.notice.clone();
    let tree = Rect::from_min_max(at(0.0, FIRST_ROW - 12.0), r.max);
    let tree = refusal_at_foot(ui, p, &mut shell.registry, "workspace.explorer.notice", notice.as_deref(), tree, ROW);
    let listed = listed(shell);
    let rows = listed.as_deref().map_or(&[][..], |l| &l.rows);
    if rows.is_empty() {
        let empty = if Typed::trimmed(&shell.explorer.filter).is_empty() { tr("Nothing in the model yet") } else { tr("Nothing matches the filter") };
        ux::text(&paint, at(36.0, FIRST_ROW), &empty, types::SMALL, p.text_muted, Some((r.width() - 52.0).max(0.0)));
    }
    if let Some(target) = shell.explorer.rename.as_ref().map(|r| r.target)
        && !rows.iter().any(|row| row.id == target)
    {
        commit_rename(shell);
        shell.explorer.rename = None;
    }
    let pressed = ui.input(|i| i.pointer.interact_pos().filter(|_| i.pointer.any_pressed()));
    let on_window = |at| ui.ctx().layer_id_at(at) == Some(ui.layer_id());
    if pressed.is_some_and(|at| at.y >= r.top() && !r.contains(at) && on_window(at)) {
        shell.explorer.focused = false;
    }
    let tree_resp = ui.interact(tree, widgets::egui_id("workspace.explorer.tree"), Sense::click()).accessible_name(tr("Models"));
    ui.ctx().accesskit_node_builder(tree_resp.id, |node| node.set_role(egui::accesskit::Role::Group));
    if tree_resp.clicked() {
        shell.explorer.focused = true;
        shell.explorer.menu = None;
        if shell.explorer.rename.is_some() {
            commit_rename(shell);
        }
        select(shell, None);
    }
    let selected_obj = selected(shell);
    let follow = selected_obj.and_then(|o| rows.iter().position(|row| row.obj == o).map(|i| (i, rows[i].id)));
    let tail = if rows.len() >= MAX_ROWS { 40.0 } else { 12.0 };
    let wheel = !shell.explorer.adding() && shell.explorer.dragging.is_none();
    let id = |row: &Row, part: &str| widgets::egui_id(&format!("workspace.explorer.row.{}{part}", row.id));
    let ids = |i: usize| ["", ".fold", ".drag"].map(|part| id(&rows[i], part)).to_vec();
    follow_keys(ui, rows.len(), ids, (tree, r.top() + FIRST_ROW, ROW), &mut shell.explorer.scroll);
    let offset = scroll_tree(ui, p, tree, r.top() + FIRST_ROW, rows.len(), ROW, tail, wheel, follow, &mut shell.explorer.scroll);
    let mut clip = ui.new_child(egui::UiBuilder::new().max_rect(tree));
    clip.set_clip_rect(tree);
    for (i, row) in rows.iter().enumerate() {
        let y = r.top() + FIRST_ROW + i as f32 * ROW - offset;
        if y + ROW_HEIGHT + ROW < tree.top() || y - 7.0 - ROW > tree.bottom() {
            continue;
        }
        tree_row(shell, &mut clip, p, r, y, row, selected_obj == Some(row.obj));
    }
    keys_moved(ui, &shell.explorer.scroll);
    let row_at = |at: egui::Pos2| -> Option<&Row> {
        if !tree.contains(at) {
            return None;
        }
        let i = ((at.y + 7.0 - (r.top() + FIRST_ROW - offset)) / ROW).floor();
        (i >= 0.0).then(|| rows.get(i as usize)).flatten()
    };
    let drop_of = |shell: &Shell, dragged: Uuid, target: &Row| {
        let store = shell.session.as_ref()?.doc();
        let d = store.by_uuid(dragged)?;
        let notation = crate::notation_ui::of(shell.notation_uis, store, target.obj)?;
        notation.drop_on(store, d, target.obj).map(|(cmd, params)| (notation, cmd, params))
    };
    if let (Some(dragged), Some(at)) = (shell.explorer.dragging, ui.input(|i| i.pointer.latest_pos()))
        && let Some(target) = row_at(at).filter(|t| t.id != dragged && drop_of(shell, dragged, t).is_some())
    {
        let i = rows.iter().position(|x| x.id == target.id).unwrap_or(0);
        let y = r.top() + FIRST_ROW + i as f32 * ROW - offset;
        let hit = Rect::from_min_max(pos2(r.left() + 8.0, y - 7.0), pos2(r.right() - 8.0, y - 7.0 + ROW_HEIGHT));
        let refused = shell.session.as_ref().is_some_and(|s| {
            let store = s.doc();
            store
                .by_uuid(dragged)
                .zip(crate::notation_ui::of(shell.notation_uis, store, target.obj))
                .is_some_and(|(d, ui)| ui.drop_refused(store, d, target.obj))
        });
        clip.painter().rect_stroke(hit, 6.0, Stroke::new(1.5, if refused { p.amber } else { p.accent }), StrokeKind::Inside);
    }
    if let Some((dragged, at)) = shell.explorer.dropped
        && tree.contains(at)
    {
        shell.explorer.dropped = None;
        if let Some((notation, cmd, params)) = row_at(at).filter(|t| t.id != dragged).and_then(|t| drop_of(shell, dragged, t)) {
            hush(shell);
            match shell.cx(|cx| notation.run_drop(cx, cmd, params)) {
                Ok(()) => shell.panels.notice = None,
                Err(e) => refuse(shell, e),
            }
        }
    }
    if rows.len() >= MAX_ROWS {
        let y = r.top() + FIRST_ROW + rows.len() as f32 * ROW - offset;
        ux::text(
            &clip.painter().clone(),
            pos2(r.left() + 36.0, y),
            &tr("Narrow the filter to see more"),
            types::SMALL,
            p.text_muted,
            Some((r.width() - 52.0).max(0.0)),
        );
    }
    let no_widget_has_keys = ui.memory(|m| m.focused().is_none());
    let free = crate::actions::free(shell);
    let filtering = archforge_shell_api::panels::keys_at_start(ui) == Some(widgets::egui_id(FILTER));
    let ours = has_keys(shell);
    let at = ours.then(|| row_selected(shell)).flatten().and_then(|id| rows.iter().position(|row| row.id == id));
    let entering = shell.explorer.focused && !crate::canvas::shows_selected(shell);
    let typing = filtering || typing_at_start || shell.explorer.rename.is_some();
    let tree_keys = (ours || entering) && no_widget_has_keys && !typing && free && !crate::editing::menu_open(shell);
    let menu_keys = crate::actions::Keys { modifiers: egui::Modifiers::SHIFT, key: egui::Key::F10 };
    if tree_keys
        && let Some(i) = at
        && ui.input_mut(|i| crate::actions::take(i, &menu_keys))
    {
        let y = r.top() + FIRST_ROW + i as f32 * ROW - offset;
        let indent = f32::from(rows[i].depth) * INDENT;
        let at = pos2(r.left() + 53.0 + indent, y + ROW_HEIGHT - 6.0);
        shell.explorer.menu = Some(Menu::new(MenuOf::Row { target: rows[i].id, at }, true));
    }
    if tree_keys && shell.explorer.menu.is_none() && !was_open {
        keyboard(shell, ui, rows, at, tree_view(tree, r.top() + FIRST_ROW, ROW));
    }
    if let Some(menu) = shell.explorer.menu.take().filter(|_| !shell.looking_only()) {
        match menu.of {
            MenuOf::Add => add_menu(shell, ui, p, add, menu),
            MenuOf::Row { target, at } => row_menu(shell, ui, p, (target, at), menu),
        }
    }
    drag_ghost(shell, ui, p, rows);
    if shell.explorer.dragging.is_some() && !ui.input(|i| i.pointer.primary_down()) {
        shell.explorer.dragging = None;
    }
    if shell.explorer.notice != notice {
        ui.ctx().request_repaint();
    }
}

fn drag_ghost(shell: &Shell, ui: &egui::Ui, p: &Palette, rows: &[Row]) {
    let (Some(id), Some(at)) = (shell.explorer.dragging, ui.input(|i| i.pointer.latest_pos())) else { return };
    let Some(row) = rows.iter().find(|r| r.id == id) else { return };
    let paint = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, widgets::egui_id("workspace.explorer.drag")));
    let g = ux::galley(&paint, &row.label, types::SMALL, p.text, Some(220.0));
    let chip = Rect::from_min_size(at + vec2(12.0, 10.0), vec2(36.0 + g.size().x, 28.0));
    ux::shadow(&paint, chip, 6.0, p.shadow);
    paint.rect_filled(chip, 6.0, p.surface);
    paint.rect_stroke(chip, 6.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    ux::icon_in(&paint, Rect::from_min_size(chip.min + vec2(10.0, 7.0), Vec2::splat(14.0)), row.icon, p.accent);
    paint.galley(chip.min + vec2(30.0, (28.0 - g.size().y) / 2.0), g, p.text.into());
}

fn filter_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, field: Rect) {
    let paint = ui.painter().clone();
    paint.rect_filled(field, 8.0, p.page);
    paint.rect_stroke(field, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_mid(&paint, pos2(field.left() + 17.0, field.center().y), &icons::SEARCH, p.text_secondary);
    widgets::record_visible(ui, &mut shell.registry, FILTER, "field", field);
    let inner = crate::panels::field_inner(ui, field.with_min_x(field.left() + 22.0));
    let edit = egui::TextEdit::singleline(&mut shell.explorer.filter)
        .id(widgets::egui_id(FILTER))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .hint_text(egui::RichText::new(tr("Filter models…")).color(p.text_secondary).font(types::SMALL.font()))
        .char_limit(crate::notation_ui::longest_name(shell.notation_uis))
        .desired_width(inner.width());
    let resp = ui.put(inner, edit);
    let _ = resp.clone().accessible_name(tr("Filter models…"));
    if resp.is_pointer_button_down_on() || resp.clicked() {
        shell.explorer.focused = true;
    } else if resp.changed() {
        chosen_in(shell);
    }
}

fn tree_row(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, column: Rect, y: f32, row: &Row, is_selected: bool) {
    let paint = ui.painter().clone();
    let indent = row.depth as f32 * INDENT;
    let hit = Rect::from_min_max(pos2(column.left() + 8.0, y - 7.0), pos2(column.right() - 8.0, y - 7.0 + ROW_HEIGHT));
    if is_selected {
        paint.rect_filled(hit, 6.0, p.accent_tint);
    }
    let id = format!("workspace.explorer.row.{}", row.id);
    let called = match shell.session.as_ref().filter(|_| row.label.is_empty()) {
        Some(s) => std::borrow::Cow::Owned(crate::notation_ui::label(shell.notation_uis, s.doc(), row.obj)),
        None => std::borrow::Cow::Borrowed(row.label.as_str()),
    };
    let says = |part: egui::Id, role: egui::accesskit::Role, words: &dyn Fn() -> String| {
        ui.ctx().accesskit_node_builder(part, |node| {
            node.set_role(role);
            node.set_label(fmt(&words(), &[("name", &called)]));
        });
    };
    if row.draggable && !shell.looking_only() {
        let drag = ui.interact(hit, widgets::egui_id(&format!("{id}.drag")), Sense::drag());
        says(drag.id, egui::accesskit::Role::Group, &|| tr("Drag {name}"));
        if drag.drag_started() {
            shell.explorer.dragging = Some(row.id);
        }
        if drag.drag_stopped() && shell.explorer.dragging == Some(row.id) {
            shell.explorer.dragging = None;
            if let Some(at) = ui.input(|i| i.pointer.latest_pos()) {
                shell.explorer.dropped = Some((row.id, at));
            }
        }
    }
    let typed = |name: &str| match &row.detail {
        Some(ty) => format!("{name} : {ty}"),
        None => name.to_string(),
    };
    let label = typed(&row.label);
    let said = widgets::row_name([typed(&called).as_str(), row.note.as_deref().unwrap_or_default()]);
    let resp = control(shell, ui, &id, "row", hit, true).accessible_name(said);
    if row.expandable {
        let chevron = Rect::from_center_size(pos2(column.left() + 21.0 + indent, hit.center().y), Vec2::splat(16.0));
        ux::icon_in(&paint, chevron, if row.expanded { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT }, p.text_secondary);
        let fold = ui.interact(chevron.expand(4.0), widgets::egui_id(&format!("{id}.fold")), Sense::click());
        says(fold.id, egui::accesskit::Role::Button, &|| if row.expanded { tr("Collapse {name}") } else { tr("Expand {name}") });
        if fold.clicked() {
            toggle(&mut shell.explorer, row);
            return;
        }
    }
    let ink = if is_selected { p.accent } else { p.text };
    let mid = hit.center().y;
    let icon_ink = if is_selected { p.accent } else { p.text_secondary };
    ux::icon_mid(&paint, pos2(column.left() + 38.5 + indent, mid), row.icon, if row.muted { p.text_muted } else { icon_ink });
    let name_x = column.left() + 53.0 + indent;
    let renaming = shell.explorer.rename.as_ref().is_some_and(|r| r.target == row.id);
    if renaming {
        rename_field(shell, ui, p, Rect::from_min_max(pos2(name_x - 4.0, y - 6.0), pos2(column.right() - 16.0, y + 22.0)));
        return;
    }
    let drawn = ux::text_mid(&paint, name_x, mid, &label, types::UI, ink, Some((column.right() - 16.0 - name_x).max(0.0)));
    if let Some(note) = &row.note {
        let room = column.right() - 16.0 - drawn.right() - 6.0;
        if room > 0.0 {
            ux::text_mid(&paint, drawn.right() + 6.0, mid, note, types::CAPTION, p.text_muted, Some(room));
        }
    }
    if resp.clicked() {
        shell.explorer.focused = true;
        shell.explorer.menu = None;
        if shell.explorer.rename.is_some() {
            commit_rename(shell);
        }
        if is_selected && !resp.double_clicked() {
            if renames(shell, row.obj) {
                shell.explorer.rename = Some(rename_of(shell, row));
            }
        } else {
            select(shell, Some(row.id));
        }
    }
    if resp.double_clicked() && row.expandable {
        toggle(&mut shell.explorer, row);
    }
    if resp.secondary_clicked() {
        shell.explorer.focused = true;
        if shell.explorer.rename.is_some() {
            commit_rename(shell);
        }
        select(shell, Some(row.id));
        let at = ui.input(|i| i.pointer.interact_pos()).unwrap_or(pos2(hit.left() + 45.0 + indent, hit.bottom()));
        shell.explorer.menu = Some(Menu::new(MenuOf::Row { target: row.id, at }, false));
    }
}

fn rename_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, field: Rect) {
    let paint = ui.painter().clone();
    paint.rect_filled(field, 5.0, p.surface);
    paint.rect_stroke(field, 5.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    let id = widgets::egui_id("workspace.explorer.rename");
    widgets::record_visible(ui, &mut shell.registry, "workspace.explorer.rename", "field", field);
    widgets::record_edit(ui, &mut shell.registry, field);
    let Some(target) = shell.explorer.rename.as_ref().map(|r| r.target) else { return };
    let limit = crate::notation_ui::name_limit_of(shell, target);
    let Some(r) = shell.explorer.rename.as_mut() else { return };
    let fresh = r.fresh;
    if std::mem::take(&mut r.opened) {
        shell.canvas.notice = None;
        widgets::forget_typing(ui.ctx(), id);
    }
    let inner = crate::panels::field_inner(ui, field.expand2(vec2(2.0, 0.0)));
    let edit = egui::TextEdit::singleline(&mut r.text)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::UI.font())
        .text_color(p.text.into())
        .char_limit(limit)
        .desired_width(inner.width());
    let out = edit.show(&mut ui.new_child(egui::UiBuilder::new().max_rect(inner)));
    let _ = (*out.response).clone().accessible_name(tr("Name"));
    if std::mem::take(&mut r.focus) {
        out.response.request_focus();
        if fresh {
            let range = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(r.text.chars().count()));
            let mut state = out.state;
            state.cursor.set_char_range(Some(range));
            state.store(ui.ctx(), id);
        }
        r.fresh = false;
    }
    if let Some(why) = &r.refused {
        let area = ux::text(&paint, field.left_bottom(), why, types::CAPTION, p.amber, Some(field.width()));
        widgets::announce(ui, &mut shell.registry, "workspace.explorer.rename.notice", area, why);
    }
    let has_keys = out.response.has_focus() || out.response.lost_focus();
    let enter = has_keys && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let escape = has_keys && ui.input(|i| i.key_pressed(egui::Key::Escape));
    if escape {
        shell.explorer.rename = None;
    } else if enter || crate::menu_bar::ends(shell, ui.ctx(), id, out.response.lost_focus(), out.response.has_focus()) {
        commit_rename(shell);
        if enter && shell.explorer.rename.is_some() {
            out.response.request_focus();
        }
    }
}

fn keyboard(shell: &mut Shell, ui: &egui::Ui, rows: &[Row], at: Option<usize>, view: f32) {
    let focused = shell.explorer.focused;
    let (up, down, left, right, rename, delete) = ui.input_mut(|i| {
        let on_a_row = at.is_some() && focused;
        let enter = on_a_row && anew(i, egui::Key::Enter);
        if on_a_row {
            crate::actions::take_alone(i, egui::Key::Enter);
        }
        (
            crate::actions::take_plain(i, egui::Key::ArrowUp),
            crate::actions::take_plain(i, egui::Key::ArrowDown),
            crate::actions::take_plain(i, egui::Key::ArrowLeft),
            crate::actions::take_plain(i, egui::Key::ArrowRight),
            at.is_some() && (i.key_pressed(egui::Key::F2) || enter),
            at.is_some()
                && (crate::actions::take_with_any_modifiers(i, egui::Key::Delete) | crate::actions::take_with_any_modifiers(i, egui::Key::Backspace)),
        )
    });
    let went = match at {
        _ if !focused => None,
        Some(i) => paged(ui, i, rows.len(), ROW, view),
        None => first_or_last(ui, rows.len()),
    };
    if let Some(to) = went {
        select(shell, Some(rows[to].id));
        shell.explorer.scroll.followed = None;
    } else if down {
        let next = at.map_or(0, |i| (i + 1).min(rows.len().saturating_sub(1)));
        if let Some(row) = rows.get(next) {
            select(shell, Some(row.id));
        }
    } else if up {
        let prev = at.map_or(0, |i| i.saturating_sub(1));
        if let Some(row) = rows.get(prev) {
            select(shell, Some(row.id));
        }
    } else if let Some(i) = at
        && let Some(row) = rows.get(i)
    {
        if left {
            if row.expanded {
                shell.explorer.expanded.remove(&row.id);
            } else if let Some(parent) = rows.get(..i).unwrap_or(&[]).iter().rev().find(|r| r.depth < row.depth) {
                select(shell, Some(parent.id));
            }
        } else if right && row.expandable {
            shell.explorer.expanded.insert(row.id);
        } else if rename && row.kind != "skill" && renames(shell, row.obj) {
            shell.explorer.rename = Some(rename_of(shell, row));
        } else if delete {
            remove_selection(shell);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContextAct {
    Inside,
    Rename,
    Show,
    Delete,
}

struct MenuRow {
    id: String,
    label: String,
    detail: String,
    live: bool,
    deletes: bool,
    why: Option<String>,
    icon: Option<&'static ux::Icon>,
}

const NEW: &str = "workspace.explorer.contextMenu.newInside";
const ADD: &str = "workspace.explorer.add";
const ADD_WIDTH: f32 = 200.0;
const CONTEXT_WIDTH: f32 = 232.0;
const CONTEXT_ROW: f32 = 30.0;
const CONTEXT_LOW_ROW: f32 = 24.0;
const CONTEXT_LINE: f32 = 9.0;

struct Placed<'a> {
    layer: egui::Id,
    m: Rect,
    head: f32,
    split: Option<usize>,
    high: f32,
    rows: &'a [MenuRow],
}

impl<'a> Placed<'a> {
    fn new(ui: &egui::Ui, layer: &str, at: egui::Pos2, width: f32, head: f32, split: Option<usize>, rows: &'a [MenuRow]) -> Self {
        let window = ui.ctx().content_rect();
        let line = if split.is_some() { CONTEXT_LINE } else { 0.0 };
        let fits =
            |edge: f32, head: f32| ((window.height() - 2.0 * edge - 8.0 - head - line) / rows.len().max(1) as f32).floor().clamp(1.0, CONTEXT_ROW);
        let (edge, head) = if fits(8.0, head) < CONTEXT_LOW_ROW { (4.0, 0.0) } else { (8.0, head) };
        let high = fits(edge, head);
        let size = vec2(width, 8.0 + head + line + rows.len() as f32 * high);
        let x = at.x.min(window.right() - size.x - 8.0).max(window.left() + 8.0);
        let y = at.y.min(window.bottom() - size.y - edge).max(window.top() + edge);
        Self { layer: widgets::egui_id(layer), m: Rect::from_min_size(pos2(x, y), size), head, split, high, rows }
    }

    fn row(&self, i: usize) -> Rect {
        let line = if self.split.is_some_and(|split| split <= i) { CONTEXT_LINE } else { 0.0 };
        let top = self.m.top() + 4.0 + self.head + i as f32 * self.high + line;
        Rect::from_min_size(pos2(self.m.left() + 4.0, top), vec2(self.m.width() - 8.0, self.high))
    }

    fn moved_onto(&self, ui: &egui::Ui) -> Option<&'a MenuRow> {
        let layer = egui::LayerId::new(egui::Order::Foreground, self.layer);
        let over = |live: bool| {
            let mut rows = self.rows.iter().enumerate();
            rows.rfind(|(i, row)| row.live == live && ui.ctx().rect_contains_pointer(layer, self.row(*i)))
        };
        over(true).or_else(|| over(false)).filter(|_| pointer_moves(ui)).map(|(_, row)| row)
    }
}

fn anew(i: &egui::InputState, key: egui::Key) -> bool {
    i.events.iter().any(|e| matches!(e, egui::Event::Key { key: k, pressed: true, repeat: false, .. } if *k == key))
}

#[derive(Clone, Copy, Default)]
struct MenuKeys {
    down: bool,
    up: bool,
    left: bool,
    right: bool,
    enter: bool,
    escape: bool,
}

impl MenuKeys {
    fn take(ui: &egui::Ui) -> Self {
        use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Escape};
        let pressed = ui.input(|i| anew(i, Enter));
        let [down, up, left, right, enter, escape] =
            ui.input_mut(|i| [ArrowDown, ArrowUp, ArrowLeft, ArrowRight, Enter, Escape].map(|key| i.consume_key(egui::Modifiers::NONE, key)));
        Self { down, up, left, right, enter: enter && pressed, escape }
    }
}

enum Turn {
    Stays,
    Closes,
    Does(String),
}

fn turn(ui: &egui::Ui, menu: &mut Menu, own: &Placed, sub: Option<&Placed>, keys: MenuKeys) -> Turn {
    let (rows, list) = (own.rows, sub.map_or(&[][..], |sub| sub.rows));
    let live = |rows: &[MenuRow], id: &str| rows.iter().any(|row| row.live && row.id == id);
    let on = |row: Option<&MenuRow>| row.filter(|row| row.live).map_or(Mark::Nowhere, |row| Mark::On(row.id.clone()));
    let first = |rows: &[MenuRow]| on(rows.iter().find(|row| row.live).filter(|row| !row.deletes));
    if menu.list && !live(rows, NEW) {
        (menu.list, menu.mark) = (false, Mark::Nowhere);
    }
    menu.mark = match std::mem::replace(&mut menu.mark, Mark::Nowhere) {
        Mark::First => first(rows),
        Mark::On(id) if live(rows, &id) || (menu.list && live(list, &id)) => Mark::On(id),
        Mark::On(_) | Mark::Nowhere => Mark::Nowhere,
    };
    if std::mem::take(&mut menu.fresh) {
        return Turn::Stays;
    }
    if keys.down || keys.up {
        let walked: Vec<&MenuRow> = if menu.list { list } else { rows }.iter().filter(|row| row.live).collect();
        let at = walked.iter().position(|row| menu.marks(&row.id));
        menu.mark = on(step(at, walked.len(), keys.down).and_then(|i| walked.get(i).copied()));
    }
    if menu.list && (keys.left || keys.escape) {
        (menu.list, menu.mark) = (false, Mark::On(NEW.into()));
    } else if keys.escape {
        return Turn::Closes;
    }
    if let Some(row) = sub.filter(|_| menu.list).and_then(|sub| sub.moved_onto(ui)) {
        menu.mark = on(Some(row));
    } else if let Some(row) = own.moved_onto(ui) {
        menu.mark = on(Some(row));
        menu.list = menu.marks(NEW);
    }
    if menu.marks(NEW) {
        if keys.enter || keys.right {
            (menu.list, menu.mark) = (true, first(list));
        }
    } else if let (true, Mark::On(id)) = (keys.enter, &menu.mark) {
        return Turn::Does(id.clone());
    }
    Turn::Stays
}

fn menu_rows(shell: &mut Shell, ui: &egui::Ui, p: &Palette, placed: &Placed, menu: &Menu) -> Option<usize> {
    let paint = ui.painter().clone();
    let m = placed.m;
    let mut clicked = None;
    for (i, item) in placed.rows.iter().enumerate() {
        let row = placed.row(i);
        if placed.split == Some(i) {
            paint.rect_filled(Rect::from_min_size(pos2(m.left() + 8.0, row.top() - 5.0), vec2(m.width() - 16.0, 1.0)), 0.0, p.border);
        }
        let resp = if item.live {
            control(shell, ui, &item.id, "menu-item", row, true).accessible_name(item.label.as_str())
        } else {
            widgets::record_visible(ui, &mut shell.registry, &item.id, "menu-item", row);
            let resp = ui.interact(row, widgets::egui_id(&item.id), Sense::hover());
            let why = item.why.clone().unwrap_or_else(|| item.detail.clone());
            ui.ctx().accesskit_node_builder(widgets::egui_id(&item.id), |node| {
                node.set_role(egui::accesskit::Role::MenuItem);
                node.set_disabled();
                node.set_description(why.clone());
            });
            resp.on_hover_text(why).accessible_name(item.label.as_str())
        };
        if menu.marks(&item.id) {
            paint.rect_filled(row, 5.0, p.accent_tint);
        } else if menu.list && item.id == NEW {
            paint.rect_filled(row, 5.0, p.page);
        }
        let ink = if !item.live {
            p.text_muted
        } else if item.deletes {
            p.danger
        } else {
            p.text
        };
        let mut x = row.left() + 10.0;
        if let Some(icon) = item.icon {
            ux::icon_mid(&paint, pos2(x + 7.0, row.center().y), icon, if item.live { p.text_secondary } else { p.text_muted });
            x += 26.0;
        }
        let detail = ux::galley(&paint, &item.detail, types::CAPTION, p.text_muted, Some(m.width() / 2.0));
        let dw = detail.size().x;
        paint.galley(pos2(row.right() - 10.0 - dw, row.center().y - detail.size().y / 2.0), detail, p.text_muted.into());
        ux::text_mid(&paint, x, row.center().y, &item.label, types::SMALL, ink, Some((row.right() - 18.0 - dw - x).max(0.0)));
        if item.live && resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

pub(crate) fn pointer_moves(ui: &egui::Ui) -> bool {
    ui.input(|i| i.pointer.delta() != Vec2::ZERO)
}

fn step(at: Option<usize>, n: usize, down: bool) -> Option<usize> {
    let last = n.checked_sub(1)?;
    Some(match at {
        None => 0,
        Some(i) if down => (i + 1).min(last),
        Some(i) => i.saturating_sub(1),
    })
}

fn row_menu(shell: &mut Shell, ui: &egui::Ui, p: &Palette, (target, at): (Uuid, egui::Pos2), mut menu: Menu) {
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return };
    let Some(obj) = store.by_uuid(target).filter(|o| store.is_alive(*o)) else { return };
    let ui_of = crate::notation_ui::of(shell.notation_uis, store, obj);
    let inside = ui_of.and_then(|u| u.inside(store, obj));
    let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
    let mut rows: Vec<(MenuRow, ContextAct)> = Vec::new();
    if let Some(inside) = &inside {
        rows.push((
            MenuRow { id: NEW.into(), label: inside.word.clone(), detail: "▸".into(), live: true, deletes: false, why: None, icon: None },
            ContextAct::Inside,
        ));
    }
    let skill = store.class_of(obj).ok() == Some(archforge_core::SKILL);
    let label = name_of(store, obj);
    let shown = !skill && crate::editing::diagrams_showing(store, &[ui_of.and_then(|u| u.shown(store, obj)).unwrap_or(obj)]) > 0;
    rows.push((
        MenuRow {
            id: "workspace.explorer.contextMenu.rename".into(),
            label: tr("Rename"),
            detail: "F2".into(),
            live: renames(shell, obj),
            deletes: false,
            why: None,
            icon: None,
        },
        ContextAct::Rename,
    ));
    rows.push((
        MenuRow {
            id: "workspace.explorer.contextMenu.show".into(),
            label: tr("Show in diagram"),
            detail: String::new(),
            live: shown,
            deletes: false,
            why: (!shown).then(|| tr("No diagram shows it yet")),
            icon: None,
        },
        ContextAct::Show,
    ));
    let separator = rows.len();
    rows.push((
        MenuRow {
            id: "workspace.explorer.contextMenu.delete".into(),
            label: tr("Delete from model"),
            detail: (if mac { "⌘⌫" } else { "Del" }).into(),
            live: !skill,
            deletes: true,
            why: skill.then(|| tr("A skill is removed from its tab")),
            icon: None,
        },
        ContextAct::Delete,
    ));
    let (rows, acts): (Vec<MenuRow>, Vec<ContextAct>) = rows.into_iter().unzip();
    let own = Placed::new(ui, "workspace.explorer.contextMenu.layer", at, CONTEXT_WIDTH, 0.0, Some(separator), &rows);
    let m = own.m;
    let sub_rows: Vec<MenuRow> = inside
        .as_ref()
        .map(|inside| {
            let kinds = inside.kinds.iter().map(|(key, word, icon)| MenuRow {
                id: format!("{NEW}.{key}"),
                label: word.clone(),
                detail: String::new(),
                live: true,
                deletes: false,
                why: None,
                icon: Some(*icon),
            });
            let refused = inside.refused.iter().map(|not| MenuRow {
                id: format!("{NEW}.{}", not.key),
                label: not.word.clone(),
                detail: not.note.clone(),
                live: false,
                deletes: false,
                why: Some(not.why.clone()),
                icon: None,
            });
            kinds.chain(refused).collect()
        })
        .unwrap_or_default();
    let kinds_n = inside.as_ref().map_or(0, |i| i.kinds.len());
    let split = Some(inside.as_ref().and_then(|i| i.split).unwrap_or(kinds_n)).filter(|split| *split < sub_rows.len());
    let right = m.right() + 4.0 + CONTEXT_WIDTH <= ui.ctx().content_rect().right() - 8.0;
    let beside = pos2(if right { m.right() + 4.0 } else { m.left() - 4.0 - CONTEXT_WIDTH }, m.top());
    let sub = Placed::new(ui, "workspace.explorer.contextMenu.sub.layer", beside, CONTEXT_WIDTH, 26.0, split, &sub_rows);
    let keys = if menu.fresh { MenuKeys::default() } else { MenuKeys::take(ui) };
    if pressed_beside(ui, &menu, if menu.list && !sub_rows.is_empty() { m.union(sub.m) } else { m }) {
        return;
    }
    let mut does = match turn(ui, &mut menu, &own, Some(&sub), keys) {
        Turn::Stays => None,
        Turn::Closes => return,
        Turn::Does(id) => Some(id),
    };
    let p2 = *p;
    let clicked = ux::overlay(ui, own.layer, m, |ui| {
        let paint = ui.painter().clone();
        ux::shadow(&paint, m, 8.0, p2.shadow);
        paint.rect_filled(m, 8.0, p2.surface);
        paint.rect_stroke(m, 8.0, Stroke::new(1.0, p2.border), StrokeKind::Inside);
        menu_rows(shell, ui, &p2, &own, &menu)
    });
    if let Some(row) = clicked.and_then(|i| rows.get(i)) {
        if row.id == NEW {
            (menu.list, menu.mark) = (true, Mark::On(NEW.into()));
        } else {
            does = Some(row.id.clone());
        }
    }
    if menu.list && !sub_rows.is_empty() {
        let heading = inside.as_ref().map(|i| crate::canvas::eyebrow_case(&i.heading)).unwrap_or_default();
        let clicked = ux::overlay(ui, sub.layer, sub.m, |ui| {
            let paint = ui.painter().clone();
            ux::shadow(&paint, sub.m, 8.0, p2.shadow);
            paint.rect_filled(sub.m, 8.0, p2.surface);
            paint.rect_stroke(sub.m, 8.0, Stroke::new(1.0, p2.border), StrokeKind::Inside);
            if sub.head > 0.0 {
                ux::text(&paint, sub.m.min + vec2(12.0, 12.0), &heading, types::EYEBROW, p2.text_muted, Some(CONTEXT_WIDTH - 24.0));
            }
            menu_rows(shell, ui, &p2, &sub, &menu)
        });
        does = clicked.and_then(|i| sub_rows.get(i)).map(|row| row.id.clone()).or(does);
    }
    let Some(does) = does else {
        shell.explorer.menu = Some(menu);
        return;
    };
    let at = |rows: &[MenuRow]| rows.iter().position(|row| row.id == does);
    if let Some(k) = at(&sub_rows).and_then(|i| inside.as_ref()?.kinds.get(i)).map(|(key, _, _)| *key) {
        hush(shell);
        if let Some(Err(e)) = ui_of.and_then(|u| shell.cx(|cx| u.add_inside(cx, k, obj))) {
            refuse(shell, e);
        }
        return;
    }
    match at(&rows).and_then(|i| acts.get(i)) {
        Some(ContextAct::Rename) => shell.explorer.rename = Some(Rename::new(target, label, false)),
        Some(ContextAct::Show) => crate::project_search::go(shell, crate::project_search::Found::Element(target)),
        Some(ContextAct::Delete) => {
            select(shell, Some(target));
            remove_selection(shell);
        }
        Some(ContextAct::Inside) | None => {}
    }
}

fn pressed_beside(ui: &egui::Ui, menu: &Menu, area: Rect) -> bool {
    !menu.fresh && ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|at| area.contains(at)))
}

fn add_menu(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, anchor: Rect, mut menu: Menu) {
    let offers = addable(shell);
    let row = |key: &str, label: String, why: Option<String>| MenuRow {
        id: format!("{ADD}.{key}"),
        label,
        detail: String::new(),
        live: why.is_none(),
        deletes: false,
        why,
        icon: None,
    };
    let rows: Vec<MenuRow> = offers
        .iter()
        .map(|offer| row(offer.key, offer.word.clone(), None))
        .chain([row("folder", tr("Folder"), Some(tr("Not available yet")))])
        .collect();
    let from = |right: f32| {
        let at = pos2(right - ADD_WIDTH, anchor.bottom() + 4.0);
        Placed::new(ui, "workspace.explorer.add.layer", at, ADD_WIDTH, 0.0, None, &rows)
    };
    let under = from(anchor.right());
    let own = if under.m.intersects(anchor) { from(anchor.left() - 4.0) } else { under };
    let m = own.m;
    let button = widgets::egui_id(ADD);
    let elsewhere = ui.memory(|m| m.focused()).is_some_and(|id| id != button);
    let keys = match (menu.fresh, elsewhere) {
        (true, _) => MenuKeys::default(),
        (false, true) => MenuKeys { escape: ui.input(|i| i.key_pressed(egui::Key::Escape)), ..MenuKeys::default() },
        (false, false) => MenuKeys::take(ui),
    };
    if pressed_beside(ui, &menu, m) && pressed_beside(ui, &menu, anchor) {
        return;
    }
    let does = match turn(ui, &mut menu, &own, None, keys) {
        Turn::Stays => None,
        Turn::Closes => return,
        Turn::Does(id) => Some(id),
    };
    if elsewhere {
        menu.mark = Mark::Nowhere;
    }
    let clicked = ux::overlay(ui, own.layer, m, |ui| {
        let paint = ui.painter().clone();
        ux::shadow(&paint, m, 8.0, p.shadow);
        paint.rect_filled(m, 8.0, p.surface);
        paint.rect_stroke(m, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        menu_rows(shell, ui, p, &own, &menu)
    });
    if let Some(row) = rows.iter().find(|row| menu.marks(&row.id)) {
        ui.ctx().accesskit_node_builder(button, |node| node.set_active_descendant(widgets::egui_id(&row.id).accesskit_id()));
    }
    let does = clicked.or_else(|| rows.iter().position(|row| Some(&row.id) == does.as_ref()));
    if let Some(offer) = does.and_then(|i| offers.get(i)) {
        add(shell, offer.key);
    } else {
        shell.explorer.menu = Some(menu);
    }
}

pub(crate) fn delete_dialog(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette) {
    let asked = shell.explorer.asked.take();
    let Some(d) = shell.explorer.delete.clone() else { return };
    let now = shell.frames;
    let same = asked.filter(|a| a.question == d && now <= a.last.saturating_add(1));
    let since = same.map_or(now, |a| a.since);
    let window = ui.ctx().content_rect();
    let p = *p;
    let title = fmt(&tr("Delete {name} from the model?"), &[("name", &d.name)]);
    let lines = delete_lines(&d);
    let area = egui::Area::new(widgets::egui_id("workspace.explorer.delete")).role(egui::accesskit::Role::Dialog).accessible_name(title.as_str());
    area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        let paint = ui.painter().clone();
        paint.rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, widgets::egui_id("workspace.explorer.delete.veil"));
        ui.ctx().accesskit_node_builder(widgets::egui_id("workspace.explorer.delete"), |node| node.set_description(lines.join(" ")));
        delete_dialog_body(shell, ui, &p, &paint, window, (&title, &lines, &d), since);
    });
    if shell.explorer.delete.is_some() {
        shell.explorer.asked = Some(Asked { question: d, since, last: now });
    }
}

fn delete_lines(d: &Delete) -> Vec<String> {
    let (diagrams, one) = (d.diagrams as u64, d.ids.len() < 2);
    let mut lines: Vec<String> = Vec::new();
    if diagrams > 0 {
        lines.push(match one {
            true => trn("It disappears from {n} diagram.", "It disappears from {n} diagrams.", diagrams),
            false => trn("They disappear from {n} diagram.", "They disappear from {n} diagrams.", diagrams),
        });
    }
    lines.extend(d.consequences.iter().chain(&d.removal.along).cloned());
    let mut moved: Vec<(&HandsTo, Vec<&str>)> = Vec::new();
    for h in d.hands_to.iter().filter(|h| h.held) {
        match moved.iter_mut().find(|(first, _)| (first.to_id, first.rest) == (h.to_id, h.rest)) {
            Some((_, names)) => names.push(&h.name),
            None => moved.push((h, vec![&h.name])),
        }
    }
    let hands_up = !moved.is_empty();
    for (HandsTo { to, rest, .. }, names) in moved {
        let n = names.len() as u64;
        let line = match (one, rest) {
            (true, _) => tr("What it holds moves to {parent}."),
            (false, false) => trn("What {names} holds moves to {parent}.", "What {names} hold moves to {parent}.", n),
            (false, true) => trn("What else {names} holds moves to {parent}.", "What else {names} hold moves to {parent}.", n),
        };
        lines.push(fmt(&line, &[("names", &names.join(", ")), ("parent", to)]));
    }
    if d.takes {
        lines.push(match (one, hands_up) {
            (true, _) => tr("What it holds goes with it."),
            (false, false) => tr("What they hold goes with them."),
            (false, true) => tr("What the others hold goes with them."),
        });
    }
    lines.extend(d.removal.handed_up.iter().cloned());
    lines
}

fn delete_dialog_body(
    shell: &mut Shell,
    ui: &mut egui::Ui,
    p: &Palette,
    paint: &egui::Painter,
    window: Rect,
    (title, lines, d): (&str, &[String], &Delete),
    since: u64,
) {
    const ABOVE: f32 = 58.0;
    const BELOW: f32 = 52.0;
    let width = 440.0_f32.min(window.width() - 32.0);
    let wrapped = |line: &String| ux::galley_rows(paint, line, types::UI, p.text_secondary, Some(width - 40.0), usize::MAX);
    let said: Vec<std::sync::Arc<egui::Galley>> = lines.iter().map(wrapped).collect();
    let tall = |g: &egui::Galley| g.size().y + 1.0;
    let words = said.iter().map(|g| tall(g)).sum::<f32>();
    let room = words.min((window.height() - 32.0 - ABOVE - BELOW).max(0.0));
    let dialog = Rect::from_center_size(window.center(), vec2(width, ABOVE + room + BELOW));
    ux::shadow(paint, dialog, 10.0, p.shadow);
    paint.rect_filled(dialog, 10.0, p.surface);
    paint.rect_stroke(dialog, 10.0, Stroke::new(1.0, p.dialog_edge), StrokeKind::Inside);
    ux::text(paint, dialog.min + vec2(20.0, 20.0), title, types::CARD_TITLE, p.text, Some(width - 40.0));
    let place = Rect::from_min_size(dialog.min + vec2(20.0, ABOVE), vec2(width - 40.0, room));
    let mut body = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(egui::Layout::top_down(egui::Align::Min)));
    body.set_clip_rect(place.expand2(vec2(16.0, 0.0)).intersect(ui.clip_rect()));
    body.spacing_mut().scroll = egui::style::ScrollStyle::floating();
    let scroll = egui::ScrollArea::vertical().id_salt(("workspace.explorer.delete.body", since));
    let scroll = scroll.min_scrolled_height(0.0).max_height(room).auto_shrink([false, false]);
    let page = |i: &mut egui::InputState| {
        f32::from(crate::actions::take_alone(i, egui::Key::PageUp)) - f32::from(crate::actions::take_alone(i, egui::Key::PageDown))
    };
    let by = ui.input_mut(page) * (room - 2.0 * types::UI.line).max(types::UI.line);
    scroll.show(&mut body, |ui| {
        let (all, _) = ui.allocate_exact_size(vec2(place.width(), words), Sense::hover());
        let paint = ui.painter().clone();
        let mut y = all.top();
        for (i, (line, g)) in lines.iter().zip(said).enumerate() {
            let (r, next) = (Rect::from_min_size(pos2(all.left(), y), g.size()), y + tall(&g));
            widgets::name_text(ui.interact(r, widgets::egui_id(&format!("workspace.explorer.delete.line.{i}")), Sense::hover()), line);
            paint.galley(r.min, g, p.text_secondary.into());
            y = next;
        }
        if by != 0.0 {
            ui.scroll_with_delta(vec2(0.0, by));
        }
    });
    let mut x = dialog.right() - 20.0;
    let mut buttons = vec![("workspace.explorer.delete.confirm", tr("Delete"), true), ("workspace.explorer.delete.cancel", tr("Cancel"), false)];
    if !d.nodes.is_empty() {
        buttons.push(("workspace.explorer.delete.unplace", tr("Remove from this diagram only"), false));
    }
    for (id, label, primary) in buttons {
        let ink = if primary { p.on_accent } else { p.text };
        let g = ux::galley(paint, &label, types::SMALL, ink, None);
        let b = Rect::from_min_max(pos2(x - g.size().x - 24.0, dialog.bottom() - 48.0), pos2(x, dialog.bottom() - 20.0));
        paint.rect_filled(b, 6.0, if primary { p.danger } else { p.field });
        paint.galley(b.min + vec2(12.0, (b.height() - g.size().y) / 2.0), g, ink.into());
        if control(shell, ui, id, "button", b, true).accessible_name(label).clicked() {
            shell.explorer.delete = None;
            if id != "workspace.explorer.delete.cancel" {
                hush(shell);
            }
            if primary {
                confirm(shell, d);
            } else if id == "workspace.explorer.delete.unplace"
                && let Err(e) = run(shell, "diagram.unplace", json!({ "nodes": d.nodes.iter().map(Uuid::to_string).collect::<Vec<_>>() }))
            {
                shell.canvas.notice = Some(e);
            }
            return;
        }
        x = b.left() - 8.0;
    }
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        shell.explorer.delete = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_names_skip_what_is_taken_whatever_the_case() {
        assert_eq!(fresh_name("Schema", std::iter::empty(), false).as_deref(), Some("Schema 1"));
        assert_eq!(fresh_name("Schema", ["schema 1".to_string(), "Other".to_string()].into_iter(), false).as_deref(), Some("Schema 2"));
        assert_eq!(fresh_name("column", ["column_1".to_string(), "column_2".to_string()].into_iter(), true).as_deref(), Some("column_3"));
        assert_eq!(fresh_name("Table", (1..=10_000u32).map(|n| format!("Table {n}")), false), None);
    }

    fn row(id: &str, live: bool) -> MenuRow {
        MenuRow { id: id.into(), label: String::new(), detail: String::new(), live, deletes: false, why: None, icon: None }
    }

    fn after(menu: &Menu, rows: &[MenuRow], list: &[MenuRow]) -> (bool, Mark) {
        let mut menu = menu.clone();
        egui::__run_test_ui(|ui| {
            let [own, sub] = [rows, list].map(|rows| Placed::new(ui, "", egui::Pos2::ZERO, CONTEXT_WIDTH, 0.0, None, rows));
            assert!(matches!(turn(ui, &mut menu, &own, Some(&sub), MenuKeys::default()), Turn::Stays));
        });
        (menu.list, menu.mark)
    }

    #[test]
    fn a_menu_marks_nothing_once_its_marked_row_is_gone() {
        let actor = format!("{NEW}.actor");
        let mut menu = Menu::new(MenuOf::Row { target: Uuid::parse("019a2bc3-2280-7000-8000-000000000012").unwrap(), at: egui::Pos2::ZERO }, true);
        (menu.fresh, menu.list) = (false, true);
        let rows = |new: bool| vec![row(NEW, new), row("rename", true)];
        for mark in [NEW, actor.as_str()] {
            menu.mark = Mark::On(mark.into());
            let list = [row(&actor, true)];
            assert_eq!(after(&menu, &rows(true), &list), (true, menu.mark.clone()), "{mark}: nothing changed");
            assert_eq!(after(&menu, &rows(false), &list), (false, Mark::Nowhere), "{mark}: New is grey");
            assert_eq!(after(&menu, &rows(true)[1..], &[]), (false, Mark::Nowhere), "{mark}: New is gone");
        }
        for list in [vec![row(&actor, false)], vec![]] {
            assert_eq!(after(&menu, &rows(true), &list), (true, Mark::Nowhere), "{} left", list.len());
        }
    }
}
