use std::collections::BTreeMap;

use archforge_engine::{EngineError, Revision};
use archforge_mof::{Obj, Store, Uuid, name_key};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, language, tr};
use archforge_shell_api::kinds::OwnerFace;
use archforge_shell_api::notation_ui::{Detail, MenuId, NotationUi, OpenEditor, Subject};
use archforge_shell_api::panels::{
    self, FIELD, Look, PAD, PATH_SEP, ROW, button_in, button_least, control_cx, escape_gives_up, focus_ring, name_field_as_cx, path_field_cx,
    refusal, reveal_cx, section_cx, select_element_cx,
};
use archforge_shell_api::widgets::{self, egui_id, row_name};
use archforge_uml::participations::{self, Participation};
use egui::{Rect, Stroke, StrokeKind, Vec2, pos2, vec2};
use serde_json::{Value as Json, json};

use crate::uml_panel::{OwnerList, OwnerRow, owner_select, package_parts};
use crate::uml_state::{PARTICIPATION, menus, uml, uml_mut};
use crate::uml_use_case::face;
use crate::uml_use_cases::owner_rows;
use crate::ux::{self, Icon, Palette, icons, types};

const SAID: &str = "workspace.properties.association.said";
const REFUSED: &str = "workspace.properties.association.refused";
const CANCEL: &str = "workspace.properties.association.cancel";
const APPLY: &str = "workspace.properties.association.apply";
const NO_DIRECTION: &str = "workspace.properties.association.direction.remove";
const NO_AGGREGATION: &str = "workspace.properties.association.aggregation.remove";
const ROWS: &str = "workspace.properties.associations";

const CANCEL_WIDTH: f32 = 84.0;
const APPLY_WIDTH: f32 = 88.0;

struct Side {
    id: &'static str,
    go: &'static str,
    menu: MenuId,
}

const SIDES: [Side; 2] = [
    Side { id: "workspace.properties.association.actor", go: "workspace.properties.association.actor.go", menu: menus::ASSOCIATION_ACTOR },
    Side { id: "workspace.properties.association.use-case", go: "workspace.properties.association.use-case.go", menu: menus::ASSOCIATION_USE_CASE },
];

#[derive(Debug)]
pub struct Pick {
    association: Uuid,
    ends: [Option<Uuid>; 2],
    refused: Option<(Revision, EngineError)>,
    lost: bool,
    turn: usize,
}

impl Pick {
    fn of(association: Uuid) -> Pick {
        Pick { association, ends: [None; 2], refused: None, lost: false, turn: 0 }
    }

    fn any(&self) -> bool {
        self.ends.iter().any(Option::is_some)
    }

    pub(crate) fn open(&self) -> OpenEditor {
        self.any().then(|| ((Some(self.association), self.turn), self.refused.as_ref().map(|(_, why)| why.to_string())))
    }
}

#[derive(Debug)]
pub struct Offered {
    of: (Uuid, usize, Uuid),
    list: OwnerList,
}

pub(crate) fn retain_valid(pick: &mut Option<Pick>, store: &Store) {
    let Some(kept) = pick else { return };
    let Some(of) = store.by_uuid(kept.association).and_then(|a| participations::of(store, a)) else {
        *pick = None;
        return;
    };
    for (end, now) in kept.ends.iter_mut().zip([of.actor, of.goal]) {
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

pub(crate) fn detail(store: &Store, o: Obj) -> Option<Detail> {
    participations::of(store, o)?;
    let named = !archforge_core::name_of(store, o).is_empty();
    let way = archforge_uml::commands::package_of(store, o).map(|package| package_parts(store, package)).unwrap_or_default();
    Some(Detail { kind: if named { tr("Association") } else { String::new() }, way, sep: PATH_SEP })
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

fn offered(uis: &[&'static dyn NotationUi], store: &Store, a: Obj, of: Participation, side: usize, other: Obj) -> Vec<OwnerRow> {
    let all = match side {
        0 => archforge_uml::commands::all_packages(store).into_iter().flat_map(|package| archforge_uml::actors::actors(store, package)).collect(),
        _ => archforge_uml::use_cases::all(store),
    };
    let (end, across) = if side == 0 { (of.actor_end, of.goal_end) } else { (of.goal_end, of.actor_end) };
    let taken = |id: Uuid| store.by_uuid(id).is_some_and(|onto| participations::ends_problem(store, a, [(end, onto), (across, other)]).is_some());
    let why = |id: Uuid| taken(id).then(|| tr("associated already"));
    let mut rows: Vec<OwnerRow> = owner_rows(uis, store, all).into_iter().map(|row| OwnerRow { why: why(row.id), ..plain(row) }).collect();
    rows.sort_by_key(|row| row.why.is_some());
    rows
}

fn last(path: &[String]) -> &str {
    path.last().map(String::as_str).unwrap_or_default()
}

struct Given {
    id: &'static str,
    words: Vec<String>,
    ends: Vec<usize>,
    remove: String,
    set: (&'static str, Json),
}

fn given(store: &Store, a: Obj, of: Participation, called: [&str; 2]) -> Vec<Given> {
    let ends = [of.actor_end, of.goal_end];
    let in_file = archforge_uml::figures::member_ends(store, a).unwrap_or(ends);
    let chosen = |which: [bool; 2]| -> Vec<usize> {
        let on = ends.iter().zip(which).filter(|(_, on)| *on);
        on.filter_map(|(end, _)| in_file.iter().position(|e| e == end)).collect()
    };
    let navigable = ends.map(|end| archforge_uml::figures::navigable(store, a, end));
    let direction = match navigable {
        [false, false] => None,
        [true, true] => Some(tr("It has a direction to both ends.")),
        [to_actor, _] => Some(fmt(&tr("It has a direction, to {name}."), &[("name", if to_actor { called[0] } else { called[1] })])),
    };
    let aggregated = ends.map(|end| crate::uml_relate::aggregation(store, end));
    let held = aggregated.iter().enumerate().filter_map(|(part, kind)| {
        let words = match kind {
            0 => return None,
            1 => tr("It is an aggregation: {whole} is the whole, {part} its part."),
            _ => tr("It is a composition: {whole} is the whole, {part} its part."),
        };
        Some(fmt(&words, &[("whole", called[1 - part]), ("part", called[part])]))
    });
    let held: Vec<String> = held.collect();
    let of_direction = direction.map(|words| Given {
        id: NO_DIRECTION,
        words: vec![words],
        ends: chosen(navigable),
        remove: tr("Remove direction"),
        set: ("navigable", json!(false)),
    });
    let of_aggregation = (!held.is_empty()).then(|| Given {
        id: NO_AGGREGATION,
        words: held,
        ends: chosen(aggregated.map(|kind| kind > 0)),
        remove: if aggregated.contains(&2) { tr("Remove composition") } else { tr("Remove aggregation") },
        set: ("aggregation", json!("none")),
    });
    of_direction.into_iter().chain(of_aggregation).collect()
}

struct Shown {
    association: Obj,
    of: Participation,
    onto: [Obj; 2],
    rows: [OwnerRow; 2],
    picked: bool,
    said: Result<String, String>,
    given: Vec<Given>,
}

fn read(cx: &Ctx, id: Uuid) -> Option<Shown> {
    let session = cx.session.as_ref()?;
    let (uis, store) = (cx.notation_uis, session.doc());
    let association = store.by_uuid(id)?;
    let of = participations::of(store, association)?;
    let pick = uml(cx.notation_states).and_then(|uml| uml.participation.as_ref()).filter(|pick| pick.association == id);
    let ends = pick.map_or([None; 2], |pick| pick.ends.map(|end| end.and_then(|id| store.by_uuid(id))));
    let onto = [ends[0].unwrap_or(of.actor), ends[1].unwrap_or(of.goal)];
    let was = [end_row(uis, store, of.actor)?, end_row(uis, store, of.goal)?];
    let given = given(store, association, of, [last(&was[0].path), last(&was[1].path)]);
    let picked = ends.iter().any(Option::is_some);
    let rows = if picked { [end_row(uis, store, onto[0])?, end_row(uis, store, onto[1])?] } else { was };
    let refused = pick.and_then(|pick| pick.refused.as_ref()).filter(|(at, _)| *at == session.token()).map(|(_, why)| refusal(uis, why));
    let problem = || {
        let problem = participations::ends_problem(store, association, [(of.actor_end, onto[0]), (of.goal_end, onto[1])])?;
        Some(panels::said(uis, &problem.reason(store)).unwrap_or_else(|| problem.why(store, onto[0], onto[1])))
    };
    let words = if picked { tr("After Apply, {actor} participates in {goal}.") } else { tr("{actor} participates in {goal}.") };
    let sentence = fmt(&words, &[("actor", last(&rows[0].path)), ("goal", last(&rows[1].path))]);
    let said = refused.or_else(problem).map_or(Ok(sentence), Err);
    Some(Shown { association, of, onto, rows, picked, said, given })
}

fn pick(cx: &mut Ctx, id: Uuid, side: usize, to: Option<Uuid>) {
    let Some(uml) = uml_mut(cx.notation_states) else { return };
    let mut pick = uml.participation.take().filter(|pick| pick.association == id).unwrap_or_else(|| Pick::of(id));
    if let Some(end) = pick.ends.get_mut(side) {
        *end = to;
    }
    pick.refused = None;
    pick.turn += 1;
    uml.participation = pick.any().then_some(pick);
    cx.panels.notice = None;
}

fn apply(cx: &mut Ctx, id: Uuid) {
    let Some(ends) = uml(cx.notation_states).and_then(|uml| uml.participation.as_ref()).filter(|pick| pick.association == id).map(|pick| pick.ends)
    else {
        return;
    };
    let Some(session) = cx.session.as_mut() else { return };
    let Some(params) = moves(session.doc(), id, ends) else { return };
    match session.execute("uml.relationship.reconnect", &params) {
        Ok(_) => drop_pick(cx),
        Err(why) => {
            let at = session.token();
            if let Some(pick) = uml_mut(cx.notation_states).and_then(|uml| uml.participation.as_mut()) {
                pick.refused = Some((at, why));
            }
        }
    }
}

fn moves(store: &Store, id: Uuid, ends: [Option<Uuid>; 2]) -> Option<Json> {
    let a = store.by_uuid(id)?;
    let actor_first = archforge_uml::figures::member_ends(store, a)?[0] == participations::of(store, a)?.actor_end;
    let end = |actor: bool| if actor == actor_first { "source" } else { "target" };
    let id = id.to_string();
    Some(match ends.map(|end| end.map(|id| id.to_string())) {
        [Some(actor), Some(goal)] => json!({ "relationship": id, "end": end(true), "class": actor, "other": goal }),
        [Some(actor), None] => json!({ "relationship": id, "end": end(true), "class": actor }),
        [None, Some(goal)] => json!({ "relationship": id, "end": end(false), "class": goal }),
        [None, None] => return None,
    })
}

fn drop_pick(cx: &mut Ctx) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.participation = None;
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

fn go_button(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, id: &str, name: &str) -> bool {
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

pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject) {
    let own = cx.registry.drawn();
    let Some(id) = subject.id else { return };
    if let Some(uml) = uml_mut(cx.notation_states)
        && let Some(pick) = uml.participation.as_mut()
        && std::mem::take(&mut pick.lost)
    {
        pick.turn += 1;
        cx.panels.notice = Some(match pick.ends {
            [None, Some(_)] => tr("The actor you picked was removed in the meantime."),
            [Some(_), None] => tr("The use case you picked was removed in the meantime."),
            _ => tr(crate::uml_slots::MEANWHILE),
        });
    }
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    name_field_as_cx(cx, ui, p, pos2(left, y), width, subject, "uml.relationship.rename", "relationship", "workspace.properties.name");
    let Some(shown) = read(cx, id) else { return };
    let top = y + 17.0 + FIELD + 12.0;
    let mut y = top;
    let beside = (width - FIELD - 8.0).max(0.0);
    let mut fields = [Rect::NOTHING; 2];
    let mut go = None;
    for (i, (side, row)) in SIDES.iter().zip(&shown.rows).enumerate() {
        let (label, at) = (if i == 0 { tr("Actor") } else { tr("Use case") }, pos2(left, y));
        let field = match cx.looking_only {
            true => path_field_cx(cx, ui, p, at, beside, side.id, &label, "", &row.path),
            false => owner_select(cx, ui, p, at, beside, side.id, &label, &row.path, "", side.menu),
        };
        if go_button(cx, ui, p, pos2(field.right() + 8.0, field.top()), side.go, last(&row.path)) {
            go = Some(row.id);
        }
        y = field.bottom() + 12.0;
        fields[i] = field;
    }
    y = said(cx, ui, p, Rect::from_min_size(pos2(left, y + 4.0), vec2(width, 0.0)), &shown.said);
    if !cx.looking_only {
        y = buttons(cx, ui, p, pos2(left + width, y + 16.0), id, shown.picked);
    }
    if shown.picked {
        reveal_cx(cx, ui, PARTICIPATION, Rect::from_min_max(pos2(left, top), pos2(left + width, y)));
    }
    y += 16.0;
    if !cx.looking_only {
        y = crate::uml_relate::hint_at(ui.painter(), p, pos2(left, y), width, &crate::uml_relate::moves_hint());
    }
    y = given_rows(cx, ui, p, Rect::from_min_size(pos2(left, y), vec2(width, 0.0)), id, &shown.given);
    crate::uml_stereotypes::section_for(cx, ui, p, r, y, shown.association);
    for (i, side) in SIDES.iter().enumerate() {
        if cx.panels.menu == Some(side.menu) && !cx.looking_only {
            choose(cx, ui, p, (i, fields[i]), id, &shown);
        }
    }
    if let Some(to) = go {
        go_to(cx, to);
    } else if shown.picked && escape_gives_up(cx, ui, own) {
        drop_pick(cx);
        ui.ctx().request_repaint();
    }
}

fn choose(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, (side, field): (usize, Rect), id: Uuid, shown: &Shown) {
    let (now, across) = (&shown.rows[side], &shown.rows[1 - side]);
    let Some((store, token)) = cx.session.as_ref().map(|s| (s.doc(), s.token())) else { return };
    let of = (id, side, across.id);
    let kept = uml_mut(cx.notation_states).and_then(|uml| uml.participants.take()).filter(|kept| kept.of == of);
    let mut kept = kept.unwrap_or_else(|| Offered { of, list: OwnerList::default() });
    kept.list.follow(token, || offered(cx.notation_uis, store, shown.association, shown.of, side, shown.onto[1 - side]));
    let current = store.uuid(if side == 0 { shown.of.actor } else { shown.of.goal }).ok();
    let picked = kept.list.menu(cx, ui, p, field, SIDES[side].id, Some(now.id));
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.participants = Some(kept);
    }
    if let Some(to) = picked {
        pick(cx, id, side, Some(to).filter(|to| Some(*to) != current));
        ui.ctx().request_repaint();
    }
}

fn said(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, said: &Result<String, String>) -> f32 {
    let (id, words, tall) = match said {
        Ok(words) => {
            let g = ux::galley_rows(ui.painter(), words, types::SMALL, p.text_secondary, Some(at.width()), 6);
            let tall = g.size().y;
            ui.painter().galley(at.min, g, p.text_secondary.into());
            (SAID, words, tall)
        }
        Err(why) => (REFUSED, why, crate::uml_nary::refusal_box(ui.painter(), p, at.min, at.width(), why)),
    };
    let area = Rect::from_min_size(at.min, vec2(at.width(), tall));
    ui.interact(area, egui_id(id), egui::Sense::hover()).on_hover_text(words);
    widgets::announce(ui, cx.registry, id, area, words);
    area.bottom()
}

fn buttons(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, right_top: egui::Pos2, id: Uuid, picked: bool) -> f32 {
    let (cancel_word, apply_word) = (tr("Cancel"), tr("Apply"));
    let off = (!picked).then(|| tr("Pick another actor or use case first"));
    let wide = |label: &str, least: f32| (ux::galley(ui.painter(), label, types::UI, p.text, None).size().x + 20.0).ceil().max(least);
    let apply_at = right_top - vec2(wide(&apply_word, APPLY_WIDTH), 0.0);
    let cancel_at = apply_at - vec2(8.0 + wide(&cancel_word, CANCEL_WIDTH), 0.0);
    let (at, cancelled) = button_least(cx.registry, ui, p, CANCEL, cancel_at, &cancel_word, Look::Secondary, picked, off.as_deref(), CANCEL_WIDTH);
    let (_, applied) = button_least(cx.registry, ui, p, APPLY, apply_at, &apply_word, Look::Primary, picked, off.as_deref(), APPLY_WIDTH);
    if picked && (cancelled.clicked() || applied.clicked()) {
        let by_keyboard = cancelled.has_focus() || applied.has_focus();
        if applied.clicked() {
            apply(cx, id);
        } else {
            drop_pick(cx);
        }
        let done = uml(cx.notation_states).is_none_or(|uml| uml.participation.is_none());
        if by_keyboard && done {
            ui.memory_mut(|m| m.request_focus(egui_id(SIDES[0].id)));
        }
        ui.ctx().request_repaint();
    }
    at.bottom()
}

fn given_rows(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, id: Uuid, given: &[Given]) -> f32 {
    let mut y = at.top();
    for g in given {
        for words in &g.words {
            let set = ux::galley_rows(ui.painter(), words, types::SMALL, p.text_secondary, Some(at.width()), 6);
            let area = Rect::from_min_size(pos2(at.left(), y), vec2(at.width(), set.size().y));
            ui.painter().galley(area.min, set, p.text_secondary.into());
            widgets::name_text(ui.interact(area, egui_id(&format!("{}.said", g.id)), egui::Sense::hover()), words);
            y = area.bottom() + 8.0;
        }
        if !cx.looking_only {
            let (button, resp) = button_in(cx.registry, ui, p, g.id, pos2(at.left(), y), &g.remove, Look::Secondary, true, None);
            if resp.clicked() {
                take_away(cx, id, g);
            }
            y = button.bottom() + 16.0;
        }
    }
    y
}

fn take_away(cx: &mut Ctx, id: Uuid, given: &Given) {
    let Some(session) = cx.session.as_mut() else { return };
    let (field, value) = &given.set;
    let out = session.batch(&given.remove, |b| {
        for end in &given.ends {
            b.execute("uml.association.set-end", &json!({ "association": id.to_string(), "end": end, *field: value }))?;
        }
        Ok(())
    });
    cx.panels.notice = out.err().map(|e| refusal(cx.notation_uis, &e));
}

#[derive(Debug)]
pub struct Listed {
    of: (Obj, Revision, &'static str),
    rows: Vec<Row>,
}

#[derive(Debug)]
struct Row {
    id: Uuid,
    control: String,
    name: String,
    icon: &'static Icon,
    note: Vec<String>,
    said: String,
}

fn rows(uis: &[&'static dyn NotationUi], store: &Store, o: Obj) -> Vec<Row> {
    let word = tr("Association");
    let mut out: Vec<(Uuid, String, Obj, String)> = Vec::new();
    for a in archforge_uml::relations::relationships_of(store, o) {
        if !store.class_of(a).is_ok_and(archforge_uml::is_association) {
            continue;
        }
        let Ok(id) = store.uuid(a) else { continue };
        let ends: Vec<Obj> = archforge_uml::nary::ends(store, a).into_iter().filter_map(|end| archforge_uml::nary::end_type(store, end)).collect();
        let mut others: Vec<Obj> = ends.iter().copied().filter(|end| *end != o).collect();
        others.dedup();
        let first = others.first().copied().unwrap_or(o);
        let called = |x: &Obj| archforge_shell_api::notation_ui::label(uis, store, *x);
        let names = if others.is_empty() { called(&o) } else { others.iter().map(called).collect::<Vec<_>>().join(", ") };
        out.push((id, names, first, archforge_core::name_of(store, a)));
    }
    out.sort_by_cached_key(|(id, name, ..)| (name_key(name), *id));
    let placed: Vec<(String, Vec<String>)> =
        out.iter().map(|(_, name, other, _)| (name_key(name), crate::uml_use_cases::owner_path(store, *other))).collect();
    let mut named: BTreeMap<&str, usize> = BTreeMap::new();
    let mut together: BTreeMap<&(String, Vec<String>), usize> = BTreeMap::new();
    for at in &placed {
        *named.entry(&at.0).or_default() += 1;
        *together.entry(at).or_default() += 1;
    }
    let row = |((id, name, other, called), at): ((Uuid, String, Obj, String), &(String, Vec<String>))| {
        let alone = named.get(at.0.as_str()) == Some(&1);
        let note = match together.get(at) {
            Some(1) if !alone => at.1.clone(),
            Some(2..) if !called.is_empty() => vec![called.clone()],
            _ => vec![word.clone()],
        };
        let said = row_name([name.as_str(), &word, &called, &at.1.join(PATH_SEP)]);
        Row { id, control: format!("{ROWS}.{id}"), name, icon: face(store, other).icon, note, said }
    };
    out.into_iter().zip(&placed).map(row).collect()
}

pub(crate) fn section(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, o: Obj, none: &str) -> f32 {
    let Some((store, token)) = cx.session.as_ref().map(|s| (s.doc(), s.token())) else { return y };
    let of = (o, token, language());
    let kept = uml_mut(cx.notation_states).and_then(|uml| uml.associations.take()).filter(|kept| kept.of == of);
    let listed = kept.unwrap_or_else(|| Listed { of, rows: rows(cx.notation_uis, store, o) });
    let rows = &listed.rows;
    let title = fmt(&tr("Associations · {n}"), &[("n", &rows.len().to_string())]);
    let mut y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0) - 6.0;
    let width = (r.width() - 2.0 * PAD).max(0.0);
    if rows.is_empty() {
        let g = ux::galley_rows(ui.painter(), none, types::CAPTION, p.text_muted, Some(width), 4);
        let tall = g.size().y;
        ui.painter().galley(pos2(r.left() + PAD, y + 4.0), g, p.text_muted.into());
        y += tall + 14.0;
    }
    let live = panels::going(cx, ui, ROWS);
    let ui = live.as_ref().unwrap_or(ui);
    for row in rows {
        let at = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, ROW));
        if row_at(cx, ui, p, at, row).clicked() {
            select_element_cx(cx, row.id);
        }
        y += ROW;
    }
    cx.registry.reach_past(y);
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.associations = Some(listed);
    }
    y + 10.0
}

fn row_at(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Rect, row: &Row) -> egui::Response {
    let resp = control_cx(cx, ui, &row.control, "row", at, true).accessible_name(&row.said).on_hover_text(&row.said);
    if !ui.is_rect_visible(at) {
        return resp;
    }
    let paint = ui.painter();
    if resp.contains_pointer() {
        paint.rect_filled(at, 6.0, p.page);
    }
    let (mid, room) = (at.center().y, (at.width() - 44.0).max(0.0));
    ux::icon_mid(paint, pos2(at.left() + 17.0, mid), row.icon, p.text_secondary);
    let fits = |text: &str| ux::galley(paint, text, types::SMALL, p.text_muted, None).size().x <= room / 2.0;
    let note = ux::galley(paint, &ux::cut_front(&row.note, PATH_SEP, fits).0, types::SMALL, p.text_muted, Some(room / 2.0));
    let note_at = pos2(at.right() - 10.0 - note.size().x, mid - note.size().y / 2.0);
    let _ = ux::text_mid(paint, at.left() + 34.0, mid, &row.name, types::UI, p.text, Some((room - note.size().x - 8.0).max(0.0)));
    paint.galley(note_at, note, p.text_muted.into());
    focus_ring(paint, p, at, 6.0, &resp);
    resp
}
