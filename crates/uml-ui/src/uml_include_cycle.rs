use archforge_shell_api::cx::Ctx;
use archforge_shell_api::dialog;
use archforge_shell_api::i18n::tr;
use archforge_shell_api::panels::{Look, button_in};
use archforge_shell_api::widgets::{self, egui_id};
use archforge_uml::inclusions::InclusionRule;
use egui::{Key, Modifiers, Rect, Sense, pos2, vec2};

use crate::uml_said::{included_pair, inclusion_said};
use crate::uml_state::uml_mut;
use crate::ux::{self, Palette, types};

const ID: &str = "workspace.include-cycle";
const PAIR: &str = "workspace.include-cycle.pair";
const SAID: &str = "workspace.include-cycle.said";
const LEFT: &str = "workspace.include-cycle.left";
const CLOSE: &str = "workspace.include-cycle.close";

const WIDTH: f32 = 514.0;
const SIDE: f32 = 20.0;
const AROUND: f32 = 16.0;
const SAID_AT: f32 = 84.0;
const BELOW_SAID: f32 = 20.0;
const BUTTON: f32 = 28.0;
const ARROW: &str = "→";
const BESIDE_ARROW: f32 = 7.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    NotMade,
    AsItWas,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IncludeCycle {
    rule: Box<InclusionRule>,
    left: Left,
}

pub(crate) fn open(cx: &mut Ctx, rule: Box<InclusionRule>, left: Left) {
    cx.canvas.notice = None;
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.include_cycle = Some(IncludeCycle { rule, left });
    }
}

pub(crate) fn draw(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
    let Some(open) = uml_mut(cx.notation_states).and_then(|uml| uml.include_cycle.take()).filter(|_| cx.session.is_some()) else { return };
    let window = ui.ctx().content_rect();
    let p = *p;
    let title = tr("This would create an include cycle");
    let area = egui::Area::new(egui_id(ID)).role(egui::accesskit::Role::Dialog).accessible_name(title.as_str());
    let stays = area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        ui.set_min_size(window.size());
        ui.painter().rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, egui_id(&format!("{ID}.veil")));
        let own = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        let stays = body(cx, ui, &p, window, &title, &open, own);
        if own && stays {
            dialog::one_at_a_time(ui.ctx(), Some(egui_id(ID)));
        }
        stays
    });
    if stays.inner {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.include_cycle = Some(open);
        }
    } else {
        dialog::one_at_a_time(ui.ctx(), None);
        ui.memory_mut(|m| m.focused().into_iter().for_each(|held| m.surrender_focus(held)));
        cx.canvas.focused = true;
        ui.ctx().request_repaint();
    }
}

fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, window: Rect, title: &str, open: &IncludeCycle, own: bool) -> bool {
    let width = WIDTH.min((window.width() - 2.0 * AROUND).max(240.0));
    let inner = width - 2.0 * SIDE;
    let whole = inclusion_said(&open.rule);
    let left = match open.left {
        Left::NotMade => tr("No relationship was created."),
        Left::AsItWas => tr("The relationship was not changed."),
    };
    let left_set = ux::galley(ui.painter(), &left, types::SMALL, p.text_secondary, Some(inner));
    let row = ux::galley(ui.painter(), "", types::UI, p.text, None).size().y.max(1.0);
    let below = BELOW_SAID + left_set.size().y + SIDE + BUTTON + SIDE;
    let rows = ((window.height() - 2.0 * AROUND - SAID_AT - below) / row).floor().max(1.0) as usize;
    let said = ux::galley_rows(ui.painter(), &whole, types::UI, p.text, Some(inner), rows);
    let card = dialog::card(ui, p, ID, window, vec2(width, SAID_AT + said.size().y + below), title);
    let at = card.min + vec2(SIDE, 0.0);

    pair(cx, ui, p, Rect::from_min_size(at + vec2(0.0, dialog::LINE_AT), vec2(inner, types::SMALL.line)), &open.rule);
    let said_at = Rect::from_min_size(at + vec2(0.0, SAID_AT), vec2(inner, said.size().y));
    if said.elided {
        ui.interact(said_at, egui_id(SAID), Sense::hover()).on_hover_text(&whole);
    }
    ui.painter().galley(said_at.min, said, p.text.into());
    widgets::announce(ui, cx.registry, SAID, said_at, &whole);
    let left_at = Rect::from_min_size(pos2(at.x, said_at.bottom() + BELOW_SAID), left_set.size());
    ui.painter().galley(left_at.min, left_set, p.text_secondary.into());
    widgets::announce(ui, cx.registry, LEFT, left_at, &left);

    if own {
        dialog::walk(ui, &[egui_id(CLOSE)]);
        dialog::hold_keyboard(ui, egui_id(CLOSE));
    }
    let word = tr("Close");
    let wide = (ux::galley(ui.painter(), &word, types::UI, p.text, None).size().x + 20.0).ceil();
    let close_at = pos2(card.right() - SIDE - wide, card.bottom() - SIDE - BUTTON);
    let (_, closed) = button_in(cx.registry, ui, p, CLOSE, close_at, &word, Look::Primary, true, None);
    let escape = own && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    !(escape || closed.clicked())
}

fn pair(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, rule: &InclusionRule) {
    let [including, included] = included_pair(rule);
    let set = |text: &str, width: Option<f32>| ux::galley(ui.painter(), text, types::SMALL, p.text_secondary, width);
    let arrow = set(ARROW, None);
    let room = r.width() - arrow.size().x - 2.0 * BESIDE_ARROW;
    let first = set(&including, Some((room - set(&included, None).size().x).max(room / 2.0)));
    let second = set(&included, Some(room - first.size().x.min(room)));
    let cut = first.elided || second.elided;
    let mut x = r.left();
    for part in [first, arrow, second] {
        let size = part.size();
        ui.painter().galley(pos2(x, r.center().y - size.y / 2.0), part, p.text_secondary.into());
        x += size.x + BESIDE_ARROW;
    }
    let whole = format!("{including} {ARROW} {included}");
    let resp = widgets::name_text(ui.interact(r, egui_id(PAIR), Sense::hover()), &whole);
    widgets::record_visible(ui, cx.registry, PAIR, "label", r);
    if cut {
        resp.on_hover_text(whole);
    }
}
