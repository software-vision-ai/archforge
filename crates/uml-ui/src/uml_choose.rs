use archforge_mof::{Store, Uuid};
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::dialog::{self, LINE_AT};
use archforge_shell_api::i18n::tr;
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::panels::{MenuKept, filter_field_in, menu_list_height};
use archforge_shell_api::widgets::{self, egui_id};
use archforge_uml::commands::MAX_NAME;
use egui::text_edit::TextEditState;
use egui::{Event, Key, Modifiers, Rect, pos2, vec2};

use crate::uml_panel::{Listed, OwnerList, OwnerRow};
use crate::uml_state::uml_mut;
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
    fn rows(&self, uis: &[&'static dyn NotationUi], store: &Store) -> Vec<OwnerRow>;
    fn over(&self, store: &Store) -> Option<String>;
    fn chosen(&self, cx: &mut Ctx, id: Uuid);
}

#[derive(Debug)]
pub struct Choosing {
    choice: Box<dyn Choice>,
    typed: String,
    list: OwnerList,
    menu: MenuKept,
    drawn: bool,
}

impl Choosing {
    pub(crate) fn set_aside(&mut self) {
        self.drawn = false;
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
        uml.choosing = Some(Choosing { choice, typed: String::new(), list: OwnerList::default(), menu: MenuKept::default(), drawn: false });
    }
}

pub(crate) fn draw(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
    let Some(session) = cx.session.as_ref() else { return };
    let Some(mut open) = uml_mut(cx.notation_states).and_then(|uml| uml.choosing.take()) else { return };
    if let Some(why) = open.choice.over(session.doc()) {
        cx.canvas.notice = Some(why);
        return close(ui);
    }
    open.list.follow(session.token(), || open.choice.rows(cx.notation_uis, session.doc()));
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
    let wanted = ROWS_AT + menu_list_height(open.list.len().clamp(LEAST_ROWS, MOST_ROWS)) + BELOW;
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
    let none = if open.list.len() == 0 { &words.nothing } else { &words.no_match };
    let by = Listed { id: &format!("{id}.row"), field, typed: &open.typed, none, off: held.is_some() };
    let chosen = open.list.listed(cx, ui, p, rows, &by);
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
