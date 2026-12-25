//! What UML brings to the shell: the UML structure diagram's tools and gestures (the
//! classifier tool places a class, an interface, an enumeration, a data type or a primitive type
//! named in place, its card renames in place; the Model menu's rows arm its tools with each kind
//! they make), and its packages and classifiers in the Models tree,
//! the search and Properties. An enumeration's literals are typed on its card and edited in
//! Properties and Models, as a class's members are (AR-122); a data type's attributes and
//! operations as a class's (AR-123); a primitive type has none (AR-124). The built-in types in the
//! package Types stay out of Models and the search, as they did before primitive types were a kind.

use std::collections::BTreeSet;

use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::screens::ScreensPart;
use archforge_uml::commands::{classifiers, package_of, packages};
use egui::Rect;
use serde_json::json;

use crate::uml_classifier::Classifier;
use crate::uml_panel::{MemberKind, member_of};
use crate::uml_relate::Relate;
use crate::uml_state::uml;
use crate::uml_use_case::UmlUseCaseKind;
use crate::ux::{Palette, icons};
use archforge_shell_api::canvas::Tool;
use archforge_shell_api::cx::{Ctx, CtxRef, Request};
use archforge_shell_api::editing::Action;
use archforge_shell_api::explorer::fresh_name;
use archforge_shell_api::i18n::{Rows, fmt, tr, tr_ctx, trn};
use archforge_shell_api::kinds::{DiagramKind, KindTool, MenuRow, ModelRow, Press, ToolUse};
use archforge_shell_api::notation_ui::{
    Added, Agent, ChatKind, Entry, Layer, NotationState, NotationUi, Offer, Overlaid, Problem, Removal, Row, Subject, Tree, Words,
};

fn class(store: &Store, o: Obj) -> Option<archforge_mof::ClassId> {
    store.class_of(o).ok()
}

/// The name of `o`, empty when it has none.
fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

/// Whether `o` is a class, an interface, an enumeration, a data type or a primitive type.
fn classifier(store: &Store, o: Obj) -> bool {
    class(store, o).is_some_and(archforge_uml::is_classifier)
}

/// Whether `o` has members to add on its card: a primitive type has none.
fn has_member_kinds(store: &Store, o: Obj) -> bool {
    Classifier::of(store, o).is_none_or(|k| k.has_members())
}

/// A package's classifiers as Models and the search show them: every one but the built-in types,
/// which stay out of sight in Types as they always have.
fn shown_classifiers(store: &Store, package: Obj) -> Vec<Obj> {
    classifiers(store, package).into_iter().filter(|c| !archforge_uml::members::is_built_in(store, *c)).collect()
}

/// Whether `o` is an enumeration.
fn is_enumeration(store: &Store, o: Obj) -> bool {
    class(store, o) == Some(archforge_uml::ENUMERATION)
}

/// The enumeration `o` is, or the one whose literal it is: where Models' `+` adds a literal.
fn enumeration_at(store: &Store, o: Obj) -> Option<Obj> {
    if is_enumeration(store, o) {
        return Some(o);
    }
    member_of(store, o).filter(|(_, kind)| *kind == MemberKind::Literal).map(|(e, _)| e)
}

/// The classifier a member or a literal belongs to: what Properties shows for it.
fn owner_of(store: &Store, o: Obj) -> Option<Obj> {
    member_of(store, o).map(|(c, _)| c)
}

/// The context of `o` when it is a constraint: the classifier or package whose panel shows it.
fn constraint_context(store: &Store, o: Obj) -> Option<Obj> {
    archforge_uml::constraints::is_constraint(store, o).then(|| archforge_uml::constraints::context_of(store, o)).flatten()
}

/// The diagrams the removal of `objs` hands up, a sentence for each package that takes some, as
/// `element.remove` moves them (`archforge_uml::commands::diagrams_handed_up`, AR-677):
/// `2 diagrams move to Commerce.`
fn diagrams_handed_up(store: &Store, objs: &[Obj]) -> Vec<String> {
    let said = |(to, n): (Obj, usize)| {
        let line = trn("{n} diagram moves to {parent}.", "{n} diagrams move to {parent}.", u64::try_from(n).unwrap_or(u64::MAX));
        fmt(&line, &[("parent", &name(store, to))])
    };
    archforge_uml::commands::diagrams_handed_up(store, objs).into_iter().map(said).collect()
}

/// The UML structure diagram in the shell.
pub struct UmlKind;

/// The classifier tool: a class, or the kind its chevron's menu chose.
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
const RELATIONSHIP_TOOL: KindTool = KindTool {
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

/// Every tool of a UML structure diagram.
const TOOLS: &[KindTool] = &[CLASSIFIER_TOOL, PACKAGE_TOOL, RELATIONSHIP_TOOL, OBJECT_TOOL, LINK_TOOL];
/// A class diagram's toolbar, Object in the classifier tool's menu and Link in the Relationship
/// tool's: a button for either, or More, would leave the minimap no room in a 1440 × 900 window with
/// Models and Properties open (AR-945).
const CLASS_TOOLS: &[KindTool] =
    &[KindTool { also: &[OBJECT_TOOL], ..CLASSIFIER_TOOL }, PACKAGE_TOOL, KindTool { also: &[LINK_TOOL], ..RELATIONSHIP_TOOL }];
/// A package diagram's toolbar: packages and the relationships between them; its More opens the
/// classifier tool's kinds, Object and Link.
const PACKAGE_TOOLS: &[KindTool] = &[PACKAGE_TOOL, RELATIONSHIP_TOOL];
/// An object diagram's toolbar: objects, the links between them and the classifiers they are
/// instances of; its More opens Package and the Relationship tool's kinds.
const OBJECT_TOOLS: &[KindTool] = &[OBJECT_TOOL, LINK_TOOL, CLASSIFIER_TOOL];

/// A row of the Model menu that arms the classifier tool with `$kind`, as the tool's own menu does.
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

/// A row of the Model menu that arms the Relationship tool with `$kind`, as the tool's own menu does.
macro_rules! relation_row {
    ($id:literal, $kind:ident) => {
        ModelRow {
            key: $id,
            word: || tr(Relate::$kind.word()),
            tool: Tool::Connect(crate::uml_relate::TOOL),
            choice: Some(|states| {
                if let Some(uml) = crate::uml_state::uml_mut(states) {
                    uml.relation = Relate::$kind;
                }
            }),
        }
    };
}

/// A UML structure diagram's rows of the Model menu: the classifier tool's kinds, Package, Object
/// and Link, then the Relationship tool's sections.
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
        relation_row!("model.relate.association", Association),
        relation_row!("model.relate.directed", Directed),
        relation_row!("model.relate.aggregation", Aggregation),
        relation_row!("model.relate.composition", Composition),
        relation_row!("model.relate.generalization", Generalization),
        relation_row!("model.relate.dependency", Dependency),
    ],
    &[relation_row!("model.relate.realization", Realization), relation_row!("model.relate.association-class", AssociationClass)],
    &[relation_row!("model.relate.n-ary", NAry), relation_row!("model.relate.template-binding", TemplateBinding)],
    &[
        relation_row!("model.relate.package-import", PackageImport),
        relation_row!("model.relate.package-access", PackageAccess),
        relation_row!("model.relate.package-merge", PackageMerge),
    ],
];

impl DiagramKind for UmlKind {
    /// The diagram kind this shell part draws: the UML structure diagram.
    fn kind(&self) -> &'static str {
        archforge_uml::STRUCTURE_DIAGRAM
    }

    /// A class, package or object diagram, a class diagram unless said otherwise (AR-957).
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

    /// The face of a Model menu row in the toolbar's More: the kind of classifier it places, a
    /// package, an object, a link, or the kind of relationship it draws, as their tools show them.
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
        let kind = Relate::ALL.into_iter().find(|k| key.strip_prefix("model.relate.") == Some(k.key()))?;
        crate::uml_relate::sample(paint, at, at + egui::vec2(44.0, 0.0), kind, ink, p.surface);
        Some(44.0)
    }

    fn menu_rows(&self) -> &'static [&'static [ModelRow]] {
        MENU_ROWS
    }

    /// Its card's name in the New diagram dialog: "UML structure diagram".
    fn word(&self) -> String {
        tr("UML structure diagram")
    }

    /// Its group's name in the Diagrams explorer: "UML structure diagrams".
    fn group_word(&self) -> String {
        tr("UML structure diagrams")
    }

    /// Its card's sentence: what a UML structure diagram holds.
    fn description(&self) -> String {
        tr("Classes, packages and the relationships between them.")
    }

    /// The New diagram dialog's title once it is chosen: "New UML structure diagram".
    fn new_word(&self) -> String {
        tr("New UML structure diagram")
    }

    /// Two class cards joined by an association: Order with its compartments, and Customer; 148 px
    /// wide, so the picture shows them whole with a card for each kind beside it.
    fn sketch(&self, paint: &egui::Painter, p: &crate::ux::Palette, r: egui::Rect) {
        use egui::{Stroke, StrokeKind, pos2, vec2};
        let at = |x: f32, y: f32| r.center() + vec2(x - 74.0, y - 50.0);
        let order = egui::Rect::from_min_size(at(0.0, 14.0), vec2(64.0, 70.0));
        let customer = egui::Rect::from_min_size(at(84.0, 26.0), vec2(64.0, 46.0));
        // The sample classes' names, in the user's language, as the rest of the card is.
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

    /// Before the model has its root package, a new UML structure diagram goes into the root, named
    /// after the project and made on Create (owner, 2026-11-04); after, "New package" makes a
    /// package in it.
    fn new_owner_in(&self, store: &Store) -> String {
        home_name(store).unwrap_or_else(|| self.new_owner())
    }

    fn owners(&self, store: &Store) -> Vec<Obj> {
        archforge_uml::commands::all_packages(store)
    }

    fn owner_of(&self, store: &Store, selected: Obj) -> Option<Obj> {
        if class(store, selected) == Some(archforge_uml::PACKAGE) { Some(selected) } else { package_of(store, selected) }
    }

    /// A package named `name` for a new UML structure diagram to be of, or the root package while
    /// the model has none yet. A refusal comes back in plain words
    /// ([`archforge_shell_api::panels::refusal`]).
    fn add_owner(&self, cx: &mut Ctx, name: &str) -> Result<String, String> {
        let Some((command, params)) = cx.session.as_ref().map(|s| new_package(s.doc(), name)) else {
            return Err(tr("The model could not be opened"));
        };
        let made = archforge_shell_api::panels::run_cx(cx, command, params);
        made.map(|v| v.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
    }

    /// A classifier takes part in the UML structure diagram's gestures, and so do a package, which
    /// a dependency joins, and an object, which a link joins. Neither of those has a row to add, so
    /// no second adorner and no menu.
    fn takes_part(&self, store: &Store, element: Obj) -> bool {
        classifier(store, element) || class(store, element) == Some(archforge_uml::PACKAGE) || crate::uml_objects::is_object(store, element)
    }

    /// A class, an interface, an enumeration, a data type or a primitive type, as the classifier
    /// tool's kind says, in the diagram's package, its card (a primitive type's a header's height)
    /// centred under the click, as one undo step; then its name is open for typing.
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
        let Some(name) = fresh_name(kind.stem(), classifiers(store, package).into_iter().map(|c| name(store, c)), false) else {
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
                    cx.canvas.rename =
                        Some(archforge_shell_api::editing::NodeRename { node, element: class, text: name, opened: true, refused: None });
                    cx.canvas.focused = true;
                }
                cx.canvas.tool = archforge_shell_api::canvas::Tool::Select;
            }
            Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
        }
    }

    /// The classifier tool shows the kind it places, the Relationship tool the kind it draws.
    fn tool_face(&self, cx: &CtxRef, paint: &egui::Painter, p: &Palette, key: &str, b: Rect, ink: crate::ux::Colour, active: bool) -> bool {
        match key {
            crate::uml_classifier::TOOL => crate::uml_classifier::tool_face(cx, paint, b, ink),
            crate::uml_relate::TOOL => crate::uml_relate::tool_face(cx, paint, p, b, ink, active),
            _ => return false,
        }
        true
    }

    /// The classifier tool's tooltip names the kind it places; the Relationship tool's says which
    /// way a realization runs.
    fn tool_hint(&self, cx: &CtxRef, key: &str) -> Option<String> {
        match key {
            crate::uml_classifier::TOOL => Some(uml(cx.notation_states).map(|uml| uml.classifier).unwrap_or_default().word()),
            crate::uml_relate::TOOL => crate::uml_relate::tool_hint(cx),
            _ => None,
        }
    }

    /// A link starts only at an object, a relationship never at one, and a realization only at a
    /// class: from anything else the tool starts no line.
    fn line_start_problem(&self, cx: &CtxRef, store: &Store, tool: &'static str, element: Obj) -> Option<String> {
        match tool {
            crate::uml_relate::TOOL => crate::uml_relate::start_problem(cx, store, element),
            crate::uml_link_draw::TOOL => crate::uml_link_draw::start_problem(store, element),
            _ => None,
        }
    }

    /// The classifier tool's menu or the Relationship tool's, as the toolbar of the diagram shown has
    /// it.
    fn popover(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, chevron: Rect, key: &str) {
        let ty = archforge_shell_api::kinds::active_type(&[&UmlKind], cx.canvas, cx.session.as_ref());
        let tool = self.tools_for(ty).iter().find(|t| t.chevron.is_some_and(|(opens, _)| opens == key));
        let also = tool.map_or(&[][..], |t| t.also);
        if key == crate::uml_classifier::KINDS {
            crate::uml_classifier::popover(cx, ui, p, r, chevron, also);
        } else {
            crate::uml_relate::popover(cx, ui, p, r, chevron, also);
        }
    }

    /// The chosen kind of relationship drawn between the classes of two nodes, or a link between
    /// their objects.
    fn connect(&self, cx: &mut Ctx, tool: &'static str, d: Obj, from_node: Uuid, to_node: Uuid) {
        if tool == crate::uml_link_draw::TOOL {
            crate::uml_link_draw::connect(cx, d, from_node, to_node);
        } else {
            crate::uml_relate::connect(cx, d, from_node, to_node);
        }
    }

    /// A dependency or an import chosen among those of its kind that join the two ends of a line
    /// drawn again (402-J2).
    fn reuse(&self, cx: &mut Ctx, chooser: archforge_shell_api::relationship_reuse::Chooser, chosen: Uuid) {
        crate::uml_relate::choose(cx, chooser, chosen);
    }

    /// An import's visibility in the chooser's row, as the model has it now (400-13).
    fn reuse_detail(&self, store: &Store, kind: &'static str, id: Uuid) -> Option<Vec<String>> {
        crate::uml_relate::detail_now(store, kind, id)
    }

    /// The chosen kind of relationship dropped on empty canvas: a new classifier there, related to
    /// the node's. A link makes no object there, and says so.
    fn connect_to_new(&self, cx: &mut Ctx, tool: &'static str, d: Obj, from_node: Uuid, x: f64, y: f64) {
        if tool == crate::uml_link_draw::TOOL {
            crate::uml_link_draw::dropped_on_nothing(cx);
        } else {
            crate::uml_relate::connect_to_new(cx, d, from_node, x, y);
        }
    }

    /// A relationship's ends drag onto another class, a link's onto another object.
    fn reconnects(&self, store: &Store, element: Obj) -> Option<String> {
        Some(moves_end(store, element))
    }

    /// Moves an end of a selected line onto the classifier of `to_node`, a dependency's onto a
    /// package as well, and an import's onto a package alone, the Relationship tool's rules kept, on
    /// the revision `at` the drag began on.
    fn reconnect(&self, cx: &mut Ctx, element: Uuid, source: bool, to_node: Uuid, at: archforge_engine::Revision) {
        crate::uml_relate::reconnect(cx, element, source, to_node, at);
    }

    /// Renames a card's element in place: a package, a classifier or an object, through its own
    /// command. An object's name alone is typed, never its classifiers, and none makes it anonymous.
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

    /// A package's name is typed in its tab, which grows with it (AR-113).
    fn name_field(&self, paint: &egui::Painter, store: &Store, node: Obj, rect: Rect, text: &str, z: f32) -> Option<(Rect, crate::ux::Type)> {
        crate::uml_package::name_field(paint, store, node, rect, text, z)
    }

    /// A class, an interface, an enumeration, a data type, a package or an object on the diagram goes
    /// from the model with ⇧⌫ (AR-95), and so does what a diamond shows: an n-ary association
    /// (AR-128) or a link of one (AR-965).
    fn deletes(&self, store: &Store, element: Obj) -> bool {
        classifier(store, element)
            || matches!(class(store, element), Some(c) if c == archforge_uml::PACKAGE || c == archforge_uml::CONSTRAINT)
            || crate::uml_nary::is_diamond(store, element)
            || crate::uml_objects::is_object(store, element)
    }

    /// A package or an object on a UML structure diagram renames in place with a double click, as a
    /// class does.
    fn renames_in_place(&self, store: &Store, element: Obj) -> bool {
        class(store, element) == Some(archforge_uml::PACKAGE) || crate::uml_objects::is_object(store, element)
    }

    /// A double click anywhere on a constraint's braces or note opens its editor (AR-133).
    fn opens_on_double_click(&self, store: &Store, element: Obj) -> bool {
        crate::uml_constraint_draw::opens_on_double_click(store, element)
    }

    /// The member at `row` of the classifier's card (its attributes, then its operations; an
    /// enumeration's literals), or a new attribute (a new literal), typed in place on the card, or
    /// in Properties' editor where the card cannot hold it. A primitive type has no member to open.
    fn open(&self, cx: &mut Ctx, element: Uuid, row: Option<usize>) {
        // A constraint's braces or note open its editor in its context's Properties (AR-133).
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
        // Typed in place on the card; Properties' editor where the card cannot hold it.
        if crate::uml_inline::open(cx, element, kind, target) {
            return;
        }
        let _ = archforge_shell_api::panels::run_cx(cx, "view.select", json!({ "ids": [element.to_string()] }));
        cx.requests.push(Request::ShowPanel(archforge_shell_api::state::Panel::Properties));
        crate::uml_panel::open(cx, element, kind, target);
    }

    /// A selected card's second adorner adds an attribute, or an enumeration's a literal; a
    /// primitive type's card has none, nor the menu's row or ⌘↩ that go with it, and a package's
    /// none either.
    fn adorner(&self, store: &Store, element: Obj) -> Option<(&'static str, &'static str)> {
        if !classifier(store, element) || !has_member_kinds(store, element) {
            return None;
        }
        Some(if is_enumeration(store, element) { ("add-literal", "Add literal") } else { ("add-attribute", "Add attribute") })
    }

    /// A class's operation, typed in place as its attribute is; an enumeration takes no operation,
    /// so ⇧⌘↩ adds nothing to it.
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

    /// The + of each compartment: a class's attributes and operations, an enumeration's literals; a
    /// primitive type's card has no compartment.
    fn card_controls(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, clip: Rect, rect: Rect, element: Uuid) {
        crate::uml_inline::add_buttons(cx, ui, p, clip, rect, element);
    }

    /// A class's menu adds its new row after Open in Models, as its second adorner names it (an
    /// attribute, an enumeration's literal), typed in place as ⌘↩ opens it; a primitive type's adds
    /// none. A package's card opens no menu.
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

    /// An n-ary association drawn class by class, Add end waiting on a class (AR-128), and a link
    /// drawn object by object (AR-965).
    fn pointer(&self, cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
        crate::uml_nary::pointer(cx, press).or_else(|| crate::uml_link_draw::pointer(cx, press))
    }

    /// The menu of an n-ary association from its diamond or a leg (AR-128), and the set actions
    /// from a generalization's line (AR-129).
    fn secondary_click(&self, _cx: &CtxRef, press: &Press<'_>) -> Option<Action> {
        crate::uml_nary::secondary_click(press).or_else(|| crate::uml_sets::secondary_click(press))
    }

    /// An n-ary association's drawing, or Add end (AR-128), and a link's drawing (AR-965): Enter,
    /// Backspace and Escape.
    fn keys(&self, cx: &mut Ctx, ui: &egui::Ui, d: Obj) -> bool {
        crate::uml_nary::keys(cx, ui, d) || crate::uml_link_draw::keys(cx, ui)
    }

    /// The classifier tool's menu of kinds.
    fn popover_takes_keys(&self, key: &str) -> bool {
        crate::uml_classifier::takes_keys(key)
    }

    /// The generalization sets of the diagram's generalizations (AR-129).
    fn also_selects(&self, store: &Store, lines: &[Obj]) -> Vec<Obj> {
        crate::uml_sets::sets_of_lines(store, lines)
    }

    /// A classifier from the tree (a primitive type a header's height), with its lines to the classifiers the
    /// diagram shows; one already there is said so and left. An association class's card comes
    /// with its own line too, where the diagram shows both its classes.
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
        // A stereotype goes onto its profile's diagram with the metaclasses it extends (AR-134).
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
            // A line the diagram draws already (an association class's, its card not yet placed) stays as it is.
            .filter(|l| archforge_diagram::views_of(store, *l).1.iter().all(|e| archforge_diagram::diagram_of(store, *e) != Some(d)))
            // The legs of n-ary associations whose diamond this diagram shows, from their ends at
            // the classifier (AR-128).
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

    /// A diagram a package owns shows that package's effective contents (399-A).
    fn effective(&self) -> Option<&'static dyn archforge_shell_api::effective::EffectiveContents> {
        Some(&crate::effective::VIEW)
    }

    /// On a package's diagram, package navigation: a landing after a switch, ⌘↓ and ⌘↑, the zoom
    /// keys, and a zoom across a package's threshold (AR-95).
    fn before_draw(&self, cx: &mut Ctx, ui: &egui::Ui, r: Rect, d: Obj) {
        crate::uml_package_nav::before_draw(cx, ui, r, d);
    }

    /// On a package's diagram, the path bar and a selected package's Open (AR-95).
    fn after_draw(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, d: Obj, corner: Option<Rect>) -> f32 {
        crate::uml_package_nav::after_draw(cx, ui, p, r, d, corner)
    }

    /// An n-ary association's leg starts at its diamond's outline (AR-128).
    fn line_start(&self, d: &archforge_shell_api::canvas::Drawing<'_>, source: Obj, tip: egui::Pos2, next: egui::Pos2) -> Option<egui::Pos2> {
        crate::uml_nary::leg_start(d.store, source, || d.node_rect(source), tip, next)
    }

    /// An association end's qualifier box against its class, the line starting from its outer side
    /// (AR-127).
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

    /// A line's stereotypes, above its name (AR-135).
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

    /// A constraint note's dashed links to the nodes of the elements it constrains (AR-133).
    fn draw_links(
        &self,
        paint: &egui::Painter,
        d: &archforge_shell_api::canvas::Drawing<'_>,
        _: &mut archforge_shell_api::widgets::Registry,
        _: &egui::Ui,
    ) {
        crate::uml_constraint_draw::draw_links(paint, d);
    }

    /// The generalization sets across their members' lines (AR-129).
    fn draw_extras(
        &self,
        paint: &egui::Painter,
        d: &archforge_shell_api::canvas::Drawing<'_>,
        registry: &mut archforge_shell_api::widgets::Registry,
        ui: &egui::Ui,
    ) -> Vec<archforge_shell_api::kinds::ExtraLabel> {
        crate::uml_sets::draw_sets(paint, d, registry, ui)
    }

    /// A package's card: its tab, the path of its owners and its own diagram's thumbnail (AR-113,
    /// AR-565); an n-ary association's, its diamond (AR-128); a constraint's, its braces or its note
    /// (AR-133).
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

    /// A template's signature over its card's top-right corner (AR-130).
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

    /// A generalization set's label gets a node where it is let go, on this diagram alone (AR-129).
    fn place_label(&self, cx: &mut Ctx, d: Obj, element: Uuid, x: f64, y: f64) {
        crate::uml_sets::place_label(cx, d, element, x, y);
    }

    /// What an n-ary association's drawing has so far, or what Add end waits for (AR-128); what a
    /// link's has (AR-965).
    fn hint_bar(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, below: f32) {
        crate::uml_nary::hint_bar(cx, ui, p, r, below);
        crate::uml_link_draw::hint_bar(cx, ui, p, r, below);
    }
}

/// The name the model's root package takes, while the model has none yet: the project's. None once
/// the root is made.
pub(crate) fn home_name(store: &Store) -> Option<String> {
    if archforge_uml::commands::root_package(store).is_some() {
        return None;
    }
    let project = archforge_uml::commands::model(store).map(|m| archforge_core::name_of(store, m)).ok();
    Some(project.filter(|n| !n.trim().is_empty()).unwrap_or_else(|| tr("Model")))
}

/// The command that makes a package for a new UML diagram to be of, with its params: one named
/// `name`, or the root package while the model has none yet.
pub(crate) fn new_package(store: &Store, name: &str) -> (&'static str, serde_json::Value) {
    if archforge_uml::commands::root_package(store).is_some() { ("uml.package.add", json!({ "name": name })) } else { ("uml.model.root", json!({})) }
}

/// What the handle at an end of the line of `element` says on hover.
pub(crate) fn moves_end(store: &Store, element: Obj) -> String {
    if crate::uml_link_draw::link_shown(store, element).is_some() {
        tr("Drag onto another object to move this end")
    } else {
        tr("Drag onto another class to move this end")
    }
}

/// The Package tool: a package in the diagram's package, its card centred under the click, and the
/// package's own diagram named like it, made by `diagram.add` and so its default from the start, as
/// one undo step (AR-95, AR-581); then its name is open for typing.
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
                cx.canvas.rename =
                    Some(archforge_shell_api::editing::NodeRename { node, element: package, text: package_name, opened: true, refused: None });
                cx.canvas.focused = true;
            }
            cx.canvas.tool = archforge_shell_api::canvas::Tool::Select;
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}

/// A package dragged from Models onto a UML structure diagram, wherever the model owns it: another
/// branch, the root or the diagram's own package (AR-569). It is placed where it was let go, keeping its
/// owner, and, when it has no structure diagram yet, given one named like it by `diagram.add`, its
/// default from the start, as one undo step (AR-581). One the diagram shows already is said so and
/// left; one the diagram may not show, as on a profile's, is refused with the reason.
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

/// How tall a class's, an interface's or a data type's card is to show its members: its attributes, the dividing line and its
/// operations, an empty compartment a row; an enumeration's its literals; never less than a new
/// class nor more than a node may be. A primitive type's is its header alone.
fn content_height(store: &Store, c: Obj) -> f64 {
    if class(store, c) == Some(archforge_uml::PRIMITIVE_TYPE) {
        return archforge_uml::PRIMITIVE_TYPE_SIZE.1;
    }
    if is_enumeration(store, c) {
        return literals_height(archforge_uml::commands::literals(store, c).len());
    }
    members_height(archforge_uml::members::attributes(store, c).len(), archforge_uml::members::operations(store, c).len())
}

/// How tall an enumeration's card is to show `literals` rows in its one compartment, none a row.
pub fn literals_height(literals: usize) -> f64 {
    use archforge_shell_api::canvas::{CARD_FIRST_ROW, CARD_ROW};
    let slots = literals.max(1) as f64;
    (f64::from(CARD_FIRST_ROW) + f64::from(archforge_diagram::figure::CARD_FOOT) + slots * f64::from(CARD_ROW))
        .clamp(archforge_uml::CLASS_SIZE.1, archforge_diagram::rules::MAX_SIZE)
}

/// How tall a card is to show `attributes` and `operations` rows, each compartment padded at its
/// foot and the next at its head.
pub fn members_height(attributes: usize, operations: usize) -> f64 {
    use archforge_shell_api::canvas::{CARD_FIRST_ROW, CARD_ROW, COMPARTMENT_GAP};
    let rows = |n: usize| n.max(1) as f64;
    let slots = rows(attributes) + f64::from(COMPARTMENT_GAP) + rows(operations);
    (f64::from(CARD_FIRST_ROW) + f64::from(archforge_diagram::figure::CARD_FOOT) + slots * f64::from(CARD_ROW))
        .clamp(archforge_uml::CLASS_SIZE.1, archforge_diagram::rules::MAX_SIZE)
}

/// UML's screens part, as the app registers it (`archforge_shell_api::screens`): UML in the shell,
/// its structure diagram and its use case diagram. A package selected starts New diagram with the
/// first of them, the structure diagram.
pub const UML: ScreensPart = ScreensPart { ui: &UmlUi, kinds: &[&UmlKind, &UmlUseCaseKind] };

/// UML in the shell's explorers, search and panels.
pub struct UmlUi;

/// The findings of UML's one source in `store` at `at` (its session's `token()`), the thread's one
/// source the agents' listings read too, kept for that state, so a frame at the same revision
/// collects none again (the AR-400 judge's item 3).
pub(crate) fn findings_at(store: &Store, at: archforge_engine::Revision) -> std::sync::Arc<[archforge_uml::findings::Finding]> {
    archforge_uml::findings::shared(store, at)
}

/// UML's own catalogue of each language, in the order of `LANGUAGES`, embedded: the rows only
/// UML's screens name ([`NotationUi::catalogues`]).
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

    /// A package is the top of its rows in Models.
    fn is_top(&self, store: &Store, member: Obj) -> bool {
        class(store, member) == Some(archforge_uml::PACKAGE)
    }

    /// A package with the packages it holds, its classifiers but the built-in types, and each
    /// one's attributes and operations or literals, every level folded until opened.
    fn tree(&self, store: &Store, package: Obj, t: &Tree<'_>) -> Vec<Row> {
        package_rows(store, package, 0, t)
    }

    /// What Models' `+` offers at the selection: a literal first at an enumeration or one of its
    /// literals, then a class, an interface, an enumeration, a data type, an object and a package in
    /// its package, else a package.
    fn offers(&self, store: &Store, selection: Option<Obj>) -> Vec<Offer> {
        let offer = |key, word: String| Offer { key, word };
        // A classifier of each kind or a package goes into the selected package, or the package of
        // what is selected.
        match selection.and_then(|o| home_of(store, o)) {
            Some(_) => {
                let literal = selection.and_then(|o| enumeration_at(store, o)).map(|_| offer("literal", tr("Literal")));
                let mut out: Vec<Offer> = literal.into_iter().chain(Classifier::ALL.iter().map(|k| offer(k.key(), k.word()))).collect();
                out.push(offer("object", tr("Object")));
                out.push(offer("package", tr("Package")));
                out
            }
            None => vec![offer("package", tr("Package"))],
        }
    }

    /// Adds what the offer `key` names at the selection, with a fresh name free among its siblings.
    fn add(&self, cx: &mut Ctx, key: &str, sel: Option<Obj>) -> Option<Result<Added, String>> {
        let store = cx.session.as_ref()?.doc();
        let no_name = || Some(Err(tr("No free name is left")));
        let home = sel.and_then(|o| home_of(store, o));
        // The packages it sits under open, so its row shows.
        let mut parents: Vec<Uuid> = home.map(|h| chain(store, h)).unwrap_or_default().into_iter().filter_map(|p| store.uuid(p).ok()).collect();
        let out = match key {
            "literal" => {
                // At the end of the selected enumeration, or of the selected literal's, its card
                // growing to show it.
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
                // With nothing selected it goes into the root package, so its name is free there;
                // without a root yet, the packages at the top are the ones the root takes in.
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
            // Anonymous and unclassified, its name typed in place (AR-969).
            "object" => {
                let package_id = store.uuid(home?).ok()?;
                parents.push(package_id);
                archforge_shell_api::panels::run_cx(cx, "uml.object.add", json!({ "package": package_id.to_string() }))
            }
            key => {
                let kind = Classifier::ALL.into_iter().find(|k| k.key() == key)?;
                let package = home?;
                let Some(name) = fresh_name(kind.stem(), classifiers(store, package).into_iter().map(|c| name(store, c)), false) else {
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

    /// The command that renames `obj`, and the key that names it: a package, a classifier, a
    /// literal or an object renames in place.
    fn rename(&self, store: &Store, obj: Obj) -> Option<(&'static str, &'static str)> {
        match class(store, obj)? {
            c if c == archforge_uml::PACKAGE => Some(("uml.package.rename", "package")),
            c if c == archforge_uml::ENUMERATION_LITERAL => Some(("uml.literal.rename", "literal")),
            c if c == archforge_uml::GENERALIZATION_SET => Some(("uml.generalization-set.set", "set")),
            // A profile and a stereotype rename in place (AR-134).
            c if c == archforge_uml::PROFILE => Some(("uml.profile.rename", "profile")),
            c if c == archforge_uml::STEREOTYPE => Some(("uml.stereotype.set", "stereotype")),
            // An object, an empty name making it anonymous (AR-969).
            c if c == archforge_uml::INSTANCE_SPECIFICATION && crate::uml_objects::is_object(store, obj) => Some(("uml.object.rename", "object")),
            _ => Classifier::of(store, obj).map(Classifier::rename_command),
        }
    }

    /// A literal's name another literal of its enumeration has, whatever the case, said as the
    /// card and Properties say it.
    fn rename_refusal(&self, store: &Store, obj: Obj, name: &str) -> Option<String> {
        let (e, kind) = member_of(store, obj).filter(|(_, k)| *k == MemberKind::Literal)?;
        let (Ok(class), Ok(target)) = (store.uuid(e), store.uuid(obj)) else { return None };
        let edit = crate::uml_panel::MemberEdit { name: name.to_string(), ..crate::uml_panel::edit_of(Some(store), class, kind, Some(target)) };
        crate::uml_panel::literal_refusal(store, &edit)
    }

    /// The model's root package stays, the package Types while it keeps the built-in types, which
    /// Models does not show, and a slot with its object: said under the tree before anything is asked.
    fn remove_refusal(&self, uis: &[&'static dyn NotationUi], store: &Store, obj: Obj) -> Option<String> {
        // A profile, a stereotype or a package whose profiles its elements use stays (AR-134).
        if let Some(why) = crate::uml_profiles::removal_refusal(uis, store, obj) {
            return Some(why);
        }
        // A slot goes with its object alone (AR-969).
        if let Some(why) = crate::uml_objects::slot_refusal(store, obj) {
            return Some(why);
        }
        // The root holds Types too, so that it is the root is said first (AR-1052).
        if archforge_uml::commands::root_package(store) == Some(obj) {
            return crate::uml_said::said(uis, &archforge_engine::Reason::RootPackageKept);
        }
        let package = class(store, obj) == Some(archforge_uml::PACKAGE);
        archforge_uml::members::removal_problem(store, obj)
            .filter(|_| package)
            .map(|_| tr("Types keeps the built-in types, so it stays while it holds them"))
    }

    /// What goes with `objs`, a sentence for each there is, none counting what `objs` name themselves:
    /// the relationships, counted as `element.remove` takes them (`relationships_going`, AR-843): a
    /// classifier's, an association class going along taking what touches it too; a package with no
    /// parent's with everything in it; a nested package's own alone, as it hands what it holds up. Then
    /// the objects' slots, counted (AR-969), the links at them (AR-964), and the values that name them, or
    /// an object a package takes along, by their slots, `rex.owner` (AR-955); the classifiers nested in a
    /// classifier at any depth, by the names they read by, `Order::Priority` (AR-132); the use case
    /// diagrams of them and of everything they take along, by what the Diagrams list calls each, one with
    /// no name too (AR-992); and the stereotype applications on them and on what they take along,
    /// `«Entity» on Order` (AR-135), an element without a name by its kind as the notations of `uis` name
    /// it.
    fn consequences(&self, uis: &[&'static dyn NotationUi], store: &Store, objs: &[Obj]) -> Vec<String> {
        let one = objs.len() == 1;
        let n = |count: usize| u64::try_from(count).unwrap_or(u64::MAX);
        let mut said = Vec::new();
        let relationships = archforge_uml::commands::relationships_going(store, objs).len();
        if relationships > 0 {
            said.push(match one {
                true => trn("{n} relationship goes with it.", "{n} relationships go with it.", n(relationships)),
                false => trn("{n} relationship goes with them.", "{n} relationships go with them.", n(relationships)),
            });
        }
        // The objects' slots (AR-969), and the links at them (AR-964).
        let objects: Vec<Obj> = objs.iter().copied().filter(|o| crate::uml_objects::is_object(store, *o)).collect();
        said.extend(crate::uml_objects::slots_going(store, &objects, one));
        let links: BTreeSet<Obj> = objects.iter().flat_map(|o| archforge_uml::links::links_of(store, *o)).filter(|l| !objs.contains(l)).collect();
        if !links.is_empty() {
            said.push(match one {
                true => trn("{n} link goes with it.", "{n} links go with it.", n(links.len())),
                false => trn("{n} link goes with them.", "{n} links go with them.", n(links.len())),
            });
        }
        let names = |line: String, names: &[String]| fmt(&line, &[("names", &names.join(", "))]);
        let values = archforge_uml::objects::slots_losing_values(store, objs);
        if !values.is_empty() {
            let count = n(values.iter().map(|(_, n)| n).sum());
            // Each on its own, so slots that read alike carry no ids, which mean nothing to a person.
            let mut slots: Vec<String> =
                values.iter().flat_map(|(s, _)| archforge_uml::objects::slot_names(store, &[*s].into(), &Default::default()).into_values()).collect();
            slots.sort();
            let line = match one {
                true => trn("{n} value goes with it: {names}.", "{n} values go with it: {names}.", count),
                false => trn("{n} value goes with them: {names}.", "{n} values go with them: {names}.", count),
            };
            said.push(names(line, &slots));
        }
        let mut seen: BTreeSet<Obj> = objs.iter().copied().collect();
        let classifiers = objs.iter().copied().filter(|o| classifier(store, *o));
        let nested: Vec<Obj> = classifiers.flat_map(|o| archforge_uml::nesting::nested_within(store, o)).filter(|c| seen.insert(*c)).collect();
        if !nested.is_empty() {
            let line = match one {
                true => trn("{n} nested classifier goes with it: {names}.", "{n} nested classifiers go with it: {names}.", n(nested.len())),
                false => trn("{n} nested classifier goes with them: {names}.", "{n} nested classifiers go with them: {names}.", n(nested.len())),
            };
            let called: Vec<String> = nested.into_iter().map(|c| archforge_uml::nesting::qualified_name(store, c)).collect();
            said.push(names(line, &called));
        }
        // A package that hands its diagrams up says where they go instead (`diagrams_handed_up`).
        let mut diagrams: Vec<String> = archforge_uml::contexts::diagrams_going(store, objs)
            .into_iter()
            .map(|d| archforge_shell_api::notation_ui::diagram_called(&name(store, d)))
            .collect();
        if !diagrams.is_empty() {
            diagrams.sort();
            let line = match one {
                true => trn("{n} use case diagram goes with it: {names}.", "{n} use case diagrams go with it: {names}.", n(diagrams.len())),
                false => trn("{n} use case diagram goes with them: {names}.", "{n} use case diagrams go with them: {names}.", n(diagrams.len())),
            };
            said.push(names(line, &diagrams));
        }
        let applications = crate::uml_stereotypes::going_along(uis, store, objs);
        if !applications.is_empty() {
            let count = n(applications.len());
            let line = match one {
                true => trn("{n} stereotype application goes with it: {names}.", "{n} stereotype applications go with it: {names}.", count),
                false => trn("{n} stereotype application goes with them: {names}.", "{n} stereotype applications go with them: {names}.", count),
            };
            said.push(names(line, &applications));
        }
        said
    }

    /// New inside ▸ on a classifier: the kinds it may nest (AR-132).
    fn inside(&self, store: &Store, obj: Obj) -> Option<archforge_shell_api::notation_ui::Inside> {
        // New ▸ on a package or a profile (AR-134, F2).
        crate::uml_profiles::inside(store, obj).or_else(|| crate::uml_nesting::inside(store, obj))
    }

    /// New ▸ on a package or a profile makes the kind `key` names there, New inside ▸ on a
    /// classifier a nested classifier; either is named in place in Models.
    fn add_inside(&self, cx: &mut Ctx, key: &str, obj: Obj) -> Option<Result<Uuid, String>> {
        let store = cx.session.as_ref()?.doc();
        if class(store, obj) == Some(archforge_uml::PACKAGE) || archforge_uml::profiles::is_profile(store, obj) {
            return crate::uml_profiles::add_inside(cx, key, obj);
        }
        crate::uml_nesting::add_inside(cx, key, obj)
    }

    /// Whether `obj` has rows under it: a package what it holds (the built-in types in Types, which
    /// Models does not show, aside), its objects and links among it, a classifier its members (an
    /// enumeration its literals), an object its slots.
    fn has_children(&self, store: &Store, obj: Obj) -> bool {
        match class(store, obj) {
            Some(c) if c == archforge_uml::PACKAGE => {
                !shown_classifiers(store, obj).is_empty()
                    || !archforge_uml::commands::subpackages(store, obj).is_empty()
                    || !archforge_uml::profiles::profiles(store, obj).is_empty()
                    || !archforge_uml::objects::objects(store, obj).is_empty()
                    || !archforge_uml::links::links(store, obj).is_empty()
            }
            // An object its slots (AR-969).
            Some(c) if c == archforge_uml::INSTANCE_SPECIFICATION => {
                crate::uml_objects::is_object(store, obj) && crate::uml_objects::has_slots(store, obj)
            }
            Some(c) if c == archforge_uml::PROFILE => !archforge_uml::profiles::stereotypes(store, obj).is_empty(),
            Some(c) if c == archforge_uml::STEREOTYPE => !archforge_uml::profiles::properties(store, obj).is_empty(),
            Some(c) if archforge_uml::is_classifier(c) => has_members(store, obj),
            _ => false,
        }
    }

    /// The package and every package, classifier with members or literals, and object with slots
    /// under it.
    fn foldable(&self, store: &Store, package: Obj) -> Vec<Obj> {
        let mut out = vec![package];
        for c in classifiers(store, package) {
            out.extend(std::iter::once(c).chain(archforge_uml::nesting::nested_within(store, c)).filter(|c| has_members(store, *c)));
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

    /// The packages above, the classifiers a nested one sits in, a member's class or a literal's
    /// enumeration, and a slot's object.
    fn parents(&self, store: &Store, obj: Obj) -> Vec<Obj> {
        // A slot sits under its object, in its package (AR-969).
        if let Some(object) = archforge_uml::objects::object_of(store, obj) {
            let mut out = vec![object];
            out.extend(package_of(store, object).map(|p| chain(store, p)).unwrap_or_default());
            return out;
        }
        let mut out: Vec<Obj> = owner_of(store, obj).into_iter().collect();
        // A stereotype's property, a stereotype and a profile sit under their profile's package
        // (AR-134).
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
        // The classifiers that nest it, or its member's classifier, innermost first (AR-132).
        let start = out.first().copied().unwrap_or(obj);
        out.extend(archforge_uml::nesting::owner_chain(store, start).into_iter().rev());
        let home = if classifier(store, start) { archforge_uml::nesting::home_package(store, start) } else { package_of(store, start) };
        out.extend(home.map(|h| chain(store, h)).unwrap_or_default());
        out
    }

    /// A nested package hands what it holds to its parent when it is removed.
    fn hands_up(&self, store: &Store, obj: Obj) -> Option<Obj> {
        if class(store, obj) == Some(archforge_uml::PACKAGE) { package_of(store, obj) } else { None }
    }

    /// The generalization sets `objs` alone made up, which go with them (AR-129), what the removal
    /// does to the constraints that name what goes (AR-133), and the diagrams nested packages
    /// among them hand up, a sentence for each package that takes some (AR-677).
    fn before_removal(&self, store: &Store, objs: &[Obj]) -> Removal {
        Removal {
            went: crate::uml_sets::emptied_names(store, objs),
            after: crate::uml_constraints::said_of_removal(store, objs),
            handed_up: diagrams_handed_up(store, objs),
        }
    }

    /// `{what} removed`, naming the generalization sets that went with it, left with no member.
    fn removed_text(&self, what: &str, removal: &Removal) -> String {
        crate::uml_sets::removed_text(what, &removal.went)
    }

    /// A classifier dragged onto a package moves there, a nested one out of its owner too; dragged
    /// onto a classifier of another package, it moves into that package, and onto one of its own
    /// package (its owner's row among them) it stays where it is (AR-132). A package dragged onto
    /// another package moves into it, and an object onto a package moves there, or onto a classifier
    /// into that classifier's package (AR-945).
    fn drop_on(&self, store: &Store, dragged: Obj, target: Obj) -> Option<(&'static str, serde_json::Value)> {
        let on_classifier = class(store, target).is_some_and(archforge_uml::is_classifier);
        let to = match class(store, target)? {
            c if c == archforge_uml::PACKAGE => target,
            _ if on_classifier => archforge_uml::nesting::home_package(store, target)?,
            _ => return None,
        };
        let id = |o: Obj| store.uuid(o).ok().map(|u| u.to_string());
        // Where the dragged classifier is now: its own package on a package's row, its home package
        // on a classifier's, so a drop within its own package changes nothing.
        let here = |o: Obj| if on_classifier { archforge_uml::nesting::home_package(store, o) } else { package_of(store, o) };
        match class(store, dragged)? {
            c if archforge_uml::is_classifier(c) && here(dragged) != Some(to) => {
                let (cmd, key) = Classifier::of(store, dragged)?.move_command();
                Some((cmd, json!({ key: id(dragged)?, "package": id(to)? })))
            }
            // Into itself or a package it holds too: the engine refuses it and says why (AR-102).
            c if c == archforge_uml::PACKAGE && package_of(store, dragged) != Some(to) => {
                Some(("uml.package.move", json!({ "package": id(dragged)?, "to": id(to)? })))
            }
            _ if crate::uml_objects::is_object(store, dragged) && package_of(store, dragged) != Some(to) => {
                Some(("uml.object.move", json!({ "object": id(dragged)?, "package": id(to)? })))
            }
            _ => None,
        }
    }

    /// A package dropped into another goes as Properties' Parent package moves it: one step with a
    /// toast offering Undo, its cards kept where they are and none added to its new owner's diagram
    /// (AR-568). Any other drop runs its command.
    fn run_drop(&self, cx: &mut Ctx, cmd: &'static str, params: serde_json::Value) -> Result<(), String> {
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

    /// A package held over itself or a package it holds: a drop there is refused.
    fn drop_refused(&self, store: &Store, dragged: Obj, target: Obj) -> bool {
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

    /// A package, a classifier, an object or a link as the search lists it: its icon, its name, an
    /// object's header and a link's ends as their rows say them (AR-936, AR-934), and its kind with
    /// its package. A stereotype application is never listed.
    fn entry(&self, store: &Store, o: Obj) -> Option<Entry> {
        match class(store, o)? {
            c if c == archforge_uml::PACKAGE => {
                let at = package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = if at.is_empty() { tr("Package") } else { format!("{} · {at}", tr("Package")) };
                Some(Entry { icon: &icons::PACKAGE, order: 1, label: name(store, o), detail })
            }
            // A template parameter's classifier is its template's own, never found on its own
            // (AR-130); UML's own metaclasses stay out of the search (AR-134).
            c if archforge_uml::is_classifier(c)
                && !archforge_uml::members::is_built_in(store, o)
                && !archforge_uml::templates::is_parameter_element(store, o)
                && !archforge_uml::profiles::in_library(store, o) =>
            {
                let kind = Classifier::of(store, o)?;
                // A nested classifier is found where it lives: its owners' path (AR-132).
                let at = match archforge_uml::nesting::classifier_owner(store, o) {
                    Some(owner) => archforge_uml::nesting::qualified_name(store, owner),
                    None => package_of(store, o).map(|p| name(store, p)).unwrap_or_default(),
                };
                let detail = if at.is_empty() { kind.word() } else { format!("{} · {at}", kind.word()) };
                Some(Entry { icon: kind.icon(), order: 2, label: name(store, o), detail })
            }
            c if c == archforge_uml::PROFILE => {
                let at = archforge_uml::profiles::package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = if at.is_empty() { tr_ctx("uml", "Profile") } else { format!("{} · {at}", tr_ctx("uml", "Profile")) };
                Some(Entry { icon: &icons::PROFILE, order: 1, label: name(store, o), detail })
            }
            c if c == archforge_uml::STEREOTYPE => {
                let at = archforge_uml::profiles::profile_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = if at.is_empty() { tr("Stereotype") } else { format!("{} · {at}", tr("Stereotype")) };
                Some(Entry { icon: &icons::STEREOTYPE, order: 2, label: name(store, o), detail })
            }
            c if c == archforge_uml::GENERALIZATION_SET => {
                let at = package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = if at.is_empty() { tr("Generalization set") } else { format!("{} · {at}", tr("Generalization set")) };
                Some(Entry { icon: &icons::GENERALIZATION_SET, order: 3, label: name(store, o), detail })
            }
            // After the classifiers, so a class's name finds the class before its objects.
            c if c == archforge_uml::INSTANCE_SPECIFICATION && crate::uml_objects::is_object(store, o) => {
                let at = package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = if at.is_empty() { tr("Object") } else { format!("{} · {at}", tr("Object")) };
                Some(Entry { icon: &icons::OBJECT, order: 4, label: archforge_uml::objects::header(store, o), detail })
            }
            // After the objects, so an object's name finds the object before its links.
            c if c == archforge_uml::INSTANCE_SPECIFICATION && crate::uml_links::is_plain_link(store, o) => {
                let at = package_of(store, o).map(|p| name(store, p)).unwrap_or_default();
                let detail = if at.is_empty() { tr_ctx("uml", "Link") } else { format!("{} · {at}", tr_ctx("uml", "Link")) };
                Some(Entry { icon: &icons::LINK, order: 5, label: archforge_uml::links::row_text(store, o), detail })
            }
            _ => None,
        }
    }

    /// A member's class, a literal's enumeration, a slot's object or the object a link's first end
    /// names (AR-934), which the canvas brings into view for it: of its ends, the first whose object
    /// a diagram has a card of, else the first that names an object, past an end a merge left naming
    /// none (AR-946). A link object is itself where a diagram draws it, its card or else its line
    /// alone, and an end's object as a link's where none does, a line the canvas cannot draw
    /// ([`archforge_diagram::drawable`]) drawing it nowhere (AR-946).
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

    /// The findings of UML's one source at `at` ([`findings_at`]), each on the element it concerns
    /// first, in the user's words, as its rule says it ([`crate::uml_findings::said`]): a
    /// default-diagram binding's on its package, named, as its Diagram preview says it (396-K), an
    /// import's on its line, a packaged element's visibility on the element, an imported member
    /// left out or unsettled on its namespace (400-10b), a package merge rule's on what it concerns
    /// first, C5's on the merge's line (401-20), and what a snapshot has wrong on its object, a data
    /// value's on what holds it, or on its link's line for the type of what the link joins (AR-939).
    fn problems(&self, _: &[&'static dyn NotationUi], store: &Store, at: archforge_engine::Revision, out: &mut Vec<Problem>) {
        for f in findings_at(store, at).iter() {
            // A binding that names no live owner comes first itself, which nothing selects or mends;
            // no session holds one: opening refuses an owner that is no row or none
            // (`check_bindings_in_rows`, `first_problem_by`), and `ownerElement` is required, so no
            // removal leaves one behind (`Store::destroy`). The model's finding stays; none is shown.
            let element =
                f.subjects.first().and_then(|u| store.by_uuid(*u)).filter(|o| class(store, *o) != Some(archforge_diagram::DEFAULT_DIAGRAM_BINDING));
            if let Some(element) = element
                && let Some(text) = crate::uml_findings::said(store, f, element)
            {
                out.push(Problem { element: archforge_uml::data_values::root(store, element), text });
            }
        }
    }

    /// The stored merges that break a merge rule about their two packages alone, each on the merge
    /// itself ([`crate::uml_said::invalid_stored`]).
    fn invalid_stored(&self, store: &Store) -> Option<archforge_shell_api::notation_ui::Invalid> {
        crate::uml_said::invalid_stored(store)
    }

    /// A member's problems show on its classifier, a literal's on its enumeration.
    fn problem_holder(&self, store: &Store, o: Obj) -> Obj {
        owner_of(store, o).unwrap_or(o)
    }

    /// A literal, a relationship and a built-in type carry no skills: the Skills panel says so in
    /// their words.
    fn no_skills(&self, store: &Store, o: Obj) -> Option<String> {
        if archforge_uml::members::is_built_in(store, o) {
            return Some(tr("Built-in types carry no skills"));
        }
        if archforge_uml::profiles::in_library(store, o) {
            return Some(tr("Metaclasses carry no skills"));
        }
        match class(store, o)? {
            c if c == archforge_uml::ENUMERATION_LITERAL => Some(tr("Literals carry no skills")),
            // An association class carries skills as the class it is.
            c if c == archforge_uml::ASSOCIATION_CLASS => None,
            c if archforge_uml::is_relationship(c) => Some(tr("Relationships carry no skills")),
            c if c == archforge_uml::GENERALIZATION_SET => Some(tr("Generalization sets carry no skills")),
            _ => None,
        }
    }

    /// A skill for every one of its kinds says so: every class, every attribute and the rest, a
    /// property being an attribute. None of them takes a type pattern.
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

    /// How Properties names `o`: its kind line, its word, This …, and On this … · {n}.
    fn words(&self, store: &Store, o: Obj) -> Option<Words> {
        // An n-ary association's kind line counts its ends (AR-128, A4).
        if archforge_uml::nary::is_nary(store, o) {
            let n = u64::try_from(archforge_uml::nary::ends(store, o).len()).unwrap_or(u64::MAX);
            let mut w = words_of(store, o)?;
            w.kind = trn("N-ary association · {n} end · model, in every diagram", "N-ary association · {n} ends · model, in every diagram", n);
            w.word = tr("N-ary association");
            return Some(w);
        }
        // A nested classifier's kind line names its owner (AR-132, D2).
        if let Some(owner) = archforge_uml::nesting::classifier_owner(store, o)
            && let Some(kind) = Classifier::of(store, o)
        {
            let mut w = words_of(store, o)?;
            w.kind = fmt(&tr("{kind} · nested in {owner} · model, in every diagram"), &[("kind", &kind.word()), ("owner", &name(store, owner))]);
            return Some(w);
        }
        // A template's kind line counts its parameters (AR-130, C1).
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

    /// [`words`](NotationUi::words), but a slot's value that the diagram `open` draws as a path is
    /// said to be one there (AR-951).
    fn words_on(&self, store: &Store, o: Obj, open: Option<Obj>) -> Option<Words> {
        crate::uml_slot_paths::words_on(store, o, open).or_else(|| self.words(store, o))
    }

    /// An unnamed relationship by its ends as its line runs (AR-216): a generalization from its
    /// specific classifier to its general one, `CardPayment → Payment`, as a set's members read; a
    /// realization, a dependency, a template binding and a binary association alike. An n-ary
    /// association, which has no one direction, by its kind; a constraint by its braces, as its
    /// row reads; an anonymous object by its header, `: Person`; a link by its ends, `don
    /// —father/son— jim`, as its row reads.
    fn unnamed(&self, store: &Store, o: Obj) -> Option<String> {
        if archforge_uml::nary::is_nary(store, o) {
            return Some(tr("this n-ary association"));
        }
        if class(store, o) == Some(archforge_uml::CONSTRAINT) {
            return Some(crate::uml_constraints::row_text(store, o));
        }
        // An anonymous object by its header, `: Person` (AR-969).
        if crate::uml_objects::is_object(store, o) {
            return Some(archforge_uml::objects::header(store, o));
        }
        // A link by its ends (AR-968).
        if crate::uml_links::is_plain_link(store, o) {
            return Some(archforge_uml::links::row_text(store, o));
        }
        let (from, to) = archforge_uml::figures::ends(store, o)?;
        Some(archforge_shell_api::notation_ui::ends_label(&name(store, from), &name(store, to)))
    }

    /// A member's panel is its classifier's, a literal's its enumeration's, a slot's its object's.
    fn heading(&self, store: &Store, o: Obj) -> Option<String> {
        // An n-ary association's first section is Association, as a binary one's (AR-128, A4).
        if archforge_uml::nary::is_nary(store, o) {
            return Some(tr("Association"));
        }
        if archforge_uml::generalization_sets::is_set(store, o) {
            return Some(tr("Set"));
        }
        // A slot's panel is its object's (AR-969).
        if archforge_uml::objects::object_of(store, o).is_some() {
            return Some(tr("Object"));
        }
        if crate::uml_slot_paths::is_path(store, o) {
            return Some(tr("Slot"));
        }
        if crate::uml_links::shown_by(store, o).is_some() {
            return Some(tr("Association"));
        }
        // A template binding's first section is the Binding (AR-131, C2).
        if class(store, o) == Some(archforge_uml::TEMPLATE_BINDING) {
            return Some(tr("Binding"));
        }
        if let Some(context) = constraint_context(store, o) {
            return Some(Classifier::of(store, context).map_or_else(|| tr("Package"), Classifier::word));
        }
        // A qualifier's panel is its association's (AR-127).
        if let Some((a, _)) = archforge_uml::qualifiers::association_of(store, o) {
            return Some(if class(store, a) == Some(archforge_uml::ASSOCIATION_CLASS) { tr("Association class") } else { tr("Association") });
        }
        owner_of(store, o).and_then(|c| Classifier::of(store, c)).map(Classifier::word)
    }

    /// Writes what was typed for an element that is no longer the selection: an association's ends
    /// ([`crate::uml_relate::finish_ends`]), an object's values ([`crate::uml_slots::finish`]) and
    /// its own value ([`crate::uml_objects::finish_value`], AR-926).
    fn selection_moved(&self, cx: &mut Ctx, subject: Option<Uuid>) {
        crate::uml_relate::finish_ends(cx, subject);
        crate::uml_slots::finish(cx, subject);
        crate::uml_objects::finish_value(cx, subject);
    }

    /// A template binding being drawn (AR-131), then a selection of several elements holding a
    /// generalization (AR-129), then an n-ary association being drawn (AR-128): the first of them
    /// takes the panel.
    fn properties_in_place(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32) -> bool {
        // A template binding being drawn: its draft, nothing in the model yet.
        if crate::uml_bindings::draft_panel(cx, ui, p, r, y) {
            return true;
        }
        // Several elements, generalizations among them: what a set may be made of them.
        if let Some(all) = crate::uml_sets::selected(&cx.cx_ref()).filter(|all| all.len() >= 2) {
            crate::uml_sets::selection_body(cx, ui, p, r, y, &all);
            return true;
        }
        // An n-ary association being drawn: its draft, not yet in the model.
        crate::uml_nary::draft_body(cx, ui, p, r, y)
    }

    /// A package's name; a classifier's panel, which a member's or a literal's selection shows too;
    /// a relationship's, a package import's and a package merge's among them.
    fn body(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject) {
        let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
        let Some(o) = subject.obj else { return };
        // A metaclass on a profile's diagram is UML's own: its panel says so, and nothing changes it
        // (AR-134).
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
            // A profile's and a stereotype's panels (AR-134, F1).
            Some(c) if c == archforge_uml::PROFILE => return crate::uml_profiles::profile_body(cx, ui, p, r, y, subject),
            Some(c) if c == archforge_uml::STEREOTYPE => return crate::uml_profiles::stereotype_body(cx, ui, p, r, y, subject),
            // A template binding's own panel (AR-131, C2).
            Some(c) if c == archforge_uml::TEMPLATE_BINDING => return crate::uml_bindings::body(cx, ui, p, r, y, subject),
            Some(c) if archforge_uml::is_relationship(c) => {
                return crate::uml_relate::body(cx, ui, p, r, y, subject);
            }
            Some(c) if c == archforge_uml::GENERALIZATION_SET => return crate::uml_sets::set_body(cx, ui, p, r, y, subject),
            // An object's own panel, and a slot's its object's (AR-969).
            Some(c) if c == archforge_uml::INSTANCE_SPECIFICATION && crate::uml_objects::is_object(store, o) => {
                return crate::uml_objects::body(cx, ui, p, r, y, subject);
            }
            Some(c) if c == archforge_uml::SLOT => {
                let Some(object) = archforge_uml::objects::object_of(store, o) else { return };
                let Some(words) = self.words(store, object) else { return };
                let (Ok(id), Ok(metaclass)) = (store.uuid(object), store.class_of(object)) else { return };
                return crate::uml_objects::body(cx, ui, p, r, y, &Subject::of(object, id, metaclass, words));
            }
            // A package import's own panel: its packages, its visibility and its findings (400-14).
            Some(c) if c == archforge_uml::PACKAGE_IMPORT => return crate::uml_imports::body(cx, ui, p, r, y, subject),
            // A package merge's: its packages, its validation and its findings (401-20).
            Some(c) if c == archforge_uml::PACKAGE_MERGE => return crate::uml_merges::body(cx, ui, p, r, y, subject),
            _ => {}
        }
        // A qualifier shows its association's panel, its row marked (AR-127).
        if let Some((a, _)) = archforge_uml::qualifiers::association_of(store, o) {
            let Some(words) = self.words(store, a) else { return };
            let (Ok(id), Ok(metaclass)) = (store.uuid(a), store.class_of(a)) else { return };
            let of = Subject::of(a, id, metaclass, words);
            return crate::uml_relate::body(cx, ui, p, r, y, &of);
        }
        // A constraint shows its context's panel, its row marked (AR-133).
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
            // A stereotype's property shows its stereotype's panel, its row marked (AR-134).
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
        // The root package has its default diagram (AR-584), applies profiles as any package does
        // (AR-134, F5), and carries stereotypes (AR-135).
        if is_package && let Some(id) = subject.id {
            below = crate::uml_panel::default_diagram_field(cx, ui, p, r, below - 4.0, o, id) + 4.0;
            below = crate::uml_stereotypes::section_for(cx, ui, p, r, below, o);
            below = crate::uml_profiles::applied_section(cx, ui, p, r, below, o, id);
        }
        // The root package's constraints hold for the whole model (AR-133); then its problems (396-K).
        if let Some(id) = root {
            below = crate::uml_constraints::section_of(cx, ui, p, r, below, o, id);
        }
        if is_package {
            archforge_shell_api::panels::problems_section_cx(cx, ui, p, r, below + 4.0, o);
        }
    }

    /// UML's own refusals: those its commands alone give, and a diagram the diagrams' commands keep
    /// as a package's default, in its editors' and the canvas's words.
    fn said(&self, uis: &[&'static dyn NotationUi], reason: &archforge_engine::Reason) -> Option<String> {
        crate::uml_said::said(uis, reason)
    }

    /// No element yet of the kind a UML command needs: a package, a classifier, a relationship, a
    /// template or its binding, a constraint, a profile, a stereotype or its application.
    fn disabled(&self, reason: &str) -> Option<String> {
        crate::uml_said::disabled(reason)
    }

    /// A relationship may lose its name, which leaves it unnamed, and an object, which leaves it
    /// anonymous.
    fn may_be_unnamed(&self, cmd: &str) -> bool {
        cmd == "uml.relationship.rename" || cmd == "uml.object.rename"
    }

    /// UML's own catalogues ([`CATALOGUES`]).
    fn catalogues(&self) -> &'static [Rows] {
        CATALOGUES
    }

    /// Every class it creates, those its classifier tool and defaults pick through a variable
    /// among them.
    fn created_classes(&self) -> &'static [archforge_mof::ClassId] {
        CREATED
    }

    /// A property is an attribute, an enumeration literal a literal, and a profile the modeller's
    /// word, not a person's profile.
    fn kind_word(&self, class: archforge_mof::ClassId) -> Option<String> {
        Some(match class {
            c if c == archforge_uml::PROPERTY => tr("Attribute"),
            c if c == archforge_uml::ENUMERATION_LITERAL => tr("Literal"),
            c if c == archforge_uml::PROFILE => tr_ctx("uml", "Profile"),
            _ => return None,
        })
    }

    /// A package import whose visibility is private is a Package access, a public one a Package
    /// import (AR-593), as a comparison's card and row word it.
    fn kind_word_by(&self, class: archforge_mof::ClassId, prop: archforge_mof::PropId, literal: u32) -> Option<String> {
        if class != archforge_uml::PACKAGE_IMPORT || prop != archforge_uml::package_import::VISIBILITY {
            return None;
        }
        Some(if is_private(literal) { tr("Package access") } else { tr("Package import") })
    }

    /// A classifier's properties are its Attributes, then its Operations, and an enumeration's
    /// literals its Literals.
    fn list_heading(&self, class: archforge_mof::ClassId) -> Option<String> {
        Some(match class {
            c if c == archforge_uml::PROPERTY => tr("Attributes"),
            c if c == archforge_uml::OPERATION => tr("Operations"),
            c if c == archforge_uml::ENUMERATION_LITERAL => tr("Literals"),
            _ => return None,
        })
    }

    /// The UML kinds only its commands name in a refusal: a class, an interface, a package and
    /// the rest.
    fn a_kind(&self, kind: &str) -> Option<String> {
        crate::uml_said::a_kind(kind)
    }

    /// A class, as the agent reads it for documentation.
    fn scope_word(&self, store: &Store, obj: Obj) -> Option<String> {
        (class(store, obj)? == archforge_uml::CLASS).then(|| tr("Class"))
    }

    /// Every relationship, a package import and a package merge among them, counts as a line, a
    /// primitive type as a data type and a description's comment as a part of its element; a
    /// class, an interface, an enumeration, a data type, a package, an attribute, an operation and
    /// a literal as kinds of their own.
    fn chat_kind(&self, table: &str) -> Option<ChatKind> {
        Some(match table {
            "uml_association"
            | "uml_association_class"
            | "uml_generalization"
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
            "uml_package" => ChatKind::Own("uml_package"),
            "uml_property" => ChatKind::Own("uml_property"),
            "uml_operation" => ChatKind::Own("uml_operation"),
            "uml_enumeration_literal" => ChatKind::Own("uml_enumeration_literal"),
            "uml_comment" => ChatKind::Part,
            _ => return None,
        })
    }

    /// "8 classes", "2 attributes", "1 literal".
    fn chat_count(&self, kind: &str, n: u64) -> Option<String> {
        Some(match kind {
            "uml_class" => trn("{n} class", "{n} classes", n),
            "uml_interface" => trn("{n} interface", "{n} interfaces", n),
            "uml_enumeration" => trn("{n} enumeration", "{n} enumerations", n),
            "uml_data_type" => trn("{n} data type", "{n} data types", n),
            "uml_package" => trn("{n} package", "{n} packages", n),
            "uml_property" => trn("{n} attribute", "{n} attributes", n),
            "uml_operation" => trn("{n} operation", "{n} operations", n),
            "uml_enumeration_literal" => trn("{n} literal", "{n} literals", n),
            _ => return None,
        })
    }

    /// The longest name its commands take.
    fn name_limit(&self) -> usize {
        archforge_uml::commands::MAX_NAME
    }

    /// The longest description Comment its commands write.
    fn description_limit(&self) -> usize {
        archforge_uml::descriptions::MAX_DESCRIPTION
    }

    /// Its editors and menus closed, nothing drawn, the Relationship tool at Association and the
    /// classifier tool at Class.
    fn new_state(&self) -> Box<dyn NotationState> {
        Box::new(crate::uml_state::UmlState::default())
    }

    /// A selected generalization set goes from the model, its generalizations kept, Shift held or
    /// not (AR-129); the selected slots' paths go from the diagram, their values kept (AR-951).
    fn canvas_delete(&self, cx: &mut Ctx, _shift: bool) -> bool {
        crate::uml_sets::remove_selected_set(cx) || crate::uml_slot_paths::remove_selected(cx)
    }

    /// A slot's value, drawn as a path or listed on its object's card (AR-951).
    fn line_is_layout(&self, store: &Store, obj: Obj) -> bool {
        crate::uml_slot_paths::is_value(store, obj)
    }

    /// ⌥⌘G: the selected generalizations into a new set (AR-129).
    fn canvas_keys(&self, cx: &mut Ctx, ui: &egui::Ui) -> bool {
        crate::uml_sets::chord_pressed(cx, ui)
    }

    /// ⌥⌘G, which groups generalizations into a set.
    fn canvas_chord(&self, ui: &egui::Ui) -> bool {
        crate::uml_sets::chord_down(ui)
    }

    /// A template binding's draft (AR-131); the member typed in place on its card (AR-122); the
    /// menu of generalization lines (AR-129), then an n-ary association's draft, its legs' end
    /// handles and its menu (AR-128), the chooser of a new dependency's supplier, and a link being
    /// drawn (AR-965). Each closes itself on a diagram it does not belong to.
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

    /// UML's control methods: a package's effective contents asked for, how a request stands, and
    /// its cancel; each frame, the request pending looked after (`effective::agent`).
    fn agent(&self, cx: &mut Ctx, egui: &egui::Context, agent: Agent<'_>) -> Option<Result<serde_json::Value, archforge_engine::CommandError>> {
        crate::effective::agent::answer(cx, egui, agent)
    }

    /// The conversion review opened from a relationship's Properties (402-N1).
    fn dialog(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
        crate::uml_convert::draw(cx, ui, p);
    }
}

/// The words of UML's figures, which reach `tr` through the figures' descriptions, for the
/// catalogue tests.
#[cfg(feature = "snapshot")]
pub fn texts() -> impl Iterator<Item = &'static str> {
    archforge_uml::WORDS.iter().copied()
}

/// The UML classes `archforge_uml`'s commands create, each with a kind word of its own.
const CREATED: &[archforge_mof::ClassId] = &[
    archforge_uml::ASSOCIATION,
    archforge_uml::ASSOCIATION_CLASS,
    archforge_uml::CLASS,
    archforge_uml::CLASSIFIER_TEMPLATE_PARAMETER,
    archforge_uml::COMMENT,
    archforge_uml::CONSTRAINT,
    archforge_uml::DATA_TYPE,
    archforge_uml::DEPENDENCY,
    archforge_uml::ENUMERATION,
    archforge_uml::ENUMERATION_LITERAL,
    archforge_uml::EXTENSION,
    archforge_uml::EXTENSION_END,
    archforge_uml::GENERALIZATION,
    archforge_uml::GENERALIZATION_SET,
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
];

/// How Properties names `o`, whatever owns it.
fn words_of(store: &Store, o: Obj) -> Option<Words> {
    let words = |kind: String, word: String, this: String, on_this: String| Words { kind, word, this, on_this, name: name(store, o) };
    if archforge_uml::profiles::is_metaclass(store, o) {
        return Some(words(tr("Metaclass · UML"), tr("Metaclass"), tr("This metaclass"), tr("On this metaclass · {n}")));
    }
    // An object titled by its header, and its slot by its text (AR-969).
    if crate::uml_objects::is_object(store, o) {
        return Some(crate::uml_objects::words(store, o));
    }
    if archforge_uml::objects::object_of(store, o).is_some() {
        return Some(crate::uml_objects::slot_words(store, o));
    }
    // A link titled by its ends (AR-968), and its slot as its link (AR-966).
    if let Some(l) = crate::uml_links::shown_by(store, o) {
        return Some(crate::uml_links::words(store, l));
    }
    if let Some(words) = crate::uml_slot_paths::words(store, o) {
        return Some(words);
    }
    Some(match class(store, o)? {
        c if c == archforge_uml::PACKAGE => words(tr("Package · model"), tr("Package"), tr("This package"), tr("On this package · {n}")),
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
        c if c == archforge_uml::DEPENDENCY => {
            words(tr("Dependency · model"), tr("Dependency"), tr("This dependency"), tr("On this dependency · {n}"))
        }
        // A private import is a package access, a public one a package import (AR-593).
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
        // Named by its kind, which it has in place of a name; its kind line says what binds what (AR-131).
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
        // A profile and a stereotype (AR-134, F1).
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
        // A qualifier of an association's end (AR-127).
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

/// Whether the package import `i` is private, a package access, which keeps the imported members
/// to the importing package; a public one, and a visibility no import takes, which only a project
/// edited by hand holds, is a package import, as its line's keyword says (AR-591).
fn is_access(store: &Store, i: Obj) -> bool {
    matches!(store.get(i, archforge_uml::package_import::VISIBILITY), Ok(archforge_mof::Value::Enum(v)) if is_private(v))
}

/// Whether `literal` is the index of UML's private visibility.
fn is_private(literal: u32) -> bool {
    archforge_uml::VisibilityKind::from_index(literal) == Some(archforge_uml::VisibilityKind::Private)
}

/// The package an element belongs in: a package itself, a classifier's, an object's, a link's, or a
/// member's, a literal's or a slot's owner's.
fn home_of(store: &Store, o: Obj) -> Option<Obj> {
    match class(store, o)? {
        c if c == archforge_uml::PACKAGE => Some(o),
        c if archforge_uml::is_classifier(c) => archforge_uml::nesting::home_package(store, o),
        c if c == archforge_uml::INSTANCE_SPECIFICATION => crate::uml_objects::home_of(store, o).or_else(|| crate::uml_links::home_of(store, o)),
        c if c == archforge_uml::SLOT => crate::uml_objects::home_of(store, o),
        _ => owner_of(store, o).and_then(|c| archforge_uml::nesting::home_package(store, c)),
    }
}

/// A package and every package above it, innermost first.
fn chain(store: &Store, package: Obj) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut at = Some(package);
    while let Some(p) = at.filter(|_| out.len() < 256) {
        out.push(p);
        at = package_of(store, p);
    }
    out
}

/// Whether a class, an interface or a data type has a nested classifier (AR-132), an attribute or
/// an operation, or an enumeration a literal.
fn has_members(store: &Store, c: Obj) -> bool {
    !archforge_uml::nesting::nested(store, c).is_empty()
        || !archforge_uml::members::attributes(store, c).is_empty()
        || !archforge_uml::members::operations(store, c).is_empty()
        || !archforge_uml::commands::literals(store, c).is_empty()
}

/// A package's rows at `depth`: the package, then, when open, its skills, the packages it holds,
/// its classifiers, in its order, and their members, its generalization sets, then its objects, in
/// its order, each opening onto its slots (AR-969), and last its links, in its order, each by its
/// ends (AR-968); a primitive type has none, and the built-in types in Types stay out of sight. A
/// row whose name holds the filter shows with the rows above it.
fn package_rows(store: &Store, package: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    let mut under = t.skill_rows(package, depth.saturating_add(1));
    for sub in archforge_uml::commands::subpackages(store, package) {
        under.extend(package_rows(store, sub, depth.saturating_add(1), t));
    }
    // Its profiles beside its packages (AR-134, F1).
    let held_profiles = archforge_uml::profiles::profiles(store, package);
    for profile in &held_profiles {
        under.extend(crate::uml_profiles::profile_rows(store, *profile, depth.saturating_add(1), t));
    }
    let shown = shown_classifiers(store, package);
    // A generalization set sits after its general classifier when the package holds that, else
    // after the classifiers (AR-129).
    let sets = sets_in(store, package);
    for c in &shown {
        under.extend(class_rows(store, *c, depth.saturating_add(1), t));
        for s in sets.iter().filter(|s| archforge_uml::generalization_sets::general_of(store, **s) == Some(*c)) {
            under.extend(set_row(store, *s, depth.saturating_add(1), t));
        }
    }
    for s in sets.iter().filter(|s| archforge_uml::generalization_sets::general_of(store, **s).is_none_or(|g| !shown.contains(&g))) {
        under.extend(set_row(store, *s, depth.saturating_add(1), t));
    }
    // Its objects, then its links, each in its order, built only when they can show (AR-969,
    // AR-968).
    if t.filtering() || t.open(package) {
        under.extend(crate::uml_objects::rows(store, package, depth.saturating_add(1), t));
        under.extend(crate::uml_links::rows(store, package, depth.saturating_add(1), t));
    }
    let label = name(store, package);
    let empty = t.skills(package).is_empty()
        && archforge_uml::commands::subpackages(store, package).is_empty()
        && held_profiles.is_empty()
        && shown.is_empty()
        && sets.is_empty()
        && archforge_uml::objects::objects(store, package).is_empty()
        && archforge_uml::links::links(store, package).is_empty();
    if !t.matches(&label) && under.is_empty() {
        return Vec::new();
    }
    let expandable = if t.filtering() { !under.is_empty() } else { !empty };
    let expanded = expandable && t.open(package);
    let mut out: Vec<Row> = t
        .row(package, depth, "package", &icons::PACKAGE, label)
        // The profiles it applies, muted after its name (AR-134, F1).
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

/// The generalization sets `package` holds, in its order (AR-129).
fn sets_in(store: &Store, package: Obj) -> Vec<Obj> {
    store
        .list(package, archforge_uml::package::PACKAGED_ELEMENT)
        .unwrap_or_default()
        .iter()
        .filter_map(archforge_mof::Value::as_ref)
        .filter(|o| archforge_uml::generalization_sets::is_set(store, *o))
        .collect()
}

/// A generalization set's row: its name, `generalization set` after it, renamed in place and
/// removed with Delete, its generalizations kept.
fn set_row(store: &Store, s: Obj, depth: u8, t: &Tree<'_>) -> Option<Row> {
    let label = name(store, s);
    if !t.matches(&label) {
        return None;
    }
    t.row(s, depth, "generalization-set", &icons::GENERALIZATION_SET, label).map(|row| Row { note: Some(tr("generalization set")), ..row })
}

/// A classifier's rows: itself, draggable onto a diagram or a package, then, when open, its
/// skills, its attributes and operations, each with its type, or an enumeration's literals in
/// their order, each renamed in place and removed with Delete. A folded row without a filter
/// builds none of them.
fn class_rows(store: &Store, c: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    // Its members' rows are built only when they can show: the row open, or a filter that may
    // match one; a folded row builds none, however many it holds.
    let mut members = Vec::new();
    if t.filtering() || t.open(c) {
        members.extend(t.skill_rows(c, depth.saturating_add(1)));
        // Its nested classifiers come first, each `nested` after its name (AR-132, D2).
        for n in archforge_uml::nesting::nested(store, c) {
            members.extend(
                class_rows(store, n, depth.saturating_add(1), t)
                    .into_iter()
                    .enumerate()
                    .map(|(i, row)| if i == 0 { Row { note: notes([Some(tr("nested")), row.note.clone()]), ..row } } else { row }),
            );
        }
        for l in archforge_uml::commands::literals(store, c) {
            let label = name(store, l);
            if t.matches(&label) {
                members.extend(t.row(l, depth.saturating_add(1), "literal", &icons::LITERAL, label));
            }
        }
        for a in archforge_uml::members::attributes(store, c) {
            let label = name(store, a);
            if t.matches(&label) {
                let ty = archforge_uml::figures::attribute_text(store, a);
                let detail = ty.split_once(" : ").map(|(_, rest)| rest.to_string());
                members.extend(t.row(a, depth.saturating_add(1), "attribute", &icons::ATTRIBUTE, label).map(|row| Row { detail, ..row }));
            }
        }
        for op in archforge_uml::members::operations(store, c) {
            let label = format!("{}()", name(store, op));
            if t.matches(&label) {
                let text = archforge_uml::figures::operation_text(store, op);
                let detail = text.rsplit_once(") : ").map(|(_, ty)| ty.to_string());
                members.extend(t.row(op, depth.saturating_add(1), "operation", &icons::OPERATION, label).map(|row| Row { detail, ..row }));
            }
        }
    }
    let label = name(store, c);
    if !t.matches(&label) && members.is_empty() {
        return Vec::new();
    }
    let expandable = if t.filtering() { !members.is_empty() } else { !t.skills(c).is_empty() || has_members(store, c) };
    let expanded = expandable && t.open(c);
    let kind = Classifier::of(store, c).unwrap_or_default();
    // Its stereotypes after its name (AR-135, F3), then a template says so (AR-130, C1), and a
    // class that binds one names it (AR-131, C2).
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

/// What a row says muted after its name, its notes joined: `«Entity» · template`; none for none.
fn notes<const N: usize>(parts: [Option<String>; N]) -> Option<String> {
    let parts: Vec<String> = parts.into_iter().flatten().filter(|p| !p.is_empty()).collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// In the sample class model, the enumeration Priority nested in Order with the literals Standard
/// and Express, Order's attribute `priority : Priority` (design D2), and Priority's card placed above Order's on
/// the open diagram, tied to it by the ⊕ line, as one step, for the snapshot screens
/// and the tests (AR-132); the project is then marked saved as it stands. Gives Priority's id and
/// Order's.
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
            // An attribute and a nested classifier are different kinds and share a name (AR-208).
            // The command grows Order's card to show it (AR-241).
            b2.execute("uml.attribute.add", &json!({ "class": order, "name": "priority", "type": priority }))?;
            // Above Order, where the sample has room, so the ⊕ line runs straight up to it.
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

/// In the sample class model, the class Repository made a template (AR-130, page 08 C1): its
/// parameters `T : Class` and `Key : DataType = Integer`, its attribute `- items : T [*]` and its
/// operations `find(key : Key) : T [0..1]` and `save(item : T)`, its card placed on the open
/// diagram below Order's line and selected. With `bound`, OrderRepository, a class of the sample's
/// package placed left of it, binds it, T to Order and Key to Integer (AR-131, C2), its line drawn
/// with its label. All as one step; the project is then marked saved as it stands. Gives
/// Repository's id and the parameters' ids.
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

/// In the sample class model, BankTransfer and WalletPayment beside CardPayment, each specializing
/// Payment, placed in a row under it with their lines, as one step, for the snapshot screens and
/// the tests (AR-129); the project is then marked saved as it stands. Gives the generalizations
/// from CardPayment, BankTransfer and WalletPayment to Payment, and Payment, by id.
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

/// Adds literals named `names` at the end of the enumeration `enumeration` through
/// `uml.literal.add`, as one step, for the snapshot screens and the tests; the project is then
/// marked saved as it stands.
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

/// A class model to read, for the snapshot screens and the tests: in a package,
/// Commerce, classes with typed attributes and operations, their types in the package Types (the
/// built-in Integer, String and Boolean, and the model's own Date and Money), an abstract Payment, associations that
/// navigate one way and both, a composition and a shared aggregation, a generalization and a
/// dependency. Built on the store, since commands for members and relationships come with their
/// own journeys. Gives the package.
#[cfg(any(test, feature = "snapshot"))]
pub(crate) fn sample_model(st: &mut Store, model: Obj) -> Result<Obj, archforge_mof::Invalid> {
    use archforge_mof::Value;
    use archforge_uml as u;
    // An element without a name keeps none, as the commands store it.
    let named = |st: &mut Store, class, name: &str| -> Result<Obj, archforge_mof::Invalid> {
        let o = st.create(class)?;
        if !name.is_empty() {
            st.set(o, u::named_element::NAME, Value::str(name))?;
        }
        Ok(o)
    };
    let pkg = named(st, u::PACKAGE, "Commerce")?;
    st.push(model, archforge_core::model::MEMBER, Value::Ref(pkg))?;
    // The types sit in the package Types: Integer, String and Boolean the built-in ones, as the
    // commands make them, and Date and Money primitive types of the model's own beside them.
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
    // Multiplicity bounds: a lower bound and an upper one, None for many.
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
    // An association from `a` to `b`: each end typed by its class with its bounds, its role and its
    // aggregation; an end a class owns is navigable, the others the association owns.
    type EndSpec<'a> = (Obj, &'a str, i64, Option<u64>, u32, Option<Obj>);
    let associate = |st: &mut Store, name: &str, ends: [EndSpec<'_>; 2]| -> Result<Obj, archforge_mof::Invalid> {
        let a = named(st, u::ASSOCIATION, name)?;
        st.push(pkg, u::package::PACKAGED_ELEMENT, Value::Ref(a))?;
        for (ty, role, lower, upper, aggregation, owner) in ends {
            let end = named(st, u::PROPERTY, role)?;
            st.set(end, u::typed_element::TYPE, Value::Ref(ty))?;
            st.set(end, u::property::AGGREGATION, Value::Enum(aggregation))?;
            bounds(st, end, lower, upper)?;
            // A member end first, which tells the end its association, then its owner.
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

/// Opens the sample class model (`sample_model`) on a UML structure diagram in the context's
/// project: its classes laid out in three rows, every association, generalization and dependency
/// drawn, the named ones labelled. Gives the diagram's id.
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

    /// Adds the catalogue files under `dir` to `out`, each by its path from the catalogues' folder
    /// (`uml/de.tsv`), as the build script walks them; a listing that fails part way fails the test.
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

    /// Every catalogue file under the folder, which the build script checks, is one of UML's
    /// registered catalogues ([`NotationUi::catalogues`]), and every one of them is a file there;
    /// they are one for each language, in the languages' order, so the machinery takes them.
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
