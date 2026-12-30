use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::slots::{Listed, ReadBack};
use archforge_uml::values::{ReadOnly, ValueForm};
use egui::accesskit::{Role, Toggled};
use egui::{Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use serde_json::{Value as Json, json};

use crate::uml_object_pick::{Pick, Picked};
use crate::uml_state::{menus, uml_mut};
use crate::uml_values::{Field, Typed};
use crate::ux::{self, Icon, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::notation_ui::MenuId;
use archforge_shell_api::panels::{FIELD, PAD, control_cx, run_cx, section_cx, selected_id_cx};
use archforge_shell_api::widgets::{egui_id, record_visible};

pub const SLOT_ID: &str = "workspace.properties.slot";

const LABEL: f32 = 24.0;
const REMOVE: f32 = 28.0;
const READ_ONLY_LINES: usize = 4;

const QUOTES: &str = "Quotes are part of the text. A double quote in it is written \\\"; typed without the backslash, it reads the same.";
const LEFT_OVER: &str = "No classifier gives the object this attribute any more. Its slot can only be cleared.";
const SEVERAL: &str = "The object has {n} slots for this attribute, not one. Clear them to give it a value.";
const GONE: &str = "The value you typed over is gone, so yours was not written. Enter it again to add it.";
const OTHER: &str = "Another value here is not of the attribute's type, and this edit would change it. Correct that one first, or clear the slot.";
const LOST: &str = "The attribute changed while you typed, so “{text}” was not written.";
const CHANGED: &str = "The value changed while you typed, so yours was not written. Enter it again to replace the value there now.";
const ALL_CHANGED: &str = "The values changed while you typed, so yours was not written. Enter it again to replace all of them.";
const RETYPED: &str = "The attribute's type changed while you typed, so yours was not written. Enter it again to add it.";
const UNGIVEN: &str = "A value here is only read, so it cannot be given again with the others. Nothing was written.";
const PASTE_TOO_LONG: &str = "The text pasted is too long and was left out. A value has at most {n} characters.";
const OBJECT_GONE: &str = "The object is gone, so “{text}” was not written.";
pub(crate) const MEANWHILE: &str = "This changed while you were choosing, so nothing was written. Choose again.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotEdit {
    pub object: Uuid,
    pub feature: Uuid,
    pub place: usize,
    pub over: usize,
    pub adds: bool,
    pub was: Had,
    pub text: String,
    pub refused: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Had {
    pub of_type: Option<Uuid>,
    pub values: Vec<ReadBack>,
    pub kept_as: Vec<Option<archforge_mof::ClassId>>,
}

#[derive(Clone, PartialEq)]
enum State {
    NotShown,
    Null,
    Given(Vec<(String, String)>),
    ReadOnly(Vec<String>),
    Data(Vec<(Uuid, String)>),
    Stuck(Vec<String>, String),
}

impl State {
    fn of(store: &Store, l: &Listed, data: bool) -> State {
        let most = archforge_uml::values::MAX_TEXT;
        let shown = |v: Obj| archforge_uml::values::show_within(store, v, most);
        let many = too_many(l);
        let read = if many { READ_ONLY_LINES - 1 } else { l.values.len() };
        let held: Vec<(ReadBack, String)> =
            l.values.iter().take(read).map(|v| (archforge_uml::slots::read_back_within(store, l.feature, *v, most), shown(*v))).collect();
        let whole = |(held, shown): &(ReadBack, String)| match held {
            ReadBack::ReadOnly(ReadOnly { kind, text }) if text.is_empty() => kind.clone(),
            ReadBack::ReadOnly(ReadOnly { kind, text }) => format!("{kind} · {text}"),
            ReadBack::Null | ReadBack::Text(_) | ReadBack::Object(_) | ReadBack::Data(_) => shown.clone(),
        };
        let cut = |v: String| v.chars().take(most).collect::<String>();
        let rest = many.then(|| fmt(&tr("+ {n} more values"), &[("n", &(l.values.len() - read).to_string())]));
        let said = || held.iter().map(|v| cut(whole(v))).chain(rest.clone()).collect();
        if !l.slottable {
            return State::Stuck(said(), tr(LEFT_OVER));
        }
        match (l.slots.len(), held.as_slice()) {
            (0, _) => State::NotShown,
            (1, [(ReadBack::Null, _)]) => State::Null,
            (1, _) if data && !many && held.iter().all(|(v, _)| matches!(v, ReadBack::Data(_))) => {
                let data = |(v, shown): (ReadBack, String)| if let ReadBack::Data(id) = v { Some((id, shown)) } else { None };
                State::Data(held.into_iter().filter_map(data).collect())
            }
            (1, _) if many || held.iter().any(|(v, _)| matches!(v, ReadBack::ReadOnly(_) | ReadBack::Data(_))) => State::ReadOnly(said()),
            (1, _) => {
                let typed = |v| match v {
                    ReadBack::Text(text) => text,
                    ReadBack::Object(id) => id.to_string(),
                    ReadBack::Null | ReadBack::ReadOnly(_) | ReadBack::Data(_) => String::new(),
                };
                State::Given(held.into_iter().map(|(v, shown)| (typed(v), shown)).collect())
            }
            (n, _) => State::Stuck(said(), fmt(&tr(SEVERAL), &[("n", &n.to_string())])),
        }
    }

    fn is_cut(&self) -> bool {
        let (State::ReadOnly(values) | State::Stuck(values, _)) = self else { return false };
        values.iter().any(|v| v.chars().nth(archforge_uml::values::MAX_TEXT - 1).is_some())
    }

    fn said(&self) -> String {
        match self {
            State::NotShown => tr("not shown"),
            State::Null => tr("explicitly null"),
            State::Given(values) if values.is_empty() => tr("No value"),
            State::Given(values) => values.iter().map(|(_, shown)| shown.as_str()).collect::<Vec<_>>().join(", "),
            State::ReadOnly(values) => fmt(&tr("read only, {value}"), &[("value", &values.join(", "))]),
            State::Data(values) if values.is_empty() => tr("No value"),
            State::Data(values) => values.iter().map(|(_, shown)| shown.as_str()).collect::<Vec<_>>().join(", "),
            State::Stuck(values, why) => format!("{}. {why}", values.join(", ")),
        }
    }
}

#[derive(Clone, PartialEq)]
enum Choices {
    Texts(Vec<String>),
    Objects(String),
}

#[derive(Clone, PartialEq)]
struct Line {
    feature: Uuid,
    menus: usize,
    name: String,
    label: String,
    of_type: String,
    type_id: Option<Uuid>,
    state: State,
    choices: Option<Choices>,
    several: bool,
    more: bool,
    unique: bool,
    part: bool,
    quoted: bool,
    data: bool,
    marked: bool,
    type_shown: Option<bool>,
    path_shown: Option<Paths>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Paths {
    No,
    Some,
    All,
}

impl Paths {
    fn of(drawn: bool, undrawn: bool) -> Option<Paths> {
        match (drawn, undrawn) {
            (false, false) => None,
            (false, true) => Some(Paths::No),
            (true, true) => Some(Paths::Some),
            (true, false) => Some(Paths::All),
        }
    }
}

impl Line {
    fn menu(&self, place: usize) -> MenuId {
        let kind = if self.picks_objects() { menus::SLOT_OBJECT } else { menus::SLOT_VALUE };
        kind.at(pair(self.menus, place))
    }

    fn picks_objects(&self) -> bool {
        matches!(self.choices, Some(Choices::Objects(_)))
    }

    fn without_object_names(mut self) -> Line {
        if self.picks_objects()
            && let State::Given(values) = &mut self.state
        {
            values.iter_mut().for_each(|(_, shown)| shown.clear());
        }
        self
    }

    fn is_cut(&self) -> bool {
        self.part || self.state.is_cut()
    }
}

fn too_many(l: &Listed) -> bool {
    l.values.len() > archforge_uml::applications::MAX_VALUES
}

fn lines(store: &Store, o: Obj, diagram: Option<Obj>, selected: Option<Obj>, within: Option<&str>) -> Vec<Line> {
    let ends = archforge_uml::links::association_of(store, o)
        .filter(|_| within.is_none() && archforge_uml::links::is_link_object(store, o))
        .map(|a| archforge_uml::nary::ends(store, a))
        .unwrap_or_default();
    let labels = crate::uml_links::end_labels(store, &ends);
    let line = |l: Listed| {
        let f = l.feature;
        let end = ends.iter().position(|e| *e == f);
        let own = end.and_then(|i| labels.get(i).cloned()).unwrap_or_else(|| archforge_core::name_of(store, f));
        let name = within.map_or_else(|| own.clone(), |within| format!("{within}, {own}"));
        let ty = store.get(f, archforge_uml::typed_element::TYPE).ok().and_then(|v| v.as_ref()).filter(|t| store.is_alive(*t));
        let of_type = ty.map(|t| format!(" : {}", archforge_core::name_of(store, t))).unwrap_or_default();
        let upper = if end.is_some() { Some(1) } else { archforge_uml::modifiers::bounds(store, f).1 };
        let held = l.values.len();
        let data =
            archforge_uml::data_values::data_type(store, f).is_some_and(|ty| !archforge_uml::slots::slottable_features(store, &[ty]).is_empty());
        let state = State::of(store, &l, data);
        let objects = archforge_uml::slots::object_type(store, f).map(|ty| Choices::Objects(archforge_core::name_of(store, ty)));
        Some(Line {
            feature: store.uuid(f).ok()?,
            menus: if within.is_some() { pair(usize::try_from(o.0).ok()?, usize::try_from(f.0).ok()?) } else { usize::try_from(f.0).ok()? },
            label: format!("{}{own}", if l.inherited { "^" } else { "" }),
            name,
            choices: objects.or_else(|| crate::uml_values::choices(store, f).map(Choices::Texts)),
            several: upper != Some(1) || held > 1,
            more: held < archforge_uml::applications::MAX_VALUES && upper.is_none_or(|u| u64::try_from(held).is_ok_and(|n| n < u)),
            unique: archforge_uml::modifiers::flags(store, f).3,
            part: too_many(&l),
            quoted: archforge_uml::values::form_of(store, f) == ValueForm::String,
            data,
            marked: selected.is_some_and(|s| l.slots.contains(&s)),
            type_shown: diagram
                .filter(|_| !of_type.is_empty() && !matches!(state, State::NotShown | State::Stuck(..)))
                .map(|d| !archforge_uml::slot_types::shown_among(store, d, &l.slots).is_empty()),
            path_shown: diagram.and_then(|d| {
                let drawn = l.slots.iter().any(|s| archforge_uml::slot_paths::any_drawn(store, d, *s));
                Paths::of(drawn, l.slots.iter().any(|s| archforge_uml::slot_paths::any_undrawn(store, d, *s)))
            }),
            of_type,
            type_id: type_id(store, f),
            state,
        })
    };
    archforge_uml::slots::listed(store, o).into_iter().filter_map(line).collect()
}

pub(crate) fn pair(a: usize, b: usize) -> usize {
    let sum = a.wrapping_add(b);
    let (even, odd) = if sum.is_multiple_of(2) { (sum / 2, sum.wrapping_add(1)) } else { (sum / 2 + 1, sum) };
    even.wrapping_mul(odd).wrapping_add(b)
}

enum Act {
    Clear,
    Null,
    Pick(usize, String),
    Remove(usize),
    Open,
    AddData,
    OpenMenu(MenuId, usize),
    ShowType(bool),
    ShowPath(bool),
}

struct Frame {
    object: Uuid,
    scope: String,
    depth: usize,
    shared: Shared,
    diagram: Option<Uuid>,
    was: Vec<SlotEdit>,
    open: Vec<SlotEdit>,
    written: Vec<SlotEdit>,
    asked: Vec<(Uuid, Act)>,
    under: Option<Uuid>,
    menu_drawn: bool,
    keyed: Option<Keyed>,
    reached: bool,
}

#[derive(Clone)]
struct Seen {
    at: Option<archforge_engine::Revision>,
    had: std::sync::Arc<Had>,
}

impl Seen {
    fn of(cx: &Ctx, object: Uuid, feature: Uuid) -> Seen {
        Seen { at: revision(cx), had: std::sync::Arc::new(held(cx, object, feature)) }
    }

    fn holds(&mut self, cx: &Ctx, object: Uuid, feature: Uuid) -> bool {
        let now = revision(cx);
        if self.at != now {
            if *self.had != held(cx, object, feature) {
                return false;
            }
            self.at = now;
        }
        true
    }
}

fn revision(cx: &Ctx) -> Option<archforge_engine::Revision> {
    cx.session.as_ref().map(|s| s.token())
}

#[derive(Clone)]
struct Keyed {
    id: egui::Id,
    object: Uuid,
    feature: Uuid,
    seen: Seen,
}

impl Frame {
    fn note_keyed(&mut self, cx: &Ctx, ui: &egui::Ui, id: egui::Id, feature: Uuid) {
        if ui.memory(|m| m.has_focus(id)) && self.keyed.as_ref().is_none_or(|k| k.id != id) {
            self.keyed = Some(Keyed { id, object: self.object, feature, seen: Seen::of(cx, self.object, feature) });
            self.reached = true;
        }
    }

    fn unkeyed(&mut self, cx: &Ctx, ui: &egui::Ui, id: egui::Id) {
        if self.keyed.as_mut().is_some_and(|k| k.id == id && !k.seen.holds(cx, k.object, k.feature)) {
            ui.memory_mut(|m| m.surrender_focus(id));
        }
    }
}

fn refocus(ui: &egui::Ui, keyed: &mut Option<Keyed>, from: &str, to: &str) {
    let (from, to) = (egui_id(from), egui_id(to));
    if let Some(state) = egui::text_edit::TextEditState::load(ui.ctx(), from) {
        state.store(ui.ctx(), to);
    }
    ui.memory_mut(|m| m.request_focus(to));
    if let Some(keyed) = keyed.as_mut().filter(|k| k.id == from) {
        keyed.id = to;
    }
}

#[derive(Default)]
struct Shared {
    pool: Vec<SlotEdit>,
    open: Vec<SlotEdit>,
    lost: Vec<SlotEdit>,
    menu_drawn: bool,
    opened_now: bool,
    meanwhile: bool,
    subjects: Vec<Uuid>,
}

struct Subject {
    o: Obj,
    object: Uuid,
    scope: String,
    within: Option<String>,
    depth: usize,
}

const DEEPEST: usize = 4;

const INDENT: f32 = 14.0;

pub(crate) fn section(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, o: Obj, object: Uuid) -> f32 {
    let open = crate::uml_stereotypes::open_class_diagram(cx);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let diagram = open.filter(|(_, d)| archforge_uml::figures::shows(store, *d, o));
    let none = archforge_uml::slots::listed(store, o).is_empty();
    let title = fmt(&tr("Slots · {n}"), &[("n", &archforge_uml::objects::slots(store, o).len().to_string())]);
    let mut y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0) - 6.0;
    let (left, width) = (r.left() + PAD, (r.width() - 2.0 * PAD).max(0.0));
    if none {
        y = words(ui, p, (left, width), y + 4.0, &tr("No classifier gives the object an attribute yet.")) + 10.0;
    }
    let typed = uml_mut(cx.notation_states).map(|uml| std::mem::take(&mut uml.slots)).unwrap_or_default();
    let slot_menu = |cx: &Ctx| cx.panels.menu.is_some_and(menus::is_of_slot);
    if !slot_menu(cx) {
        ui.memory_mut(|m| m.data.remove::<Opened>(egui_id(OPENED)));
    }
    let subject = Subject { o, object, scope: SLOT_ID.to_string(), within: None, depth: 0 };
    let shared = Shared { pool: typed, ..Shared::default() };
    let (y, mut shared) = body(cx, ui, p, (r, (left, width)), y, diagram, subject, shared);
    if slot_menu(cx) && !shared.menu_drawn && !shared.opened_now {
        cx.panels.menu = None;
        shared.meanwhile |= opened(ui).is_some_and(|o| shared.subjects.contains(&o.object)) && !cx.looking_only;
    }
    shared.lost.append(&mut shared.pool);
    let lost: Vec<String> = shared.lost.into_iter().map(|e| e.text).filter(|text| !text.is_empty() && !cx.looking_only).collect();
    if shared.meanwhile {
        cx.panels.notice = Some(tr(MEANWHILE));
    }
    if !lost.is_empty() {
        cx.panels.notice = Some(fmt(&tr(LOST), &[("text", &lost.join(", "))]));
    }
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.slots = shared.open;
    }
    cx.registry.reach_past(y);
    y
}

#[allow(clippy::too_many_arguments, reason = "a frame is drawn at its place for its subject and what the section's frames share")]
fn body(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    (r, (left, width)): (Rect, (f32, f32)),
    mut y: f32,
    diagram: Option<(Uuid, Obj)>,
    subject: Subject,
    mut shared: Shared,
) -> (f32, Shared) {
    let selected = selected_id_cx(&cx.cx_ref());
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return (y, shared) };
    let on = diagram.filter(|_| subject.depth == 0).map(|(_, d)| d);
    let lines = lines(store, subject.o, on, selected.and_then(|id| store.by_uuid(id)), subject.within.as_deref());
    let (typed, rest): (Vec<SlotEdit>, Vec<SlotEdit>) = std::mem::take(&mut shared.pool).into_iter().partition(|e| e.object == subject.object);
    shared.pool = rest;
    let picks_objects = |e: &SlotEdit| lines.iter().any(|l| l.feature == e.feature && l.picks_objects());
    let (lost, was): (Vec<SlotEdit>, Vec<SlotEdit>) = typed.into_iter().partition(picks_objects);
    shared.lost.extend(lost);
    let focused = ui.memory(egui::Memory::focused);
    let key = egui_id(&format!("{}.keyed", subject.scope));
    let mut keyed = ui.memory_mut(|m| m.data.remove_temp::<Option<Keyed>>(key)).flatten().filter(|k| focused == Some(k.id));
    if let Some(other) = keyed.take_if(|k| k.object != subject.object) {
        ui.memory_mut(|m| m.surrender_focus(other.id));
    }
    let diagram = diagram.filter(|_| subject.depth == 0).map(|(id, _)| id);
    let mut frame = Frame {
        object: subject.object,
        scope: subject.scope,
        depth: subject.depth,
        shared,
        diagram,
        was,
        open: Vec::new(),
        written: Vec::new(),
        asked: Vec::new(),
        under: None,
        menu_drawn: false,
        keyed,
        reached: false,
    };
    for line in &lines {
        let top = y;
        y = attribute(cx, ui, p, (left, width), y, line, &mut frame);
        let on = Rect::from_min_max(pos2(r.left(), top), pos2(r.right(), y));
        if frame.under.is_none() && ui.input(|i| i.pointer.interact_pos().is_some_and(|at| on.contains(at))) {
            frame.under = Some(line.feature);
        }
    }
    let mut shared = std::mem::take(&mut frame.shared);
    shared.menu_drawn |= frame.menu_drawn;
    let lines = lines.into_iter().map(Line::without_object_names).collect();
    shared.meanwhile |= unpressed(cx, ui, &mut frame, (subject.object, diagram), lines);
    shared.lost.append(&mut frame.was);
    let (open, opened_now) = done(cx, ui, frame, diagram);
    shared.open.extend(open);
    shared.opened_now |= opened_now;
    shared.subjects.push(subject.object);
    (y, shared)
}

fn words(ui: &egui::Ui, p: &Palette, (left, width): (f32, f32), y: f32, text: &str) -> f32 {
    let g = ux::galley_rows(ui.painter(), text, types::CAPTION, p.text_muted, Some(width), 6);
    let tall = g.size().y;
    ui.painter().galley(pos2(left, y), g, p.text_muted.into());
    y + tall + 4.0
}

fn value_id(scope: &str, feature: Uuid, place: usize) -> String {
    format!("{scope}.{feature}.value.{place}")
}

fn remove_id(scope: &str, feature: Uuid, place: usize) -> String {
    format!("{}.remove", value_id(scope, feature, place))
}

fn attribute(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, (left, width): (f32, f32), top: f32, line: &Line, frame: &mut Frame) -> f32 {
    let back = ui.painter().add(egui::Shape::Noop);
    let id = format!("{}.{}", frame.scope, line.feature);
    heading(cx, ui, p, Rect::from_min_size(pos2(left, top), vec2(width, LABEL)), &id, line, frame);
    let mut y = top + LABEL;
    let at = |y: f32| Rect::from_min_size(pos2(left, y), vec2(width, FIELD));
    let menu = line.menu(0);
    let typing = frame.was.iter().any(|e| e.feature == line.feature);
    match (&line.state, &line.choices) {
        (State::Data(_), _) => y = data(cx, ui, p, (left, width), y, &id, line, frame),
        (State::NotShown | State::Null, _) if line.data && !typing => y = data(cx, ui, p, (left, width), y, &id, line, frame),
        (State::Stuck(values, why), _) => {
            y = kept(cx, ui, p, at(y), &id, line, values, false, frame).0;
            ux::icon_in(ui.painter(), Rect::from_min_size(pos2(left, y + 2.0), vec2(12.0, 12.0)), &icons::WARNING, p.warning);
            y = words(ui, p, (left + 18.0, (width - 18.0).max(0.0)), y, why) + 2.0;
        }
        (State::ReadOnly(values), choices) => {
            let picking = choices.is_some() && cx.panels.menu == Some(menu);
            let (under, replace) = kept(cx, ui, p, at(y), &id, line, values, !typing && !picking, frame);
            y = under;
            match choices {
                Some(choices) if picking => y = picked(cx, ui, p, at(y), line, choices, 0, frame),
                Some(_) if replace => frame.asked.push((line.feature, Act::OpenMenu(menu, 0))),
                _ if typing => {
                    let said = replacing(line, values).1;
                    y = past(cx, ui, p, at(y), line, 0, &said, frame);
                }
                None if replace => frame.asked.push((line.feature, Act::Open)),
                _ => {}
            }
        }
        (State::Given(values), choices) if !values.is_empty() && (line.several || choices.is_none() || typing) => {
            y = several(cx, ui, p, (left, width), y, &id, line, values, frame)
        }
        (_, Some(choices)) if !typing => y = picked(cx, ui, p, at(y), line, choices, 0, frame),
        (state, _) => {
            follow(ui, frame, line.feature, 0);
            let state = state.said();
            let hint = if matches!(line.state, State::Null) { "null" } else { &state };
            let said = format!("{}: {state}", line.name);
            y = typed(cx, ui, p, at(y), line, Value { place: 0, of: 1, text: "", hint, said }, frame);
            let said = fmt(&tr("Add a value of {name}"), &[("name", &line.name)]);
            y = past(cx, ui, p, at(y), line, 1, &said, frame);
        }
    }
    if let Some(was) = line.type_shown {
        let (mut on, check) = (was, format!("{id}.type"));
        let (eid, now) = (egui_id(&check), Some((frame.object, frame.diagram, was)));
        let reached = ui.memory_mut(|m| m.data.remove_temp::<Option<(Uuid, Option<Uuid>, bool)>>(eid)).flatten();
        if ui.memory(|m| m.has_focus(eid)) && reached.is_some() && reached != now {
            ui.memory_mut(|m| m.surrender_focus(eid));
        }
        archforge_shell_api::panels::check_cx(cx, ui, p, pos2(left, y + 2.0), &check, &tr("Show type on this diagram"), &mut on);
        ui.ctx().accesskit_node_builder(egui_id(&check), |node| {
            node.set_role(Role::CheckBox);
            node.set_toggled(if was { Toggled::True } else { Toggled::False });
            node.set_label(fmt(&tr("Show the type of {name} on this diagram"), &[("name", &line.name)]));
        });
        if on != was {
            frame.asked.push((line.feature, Act::ShowType(on)));
        } else if ui.memory(|m| m.has_focus(eid)) {
            ui.memory_mut(|m| m.data.insert_temp(eid, now));
        }
        y += 24.0;
    }
    if let Some(drawn) = line.path_shown {
        let (was, mixed, check) = (drawn == Paths::All, drawn == Paths::Some, format!("{id}.path"));
        let mut on = was;
        let (eid, now) = (egui_id(&check), Some((frame.object, frame.diagram, drawn)));
        let reached = ui.memory_mut(|m| m.data.remove_temp::<Option<(Uuid, Option<Uuid>, Paths)>>(eid)).flatten();
        if ui.memory(|m| m.has_focus(eid)) && reached.is_some() && reached != now {
            ui.memory_mut(|m| m.surrender_focus(eid));
        }
        let label = tr("Show as path on this diagram");
        archforge_shell_api::panels::check_mixed_cx(cx, ui, p, pos2(left, y + 2.0), &check, &label, &mut on, mixed);
        ui.ctx().accesskit_node_builder(egui_id(&check), |node| {
            node.set_role(Role::CheckBox);
            node.set_toggled(match drawn {
                Paths::No => Toggled::False,
                Paths::Some => Toggled::Mixed,
                Paths::All => Toggled::True,
            });
            node.set_label(fmt(&tr("Show {name} as a path on this diagram"), &[("name", &line.name)]));
        });
        if on != was {
            frame.asked.push((line.feature, Act::ShowPath(on)));
        } else if ui.memory(|m| m.has_focus(eid)) {
            ui.memory_mut(|m| m.data.insert_temp(eid, now));
        }
        y += 24.0;
    }
    if line.marked {
        let tint = Rect::from_min_max(pos2(left - 8.0, top), pos2(left + width + 8.0, y));
        ui.painter().set(back, egui::epaint::RectShape::filled(tint, 6.0, p.accent_tint));
    }
    y + 8.0
}

#[allow(clippy::too_many_arguments, reason = "the data values are drawn at their place for their line and the frame")]
fn data(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, (left, width): (f32, f32), mut y: f32, id: &str, line: &Line, frame: &mut Frame) -> f32 {
    let held = if let State::Data(held) = &line.state { held.clone() } else { Vec::new() };
    for (place, (n, shown)) in held.iter().enumerate() {
        let within = if line.several { nth(line, place) } else { line.name.clone() };
        if line.several {
            let g = ux::galley(ui.painter(), &fmt(&tr("Value {n}"), &[("n", &(place + 1).to_string())]), types::CAPTION, p.text_muted, None);
            ui.painter().galley(pos2(left, y + 12.0 - g.size().y / 2.0), g, p.text_muted.into());
            let hint = fmt(&tr("Remove value {n} of {name}"), &[("n", &(place + 1).to_string()), ("name", &line.name)]);
            let middle = pos2(left + width - 12.0, y + 12.0);
            if icon_button(cx, ui, p, middle, &remove_id(&frame.scope, line.feature, place), (&icons::CLOSE, &hint), line.feature, frame) {
                frame.asked.push((line.feature, Act::Remove(place)));
            }
            y += 26.0;
        }
        let o = cx.session.as_ref().and_then(|s| s.doc().by_uuid(*n));
        let top = y;
        match o.filter(|_| frame.depth < DEEPEST) {
            Some(o) => {
                let subject = Subject { o, object: *n, scope: format!("{SLOT_ID}.{n}"), within: Some(within), depth: frame.depth + 1 };
                let inner = (left + INDENT, (width - INDENT).max(0.0));
                let span = Rect::from_min_max(pos2(inner.0 - 8.0, y), pos2(inner.0 + inner.1 + 8.0, y));
                let shared = std::mem::take(&mut frame.shared);
                let (under, shared) = body(cx, ui, p, (span, inner), y, None, subject, shared);
                frame.shared = shared;
                y = under;
            }
            None => y = words(ui, p, (left + INDENT, (width - INDENT).max(0.0)), y, shown),
        }
        ui.painter().vline(left + 3.0, top..=(y - 8.0).max(top), Stroke::new(2.0, p.border));
    }
    if held.is_empty() || line.more {
        let add = format!("{id}.add");
        let said = fmt(&tr("Add a value of {name}"), &[("name", &line.name)]);
        frame.unkeyed(cx, ui, egui_id(&add));
        let resp = quiet_button(cx, ui, p, pos2(left - 6.0, y - 2.0), &add, &icons::PLUS, &tr("Add value"), &said);
        frame.note_keyed(cx, ui, resp.id, line.feature);
        if resp.clicked() {
            frame.asked.push((line.feature, Act::AddData));
        }
        y += 26.0;
    }
    y
}

fn heading(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, id: &str, line: &Line, frame: &mut Frame) {
    let paint = ui.painter().clone();
    let mid = r.center().y;
    let typing = frame.was.iter().any(|e| e.feature == line.feature && !e.text.trim().is_empty());
    let on = matches!(line.state, State::Null) && !typing;
    let (fill, edge, tint) = if on { (p.accent_tint, p.accent, p.accent) } else { (p.surface, p.border, p.text_muted) };
    let null = ux::galley(&paint, "null", types::CAPTION, tint, None);
    let chip = Rect::from_min_max(pos2(r.right() - 28.0 - null.size().x - 12.0, mid - 9.0), pos2(r.right() - 28.0, mid + 9.0));
    let named = Rect::from_min_max(r.min, pos2((chip.left() - 8.0).max(r.left()), r.bottom()));
    let ink = if matches!(line.state, State::NotShown) { p.text_secondary } else { p.text };
    let name = ux::text_mid(&paint, named.left(), mid, &line.label, types::SMALL, ink, Some(named.width()));
    let room = named.right() - name.right();
    if room > 24.0 {
        ux::text_mid(&paint, name.right(), mid, &line.of_type, types::SMALL, p.text_muted, Some(room));
    }
    let whole = format!("{}{}", line.label, line.of_type);
    record_visible(ui, cx.registry, id, "row", r);
    let resp = ui.interact(named, egui_id(id), Sense::hover());
    ui.ctx().accesskit_node_builder(resp.id, |node| {
        node.set_role(Role::Row);
        node.set_label(format!("{whole}: {}", line.state.said()));
        if line.marked {
            node.set_selected(true);
        }
    });
    if ux::galley(&paint, &whole, types::SMALL, p.text, None).size().x > named.width() {
        resp.on_hover_text(whole);
    }
    if !matches!(line.state, State::Stuck(..)) {
        paint.rect_filled(chip, 4.0, fill);
        paint.rect_stroke(chip, 4.0, Stroke::new(1.0, edge), StrokeKind::Inside);
        paint.galley(pos2(chip.left() + 6.0, mid - null.size().y / 2.0), null, tint.into());
        let key = format!("{id}.null");
        let said = fmt(&tr("{name} is explicitly null"), &[("name", &line.name)]);
        frame.unkeyed(cx, ui, egui_id(&key));
        let resp = control_cx(cx, ui, &key, "toggle", chip.expand2(vec2(2.0, 3.0)), true).on_hover_text(said.as_str()).accessible_name(said);
        ui.ctx().accesskit_node_builder(resp.id, |node| node.set_toggled(if on { Toggled::True } else { Toggled::False }));
        archforge_shell_api::panels::focus_ring(&paint, p, chip, 4.0, &resp);
        frame.note_keyed(cx, ui, resp.id, line.feature);
        if resp.clicked() {
            frame.asked.push((line.feature, if on { Act::Clear } else { Act::Null }));
        }
    }
    if !matches!(line.state, State::NotShown) {
        let hint = fmt(&tr("Clear the slot of {name}"), &[("name", &line.name)]);
        if icon_button(cx, ui, p, pos2(r.right() - 12.0, mid), &format!("{id}.clear"), (&icons::TRASH, &hint), line.feature, frame) {
            frame.asked.push((line.feature, Act::Clear));
        }
    }
}

#[allow(clippy::too_many_arguments, reason = "a button is drawn at its place for its attribute and the frame's edits")]
fn icon_button(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: egui::Pos2,
    id: &str,
    (icon, hint): (&Icon, &str),
    feature: Uuid,
    frame: &mut Frame,
) -> bool {
    let b = Rect::from_center_size(at, vec2(24.0, 24.0));
    ux::icon_in(ui.painter(), Rect::from_center_size(at, vec2(13.0, 13.0)), icon, p.text_secondary);
    frame.unkeyed(cx, ui, egui_id(id));
    let resp = control_cx(cx, ui, id, "button", b, true).on_hover_text(hint).accessible_name(hint);
    archforge_shell_api::panels::focus_ring(ui.painter(), p, b.shrink(2.0), 4.0, &resp);
    frame.note_keyed(cx, ui, resp.id, feature);
    resp.clicked()
}

#[allow(clippy::too_many_arguments, reason = "a select is drawn at its place for its line, its choices and its value")]
fn picked(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect, line: &Line, choices: &Choices, place: usize, frame: &mut Frame) -> f32 {
    let menu = line.menu(place);
    if line.picks_objects() && cx.panels.menu == Some(menu) {
        crate::uml_object_pick::take_keys(cx, ui);
    }
    ui.painter().rect_filled(field, 6.0, p.field);
    let id = value_id(&frame.scope, line.feature, place);
    let values = if let State::Given(values) = &line.state { values.as_slice() } else { &[] };
    let (among, adds) = (values.len() > 1, place > 0 && place >= values.len());
    let (shown, ink) = match (&line.state, values.get(place)) {
        (State::Given(_), Some((text, shown))) => (shown.clone(), if text.is_empty() { p.text_muted } else { p.text }),
        (State::Given(_), None) if !adds => (tr("No value"), p.text_muted),
        (State::Null, _) => ("null".to_string(), p.text_muted),
        (State::NotShown, _) => (tr("not shown"), p.text_muted),
        (State::Given(_) | State::ReadOnly(_) | State::Stuck(..) | State::Data(_), _) => (String::new(), p.text_muted),
    };
    let said = match &line.state {
        _ if adds => fmt(&tr("Add a value of {name}"), &[("name", &line.name)]),
        State::ReadOnly(values) => replacing(line, values).1,
        _ if among => format!("{}: {shown}", nth(line, place)),
        state => format!("{}: {}", line.name, state.said()),
    };
    frame.unkeyed(cx, ui, egui_id(&id));
    let resp = crate::uml_values::select(cx, ui, p, field, field.right() - 28.0, &id, (&shown, ink), said);
    frame.note_keyed(cx, ui, resp.id, line.feature);
    asks_menu(cx, ui, &resp, line, place, frame);
    ui.ctx().accesskit_node_builder(resp.id, |node| node.set_expanded(cx.panels.menu == Some(menu)));
    let offers_not_shown = !among && !adds && !matches!(line.state, State::ReadOnly(_));
    pick_from(cx, ui, p, field, &id, line, choices, place, offers_not_shown, frame);
    field.bottom() + 6.0
}

fn asks_menu(cx: &mut Ctx, ui: &egui::Ui, resp: &egui::Response, line: &Line, place: usize, frame: &mut Frame) {
    let menu = line.menu(place);
    let open = cx.panels.menu == Some(menu);
    archforge_shell_api::panels::select_pressed(cx, ui, resp, menu);
    if !open && cx.panels.menu == Some(menu) {
        cx.panels.menu = None;
        if !cx.looking_only {
            frame.asked.push((line.feature, Act::OpenMenu(menu, place)));
        }
    }
}

#[derive(Clone)]
struct Opened {
    menu: MenuId,
    object: Uuid,
    feature: Uuid,
    place: usize,
    over: Seen,
}

const OPENED: &str = "workspace.properties.slot.opened";

fn opens(cx: &Ctx, ui: &egui::Ui, menu: MenuId, object: Uuid, feature: Uuid, place: usize) {
    let opened = Opened { menu, object, feature, place, over: Seen::of(cx, object, feature) };
    ui.memory_mut(|m| m.data.insert_temp(egui_id(OPENED), opened));
}

fn opened(ui: &egui::Ui) -> Option<Opened> {
    ui.memory(|m| m.data.get_temp::<Opened>(egui_id(OPENED)))
}

#[allow(clippy::too_many_arguments, reason = "a menu is drawn at its control for its line, its choices and its value")]
fn pick_from(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    anchor: Rect,
    id: &str,
    line: &Line,
    choices: &Choices,
    place: usize,
    offers_not_shown: bool,
    frame: &mut Frame,
) {
    let menu = line.menu(place);
    if cx.panels.menu != Some(menu) || cx.looking_only {
        return;
    }
    let its = |o: &Opened| (o.menu, o.object, o.feature, o.place) == (menu, frame.object, line.feature, place);
    let Some(mut opened) = opened(ui).filter(its) else { return };
    if !opened.over.holds(cx, frame.object, line.feature) {
        return;
    }
    ui.memory_mut(|m| m.data.insert_temp(egui_id(OPENED), opened));
    frame.menu_drawn = true;
    frame.under = Some(line.feature);
    let act = match choices {
        Choices::Texts(choices) => {
            let items: Vec<String> = offers_not_shown.then(|| tr("not shown")).into_iter().chain(choices.iter().cloned()).collect();
            let picked = archforge_shell_api::panels::menu_cx(cx, ui, p, anchor, id, &items);
            let choice = |i: usize| i.checked_sub(usize::from(offers_not_shown)).and_then(|i| choices.get(i));
            picked.map(|i| choice(i).map_or(Act::Clear, |choice| Act::Pick(place, choice.clone())))
        }
        Choices::Objects(of) => {
            let values = if let State::Given(values) = &line.state { values.as_slice() } else { &[] };
            let object = |(id, _): &(String, String)| Uuid::parse(id);
            let others = values.iter().enumerate().filter(|(i, _)| line.unique && *i != place);
            let taken: Vec<Uuid> = others.filter_map(|(_, value)| object(value)).collect();
            let current = values.get(place).and_then(object);
            let takes = archforge_uml::slots::candidates;
            let pick = Pick { feature: line.feature, takes, of, id, at: anchor, current, taken: &taken, offers_not_shown };
            crate::uml_object_pick::list(cx, ui, p, &pick).map(|picked| match picked {
                Picked::NotShown => Act::Clear,
                Picked::Object(id) => Act::Pick(place, id.to_string()),
            })
        }
    };
    match act {
        Some(Act::Clear) if matches!(line.state, State::NotShown) => {}
        Some(act) => frame.asked.push((line.feature, act)),
        None => {}
    }
}

fn follow(ui: &egui::Ui, frame: &mut Frame, feature: Uuid, held: usize) {
    let Frame { was, keyed, scope, .. } = frame;
    let focused = ui.memory(egui::Memory::focused);
    let mut edits: Vec<&mut SlotEdit> = was.iter_mut().filter(|e| e.feature == feature).collect();
    edits.sort_by_key(|e| (e.place != e.over, e.place));
    let (mut taken, mut after) = (Vec::new(), held..);
    for e in edits {
        let place = if e.adds || e.over >= held || taken.contains(&e.over) { after.next().unwrap_or(held) } else { e.over };
        taken.push(place);
        if e.place != place && focused == Some(egui_id(&value_id(scope, feature, e.place))) {
            refocus(ui, keyed, &value_id(scope, feature, e.place), &value_id(scope, feature, place));
        }
        e.place = place;
        if e.adds {
            e.over = place;
        }
    }
}

#[allow(clippy::too_many_arguments, reason = "the fields are drawn at their place for their line")]
fn past(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: Rect, line: &Line, first: usize, said: &str, frame: &mut Frame) -> f32 {
    let mut y = at.top();
    let mut places: Vec<usize> = frame.was.iter().filter(|e| e.feature == line.feature && e.place >= first).map(|e| e.place).collect();
    places.sort_unstable();
    for place in places {
        let at = Rect::from_min_size(pos2(at.left(), y), at.size());
        y = typed(cx, ui, p, at, line, Value { place, of: first, text: "", hint: "", said: said.to_string() }, frame);
    }
    y
}

struct Drawn {
    shown: (Uuid, Option<Uuid>),
    revision: Option<archforge_engine::Revision>,
    lines: Vec<Line>,
}

#[derive(PartialEq)]
struct Pressed {
    shown: (Uuid, Option<Uuid>),
    line: Line,
    had: Had,
}

fn unpressed(cx: &Ctx, ui: &egui::Ui, frame: &mut Frame, shown: (Uuid, Option<Uuid>), lines: Vec<Line>) -> bool {
    let key = egui_id(&format!("{}.pressed", frame.scope));
    let drawn = egui_id(&format!("{}.drawn", frame.scope));
    let (revision, asked) = (revision(cx), frame.asked.len());
    let now = |feature: Uuid| {
        let line = lines.iter().find(|l| l.feature == feature)?.clone();
        Some(Pressed { shown, line, had: held(cx, shown.0, feature) })
    };
    let seen = ui.memory(|m| m.data.get_temp::<std::sync::Arc<Drawn>>(drawn));
    let same = |feature: &Uuid| {
        let line = |lines: &[Line]| lines.iter().find(|l| l.feature == *feature).cloned();
        let now = line(&lines);
        seen.as_ref().is_some_and(|seen| {
            let whole = seen.revision == revision || now.as_ref().is_some_and(|line| !line.is_cut());
            seen.shown == shown && whole && line(&seen.lines) == now
        })
    };
    if ui.input(|i| i.pointer.any_pressed()) {
        let pressed = frame.under.filter(same).and_then(now).map(std::sync::Arc::new);
        ui.memory_mut(|m| m.data.insert_temp(key, pressed));
    }
    if !frame.asked.is_empty() && ui.input(|i| i.pointer.any_released()) {
        let over = ui.memory(|m| m.data.get_temp::<Option<std::sync::Arc<Pressed>>>(key)).flatten();
        frame.asked.retain(|(feature, _)| over.as_ref().is_some_and(|over| now(*feature).is_some_and(|now| now == **over)));
    } else {
        let keyed = frame.keyed.as_ref().filter(|k| ui.memory(|m| m.has_focus(k.id))).map(|k| k.feature);
        frame.asked.retain(|(feature, act)| same(feature) || (keyed == Some(*feature) && !matches!(act, Act::ShowType(_) | Act::ShowPath(_))));
    }
    if frame.reached
        && ui.input(|i| i.pointer.any_pressed() || i.pointer.any_released())
        && let Some(keyed) = &frame.keyed
    {
        let over = ui.memory(|m| m.data.get_temp::<Option<std::sync::Arc<Pressed>>>(key)).flatten();
        if over.is_none_or(|over| now(keyed.feature).is_none_or(|now| now != *over)) {
            ui.memory_mut(|m| m.surrender_focus(keyed.id));
        }
    }
    ui.memory_mut(|m| m.data.insert_temp(drawn, std::sync::Arc::new(Drawn { shown, revision, lines })));
    frame.asked.len() < asked
}

#[allow(clippy::too_many_arguments, reason = "the values are drawn at their place for their line")]
fn several(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    (left, width): (f32, f32),
    mut y: f32,
    id: &str,
    line: &Line,
    values: &[(String, String)],
    frame: &mut Frame,
) -> f32 {
    let room = if line.several { width - REMOVE } else { width };
    let at = |y: f32| Rect::from_min_size(pos2(left, y), vec2(room.max(0.0), FIELD));
    follow(ui, frame, line.feature, values.len());
    for (place, (text, shown)) in values.iter().enumerate() {
        if line.several {
            let n = (place + 1).to_string();
            let hint = fmt(&tr("Remove value {n} of {name}"), &[("n", &n), ("name", &line.name)]);
            let middle = pos2(left + width - 12.0, y + FIELD / 2.0);
            if icon_button(cx, ui, p, middle, &remove_id(&frame.scope, line.feature, place), (&icons::CLOSE, &hint), line.feature, frame) {
                frame.asked.push((line.feature, Act::Remove(place)));
            }
        }
        if let Some(choices) = &line.choices
            && !frame.was.iter().any(|e| e.feature == line.feature && e.place == place)
        {
            y = picked(cx, ui, p, at(y), line, choices, place, frame);
            continue;
        }
        let name = if values.len() > 1 { nth(line, place) } else { line.name.clone() };
        let hint = if text.is_empty() { shown } else { "" };
        y = typed(cx, ui, p, at(y), line, Value { place, of: values.len(), text, hint, said: format!("{name}: {shown}") }, frame);
    }
    let said = fmt(&tr("Add a value of {name}"), &[("name", &line.name)]);
    if frame.was.iter().any(|e| e.feature == line.feature) {
        y = past(cx, ui, p, at(y), line, values.len(), &said, frame);
    } else if let Some(choices) =
        line.choices.as_ref().filter(|_| line.more && line.picks_objects() && cx.panels.menu == Some(line.menu(values.len())))
    {
        y = picked(cx, ui, p, at(y), line, choices, values.len(), frame);
    } else if line.more {
        let add = format!("{id}.add");
        frame.unkeyed(cx, ui, egui_id(&add));
        let resp = quiet_button(cx, ui, p, pos2(left - 6.0, y - 2.0), &add, &icons::PLUS, &tr("Add value"), &said);
        frame.note_keyed(cx, ui, resp.id, line.feature);
        if let Some(choices) = &line.choices {
            asks_menu(cx, ui, &resp, line, values.len(), frame);
            pick_from(cx, ui, p, at(y - 4.0), &add, line, choices, values.len(), false, frame);
        } else if resp.clicked() {
            frame.asked.push((line.feature, Act::Open));
        }
        y += 26.0;
    }
    y
}

fn nth(line: &Line, place: usize) -> String {
    fmt(&tr("{name}, value {n}"), &[("name", &line.name), ("n", &(place + 1).to_string())])
}

#[allow(clippy::too_many_arguments, reason = "a button is drawn at its place with its id, its label and its words")]
fn quiet_button(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, id: &str, icon: &Icon, label: &str, said: &str) -> egui::Response {
    let paint = ui.painter();
    let g = ux::galley(paint, label, types::SMALL, p.text_secondary, None);
    let b = Rect::from_min_size(at, vec2(24.0 + g.size().x + 8.0, 24.0));
    ux::icon_in(paint, Rect::from_center_size(pos2(b.left() + 12.0, b.center().y), vec2(12.0, 12.0)), icon, p.text_secondary);
    paint.galley(pos2(b.left() + 24.0, b.center().y - g.size().y / 2.0), g, p.text_secondary.into());
    let resp = control_cx(cx, ui, id, "button", b, true).accessible_name(said);
    if resp.hovered() {
        paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    }
    archforge_shell_api::panels::focus_ring(paint, p, b.shrink(1.0), 6.0, &resp);
    resp
}

fn replacing(line: &Line, values: &[String]) -> (String, String) {
    let (label, said) = match values.len() {
        0 | 1 => (tr("Replace…"), tr("Replace the value of {name}")),
        _ => (tr("Replace all values…"), tr("Replace all values of {name}")),
    };
    (label, fmt(&said, &[("name", &line.name)]))
}

#[allow(clippy::too_many_arguments, reason = "the box is drawn at its place for its line and its values")]
fn kept(
    cx: &mut Ctx,
    ui: &egui::Ui,
    p: &Palette,
    at: Rect,
    id: &str,
    line: &Line,
    values: &[String],
    replaces: bool,
    frame: &mut Frame,
) -> (f32, bool) {
    let paint = ui.painter().clone();
    let text = if values.is_empty() { "—".to_string() } else { values.join("\n") };
    let g = ux::galley_rows(&paint, &text, types::SMALL, p.text_secondary, Some((at.width() - 34.0).max(0.0)), READ_ONLY_LINES);
    let foot = if replaces { 24.0 } else { 0.0 };
    let b = Rect::from_min_size(at.min, vec2(at.width(), (g.size().y + 11.0).max(FIELD) + foot));
    paint.rect_stroke(b, 6.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::icon_in(&paint, Rect::from_min_size(b.min + vec2(9.0, 8.0), vec2(11.0, 12.0)), &icons::LOCK, p.text_muted);
    paint.galley(b.min + vec2(26.0, 5.5), g, p.text_secondary.into());
    let key = format!("{id}.kept");
    record_visible(ui, cx.registry, &key, "text", b);
    let said = format!("{}: {}", line.name, line.state.said());
    ui.interact(b, egui_id(&key), Sense::hover()).on_hover_text(&text).accessible_name(said);
    let mut clicked = false;
    if replaces {
        let (label, said) = replacing(line, values);
        let from = pos2(b.left() + 2.0, b.bottom() - 26.0);
        let key = format!("{id}.replace");
        frame.unkeyed(cx, ui, egui_id(&key));
        let resp = quiet_button(cx, ui, p, from, &key, &icons::EDIT, &label, &said);
        frame.note_keyed(cx, ui, resp.id, line.feature);
        clicked = resp.clicked();
    }
    (b.bottom() + 6.0, clicked)
}

struct Value<'a> {
    place: usize,
    of: usize,
    text: &'a str,
    hint: &'a str,
    said: String,
}

#[allow(clippy::too_many_arguments, reason = "a field is drawn at its place for its line, its value and the frame's edits")]
fn typed(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, at: Rect, line: &Line, value: Value<'_>, frame: &mut Frame) -> f32 {
    let Value { place, of, text: current, hint, said } = value;
    let id = value_id(&frame.scope, line.feature, place);
    let edit = frame.was.iter().position(|e| e.feature == line.feature && e.place == place).map(|i| frame.was.swap_remove(i));
    let mut text = edit.as_ref().map_or(current, |e| e.text.as_str()).to_string();
    let before = text.clone();
    let refused = edit.as_ref().and_then(|e| e.refused.clone());
    ui.painter().rect_filled(at, 6.0, p.field);
    let look = Field { id: &id, at, right: at.right() - 8.0, hint, refused: refused.as_deref(), said, most: usize::MAX };
    let eid = egui_id(&id);
    crate::uml_values::forget_edit_unless_focused(ui, eid);
    refuse_long_paste(cx, ui, eid, &text);
    let left = crate::uml_values::field(cx, ui, p, look, &mut text);
    frame.note_keyed(cx, ui, eid, line.feature);
    let mut under = at.bottom() + 6.0;
    if let Some(why) = &refused {
        under = crate::uml_values::refusal_under(cx, ui, p, at, &id, why);
    }
    if line.quoted && (left == Typed::Within || refused.is_some()) {
        under = words(ui, p, (at.left(), at.width()), under - 2.0, &tr(QUOTES)) + 2.0;
    }
    if edit.is_some() {
        archforge_shell_api::panels::reveal_cx(cx, ui, crate::uml_state::SLOT, Rect::from_min_max(at.min, pos2(at.right(), under)));
    }
    if edit.is_none() && text == current && left != (Typed::Left { enter: true }) {
        return under;
    }
    let refused = refused.filter(|_| text == before);
    let moves = text.is_empty() && of > 1 && ui.input(|i| i.pointer.any_down());
    let stays = match left {
        Typed::Cancelled => return under,
        Typed::Left { enter: true } => false,
        Typed::Within => true,
        Typed::Away | Typed::Left { enter: false } => refused.is_some() || moves || cx.looking_only,
    };
    let seen = || {
        let keyed = frame.keyed.as_ref().filter(|k| k.id == eid);
        keyed.map_or_else(|| held(cx, frame.object, line.feature), |k| Had::clone(&k.seen.had))
    };
    let (over, adds, was) = edit.map_or_else(|| (place, false, seen()), |e| (e.over, e.adds, e.was));
    let unchanged = text == current && place < of && refused.is_none() && was == held(cx, frame.object, line.feature);
    let next = SlotEdit { object: frame.object, feature: line.feature, place, over, adds, was, text, refused };
    if !stays {
        frame.written.push(next);
    } else if !unchanged {
        frame.open.push(next);
    }
    under
}

fn refuse_long_paste(cx: &mut Ctx, ui: &egui::Ui, id: egui::Id, text: &str) {
    if !ui.memory(|m| m.has_focus(id)) || !ui.input(|i| i.events.iter().any(|event| matches!(event, egui::Event::Paste(_)))) {
        return;
    }
    let most = archforge_uml::values::MAX_TEXT;
    let range = egui::text_edit::TextEditState::load(ui.ctx(), id).and_then(|state| state.cursor.char_range());
    let selected = range.map_or(0, |range| range.primary.index.0.abs_diff(range.secondary.index.0));
    let room = (most * 2).saturating_sub(text.chars().count().saturating_sub(selected));
    let long = |event: &egui::Event| matches!(event, egui::Event::Paste(pasted) if pasted.chars().nth(room).is_some());
    if ui.input(|i| i.events.iter().any(long)) {
        ui.input_mut(|i| i.events.retain(|event| !long(event)));
        cx.panels.notice = Some(fmt(&tr(PASTE_TOO_LONG), &[("n", &most.to_string())]));
    }
}

fn listed(store: &Store, object: Uuid, feature: Uuid) -> Option<Listed> {
    let (o, f) = (store.by_uuid(object)?, store.by_uuid(feature)?);
    archforge_uml::slots::listed(store, o).into_iter().find(|l| l.feature == f)
}

fn type_id(store: &Store, feature: Obj) -> Option<Uuid> {
    store.get(feature, archforge_uml::typed_element::TYPE).ok().and_then(|v| v.as_ref()).and_then(|t| store.uuid(t).ok())
}

fn held(cx: &Ctx, object: Uuid, feature: Uuid) -> Had {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return Had::default() };
    let Some(line) = listed(store, object, feature) else { return Had::default() };
    let of_type = type_id(store, line.feature);
    let values = line.values.iter().map(|v| archforge_uml::slots::read_back_within(store, line.feature, *v, usize::MAX)).collect();
    Had { of_type, values, kept_as: line.values.iter().map(|v| store.class_of(*v).ok()).collect() }
}

fn given(held: &[ReadBack]) -> Option<Vec<Json>> {
    if held == [ReadBack::Null] {
        return Some(Vec::new());
    }
    if held.len() > archforge_uml::applications::MAX_VALUES {
        return None;
    }
    let text = |v: &ReadBack| match v {
        ReadBack::Text(text) => Some(json!(text)),
        ReadBack::Object(id) => Some(json!(id.to_string())),
        ReadBack::Null => Some(Json::Null),
        ReadBack::Data(id) => Some(json!({ "id": id.to_string() })),
        ReadBack::ReadOnly(_) => None,
    };
    held.iter().map(text).collect()
}

fn given_over(held: &[ReadBack]) -> Vec<Json> {
    given(held).unwrap_or_default()
}

fn given_kept(cx: &Ctx, object: Uuid, feature: Uuid, had: &Had) -> Option<Vec<Json>> {
    let mut values = given(&had.values)?;
    let store = cx.session.as_ref().map(|s| s.doc());
    if let Some((store, line)) = store.and_then(|store| Some((store, listed(store, object, feature)?))) {
        for ((value, read), v) in values.iter_mut().zip(&had.values).zip(&line.values) {
            if let (ReadBack::Object(_), Ok(id)) = (read, store.uuid(*v)) {
                *value = json!({ "id": id.to_string() });
            }
        }
    }
    Some(values)
}

fn write(cx: &mut Ctx, object: Uuid, feature: Uuid, values: &[Json]) -> Result<(), String> {
    let mut params = json!({ "object": object.to_string(), "feature": feature.to_string() });
    if !values.is_empty() {
        params["values"] = json!(values);
        return run_cx(cx, "uml.slot.set", params).map(|_| ());
    }
    let selected = selected_id_cx(&cx.cx_ref());
    let goes = cx.session.as_ref().map(|s| s.doc()).is_some_and(|store| {
        let slot = selected.and_then(|id| store.by_uuid(id));
        let defines = |s: Obj| store.get(s, archforge_uml::slot::DEFINING_FEATURE).ok().and_then(|v| v.as_ref());
        slot.is_some_and(|s| {
            archforge_uml::objects::object_of(store, s).is_some_and(|o| store.uuid(o) == Ok(object)) && defines(s) == store.by_uuid(feature)
        })
    });
    if goes {
        archforge_shell_api::panels::select_element_cx(cx, object);
    }
    run_cx(cx, "uml.slot.clear", params).map(|_| ())
}

fn converts(cx: &Ctx, object: Uuid, feature: Uuid, among: impl Fn(usize) -> bool) -> bool {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return false };
    let line = listed(store, object, feature);
    line.is_some_and(|l| l.values.iter().enumerate().any(|(at, v)| among(at) && archforge_uml::slots::converts(store, l.feature, *v)))
}

fn others_stay(cx: &Ctx, object: Uuid, feature: Uuid, place: usize) -> Result<(), String> {
    if converts(cx, object, feature, |at| at != place) { Err(tr(OTHER)) } else { Ok(()) }
}

enum Unwritten {
    Meanwhile(&'static str),
    Refused(String),
}

impl From<String> for Unwritten {
    fn from(why: String) -> Self {
        Self::Refused(why)
    }
}

pub(crate) fn unkept(store: &Store, edit: &SlotEdit) -> bool {
    let typed = !edit.text.is_empty();
    let Some(line) = listed(store, edit.object, edit.feature) else { return typed };
    if edit.adds && type_id(store, line.feature) == edit.was.of_type {
        return typed;
    }
    let Some(over) = line.values.get(edit.over) else { return typed };
    let read = |v: Obj| archforge_uml::slots::read_back_within(store, line.feature, v, 0);
    let there = match read(*over) {
        ReadBack::Text(text) => text,
        ReadBack::Object(id) => id.to_string(),
        ReadBack::Null | ReadBack::ReadOnly(_) | ReadBack::Data(_) => return typed,
    };
    let replaces =
        || line.values.len() > archforge_uml::applications::MAX_VALUES || line.values.iter().any(|v| matches!(read(*v), ReadBack::ReadOnly(_)));
    if typed {
        edit.text != there || replaces() || archforge_uml::slots::converts(store, line.feature, *over)
    } else {
        !there.is_empty() && !replaces()
    }
}

fn commit(cx: &mut Ctx, edit: &SlotEdit) -> Result<bool, Unwritten> {
    if !cx.session.as_ref().is_some_and(|s| unkept(s.doc(), edit)) {
        return Ok(false);
    }
    let now = held(cx, edit.object, edit.feature);
    let mut values = given_kept(cx, edit.object, edit.feature, &now).unwrap_or_default();
    let had = values.len();
    let follows = edit.adds && now.of_type == edit.was.of_type && (had > 0 || now.values.is_empty());
    let place = if follows { had } else { edit.over };
    let typed = (!edit.text.is_empty()).then(|| json!(edit.text));
    if !follows && now != edit.was {
        let whole = had == 0 && !now.values.is_empty();
        return Err(Unwritten::Meanwhile(match now.values.len() {
            2.. if whole => ALL_CHANGED,
            count if whole || edit.place < count => CHANGED,
            count if now.of_type != edit.was.of_type && (count > 0 || edit.was.values.is_empty()) => RETYPED,
            _ => GONE,
        }));
    }
    if had > 0 {
        others_stay(cx, edit.object, edit.feature, place)?;
    }
    let end = (place + 1).min(had);
    values.splice(place.min(end)..end, typed);
    write(cx, edit.object, edit.feature, &values)?;
    Ok(values.len() < had)
}

fn written_over<'a>(cx: &Ctx, edits: impl Iterator<Item = &'a mut SlotEdit>, keyed: &mut Option<Keyed>, object: Uuid, feature: Uuid, before: &Had) {
    let now = held(cx, object, feature);
    edits.filter(|e| e.feature == feature && e.was == *before).for_each(|e| e.was.clone_from(&now));
    if let Some(keyed) = keyed.as_mut().filter(|k| k.feature == feature && *k.seen.had == *before) {
        keyed.seen = Seen { at: revision(cx), had: std::sync::Arc::new(now) };
    }
}

#[allow(clippy::too_many_arguments, reason = "the edits and the keyboard follow a value of a frame's line")]
fn moved_up<'a>(
    ui: &egui::Ui,
    scope: &str,
    edits: impl Iterator<Item = &'a mut SlotEdit>,
    keyed: &mut Option<Keyed>,
    feature: Uuid,
    place: usize,
    before: &Had,
) {
    for e in edits.filter(|e| e.feature == feature) {
        e.place -= usize::from(e.place > place);
        e.over -= usize::from(e.over > place && (e.adds || e.was == *before));
    }
    let Some(focused) = ui.memory(egui::Memory::focused) else { return };
    let last = before.values.len().saturating_sub(2);
    let at = |id: &String| focused == egui_id(id);
    let moved = (place..=archforge_uml::applications::MAX_VALUES).find_map(|from| {
        let (field, remove) = (value_id(scope, feature, from), remove_id(scope, feature, from));
        if from == place {
            at(&remove).then(|| (remove, value_id(scope, feature, place.min(last))))
        } else if at(&field) {
            Some((field, value_id(scope, feature, from - 1)))
        } else {
            at(&remove).then(|| (remove, remove_id(scope, feature, from - 1)))
        }
    });
    if let Some((from, to)) = moved {
        refocus(ui, keyed, &from, &to);
    }
}

fn done(cx: &mut Ctx, ui: &egui::Ui, frame: Frame, diagram: Option<Uuid>) -> (Vec<SlotEdit>, bool) {
    let Frame { object, scope, mut open, written, asked, mut keyed, .. } = frame;
    let (mut went, mut opened_now) = (None, false);
    let mut written = std::collections::VecDeque::from(written);
    while let Some(edit) = written.pop_front() {
        let before = held(cx, object, edit.feature);
        match commit(cx, &edit) {
            Ok(gone) => {
                cx.panels.notice = None;
                if gone {
                    moved_up(ui, &scope, open.iter_mut().chain(&mut written), &mut keyed, edit.feature, edit.over, &before);
                    went = Some((edit.feature, edit.over));
                }
                written_over(cx, open.iter_mut().chain(&mut written), &mut keyed, object, edit.feature, &before);
            }
            Err(why) => {
                let why = match why {
                    Unwritten::Meanwhile(words) => tr(words),
                    Unwritten::Refused(why) => why,
                };
                let was = held(cx, edit.object, edit.feature);
                let over = edit.place;
                let adds = over > 0 && over >= was.values.len();
                open.push(SlotEdit { refused: Some(why), was, over, adds, ..edit });
            }
        }
    }
    for (feature, act) in asked {
        let emptied = |cx: &Ctx| went.is_some_and(|(of, _)| of == feature) && held(cx, object, feature).values.is_empty();
        let out = match act {
            Act::OpenMenu(menu, place) => {
                if went.is_none_or(|(of, gone)| of != feature || gone > place) {
                    cx.panels.menu = Some(menu);
                    opened_now = true;
                    opens(cx, ui, menu, object, feature, place);
                    if menu.index_in(menus::SLOT_OBJECT).is_some() {
                        crate::uml_object_pick::open(cx);
                        let id = egui_id(&value_id(&scope, feature, place));
                        ui.memory_mut(|m| m.request_focus(id));
                        keyed = Some(Keyed { id, object, feature, seen: Seen::of(cx, object, feature) });
                    }
                    ui.ctx().request_repaint();
                }
                continue;
            }
            Act::Open => {
                let was = held(cx, object, feature);
                let place = given_over(&was.values).len();
                open.retain(|e| e.feature != feature || e.place != place);
                open.push(SlotEdit { object, feature, place, over: place, adds: place > 0, was: was.clone(), text: String::new(), refused: None });
                let id = egui_id(&value_id(&scope, feature, place));
                ui.memory_mut(|m| m.request_focus(id));
                keyed = Some(Keyed { id, object, feature, seen: Seen { at: revision(cx), had: std::sync::Arc::new(was) } });
                continue;
            }
            Act::Remove(place) => {
                let place = match went {
                    Some((of, gone)) if of == feature && gone == place => continue,
                    Some((of, gone)) if of == feature && gone < place => place - 1,
                    _ => place,
                };
                let before = held(cx, object, feature);
                let Some(mut values) = given_kept(cx, object, feature, &before) else {
                    cx.panels.notice = Some(tr(UNGIVEN));
                    continue;
                };
                if place >= values.len() {
                    continue;
                }
                values.remove(place);
                let out = others_stay(cx, object, feature, place).and_then(|()| write(cx, object, feature, &values));
                if out.is_ok() {
                    open.retain(|e| e.feature != feature || e.place != place);
                    moved_up(ui, &scope, open.iter_mut(), &mut keyed, feature, place, &before);
                    written_over(cx, open.iter_mut(), &mut keyed, object, feature, &before);
                }
                out
            }
            Act::AddData => match given(&held(cx, object, feature).values) {
                Some(mut values) => {
                    values.push(json!({ "fields": {} }));
                    write(cx, object, feature, &values)
                }
                None => Err(tr(UNGIVEN)),
            },
            Act::ShowType(on) => {
                let Some(diagram) = diagram.filter(|_| !emptied(cx)) else { continue };
                let params = json!({ "diagram": diagram.to_string(), "object": object.to_string(), "feature": feature.to_string(), "show": on });
                run_cx(cx, "uml.slot.show-type", params).map(|_| ())
            }
            Act::ShowPath(on) => {
                let Some(diagram) = diagram.filter(|_| !emptied(cx)) else { continue };
                let params = json!({ "diagram": diagram.to_string(), "object": object.to_string(), "feature": feature.to_string(), "show": on });
                run_cx(cx, "uml.slot.show-path", params).map(|_| ())
            }
            Act::Clear | Act::Null | Act::Pick(..) => {
                let before = held(cx, object, feature);
                let (mut stay, mut picked) = (Ok(()), None);
                let values: Vec<Json> = match act {
                    Act::Pick(place, choice) => {
                        picked = Some(place);
                        let mut values = given_kept(cx, object, feature, &before).unwrap_or_default();
                        if !values.is_empty() {
                            stay = others_stay(cx, object, feature, place);
                        }
                        let end = (place + 1).min(values.len());
                        values.splice(place.min(end)..end, [json!(choice)]);
                        values
                    }
                    Act::Null => vec![Json::Null],
                    _ if emptied(cx) => {
                        open.retain(|e| e.feature != feature);
                        continue;
                    }
                    _ => Vec::new(),
                };
                let out = stay.and_then(|()| write(cx, object, feature, &values));
                if out.is_ok() {
                    open.retain(|e| e.feature != feature || picked.is_some_and(|place| e.place != place));
                    written_over(cx, open.iter_mut(), &mut keyed, object, feature, &before);
                }
                out
            }
        };
        cx.panels.notice = out.err();
    }
    ui.memory_mut(|m| m.data.insert_temp(egui_id(&format!("{scope}.keyed")), keyed));
    (open, opened_now)
}

pub(crate) fn finish(cx: &mut Ctx, subject: Option<Uuid>) {
    let Some(uml) = uml_mut(cx.notation_states).filter(|uml| !uml.slots.is_empty()) else { return };
    let typed = std::mem::take(&mut uml.slots);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let holds = |s: Obj| archforge_uml::objects::object_of(store, s).and_then(|o| store.uuid(o).ok());
    let object = subject.and_then(|id| store.by_uuid(id).and_then(holds).or(Some(id)));
    let gone = |e: &SlotEdit| store.by_uuid(e.object).is_none();
    let holder = |e: &SlotEdit| store.by_uuid(e.object).map(|o| archforge_uml::data_values::root(store, o)).and_then(|o| store.uuid(o).ok());
    let (stay, left): (Vec<_>, Vec<_>) = typed.into_iter().partition(|e| holder(e) == object && !gone(e));
    let left: Vec<(bool, SlotEdit)> = left.into_iter().map(|e| (gone(&e), e)).collect();
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.slots = stay;
    }
    let mut unwritten = Vec::new();
    let writes = !cx.looking_only;
    for (gone, edit) in left.into_iter().filter(|(_, e)| writes && e.refused.is_none()) {
        let text = [("text", edit.text.as_str())];
        if gone {
            unwritten.extend((!edit.text.is_empty()).then(|| fmt(&tr(OBJECT_GONE), &text)));
        } else if let Err(why) = commit(cx, &edit) {
            let why = match why {
                Unwritten::Meanwhile(_) => fmt(&tr(LOST), &text),
                Unwritten::Refused(why) => why,
            };
            unwritten.push(archforge_shell_api::panels::refused_on_cx(&cx.cx_ref(), edit.object, why));
        }
    }
    if !unwritten.is_empty() {
        cx.panels.notice = Some(unwritten.join(" "));
    }
}

#[cfg(feature = "snapshot")]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    [QUOTES, LEFT_OVER, SEVERAL, GONE, OTHER, LOST, CHANGED, ALL_CHANGED, RETYPED, OBJECT_GONE, UNGIVEN, PASTE_TOO_LONG, MEANWHILE].into_iter()
}
