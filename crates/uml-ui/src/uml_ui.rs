use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::screens::ScreensPart;
use archforge_uml::commands::{classifiers, package_of, packages};
use egui::Rect;
use serde_json::json;

use crate::uml_classifier::Classifier;
use crate::uml_panel::{MemberKind, member_of};
use crate::uml_relate::{On, relation_row};
use crate::uml_state::{uml, uml_mut};
use crate::uml_use_case::UmlUseCaseKind;
use crate::ux::{Palette, icons};
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::cx::{Ctx, CtxRef, Request};
use archforge_shell_api::editing::Action;
use archforge_shell_api::explorer::{Taken, fresh_name};
use archforge_shell_api::i18n::{Rows, fmt, tr, tr_ctx, trn};
use archforge_shell_api::kinds::{DiagramKind, Home, KindTool, MenuRow, ModelRow, Press, ToolUse};
use archforge_shell_api::notation_ui::{
    Added, Agent, ChatKind, Detail, EndedText, Entry, Layer, NotationState, NotationUi, Offer, Overlaid, Problem, Removal, Row, Subject, Tree, Words,
};

fn class(store: &Store, o: Obj) -> Option<archforge_mof::ClassId> {
    store.class_of(o).ok()
}

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

fn classifier(store: &Store, o: Obj) -> bool {
    class(store, o).is_some_and(archforge_uml::is_classifier)
}

fn has_member_kinds(store: &Store, o: Obj) -> bool {
    Classifier::of(store, o).is_none_or(|k| k.has_members())
}

fn shown_classifiers(store: &Store, package: Obj) -> Vec<Obj> {
    classifiers(store, package).into_iter().filter(|c| !archforge_uml::members::is_built_in(store, *c)).collect()
}

fn is_enumeration(store: &Store, o: Obj) -> bool {
    class(store, o) == Some(archforge_uml::ENUMERATION)
}

fn enumeration_at(store: &Store, o: Obj) -> Option<Obj> {
    if is_enumeration(store, o) {
        return Some(o);
    }
    member_of(store, o).filter(|(_, kind)| *kind == MemberKind::Literal).map(|(e, _)| e)
}

fn owner_of(store: &Store, o: Obj) -> Option<Obj> {
    member_of(store, o).map(|(c, _)| c)
}

fn constraint_context(store: &Store, o: Obj) -> Option<Obj> {
    archforge_uml::constraints::is_constraint(store, o).then(|| archforge_uml::constraints::context_of(store, o)).flatten()
}

pub struct UmlKind;

const CLASSIFIER_TOOL: KindTool = KindTool {
    key: crate::uml_classifier::TOOL,
    icon: &icons::TOOL_CLASS,
    hint: "Class",
    use_: ToolUse::Place,
    chevron: Some((crate::uml_classifier::KINDS, "Classifier kinds")),
    also: &[],
    wide: false,
};
const PACKAGE_TOOL: KindTool =
    KindTool { key: "package", icon: &icons::PACKAGE, hint: "Package", use_: ToolUse::Place, chevron: None, also: &[], wide: false };
pub(crate) const RELATIONSHIP_TOOL: KindTool = KindTool {
    key: crate::uml_relate::TOOL,
    icon: &icons::TOOL_RELATIONSHIP,
    hint: "Relationship",
    use_: ToolUse::Connect,
    chevron: Some((crate::uml_relate::KINDS, "Relationship kinds")),
    also: &[],
    wide: true,
};

const OBJECT_TOOL: KindTool =
    KindTool { key: crate::uml_objects::TOOL, icon: &icons::OBJECT, hint: "Object", use_: ToolUse::Place, chevron: None, also: &[], wide: false };

const LINK_TOOL: KindTool =
    KindTool { key: crate::uml_link_draw::TOOL, icon: &icons::LINK, hint: "Link", use_: ToolUse::Connect, chevron: None, also: &[], wide: false };

const TOOLS: &[KindTool] = &[CLASSIFIER_TOOL, PACKAGE_TOOL, RELATIONSHIP_TOOL, OBJECT_TOOL, LINK_TOOL];
const CLASS_TOOLS: &[KindTool] =
    &[KindTool { also: &[OBJECT_TOOL], ..CLASSIFIER_TOOL }, PACKAGE_TOOL, KindTool { also: &[LINK_TOOL], ..RELATIONSHIP_TOOL }];
const PACKAGE_TOOLS: &[KindTool] = &[PACKAGE_TOOL, RELATIONSHIP_TOOL];
const OBJECT_TOOLS: &[KindTool] = &[OBJECT_TOOL, LINK_TOOL, CLASSIFIER_TOOL];

macro_rules! classifier_row {
    ($id:literal, $kind:ident) => {
        ModelRow {
            key: $id,
            word: || Classifier::$kind.word(),
            tool: Tool::Place(crate::uml_classifier::TOOL),
            choice: Some(|states| {
                if let Some(uml) = crate::uml_state::uml_mut(states) {
                    uml.classifier = Classifier::$kind;
                }
            }),
        }
    };
}

static MENU_ROWS: &[&[ModelRow]] = &[
    &[
        classifier_row!("model.class", Class),
        classifier_row!("model.interface", Interface),
        classifier_row!("model.enumeration", Enumeration),
        classifier_row!("model.data-type", DataType),
        classifier_row!("model.primitive-type", PrimitiveType),
        ModelRow { key: "model.package", word: || tr("Package"), tool: Tool::Place("package"), choice: None },
        ModelRow { key: "model.object", word: || tr("Object"), tool: Tool::Place(crate::uml_objects::TOOL), choice: None },
        ModelRow { key: "model.object-link", word: || tr("Link"), tool: Tool::Connect(crate::uml_link_draw::TOOL), choice: None },
    ],
    &[
        relation_row!(Structure, "model.relate.association", Association),
        relation_row!(Structure, "model.relate.directed", Directed),
        relation_row!(Structure, "model.relate.aggregation", Aggregation),
        relation_row!(Structure, "model.relate.composition", Composition),
        relation_row!(Structure, "model.relate.generalization", Generalization),
        relation_row!(Structure, "model.relate.dependency", Dependency),
    ],
    &[
        relation_row!(Structure, "model.relate.realization", Realization),
        relation_row!(Structure, "model.relate.association-class", AssociationClass),
    ],
    &[relation_row!(Structure, "model.relate.n-ary", NAry), relation_row!(Structure, "model.relate.template-binding", TemplateBinding)],
    &[
        relation_row!(Structure, "model.relate.package-import", PackageImport),
        relation_row!(Structure, "model.relate.package-access", PackageAccess),
        relation_row!(Structure, "model.relate.package-merge", PackageMerge),
    ],
];

impl DiagramKind for UmlKind {
    fn kind(&self) -> &'static str {
        archforge_uml::STRUCTURE_DIAGRAM
    }

    fn types(&self) -> &'static [archforge_shell_api::kinds::DiagramType] {
        &crate::uml_diagram_types::TYPES
    }

    fn tools(&self) -> &'static [KindTool] {
        TOOLS
    }

    fn tools_for(&self, ty: Option<&archforge_shell_api::kinds::DiagramType>) -> &'static [KindTool] {
        match ty.map(|t| t.key) {
            Some(archforge_uml::PACKAGE_DIAGRAM_TYPE) => PACKAGE_TOOLS,
            Some(archforge_uml::OBJECT_DIAGRAM_TYPE) => OBJECT_TOOLS,
            _ => CLASS_TOOLS,
        }
    }

    fn row_face(&self, paint: &egui::Painter, p: &Palette, key: &str, at: egui::Pos2, ink: crate::ux::Colour) -> Option<f32> {
        let icon = |icon: &crate::ux::Icon| {
            crate::ux::icon_mid(paint, at + egui::vec2(8.0, 0.0), icon, ink);
            16.0
        };
        if key == "model.package" {
            return Some(icon(&icons::PACKAGE));
        }
        if key == "model.object" {
            return Some(icon(&icons::OBJECT));
        }
        if key == "model.object-link" {
            return Some(icon(&icons::LINK));
        }
        if let Some(kind) = Classifier::ALL.into_iter().find(|k| key.strip_prefix("model.") == Some(k.key())) {
            return Some(icon(kind.icon()));
        }
        crate::uml_relate::row_face(paint, p, key, at, ink)
    }

    fn menu_rows(&self) -> &'static [&'static [ModelRow]] {
        MENU_ROWS
    }

    fn word(&self) -> String {
        tr("UML structure diagram")
    }

    fn group_word(&self) -> String {
        tr("UML structure diagrams")
    }

    fn description(&self) -> String {
        tr("Classes, packages and the relationships between them.")
    }

    fn new_word(&self) -> String {
        tr("New UML structure diagram")
    }

    fn sketch(&self, paint: &egui::Painter, p: &crate::ux::Palette, r: egui::Rect) {
        use egui::{Stroke, StrokeKind, pos2, vec2};
        let at = |x: f32, y: f32| r.center() + vec2(x - 74.0, y - 50.0);
        let order = egui::Rect::from_min_size(at(0.0, 14.0), vec2(64.0, 70.0));
        let customer = egui::Rect::from_min_size(at(84.0, 26.0), vec2(64.0, 46.0));
        for (card, name, rule) in [(order, tr("Order"), 22.0), (customer, tr("Customer"), 20.0)] {
            paint.rect_filled(card, 5.0, p.surface);
            paint.rect_stroke(card, 5.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
            crate::ux::text(paint, card.min + vec2(6.0, 4.0), &name, crate::ux::types::TINY, p.text, Some(card.width() - 8.0));
            paint.line_segment([pos2(card.left(), card.top() + rule), pos2(card.right(), card.top() + rule)], Stroke::new(1.0, p.border));
        }
        paint.line_segment([pos2(order.left(), order.top() + 44.0), pos2(order.right(), order.top() + 44.0)], Stroke::new(1.0, p.border));
        for (y, w) in [(28.0, 46.0), (35.0, 34.0), (51.0, 40.0)] {
            paint.rect_filled(egui::Rect::from_min_size(order.min + vec2(6.0, y), vec2(w, 3.0)), 1.5, p.text_muted);
        }
        paint.line_segment([pos2(order.right(), r.center().y - 1.0), pos2(customer.left(), r.center().y - 1.0)], Stroke::new(1.2, p.text_secondary));
    }

    fn icon(&self) -> &'static crate::ux::Icon {
        &icons::CLASS_DIAGRAM
    }

    fn owner_word(&self) -> String {
        tr("Package")
    }

    fn new_owner(&self) -> String {
        tr("New package")
    }

    fn new_owner_in(&self, store: &Store) -> String {
        home_name(store).unwrap_or_else(|| self.new_owner())
    }

    fn home(&self, store: &Store) -> Option<Home> {
        Some(archforge_uml::commands::root_package(store).map_or(Home::ToMake, Home::Made))
    }

    fn owners(&self, store: &Store) -> Vec<Obj> {
        archforge_uml::commands::all_packages(store)
    }

    fn owner_of(&self, store: &Store, selected: Obj) -> Option<Obj> {
        if class(store, selected) == Some(archforge_uml::PACKAGE) { Some(selected) } else { package_of(store, selected) }
    }

    fn add_owner(&self, cx: &mut Ctx, name: &str) -> Result<String, String> {
        let Some((command, params)) = cx.session.as_ref().map(|s| new_package(s.doc(), name)) else {
            return Err(tr("The model could not be opened"));
        };
        let made = archforge_shell_api::panels::run_cx(cx, command, params);
        made.map(|v| v.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    }

    fn takes_part(&self, store: &Store, element: Obj) -> bool {
        classifier(store, element) || class(store, element) == Some(archforge_uml::PACKAGE) || crate::uml_objects::is_object(store, element)
    }

    fn place(&self, cx: &mut Ctx, tool: &'static str, d: Obj, x: f64, y: f64) {
        if tool == "package" {
            place_package(cx, d, x, y);
            return;
        }
        if tool == crate::uml_objects::TOOL {
            crate::uml_objects::place_object(cx, d, x, y);
            return;
        }
        cx.canvas.notice = None;
        let Some(session) = cx.session.as_mut() else { return };
        let store = session.doc();
        let Some(package) = store.get(d, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref()) else {
            cx.canvas.notice = Some(tr("The diagram is of no package"));
            return;
        };
        let (Ok(package_id), Ok(diagram_id)) = (store.uuid(package), store.uuid(d)) else {
            cx.canvas.notice = Some(tr("The diagram is of no package"));
            return;
        };
        let kind = uml(cx.notation_states).map(|uml| uml.classifier).unwrap_or_default();
        let Some(name) = fresh_name(kind.stem(), archforge_uml::names::classifiers(store, package).into_iter().map(|c| name(store, c)), false) else {
            cx.canvas.notice = Some(tr("No free name is left"));
            return;
        };
        let (w, h) = kind.size();
        let (px, py) = ((x - w / 2.0).round(), (y - h / 2.0).round());
        let name_for_batch = name.clone();
        let out = session.batch(&kind.add_step(), |b| {
            let c = b.execute(kind.add_command(), &json!({ "package": package_id.to_string(), "name": name_for_batch }))?;
            let class = c.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
            b.execute("diagram.place", &json!({ "diagram": diagram_id.to_string(), "element": class, "x": px, "y": py, "width": w, "height": h }))?;
            Ok(())
        });
        match out {
            Ok(o) => {
                let id_at = |i: usize| o.value.get(i).and_then(|v| v.get("id")).and_then(|v| v.as_str()).and_then(Uuid::parse);
                if let (Some(class), Some(node)) = (id_at(0), id_at(1)) {
                    let _ = archforge_shell_api::panels::run_cx(cx, "view.select", json!({ "ids": [class.to_string()] }));
                    cx.canvas.rename = Some(archforge_shell_api::editing::NodeRename::new(node, class, name));
                    cx.canvas.focused = true;
                }
                cx.canvas.tool = archforge_shell_api::canvas::Tool::Select;
            }
            Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
        }
    }

    fn tool_face(&self, cx: &CtxRef, paint: &egui::Painter, p: &Palette, key: &str, b: Rect, ink: crate::ux::Colour, active: bool) -> bool {
        match key {
            crate::uml_classifier::TOOL => crate::uml_classifier::tool_face(cx, paint, b, ink),
            crate::uml_relate::TOOL => crate::uml_relate::tool_face(On::Structure, cx, paint, p, b, ink, active),
            _ => return false,
        }
        true
    }

    fn tool_hint(&self, cx: &CtxRef, key: &str) -> Option<String> {
        match key {
            crate::uml_classifier::TOOL => Some(uml(cx.notation_states).map(|uml| uml.classifier).unwrap_or_default().word()),
            crate::uml_relate::TOOL => crate::uml_relate::tool_hint(On::Structure, cx),
            _ => None,
        }
    }

    fn line_start_problem(&self, cx: &CtxRef, store: &Store, tool: &'static str, element: Option<Obj>) -> Option<String> {
        let element = element?;
        match tool {
            crate::uml_relate::TOOL => crate::uml_relate::start_problem(cx, store, element),
            crate::uml_link_draw::TOOL => crate::uml_link_draw::start_problem(store, element),
            _ => None,
        }
    }

    fn popover(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, chevron: Rect, key: &str) {
        let ty = archforge_shell_api::kinds::active_type(&[&UmlKind], cx.canvas, cx.session.as_ref());
        let tool = self.tools_for(ty).iter().find(|t| t.chevron.is_some_and(|(opens, _)| opens == key));
        let also = tool.map_or(&[][..], |t| t.also);
        if key == crate::uml_classifier::KINDS {
            crate::uml_classifier::popover(cx, ui, p, r, chevron, also);
        } else {
            crate::uml_relate::popover(On::Structure, cx, ui, p, r, chevron, also);
        }
    }

    fn connect(&self, cx: &mut Ctx, tool: &'static str, d: Obj, from_node: Uuid, to_node: Uuid) {
        if tool == crate::uml_link_draw::TOOL {
            crate::uml_link_draw::connect(cx, d, from_node, to_node);
        } else {
            crate::uml_relate::connect(cx, d, from_node, to_node);
        }
    }

    fn reuse(&self, cx: &mut Ctx, chooser: archforge_shell_api::relationship_reuse::Chooser, chosen: Uuid) {
        crate::uml_relate::choose(cx, chooser, chosen);
    }

    fn reuse_detail(&self, store: &Store, kind: &'static str, id: Uuid) -> Option<Vec<String>> {
        crate::uml_relate::detail_now(store, kind, id)
    }

    fn connect_to_new(&self, cx: &mut Ctx, tool: &'static str, d: Obj, from_node: Uuid, x: f64, y: f64) {
        if tool == crate::uml_link_draw::TOOL {
            crate::uml_link_draw::dropped_on_nothing(cx);
        } else {
            crate::uml_relate::connect_to_new(cx, d, from_node, x, y);
        }
    }

    fn reconnects(&self, store: &Store, element: Obj) -> Option<String> {
        Some(moves_end(store, element))
    }

    fn reconnect(&self, cx: &mut Ctx, element: Uuid, source: bool, to_node: Uuid, at: archforge_engine::Revision) {
        crate::uml_relate::reconnect(cx, element, source, to_node, at);
    }

    fn rename(&self, cx: &mut Ctx, element: Uuid, name: &str) -> Result<(), String> {
        let store = cx.session.as_ref().map(|s| s.doc());
        let (cmd, key) = match store.and_then(|st| st.by_uuid(element).map(|o| (st, o))) {
            Some((st, o)) if class(st, o) == Some(archforge_uml::PACKAGE) => ("uml.package.rename", "package"),
            Some((st, o)) if crate::uml_objects::is_object(st, o) => ("uml.object.rename", "object"),
            Some((st, o)) => Classifier::of(st, o).unwrap_or_default().rename_command(),
            None => Classifier::Class.rename_command(),
        };
        archforge_shell_api::panels::run_cx(cx, cmd, json!({ key: element.to_string(), "name": name })).map(|_| ())
    }

    fn name_field(&self, paint: &egui::Painter, store: &Store, node: Obj, rect: Rect, text: &str, z: f32) -> Option<(Rect, crate::ux::Type)> {
        crate::uml_package::name_field(paint, store, node, rect, text, z)
    }

    fn deletes(&self, store: &Store, element: Obj) -> bool {
        classifier(store, element)
            || matches!(class(store, element), Some(c) if c == archforge_uml::PACKAGE || c == archforge_uml::CONSTRAINT)
            || crate::uml_nary::is_diamond(store, element)
            || crate::uml_objects::is_object(store, element)
    }

    fn renames_in_place(&self, store: &Store, element: Obj) -> bool {
        class(store, element) == Some(archforge_uml::PACKAGE) || crate::uml_objects::is_object(store, element)
    }

    fn opens_on_double_click(&self, store: &Store, element: Obj) -> bool {
        crate::uml_constraint_draw::opens_on_double_click(store, element)
    }

    fn open(&self, cx: &mut Ctx, element: Uuid, row: Option<usize>) {
        let context = cx.session.as_ref().and_then(|s| {
            let store = s.doc();
            let c = store.by_uuid(element).filter(|c| archforge_uml::constraints::is_constraint(store, *c))?;
            store.uuid(archforge_uml::constraints::context_of(store, c)?).ok()
        });
        if let Some(context) = context {
            let _ = archforge_shell_api::panels::run_cx(cx, "view.select", json!({ "ids": [element.to_string()] }));
            cx.requests.push(Request::ShowPanel(archforge_shell_api::state::Panel::Properties));
            crate::uml_constraints::open(cx, context, Some(element));
            return;
        }
        if cx.session.as_ref().is_some_and(|s| s.doc().by_uuid(element).is_some_and(|e| !has_member_kinds(s.doc(), e))) {
            return;
        }
        let enumeration = cx.session.as_ref().is_some_and(|s| s.doc().by_uuid(element).is_some_and(|e| is_enumeration(s.doc(), e)));
        let member = row.and_then(|row| {
            let store = cx.session.as_ref()?.doc();
            let c = store.by_uuid(element)?;
            if enumeration {
                return Some((MemberKind::Literal, store.uuid(*archforge_uml::commands::literals(store, c).get(row)?).ok()?));
            }
            let attributes = archforge_uml::members::attributes(store, c);
            let (kind, o) = match attributes.get(row) {
                Some(a) => (MemberKind::Attribute, *a),
                None => (MemberKind::Operation, *archforge_uml::members::operations(store, c).get(row - attributes.len())?),
            };
            Some((kind, store.uuid(o).ok()?))
        });
        let new = if enumeration { MemberKind::Literal } else { MemberKind::Attribute };
        let (kind, target) = member.map_or((new, None), |(kind, id)| (kind, Some(id)));
        if crate::uml_inline::open(cx, element, kind, target) {
            return;
        }
        let _ = archforge_shell_api::panels::run_cx(cx, "view.select", json!({ "ids": [element.to_string()] }));
        cx.requests.push(Request::ShowPanel(archforge_shell_api::state::Panel::Properties));
        crate::uml_panel::open(cx, element, kind, target);
    }

    fn adorner(&self, store: &Store, element: Obj) -> Option<(&'static str, &'static str)> {
        if !classifier(store, element) || !has_member_kinds(store, element) {
            return None;
        }
        Some(if is_enumeration(store, element) { ("add-literal", "Add literal") } else { ("add-attribute", "Add attribute") })
    }

    fn open_second(&self, cx: &mut Ctx, element: Uuid) {
        if cx.session.as_ref().is_some_and(|s| s.doc().by_uuid(element).is_some_and(|e| is_enumeration(s.doc(), e))) {
            return;
        }
        if !crate::uml_inline::open(cx, element, MemberKind::Operation, None) {
            let _ = archforge_shell_api::panels::run_cx(cx, "view.select", json!({ "ids": [element.to_string()] }));
            cx.requests.push(Request::ShowPanel(archforge_shell_api::state::Panel::Properties));
            crate::uml_panel::open(cx, element, MemberKind::Operation, None);
        }
    }

    fn card_controls(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, clip: Rect, rect: Rect, element: Uuid) {
        crate::uml_inline::add_buttons(cx, ui, p, clip, rect, element);
    }

    fn menu(&self, store: &Store, element: Obj, mac: bool) -> Option<Vec<MenuRow>> {
        if !classifier(store, element) {
            return None;
        }
        let row = self.adorner(store, element).map(|(_, label)| MenuRow {
            key: "add-row",
            label,
            keys: archforge_shell_api::editing::new_row_keys(mac),
            live: true,
            first: false,
            run: |cx, menu| UmlKind.open(cx, menu.element, None),
        });
        Some(row.into_iter().collect())
    }

    fn pointer(&self, cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
        crate::uml_nary::pointer(cx, press).or_else(|| crate::uml_link_draw::pointer(cx, press))
    }

    fn secondary_click(&self, _cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
        crate::uml_nary::secondary_click(press).or_else(|| crate::uml_sets::secondary_click(press))
    }

    fn keys(&self, cx: &mut Ctx, ui: &egui::Ui, d: Obj) -> bool {
        crate::uml_nary::keys(cx, ui, d) || crate::uml_link_draw::keys(cx, ui)
    }

    fn popover_takes_keys(&self, key: &str) -> bool {
        crate::uml_classifier::takes_keys(key)
    }

    fn also_selects(&self, store: &Store, lines: &[Obj]) -> Vec<Obj> {
        crate::uml_sets::sets_of_lines(store, lines)
    }

    fn drop(&self, cx: &mut Ctx, d: Obj, element: Uuid, at: (f64, f64)) {
        cx.canvas.notice = None;
        let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
        if store.by_uuid(element).is_some_and(|o| class(store, o) == Some(archforge_uml::PACKAGE)) {
            drop_package(cx, d, element, at);
            return;
        }
        if let Some(o) = store.by_uuid(element).filter(|o| crate::uml_objects::is_object(store, *o)) {
            crate::uml_objects::drop_object(cx, d, o, at);
            return;
        }
        if let Some(s) = store.by_uuid(element).filter(|o| archforge_uml::profiles::is_stereotype(store, *o)) {
            crate::uml_profiles::drop_stereotype(cx, d, s, at);
            return;
        }
        let Some((c, kind)) = store.by_uuid(element).and_then(|c| Some((c, Classifier::of(store, c)?))) else { return };
        if archforge_shell_api::editing::on_diagram(store, d, c) {
            cx.canvas.notice = Some(tr("Already on this diagram"));
            return;
        }
        let notation = archforge_uml::UmlNotation;
        let links: Vec<Obj> = store
            .alive()
            .filter(|l| class(store, *l).is_some_and(archforge_uml::is_relationship))
            .filter(|l| *l == c || archforge_diagram::Notation::ends(&notation, store, *l).is_some_and(|(a, b)| a == c || b == c))
            .filter(|l| archforge_diagram::views_of(store, *l).1.iter().all(|e| archforge_diagram::diagram_of(store, *e) != Some(d)))
            .chain(store.alive().filter(|e| {
                archforge_uml::nary::leg_ends(store, *e).is_some_and(|(a, t)| t == c && archforge_shell_api::editing::on_diagram(store, d, a))
                    && archforge_diagram::views_of(store, *e).1.iter().all(|l| archforge_diagram::diagram_of(store, *l) != Some(d))
            }))
            .collect();
        let (width, _) = kind.size();
        archforge_shell_api::editing::place_with_lines_cx(
            cx,
            d,
            c,
            at,
            Some((width, content_height(store, c))),
            &links,
            &notation,
            &kind.place_step(),
        );
    }

    fn effective(&self) -> Option<&'static dyn archforge_shell_api::effective::EffectiveContents> {
        Some(&crate::effective::VIEW)
    }

    fn before_draw(&self, cx: &mut Ctx, ui: &egui::Ui, r: Rect, d: Obj) {
        crate::uml_package_nav::before_draw(cx, ui, r, d);
    }

    fn after_draw(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, d: Obj, corner: Option<Rect>) -> f32 {
        crate::uml_package_nav::after_draw(cx, ui, p, r, d, corner)
    }

    fn line_start(&self, d: &archforge_shell_api::canvas::Drawing<'_>, source: Obj, tip: egui::Pos2, next: egui::Pos2) -> Option<egui::Pos2> {
        crate::uml_nary::leg_start(d.store, source, || d.node_rect(source), tip, next)
    }

    fn line_ends(
        &self,
        paint: &egui::Painter,
        d: &archforge_shell_api::canvas::Drawing<'_>,
        line: &archforge_shell_api::kinds::LineEnds<'_>,
        points: &mut [egui::Pos2],
        registry: &mut archforge_shell_api::widgets::Registry,
        ui: &egui::Ui,
    ) -> Vec<egui::Shape> {
        crate::uml_adornments::qualifier_boxes(paint, d, line, points, registry, ui)
    }

    fn line_extras(
        &self,
        paint: &egui::Painter,
        d: &archforge_shell_api::canvas::Drawing<'_>,
        line: &archforge_shell_api::kinds::LineDrawn<'_>,
        registry: &mut archforge_shell_api::widgets::Registry,
        ui: &egui::Ui,
    ) -> Option<Rect> {
        crate::uml_relate::line_with_card_extras(paint, d, line, registry, ui)
    }

    fn line_caption(
        &self,
        paint: &egui::Painter,
        d: &archforge_shell_api::canvas::Drawing<'_>,
        line: &archforge_shell_api::kinds::LineDrawn<'_>,
        name: Option<Rect>,
        registry: &mut archforge_shell_api::widgets::Registry,
        ui: &egui::Ui,
    ) {
        crate::uml_adornments::stereotypes(paint, d, line, name, registry, ui);
    }

    fn draw_links(
        &self,
        paint: &egui::Painter,
        d: &archforge_shell_api::canvas::Drawing<'_>,
        _: &mut archforge_shell_api::widgets::Registry,
        _: &egui::Ui,
    ) {
        crate::uml_constraint_draw::draw_links(paint, d);
    }

    fn draw_extras(
        &self,
        paint: &egui::Painter,
        d: &archforge_shell_api::canvas::Drawing<'_>,
        registry: &mut archforge_shell_api::widgets::Registry,
        ui: &egui::Ui,
    ) -> Vec<archforge_shell_api::kinds::ExtraLabel> {
        crate::uml_sets::draw_sets(paint, d, registry, ui)
    }

    fn draw_card(
        &self,
        paint: &egui::Painter,
        d: &archforge_shell_api::canvas::Drawing<'_>,
        card: &archforge_shell_api::kinds::CardDrawn<'_>,
        registry: &mut archforge_shell_api::widgets::Registry,
        ui: &egui::Ui,
    ) -> bool {
        crate::uml_package::draw_card(paint, d, card, registry, ui)
            || crate::uml_nary::draw_card(paint, d, card)
            || crate::uml_constraint_draw::draw_card(paint, d, card)
    }

    fn card_extras(
        &self,
        paint: &egui::Painter,
        d: &archforge_shell_api::canvas::Drawing<'_>,
        card: &archforge_shell_api::kinds::CardDrawn<'_>,
        registry: &mut archforge_shell_api::widgets::Registry,
        ui: &egui::Ui,
    ) {
        crate::uml_adornments::signature(paint, d, card, registry, ui);
    }

    fn place_label(&self, cx: &mut Ctx, d: Obj, element: Uuid, x: f64, y: f64) {
        crate::uml_sets::place_label(cx, d, element, x, y);
    }

    fn hint_bar(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) {
        crate::uml_nary::hint_bar(cx, ui, p, r, below);
        crate::uml_link_draw::hint_bar(cx, ui, p, r, below);
    }
}

pub(crate) fn home_name(store: &Store) -> Option<String> {
    if archforge_uml::commands::root_package(store).is_some() {
        return None;
    }
    let project = archforge_uml::commands::model(store).map(|m| archforge_core::name_of(store, m)).ok();
    Some(project.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| tr("Model")))
}

pub(crate) fn new_package(store: &Store, name: &str) -> (&'static str, serde_json::Value) {
    if archforge_uml::commands::root_package(store).is_some() { ("uml.package.add", json!({ "name": name })) } else { ("uml.model.root", json!({})) }
}

pub(crate) fn moves_end(store: &Store, element: Obj) -> String {
    if crate::uml_link_draw::link_shown(store, element).is_some() {
        tr("Drag onto another object to move this end")
    } else {
        tr("Drag onto another class to move this end")
    }
}

fn place_package(cx: &mut Ctx, d: Obj, x: f64, y: f64) {
    cx.canvas.notice = None;
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    let Some(parent) = store.get(d, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref()) else {
        cx.canvas.notice = Some(tr("The diagram is of no package"));
        return;
    };
    let (Ok(parent_id), Ok(diagram_id)) = (store.uuid(parent), store.uuid(d)) else { return };
    let taken = archforge_uml::commands::subpackages(store, parent).into_iter().map(|p| name(store, p));
    let Some(package_name) = fresh_name("Package", taken, false) else {
        cx.canvas.notice = Some(tr("No free name is left"));
        return;
    };
    let (w, h) = archforge_uml::PACKAGE_SIZE;
    let (px, py) = ((x - w / 2.0).round(), (y - h / 2.0).round());
    let for_batch = package_name.clone();
    let out = session.batch(&tr("Add package"), |b| {
        let made = b.execute("uml.package.add", &json!({ "name": for_batch, "parent": parent_id.to_string() }))?;
        let package = made.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
        b.execute("diagram.place", &json!({ "diagram": diagram_id.to_string(), "element": package, "x": px, "y": py, "width": w, "height": h }))?;
        b.execute("diagram.add", &json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": package, "name": for_batch }))?;
        Ok(())
    });
    match out {
        Ok(o) => {
            let id_at = |i: usize| o.value.get(i).and_then(|v| v.get("id")).and_then(|v| v.as_str()).and_then(Uuid::parse);
            if let (Some(package), Some(node)) = (id_at(0), id_at(1)) {
                let _ = archforge_shell_api::panels::run_cx(cx, "view.select", json!({ "ids": [package.to_string()] }));
                cx.canvas.rename = Some(archforge_shell_api::editing::NodeRename::new(node, package, package_name));
                cx.canvas.focused = true;
            }
            cx.canvas.tool = archforge_shell_api::canvas::Tool::Select;
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}

fn drop_package(cx: &mut Ctx, d: Obj, element: Uuid, at: (f64, f64)) {
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    let Some(package) = store.by_uuid(element) else { return };
    if archforge_shell_api::editing::on_diagram(store, d, package) {
        cx.canvas.notice = Some(tr("Already on this diagram"));
        return;
    }
    let Ok(diagram_id) = store.uuid(d) else { return };
    let structure =
        |d: &Obj| store.get(*d, archforge_diagram::diagram::KIND).ok().is_some_and(|k| k.as_str() == Some(archforge_uml::STRUCTURE_DIAGRAM));
    let first = !archforge_diagram::views_of(store, package).0.iter().any(structure);
    let own: String = name(store, package).chars().take(archforge_diagram::rules::MAX_NAME).collect();
    let (w, h) = archforge_uml::PACKAGE_SIZE;
    let (px, py) = ((at.0 - w / 2.0).round(), (at.1 - h / 2.0).round());
    let out = session.batch(&tr("Place package"), |b| {
        b.execute(
            "diagram.place",
            &json!({ "diagram": diagram_id.to_string(), "element": element.to_string(), "x": px, "y": py, "width": w, "height": h }),
        )?;
        if first {
            b.execute("diagram.add", &json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": element.to_string(), "name": own }))?;
        }
        Ok(())
    });
    match out {
        Ok(_) => {
            let _ = archforge_shell_api::panels::run_cx(cx, "view.select", json!({ "ids": [element.to_string()] }));
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}

fn content_height(store: &Store, c: Obj) -> f64 {
    if class(store, c) == Some(archforge_uml::PRIMITIVE_TYPE) {
        return archforge_uml::PRIMITIVE_TYPE_SIZE.1;
    }
    if is_enumeration(store, c) {
        return literals_height(archforge_uml::commands::literals(store, c).len());
    }
    members_height(archforge_uml::members::attributes(store, c).len(), archforge_uml::members::operations(store, c).len())
}

pub fn literals_height(literals: usize) -> f64 {
    use archforge_shell_api::canvas::{CARD_FIRST_ROW, CARD_ROW};
    let slots = literals.max(1) as f64;
    (f64::from(CARD_FIRST_ROW) + f64::from(archforge_diagram::figure::CARD_FOOT) + slots * f64::from(CARD_ROW))
        .clamp(archforge_uml::CLASS_SIZE.1, archforge_diagram::rules::MAX_SIZE)
}

pub fn members_height(attributes: usize, operations: usize) -> f64 {
    use archforge_shell_api::canvas::{CARD_FIRST_ROW, CARD_ROW, COMPARTMENT_GAP};
    let rows = |n: usize| n.max(1) as f64;
    let slots = rows(attributes) + f64::from(COMPARTMENT_GAP) + rows(operations);
    (f64::from(CARD_FIRST_ROW) + f64::from(archforge_diagram::figure::CARD_FOOT) + slots * f64::from(CARD_ROW))
        .clamp(archforge_uml::CLASS_SIZE.1, archforge_diagram::rules::MAX_SIZE)
}

pub const UML: ScreensPart = ScreensPart { ui: &UmlUi, kinds: &[&UmlKind, &UmlUseCaseKind] };

pub struct UmlUi;

pub(crate) fn findings_at(store: &Store, at: archforge_engine::Revision) -> std::sync::Arc<[archforge_uml::findings::Finding]> {
    archforge_uml::findings::shared(store, at)
}

static CATALOGUES: &[Rows] = &[
    Rows { code: "en", catalogue: "uml/en.tsv", text: include_str!("i18n/uml/en.tsv") },
    Rows { code: "de", catalogue: "uml/de.tsv", text: include_str!("i18n/uml/de.tsv") },
    Rows { code: "es", catalogue: "uml/es.tsv", text: include_str!("i18n/uml/es.tsv") },
    Rows { code: "fr", catalogue: "uml/fr.tsv", text: include_str!("i18n/uml/fr.tsv") },
    Rows { code: "pt-PT", catalogue: "uml/pt-PT.tsv", text: include_str!("i18n/uml/pt-PT.tsv") },
    Rows { code: "ja", catalogue: "uml/ja.tsv", text: include_str!("i18n/uml/ja.tsv") },
    Rows { code: "zh-Hans", catalogue: "uml/zh-Hans.tsv", text: include_str!("i18n/uml/zh-Hans.tsv") },
];

impl NotationUi for UmlUi {
    fn metamodel(&self) -> u16 {
        archforge_uml::INDEX
    }

    fn is_top(&self, store: &Store, member: Obj) -> bool {
        class(store, member) == Some(archforge_uml::PACKAGE)
    }

    fn tree(&self, store: &Store, package: Obj, t: &Tree<'_>) -> Vec<Row> {
        package_rows(store, package, 0, t)
    }

    fn offers(&self, store: &Store, selection: Option<Obj>) -> Vec<Offer> {
        let offer = |key, word: String| Offer { key, word };
        match selection.and_then(|o| home_of(store, o)) {
            Some(_) => {
                let literal = selection.and_then(|o| enumeration_at(store, o)).map(|_| offer("literal", tr("Literal")));
                let mut out: Vec<Offer> = literal.into_iter().chain(Classifier::ALL.iter().map(|k| offer(k.key(), k.word()))).collect();
                out.push(offer(crate::uml_components::KIND, tr("Component")));
                out.push(offer(crate::uml_profiles::ACTOR_KIND, tr("Actor")));
                out.push(offer(crate::uml_use_cases::KIND, tr("Use case")));
                out.push(offer("object", tr("Object")));
                out.push(offer("package", tr("Package")));
                out
            }
            None => vec![offer("package", tr("Package"))],
        }
    }

    fn add(&self, cx: &mut Ctx, key: &str, sel: Option<Obj>) -> Option<Result<Added, String>> {
        let store = cx.session.as_ref()?.doc();
        let no_name = || Some(Err(tr("No free name is left")));
        let home = sel.and_then(|o| home_of(store, o));
        let mut parents: Vec<Uuid> = home.map(|h| chain(store, h)).unwrap_or_default().into_iter().filter_map(|p| store.uuid(p).ok()).collect();
        let out = match key {
            "literal" => {
                let e = sel.and_then(|o| enumeration_at(store, o))?;
                let taken = archforge_uml::commands::literals(store, e).into_iter().map(|l| name(store, l));
                let Some(name) = fresh_name("Literal", taken, false) else { return no_name() };
                let id = store.uuid(e).ok()?;
                parents.push(id);
                let edit = crate::uml_panel::MemberEdit { name, ..crate::uml_panel::edit_of(Some(store), id, MemberKind::Literal, None) };
                let (cmd, params) = crate::uml_panel::command_of(&edit);
                crate::uml_panel::write_in_sight(cx, &edit, cmd, params)
            }
            "package" => {
                let home = home.or_else(|| {
                    let root = archforge_uml::commands::root_package(store)?;
                    parents.extend(store.uuid(root).ok());
                    Some(root)
                });
                let siblings = home.map_or_else(|| packages(store), |h| archforge_uml::commands::subpackages(store, h));
                let Some(name) = fresh_name("Package", siblings.into_iter().map(|p| name(store, p)), false) else { return no_name() };
                let parent = home.and_then(|h| store.uuid(h).ok()).map(|u| u.to_string()).unwrap_or_default();
                archforge_shell_api::panels::run_cx(cx, "uml.package.add", json!({ "name": name, "parent": parent }))
            }
            crate::uml_components::KIND => {
                let package = home?;
                let Some(name) = crate::uml_components::free_name(store, package) else { return no_name() };
                let package_id = store.uuid(package).ok()?;
                parents.push(package_id);
                archforge_shell_api::panels::run_cx(cx, "uml.component.add", json!({ "package": package_id.to_string(), "name": name }))
            }
            crate::uml_profiles::ACTOR_KIND => {
                let package = home?;
                let Some(name) = crate::uml_actors::free_name(store, package) else { return no_name() };
                let package_id = store.uuid(package).ok()?;
                parents.push(package_id);
                archforge_shell_api::panels::run_cx(cx, "uml.actor.add", json!({ "package": package_id.to_string(), "name": name }))
            }
            crate::uml_use_cases::KIND => {
                let package = home?;
                let Some(name) = crate::uml_use_cases::free_name(store, package) else { return no_name() };
                let package_id = store.uuid(package).ok()?;
                parents.push(package_id);
                archforge_shell_api::panels::run_cx(cx, "uml.use-case.add", json!({ "owner": package_id.to_string(), "name": name }))
            }
            "object" => {
                let package_id = store.uuid(home?).ok()?;
                parents.push(package_id);
                archforge_shell_api::panels::run_cx(cx, "uml.object.add", json!({ "package": package_id.to_string() }))
            }
            key => {
                let kind = Classifier::ALL.into_iter().find(|k| k.key() == key)?;
                let package = home?;
                let Some(name) =
                    fresh_name(kind.stem(), archforge_uml::names::classifiers(store, package).into_iter().map(|c| name(store, c)), false)
                else {
                    return no_name();
                };
                let package_id = store.uuid(package).ok()?;
                parents.push(package_id);
                archforge_shell_api::panels::run_cx(cx, kind.add_command(), json!({ "package": package_id.to_string(), "name": name }))
            }
        };
        match out {
            Ok(out) => out.get("id").and_then(|v| v.as_str()).and_then(Uuid::parse).map(|id| Ok(Added { id, parents })),
            Err(e) => Some(Err(e)),
        }
    }

    fn rename(&self, store: &Store, obj: Obj) -> Option<(&'static str, &'static str)> {
        match class(store, obj)? {
            c if c == archforge_uml::PACKAGE => Some(("uml.package.rename", "package")),
            c if c == archforge_uml::ACTOR => Some(("uml.actor.rename", "actor")),
            c if c == archforge_uml::COMPONENT => Some(("uml.component.rename", "component")),
            c if c == archforge_uml::USE_CASE => Some(("uml.use-case.rename", "use_case")),
            c if c == archforge_uml::ENUMERATION_LITERAL => Some(("uml.literal.rename", "literal")),
            c if c == archforge_uml::GENERALIZATION_SET => Some(("uml.generalization-set.set", "set")),
            c if c == archforge_uml::PROFILE => Some(("uml.profile.rename", "profile")),
            c if c == archforge_uml::STEREOTYPE => Some(("uml.stereotype.set", "stereotype")),
            c if c == archforge_uml::INSTANCE_SPECIFICATION && crate::uml_objects::is_object(store, obj) => Some(("uml.object.rename", "object")),
            _ => Classifier::of(store, obj).map(Classifier::rename_command),
        }
    }

    fn rename_refusal(&self, store: &Store, obj: Obj, name: &str) -> Option<String> {
        let (e, kind) = member_of(store, obj).filter(|(_, k)| *k == MemberKind::Literal)?;
        let (Ok(class), Ok(target)) = (store.uuid(e), store.uuid(obj)) else { return None };
        let edit = crate::uml_panel::MemberEdit { name: name.to_string(), ..crate::uml_panel::edit_of(Some(store), class, kind, Some(target)) };
        crate::uml_panel::literal_refusal(store, &edit)
    }

    fn remove_refusal(&self, uis: &[&'static dyn NotationUi], store: &Store, obj: Obj) -> Option<String> {
        if let Some(why) = crate::uml_profiles::removal_refusal(uis, store, obj) {
            return Some(why);
        }
        if let Some(why) = crate::uml_objects::slot_refusal(store, obj) {
            return Some(why);
        }
        if archforge_uml::commands::root_package(store) == Some(obj) {
            return crate::uml_said::said(uis, &archforge_engine::Reason::RootPackageKept);
        }
        let package = class(store, obj) == Some(archforge_uml::PACKAGE);
        archforge_uml::members::removal_problem(store, obj)
            .filter(|_| package)
            .map(|_| tr("Types keeps the built-in types, so it stays while it holds them"))
    }

    fn consequences(&self, uis: &[&'static dyn NotationUi], store: &Store, taken: &Taken) -> Vec<String> {
        crate::uml_removal::consequences(uis, store, taken)
    }

    fn inside(&self, store: &Store, obj: Obj) -> Option<archforge_shell_api::notation_ui::Inside> {
        let inside = crate::uml_profiles::inside(store, obj).or_else(|| crate::uml_nesting::inside(store, obj));
        inside.or_else(|| crate::uml_use_cases::inside(store, obj))
    }

    fn add_inside(&self, cx: &mut Ctx, key: &str, obj: Obj) -> Option<Result<Uuid, String>> {
        if key == crate::uml_use_cases::KIND {
            return crate::uml_use_cases::add_inside(cx, obj);
        }
        let store = cx.session.as_ref()?.doc();
        if class(store, obj) == Some(archforge_uml::PACKAGE) || archforge_uml::profiles::is_profile(store, obj) {
            return crate::uml_profiles::add_inside(cx, key, obj);
        }
        crate::uml_nesting::add_inside(cx, key, obj)
    }

    fn has_children(&self, store: &Store, obj: Obj) -> bool {
        match class(store, obj) {
            Some(c) if c == archforge_uml::PACKAGE => {
                !shown_classifiers(store, obj).is_empty()
                    || !archforge_uml::commands::subpackages(store, obj).is_empty()
                    || !archforge_uml::profiles::profiles(store, obj).is_empty()
                    || !archforge_uml::actors::actors(store, obj).is_empty()
                    || !archforge_uml::components::components(store, obj).is_empty()
                    || !archforge_uml::use_cases::owned(store, obj).is_empty()
                    || !archforge_uml::objects::objects(store, obj).is_empty()
                    || !archforge_uml::links::links(store, obj).is_empty()
            }
            Some(c) if c == archforge_uml::INSTANCE_SPECIFICATION => {
                crate::uml_objects::is_object(store, obj) && crate::uml_objects::has_slots(store, obj)
            }
            Some(c) if c == archforge_uml::PROFILE => !archforge_uml::profiles::stereotypes(store, obj).is_empty(),
            Some(c) if c == archforge_uml::STEREOTYPE => !archforge_uml::profiles::properties(store, obj).is_empty(),
            Some(c) if archforge_uml::use_cases::is_owning_classifier(store, c) => has_members(store, obj),
            _ => false,
        }
    }

    fn foldable(&self, store: &Store, package: Obj) -> Vec<Obj> {
        let mut out = vec![package];
        let holders = [
            archforge_uml::actors::actors(store, package),
            archforge_uml::components::components(store, package),
            archforge_uml::use_cases::owned(store, package),
            classifiers(store, package),
        ];
        for c in holders.into_iter().flatten() {
            out.extend(std::iter::once(c).chain(archforge_uml::nesting::held_within(store, c)).filter(|c| has_members(store, *c)));
        }
        out.extend(archforge_uml::objects::objects(store, package).into_iter().filter(|o| crate::uml_objects::has_slots(store, *o)));
        for sub in archforge_uml::commands::subpackages(store, package) {
            out.extend(self.foldable(store, sub));
        }
        for profile in archforge_uml::profiles::profiles(store, package) {
            out.extend(crate::uml_profiles::foldable(store, profile));
        }
        out
    }

    fn parents(&self, store: &Store, obj: Obj) -> Vec<Obj> {
        if let Some(object) = archforge_uml::objects::object_of(store, obj) {
            let mut out = vec![object];
            out.extend(package_of(store, object).map(|p| chain(store, p)).unwrap_or_default());
            return out;
        }
        let mut out: Vec<Obj> = owner_of(store, obj).into_iter().collect();
        let first = out.first().copied().unwrap_or(obj);
        let profile = if archforge_uml::profiles::is_stereotype(store, first) {
            archforge_uml::profiles::profile_of(store, first)
        } else {
            Some(first).filter(|f| archforge_uml::profiles::is_profile(store, *f))
        };
        if let Some(p) = profile {
            if p != obj {
                out.push(p);
            }
            out.extend(archforge_uml::profiles::package_of(store, p).map(|pk| chain(store, pk)).unwrap_or_default());
            return out;
        }
        let start = out.first().copied().unwrap_or(obj);
        out.extend(archforge_uml::nesting::owner_chain(store, start).into_iter().rev());
        out.extend(archforge_uml::nesting::home_package(store, start).map(|h| chain(store, h)).unwrap_or_default());
        out
    }

    fn hands_up(&self, store: &Store, obj: Obj) -> bool {
        crate::uml_removal::hands_up(store, obj)
    }

    fn before_removal(&self, store: &Store, taken: &Taken) -> Removal {
        crate::uml_removal::before_removal(store, taken)
    }

    fn removed_text(&self, what: &str, removal: &Removal) -> String {
        crate::uml_sets::removed_text(what, &removal.went)
    }

    fn drop_on(&self, store: &Store, dragged: Obj, target: Obj) -> Option<(&'static str, serde_json::Value)> {
        if class(store, dragged)? == archforge_uml::USE_CASE {
            return crate::uml_move_use_case::drop_on(store, dragged, target);
        }
        let on_classifier = class(store, target).is_some_and(archforge_uml::is_classifier);
        let to = match class(store, target)? {
            c if c == archforge_uml::PACKAGE => target,
            _ if on_classifier => archforge_uml::nesting::home_package(store, target)?,
            _ => return None,
        };
        let id = |o: Obj| store.uuid(o).ok().map(|u| u.to_string());
        let here = |o: Obj| if on_classifier { archforge_uml::nesting::home_package(store, o) } else { package_of(store, o) };
        match class(store, dragged)? {
            c if archforge_uml::is_classifier(c) && here(dragged) != Some(to) => {
                let (cmd, key) = Classifier::of(store, dragged)?.move_command();
                Some((cmd, json!({ key: id(dragged)?, "package": id(to)? })))
            }
            c if c == archforge_uml::PACKAGE && package_of(store, dragged) != Some(to) => {
                Some(("uml.package.move", json!({ "package": id(dragged)?, "to": id(to)? })))
            }
            c if c == archforge_uml::ACTOR && package_of(store, dragged) != Some(to) => {
                Some(("uml.actor.move", json!({ "actor": id(dragged)?, "package": id(to)? })))
            }
            c if c == archforge_uml::COMPONENT && package_of(store, dragged) != Some(to) => {
                Some(("uml.component.move", json!({ "component": id(dragged)?, "package": id(to)? })))
            }
            _ if crate::uml_objects::is_object(store, dragged) && package_of(store, dragged) != Some(to) => {
                Some(("uml.object.move", json!({ "object": id(dragged)?, "package": id(to)? })))
            }
            _ => None,
        }
    }

    fn run_drop(&self, cx: &mut Ctx, cmd: &'static str, params: serde_json::Value) -> Result<(), String> {
        if cmd == crate::uml_move_use_case::COMMAND {
            crate::uml_move_use_case::dropped(cx, &params);
            return Ok(());
        }
        let moved = cx.session.as_ref().filter(|_| cmd == "uml.package.move").and_then(|s| {
            let store = s.doc();
            let of = |key: &str| store.by_uuid(Uuid::parse(params.get(key)?.as_str()?)?);
            Some((of("package")?, of("to")?))
        });
        match moved {
            Some((package, to)) => crate::uml_package_nav::move_package(cx, package, to),
            None => archforge_shell_api::panels::run_cx(cx, cmd, params).map(|_| ()),
        }
    }

    fn drop_refused(&self, store: &Store, dragged: Obj, target: Obj) -> bool {
        if class(store, dragged) == Some(archforge_uml::USE_CASE) {
            return crate::uml_move_use_case::drop_refused(store, dragged, target);
        }
        let to = match class(store, target) {
            Some(c) if c == archforge_uml::PACKAGE => target,
            Some(c) if archforge_uml::is_classifier(c) => match archforge_uml::nesting::home_package(store, target) {
                Some(p) => p,
                None => return false,
            },
            _ => return false,
        };
        class(store, dragged) == Some(archforge_uml::PACKAGE) && archforge_uml::commands::is_within(store, to, dragged)
    }

    fn entry(&self, store: &Store, o: Obj) -> Option<Entry> {
        match class(store, o)? {
            c if c == archforge_uml::PACKAGE => {
                let at = package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = Detail::new(tr("Package"), at);
                Some(Entry { icon: &icons::PACKAGE, order: 1, label: name(store, o), detail })
            }
            c if archforge_uml::is_classifier(c)
                && !archforge_uml::members::is_built_in(store, o)
                && !archforge_uml::templates::is_parameter_element(store, o)
                && !archforge_uml::profiles::in_library(store, o) =>
            {
                let kind = Classifier::of(store, o)?;
                let owners = archforge_uml::nesting::owner_chain(store, o);
                let detail = if owners.is_empty() {
                    Detail::new(kind.word(), package_of(store, o).map(|p| name(store, p)).unwrap_or_default())
                } else {
                    Detail { kind: kind.word(), way: owners.into_iter().map(|owner| name(store, owner)).collect(), sep: "::" }
                };
                Some(Entry { icon: kind.icon(), order: 2, label: name(store, o), detail })
            }
            c if c == archforge_uml::ACTOR => {
                Some(Entry { icon: &icons::ACTOR, order: 2, label: name(store, o), detail: crate::uml_actors::detail(store, o) })
            }
            c if c == archforge_uml::COMPONENT => {
                Some(Entry { icon: &icons::COMPONENT, order: 2, label: name(store, o), detail: crate::uml_components::detail(store, o) })
            }
            c if c == archforge_uml::USE_CASE => {
                Some(Entry { icon: &icons::USE_CASE_DIAGRAM, order: 2, label: name(store, o), detail: crate::uml_use_cases::detail(store, o) })
            }
            c if c == archforge_uml::PROFILE => {
                let at = archforge_uml::profiles::package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = Detail::new(tr_ctx("uml", "Profile"), at);
                Some(Entry { icon: &icons::PROFILE, order: 1, label: name(store, o), detail })
            }
            c if c == archforge_uml::STEREOTYPE => {
                let at = archforge_uml::profiles::profile_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = Detail::new(tr("Stereotype"), at);
                Some(Entry { icon: &icons::STEREOTYPE, order: 2, label: name(store, o), detail })
            }
            c if c == archforge_uml::GENERALIZATION_SET => {
                let at = package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = Detail::new(tr("Generalization set"), at);
                Some(Entry { icon: &icons::GENERALIZATION_SET, order: 3, label: name(store, o), detail })
            }
            c if c == archforge_uml::INSTANCE_SPECIFICATION && crate::uml_objects::is_object(store, o) => {
                let at = package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = Detail::new(tr("Object"), at);
                Some(Entry { icon: &icons::OBJECT, order: 4, label: archforge_uml::objects::header(store, o), detail })
            }
            c if c == archforge_uml::INSTANCE_SPECIFICATION && crate::uml_links::is_plain_link(store, o) => {
                let at = package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = Detail::new(tr_ctx("uml", "Link"), at);
                Some(Entry { icon: &icons::LINK, order: 5, label: archforge_uml::links::row_text(store, o), detail })
            }
            _ => None,
        }
    }

    fn shown(&self, store: &Store, o: Obj) -> Option<Obj> {
        if archforge_uml::generalization_sets::is_set(store, o) {
            return archforge_uml::generalization_sets::general_of(store, o);
        }
        if let Some(object) = archforge_uml::objects::object_of(store, o) {
            return Some(object);
        }
        let undrawn = |o: Obj| {
            let (_, lines, cards) = archforge_diagram::views_of(store, o);
            cards.is_empty() && lines.into_iter().all(|e| archforge_diagram::drawable(store, e).is_none())
        };
        if crate::uml_links::is_plain_link(store, o) || (archforge_uml::links::is_link_object(store, o) && undrawn(o)) {
            let named: Vec<Obj> = archforge_uml::links::link_ends(store, o).into_iter().filter_map(|(_, object)| object).collect();
            let carded = |x: &&Obj| !archforge_diagram::views_of(store, **x).2.is_empty();
            return named.iter().find(carded).or(named.first()).copied();
        }
        Some(owner_of(store, o).unwrap_or(o))
    }

    fn problems(&self, _: &[&'static dyn NotationUi], store: &Store, at: archforge_engine::Revision, out: &mut Vec<Problem>) {
        for f in findings_at(store, at).iter() {
            let element =
                f.subjects.first().and_then(|u| store.by_uuid(*u)).filter(|o| class(store, *o) != Some(archforge_diagram::DEFAULT_DIAGRAM_BINDING));
            if let Some(element) = element
                && let Some(text) = crate::uml_findings::said(store, f, element)
            {
                out.push(Problem { element: archforge_uml::data_values::root(store, element), text });
            }
        }
    }

    fn invalid_stored(&self, store: &Store) -> Option<archforge_shell_api::notation_ui::Invalid> {
        crate::uml_said::invalid_stored(store)
    }

    fn problem_holder(&self, store: &Store, o: Obj) -> Obj {
        owner_of(store, o).unwrap_or(o)
    }

    fn no_skills(&self, store: &Store, o: Obj) -> Option<String> {
        if archforge_uml::members::is_built_in(store, o) {
            return Some(tr("Built-in types carry no skills"));
        }
        if archforge_uml::profiles::in_library(store, o) {
            return Some(tr("Metaclasses carry no skills"));
        }
        match class(store, o)? {
            c if c == archforge_uml::ENUMERATION_LITERAL => Some(tr("Literals carry no skills")),
            c if c == archforge_uml::ASSOCIATION_CLASS => None,
            c if archforge_uml::is_relationship(c) || c == archforge_uml::INCLUDE => Some(tr("Relationships carry no skills")),
            c if c == archforge_uml::GENERALIZATION_SET => Some(tr("Generalization sets carry no skills")),
            c if c == archforge_uml::ACTOR => Some(tr("Actors carry no skills")),
            c if c == archforge_uml::COMPONENT => Some(tr("Components carry no skills")),
            c if c == archforge_uml::USE_CASE => Some(tr("Use cases carry no skills")),
            _ => None,
        }
    }

    fn skill_target(&self, kind: archforge_mof::ClassId, _: &str) -> Option<String> {
        Some(match kind {
            c if c == archforge_uml::CLASS => tr("every class"),
            c if c == archforge_uml::INTERFACE => tr("every interface"),
            c if c == archforge_uml::ENUMERATION => tr("every enumeration"),
            c if c == archforge_uml::DATA_TYPE => tr("every data type"),
            c if c == archforge_uml::PRIMITIVE_TYPE => tr("every primitive type"),
            c if c == archforge_uml::ASSOCIATION_CLASS => tr("every association class"),
            c if c == archforge_uml::PROPERTY => tr("every attribute"),
            c if c == archforge_uml::OPERATION => tr("every operation"),
            c if c == archforge_uml::ASSOCIATION => tr("every association"),
            _ => return None,
        })
    }

    fn words(&self, store: &Store, o: Obj) -> Option<Words> {
        if archforge_uml::nary::is_nary(store, o) {
            let n = u64::try_from(archforge_uml::nary::ends(store, o).len()).unwrap_or(u64::MAX);
            let mut w = words_of(store, o)?;
            w.kind = trn("N-ary association · {n} end · model, in every diagram", "N-ary association · {n} ends · model, in every diagram", n);
            w.word = tr("N-ary association");
            return Some(w);
        }
        if let Some(owner) = archforge_uml::nesting::classifier_owner(store, o)
            && let Some(kind) = Classifier::of(store, o)
        {
            let mut w = words_of(store, o)?;
            w.kind = fmt(&tr("{kind} · nested in {owner} · model, in every diagram"), &[("kind", &kind.word()), ("owner", &name(store, owner))]);
            return Some(w);
        }
        let n = archforge_uml::templates::parameters(store, o).len();
        if n > 0
            && let Some(kind) = Classifier::of(store, o)
        {
            let mut w = words_of(store, o)?;
            w.kind = crate::uml_templates::kind_line(&kind.word(), n);
            return Some(w);
        }
        words_of(store, o)
    }

    fn words_on(&self, store: &Store, o: Obj, open: Option<Obj>) -> Option<Words> {
        crate::uml_slot_paths::words_on(store, o, open).or_else(|| self.words(store, o))
    }

    fn unnamed(&self, store: &Store, o: Obj) -> Option<String> {
        if archforge_uml::nary::is_nary(store, o) {
            return Some(tr("this n-ary association"));
        }
        if class(store, o) == Some(archforge_uml::CONSTRAINT) {
            return Some(crate::uml_constraints::row_text(store, o));
        }
        if crate::uml_objects::is_object(store, o) {
            return Some(archforge_uml::objects::header(store, o));
        }
        if crate::uml_links::is_plain_link(store, o) {
            return Some(archforge_uml::links::row_text(store, o));
        }
        let (from, to) = archforge_uml::figures::ends(store, o)?;
        Some(archforge_shell_api::notation_ui::ends_label(&name(store, from), &name(store, to)))
    }

    fn unnamed_in_full(&self, store: &Store, o: Obj) -> Option<String> {
        const DEEPEST: usize = 64;
        let (from, to) = archforge_uml::figures::ends(store, o)?;
        let full = |end: Obj| {
            let holder = |p: &Obj| archforge_uml::commands::package_of(store, *p);
            let packages = std::iter::successors(archforge_uml::nesting::home_package(store, end), holder).take(DEEPEST);
            let mut names: Vec<String> = packages.filter(|p| holder(p).is_some()).map(|p| name(store, p)).collect();
            names.reverse();
            names.push(archforge_uml::nesting::qualified_name(store, end));
            names.join("::")
        };
        Some(archforge_shell_api::notation_ui::ends_label(&full(from), &full(to)))
    }

    fn place_line(&self, store: &Store, o: Obj) -> Option<Detail> {
        match class(store, o)? {
            c if c == archforge_uml::ACTOR => Some(crate::uml_actors::detail(store, o)),
            c if c == archforge_uml::COMPONENT => Some(crate::uml_components::detail(store, o)),
            c if c == archforge_uml::USE_CASE => Some(crate::uml_use_cases::detail(store, o)),
            c if c == archforge_uml::INCLUDE => crate::uml_inclusion::detail(store, o),
            _ => crate::uml_participation::detail(store, o),
        }
    }

    fn heading(&self, store: &Store, o: Obj) -> Option<String> {
        if archforge_uml::nary::is_nary(store, o) {
            return Some(tr("Association"));
        }
        if archforge_uml::generalization_sets::is_set(store, o) {
            return Some(tr("Set"));
        }
        if archforge_uml::objects::object_of(store, o).is_some() {
            return Some(tr("Object"));
        }
        if crate::uml_slot_paths::is_path(store, o) {
            return Some(tr("Slot"));
        }
        if crate::uml_links::shown_by(store, o).is_some() {
            return Some(tr("Association"));
        }
        if class(store, o) == Some(archforge_uml::TEMPLATE_BINDING) {
            return Some(tr("Binding"));
        }
        if let Some(context) = constraint_context(store, o) {
            return Some(Classifier::of(store, context).map_or_else(|| tr("Package"), Classifier::word));
        }
        if let Some((a, _)) = archforge_uml::qualifiers::association_of(store, o) {
            return Some(if class(store, a) == Some(archforge_uml::ASSOCIATION_CLASS) { tr("Association class") } else { tr("Association") });
        }
        owner_of(store, o).and_then(|c| Classifier::of(store, c)).map(Classifier::word)
    }

    fn selection_moved(&self, cx: &mut Ctx, subject: Option<Uuid>) {
        crate::uml_relate::finish_ends(cx, subject);
        crate::uml_slots::finish(cx, subject);
        crate::uml_objects::finish_value(cx, subject);
    }

    fn properties_in_place(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32) -> bool {
        if crate::uml_bindings::draft_panel(cx, ui, p, r, y) {
            return true;
        }
        if let Some(all) = crate::uml_sets::selected(&cx.cx_ref()).filter(|all| all.len() >= 2) {
            crate::uml_sets::selection_body(cx, ui, p, r, y, &all);
            return true;
        }
        crate::uml_nary::draft_body(cx, ui, p, r, y)
    }

    fn body(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject) {
        let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
        let Some(o) = subject.obj else { return };
        if archforge_uml::profiles::is_metaclass(store, o) {
            let width = (r.width() - 2.0 * archforge_shell_api::panels::PAD).max(0.0);
            let said = tr("A UML metaclass, which stereotypes extend. It is UML's own, kept out of Models and the type menus, and never changes.");
            let paint = ui.painter();
            let g = crate::ux::galley_rows(paint, &said, crate::ux::types::CAPTION, p.text_muted, Some(width), 6);
            paint.galley(egui::pos2(r.left() + archforge_shell_api::panels::PAD, y), g, p.text_muted.into());
            return;
        }
        if let Some(l) = crate::uml_links::shown_by(store, o) {
            return crate::uml_links::body(cx, ui, p, r, y, l);
        }
        if crate::uml_slot_paths::is_path(store, o) {
            return crate::uml_slot_paths::body(cx, ui, p, r, y, o);
        }
        match class(store, o) {
            Some(c) if archforge_uml::is_classifier(c) => return crate::uml_panel::class_body(cx, ui, p, r, y, subject),
            Some(c) if c == archforge_uml::PROFILE => return crate::uml_profiles::profile_body(cx, ui, p, r, y, subject),
            Some(c) if c == archforge_uml::STEREOTYPE => return crate::uml_profiles::stereotype_body(cx, ui, p, r, y, subject),
            Some(c) if c == archforge_uml::TEMPLATE_BINDING => return crate::uml_bindings::body(cx, ui, p, r, y, subject),
            Some(c) if archforge_uml::is_relationship(c) || c == archforge_uml::INCLUDE => {
                return relationship_body(cx, ui, p, r, y, subject);
            }
            Some(c) if c == archforge_uml::GENERALIZATION_SET => return crate::uml_sets::set_body(cx, ui, p, r, y, subject),
            Some(c) if c == archforge_uml::ACTOR => return crate::uml_actors::body(cx, ui, p, r, y, subject),
            Some(c) if c == archforge_uml::COMPONENT => return crate::uml_components::body(cx, ui, p, r, y, subject),
            Some(c) if c == archforge_uml::USE_CASE => return crate::uml_use_cases::body(cx, ui, p, r, y, subject),
            Some(c) if c == archforge_uml::INSTANCE_SPECIFICATION && crate::uml_objects::is_object(store, o) => {
                return crate::uml_objects::body(cx, ui, p, r, y, subject);
            }
            Some(c) if c == archforge_uml::SLOT => {
                let Some(object) = archforge_uml::objects::object_of(store, o) else { return };
                let Some(words) = self.words(store, object) else { return };
                let (Ok(id), Ok(metaclass)) = (store.uuid(object), store.class_of(object)) else { return };
                return crate::uml_objects::body(cx, ui, p, r, y, &Subject::of(object, id, metaclass, words));
            }
            Some(c) if c == archforge_uml::PACKAGE_IMPORT => return crate::uml_imports::body(cx, ui, p, r, y, subject),
            Some(c) if c == archforge_uml::PACKAGE_MERGE => return crate::uml_merges::body(cx, ui, p, r, y, subject),
            _ => {}
        }
        if let Some((a, _)) = archforge_uml::qualifiers::association_of(store, o) {
            let Some(words) = self.words(store, a) else { return };
            let (Ok(id), Ok(metaclass)) = (store.uuid(a), store.class_of(a)) else { return };
            let of = Subject::of(a, id, metaclass, words);
            return relationship_body(cx, ui, p, r, y, &of);
        }
        if let Some(c) = constraint_context(store, o) {
            let Some(words) = self.words(store, c) else { return };
            let (Ok(id), Ok(metaclass)) = (store.uuid(c), store.class_of(c)) else { return };
            let of = Subject::of(c, id, metaclass, words);
            return self.body(cx, ui, p, r, y, &of);
        }
        if let Some(c) = owner_of(store, o) {
            let Some(words) = self.words(store, c) else { return };
            let (Ok(id), Ok(metaclass)) = (store.uuid(c), store.class_of(c)) else { return };
            let of = Subject::of(c, id, metaclass, words);
            if archforge_uml::profiles::is_stereotype(store, c) {
                return crate::uml_profiles::stereotype_body(cx, ui, p, r, y, &of);
            }
            return crate::uml_panel::class_body(cx, ui, p, r, y, &of);
        }
        if class(store, o) == Some(archforge_uml::PACKAGE) && archforge_uml::commands::root_package(store) != Some(o) {
            return crate::uml_panel::package_body(cx, ui, p, r, y, subject);
        }
        let Some((cmd, key)) = self.rename(store, o) else { return };
        let width = r.width() - 2.0 * archforge_shell_api::panels::PAD;
        let root = archforge_uml::constraints::is_context(store, o).then_some(subject.id).flatten();
        let is_package = class(store, o) == Some(archforge_uml::PACKAGE);
        archforge_shell_api::panels::name_field_cx(cx, ui, p, egui::pos2(r.left() + archforge_shell_api::panels::PAD, y), width, subject, cmd, key);
        let mut below = y + 17.0 + archforge_shell_api::panels::FIELD + 16.0;
        if is_package && let Some(id) = subject.id {
            below = crate::uml_panel::default_diagram_field(cx, ui, p, r, below - 4.0, o, id) + 4.0;
            below = crate::uml_stereotypes::section_for(cx, ui, p, r, below, o);
            below = crate::uml_profiles::applied_section(cx, ui, p, r, below, o, id);
        }
        if let Some(id) = root {
            below = crate::uml_constraints::section_of(cx, ui, p, r, below, o, id);
        }
        if is_package {
            archforge_shell_api::panels::problems_section_cx(cx, ui, p, r, below + 4.0, o);
        }
    }

    fn said(&self, uis: &[&'static dyn NotationUi], reason: &archforge_engine::Reason) -> Option<String> {
        crate::uml_said::said(uis, reason)
    }

    fn disabled(&self, reason: &str) -> Option<String> {
        crate::uml_said::disabled(reason)
    }

    fn may_be_unnamed(&self, cmd: &str) -> bool {
        cmd == "uml.relationship.rename" || cmd == "uml.object.rename"
    }

    fn catalogues(&self) -> &'static [Rows] {
        CATALOGUES
    }

    fn created_classes(&self) -> &'static [archforge_mof::ClassId] {
        CREATED
    }

    fn kind_word(&self, class: archforge_mof::ClassId) -> Option<String> {
        Some(match class {
            c if c == archforge_uml::PROPERTY => tr("Attribute"),
            c if c == archforge_uml::ENUMERATION_LITERAL => tr("Literal"),
            c if c == archforge_uml::PROFILE => tr_ctx("uml", "Profile"),
            _ => return None,
        })
    }

    fn kind_word_by(&self, class: archforge_mof::ClassId, prop: archforge_mof::PropId, literal: u32) -> Option<String> {
        if class != archforge_uml::PACKAGE_IMPORT || prop != archforge_uml::package_import::VISIBILITY {
            return None;
        }
        Some(if is_private(literal) { tr("Package access") } else { tr("Package import") })
    }

    fn kind_word_incoming(&self, class: archforge_mof::ClassId) -> Option<String> {
        (class == archforge_uml::INCLUDE).then(|| tr("Included by"))
    }

    fn list_heading(&self, class: archforge_mof::ClassId) -> Option<String> {
        Some(match class {
            c if c == archforge_uml::PROPERTY => tr("Attributes"),
            c if c == archforge_uml::OPERATION => tr("Operations"),
            c if c == archforge_uml::ENUMERATION_LITERAL => tr("Literals"),
            _ => return None,
        })
    }

    fn a_kind(&self, kind: &str) -> Option<String> {
        crate::uml_said::a_kind(kind)
    }

    fn scope_word(&self, store: &Store, obj: Obj) -> Option<String> {
        (class(store, obj)? == archforge_uml::CLASS).then(|| tr("Class"))
    }

    fn chat_kind(&self, table: &str) -> Option<ChatKind> {
        Some(match table {
            "uml_association"
            | "uml_association_class"
            | "uml_generalization"
            | "uml_include"
            | "uml_dependency"
            | "uml_realization"
            | "uml_abstraction"
            | "uml_usage"
            | "uml_interface_realization"
            | "uml_package_import"
            | "uml_package_merge" => ChatKind::Line,
            "uml_data_type" | "uml_primitive_type" => ChatKind::Own("uml_data_type"),
            "uml_class" => ChatKind::Own("uml_class"),
            "uml_interface" => ChatKind::Own("uml_interface"),
            "uml_enumeration" => ChatKind::Own("uml_enumeration"),
            "uml_actor" => ChatKind::Own("uml_actor"),
            "uml_component" => ChatKind::Own("uml_component"),
            "uml_use_case" => ChatKind::Own("uml_use_case"),
            "uml_package" => ChatKind::Own("uml_package"),
            "uml_property" => ChatKind::Own("uml_property"),
            "uml_operation" => ChatKind::Own("uml_operation"),
            "uml_enumeration_literal" => ChatKind::Own("uml_enumeration_literal"),
            "uml_comment" => ChatKind::Part,
            _ => return None,
        })
    }

    fn chat_count(&self, kind: &str, n: u64) -> Option<String> {
        Some(match kind {
            "uml_class" => trn("{n} class", "{n} classes", n),
            "uml_interface" => trn("{n} interface", "{n} interfaces", n),
            "uml_enumeration" => trn("{n} enumeration", "{n} enumerations", n),
            "uml_data_type" => trn("{n} data type", "{n} data types", n),
            "uml_actor" => trn("{n} actor", "{n} actors", n),
            "uml_component" => trn("{n} component", "{n} components", n),
            "uml_use_case" => trn("{n} use case", "{n} use cases", n),
            "uml_package" => trn("{n} package", "{n} packages", n),
            "uml_property" => trn("{n} attribute", "{n} attributes", n),
            "uml_operation" => trn("{n} operation", "{n} operations", n),
            "uml_enumeration_literal" => trn("{n} literal", "{n} literals", n),
            _ => return None,
        })
    }

    fn name_limit(&self) -> usize {
        archforge_uml::commands::MAX_NAME
    }

    fn description_limit(&self) -> usize {
        archforge_uml::descriptions::MAX_DESCRIPTION
    }

    fn new_state(&self) -> Box<dyn NotationState> {
        Box::new(crate::uml_state::UmlState::default())
    }

    fn canvas_delete(&self, cx: &mut Ctx, _shift: bool) -> bool {
        crate::uml_sets::remove_selected_set(cx) || crate::uml_slot_paths::remove_selected(cx)
    }

    fn line_is_layout(&self, store: &Store, obj: Obj) -> bool {
        crate::uml_slot_paths::is_value(store, obj)
    }

    fn canvas_keys(&self, cx: &mut Ctx, ui: &egui::Ui) -> bool {
        crate::uml_sets::chord_pressed(cx, ui)
    }

    fn end_typing(&self, cx: &mut Ctx) -> Option<EndedText> {
        crate::uml_inline::end(cx, true)
    }

    fn end_away_from(&self, cx: &mut Ctx, shown: Option<Uuid>) -> Option<EndedText> {
        if shown.is_none()
            && let Some(uml) = uml_mut(cx.notation_states)
        {
            (uml.nary, uml.link) = (None, None);
        }
        crate::uml_inline::end_away_from(cx, shown)
    }

    fn canvas_chord(&self, ui: &egui::Ui) -> bool {
        crate::uml_sets::chord_down(ui)
    }

    fn canvas_overlay(&self, cx: &mut Ctx, ui: &mut egui::Ui, layer: Layer, on: &Overlaid<'_>) {
        match layer {
            Layer::Drafts => crate::uml_bindings::draw_draft(&cx.cx_ref(), ui, on),
            Layer::Rows => crate::uml_inline::row(cx, ui, on.p, on.view),
            Layer::Menus => {
                if let Some(at) = uml(cx.notation_states).and_then(|uml| uml.line_menu) {
                    crate::uml_sets::line_menu(cx, ui, on.p, on.r, at, on.d);
                }
                crate::uml_nary::overlay(cx, ui, on.p, on.r, on.view, on.d);
                crate::uml_supplier::draw(cx, ui, on);
                crate::uml_link_draw::overlay(cx, ui, on);
            }
            Layer::Offers => {}
        }
    }

    fn agent(&self, cx: &mut Ctx, egui: &egui::Context, agent: Agent<'_>) -> Option<Result<serde_json::Value, archforge_engine::CommandError>> {
        crate::effective::agent::answer(cx, egui, agent)
    }

    fn dialog(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
        crate::uml_convert::draw(cx, ui, p);
        crate::uml_new_element::draw(cx, ui, p);
        crate::uml_move_use_case::draw(cx, ui, p);
        crate::uml_choose::draw(cx, ui, p);
        crate::uml_include_cycle::draw(cx, ui, p);
        crate::uml_subject_depicted::draw(cx, ui, p);
    }
}

#[cfg(feature = "snapshot")]
pub fn texts() -> impl Iterator<Item = &'static str> {
    archforge_uml::WORDS.iter().copied()
}

const CREATED: &[archforge_mof::ClassId] = &[
    archforge_uml::ACTOR,
    archforge_uml::ASSOCIATION,
    archforge_uml::ASSOCIATION_CLASS,
    archforge_uml::CLASS,
    archforge_uml::CLASSIFIER_TEMPLATE_PARAMETER,
    archforge_uml::COMMENT,
    archforge_uml::COMPONENT,
    archforge_uml::CONSTRAINT,
    archforge_uml::DATA_TYPE,
    archforge_uml::DEPENDENCY,
    archforge_uml::ENUMERATION,
    archforge_uml::ENUMERATION_LITERAL,
    archforge_uml::EXTENSION,
    archforge_uml::EXTENSION_END,
    archforge_uml::GENERALIZATION,
    archforge_uml::GENERALIZATION_SET,
    archforge_uml::INCLUDE,
    archforge_uml::INSTANCE_SPECIFICATION,
    archforge_uml::INSTANCE_VALUE,
    archforge_uml::INTERFACE,
    archforge_uml::INTERFACE_REALIZATION,
    archforge_uml::LITERAL_BOOLEAN,
    archforge_uml::LITERAL_INTEGER,
    archforge_uml::LITERAL_NULL,
    archforge_uml::LITERAL_REAL,
    archforge_uml::LITERAL_STRING,
    archforge_uml::LITERAL_UNLIMITED_NATURAL,
    archforge_uml::MODEL,
    archforge_uml::OPAQUE_EXPRESSION,
    archforge_uml::OPERATION,
    archforge_uml::PACKAGE,
    archforge_uml::PACKAGE_IMPORT,
    archforge_uml::PACKAGE_MERGE,
    archforge_uml::PARAMETER,
    archforge_uml::PRIMITIVE_TYPE,
    archforge_uml::PROFILE,
    archforge_uml::PROFILE_APPLICATION,
    archforge_uml::PROPERTY,
    archforge_uml::REDEFINABLE_TEMPLATE_SIGNATURE,
    archforge_uml::SLOT,
    archforge_uml::STEREOTYPE,
    archforge_uml::TEMPLATE_BINDING,
    archforge_uml::TEMPLATE_PARAMETER_SUBSTITUTION,
    archforge_uml::USE_CASE,
];

fn relationship_body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject) {
    let kind = cx.session.as_ref().zip(subject.obj).and_then(|(s, o)| crate::uml_roles::kind_of(s.doc(), o));
    match kind {
        Some(kind) => crate::uml_roles::body(cx, ui, p, r, y, subject, kind),
        None => crate::uml_relate::body(cx, ui, p, r, y, subject),
    }
}

pub(crate) fn words_of(store: &Store, o: Obj) -> Option<Words> {
    let words = |kind: String, word: String, this: String, on_this: String| Words { kind, word, this, on_this, name: name(store, o) };
    if archforge_uml::profiles::is_metaclass(store, o) {
        return Some(words(tr("Metaclass · UML"), tr("Metaclass"), tr("This metaclass"), tr("On this metaclass · {n}")));
    }
    if crate::uml_objects::is_object(store, o) {
        return Some(crate::uml_objects::words(store, o));
    }
    if archforge_uml::objects::object_of(store, o).is_some() {
        return Some(crate::uml_objects::slot_words(store, o));
    }
    if let Some(l) = crate::uml_links::shown_by(store, o) {
        return Some(crate::uml_links::words(store, l));
    }
    if let Some(words) = crate::uml_slot_paths::words(store, o) {
        return Some(words);
    }
    Some(match class(store, o)? {
        c if c == archforge_uml::PACKAGE => words(tr("Package · model"), tr("Package"), tr("This package"), tr("On this package · {n}")),
        c if c == archforge_uml::ACTOR => words(tr("Actor · model"), tr("Actor"), tr("This actor"), tr("On this actor · {n}")),
        c if c == archforge_uml::COMPONENT => words(tr("Component · model"), tr("Component"), tr("This component"), tr("On this component · {n}")),
        c if c == archforge_uml::USE_CASE => words(tr("Use case · model"), tr("Use case"), tr("This use case"), tr("On this use case · {n}")),
        c if c == archforge_uml::CLASS => words(tr("Class · model, in every diagram"), tr("Class"), tr("This class"), tr("On this class · {n}")),
        c if c == archforge_uml::INTERFACE => {
            words(tr("Interface · model, in every diagram"), tr("Interface"), tr("This interface"), tr("On this interface · {n}"))
        }
        c if c == archforge_uml::ENUMERATION => {
            words(tr("Enumeration · model, in every diagram"), tr("Enumeration"), tr("This enumeration"), tr("On this enumeration · {n}"))
        }
        c if c == archforge_uml::DATA_TYPE => {
            words(tr("Data type · model, in every diagram"), tr("Data type"), tr("This data type"), tr("On this data type · {n}"))
        }
        c if c == archforge_uml::PRIMITIVE_TYPE => {
            words(tr("Primitive type · model, in every diagram"), tr("Primitive type"), tr("This primitive type"), tr("On this primitive type · {n}"))
        }
        c if c == archforge_uml::ASSOCIATION => {
            words(tr("Association · model"), tr("Association"), tr("This association"), tr("On this association · {n}"))
        }
        c if c == archforge_uml::ASSOCIATION_CLASS => words(
            tr("Association class · model, in every diagram"),
            tr("Association class"),
            tr("This association class"),
            tr("On this association class · {n}"),
        ),
        c if c == archforge_uml::GENERALIZATION => {
            words(tr("Generalization · model"), tr("Generalization"), tr("This generalization"), tr("On this generalization · {n}"))
        }
        c if c == archforge_uml::INCLUDE => words(tr("Include · model"), tr("Include"), tr("This include"), tr("On this include · {n}")),
        c if c == archforge_uml::DEPENDENCY => {
            words(tr("Dependency · model"), tr("Dependency"), tr("This dependency"), tr("On this dependency · {n}"))
        }
        c if c == archforge_uml::PACKAGE_IMPORT && is_access(store, o) => {
            words(tr("Package access · model"), tr("Package access"), tr("This package access"), tr("On this package access · {n}"))
        }
        c if c == archforge_uml::PACKAGE_IMPORT => {
            words(tr("Package import · model"), tr("Package import"), tr("This package import"), tr("On this package import · {n}"))
        }
        c if c == archforge_uml::PACKAGE_MERGE => {
            words(tr("Package merge · model"), tr("Package merge"), tr("This package merge"), tr("On this package merge · {n}"))
        }
        c if c == archforge_uml::INTERFACE_REALIZATION => words(
            tr("Interface realization · model"),
            tr("Interface realization"),
            tr("This interface realization"),
            tr("On this interface realization · {n}"),
        ),
        c if c == archforge_uml::TEMPLATE_BINDING => Words {
            kind: crate::uml_bindings::kind_line(store, o),
            word: tr("Template binding"),
            this: tr("This template binding"),
            on_this: tr("On this template binding · {n}"),
            name: tr("Template binding"),
        },
        c if c == archforge_uml::GENERALIZATION_SET => words(
            tr("Generalization set · model, in every diagram"),
            tr("Generalization set"),
            tr("This generalization set"),
            tr("On this generalization set · {n}"),
        ),
        c if c == archforge_uml::CONSTRAINT => {
            words(tr("Constraint · model, not evaluated"), tr("Constraint"), tr("This constraint"), tr("On this constraint · {n}"))
        }
        c if c == archforge_uml::PROFILE => words(tr("Profile · model"), tr_ctx("uml", "Profile"), tr("This profile"), tr("On this profile · {n}")),
        c if c == archforge_uml::STEREOTYPE => {
            let profile = archforge_uml::profiles::profile_of(store, o).map(|p| name(store, p)).unwrap_or_default();
            words(
                fmt(&tr("Stereotype · in profile {profile} · model"), &[("profile", &profile)]),
                tr("Stereotype"),
                tr("This stereotype"),
                tr("On this stereotype · {n}"),
            )
        }
        c if c == archforge_uml::PROPERTY && archforge_uml::qualifiers::is_qualifier(store, o) => {
            words(tr("Qualifier · model"), tr("Qualifier"), tr("This qualifier"), tr("On this qualifier · {n}"))
        }
        _ => match member_of(store, o)?.1 {
            MemberKind::Attribute => words(tr("Attribute · model"), tr("Attribute"), tr("This attribute"), tr("On this attribute · {n}")),
            MemberKind::Operation => words(tr("Operation · model"), tr("Operation"), tr("This operation"), tr("On this operation · {n}")),
            MemberKind::Literal => words(tr("Literal · model"), tr("Literal"), tr("This literal"), tr("On this literal · {n}")),
        },
    })
}

fn is_access(store: &Store, i: Obj) -> bool {
    matches!(store.get(i, archforge_uml::package_import::VISIBILITY), Ok(archforge_mof::Value::Enum(v)) if is_private(v))
}

fn is_private(literal: u32) -> bool {
    archforge_uml::VisibilityKind::from_index(literal) == Some(archforge_uml::VisibilityKind::Private)
}

fn home_of(store: &Store, o: Obj) -> Option<Obj> {
    match class(store, o)? {
        c if c == archforge_uml::PACKAGE => Some(o),
        c if archforge_uml::use_cases::is_owning_classifier(store, c) => archforge_uml::nesting::home_package(store, o),
        c if c == archforge_uml::INSTANCE_SPECIFICATION => crate::uml_objects::home_of(store, o).or_else(|| crate::uml_links::home_of(store, o)),
        c if c == archforge_uml::SLOT => crate::uml_objects::home_of(store, o),
        _ => owner_of(store, o).and_then(|c| archforge_uml::nesting::home_package(store, c)),
    }
}

fn chain(store: &Store, package: Obj) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut at = Some(package);
    while let Some(p) = at.filter(|_| out.len() < 256) {
        out.push(p);
        at = package_of(store, p);
    }
    out
}

fn has_members(store: &Store, c: Obj) -> bool {
    !archforge_uml::nesting::held(store, c).is_empty()
        || !archforge_uml::members::attributes(store, c).is_empty()
        || !archforge_uml::members::operations(store, c).is_empty()
        || !archforge_uml::commands::literals(store, c).is_empty()
}

fn element_rows(store: &Store, o: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    match class(store, o) {
        Some(c) if c == archforge_uml::PACKAGE => package_rows(store, o, depth, t),
        Some(c) if c == archforge_uml::PROFILE => crate::uml_profiles::profile_rows(store, o, depth, t),
        Some(c) if c == archforge_uml::ACTOR => crate::uml_use_cases::holder_rows(store, o, depth, t, ("actor", &icons::ACTOR)),
        Some(c) if c == archforge_uml::COMPONENT => {
            crate::uml_use_cases::holder_rows(store, o, depth, t, (crate::uml_components::KIND, &icons::COMPONENT))
        }
        Some(c) if c == archforge_uml::USE_CASE => crate::uml_use_cases::goal_rows(store, o, depth, t),
        Some(c) if c == archforge_uml::GENERALIZATION_SET => set_row(store, o, depth, t).into_iter().collect(),
        Some(c) if c == archforge_uml::INSTANCE_SPECIFICATION && crate::uml_objects::is_object(store, o) => {
            crate::uml_objects::object_rows(store, o, depth, t)
        }
        Some(c) if c == archforge_uml::INSTANCE_SPECIFICATION => crate::uml_links::row(store, o, depth, t).into_iter().collect(),
        Some(c) if archforge_uml::is_classifier(c) && !archforge_uml::members::is_built_in(store, o) => {
            let mut rows = class_rows(store, o, depth, t);
            if let Some(row) = rows.first_mut().filter(|_| archforge_uml::nesting::is_nested(store, o)) {
                row.note = notes([Some(tr("nested")), row.note.take()]);
            }
            rows
        }
        _ => member_row(store, o, depth, t).into_iter().collect(),
    }
}

fn rows_inside(store: &Store, owner: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    let mut rows = t.skill_rows(owner, depth);
    rows.extend(archforge_uml::order::in_models(store, owner).into_iter().flat_map(|o| element_rows(store, o, depth, t)));
    rows
}

fn member_row(store: &Store, o: Obj, depth: u8, t: &Tree<'_>) -> Option<Row> {
    let (owner, kind) = member_of(store, o)?;
    if kind != MemberKind::Literal {
        archforge_uml::members::member_lists(store, owner)?;
    }
    let label = if kind == MemberKind::Operation { format!("{}()", name(store, o)) } else { name(store, o) };
    if !t.matches(&label) {
        return None;
    }
    let (key, icon, detail) = match kind {
        MemberKind::Literal => ("literal", &icons::LITERAL, None),
        MemberKind::Attribute => {
            let text = archforge_uml::figures::attribute_text(store, o);
            ("attribute", &icons::ATTRIBUTE, text.split_once(" : ").map(|(_, rest)| rest.to_string()))
        }
        MemberKind::Operation => {
            let text = archforge_uml::figures::operation_text(store, o);
            ("operation", &icons::OPERATION, text.rsplit_once(") : ").map(|(_, ty)| ty.to_string()))
        }
    };
    t.row(o, depth, key, icon, label).map(|row| Row { detail, ..row })
}

fn package_rows(store: &Store, package: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    let under = if t.open(package) { rows_inside(store, package, depth.saturating_add(1), t) } else { Vec::new() };
    let label = name(store, package);
    let empty = t.skills(package).is_empty() && !UmlUi.has_children(store, package) && !holds_sets(store, package);
    if !t.matches(&label) && under.is_empty() {
        return Vec::new();
    }
    let expandable = if t.filtering() { !under.is_empty() } else { !empty };
    let expanded = expandable && t.open(package);
    let mut out: Vec<Row> = t
        .row(package, depth, "package", &icons::PACKAGE, label)
        .map(|row| Row {
            expandable,
            expanded,
            draggable: true,
            note: notes([archforge_uml::applications::keywords(store, package), crate::uml_profiles::package_note(store, package)]),
            ..row
        })
        .into_iter()
        .collect();
    if expanded {
        out.extend(under);
    }
    out
}

fn holds_sets(store: &Store, package: Obj) -> bool {
    let held = store.list(package, archforge_uml::package::PACKAGED_ELEMENT).unwrap_or_default();
    held.iter().filter_map(archforge_mof::Value::as_ref).any(|o| archforge_uml::generalization_sets::is_set(store, o))
}

fn set_row(store: &Store, s: Obj, depth: u8, t: &Tree<'_>) -> Option<Row> {
    let label = name(store, s);
    if !t.matches(&label) {
        return None;
    }
    t.row(s, depth, "generalization-set", &icons::GENERALIZATION_SET, label).map(|row| Row { note: Some(tr("generalization set")), ..row })
}

fn class_rows(store: &Store, c: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    let members = if t.filtering() || t.open(c) { rows_inside(store, c, depth.saturating_add(1), t) } else { Vec::new() };
    let label = name(store, c);
    if !t.matches(&label) && members.is_empty() {
        return Vec::new();
    }
    let expandable = if t.filtering() { !members.is_empty() } else { !t.skills(c).is_empty() || has_members(store, c) };
    let expanded = expandable && t.open(c);
    let kind = Classifier::of(store, c).unwrap_or_default();
    let note = notes([
        archforge_uml::applications::keywords(store, c),
        archforge_uml::templates::is_template(store, c).then(|| tr("template")).or_else(|| crate::uml_bindings::binds_note(store, c)),
    ]);
    let mut out: Vec<Row> = t
        .row(c, depth, kind.key(), kind.icon(), label)
        .map(|row| Row { expandable, expanded, draggable: true, note: note.clone().or(row.note), ..row })
        .into_iter()
        .collect();
    if expanded {
        out.extend(members);
    }
    out
}

fn notes<const N: usize>(parts: [Option<String>; N]) -> Option<String> {
    let parts: Vec<String> = parts.into_iter().flatten().filter(|p| !p.is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

#[cfg(feature = "snapshot")]
pub fn put_nested_priority(cx: &mut Ctx) -> Result<(String, String), String> {
    let d = cx.canvas.active.ok_or("the sample's diagram")?;
    let session = cx.session.as_mut().ok_or("the nested sample needs a session")?;
    let store = session.doc();
    let order = store
        .alive()
        .find(|o| store.class_of(*o).ok() == Some(archforge_uml::CLASS) && name(store, *o) == "Order")
        .ok_or("the sample has no Order")?;
    let diagram = store.by_uuid(d).ok_or("the sample's diagram")?;
    let node = archforge_diagram::views_of(store, order)
        .2
        .into_iter()
        .find(|n| archforge_diagram::diagram_of(store, *n) == Some(diagram))
        .ok_or("Order's card")?;
    let b = archforge_diagram::grid::drawn_bounds(store, session.view(), node);
    let order = store.uuid(order).map_err(|e| e.to_string())?.to_string();
    let id = |v: serde_json::Value| v["id"].as_str().unwrap_or_default().to_string();
    let mut priority = String::new();
    session
        .batch("Nest Priority in Order", |b2| {
            priority = id(b2.execute("uml.nested.add", &json!({ "owner": order, "kind": "enumeration", "name": "Priority" }))?);
            for l in ["Standard", "Express"] {
                b2.execute("uml.literal.add", &json!({ "enumeration": priority, "name": l }))?;
            }
            b2.execute("uml.attribute.add", &json!({ "class": order, "name": "priority", "type": priority }))?;
            let (x, y) = (b.x + 60.0, b.y - literals_height(2) - 90.0);
            b2.execute(
                "diagram.place",
                &json!({ "diagram": d.to_string(), "element": priority, "x": x, "y": y, "width": 240.0, "height": literals_height(2) }),
            )?;
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    session.mark_saved().map_err(|e| e.to_string())?;
    Ok((priority, order))
}

#[cfg(feature = "snapshot")]
pub fn put_repository(cx: &mut Ctx, bound: bool) -> Result<(Uuid, [Uuid; 2]), String> {
    let d = cx.canvas.active.ok_or("the sample's diagram")?;
    let session = cx.session.as_mut().ok_or("the template sample needs a session")?;
    let store = session.doc();
    let order = store
        .alive()
        .find(|o| store.class_of(*o).ok() == Some(archforge_uml::CLASS) && name(store, *o) == "Order")
        .ok_or("the sample has no Order")?;
    let order_id = store.uuid(order).map_err(|e| e.to_string())?.to_string();
    let pkg = package_of(store, order).and_then(|p| store.uuid(p).ok()).ok_or("Order's package")?.to_string();
    let id = |v: serde_json::Value| v["id"].as_str().unwrap_or_default().to_string();
    let element = |v: &serde_json::Value| v["element"].as_str().unwrap_or_default().to_string();
    let (mut repo, mut t, mut key) = (String::new(), String::new(), String::new());
    session
        .batch("Make Repository a template", |b| {
            repo = id(b.execute("uml.class.add", &json!({ "package": pkg, "name": "Repository" }))?);
            let tv = b.execute("uml.template-parameter.add", &json!({ "classifier": repo, "name": "T" }))?;
            let kv =
                b.execute("uml.template-parameter.add", &json!({ "classifier": repo, "name": "Key", "kind": "data-type", "default": "Integer" }))?;
            let (te, ke) = (element(&tv), element(&kv));
            (t, key) = (id(tv), id(kv));
            b.execute("uml.attribute.add", &json!({ "class": repo, "name": "items", "type": te, "multiplicity": "*", "visibility": "private" }))?;
            b.execute("uml.operation.add", &json!({ "class": repo, "name": "find", "parameters": [{ "name": "key", "type": ke }], "returns": te }))?;
            b.execute("uml.operation.add", &json!({ "class": repo, "name": "save", "parameters": [{ "name": "item", "type": te }] }))?;
            let repo_node = id(b.execute(
                "diagram.place",
                &json!({ "diagram": d.to_string(), "element": repo, "x": 560.0, "y": 700.0, "width": 290.0, "height": members_height(1, 2) }),
            )?);
            if bound {
                let bound_class = id(b.execute("uml.class.add", &json!({ "package": pkg, "name": "OrderRepository" }))?);
                let bound_node = id(b.execute(
                    "diagram.place",
                    &json!({ "diagram": d.to_string(), "element": bound_class, "x": 80.0, "y": 1000.0, "width": 240.0, "height": 66.0 }),
                )?);
                let binding = id(b.execute(
                    "uml.template-binding.add",
                    &json!({ "bound": bound_class, "template": repo, "arguments": { "T": order_id, "Key": "Integer" } }),
                )?);
                let edge = id(b.execute(
                    "diagram.connect",
                    &json!({ "diagram": d.to_string(), "element": binding, "source": bound_node, "target": repo_node }),
                )?);
                b.execute("diagram.label", &json!({ "edge": edge, "kind": "name", "at": "middle" }))?;
            }
            b.execute("view.select", &json!({ "ids": [repo] }))?;
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    session.mark_saved().map_err(|e| e.to_string())?;
    let parse = |s: &str| Uuid::parse(s).ok_or_else(|| format!("{s} is no id"));
    Ok((parse(&repo)?, [parse(&t)?, parse(&key)?]))
}

#[cfg(feature = "snapshot")]
pub fn put_payment_kinds(cx: &mut Ctx) -> Result<([String; 3], String), String> {
    let d = cx.canvas.active.ok_or("the sample's diagram")?.to_string();
    let session = cx.session.as_mut().ok_or("the payment kinds need a session")?;
    let store = session.doc();
    let class = |n: &str| {
        store
            .alive()
            .find(|o| store.class_of(*o).ok() == Some(archforge_uml::CLASS) && name(store, *o) == n)
            .and_then(|o| store.uuid(o).ok())
            .map(|u| u.to_string())
            .ok_or("the sample has no such class")
    };
    let (payment, card) = (class("Payment")?, class("CardPayment")?);
    let pkg = package_of(store, store.by_uuid(Uuid::parse(&payment).ok_or("Payment's id")?).ok_or("Payment")?)
        .and_then(|p| store.uuid(p).ok())
        .ok_or("Payment's package")?
        .to_string();
    let card_gen = {
        let (p, c) = (store.by_uuid(Uuid::parse(&payment).ok_or("Payment's id")?), store.by_uuid(Uuid::parse(&card).ok_or("CardPayment's id")?));
        let (p, c) = (p.ok_or("Payment")?, c.ok_or("CardPayment")?);
        let (g, _) = archforge_uml::relations::specializations(store, p).into_iter().find(|(_, s)| *s == c).ok_or("CardPayment's generalization")?;
        store.uuid(g).map_err(|e| e.to_string())?.to_string()
    };
    let id = |v: serde_json::Value| v["id"].as_str().unwrap_or_default().to_string();
    let mut gens = vec![card_gen];
    session
        .batch("Add payment kinds", |b| {
            for (n, x) in [("BankTransfer", 1360), ("WalletPayment", 720)] {
                let c = id(b.execute("uml.class.add", &json!({ "package": pkg, "name": n }))?);
                b.execute("diagram.place", &json!({ "diagram": d, "element": c, "x": x, "y": 700, "width": 290, "height": members_height(0, 0) }))?;
                gens.push(id(b.execute("uml.generalization.add", &json!({ "specific": c, "general": payment }))?));
            }
            b.execute("diagram.connect-all", &json!({ "diagram": d }))?;
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    session.mark_saved().map_err(|e| e.to_string())?;
    let gens: [String; 3] = gens.try_into().map_err(|_| "three generalizations".to_string())?;
    Ok((gens, payment))
}

#[cfg(any(test, feature = "snapshot"))]
pub fn put_literals(cx: &mut Ctx, enumeration: Uuid, names: &[&str]) -> Result<(), String> {
    let session = cx.session.as_mut().ok_or("the literals need a session")?;
    session
        .batch("Add literal", |b| {
            for name in names {
                b.execute("uml.literal.add", &json!({ "enumeration": enumeration.to_string(), "name": name }))?;
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    session.mark_saved().map_err(|e| e.to_string())
}

#[cfg(any(test, feature = "snapshot"))]
pub(crate) fn sample_model(st: &mut Store, model: Obj) -> Result<Obj, archforge_mof::Invalid> {
    use archforge_mof::Value;
    use archforge_uml as u;
    let named = |st: &mut Store, class, name: &str| -> Result<Obj, archforge_mof::Invalid> {
        let o = st.create(class)?;
        if !name.is_empty() {
            st.set(o, u::named_element::NAME, Value::str(name))?;
        }
        Ok(o)
    };
    let pkg = named(st, u::PACKAGE, "Commerce")?;
    st.push(model, archforge_core::model::MEMBER, Value::Ref(pkg))?;
    let held = named(st, u::PACKAGE, u::members::TYPES)?;
    st.push(model, archforge_core::model::MEMBER, Value::Ref(held))?;
    let mut types = std::collections::BTreeMap::new();
    for t in ["Integer", "String", "Date", "Money", "Boolean"] {
        let o = named(st, u::PRIMITIVE_TYPE, t)?;
        st.push(held, u::package::PACKAGED_ELEMENT, Value::Ref(o))?;
        types.insert(t, o);
    }
    let public = Value::Enum(0);
    let private = Value::Enum(1);
    let bounds = |st: &mut Store, o: Obj, lower: i64, upper: Option<u64>| -> Result<(), archforge_mof::Invalid> {
        let l = st.create(u::LITERAL_INTEGER)?;
        st.set(l, u::literal_integer::VALUE, Value::Int(lower))?;
        st.set(o, u::multiplicity_element::LOWER_VALUE, Value::Ref(l))?;
        let h = st.create(u::LITERAL_UNLIMITED_NATURAL)?;
        st.set(h, u::literal_unlimited_natural::VALUE, Value::Unlimited(upper))?;
        st.set(o, u::multiplicity_element::UPPER_VALUE, Value::Ref(h))
    };
    let class = |st: &mut Store, name: &str, abstract_: bool| -> Result<Obj, archforge_mof::Invalid> {
        let c = named(st, u::CLASS, name)?;
        if abstract_ {
            st.set(c, u::class::IS_ABSTRACT, Value::Bool(true))?;
        }
        st.push(pkg, u::package::PACKAGED_ELEMENT, Value::Ref(c))?;
        Ok(c)
    };
    let attribute = |st: &mut Store, c: Obj, name: &str, ty: Obj, vis: &Value| -> Result<Obj, archforge_mof::Invalid> {
        let a = named(st, u::PROPERTY, name)?;
        st.set(a, u::typed_element::TYPE, Value::Ref(ty))?;
        st.set(a, u::named_element::VISIBILITY, vis.clone())?;
        st.push(c, u::class::OWNED_ATTRIBUTE, Value::Ref(a))?;
        Ok(a)
    };
    let operation = |st: &mut Store, c: Obj, name: &str, params: &[(&str, Obj)], returns: Option<Obj>, abstract_: bool| {
        let op = named(st, u::OPERATION, name)?;
        st.set(op, u::named_element::VISIBILITY, Value::Enum(0))?;
        if abstract_ {
            st.set(op, u::behavioral_feature::IS_ABSTRACT, Value::Bool(true))?;
        }
        for (p, ty) in params {
            let param = named(st, u::PARAMETER, p)?;
            st.set(param, u::typed_element::TYPE, Value::Ref(*ty))?;
            st.push(op, u::operation::OWNED_PARAMETER, Value::Ref(param))?;
        }
        if let Some(ty) = returns {
            let r = st.create(u::PARAMETER)?;
            st.set(r, u::parameter::DIRECTION, Value::Enum(3))?;
            st.set(r, u::typed_element::TYPE, Value::Ref(ty))?;
            st.push(op, u::operation::OWNED_PARAMETER, Value::Ref(r))?;
        }
        st.push(c, u::class::OWNED_OPERATION, Value::Ref(op))
    };
    let t = |n: &str| types.get(n).copied().unwrap_or(pkg);
    let customer = class(st, "Customer", false)?;
    attribute(st, customer, "id", t("Integer"), &public)?;
    attribute(st, customer, "email", t("String"), &private)?;
    operation(st, customer, "rename", &[("name", t("String"))], None, false)?;
    let order = class(st, "Order", false)?;
    attribute(st, order, "id", t("Integer"), &public)?;
    attribute(st, order, "placedAt", t("Date"), &public)?;
    operation(st, order, "total", &[], Some(t("Money")), false)?;
    let line = class(st, "OrderLine", false)?;
    attribute(st, line, "quantity", t("Integer"), &public)?;
    let product = class(st, "Product", false)?;
    attribute(st, product, "sku", t("String"), &public)?;
    let price = attribute(st, product, "price", t("Money"), &public)?;
    bounds(st, price, 0, Some(1))?;
    let catalog = class(st, "Catalog", false)?;
    attribute(st, catalog, "name", t("String"), &public)?;
    let payment = class(st, "Payment", true)?;
    attribute(st, payment, "amount", t("Money"), &public)?;
    operation(st, payment, "authorise", &[], Some(t("Boolean")), true)?;
    let card = class(st, "CardPayment", false)?;
    attribute(st, card, "cardNumber", t("String"), &private)?;
    let pricing = class(st, "PricingService", false)?;
    operation(st, pricing, "price", &[("product", product)], Some(t("Money")), false)?;
    type EndSpec<'a> = (Obj, &'a str, i64, Option<u64>, u32, Option<Obj>);
    let associate = |st: &mut Store, name: &str, ends: [EndSpec<'_>; 2]| -> Result<Obj, archforge_mof::Invalid> {
        let a = named(st, u::ASSOCIATION, name)?;
        st.push(pkg, u::package::PACKAGED_ELEMENT, Value::Ref(a))?;
        for (ty, role, lower, upper, aggregation, owner) in ends {
            let end = named(st, u::PROPERTY, role)?;
            st.set(end, u::typed_element::TYPE, Value::Ref(ty))?;
            st.set(end, u::property::AGGREGATION, Value::Enum(aggregation))?;
            bounds(st, end, lower, upper)?;
            st.push(a, u::association::MEMBER_END, Value::Ref(end))?;
            match owner {
                Some(c) => {
                    st.push(c, u::class::OWNED_ATTRIBUTE, Value::Ref(end))?;
                }
                None if !st.list(a, u::association::OWNED_END)?.contains(&Value::Ref(end)) => {
                    st.push(a, u::association::OWNED_END, Value::Ref(end))?;
                }
                None => {}
            }
        }
        Ok(a)
    };
    associate(st, "places", [(customer, "customer", 1, Some(1), 0, None), (order, "orders", 0, None, 0, Some(customer))])?;
    associate(st, "", [(order, "order", 1, Some(1), 0, None), (line, "lines", 1, None, 2, Some(order))])?;
    associate(st, "", [(line, "", 0, None, 0, None), (product, "product", 1, Some(1), 0, Some(line))])?;
    associate(st, "lists", [(catalog, "", 0, None, 0, None), (product, "products", 0, None, 1, Some(catalog))])?;
    associate(st, "paid by", [(order, "order", 1, Some(1), 0, Some(payment)), (payment, "payment", 0, Some(1), 0, Some(order))])?;
    let g = st.create(u::GENERALIZATION)?;
    st.set(g, u::generalization::GENERAL, Value::Ref(payment))?;
    st.push(card, u::classifier::GENERALIZATION, Value::Ref(g))?;
    let dep = st.create(u::DEPENDENCY)?;
    st.push(pkg, u::package::PACKAGED_ELEMENT, Value::Ref(dep))?;
    st.push(dep, u::dependency::CLIENT, Value::Ref(order))?;
    st.push(dep, u::dependency::SUPPLIER, Value::Ref(pricing))?;
    Ok(pkg)
}

#[cfg(any(test, feature = "snapshot"))]
pub fn open_sample(cx: &mut Ctx) -> Result<Uuid, String> {
    use archforge_mof::rows;
    let fail = |e: &dyn std::fmt::Display| e.to_string();
    let session = cx.session.as_ref().ok_or("the sample needs a session")?;
    let (tables, junctions) = archforge_notations::NOTATIONS.storage();
    let counter = |start: u64| {
        let n = std::sync::atomic::AtomicU64::new(start);
        Box::new(move || {
            let i = n.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&i.to_be_bytes());
            archforge_mof::Uuid::v7(1_761_670_800_000, r)
        })
    };
    let mut st = archforge_notations::NOTATIONS.store(counter(1 << 31)).map_err(|e| fail(&e))?;
    rows::restore(&mut st, &rows::snapshot(session.doc(), &tables, &junctions).map_err(|e| fail(&e))?, &tables, &junctions).map_err(|e| fail(&e))?;
    let model = st.alive().find(|o| st.class_of(*o).ok() == Some(archforge_core::MODEL)).ok_or("the project has no model root")?;
    let pkg = sample_model(&mut st, model).map_err(|e| fail(&e))?;
    let pkg_uuid = st.uuid(pkg).map_err(|e| fail(&e))?;
    let back = rows::snapshot(&st, &tables, &junctions).map_err(|e| fail(&e))?;
    let mut session = archforge_notations::NOTATIONS.session_from_rows(&back, counter(1 << 32))?;
    let id = |v: serde_json::Value| v.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
    let run = |session: &mut archforge_notations::Session, command: &str, params: serde_json::Value| -> Result<String, String> {
        session.execute(command, &params).map(|o| id(o.value)).map_err(|e| format!("{command}: {e}"))
    };
    let store = session.doc();
    let pkg = store.by_uuid(pkg_uuid).ok_or("the sample's package")?;
    let uuid = |o: Obj| store.uuid(o).map(|u| u.to_string()).unwrap_or_default();
    let by_name = |n: &str| classifiers(store, pkg).into_iter().find(|c| name(store, *c) == n);
    let layout = [
        ("Customer", 80, 80),
        ("Order", 560, 80),
        ("PricingService", 1040, 80),
        ("Product", 80, 400),
        ("OrderLine", 560, 400),
        ("Payment", 1040, 400),
        ("Catalog", 80, 700),
        ("CardPayment", 1040, 700),
    ];
    let placed: Vec<(String, i32, i32, f64)> = layout
        .iter()
        .filter_map(|(n, x, y)| {
            let c = by_name(n)?;
            let height = members_height(archforge_uml::members::attributes(store, c).len(), archforge_uml::members::operations(store, c).len());
            Some((uuid(c), *x, *y, height))
        })
        .collect();
    let lines: Vec<(String, bool)> = store
        .alive()
        .filter(|o| store.class_of(*o).is_ok_and(archforge_uml::is_relationship))
        .map(|o| (uuid(o), !name(store, o).is_empty()))
        .collect();
    let pkg_id = uuid(pkg);
    let d = run(&mut session, "diagram.add", serde_json::json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": pkg_id, "name": "Commerce" }))?;
    for (c, x, y, h) in &placed {
        run(&mut session, "diagram.place", serde_json::json!({ "diagram": d, "element": c, "x": x, "y": y, "width": 290, "height": h }))?;
    }
    run(&mut session, "diagram.connect-all", serde_json::json!({ "diagram": d }))?;
    for (line, named) in lines.iter().filter(|(_, named)| *named) {
        let store = session.doc();
        let edge = store
            .by_uuid(archforge_mof::Uuid::parse(line).ok_or("a line's id")?)
            .and_then(|l| archforge_diagram::views_of(store, l).1.first().copied())
            .and_then(|e| store.uuid(e).ok());
        if let (Some(edge), true) = (edge, named) {
            run(&mut session, "diagram.label", serde_json::json!({ "edge": edge.to_string(), "kind": "name", "at": "middle" }))?;
        }
    }
    run(&mut session, "view.select", serde_json::json!({ "ids": [] }))?;
    session.mark_saved().map_err(|e| e.to_string())?;
    *cx.session = Some(session);
    let d = Uuid::parse(&d).ok_or("the diagram's id")?;
    cx.requests.push(Request::ExpandRows(Uuid::parse(&pkg_id).into_iter().collect()));
    archforge_shell_api::canvas::open_cx(cx, d);
    Ok(d)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use archforge_shell_api::i18n::{LANGUAGES, register};
    use archforge_shell_api::notation_ui::NotationUi;

    fn catalogue_files(dir: &Path, under: &str, out: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type().unwrap().is_dir() {
                catalogue_files(&entry.path(), &format!("{under}{name}/"), out);
            } else if name.ends_with(".tsv") {
                out.push(format!("{under}{name}"));
            }
        }
    }

    #[test]
    fn every_catalogue_in_the_folder_is_registered() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("i18n");
        let mut files = Vec::new();
        catalogue_files(&dir, "", &mut files);
        files.sort();
        let catalogues = super::UmlUi.catalogues();
        let mut registered: Vec<&str> = catalogues.iter().map(|rows| rows.catalogue).collect();
        registered.sort();
        assert_eq!(files, registered, "a catalogue the build checks is a registered one, and the other way round");
        let languages: Vec<&str> = LANGUAGES.iter().map(|l| l.code).collect();
        assert_eq!(catalogues.iter().map(|rows| rows.code).collect::<Vec<_>>(), languages, "one for each language, in the languages' order");
        assert_eq!(register(catalogues), Ok(()), "the machinery takes UML's catalogues");
    }
}
