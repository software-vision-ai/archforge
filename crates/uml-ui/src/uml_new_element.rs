use archforge_diagram::{Notation, ProjectView, Rect as Figure};
use archforge_engine::{EngineError, Reason, Session};
use archforge_mof::{ClassId, Obj, Store, Uuid};
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::dialog;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::notation_ui::{NotationUi, diagram_called};
use archforge_shell_api::panels::{FIELD, FieldOut, Look, MenuKept, PATH_SEP, button_in, edit_field_cx, refusal};
use archforge_shell_api::widgets::{self, egui_id};
use archforge_uml::commands::{MAX_NAME, all_packages, root_package};
use egui::text::{CCursor, CCursorRange};
use egui::text_edit::TextEditState;
use egui::{Event, ImeEvent, Key, Modifiers, Rect, Sense, pos2, vec2};
use serde_json::json;

use crate::uml_classifier::Classifier;
use crate::uml_new_subject::{NewSubject, SUBJECT};
use crate::uml_panel::{OwnerList, OwnerRow, owner_select, package_rows};
use crate::uml_state::{menus, uml_mut};
use crate::ux::{self, Palette, types};
use crate::{uml_actors, uml_components, uml_new_subject, uml_use_cases};

pub(crate) const ACTOR: &str = "actor";
pub(crate) const USE_CASE: &str = "use-case";
pub(crate) const CLASS: &str = "class";
pub(crate) const COMPONENT: &str = "component";

#[derive(Debug)]
struct Kind {
    makes: &'static str,
    class: ClassId,
    size: (f64, f64),
    add: &'static str,
    held_in: &'static str,
    owners: fn(&[&'static dyn NotationUi], &Store) -> Vec<OwnerRow>,
    free_name: fn(&Store, Obj) -> Option<String>,
    ids: Ids,
    title: fn() -> String,
    line: fn(&Store, Obj) -> String,
    step: fn() -> String,
    owner: fn() -> String,
    choose: fn() -> String,
    gone: fn() -> String,
    no_diagram: fn() -> String,
    place_taken: fn(&Store, Obj, Obj) -> Option<String>,
}

#[derive(Debug)]
struct Ids {
    form: &'static str,
    veil: &'static str,
    name: &'static str,
    owner: &'static str,
    create: &'static str,
    cancel: &'static str,
    name_refused: &'static str,
    owner_refused: &'static str,
    held: &'static str,
}

static KINDS: [Kind; 4] = [
    Kind {
        makes: ACTOR,
        class: archforge_uml::ACTOR,
        size: archforge_uml::ACTOR_SIZE,
        add: "uml.actor.add",
        held_in: "package",
        owners: |_, store| package_rows(store),
        free_name: uml_actors::free_name,
        ids: Ids {
            form: "workspace.new-actor",
            veil: "workspace.new-actor.veil",
            name: "workspace.new-actor.name",
            owner: "workspace.new-actor.package",
            create: "workspace.new-actor.create",
            cancel: "workspace.new-actor.cancel",
            name_refused: "workspace.new-actor.name.refused",
            owner_refused: "workspace.new-actor.package.refused",
            held: "workspace.new-actor.held",
        },
        title: || tr("New actor"),
        line: |_, _| tr("A role played by a person or an external system."),
        step: || tr("Add actor"),
        owner: || tr("Package"),
        choose: || tr("Choose a package"),
        gone: || tr("{name} was removed. Choose another package."),
        no_diagram: || tr("The diagram was removed, so no actor was made."),
        place_taken: |_, _, _| Some(tr("You can drag it in from Models.")),
    },
    Kind {
        makes: USE_CASE,
        class: archforge_uml::USE_CASE,
        size: archforge_uml::USE_CASE_SIZE,
        add: "uml.use-case.add",
        held_in: "owner",
        owners: |uis, store| uml_use_cases::owner_rows(uis, store, archforge_uml::use_cases::possible_owners(store)),
        free_name: uml_use_cases::free_name,
        ids: Ids {
            form: "workspace.new-use-case",
            veil: "workspace.new-use-case.veil",
            name: "workspace.new-use-case.name",
            owner: "workspace.new-use-case.owner",
            create: "workspace.new-use-case.create",
            cancel: "workspace.new-use-case.cancel",
            name_refused: "workspace.new-use-case.name.refused",
            owner_refused: "workspace.new-use-case.owner.refused",
            held: "workspace.new-use-case.held",
        },
        title: || tr("New use case"),
        line: |store, diagram| diagram_called(&archforge_core::name_of(store, diagram)),
        step: || tr("Add use case"),
        owner: || tr("Owner"),
        choose: || tr("Choose an owner"),
        gone: || tr("{name} was removed. Choose another owner."),
        no_diagram: || tr("The diagram was removed, so no use case was made."),
        place_taken: |_, _, _| Some(tr("You can drag it in from Models.")),
    },
    Kind {
        makes: CLASS,
        class: archforge_uml::CLASS,
        size: archforge_uml::BOUNDARY_SIZE,
        add: "uml.class.add",
        held_in: "package",
        owners: |_, store| package_rows(store),
        free_name: |store, package| uml_components::free_classifier_name(store, package, Classifier::Class.stem()),
        ids: Ids {
            form: "workspace.new-class",
            veil: "workspace.new-class.veil",
            name: "workspace.new-class.name",
            owner: "workspace.new-class.package",
            create: "workspace.new-class.create",
            cancel: "workspace.new-class.cancel",
            name_refused: "workspace.new-class.name.refused",
            owner_refused: "workspace.new-class.package.refused",
            held: "workspace.new-class.held",
        },
        title: || tr("New class"),
        line: |_, _| tr("Create a system and place its boundary."),
        step: || Classifier::Class.add_step(),
        owner: || tr("Package"),
        choose: || tr("Choose a package"),
        gone: || tr("{name} was removed. Choose another package."),
        no_diagram: || tr("The diagram was removed, so no class was made."),
        place_taken: place_system,
    },
    Kind {
        makes: COMPONENT,
        class: archforge_uml::COMPONENT,
        size: archforge_uml::BOUNDARY_SIZE,
        add: "uml.component.add",
        held_in: "package",
        owners: |_, store| package_rows(store),
        free_name: uml_components::free_name,
        ids: Ids {
            form: "workspace.new-component",
            veil: "workspace.new-component.veil",
            name: "workspace.new-component.name",
            owner: "workspace.new-component.package",
            create: "workspace.new-component.create",
            cancel: "workspace.new-component.cancel",
            name_refused: "workspace.new-component.name.refused",
            owner_refused: "workspace.new-component.package.refused",
            held: "workspace.new-component.held",
        },
        title: || tr("New component"),
        line: |_, _| tr("Create a system and place its boundary."),
        step: || tr("Add component"),
        owner: || tr("Package"),
        choose: || tr("Choose a package"),
        gone: || tr("{name} was removed. Choose another package."),
        no_diagram: || tr("The diagram was removed, so no component was made."),
        place_taken: place_system,
    },
];

const WIDTH: f32 = 400.0;
const HEIGHT: f32 = 265.0;
const SIDE: f32 = 20.0;
const NAME_AT: f32 = 84.0;
const BELOW_FIELD: f32 = 17.0 + FIELD;
const OWNER_BELOW_NAME: f32 = 62.0;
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

#[derive(Debug, Clone, PartialEq)]
enum Owner {
    Chosen(OwnerRow),
    Gone { called: String },
}

#[derive(Debug, Clone, PartialEq)]
struct Refused {
    why: EngineError,
    name: String,
    owner: Uuid,
}

impl Refused {
    fn of_name(&self) -> bool {
        matches!(&self.why, EngineError::Failed { error, .. } if error.key.as_deref() == Some("name"))
    }

    fn name_taken(&self) -> bool {
        matches!(&self.why, EngineError::Failed { error, .. } if matches!(error.reason, Some(Reason::NameTaken { .. })))
    }

    fn follow(&mut self, kind: &Kind, store: &Store) {
        let Some(holder) = store.by_uuid(self.owner).and_then(|owner| kind.who_has(store, owner, &self.name)) else { return };
        if let EngineError::Failed { error, .. } = &mut self.why
            && let Some(Reason::NameTaken { name, .. }) = &mut error.reason
        {
            *name = archforge_core::name_of(store, holder);
        }
    }
}

impl Kind {
    fn who_has(&self, store: &Store, owner: Obj, name: &str) -> Option<Obj> {
        archforge_uml::names::clash(store, owner, self.class, name, None)
    }
}

#[derive(Debug)]
pub struct NewElement {
    kind: &'static Kind,
    diagram: Uuid,
    at: (f64, f64),
    name: Name,
    owner: Owner,
    owners: OwnerList,
    subject: Option<NewSubject>,
    refused: Option<Refused>,
    menu: MenuKept,
    was_aside: bool,
}

impl NewElement {
    pub(crate) fn set_aside(&mut self) {
        self.was_aside = true;
    }

    fn follow(&mut self, uis: &[&'static dyn NotationUi], session: &Session<Store, ProjectView>, diagram: Obj, ctx: &egui::Context) {
        let (store, token) = (session.doc(), session.token());
        if let Some(subject) = &mut self.subject {
            subject.follow(uis, store, session.view(), diagram, self.at, token);
        }
        self.owners.follow(token, || (self.kind.owners)(uis, store));
        let Owner::Chosen(chosen) = &mut self.owner else { return };
        let Some((owner, row)) = store.by_uuid(chosen.id).zip(self.owners.row(chosen.id)) else {
            self.owner = Owner::Gone { called: chosen.path.join(PATH_SEP) };
            return;
        };
        *chosen = row.clone();
        if matches!(&self.name, Name::Suggested(name) if self.kind.who_has(store, owner, name).is_some()) {
            self.suggest(store, owner, ctx);
        }
        if let Some(refused) = &mut self.refused {
            refused.follow(self.kind, store);
        }
    }

    fn suggest(&mut self, store: &Store, owner: Obj, ctx: &egui::Context) {
        let Name::Suggested(was) = &self.name else { return };
        let is = (self.kind.free_name)(store, owner).unwrap_or_default();
        let field = egui_id(self.kind.ids.name);
        widgets::keep_selected(ctx, field, was, &is);
        widgets::forget_typing(ctx, field);
        self.name = Name::Suggested(is);
    }

    fn choose(&mut self, store: &Store, id: Uuid, ctx: &egui::Context) {
        let Some((owner, row)) = store.by_uuid(id).zip(self.owners.row(id)) else { return };
        self.owner = Owner::Chosen(row.clone());
        self.suggest(store, owner, ctx);
    }

    fn refused(&self, store: &Store) -> Option<&Refused> {
        let Owner::Chosen(OwnerRow { id, .. }) = &self.owner else { return None };
        let taken = |name: &str| store.by_uuid(*id).is_some_and(|owner| self.kind.who_has(store, owner, name).is_some());
        self.refused
            .as_ref()
            .filter(|refused| refused.owner == *id && refused.name == self.name.text())
            .filter(|refused| !refused.name_taken() || taken(&refused.name))
    }
}

fn place_system(store: &Store, diagram: Obj, holder: Obj) -> Option<String> {
    archforge_uml::contexts::is_system(store, diagram, holder).then(|| tr("Choose Existing system to place it."))
}

fn nearest_package(store: &Store, diagram: Obj) -> Option<Obj> {
    let packages = all_packages(store);
    let mut at = archforge_shell_api::editing::owner_of(store, diagram);
    while let Some(o) = at.filter(|o| !packages.contains(o)) {
        at = store.container(o).ok().flatten().map(|(holder, _)| holder);
    }
    at.or_else(|| root_package(store))
}

pub(crate) fn open(cx: &mut Ctx, makes: &str, d: Obj, at: (f64, f64)) {
    cx.canvas.notice = None;
    let Some(kind) = KINDS.iter().find(|kind| kind.makes == makes) else { return };
    let Some(session) = cx.session.as_ref() else { return };
    let store = session.doc();
    let Some(package) = nearest_package(store, d) else {
        cx.canvas.notice = Some(tr("The diagram is of no package"));
        return;
    };
    let mut owners = OwnerList::default();
    owners.follow(session.token(), || (kind.owners)(cx.notation_uis, store));
    let (Ok(diagram), Some(owner)) = (store.uuid(d), store.uuid(package).ok().and_then(|id| owners.row(id)).cloned()) else { return };
    let form = NewElement {
        kind,
        diagram,
        at,
        name: Name::Suggested((kind.free_name)(store, package).unwrap_or_default()),
        owner: Owner::Chosen(owner),
        owners,
        subject: (kind.class == archforge_uml::USE_CASE).then(NewSubject::default),
        refused: None,
        menu: MenuKept::default(),
        was_aside: false,
    };
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.new_element = Some(form);
    }
    cx.canvas.tool = Tool::Select;
}

fn create(cx: &mut Ctx, form: &NewElement, owner: Uuid) -> Result<(), EngineError> {
    let Some(session) = cx.session.as_mut() else { return Ok(()) };
    let kind = form.kind;
    let mut made = None;
    session.batch(&(kind.step)(), |b| {
        let element = b.execute(kind.add, &json!({ kind.held_in: owner.to_string(), "name": form.name.text() }))?;
        let id = element.get("id").and_then(|i| i.as_str()).unwrap_or_default();
        made = Uuid::parse(id);
        if let Some(subject) = form.subject.as_ref().and_then(NewSubject::subject) {
            b.execute("uml.use-case.subject.add", &json!({ "use_case": id, "subject": subject.to_string() }))?;
        }
        let here = made.and_then(|id| b.doc().by_uuid(id)).zip(b.doc().by_uuid(form.diagram));
        let (width, height) = here.map_or(kind.size, |(element, d)| archforge_uml::UmlNotation.new_size(b.doc(), element, d));
        let figure = Figure::new(form.at.0 - width / 2.0, form.at.1 - height / 2.0, width, height);
        let whole = Figure { x: figure.x.round(), y: figure.y.round(), ..figure };
        let Figure { x, y, .. } = form.subject.as_ref().map_or(whole, |subject| subject.settled(figure));
        let place = json!({ "diagram": form.diagram.to_string(), "element": id, "x": x, "y": y, "width": width, "height": height });
        b.execute("diagram.place", &place).map(|_| ())
    })?;
    if let Some(element) = made {
        archforge_shell_api::editing::select_cx(cx, vec![element]);
    }
    Ok(())
}

fn forget_field(ui: &egui::Ui, kind: &Kind) {
    ui.data_mut(|d| d.remove::<TextEditState>(egui_id(kind.ids.name)));
}

pub(crate) fn draw(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
    let Some(session) = cx.session.as_ref() else { return };
    let Some(mut form) = uml_mut(cx.notation_states).and_then(|uml| uml.new_element.take()) else {
        KINDS.iter().for_each(|kind| forget_field(ui, kind));
        return;
    };
    let store = session.doc();
    let Kind { ids, title, line, no_diagram, .. } = form.kind;
    let Some(diagram) = store.by_uuid(form.diagram) else {
        cx.canvas.notice = Some(no_diagram());
        dialog::one_at_a_time(ui.ctx(), None);
        ui.ctx().request_repaint();
        return;
    };
    form.follow(cx.notation_uis, session, diagram, ui.ctx());
    let window = ui.ctx().content_rect();
    let p = *p;
    let (title, line) = (title(), line(store, diagram));
    let area = egui::Area::new(egui_id(ids.form)).role(egui::accesskit::Role::Dialog).accessible_name(title.as_str());
    let open = area.order(egui::Order::Foreground).fixed_pos(window.min).show(ui.ctx(), |ui| {
        ui.set_clip_rect(window);
        ui.set_min_size(window.size());
        ui.painter().rect_filled(window, 0.0, p.scrim);
        widgets::veil(ui, window, egui_id(ids.veil));
        let own = ui.memory(|m| m.allows_interaction(ui.layer_id()));
        if std::mem::take(&mut form.was_aside) {
            forget_field(ui, form.kind);
            if own {
                give_keyboard(ui, egui_id(ids.name), &form);
            }
        }
        cx.panels.swap_menu(&mut form.menu);
        let open = body(cx, ui, &p, window, (&title, &line), &mut form, own);
        cx.panels.swap_menu(&mut form.menu);
        if own {
            dialog::one_at_a_time(ui.ctx(), open.then(|| egui_id(ids.name)));
        }
        open
    });
    if !open.inner {
        ui.ctx().request_repaint();
    } else if let Some(uml) = uml_mut(cx.notation_states) {
        uml.new_element = Some(form);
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

fn said_why(cx: &Ctx, form: &NewElement) -> Option<(&'static str, String)> {
    let Kind { ids, gone, .. } = form.kind;
    if let Owner::Gone { called } = &form.owner {
        return Some((ids.owner_refused, fmt(&gone(), &[("name", called)])));
    }
    let store = cx.session.as_ref()?.doc();
    let refused = form.refused(store)?;
    let why = refusal(cx.notation_uis, &refused.why);
    if !refused.of_name() {
        return Some((ids.owner_refused, why));
    }
    let taken = store.by_uuid(refused.owner).filter(|_| refused.name_taken());
    let holder = taken.and_then(|owner| form.kind.who_has(store, owner, &refused.name));
    let way_out = holder.zip(store.by_uuid(form.diagram)).and_then(|(holder, d)| (form.kind.place_taken)(store, d, holder));
    Some((ids.name_refused, [Some(why), way_out].into_iter().flatten().collect::<Vec<_>>().join(" ")))
}

fn put_in(events: &[Event]) -> bool {
    events.iter().any(|e| matches!(e, Event::Text(t) | Event::Paste(t) | Event::Ime(ImeEvent::Commit(t)) if !t.is_empty()))
}

fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, window: Rect, head: (&str, &str), form: &mut NewElement, own: bool) -> bool {
    let Kind { ids, owner, choose, .. } = form.kind;
    let held = cx.session.as_ref().is_some_and(|s| s.read_only()).then(|| tr("The project is busy"));
    let width = WIDTH.min((window.width() - 32.0).max(240.0));
    let inner = width - 2.0 * SIDE;
    let said = said_why(cx, form).map(|(id, words)| {
        let set = |rows| ux::galley_rows(ui.painter(), &words, types::UI, p.danger, Some(inner), rows);
        let room = window.height() - 32.0 - HEIGHT - REFUSED_GAP;
        let drawn = set((room / set(1).size().y.max(1.0)).floor().max(1.0) as usize);
        Said { id, words, drawn }
    });
    let height = HEIGHT + said.as_ref().map_or(0.0, Said::height);
    let stands = form.subject.as_ref().map(|subject| subject.said(ui, p, inner, window.height() - 32.0 - height));
    let size = vec2(width, height + stands.as_ref().map_or(0.0, uml_new_subject::Said::height));
    let card = dialog::frame(ui, p, ids.form, window, size, head.0, head.1);
    let left = card.left() + SIDE;

    let lists = [(menus::NEW_ELEMENT_OWNER, ids.owner), (menus::NEW_USE_CASE_SUBJECT, SUBJECT)];
    let list = lists.into_iter().find(|(menu, _)| cx.panels.menu == Some(*menu)).map(|(_, id)| id);
    let stops = [(ids.name, true), (ids.owner, true), (SUBJECT, form.subject.is_some()), (ids.create, held.is_none()), (ids.cancel, true)];
    let stops: Vec<egui::Id> = stops.into_iter().filter(|(_, there)| *there).map(|(id, _)| egui_id(id)).collect();
    let on_stop = |ui: &egui::Ui| ui.memory(|m| m.focused()).filter(|id| stops.contains(id));
    let mut keyboard = on_stop(ui).unwrap_or(egui_id(ids.name));
    let taken_away = on_stop(ui).is_none() && ui.memory(|m| stops.iter().any(|id| m.had_focus_last_frame(*id)));
    if own {
        if let Some(list) = list {
            keyboard = egui_id(list);
            dialog::hold_keyboard(ui, keyboard);
        } else {
            dialog::walk(ui, &stops);
            if let Some(on) = on_stop(ui) {
                keyboard = on;
            } else if !taken_away {
                give_keyboard(ui, keyboard, form);
            }
        }
    }

    let mut text = form.name.text().to_string();
    let typing = ui.memory(|m| m.has_focus(egui_id(ids.name)));
    let entered = edit_field_cx(cx, ui, p, pos2(left, card.top() + NAME_AT), inner, ids.name, &tr("Name"), &mut text, MAX_NAME, false, false);
    if text != form.name.text() || (typing && ui.input(|i| put_in(&i.events))) {
        form.name = Name::Typed(text);
    }
    let enter = entered == FieldOut::Commit && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));

    let mut below = card.top() + NAME_AT + BELOW_FIELD;
    let mut owner_at = card.top() + NAME_AT + OWNER_BELOW_NAME;
    let (of_name, of_owner) = match said {
        Some(said) if said.id == ids.name_refused => (Some(said), None),
        said => (None, said),
    };
    if let Some(said) = of_name {
        owner_at += said.height();
        said.draw(cx, ui, p, pos2(left, below));
    }
    let (path, word) = match &form.owner {
        Owner::Chosen(row) => (row.path.clone(), row.kind()),
        Owner::Gone { .. } => (vec![choose()], ""),
    };
    let field = owner_select(cx, ui, p, pos2(left, owner_at), inner, ids.owner, &owner(), &path, word, menus::NEW_ELEMENT_OWNER);
    below = field.bottom();
    let mut subject_at = owner_at + OWNER_BELOW_NAME;
    if let Some(said) = of_owner {
        subject_at += said.height();
        said.draw(cx, ui, p, pos2(left, below));
    }
    let subject_field = form.subject.as_ref().zip(stands).map(|(subject, stands)| subject.draw(cx, ui, p, pos2(left, subject_at), inner, stands));

    let wide = |label: &str| (ux::galley(ui.painter(), label, types::UI, p.text, None).size().x + 20.0).ceil();
    let (create_word, cancel_word) = (tr("Create"), tr("Cancel"));
    let row = card.bottom() - SIDE - 28.0;
    let create_at = pos2(card.right() - SIDE - wide(&create_word), row);
    let cancel_at = pos2(create_at.x - 8.0 - wide(&cancel_word), row);
    let (_, pressed) = button_in(cx.registry, ui, p, ids.create, create_at, &create_word, Look::Primary, held.is_none(), held.as_deref());
    let (_, cancelled) = button_in(cx.registry, ui, p, ids.cancel, cancel_at, &cancel_word, Look::Secondary, true, None);
    if let Some(words) = &held {
        let r = Rect::from_min_max(pos2(left, row), pos2((cancel_at.x - 12.0).max(left), row + 28.0));
        let drawn = ux::galley_rows(ui.painter(), words, types::SMALL, p.text_secondary, Some(r.width()), 2);
        ui.painter().galley(pos2(r.left(), r.center().y - drawn.size().y / 2.0), drawn, p.text_secondary.into());
        widgets::announce(ui, cx.registry, ids.held, r, words);
    }

    if cx.panels.menu == Some(menus::NEW_ELEMENT_OWNER) {
        keyboard = egui_id(ids.owner);
        if let Some(id) = form.owners.menu(cx, ui, p, field, ids.owner, None)
            && let Some(store) = cx.session.as_ref().map(|s| s.doc())
        {
            form.choose(store, id, ui.ctx());
        }
    }

    if let Some((subject, field)) = form.subject.as_mut().zip(subject_field) {
        if list == Some(SUBJECT) {
            keyboard = egui_id(SUBJECT);
        }
        subject.menu(cx, ui, p, field);
    }

    let escape = own && list.is_none() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
    if escape || cancelled.clicked() {
        return false;
    }
    if (enter || pressed.clicked()) && held.is_none() {
        let Owner::Chosen(OwnerRow { id, .. }) = &form.owner else {
            ui.memory_mut(|m| m.request_focus(egui_id(ids.owner)));
            return true;
        };
        let owner = *id;
        let Err(why) = create(cx, form, owner) else { return false };
        let refused = Refused { why, name: form.name.text().to_string(), owner };
        keyboard = egui_id(if refused.of_name() { ids.name } else { ids.owner });
        form.refused = Some(refused);
        give_keyboard(ui, keyboard, form);
        ui.ctx().request_repaint();
    }
    if own && on_stop(ui).is_none() {
        if !taken_away {
            give_keyboard(ui, keyboard, form);
        }
        ui.ctx().request_repaint();
    }
    true
}

fn give_keyboard(ui: &egui::Ui, to: egui::Id, form: &NewElement) {
    ui.memory_mut(|m| m.request_focus(to));
    let Name::Suggested(text) = &form.name else { return };
    if to == egui_id(form.kind.ids.name) {
        let mut state = TextEditState::load(ui.ctx(), to).unwrap_or_default();
        state.cursor.set_char_range(Some(CCursorRange::two(CCursor::default(), CCursor::end_of_str(text))));
        state.store(ui.ctx(), to);
    }
}
