//! The Models explorer (slice W2 of the workspace chrome, from the design's page 03 frames and
//! the cards "Models + menu" and "First schema named in place"): the tree of the open project's
//! model over the session's store, each notation's top elements in the model's order with the
//! rows its notation puts under them (their skills and the elements they hold, and those elements'
//! own; `notation_ui`). A click selects through `view.select`, the `+` adds what the selection's
//! notation offers and opens the name for typing in place, Enter or F2 renames, Delete removes
//! through `element.remove` after a dialog when other things go with it or a diagram shows it. The
//! filter narrows the rows to the names that contain it, whatever its capitals and accents. Every
//! change goes through the engine, so undo and redo cover it.
//!
//! The geometry is the design's: rows 34 px apart from y 119, a level 13 px deeper than its
//! parent, the chevron at x 13, the icon at x 31 and the name at x 53 of the first level, the
//! selected row filled from x 8 to the column's right edge.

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
use crate::notation_ui::{Added, NotationUi, Offer};
use crate::ux::{self, Palette, icons, types};
use crate::{Shell, widgets};

/// The first row's name baseline, the pitch between rows, a row's hit height, the indent per level.
const FIRST_ROW: f32 = 119.0;
const ROW: f32 = 34.0;
const ROW_HEIGHT: f32 = 32.0;
const INDENT: f32 = 13.0;
/// The most rows the tree draws: a model past this size gets the filter, not a longer list.
const MAX_ROWS: usize = 2000;

/// The question on the screen, by the frames that drew it.
#[derive(Debug, Clone, PartialEq)]
struct Asked {
    question: Delete,
    /// The first of them, by which its words have a scroll of their own: they start at their top.
    since: u64,
    last: u64,
}

/// What the explorer keeps between frames: nothing the model holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    /// The rows opened; everything else is folded, so a large model shows its top rows first and
    /// the user drills in.
    pub expanded: BTreeSet<Uuid>,
    /// The selection whose rows above it were last opened for it, so one made on the canvas or
    /// in the panels shows in the tree once, and folding them again stays folded.
    pub revealed: Option<Uuid>,
    /// The filter field's text.
    pub filter: String,
    /// A name being typed in place.
    pub rename: Option<Rename>,
    /// The menu that is open: the `+`'s or a row's own, never both.
    pub menu: Option<Menu>,
    /// The removal waiting for the dialog's answer.
    pub delete: Option<Delete>,
    /// The question on the screen.
    asked: Option<Asked>,
    /// Whether the tree has the keyboard.
    pub focused: bool,
    /// The element whose row the tree's keys act on: the one selected when the tree lists it, and still when its
    /// row is folded or filtered away after that. None while the tree has no row for what is selected, as for a
    /// note and a line ([`State::has_keys`]).
    on: Option<Uuid>,
    /// The Enter or Space that gave it the keyboard ([`take_keys`]) or opened or closed something in it
    /// ([`State::takers`]), while that is held down. `workspace::show` takes what it repeats out of each frame
    /// before anything reads a key. Only an open menu has to tell a repeat from a press ([`anew`]).
    pub(crate) pressed: widgets::HeldPress,
    /// The last refusal of an add or a removal, shown under the tree until the next action.
    pub notice: Option<String>,
    /// Whether the last frame drew Models, so a refusal is said where it can be read.
    pub(crate) drawn: bool,
    /// A row being dragged towards the canvas, and where one was let go this frame, for the
    /// canvas to place (slice S7).
    pub dragging: Option<Uuid>,
    pub dropped: Option<(Uuid, egui::Pos2)>,
    /// How far the tree is scrolled, and the row it last brought into view.
    pub scroll: TreeScroll,
    /// The rows last worked out, kept while what they are worked out from reads the same.
    listed: Option<Arc<Listed>>,
}

/// The tree's rows and the rows that can open, worked out by the notations (where their list
/// starts and how many) from the model at one state (the session's revision and how many changes
/// its store has applied) in a language, with the rows opened and the filter: a frame over the
/// model as it was builds no row (AR-900).
#[derive(Debug, PartialEq)]
struct Listed {
    at: ((usize, usize), archforge_engine::Revision, u64, &'static str),
    expanded: BTreeSet<Uuid>,
    filter: String,
    rows: Vec<Row>,
    folds: Vec<Uuid>,
    /// Whether every row that can open is open.
    all_open: bool,
}

impl State {
    /// What takes the keys before the tree does: whether a menu is open, and the name being typed. A key that
    /// opens or closes one of them has done what it was pressed for: held down, it neither keeps the name it
    /// opened nor opens that or the menu again.
    pub(crate) fn takers(&self) -> (bool, Option<Uuid>) {
        (self.menu.is_some(), self.rename.as_ref().map(|name| name.target))
    }

    /// Whether the keys are the tree's alone, though the canvas had them before: while a menu of Models is open,
    /// and from a click in Models on, as long as what is selected has a row there for them to act on.
    pub(crate) fn has_keys(&self) -> bool {
        self.menu.is_some() || (self.focused && self.on.is_some())
    }

    /// Whether the `+`'s menu is open.
    pub fn adding(&self) -> bool {
        self.menu.as_ref().is_some_and(|menu| menu.of == MenuOf::Add)
    }

    /// The element whose row's own menu is open.
    pub fn row_menu(&self) -> Option<Uuid> {
        match self.menu.as_ref()?.of {
            MenuOf::Row { target, .. } => Some(target),
            MenuOf::Add => None,
        }
    }
}

/// The rows of the model `shell` shows and the rows that can open, worked out again only when the
/// model, the language, the rows opened or the filter changed since they last were.
fn listed(shell: &mut Shell) -> Option<Arc<Listed>> {
    let s = shell.session.as_ref()?;
    let (state, uis) = (&shell.explorer, shell.notation_uis);
    let at = ((uis.as_ptr().addr(), uis.len()), s.token(), s.doc().changes(), crate::i18n::language());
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

/// A tree's scroll: how far its rows are moved up, and the row last brought into view, so a row
/// newly selected (by the keys, on the canvas or in Properties) is shown once, and the wheel is
/// free again after; and, for a tree whose rows take the keyboard, what had it when the tree last
/// drew (AR-478); and how much of the tree showed then.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TreeScroll {
    pub offset: f32,
    view: f32,
    pub followed: Option<Uuid>,
    pub held: Option<egui::Id>,
}

/// How much of a tree shows, below its first row at `first`: what `scroll_tree` scrolls by.
fn tree_view(tree: Rect, first: f32, pitch: f32) -> f32 {
    (tree.bottom() - first - 8.0).max(pitch)
}

/// Scrolls `state` so that the row `i` of rows `pitch` apart shows whole in a `view` as tall.
fn into_view(state: &mut TreeScroll, i: usize, pitch: f32, view: f32) {
    let top = i as f32 * pitch;
    if top < state.offset {
        state.offset = top;
    } else if top + pitch > state.offset + view {
        state.offset = top + pitch - view;
    }
}

/// The row of `rows` rows `pitch` apart that Page Up, Page Down, Home or End moves to from the row
/// `at` (AR-478): the last row whose top is at or above where [`crate::version_details::page_keys`]
/// takes `at`'s top, going down, or the first at or below it, going up; a page is the `view` less a
/// row, and at least a row. A key that goes nowhere, Home on the first row, gives `at`, which the
/// caller reveals all the same. None when no such key was pressed: none was taken from the events.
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

/// The row a page key selects in a tree of `rows` rows with nothing selected: End the last, Home,
/// Page Up and Page Down the first, as ↑ and ↓ do; none in an empty tree, which takes no key.
fn first_or_last(ui: &egui::Ui, rows: usize) -> Option<usize> {
    let last = rows.checked_sub(1)?;
    let mut to = 1.0;
    crate::version_details::page_keys(ui, &mut to, 1.0);
    (to != 1.0).then_some(if to == f32::MAX { last } else { 0 })
}

/// A tree whose rows take the keyboard follows it (AR-478), before the rows are drawn: while a row
/// has the keyboard, Page Up, Page Down, Home and End move it to another row, and the row, or a
/// control of it, that the keyboard has come to since the tree last drew, by Tab or a screen reader,
/// or that these keys went to, is brought whole into view. A click gives a row no keyboard. The tree
/// has `rows` rows `pitch` apart, from `first` in `tree`; `ids` gives a row's id, then its controls'.
/// Only the rows the tree last drew are asked for theirs, as only they keep the keyboard, unless it
/// moved since: a screen reader may give it to a row it read before (AR-900).
pub(crate) fn follow_keys(ui: &egui::Ui, rows: usize, ids: impl Fn(usize) -> Vec<egui::Id>, place: (Rect, f32, f32), state: &mut TreeScroll) {
    let ((tree, first, pitch), mut now) = (place, ui.memory(|m| m.focused()));
    let view = tree_view(tree, first, pitch);
    // The row holding the keyboard, and whether the row itself does rather than one of its controls.
    let holding = |within: std::ops::Range<usize>| {
        let now = now?;
        within.into_iter().find_map(|i| ids(i).iter().position(|id| *id == now).map(|part| (i, part == 0)))
    };
    // The rows drawn, a few beyond either edge as the rows that Tab and Shift+Tab reach are.
    let drawn = ((state.offset / pitch).floor() as usize).saturating_sub(3)..(((state.offset + view) / pitch).ceil() as usize + 3).min(rows);
    let held = holding(drawn).or_else(|| if now == state.held { None } else { holding(0..rows) });
    let to = held.filter(|(_, row)| *row).and_then(|(at, _)| paged(ui, at, rows, pitch, view));
    if let Some(to) = to {
        let id = ids(to)[0];
        ui.memory_mut(|m| m.request_focus(id));
        now = Some(id);
    }
    // A page key reveals where it went even when the keyboard was there already; the wheel moves
    // nothing, so the tree follows only a move.
    let moved = now != std::mem::replace(&mut state.held, now);
    if let Some(i) = to.or(held.map(|(i, _)| i).filter(|_| moved)) {
        into_view(state, i, pitch, view);
    }
}

/// After a tree's rows have drawn: Tab hands the keyboard on as the rows are laid out, so when it
/// moved during the frame the next one is asked for, in which [`follow_keys`] brings it into view.
pub(crate) fn keys_moved(ui: &egui::Ui, state: &TreeScroll) {
    if ui.memory(|m| m.focused()) != state.held {
        ui.ctx().request_repaint();
    }
}

/// Scrolls a tree of `rows` rows `pitch` apart whose first row sits at `first` inside `tree`,
/// with `tail` points after the last: the wheel over it, the row `follow` (its index and id) into
/// view when it is newly selected, the offset kept within the content, and a thin thumb at the
/// edge while the rows overflow. Gives the offset to draw the rows at.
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
        // The tree got shorter, as over a refusal: the selected row, when any of it showed, still does.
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

/// The menu open in Models, with the one mark there is for all of it. The mark is on a row that can be
/// picked, or nowhere, and the drawing, Enter, → and a screen reader take it from here. The last input
/// decides where it is (`turn`): an arrow moves it, a pointer that moves onto a row takes it there, one
/// that rests does not.
#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    of: MenuOf,
    /// Whether the list of a row's New ▸ is open beside it.
    list: bool,
    mark: Mark,
    /// Whether it opened in this frame. It reads its keys and the pointer from the next one on, so the press
    /// that opened it does nothing in it.
    fresh: bool,
}

/// What a menu of Models is of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MenuOf {
    /// The `+`, whose menu opens under it.
    Add,
    /// The row of `target`, whose own menu opens at `at` (AR-132, D1).
    Row { target: Uuid, at: egui::Pos2 },
}

/// The marked row of a menu, by its id, as what an agent changes moves the rows and takes some away.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Mark {
    Nowhere,
    /// On the first row that can be picked, once the rows are known, where the keys open a menu: nowhere if
    /// that row deletes, so that Enter right after never does.
    First,
    On(String),
}

impl Menu {
    /// The menu of `of` as it opens, by the keys with its [first](Mark::First) row marked or by the pointer with
    /// none.
    pub(crate) fn new(of: MenuOf, by_keys: bool) -> Self {
        Self { of, list: false, mark: if by_keys { Mark::First } else { Mark::Nowhere }, fresh: true }
    }

    /// Whether the row with the id `id` is the marked one.
    fn marks(&self, id: &str) -> bool {
        matches!(&self.mark, Mark::On(on) if on == id)
    }
}

/// A name being typed in place: the element, the text so far, whether the element was just made
/// (its default name is then selected, so typing replaces it), and a refusal in plain words, if any.
#[derive(Debug, Clone, PartialEq)]
pub struct Rename {
    pub target: Uuid,
    /// The name it was opened with.
    was: String,
    pub text: String,
    pub fresh: bool,
    pub refused: Option<String>,
    /// True until the field has taken the keyboard once.
    pub opened: bool,
}

impl Rename {
    fn new(target: Uuid, text: String, fresh: bool) -> Self {
        Self { target, was: text.clone(), text, fresh, refused: None, opened: true }
    }

    /// A name just made, selected whole so typing replaces it.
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

/// A row's name opened for typing in place: the element's own name, as its rename command takes it,
/// never the row's label, which may say more (an object's `don : Person`).
fn rename_of(shell: &Shell, row: &Row) -> Rename {
    let name = shell.session.as_ref().map(|s| name_of(s.doc(), row.obj)).unwrap_or_default();
    Rename::new(row.id, name, false)
}

/// The model's members each notation lists at the top, with their notation, in the model's order.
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

/// The tree's rows for the store, the opened rows and the filter: a filter shows the rows whose
/// name holds it and their ancestors, all open.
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

/// What `+` offers at the selection, the first being the default: what the selection's notation
/// adds there, or what every notation adds at the model's root.
fn offers(uis: &[&'static dyn NotationUi], store: &Store, selection: Option<Obj>) -> Vec<(&'static dyn NotationUi, Offer)> {
    match selection.and_then(|o| crate::notation_ui::of(uis, store, o)) {
        Some(ui) => ui.offers(store, selection).into_iter().map(|o| (ui, o)).collect(),
        None => uis.iter().flat_map(|ui| ui.offers(store, None).into_iter().map(move |o| (*ui, o))).collect(),
    }
}

/// What the `+` menu offers with what is selected now.
fn addable(shell: &Shell) -> Vec<Offer> {
    let Some(session) = shell.session.as_ref() else { return Vec::new() };
    offers(shell.notation_uis, session.doc(), selected(shell)).into_iter().map(|(_, offer)| offer).collect()
}

/// Runs a command on the open project's session; a refusal comes back in Properties' plain words
/// ([`crate::panels::refusal`]), never with the command's id or the engine's own wording.
pub(crate) fn run(shell: &mut Shell, id: &str, params: serde_json::Value) -> Result<serde_json::Value, String> {
    crate::panels::run(shell, id, params)
}

fn selected(shell: &Shell) -> Option<Obj> {
    shell.session.as_ref().and_then(|s| s.view().selection.first().copied())
}

fn select(shell: &mut Shell, id: Option<Uuid>) {
    shell.explorer.on = id;
    let ids: Vec<String> = id.into_iter().map(|u| u.to_string()).collect();
    let _ = run(shell, "view.select", json!({ "ids": ids }));
}

/// Says why something was refused: at the foot of Models, or over the canvas while Models is not
/// drawn, as when the canvas's own Delete from the model is refused with the explorer folded away.
fn refuse(shell: &mut Shell, why: String) {
    if shell.explorer.drawn {
        shell.explorer.notice = Some(why);
    } else {
        shell.canvas.notice = Some(why);
    }
}

/// Takes back what [`refuse`] said, wherever it said it, as the next add, removal or drop starts.
fn hush(shell: &mut Shell) {
    shell.explorer.notice = None;
    shell.canvas.notice = None;
}

/// Draws `words`, why something was refused, at the foot of an explorer's `tree` and has a screen
/// reader say them as the status `id`: wrapped to as many lines as they need, so what to do about it
/// can be read, and cut only where the tree would keep no whole row of `pitch`. Gives the tree what
/// is above them.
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

/// Whether [`refusal_at_foot`] says `words` whole at the foot of `tree` with `rows` of its rows, each
/// of `pitch`, left above them.
pub(crate) fn refusal_fits(ui: &egui::Ui, p: &Palette, words: &str, tree: Rect, pitch: f32, rows: f32) -> bool {
    refusal_lines(ui, p, words, tree, usize::MAX).size().y <= refusal_room(tree, pitch * rows)
}

/// A refusal's `words` as [`refusal_at_foot`] wraps them for `tree`, in `n` lines at most.
fn refusal_lines(ui: &egui::Ui, p: &Palette, words: &str, tree: Rect, n: usize) -> std::sync::Arc<egui::Galley> {
    ux::galley_rows(ui.painter(), words, types::CAPTION, p.amber, Some((tree.width() - 32.0).max(0.0)), n)
}

/// How tall a refusal at the foot of `tree` may be with `rows` of height left above it: the tree
/// starts 12 above its first row and keeps 8 below its last (`tree_view`).
fn refusal_room(tree: Rect, rows: f32) -> f32 {
    tree.height() - (12.0 + rows + 8.0) - 20.0
}

/// Adds what the offer `key` names at the selection with a fresh default name, selects it and
/// opens its name for typing; the rows it sits under open, and the filter goes, so it is listed.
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

/// Commits a name typed in place through the element's rename command, if the person changed it
/// ([`archforge_shell_api::editing::retyped`]); a refusal stays with the field.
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
    // A refusal the notation says in the user's words comes first, and nothing runs.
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

/// Whether the notation of `obj` renames it in place, so its row opens its name for typing.
fn renames(shell: &Shell, obj: Obj) -> bool {
    !shell.looking_only()
        && shell.session.as_ref().is_some_and(|s| {
            let store = s.doc();
            crate::notation_ui::of(shell.notation_uis, store, obj).is_some_and(|ui| ui.rename(store, obj).is_some())
        })
}

/// Removes the selection: at once when nothing else goes with it and no diagram shows it, else
/// after the dialog, which asks what the canvas's Delete from the model asks ([`Delete::of`]). An
/// element that hands what it holds up goes at once when nothing goes with it, its toast saying where
/// and counting what moved and went. What the model does not remove is said, not removed.
pub fn remove_selection(shell: &mut Shell) {
    if shell.looking_only() {
        return;
    }
    hush(shell);
    let Some(obj) = selected(shell) else { return };
    let uis = shell.notation_uis;
    let Some(session) = shell.session.as_mut() else { return };
    if session.doc().class_of(obj).ok() == Some(archforge_core::SKILL) {
        // A skill is removed from the Skills tab (slice W3), not from the tree.
        return;
    }
    let asked = match Delete::of(uis, session, &[obj], Vec::new()) {
        Ok(asked) => asked,
        Err(why) => return refuse(shell, why),
    };
    // What goes with it, as its notation says it: removing it is never silent (AR-135). What it holds
    // may move up to its parent instead (an element nested in another): then the toast says where.
    let store = session.doc();
    let alone = asked.diagrams == 0 && !crate::notation_ui::of(uis, store, obj).is_some_and(|u| u.has_children(store, obj));
    if asked.consequences.is_empty() && (!asked.takes || alone) {
        carry_out(shell, &asked);
    } else {
        shell.explorer.delete = Some(asked);
    }
}

/// Carries out the removal `d` the person said yes to. Where the model has changed since it was asked, by
/// an agent say, it is worked out anew: where it does something else by now, though it may read the same,
/// the dialog says that and nothing is removed.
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

/// Removes what `d` names from the model, as one undo step. One element is said to be gone where the
/// removal changed something else, where something it alone made up went with it, or where it hands up
/// what it held; several always are, counted, with what of the notation's own went with them, as
/// nothing on screen shows how many they were.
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

/// The toast once `name` was removed, which hands up what it holds, as `moved` says when it handed up
/// anything: that it went, and where what it held went, then how many diagrams moved there and how
/// many relationships went, as `element.remove` counted them in its `answer` (`moved_diagrams`,
/// `relationships`), each said only when there is one.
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

/// Shows `text`, what a removal did, as the toast, with Undo.
fn removal_toast(shell: &mut Shell, text: String) {
    let undo_label = shell.session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
    shell.canvas.toast = Some(crate::canvas::Toast { text, until: shell.frames.saturating_add(300), undo_label });
}

/// Drops what the store no longer has, so a rename or a dialog never points at a gone element.
pub fn retain_valid(state: &mut State, store: &Store) {
    if state.rename.as_ref().is_some_and(|r| store.by_uuid(r.target).is_none()) {
        state.rename = None;
    }
    if state.rename.is_none() && state.delete.is_none() {
        // Nothing waits for the keyboard: a notice is cleared on the next action, not here.
    }
    if state.delete.as_ref().is_some_and(|d| d.ids.iter().any(|i| store.by_uuid(*i).is_none())) {
        state.delete = None;
    }
    state.expanded.retain(|id| store.by_uuid(*id).is_some());
}

/// Opens a folded row, folds an open one.
fn toggle(state: &mut State, row: &Row) {
    if row.expanded {
        state.expanded.remove(&row.id);
    } else {
        state.expanded.insert(row.id);
    }
}

/// Every row that can open.
fn foldable(uis: &[&'static dyn NotationUi], store: &Store) -> Vec<Uuid> {
    tops(uis, store).into_iter().flat_map(|(top, ui)| ui.foldable(store, top)).filter_map(|o| uuid_of(store, o)).collect()
}

/// Opens the rows the selected element sits under, once per selection, so its row shows.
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

/// The rows to open so that the row of `o` shows; none where Models has no row for it, as for a kind of
/// element that no notation lists there, or none among the most it draws with these alone open.
pub(crate) fn way_to(uis: &[&'static dyn NotationUi], store: &Store, o: Obj) -> Option<BTreeSet<Uuid>> {
    let above = crate::notation_ui::of(uis, store, o)?.parents(store, o);
    let state = State { expanded: above.into_iter().filter_map(|x| uuid_of(store, x)).collect(), ..State::default() };
    rows(uis, store, &state).iter().any(|row| row.obj == o).then_some(state.expanded)
}

/// Shows the element `id` in Models: it opens there with `id` selected and, where Models has a row for it,
/// that row in sight ([`to_row`]), with no filter. A name open there is written as Enter writes it, and
/// closes; refused, it is dropped.
pub(crate) fn show(shell: &mut Shell, id: Uuid) {
    commit_rename(shell);
    shell.explorer.rename = None;
    shell.state.show_explorer(crate::state::Explorer::Models);
    crate::editing::select(shell, vec![id]);
    if bring(shell, id, false) {
        shell.explorer.menu = None;
    }
}

/// Has Models show the row of the element selected as for one newly selected, the next time it draws: the rows
/// above it open and it scrolls into sight, though it was selected already. The filter stays as the person
/// typed it, also where it hides the row, so this is for an element that shows elsewhere; [`to_row`] is for one
/// that only Models shows.
pub(crate) fn reveal_again(shell: &mut Shell) {
    shell.explorer.revealed = None;
    shell.explorer.scroll.followed = None;
    shell.explorer.on = None;
}

/// Brings the row of the element `id` into sight for when Models shows, whatever was folded or scrolled
/// away since it was selected; a filter that hides it goes. Gives whether Models has a row for it
/// ([`way_to`]).
pub(crate) fn to_row(shell: &mut Shell, id: Uuid) -> bool {
    bring(shell, id, true)
}

/// [`to_row`], the filter kept where it leaves the row in only if `filtered` says so.
fn bring(shell: &mut Shell, id: Uuid, filtered: bool) -> bool {
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return false };
    let Some((o, way)) = store.by_uuid(id).and_then(|o| Some((o, way_to(shell.notation_uis, store, o)?))) else { return false };
    let state = &mut shell.explorer;
    let listed = |state: &State| rows(shell.notation_uis, store, state).iter().any(|row| row.obj == o);
    state.expanded.extend(way.iter().copied());
    if !filtered || !listed(state) {
        state.filter.clear();
    }
    // Past the most rows Models draws with all that is open, it shows with the rest folded.
    if !listed(state) {
        state.expanded = way;
    }
    // Brought into view again though it was the last row that was, as the wheel may have taken it away.
    state.scroll.followed = None;
    true
}

/// Gives the tree the keys, as a click on a row does, from `control`, which the person pressed. What the Enter
/// or Space that pressed it repeats while it is held down is for no row: it would open the name of the one
/// selected.
pub(crate) fn take_keys(shell: &mut Shell, ui: &egui::Ui, control: egui::Id) {
    ui.memory_mut(|m| m.surrender_focus(control));
    shell.explorer.focused = true;
    shell.explorer.pressed = widgets::HeldPress::now(ui.ctx());
}

/// Draws the Models explorer into `r`: the title with `+`, the filter field, the tree.
pub fn draw(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, r: Rect) {
    let paint = ui.painter().clone();
    let at = |x: f32, y: f32| r.min + vec2(x, y);
    // A drop the canvas did not take last frame is gone.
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
    // Enter is the menu's while that is open, though the button has the keyboard, and what a held Space repeats
    // does not close it.
    let (enter, space) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Space)));
    let repeats = space && !ui.input(|i| anew(i, egui::Key::Space));
    if plus.clicked() && !(adding && (enter || repeats)) {
        shell.explorer.menu = (!adding).then(|| Menu::new(MenuOf::Add, enter || space));
    }
    // So the arrows walk the open menu and take the keyboard nowhere, and Escape leaves it on the button.
    let kept = egui::EventFilter { escape: adding, horizontal_arrows: adding, vertical_arrows: adding, tab: false };
    ui.memory_mut(|m| m.set_focus_lock_filter(plus.id, kept));
    // Before the rows are listed, so an element just selected, as one an agent adds is, has its row in
    // this frame.
    let selected_obj = selected(shell);
    if let Some(store) = shell.session.as_ref().map(|s| s.doc()) {
        reveal(shell.notation_uis, &mut shell.explorer, store, selected_obj);
    }
    // Expand all, or Collapse all once every row is open; a filter opens everything it shows.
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
    // The keys act only when no name was open at the frame's start: the Enter that commits a name
    // must not open the next one.
    let typing_at_start = shell.explorer.rename.is_some();
    // Why something was refused, at the foot; the tree ends above it, so it covers no row.
    let notice = shell.explorer.notice.clone();
    let tree = Rect::from_min_max(at(0.0, FIRST_ROW - 12.0), r.max);
    let tree = refusal_at_foot(ui, p, &mut shell.registry, "workspace.explorer.notice", notice.as_deref(), tree, ROW);
    // The filter typed and the rows opened or folded this frame show in it.
    let listed = listed(shell);
    let rows = listed.as_deref().map_or(&[][..], |l| &l.rows);
    if rows.is_empty() {
        let empty = if Typed::trimmed(&shell.explorer.filter).is_empty() { tr("Nothing in the model yet") } else { tr("Nothing matches the filter") };
        ux::text(&paint, at(36.0, FIRST_ROW), &empty, types::SMALL, p.text_muted, Some((r.width() - 52.0).max(0.0)));
    }
    // A name open on a row the tree does not list (filtered out, or past the most rows drawn) is
    // committed, so the keys never go dead.
    if let Some(target) = shell.explorer.rename.as_ref().map(|r| r.target)
        && !rows.iter().any(|row| row.id == target)
    {
        commit_rename(shell);
        shell.explorer.rename = None;
    }
    if ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|pos| !r.contains(pos))) {
        shell.explorer.focused = false;
    }
    // A click on the tree's empty part takes the keyboard and clears the selection.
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
    // The rows scroll under the filter; a row newly selected is brought into view.
    let follow = selected_obj.and_then(|o| rows.iter().position(|row| row.obj == o).map(|i| (i, rows[i].id)));
    let id_selected = shell.session.as_ref().zip(selected_obj).and_then(|(s, o)| uuid_of(s.doc(), o));
    if follow.is_some() || shell.explorer.on != id_selected {
        shell.explorer.on = follow.map(|(_, id)| id);
    }
    let tail = if rows.len() >= MAX_ROWS { 40.0 } else { 12.0 };
    let wheel = !shell.explorer.adding() && shell.explorer.dragging.is_none();
    // A row, its arrow and its drag handle take the keyboard too, and the tree follows it (AR-478).
    let id = |row: &Row, part: &str| widgets::egui_id(&format!("workspace.explorer.row.{}{part}", row.id));
    let ids = |i: usize| ["", ".fold", ".drag"].map(|part| id(&rows[i], part)).to_vec();
    follow_keys(ui, rows.len(), ids, (tree, r.top() + FIRST_ROW, ROW), &mut shell.explorer.scroll);
    let offset = scroll_tree(ui, p, tree, r.top() + FIRST_ROW, rows.len(), ROW, tail, wheel, follow, &mut shell.explorer.scroll);
    let mut clip = ui.new_child(egui::UiBuilder::new().max_rect(tree));
    clip.set_clip_rect(tree);
    for (i, row) in rows.iter().enumerate() {
        let y = r.top() + FIRST_ROW + i as f32 * ROW - offset;
        // A row past either edge is laid out too, so that Tab and Shift+Tab reach it; only what
        // shows is listed.
        if y + ROW_HEIGHT + ROW < tree.top() || y - 7.0 - ROW > tree.bottom() {
            continue;
        }
        tree_row(shell, &mut clip, p, r, y, row, selected_obj == Some(row.obj));
    }
    keys_moved(ui, &shell.explorer.scroll);
    // A row dragged onto another row: what the drop means there (an element into another), its
    // target ringed while it is held over it.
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
            // The drop runs as the target's notation runs it (as its own Properties field for the same
            // move does, AR-568), and what that field refused before goes with a change that went.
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
    // Nor while a dialog is up: a modal one takes the keyboard from the row that had it, and Delete
    // pressed there must not reach the tree behind (AR-1014).
    let free = crate::actions::free(shell);
    let tree_keys = shell.explorer.focused && no_widget_has_keys && !typing_at_start && shell.explorer.rename.is_none() && free;
    // ⇧F10 opens the selected row's menu under it, as a right click does (D1); exactly, so not
    // with Alt or Control more (`consume_key` lets Alt through).
    let menu_keys = crate::actions::Keys { modifiers: egui::Modifiers::SHIFT, key: egui::Key::F10 };
    if tree_keys
        && ui.input_mut(|i| crate::actions::take(i, &menu_keys))
        && let Some(i) = selected_obj.and_then(|o| rows.iter().position(|row| row.obj == o))
    {
        let y = r.top() + FIRST_ROW + i as f32 * ROW - offset;
        let indent = f32::from(rows[i].depth) * INDENT;
        let at = pos2(r.left() + 53.0 + indent, y + ROW_HEIGHT - 6.0);
        shell.explorer.menu = Some(Menu::new(MenuOf::Row { target: rows[i].id, at }, true));
    }
    // A notation's menu that takes typing, Backspace, the arrows and Enter keeps them, as a picker
    // filtered as it is typed does.
    if tree_keys && shell.explorer.menu.is_none() && !was_open && !shell.notation_states.menu_takes_keys(shell.panels.menu) {
        keyboard(shell, ui, rows, selected_obj, tree_view(tree, r.top() + FIRST_ROW, ROW));
    }
    // A project that is only looked at offers none.
    if let Some(menu) = shell.explorer.menu.take().filter(|_| !shell.looking_only()) {
        match menu.of {
            MenuOf::Add => add_menu(shell, ui, p, add, menu),
            MenuOf::Row { target, at } => row_menu(shell, ui, p, (target, at), menu),
        }
    }
    drag_ghost(shell, ui, p, rows);
    // A drag whose row was not drawn when the button went up has ended all the same.
    if shell.explorer.dragging.is_some() && !ui.input(|i| i.pointer.primary_down()) {
        shell.explorer.dragging = None;
    }
    // One said or gone since it was laid out shows in the next frame.
    if shell.explorer.notice != notice {
        ui.ctx().request_repaint();
    }
}

/// The element being dragged, as a chip with its icon at the pointer above everything.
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

/// The filter field: a real text field narrowing the tree as it is typed.
fn filter_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, field: Rect) {
    let paint = ui.painter().clone();
    paint.rect_filled(field, 8.0, p.page);
    paint.rect_stroke(field, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_mid(&paint, pos2(field.left() + 17.0, field.center().y), &icons::SEARCH, p.text_secondary);
    widgets::record_visible(ui, &mut shell.registry, "workspace.explorer.filter", "field", field);
    let inner = crate::panels::field_inner(ui, field.with_min_x(field.left() + 22.0));
    let edit = egui::TextEdit::singleline(&mut shell.explorer.filter)
        .id(widgets::egui_id("workspace.explorer.filter"))
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::SMALL.font())
        .text_color(p.text.into())
        .hint_text(egui::RichText::new(tr("Filter models…")).color(p.text_secondary).font(types::SMALL.font()))
        .char_limit(crate::notation_ui::longest_name(shell.notation_uis))
        .desired_width(inner.width());
    let resp = ui.put(inner, edit);
    let _ = resp.clone().accessible_name(tr("Filter models…"));
    if resp.gained_focus() {
        shell.explorer.focused = false;
    }
}

/// One row: its chevron, icon, name and type; a click selects, a second click on the name or
/// Enter renames, the chevron folds. A screen reader names it by its words, its note last.
fn tree_row(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, column: Rect, y: f32, row: &Row, is_selected: bool) {
    let paint = ui.painter().clone();
    let indent = row.depth as f32 * INDENT;
    let hit = Rect::from_min_max(pos2(column.left() + 8.0, y - 7.0), pos2(column.right() - 8.0, y - 7.0 + ROW_HEIGHT));
    if is_selected {
        paint.rect_filled(hit, 6.0, p.accent_tint);
    }
    let id = format!("workspace.explorer.row.{}", row.id);
    // An element without a name shows none, and is said as the delete dialog calls it.
    let called = match shell.session.as_ref().filter(|_| row.label.is_empty()) {
        Some(s) => std::borrow::Cow::Owned(crate::notation_ui::label(shell.notation_uis, s.doc(), row.obj)),
        None => std::borrow::Cow::Borrowed(row.label.as_str()),
    };
    // The row's drag handle and its arrow take the keyboard each, so each says what it does and to
    // which row, in words made only while something reads them.
    let says = |part: egui::Id, role: egui::accesskit::Role, words: &dyn Fn() -> String| {
        ui.ctx().accesskit_node_builder(part, |node| {
            node.set_role(role);
            node.set_label(fmt(&words(), &[("name", &called)]));
        });
    };
    // A row that drags onto the canvas does so; its click still selects.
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
    // The icon and the name share the row's middle line.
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
            // A second click on the selected row opens its name, as the design's inline edit,
            // when its notation renames it.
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
    // A right click selects the row and opens its menu where it was pressed (D1).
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

/// The name typed in place: a bordered field with the text selected when the element is new;
/// Enter commits, Escape closes, a refusal stays under it in the engine's words and the field keeps
/// the keyboard (AR-426).
fn rename_field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, field: Rect) {
    let paint = ui.painter().clone();
    paint.rect_filled(field, 5.0, p.surface);
    paint.rect_stroke(field, 5.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
    let id = widgets::egui_id("workspace.explorer.rename");
    widgets::record_visible(ui, &mut shell.registry, "workspace.explorer.rename", "field", field);
    let Some(target) = shell.explorer.rename.as_ref().map(|r| r.target) else { return };
    let limit = crate::notation_ui::name_limit_of(shell, target);
    let Some(r) = shell.explorer.rename.as_mut() else { return };
    let fresh = r.fresh;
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
    if r.opened {
        // The first frame takes the keyboard once; a new element's default name is selected whole,
        // so typing replaces it. Only a refused Enter asks for the keyboard again: a click
        // elsewhere commits and leaves it where it went.
        out.response.request_focus();
        if fresh {
            let range = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(r.text.chars().count()));
            let mut state = out.state;
            state.cursor.set_char_range(Some(range));
            state.store(ui.ctx(), id);
        }
        r.opened = false;
        r.fresh = false;
    }
    if let Some(why) = &r.refused {
        let area = ux::text(&paint, pos2(field.left(), field.bottom() + 4.0), why, types::CAPTION, p.amber, Some(field.width()));
        widgets::announce(ui, &mut shell.registry, "workspace.explorer.rename.notice", area, why);
    }
    let has_keys = out.response.has_focus() || out.response.lost_focus();
    let enter = has_keys && ui.input(|i| i.key_pressed(egui::Key::Enter));
    let escape = has_keys && ui.input(|i| i.key_pressed(egui::Key::Escape));
    if escape {
        shell.explorer.rename = None;
    } else if enter || crate::menu_bar::ends(shell, ui.ctx(), id, out.response.lost_focus(), out.response.has_focus()) {
        commit_rename(shell);
        // The one-line field let go of the keyboard on Enter; refused, it takes it back with the
        // name as typed, so the name can be corrected or Escape can close it without a click.
        if enter && shell.explorer.rename.is_some() {
            out.response.request_focus();
        }
    }
}

/// The keys when the tree has them: up and down move the selection, left folds or goes to the
/// parent, right unfolds (the arrows plain or with Shift, never as part of a chord), Page Up and
/// Page Down move it by the `view` that shows and Home and End to the first and the last row, or
/// with nothing selected select the first or the last (AR-478), Enter and F2 rename, Delete
/// removes. The tree follows the selection, and reveals the row a page key went to. Enter alone is
/// taken, so an editor in Properties, drawn after the tree, does not apply with it too, and so are the
/// arrows, so the canvas, which may have had the keys before, does not nudge a card with them.
fn keyboard(shell: &mut Shell, ui: &egui::Ui, rows: &[Row], selected_obj: Option<Obj>, view: f32) {
    let (up, down, left, right, rename, delete) = ui.input_mut(|i| {
        (
            crate::actions::take_plain(i, egui::Key::ArrowUp),
            crate::actions::take_plain(i, egui::Key::ArrowDown),
            crate::actions::take_plain(i, egui::Key::ArrowLeft),
            crate::actions::take_plain(i, egui::Key::ArrowRight),
            crate::actions::take_alone(i, egui::Key::Enter) || i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::F2),
            i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace),
        )
    });
    let at = rows.iter().position(|r| Some(r.obj) == selected_obj);
    let went = match at {
        Some(i) => paged(ui, i, rows.len(), ROW, view),
        None => first_or_last(ui, rows.len()),
    };
    if let Some(to) = went {
        select(shell, Some(rows[to].id));
        // The tree reveals the row again in the next frame, which the key's own event asks for,
        // though it was selected already and the wheel took it away.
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

/// What a row of the context menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContextAct {
    Inside,
    Rename,
    Show,
    Delete,
}

/// A row of the context menu or its submenu: its id, words, the detail at its right (a shortcut, a
/// reason), whether it may be picked, and the whole reason when it may not. One that `deletes` says so by its
/// colour, and no menu opens with it marked.
struct MenuRow {
    id: String,
    label: String,
    detail: String,
    live: bool,
    deletes: bool,
    why: Option<String>,
    icon: Option<&'static ux::Icon>,
}

/// New ▸ in a row's own menu, before the ids of the rows in the list it opens.
const NEW: &str = "workspace.explorer.contextMenu.newInside";
/// The `+` of Models, and the width of the menu it opens.
const ADD: &str = "workspace.explorer.add";
const ADD_WIDTH: f32 = 200.0;
const CONTEXT_WIDTH: f32 = 232.0;
const CONTEXT_ROW: f32 = 30.0;
/// What the line between two groups of rows takes.
const CONTEXT_LINE: f32 = 9.0;

/// An open menu of Models as it stands in a frame: its rows below a heading of the height `head`, with a line
/// before the row `split`, in the rectangle `m` on the layer `layer`.
struct Placed<'a> {
    layer: egui::Id,
    m: Rect,
    head: f32,
    split: Option<usize>,
    rows: &'a [MenuRow],
}

impl<'a> Placed<'a> {
    /// From `at` on, moved to the left and up as far as it takes to stand whole in the window, and from the
    /// window's top where that is lower than the menu.
    fn new(ui: &egui::Ui, layer: &str, at: egui::Pos2, width: f32, head: f32, split: Option<usize>, rows: &'a [MenuRow]) -> Self {
        let window = ui.ctx().content_rect();
        let line = if split.is_some() { CONTEXT_LINE } else { 0.0 };
        let size = vec2(width, 8.0 + head + rows.len() as f32 * CONTEXT_ROW + line);
        let x = at.x.min(window.right() - size.x - 8.0).max(window.left() + 8.0);
        let y = at.y.min(window.bottom() - size.y - 8.0).max(window.top() + 8.0);
        Self { layer: widgets::egui_id(layer), m: Rect::from_min_size(pos2(x, y), size), head, split, rows }
    }

    /// Where the row `i` is.
    fn row(&self, i: usize) -> Rect {
        let line = if self.split.is_some_and(|split| split <= i) { CONTEXT_LINE } else { 0.0 };
        let top = self.m.top() + 4.0 + self.head + i as f32 * CONTEXT_ROW + line;
        Rect::from_min_size(pos2(self.m.left() + 4.0, top), vec2(self.m.width() - 8.0, CONTEXT_ROW))
    }

    /// The row that the pointer moves onto in this frame, also with a button held down. On the edge between two
    /// rows that is the one a click there picks: one that can be picked, and the lower of two. One that only
    /// comes to stand under a resting pointer is none.
    fn moved_onto(&self, ui: &egui::Ui) -> Option<&'a MenuRow> {
        let layer = egui::LayerId::new(egui::Order::Foreground, self.layer);
        let over = |live: bool| {
            let mut rows = self.rows.iter().enumerate();
            rows.rfind(|(i, row)| row.live == live && ui.ctx().rect_contains_pointer(layer, self.row(*i)))
        };
        over(true).or_else(|| over(false)).filter(|_| pointer_moves(ui)).map(|(_, row)| row)
    }
}

/// Whether `key` is pressed in this frame, and not only repeated by one held down.
fn anew(i: &egui::InputState, key: egui::Key) -> bool {
    i.events.iter().any(|e| matches!(e, egui::Event::Key { key: k, pressed: true, repeat: false, .. } if *k == key))
}

/// The keys of a menu pressed in a frame, Enter by a press alone: held down it does one thing there, whatever
/// that was.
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
    /// Takes them out of the frame's input, with what they repeat.
    fn take(ui: &egui::Ui) -> Self {
        use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, Escape};
        let pressed = ui.input(|i| anew(i, Enter));
        let [down, up, left, right, enter, escape] =
            ui.input_mut(|i| [ArrowDown, ArrowUp, ArrowLeft, ArrowRight, Enter, Escape].map(|key| i.consume_key(egui::Modifiers::NONE, key)));
        Self { down, up, left, right, enter: enter && pressed, escape }
    }
}

/// What a frame's input does with an open menu.
enum Turn {
    Stays,
    Closes,
    /// Enter does the row with this id.
    Does(String),
}

/// Moves the mark of `menu`, whose own rows are `own` and whose New ▸ lists `sub`, by what came in this
/// frame, before anything is drawn. First the mark is looked up among the rows as they are now, and one gone
/// or grey can't hold it. Then the arrows walk what opened last, from its first row where it has no mark, and
/// ← and Escape close New's list. Then the pointer: onto a row it takes the mark there, onto a grey one it
/// clears it, and New's list is open while it is on New or in the list. Enter and → come last and take the
/// mark as it is by then: New opens its list with its first row marked, and Enter does any other row.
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

/// The rows of the menu `placed` and the line between them: each live row a control, each other one saying why
/// on hover and to a screen reader; the row that `menu` marks filled, and New ▸ quietly while its list is open
/// and the mark is in there. Gives the row clicked.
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

/// Whether the pointer moves in this frame, and so takes the mark in a menu or in the search's list; one that
/// only rests where it opened leaves it to the keys.
pub(crate) fn pointer_moves(ui: &egui::Ui) -> bool {
    ui.input(|i| i.pointer.delta() != Vec2::ZERO)
}

/// The row of `n` that an arrow key reaches from `at`, the first from none.
fn step(at: Option<usize>, n: usize, down: bool) -> Option<usize> {
    let last = n.checked_sub(1)?;
    Some(match at {
        None => 0,
        Some(i) if down => (i + 1).min(last),
        Some(i) => i.saturating_sub(1),
    })
}

/// The own menu of the row of `target` (D1), at `at`: New inside {name} ▸ on a classifier, its submenu the
/// kinds it may nest, then Rename, Show in diagram and Delete from model. The arrows walk it, → opens the
/// submenu and ← closes it, Enter picks, Escape closes; a press elsewhere closes it ([`turn`]).
fn row_menu(shell: &mut Shell, ui: &egui::Ui, p: &Palette, (target, at): (Uuid, egui::Pos2), mut menu: Menu) {
    let Some(store) = shell.session.as_ref().map(|s| s.doc()) else { return };
    let Some(obj) = store.by_uuid(target).filter(|o| store.is_alive(*o)) else { return };
    let ui_of = crate::notation_ui::of(shell.notation_uis, store, obj);
    let inside = ui_of.and_then(|u| u.inside(store, obj));
    let mac = ui.ctx().os() == egui::os::OperatingSystem::Mac;
    let mut rows: Vec<(MenuRow, ContextAct)> = Vec::new();
    if let Some(inside) = &inside {
        rows.push((
            MenuRow {
                id: NEW.into(),
                label: inside.word.clone(),
                detail: "▸".into(),
                live: inside.why_not.is_none(),
                deletes: false,
                why: inside.why_not.clone(),
                icon: None,
            },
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
    // The submenu beside it, at its first row, on the side with room.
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
            let refused = inside.refused.iter().map(|(key, word, why)| MenuRow {
                id: format!("{NEW}.{key}"),
                label: word.clone(),
                detail: why.clone(),
                live: false,
                deletes: false,
                why: Some(why.clone()),
                icon: None,
            });
            kinds.chain(refused).collect()
        })
        .unwrap_or_default();
    let kinds_n = inside.as_ref().map_or(0, |i| i.kinds.len());
    let split = inside.as_ref().and_then(|i| i.split).unwrap_or(kinds_n);
    let right = m.right() + 4.0 + CONTEXT_WIDTH <= ui.ctx().content_rect().right() - 8.0;
    let beside = pos2(if right { m.right() + 4.0 } else { m.left() - 4.0 - CONTEXT_WIDTH }, m.top());
    let sub = Placed::new(ui, "workspace.explorer.contextMenu.sub.layer", beside, CONTEXT_WIDTH, 26.0, Some(split), &sub_rows);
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
            ux::text(&paint, sub.m.min + vec2(12.0, 12.0), &heading, types::EYEBROW, p2.text_muted, Some(CONTEXT_WIDTH - 24.0));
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

/// Whether the pointer is pressed in this frame beside `area`, which `menu` takes up. That closes the menu,
/// whatever else the frame brings, but for the press that opened it.
fn pressed_beside(ui: &egui::Ui, menu: &Menu, area: Rect) -> bool {
    !menu.fresh && ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|at| area.contains(at)))
}

/// The `+` menu under its button, or beside that where a low window moves the menu up, so the button never lies
/// under it: what can be added at the selection, Folder shown but not yet live. The arrows walk it and Enter
/// picks ([`turn`]) while the button has the keyboard or no control has; one that Tab went on to has its keys
/// to itself, and no row is marked then. Escape closes it; a press elsewhere closes it.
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
    // On a layer of its own, over the tree and the columns drawn after the explorer.
    let clicked = ux::overlay(ui, own.layer, m, |ui| {
        let paint = ui.painter().clone();
        ux::shadow(&paint, m, 8.0, p.shadow);
        paint.rect_filled(m, 8.0, p.surface);
        paint.rect_stroke(m, 8.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        menu_rows(shell, ui, p, &own, &menu)
    });
    // The keyboard stays on the button, so a screen reader is told which row is marked.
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

/// The dialog before a removal that takes other things with it, as the design's "Delete from the
/// model": drawn over the whole window on its own layer, with a veil that takes every click.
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
        // Said with the question as the dialog opens, so nobody has to go looking for what goes.
        ui.ctx().accesskit_node_builder(widgets::egui_id("workspace.explorer.delete"), |node| node.set_description(lines.join(" ")));
        delete_dialog_body(shell, ui, &p, &paint, window, (&title, &lines, &d), since);
    });
    if shell.explorer.delete.is_some() {
        shell.explorer.asked = Some(Asked { question: d, since, last: now });
    }
}

/// What the dialog says of the removal `d`, a sentence each: the diagrams the elements disappear from,
/// what goes with them and, after what happens to what they hold, the diagrams they hand up, as their
/// notation counts and words them.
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
    // Those that hand up to the same element in one sentence, in the order they were asked about; one
    // that keeps back what goes on its own says that the rest moves.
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

/// The dialog's card in `window`: the question and its `lines` ([`delete_lines`]), each wrapped and whole,
/// and each read by a screen reader as the text it is. They scroll where the window is too short for them
/// all, by a scroll of the question's own that came up in the frame `since`, so its buttons are always in
/// sight: these carry the removal out, or take `d`'s elements off the diagram alone, or close the dialog,
/// as Escape does.
fn delete_dialog_body(
    shell: &mut Shell,
    ui: &mut egui::Ui,
    p: &Palette,
    paint: &egui::Painter,
    window: Rect,
    (title, lines, d): (&str, &[String], &Delete),
    since: u64,
) {
    /// From the card's top to its first sentence, and from the last one to its bottom.
    const ABOVE: f32 = 58.0;
    const BELOW: f32 = 52.0;
    let width = 440.0_f32.min(window.width() - 32.0);
    let wrapped = |line: &String| ux::galley_rows(paint, line, types::UI, p.text_secondary, Some(width - 40.0), usize::MAX);
    let said: Vec<std::sync::Arc<egui::Galley>> = lines.iter().map(wrapped).collect();
    // Lines of one row stand 20 apart, as the design has them.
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
    // A letter's side bearing may reach past its row, and a scroll bar stands beside the words.
    body.set_clip_rect(place.expand2(vec2(16.0, 0.0)).intersect(ui.clip_rect()));
    body.spacing_mut().scroll = egui::style::ScrollStyle::floating();
    let scroll = egui::ScrollArea::vertical().id_salt(("workspace.explorer.delete.body", since));
    let scroll = scroll.min_scrolled_height(0.0).max_height(room).auto_shrink([false, false]);
    // The keys that walk a page walk these words, as nothing else in the dialog takes them.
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
        // Laid out in the ink it is drawn in: a galley keeps the colour it was laid out with.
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

    /// A row of a menu, by its id, as it can be picked or is grey.
    fn row(id: &str, live: bool) -> MenuRow {
        MenuRow { id: id.into(), label: String::new(), detail: String::new(), live, deletes: false, why: None, icon: None }
    }

    /// Where `menu` stands after a frame in which `rows` and New's `list` are what there is to pick and no key
    /// or pointer came.
    fn after(menu: &Menu, rows: &[MenuRow], list: &[MenuRow]) -> (bool, Mark) {
        let mut menu = menu.clone();
        egui::__run_test_ui(|ui| {
            let [own, sub] = [rows, list].map(|rows| Placed::new(ui, "", egui::Pos2::ZERO, CONTEXT_WIDTH, 0.0, None, rows));
            assert!(matches!(turn(ui, &mut menu, &own, Some(&sub), MenuKeys::default()), Turn::Stays));
        });
        (menu.list, menu.mark)
    }

    /// `case:new-goes-with-its-list-open`: where New turns grey or goes while its list is open, the list closes
    /// and nothing is marked, wherever the mark was in the two. `case:marked-row-goes` in the list: it stays open
    /// with no mark. No command of UML turns an element into one that holds nothing, so no window shows this.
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
