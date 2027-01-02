use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasher, RandomState};

use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::dialog::{self, LINE_AT};
use archforge_shell_api::i18n::{language, tr, tr_ctx};
use archforge_shell_api::kinds::OwnerFace;
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::owner_names::{Face, OwnerNames};
use archforge_shell_api::panels::{self, ListRow, Look, MenuKept, MenuList, button_in, filter_field_in, menu_list_height};
use archforge_shell_api::search::{Folded, Typed, fold, starts};
use archforge_shell_api::widgets::{self, egui_id};
use archforge_uml::commands::MAX_NAME;
use egui::text_edit::TextEditState;
use egui::{Event, Key, Modifiers, Rect, Sense, pos2, vec2};

use crate::uml_move_use_case::close;
use crate::uml_state::uml_mut;
use crate::uml_use_case::face;
use crate::ux::{self, Palette, types};

const SIDE: f32 = 20.0;
const FIELD_AT: f32 = 81.0;
const FIELD: f32 = 32.0;
const ROWS_AT: f32 = 130.0;
const LEAST_ROWS: usize = 2;
const MOST_ROWS: usize = 10;

const ASKING: Form = Form { width: 440.0, above: 34.0, below: 124.0 };
const PICKING: Form = Form { width: 376.0, above: 0.0, below: 12.0 };
const KEYS_AT: f32 = 24.0;
const BESIDE_KEY: f32 = 8.0;
const BETWEEN_KEYS: f32 = 24.0;
const BUTTON: f32 = 28.0;
const CANCEL: &str = "cancel";
const CONFIRM: &str = "confirm";

#[derive(Clone, Copy)]
struct Form {
    width: f32,
    above: f32,
    below: f32,
}

pub(crate) struct Words {
    pub title: String,
    pub line: String,
    pub search: String,
    pub nothing: String,
    pub no_match: String,
    pub asks: Option<Asks>,
}

pub(crate) struct Asks {
    pub heading: String,
    pub reach: String,
    pub confirm: String,
    pub gone: String,
}

pub(crate) trait Choice: std::fmt::Debug {
    fn id(&self) -> &'static str;
    fn words(&self, uis: &[&'static dyn NotationUi], store: &Store) -> Words;
    fn offered(&self, store: &Store) -> Vec<(Obj, Option<String>)>;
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
    back: OnceCell<Option<egui::Id>>,
}

impl Choosing {
    pub(crate) fn set_aside(&mut self) {
        self.drawn = false;
    }
}

#[derive(Debug, Default)]
struct Offered {
    names: OwnerNames,
    refused: HashMap<Uuid, String>,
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
    reached: Option<Uuid>,
}

struct Listed<'a> {
    id: &'a str,
    field: egui::Id,
    typed: &'a str,
    none: &'a str,
    off: bool,
    asks: bool,
}

fn read(uis: &[&'static dyn NotationUi], store: &Store, offered: Vec<(Obj, Option<String>)>) -> (OwnerNames, HashMap<Uuid, String>) {
    let (refused, free): (Vec<_>, Vec<_>) = offered.into_iter().partition(|(_, why)| why.is_some());
    let in_order = free.iter().chain(&refused).map(|(o, _)| *o).collect();
    let names = OwnerNames::rows(uis, store, in_order, one_face_a_class());
    (names, refused.into_iter().filter_map(|(o, why)| Some((store.uuid(o).ok()?, why?))).collect())
}

impl Offered {
    fn follow(&mut self, token: Revision, read: impl FnOnce() -> (OwnerNames, HashMap<Uuid, String>)) {
        let now = Some((token, language()));
        if self.read_for == now {
            return;
        }
        (self.names, self.refused) = read();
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

    fn reached(&self) -> Option<Uuid> {
        self.left.as_ref()?.reached.filter(|id| self.names.offers.iter().any(|offer| offer.id == *id))
    }

    fn gone(&self) -> bool {
        self.reached().is_none() && self.left.as_ref().is_some_and(|left| left.reached.is_some())
    }

    fn may(&self, id: Uuid) -> bool {
        !self.refused.contains_key(&id)
    }

    fn draw(&mut self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, by: &Listed<'_>) -> Option<Uuid> {
        let Listed { id, field, typed, none, off, asks } = *by;
        if self.left.as_ref().is_none_or(|left| left.old || left.typed != typed) {
            let of = self.found(typed);
            let ids: Vec<Uuid> = of.iter().filter_map(|i| self.names.offers.get(*i)).map(|offer| offer.id).collect();
            let before = self.left.take().filter(|before| before.typed == typed);
            match &before {
                Some(before) => panels::menu_list_changed(cx.panels, id, r.height(), &before.ids, &ids),
                None => panels::menu_reach(cx.panels, id, (!ids.is_empty()).then_some(0)),
            }
            let reached = before.and_then(|before| before.reached);
            self.left = Some(Left { typed: typed.to_string(), of, ids, old: false, reached });
        }
        let left = self.left.as_ref()?;
        let row = |i: usize| {
            let offer = self.names.offers.get(*left.of.get(i)?)?;
            let face = offer.face.as_ref()?;
            let (mut path, why) = (self.names.path(offer), self.refused.get(&offer.id));
            let (parts, owner) = if asks { (path.pop().into_iter().collect(), path) } else { (path, Vec::new()) };
            let word = || if asks { String::new() } else { self.names.word(face).to_string() };
            Some(ListRow { icon: Some(face.icon), parts, owner, note: why.cloned().unwrap_or_else(word), refused: why.is_some() })
        };
        let telling = |i: usize| left.of.get(i).map(|i| self.telling(*i)).unwrap_or_default();
        let beside = |i: usize, part: usize| left.of.get(i).map(|i| self.beside(*i, part)).unwrap_or_default();
        let picked = panels::menu_list_cx(cx, ui, p, r, id, MenuList { ids: &left.ids, row: &row, telling: &telling, beside: &beside, none, off });
        if let Some(row) = panels::menu_active(cx.panels, id) {
            ui.ctx().accesskit_node_builder(field, |node| node.set_active_descendant(row.accesskit_id()));
        }
        if let Some(i) = picked.filter(|_| asks) {
            cx.panels.menu_reached = Some((id.to_string(), i));
            ui.ctx().request_repaint();
        }
        let reached = cx.panels.menu_reached.as_ref().filter(|(of, _)| of == id).and_then(|(_, i)| left.ids.get(*i)).copied();
        let picked = picked.filter(|_| !asks).and_then(|i| left.ids.get(i)).copied();
        if reached.is_some() || !self.gone() {
            self.left.iter_mut().for_each(|left| left.reached = reached);
        }
        picked
    }
}

enum Did {
    Nothing,
    Closed,
    Chose(Uuid),
}

pub(crate) fn open(cx: &mut Ctx, choice: Box<dyn Choice>) {
    cx.canvas.notice = None;
    if let Some(uml) = uml_mut(cx.notation_states) {
        let (typed, list, menu) = Default::default();
        uml.choosing = Some(Choosing { choice, typed, list, menu, drawn: false, back: OnceCell::new() });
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
        return close(cx, ui, None);
    }
    let back = *open.back.get_or_init(|| ui.memory(|m| m.focused()));
    open.list.follow(session.token(), || read(cx.notation_uis, session.doc(), open.choice.offered(session.doc())));
    let window = ui.ctx().content_rect();
    let (p, id, words) = (*p, open.choice.id(), open.choice.words(cx.notation_uis, session.doc()));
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
        Did::Closed => close(cx, ui, back),
        Did::Chose(element) => {
            close(cx, ui, None);
            open.choice.chosen(cx, element);
        }
    }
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
    let form = if words.asks.is_some() { ASKING } else { PICKING };
    let width = form.width.min((window.width() - 32.0).max(240.0));
    let around = |rows: usize| ROWS_AT + form.above + menu_list_height(rows) + form.below;
    let wanted = around(open.list.names.offers.len().clamp(LEAST_ROWS, MOST_ROWS));
    let size = vec2(width, wanted.min(window.height() - 32.0).max(around(1)));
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
        let may_confirm = held.is_none() && open.list.reached().is_some_and(|reached| open.list.may(reached));
        let buttons = [(CANCEL, true), (CONFIRM, may_confirm)].into_iter().filter(|(_, live)| *live && words.asks.is_some());
        let stops: Vec<egui::Id> = [field].into_iter().chain(buttons.map(|(part, _)| egui_id(&format!("{id}.{part}")))).collect();
        dialog::walk(ui, &stops);
        dialog::hold_keyboard(ui, ui.memory(|m| m.focused()).filter(|at| stops.contains(at)).unwrap_or(field));
    }
    let (enter, of_the_list) = take_list_keys(ui).into_iter().partition(|e| words.asks.is_some() && is_enter(e));
    let entered = own && !Vec::is_empty(&enter) && ui.memory(|m| m.has_focus(field));
    let at = Rect::from_min_size(card.min + vec2(SIDE, FIELD_AT), vec2(width - 2.0 * SIDE, FIELD));
    filter_field_in(cx.registry, ui, p, at, &search, &words.search, &mut open.typed, MAX_NAME);
    let mut waiting = Some(of_the_list);
    let mut give = |ui: &egui::Ui| waiting.take().into_iter().for_each(|keys: Vec<Event>| ui.input_mut(|i| i.events.extend(keys)));
    if own {
        give(ui);
    }
    let rows = Rect::from_min_max(pos2(card.left(), card.top() + ROWS_AT + form.above), pos2(card.right(), card.bottom() - form.below));
    let none = if open.list.names.offers.is_empty() { &words.nothing } else { &words.no_match };
    let by = Listed { id: &format!("{id}.row"), field, typed: &open.typed, none, off: held.is_some(), asks: words.asks.is_some() };
    let chosen = open.list.draw(cx, ui, p, rows, &by).filter(|element| open.list.may(*element));
    give(ui);

    let did = match &words.asks {
        Some(asks) => {
            if !entered {
                ui.input_mut(|i| i.events.extend(enter));
            }
            ask(cx, ui, p, (card, rows), asks, open, held.as_deref(), entered)
        }
        None => chosen.map_or(Did::Nothing, Did::Chose),
    };
    if !matches!(did, Did::Nothing) {
        return did;
    }
    let escape = own && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    if escape || pressed.is_some_and(|at| !card.contains(at)) { Did::Closed } else { Did::Nothing }
}

fn ask(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, (card, rows): (Rect, Rect), asks: &Asks, open: &Choosing, held: Option<&str>, entered: bool) -> Did {
    let id = open.choice.id();
    let within = card.shrink2(vec2(SIDE, 0.0));
    let gone = open.list.gone();
    let (words, ink) = if gone { (&asks.gone, p.danger) } else { (&asks.heading, p.text_secondary) };
    let set = ux::galley(ui.painter(), words, types::SMALL_STRONG, ink, Some(within.width()));
    let at = Rect::from_min_size(pos2(within.left(), card.top() + ROWS_AT + 3.0), set.size());
    ui.painter().galley(at.min, set, ink.into());
    if gone {
        widgets::announce(ui, cx.registry, &format!("{id}.gone"), at, words);
    } else {
        label(cx, ui, at, &format!("{id}.heading"), words);
    }

    let (cancel, enter, escape) = (tr("Cancel"), tr_ctx("key", "Enter"), tr_ctx("key", "Esc"));
    let keys = [("↑ ↓", &asks.reach), (&enter, &asks.confirm), (&escape, &cancel)];
    keys_line(cx, ui, p, Rect::from_min_size(pos2(within.left(), rows.bottom() + KEYS_AT), vec2(within.width(), 0.0)), id, &keys);

    let reached = open.list.reached();
    let refused = reached.and_then(|reached| open.list.refused.get(&reached)).map(String::as_str);
    let off = held.or(refused).or(reached.is_none().then_some(asks.heading.as_str()));
    let wide = |word: &str| (ux::galley(ui.painter(), word, types::UI, p.text, None).size().x + 20.0).ceil();
    let confirm_at = pos2(within.right() - wide(&asks.confirm), card.bottom() - SIDE - BUTTON);
    let cancel_at = pos2(confirm_at.x - 8.0 - wide(&cancel), confirm_at.y);
    let button = |part: &str| format!("{id}.{part}");
    let (_, cancelled) = button_in(cx.registry, ui, p, &button(CANCEL), cancel_at, &cancel, Look::Secondary, true, None);
    let (_, confirmed) = button_in(cx.registry, ui, p, &button(CONFIRM), confirm_at, &asks.confirm, Look::Primary, off.is_none(), off);
    match reached.filter(|_| off.is_none() && (entered || confirmed.clicked())) {
        Some(element) => Did::Chose(element),
        None if cancelled.clicked() => Did::Closed,
        None => Did::Nothing,
    }
}

fn keys_line(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, id: &str, keys: &[(&str, &String)]) {
    let set = |text: &str| ux::galley(ui.painter(), text, types::SMALL, p.text_secondary, None);
    let pairs: Vec<_> = keys.iter().map(|(key, does)| [set(key), set(does)]).collect();
    let wide: f32 = pairs.iter().flatten().map(|part| part.size().x).sum();
    let between = pairs.len().saturating_sub(1) as f32;
    let free = (r.width() - wide - pairs.len() as f32 * BESIDE_KEY).max(0.0);
    let gap = (free / between.max(1.0)).min(BETWEEN_KEYS);
    let (mut x, mut tall) = (r.left(), 0.0_f32);
    for [key, does] in pairs {
        for (part, after) in [(key, BESIDE_KEY), (does, gap)] {
            let size = part.size();
            ui.painter().galley(pos2(x, r.top()), part, p.text_secondary.into());
            x += size.x + after;
            tall = tall.max(size.y);
        }
    }
    let said = keys.iter().map(|(key, does)| format!("{key} {does}")).collect::<Vec<_>>().join(", ");
    let at = Rect::from_min_size(r.min, vec2(x - gap - r.left(), tall));
    label(cx, ui, at, &format!("{id}.keys"), &said);
}

fn label(cx: &mut Ctx, ui: &egui::Ui, at: Rect, id: &str, words: &str) {
    widgets::record_visible(ui, cx.registry, id, "label", at);
    widgets::name_text(ui.interact(at, egui_id(id), Sense::hover()), words);
}

fn is_enter(e: &Event) -> bool {
    matches!(e, Event::Key { key: Key::Enter, .. })
}

pub(crate) fn take_list_keys(ui: &egui::Ui) -> Vec<Event> {
    let keys = [Key::ArrowDown, Key::ArrowUp, Key::PageDown, Key::PageUp, Key::Enter];
    let of_the_list = |e: &Event| matches!(e, Event::Key { key, pressed: true, modifiers, .. } if keys.contains(key) && modifiers.is_none());
    ui.input_mut(|i| {
        let (taken, left) = std::mem::take(&mut i.events).into_iter().partition(of_the_list);
        i.events = left;
        taken
    })
}
