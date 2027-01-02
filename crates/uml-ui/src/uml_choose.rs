use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::hash::{BuildHasher, RandomState};

use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::dialog::{self, LINE_AT};
use archforge_shell_api::i18n::{language, tr};
use archforge_shell_api::kinds::OwnerFace;
use archforge_shell_api::owner_names::{Face, OwnerNames};
use archforge_shell_api::panels::{self, ListRow, MenuKept, MenuList, filter_field_in, menu_list_height};
use archforge_shell_api::search::{Folded, Typed, fold, starts};
use archforge_shell_api::widgets::{self, egui_id};
use archforge_uml::commands::MAX_NAME;
use egui::text_edit::TextEditState;
use egui::{Event, Key, Modifiers, Rect, pos2, vec2};

use crate::uml_state::uml_mut;
use crate::uml_use_case::face;
use crate::ux::{self, Palette, types};

const WIDTH: f32 = 376.0;
const SIDE: f32 = 20.0;
const FIELD_AT: f32 = 81.0;
const FIELD: f32 = 32.0;
const ROWS_AT: f32 = 130.0;
const BELOW: f32 = 12.0;
const LEAST_ROWS: usize = 2;
const MOST_ROWS: usize = 10;

pub(crate) struct Words {
    pub title: String,
    pub line: String,
    pub search: String,
    pub nothing: String,
    pub no_match: String,
}

pub(crate) trait Choice: std::fmt::Debug {
    fn id(&self) -> &'static str;
    fn words(&self) -> Words;
    fn offered(&self, store: &Store) -> Vec<Obj>;
    fn over(&self, store: &Store) -> Option<String>;
    fn chosen(&self, cx: &mut Ctx, id: Uuid);
}

#[derive(Debug)]
pub struct Choosing {
    choice: Box<dyn Choice>,
    typed: String,
    list: Offered,
    menu: MenuKept,
    drawn: bool,
}

impl Choosing {
    pub(crate) fn set_aside(&mut self) {
        self.drawn = false;
    }
}

#[derive(Debug, Default)]
struct Offered {
    names: OwnerNames,
    paths: Paths,
    folded: Vec<Folded>,
    read_for: Option<(Revision, &'static str)>,
    left: Option<Left>,
}

#[derive(Debug, Default)]
struct Paths {
    hashes: Vec<u64>,
    ends: Vec<usize>,
    of_each_name: OnceCell<Vec<(u64, usize)>>,
}

impl Paths {
    fn read(names: &OwnerNames) -> Paths {
        let hashed = RandomState::new();
        let steps: Vec<u64> = names.steps.iter().map(|step| hashed.hash_one(step.name.as_str())).collect();
        let mut paths = Paths::default();
        for offer in &names.offers {
            let mut step = Some(offer.step);
            while let Some(at) = step {
                let told = offer.told(at).map(|said| hashed.hash_one(said));
                paths.hashes.extend(told.or_else(|| steps.get(at).copied()));
                step = names.steps.get(at).and_then(|step| step.up);
            }
            paths.ends.push(paths.hashes.len());
        }
        paths
    }

    fn get(&self, i: usize) -> Option<&[u64]> {
        let from = i.checked_sub(1).map_or(Some(0), |before| self.ends.get(before).copied())?;
        self.hashes.get(from..*self.ends.get(i)?)
    }

    fn each(&self) -> impl Iterator<Item = &[u64]> {
        let mut from = 0;
        self.ends.iter().filter_map(move |end| self.hashes.get(std::mem::replace(&mut from, *end)..*end))
    }

    fn of_each_name(&self) -> &[(u64, usize)] {
        self.of_each_name.get_or_init(|| {
            let mut names: Vec<(u64, usize)> = self.each().enumerate().filter_map(|(i, path)| Some((*path.first()?, i))).collect();
            names.sort_unstable();
            names.dedup_by_key(|(hash, _)| *hash);
            names
        })
    }
}

#[derive(Debug)]
struct Left {
    typed: String,
    of: Vec<usize>,
    ids: Vec<Uuid>,
    old: bool,
}

struct Listed<'a> {
    id: &'a str,
    field: egui::Id,
    typed: &'a str,
    none: &'a str,
    off: bool,
}

impl Offered {
    fn follow(&mut self, token: Revision, names: impl FnOnce() -> OwnerNames) {
        let now = Some((token, language()));
        if self.read_for == now {
            return;
        }
        self.names = names();
        self.paths = Paths::read(&self.names);
        self.folded.clear();
        self.left.iter_mut().for_each(|left| left.old = true);
        self.read_for = now;
    }

    fn found(&mut self, typed: &str) -> Vec<usize> {
        let wanted = Typed::words(&typed.replace(['›', '·'], " "));
        if self.folded.is_empty() && !wanted.is_empty() {
            self.folded = self.names.steps.iter().map(|step| fold(&step.name)).collect();
        }
        let words: Vec<Folded> = self.names.words.iter().map(|word| fold(word)).collect();
        let mut found = vec![true; self.names.offers.len()];
        for word in wanted.each() {
            let holds = |text: &Folded| starts(text, word).next().is_some();
            let in_words: Vec<bool> = words.iter().map(holds).collect();
            let mut on_path: Vec<bool> = Vec::with_capacity(self.folded.len());
            for (step, name) in self.names.steps.iter().zip(&self.folded) {
                let above = step.up.and_then(|up| on_path.get(up)).copied().unwrap_or_default();
                on_path.push(above || holds(name));
            }
            let in_face = |face: &Face| in_words.get(face.word) == Some(&true) || face.told.iter().any(|(_, said)| holds(&fold(said)));
            for (offer, found) in self.names.offers.iter().zip(&mut found) {
                *found &= on_path.get(offer.step) == Some(&true) || offer.face.as_ref().is_some_and(in_face);
            }
        }
        found.into_iter().enumerate().filter_map(|(i, found)| found.then_some(i)).collect()
    }

    fn telling(&self, i: usize) -> Vec<usize> {
        let Some(own) = self.paths.get(i) else { return Vec::new() };
        let mut telling = vec![false; own.len()];
        for path in self.paths.each().filter(|path| path.first() == own.first()) {
            let same = own.iter().zip(path).take_while(|(own, theirs)| own == theirs).count();
            telling.get_mut(same).into_iter().for_each(|tells| *tells = true);
        }
        telling.iter().rev().enumerate().filter_map(|(part, tells)| tells.then_some(part)).collect()
    }

    fn beside(&self, i: usize, part: usize) -> Vec<&str> {
        let Some((own, depth)) = self.paths.get(i).and_then(|own| Some((own, own.len().checked_sub(part + 1)?))) else { return Vec::new() };
        let name = |other: usize| Some(self.names.names_up(self.names.offers.get(other)?).nth(depth).unwrap_or_default());
        if depth == 0 {
            let others = self.paths.of_each_name().iter().filter(|(hash, _)| own.first() != Some(hash));
            return others.filter_map(|(_, other)| name(*other)).collect();
        }
        let there = |path: &[u64]| path.get(..depth) == own.get(..depth) && path.get(depth) != own.get(depth);
        self.paths.each().enumerate().filter(|(_, path)| there(path)).filter_map(|(other, _)| name(other)).collect()
    }

    fn draw(&mut self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, by: &Listed<'_>) -> Option<Uuid> {
        let Listed { id, field, typed, none, off } = *by;
        if self.left.as_ref().is_none_or(|left| left.old || left.typed != typed) {
            let of = self.found(typed);
            let ids: Vec<Uuid> = of.iter().filter_map(|i| self.names.offers.get(*i)).map(|offer| offer.id).collect();
            match self.left.take().filter(|before| before.typed == typed) {
                Some(before) => panels::menu_list_changed(cx.panels, id, r.height(), &before.ids, &ids),
                None => panels::menu_reach(cx.panels, id, (!ids.is_empty()).then_some(0)),
            }
            self.left = Some(Left { typed: typed.to_string(), of, ids, old: false });
        }
        let left = self.left.as_ref()?;
        let row = |i: usize| {
            let offer = self.names.offers.get(*left.of.get(i)?)?;
            let face = offer.face.as_ref()?;
            Some(ListRow { icon: Some(face.icon), parts: self.names.path(offer), note: self.names.word(face).to_string() })
        };
        let telling = |i: usize| left.of.get(i).map(|i| self.telling(*i)).unwrap_or_default();
        let beside = |i: usize, part: usize| left.of.get(i).map(|i| self.beside(*i, part)).unwrap_or_default();
        let picked = panels::menu_list_cx(cx, ui, p, r, id, MenuList { ids: &left.ids, row: &row, telling: &telling, beside: &beside, none, off });
        if let Some(row) = panels::menu_active(cx.panels, id) {
            ui.ctx().accesskit_node_builder(field, |node| node.set_active_descendant(row.accesskit_id()));
        }
        picked.and_then(|i| left.ids.get(i)).copied()
    }
}

enum Did {
    Nothing,
    Closed,
    Chose(Uuid),
}

pub(crate) fn open(cx: &mut Ctx, choice: Box<dyn Choice>) {
    cx.canvas.notice = None;
    cx.canvas.tool = Tool::Select;
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.choosing = Some(Choosing { choice, typed: String::new(), list: Offered::default(), menu: MenuKept::default(), drawn: false });
    }
}

fn one_face_a_class() -> impl Fn(&Store, Obj) -> OwnerFace {
    let faces = RefCell::new(BTreeMap::new());
    move |store, o| faces.borrow_mut().entry(store.class_of(o).ok()).or_insert_with(|| face(store, o)).clone()
}

pub(crate) fn draw(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
    let Some(session) = cx.session.as_ref() else { return };
    let Some(mut open) = uml_mut(cx.notation_states).and_then(|uml| uml.choosing.take()) else { return };
    if let Some(why) = open.choice.over(session.doc()) {
        cx.canvas.notice = Some(why);
        return close(ui);
    }
    open.list.follow(session.token(), || OwnerNames::rows(cx.notation_uis, session.doc(), open.choice.offered(session.doc()), one_face_a_class()));
    let window = ui.ctx().content_rect();
    let (p, id, words) = (*p, open.choice.id(), open.choice.words());
    let area = egui::Area::new(egui_id(id)).role(egui::accesskit::Role::Dialog).accessible_name(words.title.as_str());
    let did = area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        ui.set_min_size(window.size());
        ui.painter().rect_filled(window, 0.0, p.scrim);
        let beside = widgets::veil(ui, window, egui_id(&format!("{id}.veil")));
        let own = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        cx.panels.swap_menu(&mut open.menu);
        let beside = beside.interact_pointer_pos().filter(|_| beside.clicked());
        let did = body(cx, ui, &p, window, beside, &words, &mut open, own);
        cx.panels.swap_menu(&mut open.menu);
        if own && matches!(did, Did::Nothing) {
            dialog::one_at_a_time(ui.ctx(), Some(egui_id(id)));
        }
        did
    });
    match did.inner {
        Did::Nothing => {
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.choosing = Some(open);
            }
        }
        Did::Closed => close(ui),
        Did::Chose(element) => {
            close(ui);
            open.choice.chosen(cx, element);
        }
    }
}

fn close(ui: &egui::Ui) {
    dialog::one_at_a_time(ui.ctx(), None);
    ui.ctx().request_repaint();
}

fn body(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    window: Rect,
    pressed: Option<egui::Pos2>,
    words: &Words,
    open: &mut Choosing,
    own: bool,
) -> Did {
    let id = open.choice.id();
    let held = cx.session.as_ref().is_some_and(|s| s.read_only()).then(|| tr("The project is busy"));
    let width = WIDTH.min((window.width() - 32.0).max(240.0));
    let least = ROWS_AT + menu_list_height(1) + BELOW;
    let wanted = ROWS_AT + menu_list_height(open.list.names.offers.len().clamp(LEAST_ROWS, MOST_ROWS)) + BELOW;
    let size = vec2(width, wanted.min(window.height() - 32.0).max(least));
    let card = match &held {
        Some(held) => {
            let card = dialog::card(ui, p, id, window, size, &words.title);
            let line = ux::text(ui.painter(), card.min + vec2(SIDE, LINE_AT), held, types::SMALL, p.text_secondary, Some(width - 2.0 * SIDE));
            widgets::announce(ui, cx.registry, &format!("{id}.held"), line, held);
            card
        }
        None => dialog::frame(ui, p, id, window, size, &words.title, &words.line),
    };

    let search = format!("{id}.search");
    let field = egui_id(&search);
    if !std::mem::replace(&mut open.drawn, true) {
        ui.data_mut(|d| d.remove::<TextEditState>(field));
    }
    if own {
        dialog::walk(ui, &[field]);
        dialog::hold_keyboard(ui, field);
    }
    let of_the_list = take_list_keys(ui);
    let at = Rect::from_min_size(card.min + vec2(SIDE, FIELD_AT), vec2(width - 2.0 * SIDE, FIELD));
    filter_field_in(cx.registry, ui, p, at, &search, &words.search, &mut open.typed, MAX_NAME);
    let mut waiting = Some(of_the_list);
    let mut give = |ui: &egui::Ui| waiting.take().into_iter().for_each(|keys| ui.input_mut(|i| i.events.extend(keys)));
    if own {
        give(ui);
    }
    let rows = Rect::from_min_max(pos2(card.left(), card.top() + ROWS_AT), pos2(card.right(), card.bottom() - BELOW));
    let none = if open.list.names.offers.is_empty() { &words.nothing } else { &words.no_match };
    let by = Listed { id: &format!("{id}.row"), field, typed: &open.typed, none, off: held.is_some() };
    let chosen = open.list.draw(cx, ui, p, rows, &by);
    give(ui);

    if let Some(element) = chosen {
        return Did::Chose(element);
    }
    let escape = own && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    if escape || pressed.is_some_and(|at| !card.contains(at)) { Did::Closed } else { Did::Nothing }
}

fn take_list_keys(ui: &egui::Ui) -> Vec<Event> {
    let keys = [Key::ArrowDown, Key::ArrowUp, Key::PageDown, Key::PageUp, Key::Enter];
    let of_the_list = |e: &Event| matches!(e, Event::Key { key, pressed: true, modifiers, .. } if keys.contains(key) && modifiers.is_none());
    ui.input_mut(|i| {
        let (taken, left) = std::mem::take(&mut i.events).into_iter().partition(of_the_list);
        i.events = left;
        taken
    })
}
