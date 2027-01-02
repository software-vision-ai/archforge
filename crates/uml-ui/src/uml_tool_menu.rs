use archforge_shell_api::cx::Ctx;
use archforge_shell_api::panels::control_cx;
use egui::{Key, Modifiers, Rect, Stroke, StrokeKind, pos2, vec2};

use crate::ux::{self, Icon, Palette, icons, types};

const SEPARATOR: f32 = 13.0;
const HEADING: f32 = 40.0;
const FOOT: f32 = 12.0;
const EDGE: f32 = 8.0;

pub(crate) struct Row {
    pub key: &'static str,
    pub word: String,
    pub icon: &'static Icon,
}

pub(crate) struct ToolMenu<'a> {
    pub id: &'static str,
    pub heading: Option<String>,
    pub width: f32,
    pub step: f32,
    pub rows: &'a [Row],
    pub line_above: Option<usize>,
    pub current: usize,
}

pub(crate) fn draw(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, anchor: Rect, menu: &ToolMenu<'_>) -> Option<usize> {
    let ToolMenu { id, heading, width, step, rows, line_above, current } = menu;
    let paint = ui.painter().clone();
    let (above, below) = if heading.is_some() { (HEADING, FOOT) } else { (EDGE, EDGE) };
    let last = rows.len().saturating_sub(1);
    let room = r.height() - 2.0 * EDGE - above - below - line_above.map_or(0.0, |_| SEPARATOR);
    let step = (room / rows.len() as f32).clamp(24.0, *step);
    let row_top = |i: usize| above + i as f32 * step + if line_above.is_some_and(|line| i >= line) { SEPARATOR } else { 0.0 };
    let size = vec2(width.min(r.width() - 2.0 * EDGE), row_top(last) + step + below);
    let x = (anchor.center().x - size.x / 2.0).clamp(r.left() + EDGE, (r.right() - size.x - EDGE).max(r.left() + EDGE));
    let y = (anchor.top() - EDGE - size.y).max(r.top() + EDGE);
    let m = Rect::from_min_size(pos2(x, y), size);
    ux::shadow(&paint, m, 10.0, p.shadow);
    paint.rect_filled(m, 10.0, p.surface);
    paint.rect_stroke(m, 10.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    if let Some(heading) = heading {
        ux::text(&paint, m.min + vec2(16.0, 14.0), &heading.to_uppercase(), types::EYEBROW, p.text_secondary, Some(size.x - 32.0));
    }
    if let Some(line) = line_above {
        let y = m.top() + row_top(*line) - SEPARATOR / 2.0 - 1.0;
        paint.line_segment([pos2(m.left() + 16.0, y), pos2(m.right() - 16.0, y)], Stroke::new(1.0, p.border));
    }
    let (down, up, enter) = ui.input_mut(|i| {
        (i.consume_key(Modifiers::NONE, Key::ArrowDown), i.consume_key(Modifiers::NONE, Key::ArrowUp), i.consume_key(Modifiers::NONE, Key::Enter))
    });
    let mut focus = cx.canvas.menu_focus.unwrap_or(*current).min(last);
    if down {
        focus = (focus + 1).min(last);
    }
    if up {
        focus = focus.saturating_sub(1);
    }
    if down || up {
        cx.canvas.menu_focus = Some(focus);
    }
    let mut picked = enter.then_some(focus);
    for (i, item) in rows.iter().enumerate() {
        let row = Rect::from_min_size(m.min + vec2(8.0, row_top(i)), vec2(size.x - 16.0, step - 2.0));
        let resp = control_cx(cx, ui, &format!("{id}.{}", item.key), "menu-item", row, true).accessible_name(item.word.as_str());
        let on = i == *current;
        let keyed = cx.canvas.menu_focus == Some(i);
        if on {
            paint.rect_filled(row, 6.0, p.accent_tint);
        } else if resp.hovered() || keyed {
            paint.rect_filled(row, 6.0, p.page);
        }
        if keyed && on {
            paint.rect_stroke(row, 6.0, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        }
        ux::icon_mid(&paint, row.left_center() + vec2(18.0, 0.0), item.icon, if on { p.accent } else { p.text_secondary });
        let ink = if on { p.accent } else { p.text };
        ux::text_mid(&paint, row.left() + 36.0, row.center().y, &item.word, types::UI, ink, Some(row.width() - 64.0));
        if on {
            ux::icon_mid(&paint, row.right_center() - vec2(16.0, 0.0), &icons::TICK, p.accent);
        }
        if resp.clicked() {
            picked = Some(i);
        }
    }
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| m.contains(pos) || anchor.contains(pos)));
    if picked.is_some() || outside || ui.input(|i| i.key_pressed(Key::Escape)) {
        cx.canvas.popover = None;
        cx.canvas.menu_focus = None;
    }
    if picked.is_none() && outside {
        cx.canvas.dismissing = true;
    }
    picked
}
