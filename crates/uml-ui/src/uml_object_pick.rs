//! The box that gives a value which is an object (AR-963), for an attribute typed by a class, an
//! interface or an association class ([`archforge_uml::slots::object_type`]): it shows the object by
//! its name, or its header when it has none, and opens a list of the objects the attribute takes
//! ([`archforge_uml::slots::candidates`]), each by its header, `jim : Employee`. Objects that read
//! alike, whatever the case, say the package that holds each too, and, where one package holds
//! several, which of them each is, `Family, 2 of 3`, in the order Models lists them: no row shows an
//! id. What is typed while the list is open filters it by any part of a row's text; the arrows walk
//! the rows, Enter picks the one reached, and Escape, Tab or a press elsewhere closes it. What a pick
//! writes is the matter of what shows the box ([`crate::uml_slots`]).

use std::collections::HashMap;

use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid};
use egui::Rect;

use crate::uml_state::uml_mut;
use crate::ux::{Colour, Palette};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, language, tr};
use archforge_shell_api::notation_ui::MenuId;
use archforge_shell_api::panels::{self, Filtered, PATH_SEP};
use archforge_shell_api::search::Typed;
use archforge_shell_api::widgets::egui_id;

/// The key of the row `not shown` in its automation id, where an object's row has the object's id.
pub const NOT_SHOWN: &str = "not-shown";

/// An object the list offers.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    object: Uuid,
    header: String,
    /// What tells it from the objects that read alike, its parts from the top; empty for an object
    /// none reads like.
    note: Vec<String>,
}

impl Row {
    /// Its header, with its note after it when it has one, as the menu says the row.
    fn said(&self) -> String {
        if self.note.is_empty() {
            return self.header.clone();
        }
        fmt(&tr("{name} · {where}"), &[("name", &self.header), ("where", &self.note.join(PATH_SEP))])
    }
}

/// The objects an attribute takes, read from the whole model once for a state of it, an interface
/// language and the attribute, and the places of those `filter` leaves.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Offered {
    read_for: (Revision, &'static str, Uuid),
    rows: Vec<Row>,
    filter: String,
    left: Vec<usize>,
}

/// What the open list keeps between frames: what is typed to filter it and the objects it offers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picker {
    filter: String,
    offered: Option<Offered>,
    /// It was opened and is not drawn yet.
    opened: bool,
}

/// The rows of the objects `feature` takes, in the order Models lists them.
fn rows(store: &Store, feature: Obj) -> Vec<Row> {
    let all: Vec<(Obj, String, Option<Obj>)> = archforge_uml::slots::candidates(store, feature)
        .into_iter()
        .map(|o| (o, archforge_uml::objects::header(store, o), archforge_uml::commands::package_of(store, o)))
        .collect();
    let mut alike: HashMap<String, HashMap<Option<Obj>, usize>> = HashMap::new();
    for (_, header, package) in &all {
        *alike.entry(header.to_lowercase()).or_default().entry(*package).or_default() += 1;
    }
    let mut met: HashMap<(String, Option<Obj>), usize> = HashMap::new();
    let mut row = |(o, header, package): (Obj, String, Option<Obj>)| {
        let reads = header.to_lowercase();
        let held = alike.get(&reads)?;
        let beside = held.get(&package).copied().unwrap_or(1);
        let mut note = Vec::new();
        if held.len() > 1 || beside > 1 {
            note = package.map(|p| crate::uml_panel::path_below_root(store, p)).unwrap_or_default();
        }
        if beside > 1 {
            let n = met.entry((reads, package)).and_modify(|n| *n += 1).or_insert(1).to_string();
            let name = note.pop().unwrap_or_default();
            note.push(fmt(&tr("{package}, {n} of {count}"), &[("package", &name), ("n", &n), ("count", &beside.to_string())]));
        }
        Some(Row { object: store.uuid(o).ok()?, header, note })
    };
    all.into_iter().filter_map(&mut row).collect()
}

impl Offered {
    /// Keeps the places of the rows any part of whose text is `filter`, whatever the capitals and
    /// accents; all of them for an empty one.
    fn filter_by(&mut self, filter: &str) {
        if self.filter != filter {
            let wanted = Typed::trimmed(filter);
            self.left = (0..self.rows.len()).filter(|i| self.rows.get(*i).is_some_and(|r| wanted.in_any(&[&r.said()]))).collect();
            self.filter = filter.to_string();
        }
    }
}

/// The box of a value, and what its list offers.
pub(crate) struct Pick<'a> {
    pub feature: Uuid,
    /// The name of the attribute's type, which the objects offered are instances of.
    pub of: &'a str,
    pub id: &'a str,
    pub at: Rect,
    pub menu: MenuId,
    /// What the box shows, in its ink, and what assistive technology says it is.
    pub shown: (&'a str, Colour),
    pub said: String,
    /// The object the value is, ticked in the list, which opens at it.
    pub current: Option<Uuid>,
    /// The objects the attribute has at its other places and takes once only: the list leaves them
    /// out, so each of its rows can be picked.
    pub taken: &'a [Uuid],
    /// Whether the first row is `not shown`, while nothing is typed and there is an object to pick.
    pub leaves: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Picked {
    NotShown,
    Object(Uuid),
}

/// Opens the list `menu` of the box `id`, nothing typed yet, with the keyboard on the box.
pub(crate) fn open(cx: &mut Ctx, ui: &egui::Ui, menu: MenuId, id: &str) {
    cx.panels.menu = Some(menu);
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.picker = Picker { opened: true, ..Picker::default() };
    }
    // The Enter that opens it picks nothing in it.
    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    ui.memory_mut(|m| m.request_focus(egui_id(id)));
    ui.ctx().request_repaint();
}

/// Draws the box `pick`, which a press opens and closes, and its list while that is open; gives
/// what was picked. A version shown opens none.
pub(crate) fn object_box(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, pick: &Pick<'_>) -> Option<Picked> {
    let was_open = cx.panels.menu == Some(pick.menu);
    let mut typed = false;
    if was_open {
        // The keys are the list's before the box sees them: a space is typed, not a press of it.
        typed = uml_mut(cx.notation_states).is_some_and(|uml| panels::type_filter(ui, &mut uml.picker.filter));
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space));
    }
    ui.painter().rect_filled(pick.at, 6.0, p.field);
    let resp = crate::uml_values::select(cx, ui, p, pick.at, pick.at.right() - 28.0, pick.id, pick.shown, pick.said.clone());
    panels::focus_ring(ui.painter(), p, pick.at, 6.0, &resp);
    panels::select_pressed(cx, ui, &resp, pick.menu);
    let left = was_open && ui.input(|i| i.key_pressed(egui::Key::Tab));
    if cx.panels.menu == Some(pick.menu) && (left || cx.looking_only) {
        cx.panels.menu = None;
    }
    let is_open = cx.panels.menu == Some(pick.menu);
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_expanded(is_open));
    if !is_open {
        return None;
    }
    if !was_open {
        open(cx, ui, pick.menu, pick.id);
    }
    let mut picker = uml_mut(cx.notation_states).map(|uml| std::mem::take(&mut uml.picker))?;
    let picked = list(cx, ui, p, pick, &mut picker, typed);
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.picker = picker;
    }
    picked
}

/// The open list of `pick`, under its box or above it: what is typed, or that typing filters, over
/// the rows it leaves, which scroll. With no row it says why in their place.
fn list(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, pick: &Pick<'_>, picker: &mut Picker, typed: bool) -> Option<Picked> {
    let session = cx.session.as_ref()?;
    let read_for = (session.token(), language(), pick.feature);
    let mut offered = match picker.offered.take().filter(|o| o.read_for == read_for) {
        Some(kept) => kept,
        None => {
            let rows = session.doc().by_uuid(pick.feature).map(|f| rows(session.doc(), f)).unwrap_or_default();
            Offered { read_for, left: (0..rows.len()).collect(), rows, filter: String::new() }
        }
    };
    offered.filter_by(&picker.filter);
    let left: Vec<&Row> = offered.left.iter().filter_map(|i| offered.rows.get(*i)).filter(|r| !pick.taken.contains(&r.object)).collect();
    let filtering = !picker.filter.is_empty();
    let leaves = pick.leaves && !filtering && !left.is_empty();
    let first = usize::from(leaves);
    let of = [("name", pick.of)];
    let (line, none) = match (left.is_empty(), filtering) {
        (false, false) => (tr("Type to filter"), String::new()),
        (false, true) => (fmt(&tr("Filter: {text}"), &[("text", &picker.filter)]), String::new()),
        (true, true) if !offered.rows.is_empty() => (fmt(&tr("Filter: {text}"), &[("text", &picker.filter)]), tr("No object matches.")),
        (true, _) if offered.rows.is_empty() => (String::new(), fmt(&tr("No object is an instance of {name} yet."), &of)),
        (true, _) => (String::new(), fmt(&tr("Every instance of {name} is a value here already."), &of)),
    };
    let current = pick.current.and_then(|o| left.iter().position(|r| r.object == o)).map(|i| i + first);
    let opened = std::mem::take(&mut picker.opened);
    if opened || typed {
        // It opens at the object the value is; typing reaches the first row it leaves, which Enter
        // picks.
        let reached = if opened { current } else { (filtering && !left.is_empty()).then_some(0) };
        cx.panels.menu_reached = reached.map(|i| (pick.id.to_string(), i));
        (cx.panels.menu_reached_rows, cx.panels.menu_scroll) = (None, None);
    }
    let shown: Vec<(String, Vec<String>, String)> = leaves
        .then(|| (tr("not shown"), Vec::new(), NOT_SHOWN.to_string()))
        .into_iter()
        .chain(left.iter().map(|r| (r.header.clone(), r.note.clone(), r.object.to_string())))
        .collect();
    let items: Vec<String> = shown.iter().map(|(item, ..)| item.clone()).collect();
    let note_parts: Vec<Vec<String>> = shown.iter().map(|(_, parts, _)| parts.clone()).collect();
    let notes: Vec<String> = note_parts.iter().map(|parts| parts.join(PATH_SEP)).collect();
    let keys: Vec<&str> = shown.iter().map(|(.., key)| key.as_str()).collect();
    let widest = panels::widest(ui, p, offered.rows.iter().map(Row::said));
    let menu =
        Filtered { line: &line, typed: filtering, items: &items, notes: &notes, note_parts: &note_parts, keys: &keys, current, widest, none: &none };
    let picked = panels::menu_filtered_cx(cx, ui, p, pick.at, pick.id, &menu);
    // The row the keys reached is the box's active descendant, so a screen reader says which one
    // Enter picks while the box keeps the keyboard.
    if let Some(i) = cx.panels.menu_reached.as_ref().filter(|(of, _)| of == pick.id).map(|(_, i)| *i)
        && let (Some(item), Some(note)) = (items.get(i), notes.get(i))
    {
        let row = panels::menu_row_id(pick.id, (item, note), 0).accesskit_id();
        ui.ctx().accesskit_node_builder(egui_id(pick.id), |node| node.set_active_descendant(row));
    }
    let picked = picked.and_then(|i| match i.checked_sub(first) {
        None => Some(Picked::NotShown),
        Some(i) => left.get(i).map(|r| Picked::Object(r.object)),
    });
    picker.offered = Some(offered);
    picked
}
