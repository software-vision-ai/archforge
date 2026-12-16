//! The list that gives a value which is an object (AR-963), for an attribute typed by a class, an
//! interface or an association class ([`archforge_uml::slots::object_type`]): the objects the attribute
//! takes ([`archforge_uml::slots::candidates`]), each by its header, `jim : Employee`. Objects that read
//! alike, whatever the case, say the package that holds each too, and, where one package holds
//! several, which of them each is, `Family, 2 of 3`, in the order Models lists them: no row shows an
//! id. What is typed while the list is open filters it by any part of a row's text; the arrows walk
//! the rows, Enter picks the one reached, and Escape, Tab or a press elsewhere closes it. A row is its
//! object's by the object's id, so a press or a key meant for an object that went is never one for
//! another of its name. The select that opens the list, the values it is open for and what a pick writes
//! are the matter of what shows it ([`crate::uml_slots`]).

use std::collections::HashMap;

use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid};
use egui::Rect;

use crate::uml_state::uml_mut;
use crate::ux::Palette;
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, language, tr};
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
    /// Its header, with its note after it when it has one.
    fn said(&self) -> String {
        std::iter::once(self.header.clone()).chain((!self.note.is_empty()).then(|| self.note.join(PATH_SEP))).collect::<Vec<_>>().join(" · ")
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
    /// It was typed into this frame ([`take_keys`]).
    typed: bool,
    /// The object whose row the keys reached or the pointer went down on.
    aimed: Option<Uuid>,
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

/// The value the open list is for, and what it offers.
pub(crate) struct Pick<'a> {
    pub feature: Uuid,
    /// The name of the attribute's type, which the objects offered are instances of.
    pub of: &'a str,
    /// The select the list hangs from, by its id, and where it is.
    pub id: &'a str,
    pub at: Rect,
    /// The object the value is, ticked in the list, which opens at it.
    pub current: Option<Uuid>,
    /// The objects the attribute has at its other places and takes once only: the list leaves them
    /// out, so each of its rows can be picked.
    pub taken: &'a [Uuid],
    /// Whether the first row is `not shown`, while nothing is typed and there is an object to pick.
    pub leaves: bool,
}

/// Readies the list that opens with the next frame: nothing is typed yet.
pub(crate) fn open(cx: &mut Ctx) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.picker = Picker { opened: true, ..Picker::default() };
    }
}

/// Takes the keys of the open list before the select it hangs from sees them: what is typed filters it, a
/// space too, which is no press of the select; Tab leaves it.
pub(crate) fn take_keys(cx: &mut Ctx, ui: &egui::Ui) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.picker.typed = panels::type_filter(ui, &mut uml.picker.filter);
    }
    ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space));
    if ui.input(|i| i.key_pressed(egui::Key::Tab)) {
        cx.panels.menu = None;
    }
}

/// Draws the open list of `pick`, under its select or above it: what is typed, or that typing filters,
/// over the rows it leaves, which scroll. With no row it says why in their place. Gives the object
/// picked, none for `not shown`.
pub(crate) fn list(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, pick: &Pick<'_>) -> Option<Option<Uuid>> {
    let session = cx.session.as_ref()?;
    let mut picker = uml_mut(cx.notation_states).map(|uml| std::mem::take(&mut uml.picker))?;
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
    let (opened, typed) = (std::mem::take(&mut picker.opened), std::mem::take(&mut picker.typed));
    // What is typed takes rows away too, which the person sees.
    if !typed && picker.aimed.is_some_and(|o| !left.iter().any(|r| r.object == o)) {
        cx.panels.notice = Some(tr(crate::uml_slots::MEANWHILE));
    }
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
    if opened || typed {
        // It opens at the object the value is; typing reaches the first row it leaves, which Enter
        // picks.
        let reached = if opened { current } else { (filtering && !left.is_empty()).then_some(0) };
        cx.panels.menu_reached = reached.map(|i| (pick.id.to_string(), i));
        (cx.panels.menu_reached_rows, cx.panels.menu_scroll) = (None, None);
        // That row is drawn first: an Enter typed with it was pressed before anyone saw which it is.
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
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
    let row = |key: &str| panels::menu_row_id(pick.id, (key, ""), 0);
    let reached = cx.panels.menu_reached.as_ref().filter(|(of, _)| of == pick.id).and_then(|(_, i)| keys.get(*i).copied());
    // The row the keys reached is the select's active descendant, so a screen reader says which one
    // Enter picks while the select keeps the keyboard.
    if let Some(key) = reached {
        ui.ctx().accesskit_node_builder(egui_id(pick.id), |node| node.set_active_descendant(row(key).accesskit_id()));
    }
    let down = |key: &&str| ui.ctx().read_response(row(key)).is_some_and(|r| r.is_pointer_button_down_on());
    let pressed = ui.input(|i| i.pointer.any_down()).then(|| keys.iter().copied().find(down)).flatten();
    picker.aimed = pressed.or(reached).and_then(Uuid::parse);
    let picked = picked.map(|i| i.checked_sub(first).and_then(|i| left.get(i)).map(|r| r.object));
    picker.offered = Some(offered);
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.picker = picker;
    }
    picked
}
