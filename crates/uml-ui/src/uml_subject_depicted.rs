use archforge_engine::Revision;
use archforge_mof::{Store, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::dialog;
use archforge_shell_api::i18n::{fmt, tr, trn};
use archforge_shell_api::panels::{self, ListRow, Look, MenuKept, MenuList, button_in, focus_ring, menu_list_cx, menu_list_height};
use archforge_shell_api::widgets::{self, egui_id};
use archforge_uml::boundaries::{Appearance, drawn_inside};
use egui::{Key, Modifiers, Rect, Sense, pos2, vec2};

use crate::uml_choose::take_list_keys;
use crate::uml_move_use_case::close;
use crate::uml_state::uml_mut;
use crate::ux::{self, Palette, icons, types};

const ID: &str = "workspace.subject-depicted";
const SAID: &str = "workspace.subject-depicted.said";
const ROWS: &str = "workspace.subject-depicted.rows";
const ROW: &str = "workspace.subject-depicted.row";
const HOW: &str = "workspace.subject-depicted.how";
const CLOSE: &str = "workspace.subject-depicted.close";

const WIDTH: f32 = 514.0;
const SIDE: f32 = 20.0;
const AROUND: f32 = 16.0;
const SAID_AT: f32 = 52.0;
const BETWEEN: f32 = 12.0;
const BUTTON: f32 = 28.0;
const MOST_ROWS: usize = 8;
const HOW_ROWS: usize = 6;

#[derive(Debug)]
pub struct SubjectDepicted {
    goal: Uuid,
    subject: Uuid,
    shown: Option<Shown>,
    menu: MenuKept,
    back: Option<egui::Id>,
}

#[derive(Debug)]
struct Shown {
    at: Revision,
    goal: String,
    subject: String,
    ids: Vec<Uuid>,
    figures: Vec<Uuid>,
    rows: Vec<Appearance>,
}

pub(crate) fn open(cx: &mut Ctx, goal: Uuid, subject: Uuid) {
    cx.canvas.notice = None;
    cx.panels.notice = None;
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.subject_depicted = Some(SubjectDepicted { goal, subject, shown: None, menu: MenuKept::default(), back: None });
    }
}

impl SubjectDepicted {
    fn read(&self, store: &Store, view: &archforge_diagram::ProjectView, at: Revision) -> Option<Shown> {
        let (goal, subject) = (store.by_uuid(self.goal)?, store.by_uuid(self.subject)?);
        let rows = drawn_inside(store, view, goal, subject);
        let ids = |of: fn(&Appearance) -> archforge_mof::Obj| rows.iter().map(|row| store.uuid(of(row)).ok()).collect::<Option<Vec<Uuid>>>();
        let (goal, subject) = (archforge_core::name_of(store, goal), archforge_core::name_of(store, subject));
        Some(Shown { at, goal, subject, ids: ids(|row| row.diagram)?, figures: ids(|row| row.figure)?, rows }).filter(|shown| !shown.rows.is_empty())
    }
}

enum Did {
    Nothing,
    Closed,
    Opened(usize),
}

pub(crate) fn draw(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
    let Some(session) = cx.session.as_ref() else { return };
    let Some(mut open) = uml_mut(cx.notation_states).and_then(|uml| uml.subject_depicted.take()) else { return };
    let (at, first) = (session.token(), open.shown.is_none());
    if open.shown.as_ref().is_none_or(|shown| shown.at != at) {
        let read = open.read(session.doc(), session.view(), at);
        if let (Some(before), Some(now)) = (&open.shown, &read) {
            cx.panels.swap_menu(&mut open.menu);
            panels::menu_list_changed(cx.panels, ROW, menu_list_height(MOST_ROWS.min(before.ids.len())), &before.ids, &now.ids);
            cx.panels.swap_menu(&mut open.menu);
        }
        open.shown = read;
    }
    let Some(shown) = open.shown.take() else {
        cx.canvas.notice = Some(tr("No diagram draws the use case inside that system any more. Nothing was changed."));
        return close(cx, ui, open.back);
    };
    if first {
        open.back = ui.memory(|m| m.focused());
        ui.memory_mut(|m| open.back.into_iter().for_each(|held| m.surrender_focus(held)));
    }
    let window = ui.ctx().content_rect();
    let p = *p;
    let title = tr("This subject cannot be removed yet");
    let area = egui::Area::new(egui_id(ID)).role(egui::accesskit::Role::Dialog).accessible_name(title.as_str());
    let did = area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        ui.set_min_size(window.size());
        ui.painter().rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, egui_id(&format!("{ID}.veil")));
        let own = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        cx.panels.swap_menu(&mut open.menu);
        if first {
            panels::menu_reach(cx.panels, ROW, Some(0));
        }
        let did = body(cx, ui, &p, window, &title, &shown, own);
        cx.panels.swap_menu(&mut open.menu);
        if own && matches!(did, Did::Nothing) {
            dialog::one_at_a_time(ui.ctx(), Some(egui_id(ID)));
        }
        did
    });
    match did.inner {
        Did::Nothing => {
            open.shown = Some(shown);
            if let Some(uml) = uml_mut(cx.notation_states) {
                uml.subject_depicted = Some(open);
            }
        }
        Did::Closed => close(cx, ui, open.back),
        Did::Opened(i) => {
            close(cx, ui, None);
            if let (Some(diagram), Some(figure)) = (shown.ids.get(i), shown.figures.get(i)) {
                archforge_shell_api::canvas::open_cx(cx, *diagram);
                archforge_shell_api::editing::select_cx(cx, vec![open.goal]);
                cx.canvas.centre_on = Some(*figure);
                cx.canvas.focused = true;
            }
        }
    }
}

fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, window: Rect, title: &str, shown: &Shown, own: bool) -> Did {
    let width = WIDTH.min((window.width() - 2.0 * AROUND).max(240.0));
    let inner = width - 2.0 * SIDE;
    let count = shown.rows.len();
    let said = trn("{goal} is drawn inside {subject} on {n} diagram.", "{goal} is drawn inside {subject} on {n} diagrams.", count as u64);
    let said = fmt(&said, &[("goal", &shown.goal), ("subject", &shown.subject), ("n", &count.to_string())]);
    let how = tr("Move the use case out of the boundary there, or remove it from the diagram. Then remove the subject. Nothing was changed.");
    let how_set = ux::galley_rows(ui.painter(), &how, types::SMALL, p.text_secondary, Some(inner), HOW_ROWS);
    let row = ux::galley(ui.painter(), "", types::UI, p.text, None).size().y.max(1.0);
    let fixed = SAID_AT + 2.0 * BETWEEN + how_set.size().y + SIDE + BUTTON + SIDE;
    let room = window.height() - 2.0 * AROUND - fixed;
    let least = menu_list_height(count.min(2));
    let said_rows = ((room - least) / row).floor().max(1.0) as usize;
    let said_set = ux::galley_rows(ui.painter(), &said, types::UI, p.text, Some(inner), said_rows);
    let list = menu_list_height(count.min(MOST_ROWS)).min((room - said_set.size().y).max(least));
    let card = dialog::card(ui, p, ID, window, vec2(width, fixed + said_set.size().y + list), title);
    let left = card.left() + SIDE;

    let said_at = Rect::from_min_size(pos2(left, card.top() + SAID_AT), vec2(inner, said_set.size().y));
    if said_set.elided {
        ui.interact(said_at, egui_id(SAID), Sense::hover()).on_hover_text(&said);
    }
    ui.painter().galley(said_at.min, said_set, p.text.into());
    widgets::announce(ui, cx.registry, SAID, said_at, &said);

    let stops = [egui_id(ROWS), egui_id(CLOSE)];
    if own {
        dialog::walk(ui, &stops);
        dialog::hold_keyboard(ui, ui.memory(|m| m.focused()).filter(|at| stops.contains(at)).unwrap_or(egui_id(ROWS)));
    }
    let rows = Rect::from_min_size(pos2(card.left(), said_at.bottom() + BETWEEN), vec2(width, list));
    let opened = diagrams(cx, ui, p, rows, shown, own);

    let how_at = Rect::from_min_size(pos2(left, rows.bottom() + BETWEEN), how_set.size());
    ui.painter().galley(how_at.min, how_set, p.text_secondary.into());
    widgets::announce(ui, cx.registry, HOW, how_at, &how);
    let word = tr("Close");
    let wide = (ux::galley(ui.painter(), &word, types::UI, p.text, None).size().x + 20.0).ceil();
    let close_at = pos2(card.right() - SIDE - wide, card.bottom() - SIDE - BUTTON);
    let (_, closed) = button_in(cx.registry, ui, p, CLOSE, close_at, &word, Look::Primary, true, None);
    let escape = own && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    match opened {
        Some(i) => Did::Opened(i),
        None if escape || closed.clicked() => Did::Closed,
        None => Did::Nothing,
    }
}

fn diagrams(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, shown: &Shown, own: bool) -> Option<usize> {
    let held = ui.interact(r, egui_id(ROWS), Sense::focusable_noninteractive());
    widgets::record_visible(ui, cx.registry, ROWS, "menu", r);
    let keys = own && held.has_focus();
    let waiting = if keys { Vec::new() } else { take_list_keys(ui) };
    let row = |i: usize| {
        let Appearance { name, path, .. } = shown.rows.get(i)?;
        let (parts, owner) = (vec![name.clone()], path.clone());
        Some(ListRow { icon: Some(&icons::USE_CASE_DIAGRAM), parts, owner, note: String::new(), refused: false })
    };
    let (telling, beside) = (|_: usize| Vec::new(), |_: usize, _: usize| Vec::new());
    let list = MenuList { ids: &shown.ids, row: &row, telling: &telling, beside: &beside, none: "", off: false };
    let picked = menu_list_cx(cx, ui, p, r, ROW, list);
    ui.input_mut(|i| i.events.extend(waiting));
    let active = panels::menu_active(cx.panels, ROW);
    ui.ctx().accesskit_node_builder(held.id, |node| {
        node.set_role(egui::accesskit::Role::Menu);
        node.set_label(tr("Diagrams"));
        active.into_iter().for_each(|row| node.set_active_descendant(row.accesskit_id()));
    });
    focus_ring(ui.painter(), p, r.shrink2(vec2(8.0, 0.0)), 5.0, &held);
    picked
}
