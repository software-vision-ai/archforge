//! What a new diagram is of, in the last step of New diagram ([`crate::diagrams`]): the elements the
//! kind's diagrams may be of, as its field and its list show them. The list is the shared menu
//! ([`menu_held_cx`]), so it scrolls, opens at the element chosen and is walked by the keys.
//!
//! A kind whose elements are of several kinds tells them apart
//! ([`DiagramKind::owner_face`], AR-992): each row shows the
//! element's icon, its path from the project down, which folds from its front, and its kind's word,
//! and typing narrows the rows. The field says the name and the word, and the path only where another
//! element of that kind has that name too. Every other kind lists names alone.

use std::collections::HashMap;

use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::panels::{Filtered, Headed, PATH_SEP, menu_held_cx, menu_reach, type_filter};
use egui::Rect;

use crate::home_search::Typed;
use crate::i18n::{fmt, language, tr};
use crate::kinds::DiagramKind;
use crate::ux::{self, Icon, Palette, icons, types};
use crate::widgets::{egui_id, row_name};
use crate::{Shell, diagrams};

/// An element the diagram may be of.
#[derive(Debug, Clone, PartialEq)]
struct Offer {
    id: Uuid,
    name: String,
    /// How it is told apart, for a kind that does.
    face: Option<Face>,
}

#[derive(Debug, Clone, PartialEq)]
struct Face {
    icon: &'static Icon,
    word: String,
    /// The names from the project down to its own.
    path: Vec<String>,
    /// Whether another element of its kind has its name too.
    alike: bool,
}

/// The rows the filter leaves: each its element's place among those offered, none for a new one, with
/// what the menu shows of it.
#[derive(Debug, Clone, Default, PartialEq)]
struct Rows {
    of: Vec<Option<usize>>,
    items: Vec<String>,
    parts: Vec<Vec<String>>,
    words: Vec<String>,
    icons: Vec<&'static Icon>,
}

/// What the dialog keeps of the elements its diagram may be of: read again only when the model, the
/// language or the kind is another, and the rows of its list as the filter leaves them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Owners {
    read_for: Option<(Revision, &'static str, &'static str)>,
    offers: Vec<Offer>,
    /// The words for a new one.
    new: String,
    /// Whether the kind tells its elements apart, and so its list is typed into.
    told_apart: bool,
    filter: String,
    rows: Rows,
}

/// What the field shows of the element chosen.
struct Shown {
    name: String,
    word: String,
    /// The path to what holds it, where its name and its word do not tell it apart.
    holders: Vec<String>,
    /// Its path and its word, for the field's hover text.
    whole: Option<String>,
}

impl Shown {
    fn said(&self) -> String {
        row_name([self.name.as_str(), &self.word, &self.holders.join(PATH_SEP)])
    }
}

fn named(name: String) -> String {
    if name.trim().is_empty() { tr("Unnamed") } else { name }
}

impl Owners {
    /// Reads the elements a diagram of `kind` may be of, when they were not read for the model at
    /// `revision` in the language in use.
    pub(crate) fn read(&mut self, store: &Store, revision: Revision, kind: &dyn DiagramKind) {
        let read_for = Some((revision, language(), kind.kind()));
        if self.read_for == read_for {
            return;
        }
        let face = kind.owner_face();
        let offer = |o: Obj| {
            let face = face.map(|face| {
                let shown = face(store, o);
                Face { icon: shown.icon, word: shown.word, path: diagrams::path_names(store, o).into_iter().map(named).collect(), alike: false }
            });
            Some(Offer { id: store.uuid(o).ok()?, name: named(archforge_core::name_of(store, o)), face })
        };
        self.offers = kind.owners(store).into_iter().filter_map(offer).collect();
        let mut same: HashMap<(String, String), usize> = HashMap::new();
        let key = |o: &Offer| o.face.as_ref().map(|f| (archforge_mof::name_key(&o.name), f.word.clone()));
        for key in self.offers.iter().filter_map(key) {
            *same.entry(key).or_default() += 1;
        }
        for offer in &mut self.offers {
            let twice = key(offer).is_some_and(|k| same.get(&k).is_some_and(|n| *n > 1));
            if let Some(face) = &mut offer.face {
                face.alike = twice;
            }
        }
        (self.new, self.told_apart, self.read_for) = (kind.new_owner_in(store), face.is_some(), read_for);
        self.narrow();
    }

    /// The rows the filter leaves: each word typed is in an element's path or in its kind's word. The
    /// name every path begins with, the project's, tells none apart, and is looked for in its own row
    /// alone.
    fn narrow(&mut self) {
        let wanted = Typed::words(&self.filter);
        let firsts = || self.offers.iter().filter_map(|o| o.face.as_ref()?.path.first());
        let one_top = firsts().all(|name| Some(name) == firsts().next());
        let answers = |o: &Offer| {
            let Some(face) = &o.face else { return true };
            let below = if one_top && face.path.len() > 1 { face.path.get(1..).unwrap_or_default() } else { &face.path };
            wanted.in_any(&[&below.join(PATH_SEP), &face.word])
        };
        let left = self.offers.iter().enumerate().filter(|(_, o)| answers(o)).map(|(i, _)| Some(i));
        let of: Vec<Option<usize>> = left.chain(wanted.in_any(&[&self.new]).then_some(None)).collect();
        let mut rows = Rows::default();
        for offer in of.iter().map(|i| i.and_then(|i| self.offers.get(i))) {
            let face = offer.and_then(|o| o.face.as_ref());
            let parts = face.map(|f| f.path.clone()).unwrap_or_default();
            let name = offer.map_or(&self.new, |o| &o.name);
            rows.items.push(if parts.is_empty() { name.clone() } else { parts.join(PATH_SEP) });
            rows.parts.push(parts);
            if self.told_apart {
                rows.words.push(face.map(|f| f.word.clone()).unwrap_or_default());
                rows.icons.push(face.map_or(&icons::PLUS, |f| f.icon));
            }
        }
        rows.of = of;
        self.rows = rows;
    }

    /// The row of `chosen`, an element or a new one.
    fn row_of(&self, chosen: Option<Uuid>) -> Option<usize> {
        self.rows.of.iter().position(|i| i.and_then(|i| self.offers.get(i)).map(|o| o.id) == chosen)
    }

    fn shown(&self, chosen: Option<Uuid>) -> Shown {
        let Some(offer) = chosen.and_then(|id| self.offers.iter().find(|o| o.id == id)) else {
            return Shown { name: self.new.clone(), word: String::new(), holders: Vec::new(), whole: None };
        };
        let face = offer.face.as_ref();
        let holders = face.filter(|f| f.alike).and_then(|f| f.path.split_last()).map(|(_, holders)| holders.to_vec());
        Shown {
            name: offer.name.clone(),
            word: face.map(|f| f.word.clone()).unwrap_or_default(),
            holders: holders.unwrap_or_default(),
            whole: face.map(|f| row_name([f.path.join(PATH_SEP).as_str(), &f.word])),
        }
    }

    /// Readies the list for the frame it opens in, at the element `chosen`. The key that opened it
    /// picks nothing from it.
    pub(crate) fn open(&mut self, shell: &mut Shell, ui: &egui::Ui, id: &str, chosen: Option<Uuid>) {
        self.filter.clear();
        self.narrow();
        // What it numbered when it was last open says nothing of its rows now.
        shell.panels.menu_ordinals = None;
        menu_reach(&mut shell.panels, id, self.row_of(chosen));
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
    }

    /// Takes the keys of the open list before the dialog's controls see them, the keyboard being its
    /// field's, `id`: `by` rows on or back, round from the last to the first; Enter picks the row
    /// reached, and so does Space where the list is not typed into. Where it is, a space is typed as a
    /// letter is, and what is typed reaches the first row left.
    pub(crate) fn take_keys(&mut self, shell: &mut Shell, ui: &egui::Ui, id: &str, chosen: Option<Uuid>, by: Option<isize>) {
        if self.told_apart {
            if type_filter(ui, &mut self.filter) {
                if self.filter.trim().is_empty() {
                    self.filter.clear();
                }
                self.narrow();
                let first = if self.filter.is_empty() { self.row_of(chosen) } else { Some(0).filter(|_| !self.rows.of.is_empty()) };
                menu_reach(&mut shell.panels, id, first);
            }
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Space));
        } else {
            ui.input_mut(|i| {
                for e in &mut i.events {
                    if let egui::Event::Key { key: key @ egui::Key::Space, pressed: true, modifiers, .. } = e
                        && !modifiers.any()
                    {
                        *key = egui::Key::Enter;
                    }
                }
            });
        }
        if let (Some(by), rows @ 1..) = (by, self.rows.of.len().cast_signed()) {
            let from = shell.panels.menu_reached.as_ref().filter(|(of, _)| of == id).map(|(_, i)| i.cast_signed());
            let to = from.map_or(if by > 0 { 0 } else { rows - 1 }, |from| (from + by).rem_euclid(rows));
            shell.panels.menu_reached = Some((id.to_string(), to.cast_unsigned()));
            // Drawn there first, it is brought into sight.
            shell.panels.menu_reached_rows = None;
        }
    }

    /// Draws the open list under `field`, the control `id`. Gives what it did, a row picked as the
    /// element it is, or none for a new one.
    pub(crate) fn draw(&self, shell: &mut Shell, ui: &egui::Ui, p: &Palette, field: Rect, id: &str) -> Asked {
        let typed = !self.filter.is_empty();
        let line = match (self.told_apart, typed) {
            (false, _) => String::new(),
            (true, false) => tr("Type to filter"),
            (true, true) => fmt(&tr("Filter: {text}"), &[("text", &self.filter)]),
        };
        let menu = Filtered {
            line: &line,
            typed,
            items: &self.rows.items,
            notes: &self.rows.words,
            notes_kept: true,
            icons: &self.rows.icons,
            item_parts: &self.rows.parts,
            none: &tr("No matches"),
            ..Filtered::default()
        };
        match shell.cx(|cx| menu_held_cx(cx, ui, p, field, id, &menu)) {
            Headed::Open => Asked::Nothing,
            Headed::Closed { outside } => Asked::Close { outside },
            Headed::Picked(row) => {
                let of = self.rows.of.get(row).copied().flatten();
                Asked::Pick(of.and_then(|i| self.offers.get(i)).map(|o| o.id))
            }
        }
    }
}

/// What the open list was asked.
pub(crate) enum Asked {
    Nothing,
    /// To close with nothing picked, by a press outside it or by Escape.
    Close {
        outside: bool,
    },
    Pick(Option<Uuid>),
}

/// Draws the select `id` at `field`, `label` over it, saying which of `owners` is `chosen`: its name
/// and its kind's word, and the path to it, folded from its front, where they do not tell it apart.
/// The name is cut before the word is. Gives whether it was pressed: by a click, or by Enter or Space
/// while its list is not `open`, whose keys they are then.
#[allow(clippy::too_many_arguments, reason = "a select is drawn at its place, from its label and what is chosen")]
pub(crate) fn select(
    shell: &mut Shell,
    ui: &egui::Ui,
    p: &Palette,
    field: Rect,
    id: &str,
    label: &str,
    (owners, chosen): (&Owners, Option<Uuid>),
    open: bool,
) -> bool {
    let paint = ui.painter();
    ux::text(paint, field.min - egui::vec2(0.0, 17.0), label, types::CAPTION, p.text_secondary, Some(field.width()));
    paint.rect_filled(field, 6.0, p.field);
    ux::icon_mid(paint, egui::pos2(field.right() - 14.0, field.center().y), &icons::CHEVRON_DOWN, p.text_secondary);
    let shown = owners.shown(chosen);
    let resp = crate::home::control(shell, ui, id, "select", field, true).accessible_name(format!("{label}: {}", shown.said()));
    if open || resp.has_focus() {
        paint.rect_stroke(field, 6.0, egui::Stroke::new(1.0, p.focus), egui::StrokeKind::Inside);
    }
    // Open or shut to a screen reader, and a button there, as every select is (AR-1021).
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_expanded(open));
    draw_shown(paint, p, field, &shown);
    let pressed = resp.clicked() && !(open && ui.input(|i| i.key_pressed(egui::Key::Enter)));
    if let Some(whole) = shown.whole.filter(|_| !open) {
        resp.on_hover_text(whole);
    }
    pressed
}

fn draw_shown(paint: &egui::Painter, p: &Palette, field: Rect, shown: &Shown) {
    let (x, y, room) = (field.left() + 8.0, field.center().y, (field.width() - 36.0).max(0.0));
    let wide = |t: &str| ux::galley(paint, t, types::SMALL, p.text, None).size().x;
    let after = |path: &str| row_name([shown.word.as_str(), path]);
    let fits = |path: &str| wide(&row_name([shown.name.as_str(), &after(path)])) <= room || wide(&after(path)) <= room / 2.0;
    let path = if shown.holders.is_empty() { String::new() } else { ux::cut_front(&shown.holders, PATH_SEP, fits).0 };
    let line = row_name([shown.name.as_str(), &after(&path)]);
    if after(&path).is_empty() || wide(&line) <= room {
        ux::text_mid(paint, x, y, &line, types::SMALL, p.text, Some(room));
        return;
    }
    let end = format!(" · {}", after(&path));
    let name = ux::text_mid(paint, x, y, &shown.name, types::SMALL, p.text, Some((room - wide(&end)).max(room / 3.0)));
    ux::text_mid(paint, name.right(), y, &end, types::SMALL, p.text, Some((x + room - name.right()).max(0.0)));
}

/// Gives the open list's field `id` the keyboard, wherever it is, so that no key reaches a control
/// behind the list, and keeps the toolkit's own walk from taking it on.
pub(crate) fn hold_keyboard(ui: &egui::Ui, id: &str) {
    ui.memory_mut(|m| {
        m.move_focus(egui::FocusDirection::None);
        if !m.has_focus(egui_id(id)) {
            m.request_focus(egui_id(id));
        }
    });
}
