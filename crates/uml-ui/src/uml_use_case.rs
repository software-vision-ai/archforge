use archforge_diagram::Notation;
use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::actions::fresh_press;
use archforge_shell_api::canvas::{Drawing, Tool, View};
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::editing::Action;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::kinds::{CardDrawn, DiagramKind, Home, KindTool, MenuRow, ModelRow, OwnerFace, OwnerGone, Press, ToolUse};
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::widgets::Registry;
use egui::{Key, Painter, Rect, Shape, Stroke, StrokeKind, vec2};
use serde_json::json;

use crate::uml_choose_target;
use crate::uml_classifier::Classifier;
use crate::uml_figures::{self, Figure};
use crate::uml_new_element::{self, ACTOR, USE_CASE};
use crate::uml_relate::{self, On, relation_row};
use crate::uml_system::{self, system_row};
use crate::uml_ui::{RELATIONSHIP_TOOL, UmlKind, UmlUi, home_name, new_package};
use crate::uml_use_case_lines;
use crate::ux::{self, Colour, Icon, Palette, icons};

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
            KindTool {
                key: uml_system::TOOL,
                icon: &icons::SYSTEM_BOUNDARY,
                hint: "System boundary",
                use_: ToolUse::Place,
                chevron: Some((uml_system::KINDS, "System boundary choices")),
                also: &[],
                wide: false,
            },
            RELATIONSHIP_TOOL,
        ]
    }

    fn tool_face(&self, cx: &CtxRef, paint: &Painter, p: &Palette, key: &str, b: Rect, ink: Colour, active: bool) -> bool {
        match key {
            uml_system::TOOL => ux::icon_in(paint, b, uml_system::chosen(cx.notation_states).icon(), ink),
            uml_relate::TOOL => uml_relate::tool_face(On::UseCases, cx, paint, p, b, ink, active),
            _ => return false,
        }
        true
    }

    fn tool_hint(&self, cx: &CtxRef, key: &str) -> Option<String> {
        match key {
            uml_system::TOOL => Some(uml_system::tool_hint(cx)),
            uml_relate::TOOL => uml_relate::tool_hint(On::UseCases, cx),
            _ => None,
        }
    }

    fn popover(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, chevron: Rect, key: &str) {
        match key {
            uml_system::KINDS => uml_system::popover(cx, ui, p, r, chevron),
            _ => uml_relate::popover(On::UseCases, cx, ui, p, r, chevron, &[]),
        }
    }

    fn popover_takes_keys(&self, key: &str) -> bool {
        key == uml_system::KINDS
    }

    fn menu_rows(&self) -> &'static [&'static [ModelRow]] {
        &[
            &[
                ModelRow { key: "model.actor", word: || tr("Actor"), tool: Tool::Place(ACTOR), choice: None },
                ModelRow { key: "model.use-case", word: || tr("Use case"), tool: Tool::Place(USE_CASE), choice: None },
            ],
            &[
                system_row!("model.system-boundary.existing", Existing),
                system_row!("model.system-boundary.new-class", NewClass),
                system_row!("model.system-boundary.new-component", NewComponent),
            ],
            &[relation_row!(UseCases, "model.relate.association", Association), relation_row!(UseCases, "model.relate.include", Include)],
        ]
    }

    fn row_face(&self, paint: &Painter, p: &Palette, key: &str, at: egui::Pos2, ink: Colour) -> Option<f32> {
        uml_relate::row_face(paint, p, key, at, ink)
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
        let notation = archforge_uml::UmlNotation;
        let drawn = |l: &Obj| {
            let connects = store.class_of(*l).is_ok_and(|class| notation.connects(self.kind(), class));
            connects && notation.line_problem(store, self.kind(), *l).is_none()
        };
        let lines: Vec<Obj> = archforge_uml::relations::relationships_of(store, shown).into_iter().filter(drawn).collect();
        archforge_shell_api::editing::place_with_lines_cx(cx, d, shown, at, None, &lines, &notation, &figure.place_step());
    }

    fn place(&self, cx: &mut Ctx, tool: &'static str, d: Obj, x: f64, y: f64) {
        match tool {
            uml_system::TOOL => uml_system::place(cx, d, (x, y)),
            _ => uml_new_element::open(cx, tool, d, (x, y)),
        }
    }

    fn keys(&self, cx: &mut Ctx, ui: &egui::Ui, d: Obj) -> bool {
        ui.input(|i| fresh_press(i, Key::Enter)) && uml_choose_target::open(cx, d)
    }

    fn tool_entered(&self, cx: &mut Ctx, d: Obj) -> bool {
        uml_choose_target::open(cx, d)
    }

    fn pointer(&self, cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
        uml_use_case_lines::pressed(cx, press)
    }

    fn line_start_problem(&self, cx: &CtxRef, store: &Store, _: &'static str, element: Option<Obj>) -> Option<String> {
        uml_use_case_lines::start_problem(cx, store, element)
    }

    fn live_line(&self, cx: &CtxRef, paint: &Painter, p: &Palette, view: View, from_node: Uuid, pointer: egui::Pos2, target: Option<Rect>) {
        uml_use_case_lines::live_line(cx, paint, p, view, from_node, pointer, target);
    }

    fn hint_bar(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) {
        if let Some([main, keys]) = uml_use_case_lines::drag_words(&cx.cx_ref()) {
            crate::uml_nary::draw_hint(cx, ui, p, r, below, &main, &keys);
        }
    }

    fn connect(&self, cx: &mut Ctx, _: &'static str, d: Obj, from_node: Uuid, to_node: Uuid) {
        uml_use_case_lines::draw(cx, d, from_node, Some(to_node));
    }

    fn connect_to_new(&self, cx: &mut Ctx, _: &'static str, d: Obj, from_node: Uuid, _: f64, _: f64) {
        uml_use_case_lines::draw(cx, d, from_node, None);
    }

    fn reconnects(&self, store: &Store, line: Obj) -> Option<String> {
        Some(uml_use_case_lines::moves_onto(store, line))
    }

    fn reconnect(&self, cx: &mut Ctx, element: Uuid, source: bool, to_node: Uuid, at: archforge_engine::Revision) {
        uml_relate::reconnect(cx, element, source, to_node, at);
    }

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
