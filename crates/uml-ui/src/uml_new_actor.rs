use archforge_diagram::Notation;
use archforge_engine::{EngineError, Reason};
use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::dialog;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::panels::{FIELD, FieldOut, Look, MenuKept, PATH_SEP, button_in, edit_field_cx, refusal};
use archforge_shell_api::widgets::{self, egui_id};
use archforge_uml::commands::{MAX_NAME, all_packages, root_package};
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Event, ImeEvent, Key, Modifiers, Rect, Sense, pos2, vec2};
use serde_json::json;

use crate::uml_actors::free_name;
use crate::uml_panel::{package_menu, package_parts, package_select};
use crate::uml_state::{menus, uml_mut};
use crate::ux::{self, Palette, types};

pub(crate) const TOOL: &str = "actor";

const ID: &str = "workspace.new-actor";
const NAME: &str = "workspace.new-actor.name";
const PACKAGE: &str = "workspace.new-actor.package";
const CREATE: &str = "workspace.new-actor.create";
const CANCEL: &str = "workspace.new-actor.cancel";
const NAME_REFUSED: &str = "workspace.new-actor.name.refused";
const PACKAGE_REFUSED: &str = "workspace.new-actor.package.refused";
const HELD: &str = "workspace.new-actor.held";

const WIDTH: f32 = 400.0;
const HEIGHT: f32 = 265.0;
const SIDE: f32 = 20.0;
const NAME_AT: f32 = 84.0;
const BELOW_FIELD: f32 = 17.0 + FIELD;
const PACKAGE_BELOW_NAME: f32 = 62.0;
const REFUSED_GAP: f32 = 8.0;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Name {
    Suggested(String),
    Typed(String),
}

impl Name {
    fn text(&self) -> &str {
        match self {
            Name::Suggested(text) | Name::Typed(text) => text,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Package {
    Chosen { id: Uuid, path: Vec<String> },
    Gone { called: String },
}

#[derive(Debug, Clone, PartialEq)]
struct Refused {
    why: EngineError,
    name: String,
    package: Uuid,
}

impl Refused {
    fn of_name(&self) -> bool {
        matches!(&self.why, EngineError::Failed { error, .. } if error.key.as_deref() == Some("name"))
    }

    fn name_taken(&self) -> bool {
        matches!(&self.why, EngineError::Failed { error, .. } if matches!(error.reason, Some(Reason::NameTaken { .. })))
    }

    fn follow(&mut self, store: &Store) {
        let Some(actor) = store.by_uuid(self.package).and_then(|package| who_has(store, package, &self.name)) else { return };
        if let EngineError::Failed { error, .. } = &mut self.why
            && let Some(Reason::NameTaken { name, .. }) = &mut error.reason
        {
            *name = archforge_core::name_of(store, actor);
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewActor {
    diagram: Uuid,
    at: (f64, f64),
    name: Name,
    package: Package,
    refused: Option<Refused>,
    menu: MenuKept,
    was_aside: bool,
}

impl NewActor {
    pub(crate) fn set_aside(&mut self) {
        self.was_aside = true;
    }

    fn follow(&mut self, store: &Store, ctx: &egui::Context) {
        let Package::Chosen { id, path } = &mut self.package else { return };
        let Some(package) = store.by_uuid(*id) else {
            self.package = Package::Gone { called: path.join(PATH_SEP) };
            return;
        };
        *path = package_parts(store, package);
        if matches!(&self.name, Name::Suggested(name) if who_has(store, package, name).is_some()) {
            self.suggest(store, package, ctx);
        }
        if let Some(refused) = &mut self.refused {
            refused.follow(store);
        }
    }

    fn suggest(&mut self, store: &Store, package: Obj, ctx: &egui::Context) {
        let Name::Suggested(was) = &self.name else { return };
        let is = free_name(store, package).unwrap_or_default();
        widgets::keep_selected(ctx, egui_id(NAME), was, &is);
        widgets::forget_typing(ctx, egui_id(NAME));
        self.name = Name::Suggested(is);
    }

    fn choose(&mut self, store: &Store, id: Uuid, ctx: &egui::Context) {
        let Some(package) = store.by_uuid(id) else { return };
        self.package = Package::Chosen { id, path: package_parts(store, package) };
        self.suggest(store, package, ctx);
    }

    fn refused(&self, store: &Store) -> Option<&Refused> {
        let Package::Chosen { id, .. } = &self.package else { return None };
        self.refused
            .as_ref()
            .filter(|refused| refused.package == *id && refused.name == self.name.text())
            .filter(|refused| !refused.name_taken() || store.by_uuid(*id).is_some_and(|package| who_has(store, package, &refused.name).is_some()))
    }
}

fn who_has(store: &Store, package: Obj, name: &str) -> Option<Obj> {
    archforge_uml::names::clash(store, package, archforge_uml::ACTOR, name, None)
}

fn nearest_package(store: &Store, diagram: Obj) -> Option<Obj> {
    let packages = all_packages(store);
    let mut at = archforge_shell_api::editing::owner_of(store, diagram);
    while let Some(o) = at.filter(|o| !packages.contains(o)) {
        at = store.container(o).ok().flatten().map(|(holder, _)| holder);
    }
    at.or_else(|| root_package(store))
}

pub(crate) fn open(cx: &mut Ctx, d: Obj, at: (f64, f64)) {
    cx.canvas.notice = None;
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(package) = nearest_package(store, d) else {
        cx.canvas.notice = Some(tr("The diagram is of no package"));
        return;
    };
    let (Ok(diagram), Ok(id)) = (store.uuid(d), store.uuid(package)) else { return };
    let form = NewActor {
        diagram,
        at,
        name: Name::Suggested(free_name(store, package).unwrap_or_default()),
        package: Package::Chosen { id, path: package_parts(store, package) },
        refused: None,
        menu: MenuKept::default(),
        was_aside: false,
    };
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.new_actor = Some(form);
    }
    cx.canvas.tool = Tool::Select;
}

fn create(cx: &mut Ctx, form: &NewActor, package: Uuid) -> Result<(), EngineError> {
    let Some(session) = cx.session.as_mut() else { return Ok(()) };
    let mut made = None;
    session.batch(&tr("Add actor"), |b| {
        let actor = b.execute("uml.actor.add", &json!({ "package": package.to_string(), "name": form.name.text() }))?;
        let id = actor.get("id").and_then(|i| i.as_str()).unwrap_or_default();
        made = Uuid::parse(id);
        let here = made.and_then(|id| b.doc().by_uuid(id)).zip(b.doc().by_uuid(form.diagram));
        let (width, height) = here.map_or(archforge_uml::ACTOR_SIZE, |(actor, d)| archforge_uml::UmlNotation.new_size(b.doc(), actor, d));
        let (x, y) = ((form.at.0 - width / 2.0).round(), (form.at.1 - height / 2.0).round());
        let place = json!({ "diagram": form.diagram.to_string(), "element": id, "x": x, "y": y, "width": width, "height": height });
        b.execute("diagram.place", &place).map(|_| ())
    })?;
    if let Some(actor) = made {
        archforge_shell_api::editing::select_cx(cx, vec![actor]);
    }
    Ok(())
}

pub(crate) fn draw(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(mut form) = uml_mut(cx.notation_states).and_then(|uml| uml.new_actor.take()) else {
        ui.data_mut(|d| d.remove::<TextEditState>(egui_id(NAME)));
        return;
    };
    if store.by_uuid(form.diagram).is_none() {
        cx.canvas.notice = Some(tr("The diagram was removed, so no actor was made."));
        dialog::one_at_a_time(ui.ctx(), None);
        ui.ctx().request_repaint();
        return;
    }
    form.follow(store, ui.ctx());
    let window = ui.ctx().content_rect();
    let p = *p;
    let title = tr("New actor");
    let area = egui::Area::new(egui_id(ID)).role(egui::accesskit::Role::Dialog).accessible_name(title.as_str());
    let open = area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        ui.set_min_size(window.size());
        ui.painter().rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, egui_id(&format!("{ID}.veil")));
        let own = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        if std::mem::take(&mut form.was_aside) {
            ui.data_mut(|d| d.remove::<TextEditState>(egui_id(NAME)));
            if own {
                give_keyboard(ui, egui_id(NAME), &form.name);
            }
        }
        cx.panels.swap_menu(&mut form.menu);
        let open = body(cx, ui, &p, window, &title, &mut form, own);
        cx.panels.swap_menu(&mut form.menu);
        if own {
            dialog::one_at_a_time(ui.ctx(), open.then(|| egui_id(NAME)));
        }
        open
    });
    if !open.inner {
        ui.ctx().request_repaint();
    } else if let Some(uml) = uml_mut(cx.notation_states) {
        uml.new_actor = Some(form);
    }
}

struct Said {
    id: &'static str,
    words: String,
    drawn: std::sync::Arc<egui::Galley>,
}

impl Said {
    fn height(&self) -> f32 {
        self.drawn.size().y + REFUSED_GAP
    }

    fn draw(self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: egui::Pos2) {
        let r = Rect::from_min_size(at + vec2(0.0, REFUSED_GAP), self.drawn.size());
        if self.drawn.elided {
            ui.interact(r, egui_id(self.id), Sense::hover()).on_hover_text(&self.words);
        }
        ui.painter().galley(r.min, self.drawn, p.danger.into());
        widgets::announce(ui, cx.registry, self.id, r, &self.words);
    }
}

fn said_why(cx: &Ctx, form: &NewActor) -> Option<(&'static str, String)> {
    if let Package::Gone { called } = &form.package {
        return Some((PACKAGE_REFUSED, fmt(&tr("{name} was removed. Choose another package."), &[("name", called)])));
    }
    let refused = form.refused(cx.session.as_ref()?.doc())?;
    let why = refusal(cx.notation_uis, &refused.why);
    Some(match (refused.of_name(), refused.name_taken()) {
        (true, true) => (NAME_REFUSED, format!("{why} {}", tr("You can drag it in from Models."))),
        (true, false) => (NAME_REFUSED, why),
        (false, _) => (PACKAGE_REFUSED, why),
    })
}

fn put_in(events: &[Event]) -> bool {
    events.iter().any(|e| matches!(e, Event::Text(t) | Event::Paste(t) | Event::Ime(ImeEvent::Commit(t)) if !t.is_empty()))
}

fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, window: Rect, title: &str, form: &mut NewActor, own: bool) -> bool {
    let held = cx.session.as_ref().is_some_and(|s| s.read_only()).then(|| tr("The project is busy"));
    let width = WIDTH.min((window.width() - 32.0).max(240.0));
    let inner = width - 2.0 * SIDE;
    let said = said_why(cx, form).map(|(id, words)| {
        let set = |rows| ux::galley_rows(ui.painter(), &words, types::UI, p.danger, Some(inner), rows);
        let room = window.height() - 32.0 - HEIGHT - REFUSED_GAP;
        let drawn = set((room / set(1).size().y.max(1.0)).floor().max(1.0) as usize);
        Said { id, words, drawn }
    });
    let size = vec2(width, HEIGHT + said.as_ref().map_or(0.0, Said::height));
    let card = dialog::frame(ui, p, ID, window, size, title, &tr("A role played by a person or an external system."));
    let left = card.left() + SIDE;

    let list = cx.panels.menu == Some(menus::NEW_ACTOR_PACKAGE);
    let stops: Vec<egui::Id> = [NAME, PACKAGE, CREATE, CANCEL].into_iter().filter(|id| *id != CREATE || held.is_none()).map(egui_id).collect();
    let on_stop = |ui: &egui::Ui| ui.memory(|m| m.focused()).filter(|id| stops.contains(id));
    let mut keyboard = on_stop(ui).unwrap_or(egui_id(NAME));
    let taken_away = on_stop(ui).is_none() && ui.memory(|m| stops.iter().any(|id| m.had_focus_last_frame(*id)));
    if own {
        if list {
            keyboard = egui_id(PACKAGE);
            dialog::hold_keyboard(ui, keyboard);
        } else {
            dialog::walk(ui, &stops);
            if let Some(on) = on_stop(ui) {
                keyboard = on;
            } else if !taken_away {
                give_keyboard(ui, keyboard, &form.name);
            }
        }
    }

    let mut text = form.name.text().to_string();
    let typing = ui.memory(|m| m.has_focus(egui_id(NAME)));
    let entered = edit_field_cx(cx, ui, p, pos2(left, card.top() + NAME_AT), inner, NAME, &tr("Name"), &mut text, MAX_NAME, false, false);
    if text != form.name.text() || (typing && ui.input(|i| put_in(&i.events))) {
        form.name = Name::Typed(text);
    }
    let enter = entered == FieldOut::Commit && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));

    let mut below = card.top() + NAME_AT + BELOW_FIELD;
    let mut package_at = card.top() + NAME_AT + PACKAGE_BELOW_NAME;
    let (of_name, of_package) = match said {
        Some(said) if said.id == NAME_REFUSED => (Some(said), None),
        said => (None, said),
    };
    if let Some(said) = of_name {
        package_at += said.height();
        said.draw(cx, ui, p, pos2(left, below));
    }
    let path = match &form.package {
        Package::Chosen { path, .. } => path.clone(),
        Package::Gone { .. } => vec![tr("Choose a package")],
    };
    let field = package_select(cx, ui, p, pos2(left, package_at), inner, PACKAGE, &tr("Package"), &path, menus::NEW_ACTOR_PACKAGE);
    below = field.bottom();
    if let Some(said) = of_package {
        said.draw(cx, ui, p, pos2(left, below));
    }

    let wide = |label: &str| (ux::galley(ui.painter(), label, types::UI, p.text, None).size().x + 20.0).ceil();
    let (create_word, cancel_word) = (tr("Create"), tr("Cancel"));
    let row = card.bottom() - SIDE - 28.0;
    let create_at = pos2(card.right() - SIDE - wide(&create_word), row);
    let cancel_at = pos2(create_at.x - 8.0 - wide(&cancel_word), row);
    let (_, pressed) = button_in(cx.registry, ui, p, CREATE, create_at, &create_word, Look::Primary, held.is_none(), held.as_deref());
    let (_, cancelled) = button_in(cx.registry, ui, p, CANCEL, cancel_at, &cancel_word, Look::Secondary, true, None);
    if let Some(words) = &held {
        let r = Rect::from_min_max(pos2(left, row), pos2((cancel_at.x - 12.0).max(left), row + 28.0));
        let drawn = ux::galley_rows(ui.painter(), words, types::SMALL, p.text_secondary, Some(r.width()), 2);
        ui.painter().galley(pos2(r.left(), r.center().y - drawn.size().y / 2.0), drawn, p.text_secondary.into());
        widgets::announce(ui, cx.registry, HELD, r, words);
    }

    if cx.panels.menu == Some(menus::NEW_ACTOR_PACKAGE) {
        keyboard = egui_id(PACKAGE);
        if let Some(id) = package_menu(cx, ui, p, field, PACKAGE)
            && let Some(store) = cx.session.as_ref().map(|s| s.doc())
        {
            form.choose(store, id, ui.ctx());
        }
    }

    let escape = own && !list && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    if escape || cancelled.clicked() {
        return false;
    }
    if (enter || pressed.clicked()) && held.is_none() {
        let Package::Chosen { id, .. } = &form.package else {
            ui.memory_mut(|m| m.request_focus(egui_id(PACKAGE)));
            return true;
        };
        let package = *id;
        let Err(why) = create(cx, form, package) else { return false };
        let refused = Refused { why, name: form.name.text().to_string(), package };
        keyboard = egui_id(if refused.of_name() { NAME } else { PACKAGE });
        form.refused = Some(refused);
        give_keyboard(ui, keyboard, &form.name);
        ui.ctx().request_repaint();
    }
    if own && on_stop(ui).is_none() {
        if !taken_away {
            give_keyboard(ui, keyboard, &form.name);
        }
        ui.ctx().request_repaint();
    }
    true
}

fn give_keyboard(ui: &egui::Ui, to: egui::Id, name: &Name) {
    ui.memory_mut(|m| m.request_focus(to));
    let Name::Suggested(text) = name else { return };
    if to == egui_id(NAME) {
        let mut state = TextEditState::load(ui.ctx(), to).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::two(CCursor::default(), CCursor::end_of_str(text))));
        state.store(ui.ctx(), to);
    }
}
