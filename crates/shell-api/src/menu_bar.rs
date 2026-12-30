use egui::Rect;

use crate::cx::Ctx;

pub struct Hold<'a> {
    pub open: Option<&'static str>,
    pub chosen: Option<&'static str>,
    pub back: Option<egui::Id>,
    pub rect: Option<Rect>,
    pub refusing: Option<Rect>,
    pub held: &'a mut Option<egui::Id>,
}

pub fn on(rect: Option<Rect>, ctx: &egui::Context) -> bool {
    ctx.input(|i| (i.pointer.any_down() || i.pointer.any_released()) && rect.zip(i.pointer.interact_pos()).is_some_and(|(bar, at)| bar.contains(at)))
}

pub fn ends_cx(cx: &mut Ctx, ctx: &egui::Context, id: egui::Id, lost: bool, focused: bool) -> bool {
    let bar = &mut cx.menu_bar;
    let pressed = bar.open.is_none() && (on(bar.rect, ctx) || on(bar.refusing, ctx));
    let edit = bar.open == Some("edit") || bar.chosen.is_some_and(|r| r.starts_with("edit.")) || pressed;
    if bar.back == Some(id) && edit {
        *bar.held = Some(id);
        return false;
    }
    let held = bar.held.take_if(|h| *h == id).is_some();
    lost || (held && !focused)
}
