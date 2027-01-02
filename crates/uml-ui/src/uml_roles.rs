use std::collections::HashMap;

use archforge_engine::{EngineError, Revision};
use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::kinds::OwnerFace;
use archforge_shell_api::notation_ui::{NotationUi, OpenEditor, Subject};
use archforge_shell_api::panels::{
    self, FIELD, Look, PAD, button_least, control_cx, escape_gives_up, focus_ring, path_field_cx, refusal, reveal_cx, select_element_cx,
};
use archforge_shell_api::widgets::{self, egui_id};
use egui::{Pos2, Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::{Value as Json, json};

use crate::uml_inclusion::Including;
use crate::uml_panel::{OwnerList, OwnerRow, owner_select};
use crate::uml_participation::Participating;
use crate::uml_state::{ROLES, menus, uml, uml_mut};
use crate::uml_use_cases::owner_rows;
use crate::ux::{self, Palette, icons, types};

const CANCEL_WIDTH: f32 = 84.0;
const APPLY_WIDTH: f32 = 88.0;

const KINDS: [&dyn Kind; 2] = [&Participating, &Including];

pub(crate) struct Role {
    pub key: &'static str,
    pub label: fn() -> String,
    pub gone: fn() -> String,
}

pub(crate) trait Kind: Sync {
    fn id(&self) -> &'static str;
    fn roles(&self) -> &'static [Role; 2];
    fn ends(&self, store: &Store, line: Obj) -> Option<[Obj; 2]>;
    fn source(&self, store: &Store, line: Obj) -> Option<usize>;
    fn offered(&self, store: &Store, line: Obj, side: usize, across: Obj) -> Vec<(Obj, Option<String>)>;
    fn refused(&self, cx: &CtxRef, line: Obj, onto: [Obj; 2]) -> Option<String>;
    fn sentence(&self, picked: bool, called: [&str; 2]) -> String;
    fn pick_first(&self) -> String;
    fn moves_hint(&self) -> String;

    fn above(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: Pos2, width: f32, subject: &Subject) -> f32 {
        let _ = (cx, ui, p, width, subject);
        at.y
    }

    fn below(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, id: Uuid, called: [&str; 2]) -> f32 {
        let _ = (cx, ui, p, id, called);
        at.top()
    }
}

pub(crate) fn kind_of(store: &Store, line: Obj) -> Option<&'static dyn Kind> {
    KINDS.into_iter().find(|kind| kind.ends(store, line).is_some())
}

#[derive(Debug)]
pub struct Pick {
    line: Uuid,
    ends: [Option<Uuid>; 2],
    refused: Option<(Revision, EngineError)>,
    lost: bool,
    turn: usize,
}

impl Pick {
    fn of(line: Uuid) -> Pick {
        Pick { line, ends: [None; 2], refused: None, lost: false, turn: 0 }
    }

    fn any(&self) -> bool {
        self.ends.iter().any(Option::is_some)
    }

    pub(crate) fn open(&self) -> OpenEditor {
        self.any().then(|| ((Some(self.line), self.turn), self.refused.as_ref().map(|(_, why)| why.to_string())))
    }
}

#[derive(Debug)]
pub struct Offered {
    of: (Uuid, usize, Uuid),
    list: OwnerList,
}

pub(crate) fn retain_valid(pick: &mut Option<Pick>, store: &Store) {
    let Some(kept) = pick else { return };
    let Some(ends) = store.by_uuid(kept.line).and_then(|line| kind_of(store, line)?.ends(store, line)) else {
        *pick = None;
        return;
    };
    for (end, now) in kept.ends.iter_mut().zip(ends) {
        let onto = end.map(|id| store.by_uuid(id));
        kept.lost |= onto == Some(None);
        if onto == Some(None) || onto == Some(Some(now)) {
            *end = None;
        }
    }
    if !kept.any() && !kept.lost {
        *pick = None;
    }
}

fn plain(row: OwnerRow) -> OwnerRow {
    OwnerRow { face: row.face.map(|face| OwnerFace { word: String::new(), ..face }), ..row }
}

fn end_row(uis: &[&'static dyn NotationUi], store: &Store, o: Obj) -> Option<OwnerRow> {
    let id = store.uuid(o).ok()?;
    let called = store.by_name(archforge_uml::named_element::NAME, &archforge_core::name_of(store, o));
    let mut alike: Vec<Obj> = called.into_iter().filter(|x| store.class_of(*x).ok() == store.class_of(o).ok()).collect();
    if !alike.contains(&o) {
        alike.push(o);
    }
    owner_rows(uis, store, alike).into_iter().find(|row| row.id == id)
}

fn offered(uis: &[&'static dyn NotationUi], store: &Store, offers: Vec<(Obj, Option<String>)>) -> Vec<OwnerRow> {
    let (ends, whys): (Vec<Obj>, Vec<Option<String>>) = offers.into_iter().unzip();
    let whys: HashMap<Uuid, String> = ends.iter().zip(whys).filter_map(|(o, why)| Some((store.uuid(*o).ok()?, why?))).collect();
    let rows = owner_rows(uis, store, ends).into_iter();
    let mut rows: Vec<OwnerRow> = rows.map(|row| OwnerRow { why: whys.get(&row.id).cloned(), ..plain(row) }).collect();
    rows.sort_by_key(|row| row.why.is_some());
    rows
}

fn select_id(kind: &dyn Kind, side: usize) -> String {
    format!("{}.{}", kind.id(), kind.roles()[side].key)
}

fn called(row: &OwnerRow) -> &str {
    row.path.last().map(String::as_str).unwrap_or_default()
}

struct Shown {
    line: Obj,
    written: [OwnerRow; 2],
    rows: [OwnerRow; 2],
    onto: [Obj; 2],
    picked: bool,
    said: Result<String, String>,
}

fn read(cx: &Ctx, kind: &dyn Kind, id: Uuid) -> Option<Shown> {
    let session = cx.session.as_ref()?;
    let (uis, store) = (cx.notation_uis, session.doc());
    let line = store.by_uuid(id)?;
    let now = kind.ends(store, line)?;
    let pick = uml(cx.notation_states).and_then(|uml| uml.role_pick.as_ref()).filter(|pick| pick.line == id);
    let ends = pick.map_or([None; 2], |pick| pick.ends.map(|end| end.and_then(|id| store.by_uuid(id))));
    let onto = [ends[0].unwrap_or(now[0]), ends[1].unwrap_or(now[1])];
    let written = [end_row(uis, store, now[0])?, end_row(uis, store, now[1])?];
    let picked = ends.iter().any(Option::is_some);
    let rows = if picked { [end_row(uis, store, onto[0])?, end_row(uis, store, onto[1])?] } else { written.clone() };
    let refused = pick.and_then(|pick| pick.refused.as_ref()).filter(|(at, _)| *at == session.token()).map(|(_, why)| refusal(uis, why));
    let refused = refused.or_else(|| picked.then(|| kind.refused(&cx.cx_ref(), line, onto)).flatten());
    let said = refused.map_or_else(|| Ok(kind.sentence(picked, [called(&rows[0]), called(&rows[1])])), Err);
    Some(Shown { line, written, rows, onto, picked, said })
}

fn pick(cx: &mut Ctx, id: Uuid, side: usize, to: Option<Uuid>) {
    let Some(uml) = uml_mut(cx.notation_states) else { return };
    let mut pick = uml.role_pick.take().filter(|pick| pick.line == id).unwrap_or_else(|| Pick::of(id));
    if let Some(end) = pick.ends.get_mut(side) {
        *end = to;
    }
    pick.refused = None;
    pick.turn += 1;
    uml.role_pick = pick.any().then_some(pick);
    cx.panels.notice = None;
}

fn apply(cx: &mut Ctx, kind: &dyn Kind, id: Uuid) {
    let Some(ends) = uml(cx.notation_states).and_then(|uml| uml.role_pick.as_ref()).filter(|pick| pick.line == id).map(|pick| pick.ends) else {
        return;
    };
    let Some(session) = cx.session.as_mut() else { return };
    let Some(params) = moves(session.doc(), kind, id, ends) else { return };
    match session.execute("uml.relationship.reconnect", &params) {
        Ok(_) => drop_pick(cx),
        Err(why) => {
            let at = session.token();
            if let Some(pick) = uml_mut(cx.notation_states).and_then(|uml| uml.role_pick.as_mut()) {
                pick.refused = Some((at, why));
            }
        }
    }
}

fn moves(store: &Store, kind: &dyn Kind, id: Uuid, ends: [Option<Uuid>; 2]) -> Option<Json> {
    let source = kind.source(store, store.by_uuid(id)?)?;
    let end = |side: usize| if side == source { "source" } else { "target" };
    let id = id.to_string();
    Some(match ends.map(|end| end.map(|id| id.to_string())) {
        [Some(first), Some(second)] => json!({ "relationship": id, "end": end(0), "class": first, "other": second }),
        [Some(first), None] => json!({ "relationship": id, "end": end(0), "class": first }),
        [None, Some(second)] => json!({ "relationship": id, "end": end(1), "class": second }),
        [None, None] => return None,
    })
}

fn drop_pick(cx: &mut Ctx) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.role_pick = None;
    }
    cx.panels.notice = None;
}

fn go_to(cx: &mut Ctx, id: Uuid) {
    let shown = cx.session.as_ref().and_then(|s| {
        let store = s.doc();
        let node = archforge_diagram::commands::nodes_showing(store, store.by_uuid(cx.canvas.active?)?, store.by_uuid(id)?).first().copied()?;
        store.uuid(node).ok()
    });
    select_element_cx(cx, id);
    cx.canvas.centre_on = shown;
}

fn go_button(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Pos2, id: &str, name: &str) -> bool {
    let live = panels::going(cx, ui, id);
    let ui = live.as_ref().unwrap_or(ui);
    let words = fmt(&tr("Go to {name}"), &[("name", name)]);
    let b = Rect::from_min_size(at, Vec2::splat(FIELD));
    let resp = control_cx(cx, ui, id, "button", b, true).accessible_name(&words).on_hover_text(&words);
    let paint = ui.painter();
    if resp.hovered() {
        paint.rect_filled(b, 6.0, p.page);
    }
    paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_in(paint, Rect::from_center_size(b.center(), Vec2::splat(14.0)), &icons::ARROW, p.text_secondary);
    focus_ring(paint, p, b, 6.0, &resp);
    resp.clicked()
}

pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject, kind: &dyn Kind) {
    let own = cx.registry.drawn();
    let Some(id) = subject.id else { return };
    if let Some(uml) = uml_mut(cx.notation_states)
        && let Some(pick) = uml.role_pick.as_mut()
        && std::mem::take(&mut pick.lost)
    {
        pick.turn += 1;
        cx.panels.notice = Some(match (pick.ends, kind.roles()) {
            ([None, Some(_)], [first, _]) => (first.gone)(),
            ([Some(_), None], [_, second]) => (second.gone)(),
            _ => tr(crate::uml_slots::MEANWHILE),
        });
    }
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    let top = kind.above(cx, ui, p, pos2(left, y), width, subject);
    let Some(shown) = read(cx, kind, id) else { return };
    let mut y = top;
    let beside = (width - FIELD - 8.0).max(0.0);
    let mut fields = [Rect::NOTHING; 2];
    let mut go = None;
    for (i, (role, row)) in kind.roles().iter().zip(&shown.rows).enumerate() {
        let (select, label, at) = (select_id(kind, i), (role.label)(), pos2(left, y));
        let field = match cx.looking_only {
            true => path_field_cx(cx, ui, p, at, beside, &select, &label, "", &row.path),
            false => owner_select(cx, ui, p, at, beside, &select, &label, &row.path, "", menus::ROLE.at(i)),
        };
        if go_button(cx, ui, p, pos2(field.right() + 8.0, field.top()), &format!("{select}.go"), called(row)) {
            go = Some(row.id);
        }
        y = field.bottom() + 12.0;
        fields[i] = field;
    }
    y = said(cx, ui, p, Rect::from_min_size(pos2(left, y + 4.0), vec2(width, 0.0)), kind, &shown.said);
    if !cx.looking_only {
        y = buttons(cx, ui, p, pos2(left + width, y + 16.0), kind, id, shown.picked);
    }
    if shown.picked {
        reveal_cx(cx, ui, ROLES, Rect::from_min_max(pos2(left, top), pos2(left + width, y)));
    }
    y += 16.0;
    if !cx.looking_only {
        y = crate::uml_relate::hint_at(ui.painter(), p, pos2(left, y), width, &kind.moves_hint());
    }
    let written = [called(&shown.written[0]), called(&shown.written[1])];
    y = kind.below(cx, ui, p, Rect::from_min_size(pos2(left, y), vec2(width, 0.0)), id, written);
    crate::uml_stereotypes::section_for(cx, ui, p, r, y, shown.line);
    for (side, field) in fields.into_iter().enumerate() {
        if cx.panels.menu == Some(menus::ROLE.at(side)) && !cx.looking_only {
            choose(cx, ui, p, kind, (side, field), id, &shown);
        }
    }
    if let Some(to) = go {
        go_to(cx, to);
    } else if shown.picked && escape_gives_up(cx, ui, own) {
        drop_pick(cx);
        ui.ctx().request_repaint();
    }
}

fn choose(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, kind: &dyn Kind, (side, field): (usize, Rect), id: Uuid, shown: &Shown) {
    let (now, across, written) = (&shown.rows[side], &shown.rows[1 - side], &shown.written[side]);
    let Some((store, token)) = cx.session.as_ref().map(|s| (s.doc(), s.token())) else { return };
    let of = (id, side, across.id);
    let kept = uml_mut(cx.notation_states).and_then(|uml| uml.role_offers.take()).filter(|kept| kept.of == of);
    let mut kept = kept.unwrap_or_else(|| Offered { of, list: OwnerList::default() });
    kept.list.follow(token, || offered(cx.notation_uis, store, kind.offered(store, shown.line, side, shown.onto[1 - side])));
    let picked = kept.list.menu(cx, ui, p, field, &select_id(kind, side), Some(now.id));
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.role_offers = Some(kept);
    }
    if let Some(to) = picked {
        pick(cx, id, side, Some(to).filter(|to| *to != written.id));
        ui.ctx().request_repaint();
    }
}

fn said(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, kind: &dyn Kind, said: &Result<String, String>) -> f32 {
    let (key, words, tall) = match said {
        Ok(words) => {
            let g = ux::galley_rows(ui.painter(), words, types::SMALL, p.text_secondary, Some(at.width()), 6);
            let tall = g.size().y;
            ui.painter().galley(at.min, g, p.text_secondary.into());
            ("said", words, tall)
        }
        Err(why) => ("refused", why, crate::uml_nary::refusal_box(ui.painter(), p, at.min, at.width(), why)),
    };
    let (id, area) = (format!("{}.{key}", kind.id()), Rect::from_min_size(at.min, vec2(at.width(), tall)));
    ui.interact(area, egui_id(&id), egui::Sense::hover()).on_hover_text(words);
    widgets::announce(ui, cx.registry, &id, area, words);
    area.bottom()
}

fn buttons(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, right_top: Pos2, kind: &dyn Kind, id: Uuid, picked: bool) -> f32 {
    let (cancel_word, apply_word) = (tr("Cancel"), tr("Apply"));
    let (cancel, apply_id) = (format!("{}.cancel", kind.id()), format!("{}.apply", kind.id()));
    let off = (!picked).then(|| kind.pick_first());
    let wide = |label: &str, least: f32| (ux::galley(ui.painter(), label, types::UI, p.text, None).size().x + 20.0).ceil().max(least);
    let apply_at = right_top - vec2(wide(&apply_word, APPLY_WIDTH), 0.0);
    let cancel_at = apply_at - vec2(8.0 + wide(&cancel_word, CANCEL_WIDTH), 0.0);
    let (at, cancelled) = button_least(cx.registry, ui, p, &cancel, cancel_at, &cancel_word, Look::Secondary, picked, off.as_deref(), CANCEL_WIDTH);
    let (_, applied) = button_least(cx.registry, ui, p, &apply_id, apply_at, &apply_word, Look::Primary, picked, off.as_deref(), APPLY_WIDTH);
    if picked && (cancelled.clicked() || applied.clicked()) {
        let by_keyboard = cancelled.has_focus() || applied.has_focus();
        if applied.clicked() {
            apply(cx, kind, id);
        } else {
            drop_pick(cx);
        }
        let done = uml(cx.notation_states).is_none_or(|uml| uml.role_pick.is_none());
        if by_keyboard && done {
            ui.memory_mut(|m| m.request_focus(egui_id(&select_id(kind, 0))));
        }
        ui.ctx().request_repaint();
    }
    at.bottom()
}
