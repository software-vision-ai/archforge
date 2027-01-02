use archforge_engine::{EngineError, Revision};
use archforge_mof::{Obj, Store, Uuid, name_key};
use archforge_shell_api::cx::{Ctx, Request};
use archforge_shell_api::dialog;
use archforge_shell_api::i18n::{fmt, tr, trn};
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::panels::{Look, MenuKept, PATH_SEP, button_in, refusal};
use archforge_shell_api::widgets::{self, egui_id, row_name};
use archforge_uml::use_cases::{self, OwnerProblem, OwnerRemoval};
use archforge_uml::{USE_CASE, nesting};
use egui::{Key, Modifiers, Rect, Sense, pos2, vec2};
use serde_json::{Value as Json, json};

use crate::uml_panel::{OwnerList, OwnerRow, owner_select};
use crate::uml_state::{menus, uml_mut};
use crate::uml_use_cases::{owner_rows, owners};
use crate::ux::{self, Palette, types};

pub(crate) const COMMAND: &str = "uml.use-case.move";

const ID: &str = "workspace.move-use-case";
const CURRENT: &str = "workspace.move-use-case.current";
const OWNER: &str = "workspace.move-use-case.owner";
const NOTE: &str = "workspace.move-use-case.note";
const REFUSED: &str = "workspace.move-use-case.refused";
const MOVE: &str = "workspace.move-use-case.move";
const CHOOSE: &str = "workspace.move-use-case.choose";
const CANCEL: &str = "workspace.move-use-case.cancel";
const HELD: &str = "workspace.move-use-case.held";

const WIDTH: f32 = 514.0;
const SIDE: f32 = 20.0;
const OWNER_AT: f32 = 84.0;
const BELOW_OWNER: f32 = 22.0;
const NOTE_ROWS: f32 = 5.0;
const NOTE_LEAST: f32 = 3.0;
const NOTE_IN: egui::Vec2 = vec2(14.0, 10.0);
const BUTTON: f32 = 28.0;

#[derive(Debug, Clone, Copy)]
struct Room {
    name: usize,
    subjects: bool,
    above: bool,
}

const AMPLE: Room = Room { name: usize::MAX, subjects: true, above: true };
const TIGHTER: [Room; 8] = [Room { subjects: false, ..AMPLE }, tight(usize::MAX), tight(60), tight(40), tight(28), tight(20), tight(12), tight(6)];

const fn tight(name: usize) -> Room {
    Room { name, subjects: false, above: false }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Proposed {
    Chosen { id: Uuid, called: String },
    Gone { called: String },
}

#[derive(Debug, Clone, PartialEq)]
struct Refused {
    why: EngineError,
    owner: Uuid,
    at: (Revision, bool),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Kept {
    owner: Uuid,
    at: Revision,
    by_others: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MoveUseCase {
    goal: Uuid,
    to: Proposed,
    refused: Option<Refused>,
    kept: Option<Kept>,
    drawn: bool,
    back: Option<egui::Id>,
    menu: MenuKept,
}

pub(crate) fn drop_on(store: &Store, goal: Obj, owner: Obj) -> Option<(&'static str, Json)> {
    let owns_none = use_cases::owner_problem(store, Some(goal), "", owner) == Some(OwnerProblem::OwnsNone);
    if owns_none || nesting::owner_of(store, goal) == Some(owner) {
        return None;
    }
    let id = |o: Obj| store.uuid(o).ok().map(|id| id.to_string());
    Some((COMMAND, json!({ "use_case": id(goal)?, "owner": id(owner)? })))
}

pub(crate) fn drop_refused(store: &Store, goal: Obj, owner: Obj) -> bool {
    use_cases::owner_problem(store, Some(goal), &archforge_core::name_of(store, goal), owner).is_some()
}

pub(crate) fn dropped(cx: &mut Ctx, params: &Json) {
    let id = |key: &str| params.get(key)?.as_str().and_then(Uuid::parse);
    if let (Some(goal), Some(owner)) = (id("use_case"), id("owner")) {
        open(cx, goal, owner);
    }
}

pub(crate) fn open(cx: &mut Ctx, goal: Uuid, owner: Uuid) {
    cx.canvas.notice = None;
    let Some(called) = cx.session.as_ref().and_then(|s| Some(archforge_core::name_of(s.doc(), s.doc().by_uuid(owner)?))) else { return };
    let to = Proposed::Chosen { id: owner, called };
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.move_use_case = Some(MoveUseCase { goal, to, refused: None, kept: None, drawn: false, back: None, menu: MenuKept::default() });
    }
}

struct Words {
    whole: String,
    shorter: Vec<String>,
}

impl Words {
    fn plain(whole: String) -> Words {
        Words { whole, shorter: Vec::new() }
    }

    fn with(say: impl Fn(Room) -> String) -> Words {
        Words { whole: say(AMPLE), shorter: TIGHTER.into_iter().map(say).collect() }
    }
}

impl Room {
    fn called(self, name: &str) -> String {
        match name.char_indices().nth(self.name) {
            Some((at, _)) => format!("{}…", name.get(..at).unwrap_or_default().trim_end()),
            None => name.to_string(),
        }
    }

    fn path(self, parts: &[String]) -> String {
        parts.iter().map(|part| self.called(part)).collect::<Vec<_>>().join(PATH_SEP)
    }
}

struct Shown {
    name: String,
    path: Vec<String>,
    kind: String,
    owner: Vec<String>,
    said: Result<Words, Words>,
}

impl MoveUseCase {
    fn read(&mut self, uis: &[&'static dyn NotationUi], store: &Store, list: &OwnerList, at: (Revision, bool)) -> Option<Shown> {
        let goal = store.by_uuid(self.goal).filter(|goal| store.class_of(*goal).ok() == Some(USE_CASE))?;
        let name = archforge_core::name_of(store, goal);
        let now = nesting::owner_of(store, goal);
        let row = |o: Obj| store.uuid(o).ok().and_then(|id| list.row(id).cloned()).or_else(|| owner_rows(uis, store, vec![o]).pop());
        let owner = now.and_then(row).map(|row| row.path).unwrap_or_default();
        let to = match &self.to {
            Proposed::Chosen { id, called } => store.by_uuid(*id).and_then(|o| Some((o, *id, row(o)?))).ok_or_else(|| called.clone()),
            Proposed::Gone { called } => Err(called.clone()),
        };
        let (to, id, row) = match to {
            Ok(there) => there,
            Err(called) => {
                let said = Words::with(|room| fmt(&tr("{name} was removed. Choose another owner."), &[("name", &room.called(&called))]));
                self.to = Proposed::Gone { called };
                return Some(Shown { name, path: vec![tr("Choose an owner")], kind: String::new(), owner, said: Err(said) });
            }
        };
        let called = row.path.last().cloned().unwrap_or_default();
        self.to = Proposed::Chosen { id, called: called.clone() };
        self.refused = self.refused.take().filter(|refused| refused.owner == id && refused.at == at);
        let said = if now == Some(to) {
            let words = tr("{owner} owns this use case already. Choose another owner.");
            Err(Words::with(|room| fmt(&words, &[("owner", &room.called(&called))])))
        } else if let Some(problem) = use_cases::owner_problem(store, Some(goal), &name, to) {
            let stranded = || EngineError::Failed { id: COMMAND.to_string(), error: use_cases::stranding(store, goal, to) };
            Err(match problem {
                OwnerProblem::Strands => Words::plain(refusal(uis, &stranded())),
                _ => Words::with(|room| in_full(store, &called, problem, room)),
            })
        } else if let Some(refused) = &self.refused {
            Err(Words::plain(refusal(uis, &refused.why)))
        } else {
            let kept = self.kept.filter(|kept| (kept.owner, kept.at) == (id, at.0));
            let kept = kept.unwrap_or_else(|| Kept { owner: id, at: at.0, by_others: use_cases::owner_kept_by_others(store, goal, to) });
            self.kept = Some(kept);
            Ok(explained(uis, store, (goal, to), &row, kept.by_others))
        };
        Some(Shown { name, kind: row.kind().to_string(), path: row.path, owner, said })
    }
}

fn in_full(store: &Store, owner: &str, problem: OwnerProblem, room: Room) -> String {
    let owner = room.called(owner);
    let of = [("owner", owner.as_str())];
    match problem {
        OwnerProblem::Itself => tr("A use case cannot own itself. Choose a package or another classifier outside this use case."),
        OwnerProblem::Inside => {
            fmt(&tr("{owner} is inside this use case, so it cannot own it. Choose a package or another classifier outside this use case."), &of)
        }
        OwnerProblem::NameTaken(taken) => {
            let name = room.called(&archforge_core::name_of(store, taken));
            fmt(&tr("{owner} already has a use case named {name}. Choose another owner."), &[("owner", &owner), ("name", &name)])
        }
        OwnerProblem::BuiltIn => fmt(&tr("{owner} is a built-in type and cannot own a use case. Choose another owner."), &of),
        OwnerProblem::OwnsNone | OwnerProblem::UmlOwn | OwnerProblem::Parameter | OwnerProblem::Strands => {
            fmt(&tr("{owner} cannot own a use case. Choose another owner."), &of)
        }
    }
}

fn explained(uis: &[&'static dyn NotationUi], store: &Store, (goal, to): (Obj, Obj), row: &OwnerRow, kept: bool) -> Words {
    let subjects = owner_rows(uis, store, use_cases::subjects(store, goal));
    let deletion = Deletion::read(store, goal, to, &row.path);
    let inside = inside_go(store, goal, to);
    let kept = kept.then(|| tr("For now, something else keeps {owner} from being deleted."));
    Words::with(|room| {
        let kept = kept.as_ref().map(|words| fmt(words, &[("owner", &room.called(last(&row.path)))]));
        [subjects_stay(&subjects, room), Some(deletion.said(room)), inside.clone(), kept].into_iter().flatten().collect::<Vec<String>>().join(" ")
    })
}

fn last(path: &[String]) -> &str {
    path.last().map(String::as_str).unwrap_or_default()
}

fn subjects_stay(rows: &[OwnerRow], room: Room) -> Option<String> {
    let keys: Vec<String> = rows.iter().map(|row| name_key(last(&row.path))).collect();
    let name = |row: &OwnerRow| match keys.iter().filter(|key| **key == name_key(last(&row.path))).count() {
        0 | 1 => room.called(last(&row.path)),
        _ => row_name([room.path(&row.path).as_str(), row.kind()]),
    };
    let names = match rows {
        [] => return None,
        [one] => return Some(fmt(&tr("{name} will remain a subject."), &[("name", &name(one))])),
        [first, second] if room.subjects => fmt(&tr("{first} and {second}"), &[("first", &name(first)), ("second", &name(second))]),
        [first, second, third] if room.subjects => {
            let names = [("first", name(first)), ("second", name(second)), ("third", name(third))];
            fmt(&tr("{first}, {second} and {third}"), &names.each_ref().map(|(at, name)| (*at, name.as_str())))
        }
        _ => return Some(fmt(&tr("Its {n} subjects will remain subjects."), &[("n", &rows.len().to_string())])),
    };
    Some(fmt(&tr("{names} will remain subjects."), &[("names", &names)]))
}

struct Deletion {
    removal: OwnerRemoval,
    owner: Vec<String>,
    above: Vec<String>,
    goal: String,
    shown_on: u64,
}

impl Deletion {
    fn read(store: &Store, goal: Obj, to: Obj, owner: &[String]) -> Deletion {
        let removal = use_cases::owner_removal(store, goal, to);
        let above = match removal {
            OwnerRemoval::MovesItUp(up) | OwnerRemoval::NameTakenAbove(up) => crate::uml_panel::package_parts(store, up),
            OwnerRemoval::Never | OwnerRemoval::TakesItAlong => Vec::new(),
        };
        Deletion { removal, owner: owner.to_vec(), above, goal: archforge_core::name_of(store, goal), shown_on: shown_on(store, goal) }
    }

    fn said(&self, room: Room) -> String {
        let alike = name_key(last(&self.owner)) == name_key(last(&self.above));
        let (owner, package) = match alike && room.above {
            true => (room.path(&self.owner), room.path(&self.above)),
            false => (room.called(last(&self.owner)), room.called(last(&self.above))),
        };
        let around = alike && !room.above;
        let name = room.called(&self.goal);
        let words = match self.removal {
            OwnerRemoval::Never => tr("{owner} can never be deleted."),
            OwnerRemoval::MovesItUp(_) if around => tr("Deleting {owner} will move this use case up to the package around it."),
            OwnerRemoval::MovesItUp(_) => tr("Deleting {owner} will move this use case up to {package}."),
            OwnerRemoval::NameTakenAbove(_) if around => {
                tr("{owner} cannot be deleted while the package around it also has a use case named {name}.")
            }
            OwnerRemoval::NameTakenAbove(_) => tr("{owner} cannot be deleted while {package} also has a use case named {name}."),
            OwnerRemoval::TakesItAlong if self.shown_on == 0 => tr("Deleting {owner} will also delete this use case."),
            OwnerRemoval::TakesItAlong => {
                let many = "Deleting {owner} will also delete this use case from {n} diagrams.";
                trn("Deleting {owner} will also delete this use case from {n} diagram.", many, self.shown_on)
            }
        };
        fmt(&words, &[("owner", &owner), ("package", &package), ("name", &name)])
    }
}

fn shown_on(store: &Store, goal: Obj) -> u64 {
    let (_, _, figures) = archforge_diagram::views_of(store, goal);
    let diagrams: std::collections::BTreeSet<Obj> = figures.into_iter().filter_map(|figure| archforge_diagram::diagram_of(store, figure)).collect();
    diagrams.len() as u64
}

fn inside_go(store: &Store, goal: Obj, to: Obj) -> Option<String> {
    let inside = nesting::held_within(store, goal).len() as u64;
    let goes = inside > 0 && use_cases::owner_removal(store, goal, to) == OwnerRemoval::TakesItAlong;
    goes.then(|| trn("{n} use case inside this one will be deleted with it.", "{n} use cases inside this one will be deleted with it.", inside))
}

pub(crate) fn close(cx: &mut Ctx, ui: &egui::Ui, back: Option<egui::Id>) {
    dialog::one_at_a_time(ui.ctx(), None);
    ui.memory_mut(|m| m.focused().into_iter().for_each(|held| m.surrender_focus(held)));
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.keyboard_back = back;
    }
    ui.ctx().request_repaint();
}

fn give_back(cx: &mut Ctx, ui: &egui::Ui) {
    let back = uml_mut(cx.notation_states).and_then(|uml| uml.keyboard_back.take());
    if let Some(field) = back.filter(|_| ui.memory(|m| m.focused().is_none())) {
        ui.memory_mut(|m| m.request_focus(field));
        ui.ctx().request_repaint();
    }
}

pub(crate) fn draw(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
    let Some(mut open) = uml_mut(cx.notation_states).and_then(|uml| uml.move_use_case.take()) else { return give_back(cx, ui) };
    let Some(at) = cx.session.as_ref().map(|s| (s.token(), s.read_only())) else { return };
    let shown = owners(cx, open.goal).and_then(|owners| {
        let shown = open.read(cx.notation_uis, cx.session.as_ref()?.doc(), &owners.list, at)?;
        Some((shown, owners))
    });
    let Some((shown, mut owners)) = shown else {
        cx.canvas.notice = Some(tr("The use case was removed, so nothing was moved."));
        return close(cx, ui, None);
    };
    if !std::mem::replace(&mut open.drawn, true) {
        open.back = ui.memory(|m| m.focused());
    }
    let window = ui.ctx().content_rect();
    let p = *p;
    let title = fmt(&if shown.said.is_ok() { tr("Move {name}") } else { tr("Cannot move {name}") }, &[("name", &shown.name)]);
    let area = egui::Area::new(egui_id(ID)).role(egui::accesskit::Role::Dialog).accessible_name(title.as_str());
    let stays = area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        ui.set_min_size(window.size());
        ui.painter().rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, egui_id(&format!("{ID}.veil")));
        let own = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        cx.panels.swap_menu(&mut open.menu);
        let stays = body(cx, ui, &p, window, &title, &mut open, &shown, &mut owners.list, own);
        cx.panels.swap_menu(&mut open.menu);
        if own && stays {
            dialog::one_at_a_time(ui.ctx(), Some(egui_id(ID)));
        }
        stays
    });
    if stays.inner {
        owners.keep(cx);
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.move_use_case = Some(open);
        }
    } else {
        close(cx, ui, open.back);
    }
}

fn current_owner(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2, width: f32, shown: &Shown) {
    let (lead, path) = match shown.said {
        Ok(_) => (format!("{} · ", tr("Current owner")), shown.owner.clone()),
        Err(_) => (String::new(), shown.owner.iter().chain([&shown.name]).cloned().collect()),
    };
    let set = ux::galley(ui.painter(), &lead, types::SMALL, p.text_secondary, Some(width / 2.0));
    let (after, line) = (set.size().x, Rect::from_min_size(at, vec2(width, set.size().y)));
    ui.painter().galley(at, set, p.text_secondary.into());
    let (_, folded) =
        ux::text_mid_front(ui.painter(), line.left() + after, line.center().y, &path, PATH_SEP, types::SMALL, p.text_secondary, width - after);
    let whole = format!("{lead}{}", path.join(PATH_SEP));
    let resp = widgets::name_text(ui.interact(line, egui_id(CURRENT), Sense::hover()), &whole);
    widgets::record_visible(ui, cx.registry, CURRENT, "label", line);
    if folded {
        resp.on_hover_text(whole);
    }
}

fn said(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, said: &Result<Words, Words>) {
    let (id, words, ink, within) = match said {
        Ok(words) => (NOTE, words, p.text, r.shrink2(NOTE_IN)),
        Err(words) => (REFUSED, words, p.danger, r),
    };
    let row = ux::galley(ui.painter(), "", types::UI, ink, None).size().y.max(1.0);
    let rows = (within.height() / row).floor().max(1.0) as usize;
    let lay = |words: &String| ux::galley_rows(ui.painter(), words, types::UI, ink, Some(within.width()), rows);
    let mut set = lay(&words.whole);
    for shorter in &words.shorter {
        if !set.elided {
            break;
        }
        set = lay(shorter);
    }
    if said.is_ok() {
        let tall = set.size().y.max(NOTE_LEAST * row) + 2.0 * NOTE_IN.y;
        ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(r.width(), tall.min(r.height()))), 8.0, p.amber_tint);
    }
    if set.elided || set.text() != words.whole {
        ui.interact(r, egui_id(id), Sense::hover()).on_hover_text(&words.whole);
    }
    ui.painter().galley(within.min, set, ink.into());
    widgets::announce(ui, cx.registry, id, r, &words.whole);
}

#[allow(clippy::too_many_arguments, reason = "the dialog is drawn from what was read of the model once, into the layer it opened")]
fn body(
    cx: &mut Ctx,
    ui: &mut egui::Ui,
    p: &Palette,
    window: Rect,
    title: &str,
    open: &mut MoveUseCase,
    shown: &Shown,
    list: &mut OwnerList,
    own: bool,
) -> bool {
    let held = cx.session.as_ref().is_some_and(|s| s.read_only()).then(|| tr("The project is busy"));
    let width = WIDTH.min((window.width() - 32.0).max(240.0));
    let inner = width - 2.0 * SIDE;
    let row = ux::galley(ui.painter(), "", types::UI, p.text, None).size().y;
    let rows = (NOTE_ROWS * WIDTH / width).ceil();
    let note_at = OWNER_AT + 17.0 + archforge_shell_api::panels::FIELD + BELOW_OWNER;
    let note_tall = (rows * row + 2.0 * NOTE_IN.y).ceil();
    let card = dialog::card(ui, p, ID, window, vec2(width, note_at + note_tall + SIDE + BUTTON + SIDE), title);
    let left = card.left() + SIDE;
    current_owner(cx, ui, p, card.min + vec2(SIDE, dialog::LINE_AT), inner, shown);

    let (primary, other) = if shown.said.is_ok() { (MOVE, CHOOSE) } else { (CHOOSE, MOVE) };
    let live = held.is_none();
    let was_listing = cx.panels.menu == Some(menus::MOVE_USE_CASE_OWNER);
    let stops: Vec<egui::Id> = [OWNER, primary, CANCEL].into_iter().filter(|id| *id != primary || live).map(egui_id).collect();
    let on_stop = |ui: &egui::Ui| ui.memory(|m| m.focused()).filter(|id| stops.contains(id));
    let first = if live { egui_id(primary) } else { egui_id(OWNER) };
    let mut keyboard = on_stop(ui).unwrap_or(first);
    if own {
        if ui.memory(|m| m.has_focus(egui_id(other))) {
            keyboard = if primary == MOVE { egui_id(OWNER) } else { first };
            ui.memory_mut(|m| m.request_focus(keyboard));
        }
        if was_listing {
            keyboard = egui_id(OWNER);
            dialog::hold_keyboard(ui, keyboard);
        } else {
            dialog::walk(ui, &stops);
            keyboard = on_stop(ui).unwrap_or(keyboard);
            ui.memory_mut(|m| m.request_focus(keyboard));
        }
    }

    let label = if shown.said.is_ok() { tr("New owner") } else { tr("Proposed owner") };
    let at = pos2(left, card.top() + OWNER_AT);
    let field = owner_select(cx, ui, p, at, inner, OWNER, &label, &shown.path, &shown.kind, menus::MOVE_USE_CASE_OWNER);
    said(cx, ui, p, Rect::from_min_size(pos2(left, card.top() + note_at), vec2(inner, note_tall)), &shown.said);

    let wide = |label: &str| (ux::galley(ui.painter(), label, types::UI, p.text, None).size().x + 20.0).ceil();
    let primary_word = if primary == MOVE { tr("Move") } else { tr("Choose owner") };
    let cancel_word = tr("Cancel");
    let row = card.bottom() - SIDE - BUTTON;
    let primary_at = pos2(card.right() - SIDE - wide(&primary_word), row);
    let cancel_at = pos2(primary_at.x - 8.0 - wide(&cancel_word), row);
    let (_, pressed) = button_in(cx.registry, ui, p, primary, primary_at, &primary_word, Look::Primary, live, held.as_deref());
    let (_, cancelled) = button_in(cx.registry, ui, p, CANCEL, cancel_at, &cancel_word, Look::Secondary, true, None);
    if let Some(words) = &held {
        let r = Rect::from_min_max(pos2(left, row), pos2((cancel_at.x - 12.0).max(left), row + BUTTON));
        let set = ux::galley_rows(ui.painter(), words, types::SMALL, p.text_secondary, Some(r.width()), 2);
        ui.painter().galley(pos2(r.left(), r.center().y - set.size().y / 2.0), set, p.text_secondary.into());
        widgets::announce(ui, cx.registry, HELD, r, words);
    }

    if cx.panels.menu == Some(menus::MOVE_USE_CASE_OWNER) {
        keyboard = egui_id(OWNER);
        let proposed = match &open.to {
            Proposed::Chosen { id, .. } => Some(*id),
            Proposed::Gone { .. } => None,
        };
        if let Some(id) = list.menu(cx, ui, p, field, OWNER, proposed) {
            let called = list.row(id).and_then(|row| row.path.last().cloned()).unwrap_or_default();
            open.to = Proposed::Chosen { id, called };
            ui.ctx().request_repaint();
        }
    }

    let escape = own && !was_listing && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    if escape || cancelled.clicked() {
        return false;
    }
    if pressed.clicked() && live {
        let Proposed::Chosen { id, .. } = &open.to else { return choose(cx, ui) };
        if primary == CHOOSE {
            return choose(cx, ui);
        }
        let owner = *id;
        let Err(why) = carry_out(cx, open.goal, owner) else { return false };
        let at = cx.session.as_ref().map(|s| (s.token(), s.read_only()));
        open.refused = at.map(|at| Refused { why, owner, at });
        ui.ctx().request_repaint();
    }
    if own && on_stop(ui).is_none() {
        ui.memory_mut(|m| m.request_focus(keyboard));
        ui.ctx().request_repaint();
    }
    true
}

fn choose(cx: &mut Ctx, ui: &egui::Ui) -> bool {
    cx.panels.menu = Some(menus::MOVE_USE_CASE_OWNER);
    crate::uml_object_pick::open(cx);
    ui.memory_mut(|m| m.request_focus(egui_id(OWNER)));
    ui.ctx().request_repaint();
    true
}

fn carry_out(cx: &mut Ctx, goal: Uuid, owner: Uuid) -> Result<(), EngineError> {
    let Some(session) = cx.session.as_mut() else { return Ok(()) };
    session.execute(COMMAND, &json!({ "use_case": goal.to_string(), "owner": owner.to_string() }))?;
    cx.requests.push(Request::ShowSelected);
    Ok(())
}
