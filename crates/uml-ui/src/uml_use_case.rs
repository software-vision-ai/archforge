use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::canvas::{Drawing, Tool};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::kinds::{CardDrawn, DiagramKind, Home, KindTool, MenuRow, ModelRow, OwnerFace, OwnerGone, ToolUse};
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::widgets::Registry;
use egui::{Painter, Rect, Shape, Stroke, StrokeKind, vec2};
use serde_json::json;

use crate::uml_classifier::Classifier;
use crate::uml_figures::{self, Figure};
use crate::uml_new_element::{self, ACTOR, USE_CASE};
use crate::uml_ui::{UmlKind, UmlUi, home_name, new_package};
use crate::ux::{Icon, Palette, icons};

pub struct UmlUseCaseKind;

pub(crate) fn face(store: &Store, o: Obj) -> OwnerFace {
    if let Some(kind) = Classifier::of(store, o) {
        return OwnerFace { icon: kind.icon(), word: kind.word() };
    }
    let (icon, word) = match store.class_of(o).ok() {
        Some(archforge_uml::MODEL) => (&icons::PACKAGE, tr("Model")),
        Some(archforge_uml::COMPONENT) => (&icons::COMPONENT, tr("Component")),
        Some(archforge_uml::USE_CASE) => (&icons::USE_CASE_DIAGRAM, tr("Use case")),
        Some(archforge_uml::ACTIVITY) => (&icons::ACTIVITY, tr("Activity")),
        Some(archforge_uml::INTERACTION) => (&icons::INTERACTION, tr("Interaction")),
        Some(archforge_uml::STATE_MACHINE) => (&icons::STATE_MACHINE, tr("State machine")),
        Some(archforge_uml::ACTOR) => (&icons::ACTOR, tr("Actor")),
        Some(archforge_uml::PACKAGE) => (&icons::PACKAGE, tr("Package")),
        _ => (&icons::PACKAGE, tr("Element")),
    };
    OwnerFace { icon, word }
}

impl DiagramKind for UmlUseCaseKind {
    fn kind(&self) -> &'static str {
        archforge_uml::USE_CASE_DIAGRAM
    }

    fn tools(&self) -> &'static [KindTool] {
        &[
            KindTool { key: ACTOR, icon: &icons::ACTOR, hint: "Actor", use_: ToolUse::Place, chevron: None, also: &[], wide: false },
            KindTool { key: USE_CASE, icon: &icons::USE_CASE_DIAGRAM, hint: "Use case", use_: ToolUse::Place, chevron: None, also: &[], wide: false },
        ]
    }

    fn menu_rows(&self) -> &'static [&'static [ModelRow]] {
        &[&[
            ModelRow { key: "model.actor", word: || tr("Actor"), tool: Tool::Place(ACTOR), choice: None },
            ModelRow { key: "model.use-case", word: || tr("Use case"), tool: Tool::Place(USE_CASE), choice: None },
        ]]
    }

    fn word(&self) -> String {
        tr("UML use case diagram")
    }

    fn group_word(&self) -> String {
        tr("UML use case diagrams")
    }

    fn description(&self) -> String {
        tr("Actors, goals and system boundaries.")
    }

    fn new_word(&self) -> String {
        tr("New UML use case diagram")
    }

    fn sketch(&self, paint: &Painter, p: &Palette, r: Rect) {
        let at = |x: f32, y: f32| r.center() + vec2(x - 83.0, y - 50.0);
        paint.rect_stroke(Rect::from_min_size(at(66.0, 19.0), vec2(80.0, 66.0)), 0.0, Stroke::new(1.0, p.text_secondary), StrokeKind::Inside);
        let ink = Stroke::new(1.5, p.text);
        paint.circle_stroke(at(29.0, 36.0), 4.25, ink);
        for (from, to) in [
            ((29.0, 42.0), (29.0, 57.0)),
            ((19.0, 48.0), (39.0, 48.0)),
            ((21.0, 69.0), (29.0, 57.0)),
            ((29.0, 57.0), (37.0, 69.0)),
            ((39.0, 48.0), (78.0, 52.0)),
        ] {
            paint.line_segment([at(from.0, from.1), at(to.0, to.1)], ink);
        }
        let (goal, radius) = (at(106.0, 52.0), vec2(27.25, 11.25));
        paint.add(Shape::ellipse_filled(goal, radius, p.surface));
        paint.add(Shape::ellipse_stroke(goal, radius, Stroke::new(1.5, p.accent)));
    }

    fn icon(&self) -> &'static Icon {
        &icons::USE_CASE_DIAGRAM
    }

    fn owner_word(&self) -> String {
        tr("Context")
    }

    fn new_owner(&self) -> String {
        UmlKind.new_owner()
    }

    fn new_owner_in(&self, store: &Store) -> String {
        UmlKind.new_owner_in(store)
    }

    fn home(&self, store: &Store) -> Option<Home> {
        UmlKind.home(store)
    }

    fn owners(&self, store: &Store) -> Vec<Obj> {
        archforge_uml::contexts::all(store)
    }

    fn owner_face(&self) -> Option<fn(&Store, Obj) -> OwnerFace> {
        Some(face)
    }

    fn owner_gone(&self, called: &str) -> Option<OwnerGone> {
        let why = fmt(&tr("{name} was removed. Choose another context."), &[("name", called)]);
        Some(OwnerGone { ask: tr("Choose a context"), why })
    }

    fn owner_of(&self, store: &Store, selected: Obj) -> Option<Obj> {
        archforge_uml::contexts::nearest(store, selected)
    }

    fn add_owner(&self, cx: &mut Ctx, name: &str) -> Result<String, String> {
        UmlKind.add_owner(cx, name)
    }

    fn new_owner_command(&self, store: &Store, name: &str) -> Option<(&'static str, serde_json::Value)> {
        Some(new_package(store, name))
    }

    fn name_follows_owner(&self) -> bool {
        true
    }

    fn new_owner_name(&self, store: &Store) -> Option<String> {
        home_name(store)
    }

    fn takes_part(&self, store: &Store, element: Obj) -> bool {
        Figure::of(store, element).is_some()
    }

    fn renames_in_place(&self, store: &Store, element: Obj) -> bool {
        Figure::of(store, element).is_some()
    }

    fn drop(&self, cx: &mut Ctx, d: Obj, element: Uuid, at: (f64, f64)) {
        cx.canvas.notice = None;
        let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
        let Some((shown, figure)) = store.by_uuid(element).and_then(|e| Some((e, Figure::of(store, e)?))) else { return };
        let there = archforge_diagram::commands::nodes_showing(store, d, shown).first().and_then(|n| store.uuid(*n).ok());
        if there.is_some() {
            archforge_shell_api::editing::select_cx(cx, vec![element]);
            cx.canvas.centre_on = there;
            cx.canvas.notice = Some(tr("Already on this diagram"));
            return;
        }
        archforge_shell_api::editing::place_with_lines_cx(cx, d, shown, at, None, &[], &archforge_uml::UmlNotation, &figure.place_step());
    }

    fn place(&self, cx: &mut Ctx, tool: &'static str, d: Obj, x: f64, y: f64) {
        uml_new_element::open(cx, tool, d, (x, y));
    }

    fn connect(&self, _: &mut Ctx, _: &'static str, _: Obj, _: Uuid, _: Uuid) {}

    fn connect_to_new(&self, _: &mut Ctx, _: &'static str, _: Obj, _: Uuid, _: f64, _: f64) {}

    fn rename(&self, cx: &mut Ctx, element: Uuid, name: &str) -> Result<(), String> {
        let named = cx.session.as_ref().and_then(|s| UmlUi.rename(s.doc(), s.doc().by_uuid(element)?));
        let Some((command, key)) = named else { return Ok(()) };
        archforge_shell_api::panels::run_cx(cx, command, json!({ key: element.to_string(), "name": name })).map(|_| ())
    }

    fn name_field(&self, paint: &Painter, store: &Store, node: Obj, rect: Rect, _: &str, z: f32) -> Option<(Rect, crate::ux::Type)> {
        uml_figures::name_field(paint, store, node, rect, z)
    }

    fn open(&self, _: &mut Ctx, _: Uuid, _: Option<usize>) {}

    fn menu(&self, store: &Store, element: Obj, _: bool) -> Option<Vec<MenuRow>> {
        Figure::of(store, element).map(|_| Vec::new())
    }

    fn draw_card(&self, paint: &Painter, d: &Drawing<'_>, card: &CardDrawn<'_>, registry: &mut Registry, ui: &egui::Ui) -> bool {
        uml_figures::draw_card(paint, d, card, registry, ui)
    }
}
