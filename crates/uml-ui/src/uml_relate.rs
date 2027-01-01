use archforge_diagram::figure::EndMark;
use archforge_mof::{Obj, Store, Uuid};
use archforge_uml::participations::Problem;
use egui::{Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use serde_json::json;

use crate::uml_state::menus;
use crate::uml_state::{ENDS, uml, uml_mut};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::canvas::{Drawing, along, exit_point};
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::kinds::{KindTool, LineDrawn};
use archforge_shell_api::notation_ui::{NotationStates, NotationUi, Subject};
use archforge_shell_api::panels::{
    Combo, ComboOut, FIELD, FieldOut, PAD, check_cx, control_cx, editable_select_cx, menu_cx, reveal_cx, run_cx, section_cx, select_field_cx,
    text_field_cx,
};
use archforge_shell_api::relationship_reuse::{Candidate, Chooser, End};
use archforge_shell_api::widgets;

pub(crate) const TOOL: &str = "relationship";
pub(crate) const KINDS: &str = "relationship-kinds";

macro_rules! relation_row {
    ($on:ident, $id:literal, $kind:ident) => {
        archforge_shell_api::kinds::ModelRow {
            key: $id,
            word: || archforge_shell_api::i18n::tr(crate::uml_relate::Relate::$kind.word()),
            tool: archforge_shell_api::canvas::Tool::Connect(crate::uml_relate::TOOL),
            choice: Some(|states| crate::uml_relate::On::$on.choose(states, crate::uml_relate::Relate::$kind)),
        }
    };
}
pub(crate) use relation_row;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Relate {
    #[default]
    Association,
    Directed,
    Aggregation,
    Composition,
    Generalization,
    Dependency,
    Realization,
    AssociationClass,
    TemplateBinding,
    NAry,
    PackageImport,
    PackageAccess,
    PackageMerge,
}

impl Relate {
    pub const ALL: [Relate; 13] = [
        Relate::Association,
        Relate::Directed,
        Relate::Aggregation,
        Relate::Composition,
        Relate::Generalization,
        Relate::Dependency,
        Relate::Realization,
        Relate::AssociationClass,
        Relate::NAry,
        Relate::TemplateBinding,
        Relate::PackageImport,
        Relate::PackageAccess,
        Relate::PackageMerge,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Relate::Association => "Association",
            Relate::Directed => "Directed association",
            Relate::Aggregation => "Aggregation",
            Relate::Composition => "Composition",
            Relate::Generalization => "Generalization",
            Relate::Dependency => "Dependency",
            Relate::Realization => "Interface realization",
            Relate::AssociationClass => "Association class",
            Relate::TemplateBinding => "Template binding",
            Relate::NAry => "N-ary association",
            Relate::PackageImport => "Package import",
            Relate::PackageAccess => "Package access",
            Relate::PackageMerge => "Package merge",
        }
    }

    fn hint(self) -> Option<&'static str> {
        match self {
            Relate::Dependency => Some("Dependency: from the client to the supplier, each a class or a package"),
            Relate::Realization => Some("Interface realization: from the implementing class to its interface"),
            Relate::AssociationClass => Some("Association class: between two classes, with a card of its own"),
            Relate::TemplateBinding => Some("Template binding: from the bound class to its template"),
            Relate::NAry => Some("N-ary association: click each class in turn, then press Enter"),
            Relate::PackageImport => Some("Package import «import»: from the importing package to the imported one, its members passed on"),
            Relate::PackageAccess => Some("Package access «access»: from the importing package to the imported one, its members kept to it"),
            Relate::PackageMerge => Some("Package merge «merge»: from the receiving package to the merged one, its contents merged into it"),
            _ => None,
        }
    }

    fn after_separator(self) -> bool {
        matches!(self, Relate::Realization | Relate::NAry | Relate::PackageImport)
    }

    fn named(self) -> bool {
        !matches!(self, Relate::Generalization | Relate::Realization | Relate::AssociationClass | Relate::TemplateBinding | Relate::NAry)
    }

    fn placed(self) -> bool {
        matches!(self, Relate::Dependency | Relate::PackageImport | Relate::PackageAccess | Relate::PackageMerge)
    }

    fn imports(self) -> bool {
        matches!(self, Relate::PackageImport | Relate::PackageAccess)
    }

    fn packages(self) -> bool {
        self.imports() || self == Relate::PackageMerge
    }

    fn matched(self) -> (archforge_uml::matches::Kind, [&'static str; 2]) {
        match self {
            Relate::PackageImport | Relate::PackageAccess => (archforge_uml::matches::Kind::PackageImport, ["importing_package", "imported_package"]),
            Relate::PackageMerge => (archforge_uml::matches::Kind::PackageMerge, ["receiving_package", "merged_package"]),
            _ => (archforge_uml::matches::Kind::Dependency, ["client", "supplier"]),
        }
    }

    fn keyword(self) -> Option<String> {
        match self {
            Relate::TemplateBinding => Some(tr("«bind»")),
            Relate::PackageImport => Some(tr("«import»")),
            Relate::PackageAccess => Some(tr("«access»")),
            Relate::PackageMerge => Some(tr("«merge»")),
            _ => None,
        }
    }

    fn associates(self) -> bool {
        matches!(self, Relate::Association | Relate::Directed | Relate::Aggregation | Relate::Composition)
    }

    pub fn key(self) -> &'static str {
        match self {
            Relate::Association => "association",
            Relate::Directed => "directed",
            Relate::Aggregation => "aggregation",
            Relate::Composition => "composition",
            Relate::Generalization => "generalization",
            Relate::Dependency => "dependency",
            Relate::Realization => "realization",
            Relate::AssociationClass => "association-class",
            Relate::TemplateBinding => "template-binding",
            Relate::NAry => "n-ary",
            Relate::PackageImport => "package-import",
            Relate::PackageAccess => "package-access",
            Relate::PackageMerge => "package-merge",
        }
    }

    fn look(self) -> ([EndMark; 2], bool) {
        match self {
            Relate::Association => ([EndMark::None, EndMark::None], false),
            Relate::Directed => ([EndMark::None, EndMark::OpenArrow], false),
            Relate::Aggregation => ([EndMark::HollowDiamond, EndMark::None], false),
            Relate::Composition => ([EndMark::FilledDiamond, EndMark::None], false),
            Relate::Generalization => ([EndMark::None, EndMark::Triangle], false),
            Relate::Dependency => ([EndMark::None, EndMark::OpenArrow], true),
            Relate::Realization => ([EndMark::None, EndMark::Triangle], true),
            Relate::AssociationClass | Relate::NAry => ([EndMark::None, EndMark::None], false),
            Relate::TemplateBinding | Relate::PackageImport | Relate::PackageAccess | Relate::PackageMerge => {
                ([EndMark::None, EndMark::OpenArrow], true)
            }
        }
    }

    fn command(self, from: Uuid, to: Uuid) -> (&'static str, serde_json::Value, &'static str) {
        let (from, to) = (from.to_string(), to.to_string());
        match self {
            Relate::AssociationClass => ("uml.association-class.add", json!({ "from": from, "to": to }), "Add association class"),
            Relate::Generalization => ("uml.generalization.add", json!({ "specific": from, "general": to }), "Add generalization"),
            Relate::Dependency => ("uml.dependency.add", json!({ "client": from, "supplier": to }), "Add dependency"),
            Relate::Realization => ("uml.realization.add", json!({ "class": from, "interface": to }), "Add interface realization"),
            Relate::PackageImport => ("uml.package-import.add", import(from, to, "public"), "Add package import"),
            Relate::PackageAccess => ("uml.package-import.add", import(from, to, "private"), "Add package access"),
            Relate::PackageMerge => ("uml.package-merge.add", json!({ "receiving_package": from, "merged_package": to }), "Add package merge"),
            k => ("uml.association.add", json!({ "from": from, "to": to, "kind": k.key() }), "Add association"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum On {
    Structure,
    UseCases,
}

impl On {
    fn offers(self) -> &'static [Relate] {
        match self {
            On::Structure => &Relate::ALL,
            On::UseCases => &[Relate::Association],
        }
    }

    fn chosen(self, states: &NotationStates) -> Relate {
        let of = |uml: &crate::uml_state::UmlState| match self {
            On::Structure => uml.relation,
            On::UseCases => uml.use_case_relation,
        };
        uml(states).map(of).unwrap_or_default()
    }

    pub(crate) fn choose(self, states: &mut NotationStates, kind: Relate) {
        let Some(uml) = uml_mut(states) else { return };
        match self {
            On::Structure => uml.relation = kind,
            On::UseCases => uml.use_case_relation = kind,
        }
    }
}

fn import(from: String, to: String, visibility: &str) -> serde_json::Value {
    json!({ "importing_package": from, "imported_package": to, "visibility": visibility })
}

pub(crate) fn sample(paint: &egui::Painter, a: Pos2, b: Pos2, kind: Relate, ink: ux::Colour, fill: ux::Colour) {
    let ([start, end], dashed) = kind.look();
    let stroke = Stroke::new(1.2, ink);
    let z = 0.7;
    let short = |mark: EndMark, tip: Pos2, back: Pos2| {
        let len = match mark {
            EndMark::Triangle => 12.0 * 0.7,
            EndMark::HollowDiamond | EndMark::FilledDiamond => 20.0 * 0.7,
            _ => 0.0,
        };
        tip + (back - tip).normalized() * len
    };
    let line = [short(start, a, b), short(end, b, a)];
    if dashed {
        paint.extend(egui::Shape::dashed_line(&line, stroke, 4.0, 3.0));
    } else {
        paint.line_segment(line, stroke);
    }
    archforge_shell_api::canvas::line_mark(paint, start, a, b, stroke, z, fill);
    archforge_shell_api::canvas::line_mark(paint, end, b, a, stroke, z, fill);
    if kind == Relate::AssociationClass {
        let middle = a + (b - a) / 2.0;
        let card = Rect::from_center_size(middle - vec2(0.0, 9.0), vec2(11.0, 7.0));
        paint.rect_filled(card, 1.0, fill);
        paint.rect_stroke(card, 1.0, stroke, StrokeKind::Inside);
        paint.extend(egui::Shape::dashed_line(&[pos2(middle.x, card.bottom()), middle], Stroke::new(1.0, ink), 1.5, 1.5));
    }
    if let Some(keyword) = kind.keyword() {
        let g = ux::galley(paint, &keyword, types::TINY, ink, None);
        let middle = a + (b - a) / 2.0;
        paint.galley(pos2(middle.x - g.size().x / 2.0, middle.y - g.size().y - 1.0), g, ink.into());
    }
    if kind == Relate::NAry {
        let middle = a + (b - a) / 2.0;
        let (w, h) = (6.0, 4.0);
        let diamond = vec![middle - vec2(w, 0.0), middle - vec2(0.0, h), middle + vec2(w, 0.0), middle + vec2(0.0, h)];
        paint.add(egui::Shape::convex_polygon(diamond, fill, stroke));
        paint.line_segment([middle + vec2(0.0, h), middle + vec2(0.0, h + 6.0)], stroke);
    }
}

pub(crate) fn tool_face(on: On, cx: &CtxRef, paint: &egui::Painter, p: &Palette, b: Rect, ink: ux::Colour, active: bool) {
    let fill = if active { p.accent_tint } else { p.surface };
    sample(paint, b.center() - vec2(24.0, 0.0), b.center() + vec2(24.0, 0.0), on.chosen(cx.notation_states), ink, fill);
}

pub(crate) fn row_face(paint: &egui::Painter, p: &Palette, key: &str, at: Pos2, ink: ux::Colour) -> Option<f32> {
    let kind = Relate::ALL.into_iter().find(|k| key.strip_prefix("model.relate.") == Some(k.key()))?;
    sample(paint, at, at + vec2(44.0, 0.0), kind, ink, p.surface);
    Some(44.0)
}

const SEPARATOR: f32 = 13.0;

const HEADING: f32 = 40.0;
const FOOT: f32 = 12.0;
const EDGE: f32 = 8.0;

#[derive(Clone, Copy)]
enum Pick {
    Kind(Relate),
    Tool(&'static KindTool),
}

impl Pick {
    fn key(self) -> &'static str {
        match self {
            Pick::Kind(kind) => kind.key(),
            Pick::Tool(tool) => tool.key,
        }
    }

    fn words(self) -> [String; 2] {
        match self {
            Pick::Kind(kind) => [tr(kind.word()), tr(kind.hint().unwrap_or(kind.word()))],
            Pick::Tool(tool) => [tr(tool.hint), tr(tool.hint)],
        }
    }
}

pub(crate) fn popover(on: On, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, anchor: Rect, also: &'static [KindTool]) {
    let paint = ui.painter().clone();
    let rows: Vec<Pick> = on.offers().iter().copied().map(Pick::Kind).chain(also.iter().map(Pick::Tool)).collect();
    let starts_group = |i: usize| match rows.get(i) {
        Some(Pick::Kind(kind)) => kind.after_separator(),
        Some(Pick::Tool(_)) => i == on.offers().len(),
        None => false,
    };
    let separators = |i: usize| (0..=i).filter(|k| starts_group(*k)).count() as f32 * SEPARATOR;
    let room = r.height() - 2.0 * EDGE - HEADING - FOOT - separators(rows.len());
    let step = (room / rows.len() as f32).clamp(24.0, 36.0);
    let row_top = |i: usize| HEADING + i as f32 * step + separators(i);
    let size = vec2(248.0, row_top(rows.len()) + FOOT);
    let x = (anchor.center().x - size.x / 2.0).clamp(r.left() + EDGE, (r.right() - size.x - EDGE).max(r.left() + EDGE));
    let y = (anchor.top() - EDGE - size.y).max(r.top() + EDGE);
    let m = Rect::from_min_size(pos2(x, y), size);
    ux::shadow(&paint, m, 10.0, p.shadow);
    paint.rect_filled(m, 10.0, p.surface);
    paint.rect_stroke(m, 10.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    ux::text(&paint, m.min + vec2(16.0, 14.0), &tr("Relationship").to_uppercase(), types::EYEBROW, p.text_secondary, Some(200.0));
    let chosen = on.chosen(cx.notation_states);
    let armed = rows.iter().position(|row| matches!(row, Pick::Tool(tool) if tool.arms() == cx.canvas.tool));
    let current = armed.or_else(|| rows.iter().position(|row| matches!(row, Pick::Kind(kind) if *kind == chosen)));
    for (i, item) in rows.iter().enumerate() {
        let row = Rect::from_min_size(m.min + vec2(8.0, row_top(i)), vec2(size.x - 16.0, step - 2.0));
        if starts_group(i) {
            let y = row.top() - SEPARATOR / 2.0 - 1.0;
            paint.line_segment([pos2(m.left() + 16.0, y), pos2(m.right() - 16.0, y)], Stroke::new(1.0, p.border));
        }
        let [word, name] = item.words();
        let resp = control_cx(cx, ui, &format!("workspace.relate.{}", item.key()), "menu-item", row, true).accessible_name(name);
        let current = current == Some(i);
        if current {
            paint.rect_filled(row, 6.0, p.accent_tint);
        } else if resp.hovered() {
            paint.rect_filled(row, 6.0, p.page);
        }
        let (ink, fill) = if current { (p.accent, p.accent_tint) } else { (p.text_secondary, p.surface) };
        match item {
            Pick::Kind(kind) => sample(&paint, row.left_center() + vec2(10.0, 0.0), row.left_center() + vec2(54.0, 0.0), *kind, ink, fill),
            Pick::Tool(tool) => {
                ux::icon_mid(&paint, row.left_center() + vec2(32.0, 0.0), tool.icon, ink);
            }
        }
        ux::text_mid(
            &paint,
            row.left() + 70.0,
            row.center().y,
            &word,
            types::UI,
            if current { p.accent } else { p.text },
            Some(row.width() - 70.0 - 32.0),
        );
        if current {
            ux::icon_mid(&paint, row.right_center() - vec2(16.0, 0.0), &icons::TICK, p.accent);
        }
        if resp.clicked() {
            cx.canvas.tool = match item {
                Pick::Kind(kind) => {
                    on.choose(cx.notation_states, *kind);
                    archforge_shell_api::canvas::Tool::Connect(TOOL)
                }
                Pick::Tool(tool) => tool.arms(),
            };
            cx.canvas.popover = None;
        }
    }
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| m.contains(pos) || anchor.contains(pos)));
    if outside || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
        cx.canvas.popover = None;
    }
}

pub(crate) fn end_of_node(kind: Relate, store: &Store, node: Uuid) -> Option<Obj> {
    let n = store.by_uuid(node)?;
    let e = store.get(n, archforge_diagram::node::ELEMENT).ok()?.as_ref()?;
    ends_at(kind, store, e).then_some(e)
}

fn ends_at(kind: Relate, store: &Store, element: Obj) -> bool {
    let Ok(class) = store.class_of(element) else { return false };
    match kind {
        Relate::Dependency => archforge_uml::is_classifier(class) || class == archforge_uml::PACKAGE,
        _ if kind.packages() => class == archforge_uml::PACKAGE,
        _ => archforge_uml::is_classifier(class),
    }
}

fn shown_at(store: &Store, node: Uuid) -> Option<Obj> {
    store.by_uuid(node).and_then(|n| store.get(n, archforge_diagram::node::ELEMENT).ok()?.as_ref())
}

fn shows_package(store: &Store, node: Uuid) -> bool {
    shown_at(store, node).is_some_and(|e| is_package(store, e))
}

fn is_package(store: &Store, element: Obj) -> bool {
    store.class_of(element).ok() == Some(archforge_uml::PACKAGE)
}

fn joins(kind: Relate) -> String {
    match kind {
        Relate::Dependency => tr("A dependency joins classes, other classifiers and packages"),
        Relate::Generalization => tr("A generalization joins classifiers, never a package"),
        Relate::Realization => tr("An interface realization joins a class and an interface, never a package"),
        Relate::AssociationClass => tr("An association class joins only classes"),
        Relate::TemplateBinding => tr("A template binding joins classifiers, never a package"),
        Relate::PackageImport => tr("A package import joins two packages, never a classifier"),
        Relate::PackageAccess => tr("A package access joins two packages, never a classifier"),
        Relate::PackageMerge => tr("A package merge joins two packages, never a classifier"),
        Relate::Association | Relate::Directed | Relate::Aggregation | Relate::Composition | Relate::NAry => {
            tr("An association joins classes and interfaces, never a package")
        }
    }
}

fn no_end(kind: Relate, store: &Store, nodes: &[Uuid]) -> String {
    if nodes.iter().any(|n| shown_at(store, *n).is_some_and(|e| crate::uml_objects::is_object(store, e))) {
        joins_no_object()
    } else if kind == Relate::Dependency || nodes.iter().any(|n| shows_package(store, *n)) {
        joins(kind)
    } else {
        tr("A relationship joins two classes or interfaces")
    }
}

fn realization_refusal(store: &Store, implementing: Option<Obj>, contract: Option<Obj>, except: Option<Obj>) -> Option<String> {
    use archforge_uml::relations::RealizationProblem as P;
    let problem = match (implementing, contract) {
        (Some(i), Some(c)) => archforge_uml::relations::realization_problem(store, i, c, except)?,
        (None, _) => P::NotAClass,
        (Some(_), None) => P::NotAnInterface,
    };
    Some(match problem {
        P::NotAClass => tr("Only a class implements an interface"),
        P::NotAnInterface => tr("A class realizes only an interface"),
        P::Again => tr("This class realizes that interface already"),
    })
}

fn generalization_refusal(uis: &[&'static dyn NotationUi], store: &Store, specific: Obj, general: Obj, except: Option<Obj>) -> Option<String> {
    let problem = archforge_uml::relations::generalization_problem(store, specific, general, except)?;
    let reason = problem.reason(store, specific, general);
    Some(archforge_shell_api::panels::said(uis, &reason).unwrap_or_else(|| problem.why(store, specific, general)))
}

fn is_class(store: &Store, element: Obj) -> bool {
    store.class_of(element).is_ok_and(|c| c == archforge_uml::CLASS || c == archforge_uml::ASSOCIATION_CLASS)
}

fn joins_no_object() -> String {
    tr("A relationship joins classes; the Link tool joins objects")
}

fn kind_start_problem(kind: Relate, store: &Store, element: Obj) -> Option<String> {
    if crate::uml_objects::is_object(store, element) {
        return Some(joins_no_object());
    }
    if kind == Relate::NAry {
        return Some(tr("An n-ary association is drawn by clicking each class in turn"));
    }
    if (is_package(store, element) || kind.packages()) && !ends_at(kind, store, element) {
        return Some(joins(kind));
    }
    if kind == Relate::Realization && !is_class(store, element) {
        return Some(tr("Only a class implements an interface"));
    }
    if kind == Relate::TemplateBinding {
        return crate::uml_bindings::start_problem(store, element);
    }
    association_refusal(kind, store, element).or_else(|| class_end_refusal(kind, store, element))
}

fn class_end_refusal(kind: Relate, store: &Store, element: Obj) -> Option<String> {
    (kind == Relate::AssociationClass && archforge_uml::relations::association_class_end_problem(store, element, None).is_some())
        .then(|| tr("An association class joins only classes"))
}

pub(crate) fn association_refusal(kind: Relate, store: &Store, element: Obj) -> Option<String> {
    if !kind.associates() || archforge_uml::relations::association_end_problem(store, element).is_none() {
        return None;
    }
    Some(match store.class_of(element).ok() {
        Some(c) if c == archforge_uml::ENUMERATION => tr("An enumeration is a data type and joins no association"),
        Some(c) if c == archforge_uml::PRIMITIVE_TYPE => tr("A primitive type joins no association"),
        _ => tr("A data type joins no association"),
    })
}

pub(crate) fn start_problem(cx: &CtxRef, store: &Store, element: Obj) -> Option<String> {
    kind_start_problem(On::Structure.chosen(cx.notation_states), store, element)
}

pub(crate) fn tool_hint(on: On, cx: &CtxRef) -> Option<String> {
    on.chosen(cx.notation_states).hint().map(tr)
}

pub fn connect(cx: &mut Ctx, d: Obj, from_node: Uuid, to_node: Uuid) {
    cx.canvas.notice = None;
    let kind = On::Structure.chosen(cx.notation_states);
    if kind == Relate::NAry {
        cx.canvas.notice = Some(tr("An n-ary association is drawn by clicking each class in turn"));
        return;
    }
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    if kind == Relate::Realization
        && let Some(why) = realization_refusal(store, end_of_node(kind, store, from_node), end_of_node(kind, store, to_node), None)
    {
        cx.canvas.notice = Some(why);
        return;
    }
    let (Some(from), Some(to)) = (end_of_node(kind, store, from_node), end_of_node(kind, store, to_node)) else {
        cx.canvas.notice = Some(no_end(kind, store, &[from_node, to_node]));
        return;
    };
    let refusal = association_refusal(kind, store, from)
        .or_else(|| association_refusal(kind, store, to))
        .or_else(|| class_end_refusal(kind, store, from))
        .or_else(|| class_end_refusal(kind, store, to))
        .or_else(|| (kind == Relate::Generalization).then(|| generalization_refusal(cx.notation_uis, store, from, to, None)).flatten());
    if let Some(why) = refusal {
        cx.canvas.notice = Some(why);
        return;
    }
    if kind == Relate::AssociationClass {
        connect_class(cx, d, (from, from_node), (to, to_node), None);
        return;
    }
    if kind == Relate::TemplateBinding {
        match crate::uml_bindings::refusal(cx.notation_uis, store, from, to, None) {
            Some(why) => cx.canvas.notice = Some(why),
            None => crate::uml_bindings::open_new(cx, d, (from_node, to_node), from, to),
        }
        return;
    }
    let (Ok(from), Ok(to), Ok(diagram)) = (store.uuid(from), store.uuid(to), store.uuid(d)) else { return };
    let (cmd, mut params, label) = kind.command(from, to);
    let placed = kind.placed();
    if placed {
        place(kind, session, &mut params, &[("diagram", diagram), ("source", from_node), ("target", to_node)]);
    }
    let out = session.batch(&tr(label), |b| {
        let r = b.execute(cmd, &params)?;
        if placed {
            return Ok(());
        }
        let element = r.get("id").and_then(|i| i.as_str()).unwrap_or_default();
        draw_line(b, kind, (diagram, element), [&from_node.to_string(), &to_node.to_string()])
    });
    match out {
        Ok(o) if placed => reused(cx, kind, o.value.get(0), (diagram, from_node, to_node)),
        Ok(o) => {
            if let Some(id) = o.value.get(0).and_then(|v| v.get("id")).and_then(|v| v.as_str())
                && let Err(e) = run_cx(cx, "view.select", json!({ "ids": [id] }))
            {
                cx.canvas.notice = Some(e);
            }
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}

fn draw_line(
    b: &mut archforge_engine::Batch<'_, Store, archforge_diagram::ProjectView>,
    kind: Relate,
    (diagram, element): (Uuid, &str),
    [source, target]: [&str; 2],
) -> Result<(), archforge_engine::EngineError> {
    let line = json!({ "diagram": diagram.to_string(), "element": element, "source": source, "target": target });
    let drawn = b.execute("diagram.connect", &line)?;
    if kind.named() {
        b.execute("diagram.label", &json!({ "edge": drawn.get("id"), "kind": "name", "at": "middle" }))?;
    }
    Ok(())
}

fn place(
    kind: Relate,
    session: &archforge_engine::Session<Store, archforge_diagram::ProjectView>,
    params: &mut serde_json::Value,
    ids: &[(&str, Uuid)],
) {
    let Some(fields) = params.as_object_mut() else { return };
    for (key, id) in ids {
        fields.insert((*key).to_string(), json!(id.to_string()));
    }
    if kind.packages() {
        let at = session.token();
        fields.insert("expected_revision".to_string(), json!({ "history": at.history, "revision": at.revision }));
    }
}

fn reused(cx: &mut Ctx, kind: Relate, out: Option<&serde_json::Value>, at: (Uuid, Uuid, Uuid)) {
    let Some(out) = out.filter(|o| o.get("outcome").and_then(|v| v.as_str()) == Some("choiceRequired")) else { return };
    let candidates = out.get("candidates").and_then(|v| v.as_array()).map(Vec::as_slice).unwrap_or_default();
    let restore = cx.session.as_ref().map(|s| s.view().selection.iter().filter_map(|o| s.doc().uuid(*o).ok()).collect()).unwrap_or_default();
    choose_among(cx, kind, candidates, at, restore, None);
}

fn choose_among(
    cx: &mut Ctx,
    kind: Relate,
    candidates: &[serde_json::Value],
    (diagram, source, target): (Uuid, Uuid, Uuid),
    restore: Vec<Uuid>,
    reason: Option<String>,
) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let candidates = rows(store, kind, candidates);
    let title = match kind.matched().0 {
        archforge_uml::matches::Kind::PackageImport => tr("Choose existing import"),
        archforge_uml::matches::Kind::PackageMerge => tr("Choose existing merge"),
        archforge_uml::matches::Kind::Dependency => tr("Choose existing dependency"),
    };
    cx.canvas.reuse = Some(Chooser { title, kind: kind.key(), candidates, reason, restore, diagram, source, target });
}

pub(crate) fn rows(store: &Store, kind: Relate, candidates: &[serde_json::Value]) -> Vec<Candidate> {
    let unnamed: Vec<Uuid> = candidates
        .iter()
        .filter(|c| c.get("name").and_then(|n| n.as_str()) == Some(""))
        .filter_map(|c| Uuid::parse(c.get("id")?.as_str()?))
        .collect();
    candidates.iter().filter_map(|c| candidate(store, kind, c, &unnamed)).collect()
}

fn candidate(store: &Store, kind: Relate, c: &serde_json::Value, among: &[Uuid]) -> Option<Candidate> {
    let id = Uuid::parse(c.get("id")?.as_str()?)?;
    let name = c.get("name")?.as_str()?;
    let name = if name.is_empty() { unnamed(kind, id, among) } else { name.to_string() };
    let end = |key: &str, label: String| {
        let end = store.by_uuid(Uuid::parse(c.get(key)?.as_str()?)?)?;
        Some(End { label, parts: end_parts(store, end) })
    };
    let [from, to] = kind.matched().1;
    let (ends, detail) = if kind.imports() {
        let private = c.get("detail").and_then(|d| d.get("visibility")).and_then(|v| v.as_str()) == Some("private");
        ([end(from, tr("Importing package"))?, end(to, tr("Imported package"))?], visibility(private))
    } else if kind == Relate::PackageMerge {
        ([end(from, tr("Receiving package"))?, end(to, tr("Merged package"))?], vec![tr("Package merge")])
    } else {
        ([end(from, tr("Client"))?, end(to, tr("Supplier"))?], Vec::new())
    };
    Some(Candidate { id, name, ends, detail, shown: false })
}

fn visibility(private: bool) -> Vec<String> {
    vec![if private { tr("Package access") } else { tr("Package import") }]
}

pub(crate) fn detail_now(store: &Store, kind: &'static str, id: Uuid) -> Option<Vec<String>> {
    if !Relate::ALL.into_iter().any(|k| k.key() == kind && k.imports()) {
        return None;
    }
    let i = store.by_uuid(id).filter(|i| store.is_alive(*i) && store.class_of(*i).ok() == Some(archforge_uml::PACKAGE_IMPORT))?;
    let private = archforge_uml::package_relationships::visibility_of(store, i) == Some(archforge_uml::VisibilityKind::Private);
    Some(visibility(private))
}

fn unnamed(kind: Relate, id: Uuid, among: &[Uuid]) -> String {
    let id = id.to_string();
    let others: Vec<String> = among.iter().map(Uuid::to_string).filter(|o| *o != id).collect();
    let tail = |n: usize| id.get(id.len().saturating_sub(n)..).unwrap_or(&id);
    let mut n = 8;
    while n < id.len() && others.iter().any(|o| o.ends_with(tail(n))) {
        n += 1;
    }
    let short = tail(n);
    let said = match kind.matched().0 {
        archforge_uml::matches::Kind::PackageImport => tr("Import · {id}"),
        archforge_uml::matches::Kind::PackageMerge => tr("Merge · {id}"),
        archforge_uml::matches::Kind::Dependency => tr("Unnamed dependency · {id}"),
    };
    fmt(&said, &[("id", short)])
}

pub(crate) fn choose(cx: &mut Ctx, chooser: Chooser, chosen: Uuid) {
    let Some(kind) = Relate::ALL.into_iter().find(|k| k.key() == chooser.kind) else { return };
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    let (Some(from), Some(to)) = (end_of_node(kind, store, chooser.source), end_of_node(kind, store, chooser.target)) else { return };
    let said = chooser.candidates.iter().find(|c| c.id == chosen).map(|c| c.shown);
    let d = store.by_uuid(chooser.diagram);
    let shown =
        store.by_uuid(chosen).filter(|r| store.is_alive(*r)).zip(d).map(|(r, d)| !archforge_diagram::commands::edges_showing(store, d, r).is_empty());
    if shown.is_some() && said.is_some() && shown != said {
        let why = tr("The diagram changed while the list was open, so what choosing each does is shown again. Nothing was changed.");
        refresh(cx, kind, chooser, (from, to), why);
        return;
    }
    let said = chooser.candidates.iter().find(|c| c.id == chosen).map(|c| c.detail.clone());
    let now = detail_now(store, chooser.kind, chosen);
    if now.is_some() && said.is_some() && now != said {
        let why = tr("A relationship in the list changed while it was open, so the list is shown again. Nothing was changed.");
        refresh(cx, kind, chooser, (from, to), why);
        return;
    }
    let (Ok(from_id), Ok(to_id)) = (store.uuid(from), store.uuid(to)) else { return };
    let (cmd, mut params, label) = kind.command(from_id, to_id);
    let ids = [("diagram", chooser.diagram), ("source", chooser.source), ("target", chooser.target), ("existing", chosen)];
    place(kind, session, &mut params, &ids);
    let Err(e) = session.batch(&tr(label), |b| b.execute(cmd, &params).map(|_| ())) else { return };
    let why = archforge_shell_api::panels::refusal(cx.notation_uis, &e);
    refresh(cx, kind, chooser, (from, to), why);
}

fn refresh(cx: &mut Ctx, kind: Relate, chooser: Chooser, (from, to): (Obj, Obj), why: String) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let (matched, names) = kind.matched();
    let now = archforge_uml::matches::existing_matches(store, matched, from, to);
    if now.is_empty() {
        cx.canvas.notice = Some(why);
        return;
    }
    let candidates: Vec<serde_json::Value> =
        now.into_iter().filter_map(|r| archforge_uml::matches::candidate_json(store, matched, r, names).ok()).collect();
    let at = (chooser.diagram, chooser.source, chooser.target);
    choose_among(cx, kind, &candidates, at, chooser.restore, Some(why));
}

pub(crate) const CARD_RISE: f64 = 56.0;

pub(crate) fn card_place(a: archforge_diagram::Rect, b: archforge_diagram::Rect, (w, h): (f64, f64)) -> (f64, f64, f64, f64) {
    let middle = ((a.x + a.width / 2.0 + b.x + b.width / 2.0) / 2.0, (a.y + a.height / 2.0 + b.y + b.height / 2.0) / 2.0);
    ((middle.0 - w / 2.0).round(), (middle.1 - CARD_RISE - h).round(), w, h)
}

type NewEnd = (String, (f64, f64, f64, f64));

pub(crate) fn connect_class(cx: &mut Ctx, d: Obj, from: (Obj, Uuid), to: (Obj, Uuid), new: Option<NewEnd>) {
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    let Some(package) = archforge_uml::nesting::home_package(store, from.0) else {
        cx.canvas.notice = Some(tr("A relationship joins two classes or interfaces"));
        return;
    };
    let mut taken: Vec<String> = archforge_uml::names::classifiers(store, package).into_iter().map(|c| archforge_core::name_of(store, c)).collect();
    taken.extend(new.as_ref().map(|(n, _)| n.clone()));
    let Some(name) = archforge_shell_api::explorer::fresh_name(crate::uml_classifier::Classifier::AssociationClass.stem(), taken.into_iter(), false)
    else {
        cx.canvas.notice = Some(tr("No free name is left"));
        return;
    };
    let rect_of = |node: Uuid| store.by_uuid(node).map(|n| archforge_diagram::grid::drawn_bounds(store, session.view(), n));
    let to_rect = match &new {
        Some((_, (x, y, w, h))) => Some(archforge_diagram::Rect::new(*x, *y, *w, *h)),
        None => rect_of(to.1),
    };
    let (Some(from_rect), Some(to_rect)) = (rect_of(from.1), to_rect) else { return };
    let (card_x, card_y, card_w, card_h) = card_place(from_rect, to_rect, crate::uml_classifier::Classifier::AssociationClass.size());
    let (Ok(diagram), Ok(from_id), Ok(home)) = (store.uuid(d), store.uuid(from.0), store.uuid(package)) else { return };
    let to_id = store.uuid(to.0).ok();
    let diagram_package = store.get(d, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref()).and_then(|p| store.uuid(p).ok());
    let named = name.clone();
    let made = new.clone();
    let out = session.batch(&tr("Add association class"), |b| {
        let (to_class, to_node) = match &made {
            Some((class_name, (x, y, w, h))) => {
                let package = diagram_package.unwrap_or(home).to_string();
                let c = b.execute("uml.class.add", &json!({ "package": package, "name": class_name }))?;
                let class = c.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
                let n = b.execute(
                    "diagram.place",
                    &json!({ "diagram": diagram.to_string(), "element": class, "x": x, "y": y, "width": w, "height": h }),
                )?;
                (class, n.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string())
            }
            None => (to_id.map(|u| u.to_string()).unwrap_or_default(), to.1.to_string()),
        };
        let a = b.execute("uml.association-class.add", &json!({ "from": from_id.to_string(), "to": to_class, "name": named }))?;
        let element = a.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
        b.execute(
            "diagram.connect",
            &json!({ "diagram": diagram.to_string(), "element": element, "source": from.1.to_string(), "target": to_node }),
        )?;
        b.execute(
            "diagram.place",
            &json!({ "diagram": diagram.to_string(), "element": element, "x": card_x, "y": card_y, "width": card_w, "height": card_h }),
        )?;
        Ok(())
    });
    match out {
        Ok(o) => {
            let id_at = |i: usize| o.value.get(i).and_then(|v| v.get("id")).and_then(|v| v.as_str()).and_then(Uuid::parse);
            let (element, card) = if new.is_some() { (id_at(2), id_at(4)) } else { (id_at(0), id_at(2)) };
            let Some(element) = element else { return };
            let _ = run_cx(cx, "view.select", json!({ "ids": [element.to_string()] }));
            let rename = match new {
                Some((class_name, _)) => id_at(0).zip(id_at(1)).map(|(class, node)| (node, class, class_name)),
                None => card.map(|card| (card, element, name)),
            };
            if let Some((node, element, text)) = rename {
                cx.canvas.rename = Some(archforge_shell_api::editing::NodeRename::new(node, element, text));
                cx.canvas.focused = true;
            }
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}

pub(crate) fn connect_to_new(cx: &mut Ctx, d: Obj, from_node: Uuid, x: f64, y: f64) {
    cx.canvas.notice = None;
    let kind = On::Structure.chosen(cx.notation_states);
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    let Some(package) = store.get(d, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref()) else {
        cx.canvas.notice = Some(tr("The diagram is of no package"));
        return;
    };
    let Some(from) = end_of_node(kind, store, from_node) else {
        cx.canvas.notice = Some(no_end(kind, store, &[from_node]));
        return;
    };
    if let Some(why) = kind_start_problem(kind, store, from) {
        cx.canvas.notice = Some(why);
        return;
    }
    if kind == Relate::TemplateBinding {
        cx.canvas.notice = Some(tr("A binding ends at a template: a class, an interface or a data type with template parameters"));
        return;
    }
    if kind.packages() {
        cx.canvas.notice = Some(tr("Choose an existing package"));
        return;
    }
    if kind == Relate::AssociationClass {
        let names = archforge_uml::names::classifiers(store, package).into_iter().map(|c| archforge_core::name_of(store, c));
        let Some(name) = archforge_shell_api::explorer::fresh_name(crate::uml_classifier::Classifier::Class.stem(), names, false) else {
            cx.canvas.notice = Some(tr("No free name is left"));
            return;
        };
        let (w, h) = crate::uml_classifier::Classifier::Class.size();
        let place = ((x - w / 2.0).round(), (y - h / 2.0).round(), w, h);
        connect_class(cx, d, (from, from_node), (from, from_node), Some((name, place)));
        return;
    }
    let (Ok(package_id), Ok(diagram), Ok(from_id)) = (store.uuid(package), store.uuid(d), store.uuid(from)) else { return };
    if kind == Relate::Dependency {
        let pending = crate::uml_supplier::Pending { source: from_id, node: from_node, diagram, package: package_id, at: (x, y) };
        crate::uml_supplier::open(cx, pending);
        return;
    }
    let made = match crate::uml_classifier::Classifier::of(store, from) {
        _ if kind == Relate::Realization => crate::uml_classifier::Classifier::Interface,
        Some(crate::uml_classifier::Classifier::Interface) if kind == Relate::Generalization => crate::uml_classifier::Classifier::Interface,
        Some(crate::uml_classifier::Classifier::Enumeration) if kind == Relate::Generalization => crate::uml_classifier::Classifier::Enumeration,
        Some(crate::uml_classifier::Classifier::DataType) if kind == Relate::Generalization => crate::uml_classifier::Classifier::DataType,
        Some(crate::uml_classifier::Classifier::PrimitiveType) if kind == Relate::Generalization => crate::uml_classifier::Classifier::PrimitiveType,
        _ => crate::uml_classifier::Classifier::Class,
    };
    let names = archforge_uml::names::classifiers(store, package).into_iter().map(|c| archforge_core::name_of(store, c));
    let Some(name) = archforge_shell_api::explorer::fresh_name(made.stem(), names, false) else {
        cx.canvas.notice = Some(tr("No free name is left"));
        return;
    };
    let (w, h) = made.size();
    let (px, py) = ((x - w / 2.0).round(), (y - h / 2.0).round());
    let name_for_batch = name.clone();
    let out = session.batch(&made.add_step(), |b| {
        let c = b.execute(made.add_command(), &json!({ "package": package_id.to_string(), "name": name_for_batch }))?;
        let class = c.get("id").and_then(|i| i.as_str()).and_then(Uuid::parse).unwrap_or(from_id);
        let n = b.execute(
            "diagram.place",
            &json!({ "diagram": diagram.to_string(), "element": class.to_string(), "x": px, "y": py, "width": w, "height": h }),
        )?;
        let node = n.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
        let (cmd, params, _) = kind.command(from_id, class);
        let r = b.execute(cmd, &params)?;
        let element = r.get("id").and_then(|i| i.as_str()).unwrap_or_default();
        draw_line(b, kind, (diagram, element), [&from_node.to_string(), &node])
    });
    match out {
        Ok(o) => {
            let id_at = |i: usize| o.value.get(i).and_then(|v| v.get("id")).and_then(|v| v.as_str()).and_then(Uuid::parse);
            if let (Some(class), Some(node)) = (id_at(0), id_at(1)) {
                rename_new(cx, class, node, name);
            }
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}

enum Landing {
    Open { next: String },
    Refused { why: String, next: String },
    New,
    Again { line: Uuid, shown: bool },
    Moves,
}

impl Landing {
    fn takes(&self) -> bool {
        matches!(self, Landing::New | Landing::Again { .. } | Landing::Moves)
    }

    fn words(self) -> [String; 2] {
        match self {
            Landing::Open { next } => [next, tr("Esc cancels")],
            Landing::Refused { why, next } => [why, next],
            Landing::New => [tr("Let go to associate this actor and this use case"), tr("Esc cancels")],
            Landing::Again { shown: true, .. } => [tr("These two are associated already"), tr("Let go to select their line")],
            Landing::Again { shown: false, .. } => [tr("These two are associated already"), tr("Let go to draw their line")],
            Landing::Moves => [tr("Let go to move this end here"), tr("Esc cancels")],
        }
    }

    fn stops(self) -> Option<String> {
        match self {
            Landing::Open { next } => Some(next),
            Landing::Refused { why, next } => Some([why, next].join("\n")),
            _ => None,
        }
    }
}

fn refused(uis: &[&'static dyn NotationUi], store: &Store, problem: Problem, [from, to]: [Obj; 2]) -> String {
    archforge_shell_api::panels::said(uis, &problem.reason(store)).unwrap_or_else(|| problem.why(store, from, to))
}

fn landing(cx: &CtxRef, from_node: Uuid, to_node: Option<Uuid>) -> Option<Landing> {
    let store = cx.session.as_ref()?.doc();
    let Some(from) = shown_at(store, from_node).filter(|o| archforge_uml::participations::takes_part(store, *o)) else {
        return Some(Landing::Open { next: joins_both() });
    };
    let to_actor = store.class_of(from).ok() == Some(archforge_uml::USE_CASE);
    let next = if to_actor { tr("Drop the line on an actor") } else { tr("Drop the line on a use case") };
    let Some(to) = to_node.and_then(|n| shown_at(store, n)) else { return Some(Landing::Open { next }) };
    let d = archforge_diagram::diagram_of(store, store.by_uuid(from_node)?)?;
    let shown = |line: &Obj| !archforge_diagram::commands::edges_showing(store, d, *line).is_empty();
    let joining = archforge_uml::participations::joining(store, from, to);
    if let Some(line) = joining.iter().find(|line| shown(line)).or(joining.first()) {
        return Some(Landing::Again { line: store.uuid(*line).ok()?, shown: shown(line) });
    }
    Some(match archforge_uml::participations::join_problem(store, from, to) {
        Some(problem) => Landing::Refused { why: refused(cx.notation_uis, store, problem, [from, to]), next },
        None => Landing::New,
    })
}

fn end_landing(cx: &CtxRef, element: Uuid, source: bool, to_node: Option<Uuid>) -> Option<Landing> {
    let store = cx.session.as_ref()?.doc();
    let a = store.by_uuid(element).filter(|a| archforge_uml::participations::is_drawn_between_both(store, *a))?;
    let [first, second] = archforge_uml::figures::member_ends(store, a)?;
    let end = if source { first } else { second };
    let was = archforge_uml::nary::end_type(store, end)?;
    let goal = store.class_of(was).ok() == Some(archforge_uml::USE_CASE);
    let next = if goal { tr("Drop this end on another use case") } else { tr("Drop this end on another actor") };
    let Some(onto) = to_node.and_then(|n| shown_at(store, n)).filter(|o| *o != was) else { return Some(Landing::Open { next }) };
    Some(match archforge_uml::participations::move_problem(store, a, end, onto) {
        Some(problem) => Landing::Refused { why: refused(cx.notation_uis, store, problem, [onto, was]), next },
        None => Landing::Moves,
    })
}

pub(crate) fn associate(cx: &mut Ctx, d: Obj, from_node: Uuid, to_node: Option<Uuid>) {
    cx.canvas.notice = None;
    let exists = match landing(&cx.cx_ref(), from_node, to_node) {
        Some(Landing::New) => None,
        Some(Landing::Again { line, shown: false }) => Some(line),
        Some(Landing::Again { line, shown: true }) => {
            archforge_shell_api::editing::select_cx(cx, vec![line]);
            cx.canvas.notice = Some(tr("These two are associated already"));
            return;
        }
        Some(elsewhere) => {
            cx.canvas.notice = elsewhere.stops();
            return;
        }
        None => return,
    };
    let (Some(session), Some(to_node)) = (cx.session.as_mut(), to_node) else { return };
    let store = session.doc();
    let id = |o: Option<Obj>| o.and_then(|o| store.uuid(o).ok());
    let to = shown_at(store, to_node);
    let (Some(from_id), Some(to_id), Some(diagram)) = (id(shown_at(store, from_node)), id(to), id(Some(d))) else { return };
    let (command, params, adds) = Relate::Association.command(from_id, to_id);
    let label = if exists.is_some() { tr("Draw association") } else { tr(adds) };
    let mut line = exists;
    let out = session.batch(&label, |b| {
        if line.is_none() {
            line = b.execute(command, &params)?.get("id").and_then(|i| i.as_str()).and_then(Uuid::parse);
        }
        let first = line.and_then(|a| archforge_uml::figures::ends(b.doc(), b.doc().by_uuid(a)?)).map(|(first, _)| first);
        let [source, target] = if first == to { [to_node, from_node] } else { [from_node, to_node] }.map(|n| n.to_string());
        draw_line(b, Relate::Association, (diagram, &line.map(|a| a.to_string()).unwrap_or_default()), [&source, &target])
    });
    match out {
        Ok(_) => {
            archforge_shell_api::editing::select_cx(cx, line.into_iter().collect());
            cx.canvas.notice = exists.map(|_| tr("These two are associated already"));
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}

fn joins_both() -> String {
    tr("Draw the line from an actor to a use case, or from a use case to an actor")
}

pub(crate) fn association_start_problem(store: &Store, element: Obj) -> Option<String> {
    (!archforge_uml::participations::takes_part(store, element)).then(joins_both)
}

pub(crate) fn live_association(
    cx: &CtxRef,
    paint: &egui::Painter,
    p: &Palette,
    view: archforge_shell_api::canvas::View,
    from_node: Uuid,
    pointer: Pos2,
    target: Option<Rect>,
) {
    let Some(session) = cx.session.as_ref() else { return };
    let store = session.doc();
    let Some(from) = store.by_uuid(from_node).filter(|n| store.is_alive(*n)) else { return };
    let Some(d) = archforge_diagram::diagram_of(store, from) else { return };
    let grid = archforge_shell_api::canvas::current_grid(cx.canvas, session, d);
    let outline = |n: Option<Obj>| n.and_then(|n| grid.outline(n));
    let Some(start) = outline(Some(from)) else { return };
    let landing = landing(cx, from_node, cx.canvas.over);
    let z = view.zoom;
    let end = outline(cx.canvas.over.and_then(|n| store.by_uuid(n)));
    if let (Some(end), Some(rect), true) = (end, target, landing.as_ref().is_some_and(Landing::takes)) {
        let line = archforge_diagram::route::between(archforge_diagram::Way::Straight, start, end, (0.5, 0.5), &[], &[]);
        let line: Vec<Pos2> = line.into_iter().map(|(x, y)| view.to_screen(x, y)).collect();
        paint.add(egui::Shape::line(line, Stroke::new((1.5 * z).clamp(1.0, 3.0), p.accent)));
        paint.rect_stroke(rect.expand(4.0), 4.0, Stroke::new(1.5, p.accent), StrokeKind::Inside);
        return;
    }
    let (x, y) = start.exit(view.to_canvas(pointer));
    let ink = if matches!(landing, Some(Landing::Refused { .. })) { p.text_muted } else { p.accent };
    let stroke = Stroke::new((1.2 * z).clamp(1.0, 2.5), ink);
    paint.extend(egui::Shape::dashed_line(&[view.to_screen(x, y), pointer], stroke, 5.0 * z.max(0.5), 4.0 * z.max(0.5)));
}

pub(crate) fn drag_words(cx: &CtxRef) -> Option<[String; 2]> {
    use archforge_shell_api::editing::Gesture;
    let over = cx.canvas.over;
    let landing = match cx.canvas.gesture.as_ref()? {
        Gesture::Connect { from_node, .. } => landing(cx, *from_node, over),
        Gesture::Reconnect { element, source, .. } => end_landing(cx, *element, *source, over),
        _ => None,
    };
    landing.map(Landing::words)
}

pub(crate) fn rename_new(cx: &mut Ctx, element: Uuid, node: Uuid, text: String) {
    let _ = run_cx(cx, "view.select", json!({ "ids": [element.to_string()] }));
    cx.canvas.rename = Some(archforge_shell_api::editing::NodeRename::new(node, element, text));
    cx.canvas.focused = true;
}

pub fn reconnect(cx: &mut Ctx, element: Uuid, source: bool, to_node: Uuid, at: archforge_engine::Revision) {
    cx.canvas.notice = None;
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let line = store.by_uuid(element);
    if let Some((link, end)) = line.and_then(|l| crate::uml_link_draw::end_dragged(store, l, source)) {
        crate::uml_link_draw::reconnect(cx, link, end, to_node, at);
        return;
    }
    if line.is_some_and(|l| archforge_uml::nary::association_of_end(store, l).is_some()) {
        crate::uml_nary::reconnect_end(cx, element, to_node, at);
        return;
    }
    let ends = line.and_then(|e| archforge_uml::figures::ends(store, e));
    let dropped_on = store.by_uuid(to_node).and_then(|n| store.get(n, archforge_diagram::node::ELEMENT).ok()?.as_ref());
    if dropped_on.is_some() && ends.map(|(a, b)| if source { a } else { b }) == dropped_on {
        return;
    }
    if let Some(why) = end_landing(&cx.cx_ref(), element, source, Some(to_node)).and_then(Landing::stops) {
        cx.canvas.notice = Some(why);
        return;
    }
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    if let Some(r) = line.filter(|r| store.class_of(*r).ok() == Some(archforge_uml::INTERFACE_REALIZATION))
        && let Some((implementing, contract)) = archforge_uml::figures::ends(store, r)
    {
        let moved = end_of_node(Relate::Realization, store, to_node);
        let (i, c) = if source { (moved, Some(contract)) } else { (Some(implementing), moved) };
        let staying_fine = if source { store.class_of(contract).ok() == Some(archforge_uml::INTERFACE) } else { is_class(store, implementing) };
        if staying_fine
            && moved != Some(if source { implementing } else { contract })
            && let Some(why) = realization_refusal(store, i, c, Some(r))
        {
            cx.canvas.notice = Some(why);
            return;
        }
    }
    let target = match moved_end(store, line, to_node) {
        Ok(target) => target,
        Err(why) => {
            cx.canvas.notice = Some(why);
            return;
        }
    };
    if line.is_some_and(|l| store.class_of(l).ok() == Some(archforge_uml::ASSOCIATION))
        && let Some(why) = association_refusal(Relate::Association, store, target)
    {
        cx.canvas.notice = Some(why);
        return;
    }
    if let Some(l) = line.filter(|l| store.class_of(*l).ok() == Some(archforge_uml::ASSOCIATION_CLASS)) {
        let why = if l == target {
            Some(tr("An association class does not join itself"))
        } else {
            class_end_refusal(Relate::AssociationClass, store, target)
        };
        if let Some(why) = why {
            cx.canvas.notice = Some(why);
            return;
        }
    }
    if let (Some(r), Some((bound, template))) = (line.filter(|l| store.class_of(*l).ok() == Some(archforge_uml::TEMPLATE_BINDING)), ends) {
        let (b, t) = if source { (target, template) } else { (bound, target) };
        let why = crate::uml_bindings::refusal(cx.notation_uis, store, b, t, Some(r))
            .or_else(|| (!source).then(|| crate::uml_bindings::needs_arguments(store, t)).flatten());
        if let Some(why) = why {
            cx.canvas.notice = Some(why);
            return;
        }
    }
    if let Some(r) = line.filter(|l| store.class_of(*l).ok() == Some(archforge_uml::GENERALIZATION))
        && let Some(why) = crate::uml_sets::reconnect_refusal(store, r, target)
    {
        cx.canvas.notice = Some(why.clone());
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.set_refused = Some((element, why));
        }
        return;
    }
    if let (Some(r), Some((specific, general))) = (line.filter(|l| store.class_of(*l).ok() == Some(archforge_uml::GENERALIZATION)), ends) {
        let (s, g) = if source { (target, general) } else { (specific, target) };
        if let Some(why) = generalization_refusal(cx.notation_uis, store, s, g, Some(r)) {
            cx.canvas.notice = Some(why);
            return;
        }
    }
    let Ok(class) = store.uuid(target) else { return };
    let revision = json!({ "history": at.history, "revision": at.revision });
    let (relationship, class) = (element.to_string(), class.to_string());
    let (command, params) = if line.is_some_and(|l| store.class_of(l).ok() == Some(archforge_uml::PACKAGE_IMPORT)) {
        let end = if source { "importing_package" } else { "imported_package" };
        ("uml.package-import.set", json!({ "relationship": relationship, end: class, "expected_revision": revision }))
    } else {
        let end = if source { "source" } else { "target" };
        ("uml.relationship.reconnect", json!({ "relationship": relationship, "end": end, "class": class, "expected_revision": revision }))
    };
    match run_cx(cx, command, params) {
        Ok(out) => {
            let names: Vec<&str> =
                out.get("dropped").and_then(|d| d.as_array()).into_iter().flatten().filter_map(|d| d.get("name")?.as_str()).collect();
            if !names.is_empty() {
                cx.canvas.notice =
                    Some(fmt(&tr("The moved ends no longer subset or redefine {names}, so those were dropped."), &[("names", &names.join(", "))]));
            }
        }
        Err(e) => cx.canvas.notice = Some(e),
    }
}

fn moved_end(store: &Store, line: Option<Obj>, to_node: Uuid) -> Result<Obj, String> {
    if let Some(onto) = line.filter(|l| archforge_uml::participations::is_drawn_between_both(store, *l)).and_then(|_| shown_at(store, to_node)) {
        return Ok(onto);
    }
    let kind = line.map_or(Relate::Association, |l| moved_kind(store, l));
    end_of_node(kind, store, to_node).ok_or_else(|| match kind {
        Relate::Dependency | Relate::PackageImport | Relate::PackageAccess => joins(kind),
        _ if shown_at(store, to_node).is_some_and(|e| crate::uml_objects::is_object(store, e)) => joins_no_object(),
        _ if shows_package(store, to_node) => tr("A line's end moves onto a classifier, never onto a package"),
        _ => tr("A relationship joins two classes or interfaces"),
    })
}

fn moved_kind(store: &Store, line: Obj) -> Relate {
    match store.class_of(line) {
        Ok(c) if c == archforge_uml::DEPENDENCY => Relate::Dependency,
        Ok(c) if c == archforge_uml::PACKAGE_IMPORT => {
            if archforge_uml::package_relationships::visibility_of(store, line) == Some(archforge_uml::VisibilityKind::Private) {
                Relate::PackageAccess
            } else {
                Relate::PackageImport
            }
        }
        _ => Relate::Association,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndsEdit {
    pub association: Uuid,
    pub role: [String; 2],
    pub multiplicity: [String; 2],
    pub written_role: [String; 2],
    pub written: [String; 2],
    pub refused: [Option<String>; 2],
    pub role_tried: [Option<String>; 2],
    pub modifiers: [EndModifiers; 2],
    pub written_modifiers: [EndModifiers; 2],
    pub modifier_refused: [Option<(&'static str, String)>; 2],
    pub modifiers_open: [bool; 2],
    pub modifiers_last: Option<usize>,
}

impl EndsEdit {
    pub(crate) fn escape_target(&self) -> Option<usize> {
        let pending = |i: usize| self.modifiers_open[i] && self.modifiers[i] != self.written_modifiers[i];
        self.modifiers_last.filter(|i| pending(*i)).or_else(|| (0..2).find(|i| pending(*i)))
    }

    pub(crate) fn unwritten(&self) -> Option<usize> {
        (0..2).find(|i| self.unwritten_text(*i) || self.modifiers[*i] != self.written_modifiers[*i])
    }

    fn unwritten_text(&self, i: usize) -> bool {
        self.role[i] != self.written_role[i] || self.multiplicity[i] != self.written[i]
    }
}

pub(crate) fn unkept(store: &Store, edit: &EndsEdit) -> bool {
    let Some(ends) = store.by_uuid(edit.association).and_then(|a| archforge_uml::figures::member_ends(store, a)) else { return false };
    let parse = archforge_uml::members::parse_multiplicity;
    (0..2).any(|i| {
        let (role, multiplicity) = (&edit.role[i], &edit.multiplicity[i]);
        let reads_same = |now: &str| now == multiplicity || parse(multiplicity).is_ok_and(|typed| parse(now) == Ok(typed));
        (*role != edit.written_role[i] && role.trim() != archforge_core::name_of(store, ends[i]))
            || (*multiplicity != edit.written[i] && !reads_same(&archforge_uml::figures::multiplicity(store, ends[i])))
    })
}

pub(crate) fn finish_ends(cx: &mut Ctx, subject: Option<Uuid>) {
    let Some(edit) = uml_mut(cx.notation_states).and_then(|uml| uml.ends.take_if(|e| Some(e.association) != subject)) else { return };
    let parse = archforge_uml::members::parse_multiplicity;
    for i in 0..2 {
        let mut params = json!({ "association": edit.association.to_string(), "end": i });
        let role = edit.role[i].trim();
        if role != edit.written_role[i] && edit.role_tried[i].as_deref() != Some(role) {
            params["role"] = json!(role);
        }
        let typed = parse(&edit.multiplicity[i]);
        if edit.refused[i].is_none() && typed.is_ok() && typed != parse(&edit.written[i]) {
            params["multiplicity"] = json!(edit.multiplicity[i].trim());
        }
        if params.as_object().is_some_and(|fields| fields.len() > 2)
            && let Err(e) = run_cx(cx, "uml.association.set-end", params)
        {
            cx.panels.notice = Some(archforge_shell_api::panels::refused_on_cx(&cx.cx_ref(), edit.association, e));
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndModifiers {
    pub is_static: bool,
    pub default: String,
    pub derived: bool,
    pub read_only: bool,
    pub ordered: bool,
    pub unique: bool,
    pub subsets: Vec<Uuid>,
    pub redefines: Vec<Uuid>,
}

impl EndModifiers {
    pub(crate) fn of(store: &Store, e: Obj) -> EndModifiers {
        let (derived, read_only, ordered, unique) = archforge_uml::modifiers::flags(store, e);
        let ids = |ts: Vec<Obj>| ts.into_iter().filter_map(|t| store.uuid(t).ok()).collect();
        EndModifiers {
            is_static: store.get(e, archforge_uml::feature::IS_STATIC).ok().and_then(|v| v.as_bool()).unwrap_or(false),
            default: archforge_uml::modifiers::default_text(store, e),
            derived,
            read_only,
            ordered,
            unique,
            subsets: ids(archforge_uml::modifiers::subsets(store, e)),
            redefines: ids(archforge_uml::modifiers::redefines(store, e)),
        }
    }

    pub(crate) fn put_into(&self, params: &mut serde_json::Value) {
        if let Some(fields) = params.as_object_mut() {
            fields.insert("static".into(), json!(self.is_static));
            fields.insert("default".into(), json!(self.default));
            fields.insert("derived".into(), json!(self.derived));
            fields.insert("read_only".into(), json!(self.read_only));
            fields.insert("ordered".into(), json!(self.ordered));
            fields.insert("unique".into(), json!(self.unique));
            fields.insert("subsets".into(), json!(self.subsets.iter().map(Uuid::to_string).collect::<Vec<_>>()));
            fields.insert("redefines".into(), json!(self.redefines.iter().map(Uuid::to_string).collect::<Vec<_>>()));
        }
    }
}

pub fn ends_edit(store: &Store, a: Obj, id: Uuid) -> Option<EndsEdit> {
    let ends = archforge_uml::figures::member_ends(store, a)?;
    let role = ends.map(|e| archforge_core::name_of(store, e));
    let multiplicity = ends.map(|e| archforge_uml::figures::multiplicity(store, e));
    let modifiers = ends.map(|e| EndModifiers::of(store, e));
    Some(EndsEdit {
        association: id,
        written_role: role.clone(),
        written: multiplicity.clone(),
        role,
        multiplicity,
        refused: [None, None],
        role_tried: [None, None],
        written_modifiers: modifiers.clone(),
        modifiers,
        modifier_refused: [None, None],
        modifiers_open: [false, false],
        modifiers_last: None,
    })
}

pub(crate) fn end_refusal(uis: &[&'static dyn NotationUi], store: &Store, end: Obj, m: &EndModifiers) -> Option<(&'static str, String)> {
    let ty = store.get(end, archforge_uml::typed_element::TYPE).ok().and_then(|v| v.as_ref());
    let form = archforge_uml::values::ValueForm::of(store, ty);
    if let Err(e) = archforge_uml::values::parse(store, form, &m.default) {
        return Some(("default", crate::uml_panel::default_refusal(uis, store, &e)));
    }
    let shape = archforge_uml::modifiers::Shape::of(store, end);
    let had = EndModifiers::of(store, end);
    crate::uml_panel::target_refusals(store, &shape, Some(&shape), (&m.subsets, &had.subsets), (&m.redefines, &had.redefines))
}

pub(crate) const MULTIPLICITIES: [&str; 4] = ["0..1", "1", "*", "1..*"];

pub fn multiplicity_problem(e: &archforge_uml::members::MultiplicityError) -> String {
    crate::uml_said::multiplicity_said(e.fault())
}

pub(crate) fn aggregation(store: &Store, end: Obj) -> usize {
    match store.get(end, archforge_uml::property::AGGREGATION) {
        Ok(archforge_mof::Value::Enum(i)) => (i as usize).min(2),
        _ => 0,
    }
}

const AGGREGATIONS: [&str; 3] = ["none", "shared", "composite"];

fn aggregation_words() -> [String; 3] {
    [tr("None"), tr("Shared"), tr("Composite")]
}

pub(crate) fn moves_hint() -> String {
    tr("Drag a line end onto another actor or use case.")
}

pub(crate) fn hint_at(paint: &egui::Painter, p: &Palette, at: Pos2, width: f32, hint: &str) -> f32 {
    let said = ux::galley_rows(paint, hint, types::CAPTION, p.text_muted, Some(width), 3);
    let height = said.size().y;
    paint.galley(at, said, p.text_muted.into());
    at.y + (height + 12.0).max(28.0)
}

pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, subject: &Subject) {
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let (Some(o), Some(id)) = (subject.obj, subject.id) else { return };
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    if archforge_uml::nary::is_nary(store, o) {
        crate::uml_nary::body(cx, ui, p, r, y, subject, o, id);
        return;
    }
    let class = store.class_of(o).ok();
    let name = |c: Option<Obj>| c.map(|c| archforge_core::name_of(store, c)).unwrap_or_default();
    let ends = archforge_uml::figures::ends(store, o);
    let (from, to) = (name(ends.map(|e| e.0)), name(ends.map(|e| e.1)));
    let goals = ends.is_some_and(|(a, b)| [a, b].iter().all(|end| archforge_uml::participations::takes_part(store, *end)));
    let undrawn = ends.is_some_and(|(a, b)| ![a, b].iter().all(|end| store.class_of(*end).is_ok_and(archforge_uml::is_classifier)));
    let association_class = class == Some(archforge_uml::ASSOCIATION_CLASS);
    let dependency = class == Some(archforge_uml::DEPENDENCY);
    let (rename, key) =
        if association_class { ("uml.association-class.rename", "association_class") } else { ("uml.relationship.rename", "relationship") };
    if class != Some(archforge_uml::GENERALIZATION) && class != Some(archforge_uml::INTERFACE_REALIZATION) {
        let field = if dependency { "workspace.properties.dependency.name" } else { "workspace.properties.name" };
        archforge_shell_api::panels::name_field_as_cx(cx, ui, p, pos2(r.left() + PAD, y), width, subject, rename, key, field);
        y += 17.0 + FIELD + 12.0;
    }
    if dependency {
        y = dependency_ends(cx, ui, p, r, y, o);
        y = crate::uml_convert::entry(cx, ui, p, (pos2(r.left() + PAD, y), crate::uml_convert::OPEN_ID), id);
    } else {
        let (first, second) = match class {
            Some(c) if c == archforge_uml::GENERALIZATION => (tr("Specific"), tr("General")),
            Some(c) if c == archforge_uml::INTERFACE_REALIZATION => (tr("Implementing class"), tr("Realized interface")),
            _ => (tr("From"), tr("To")),
        };
        let half = ((width - 8.0) / 2.0).max(0.0);
        for (i, (label, value)) in [(first, from), (second, to)].into_iter().enumerate() {
            let at = pos2(r.left() + PAD + i as f32 * (half + 8.0), y);
            ux::text(&paint, at, &label, types::CAPTION, p.text_secondary, Some(half));
            let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(half, FIELD));
            paint.rect_filled(field, 6.0, p.field);
            ux::text_mid(&paint, field.left() + 8.0, field.center().y, &value, types::SMALL, p.text_secondary, Some((half - 16.0).max(0.0)));
            let id = format!("workspace.properties.relationship.{}", ["from", "to"][i]);
            archforge_shell_api::panels::named_control_cx(cx, ui, &id, "field", field, false, &format!("{label}: {value}"));
        }
        y += 17.0 + FIELD + 8.0;
    }
    let hint = match class {
        Some(c) if c == archforge_uml::INTERFACE_REALIZATION => {
            Some(tr("Drag the class end onto another class, the interface end onto another interface."))
        }
        Some(c) if c == archforge_uml::DEPENDENCY => Some(tr("Drag a line end onto another class or package.")),
        _ if goals => Some(moves_hint()),
        _ => (!undrawn).then(|| tr("Drag a line end onto another class.")),
    };
    if let Some(hint) = hint {
        y = hint_at(&paint, p, pos2(r.left() + PAD, y), width, &hint);
    }
    y = crate::uml_stereotypes::section_for(cx, ui, p, r, y, o);
    if class.is_some_and(archforge_uml::is_association) {
        y = ends_sections(cx, ui, p, r, y, o, id);
    }
    if class == Some(archforge_uml::GENERALIZATION) {
        crate::uml_sets::generalization_section(cx, ui, p, r, y, o, id);
    }
    if association_class {
        use crate::uml_panel::{MemberKind, members_section};
        let y = members_section(cx, ui, p, r, y, o, id, MemberKind::Attribute);
        let mut y = members_section(cx, ui, p, r, y + 4.0, o, id, MemberKind::Operation);
        if cx.session.as_ref().is_some_and(|s| archforge_uml::constraints::is_context(s.doc(), o)) {
            y = crate::uml_constraints::section_of(cx, ui, p, r, y + 4.0, o, id);
        }
        crate::uml_objects::instances_section(cx, ui, p, r, y + 4.0, o);
    }
}

fn dependency_ends(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, mut y: f32, d: Obj) -> f32 {
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let ends = cx.session.as_ref().and_then(|s| {
        let store = s.doc();
        let (client, supplier) = archforge_uml::figures::ends(store, d)?;
        Some([client, supplier].map(|e| (end_kind(store, e), end_parts(store, e))))
    });
    let Some([client, supplier]) = ends else { return y };
    for (key, label, (kind, parts)) in [("client", tr("Client"), client), ("supplier", tr("Supplier"), supplier)] {
        let id = format!("workspace.properties.dependency.{key}");
        let field = archforge_shell_api::panels::path_field_cx(cx, ui, p, pos2(r.left() + PAD, y), width, &id, &label, &kind, &parts);
        y = field.bottom() + 12.0;
    }
    y
}

pub(crate) fn end_kind(store: &Store, end: Obj) -> String {
    if store.class_of(end).ok() == Some(archforge_uml::PACKAGE) {
        return tr("Package");
    }
    crate::uml_classifier::Classifier::of(store, end).map_or_else(|| tr("Element"), |k| k.word())
}

pub(crate) fn end_parts(store: &Store, end: Obj) -> Vec<String> {
    let home = archforge_uml::nesting::home_package(store, end);
    let mut parts = home.map(|p| crate::uml_panel::package_parts(store, p)).unwrap_or_default();
    parts.extend(archforge_uml::nesting::owner_chain(store, end).into_iter().map(|o| archforge_core::name_of(store, o)));
    parts.push(archforge_core::name_of(store, end));
    parts
}

#[allow(clippy::too_many_arguments, reason = "the ends are drawn into the panel for their association")]
fn ends_sections(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, a: Obj, id: Uuid) -> f32 {
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return y };
    let Some(ends) = archforge_uml::figures::member_ends(store, a) else { return y };
    if uml(cx.notation_states).and_then(|uml| uml.ends.as_ref()).is_none_or(|e| e.association != id)
        && let Some(uml) = uml_mut(cx.notation_states)
    {
        uml.ends = ends_edit(store, a, id);
    }
    let classes = ends.map(|e| {
        store.get(e, archforge_uml::typed_element::TYPE).ok().and_then(|v| v.as_ref()).map(|t| archforge_core::name_of(store, t)).unwrap_or_default()
    });
    let navigable = ends.map(|e| archforge_uml::figures::navigable(store, a, e));
    let aggregations = ends.map(|e| aggregation(store, e));
    let roles = ends.map(|e| archforge_core::name_of(store, e));
    let written = ends.map(|e| archforge_uml::figures::multiplicity(store, e));
    let modifiers = ends.map(|e| EndModifiers::of(store, e));
    let Some(mut edit) = uml(cx.notation_states).and_then(|uml| uml.ends.clone()) else { return y };
    for i in 0..2 {
        if edit.written_role[i] != roles[i] {
            edit.role[i] = roles[i].clone();
            edit.written_role[i] = roles[i].clone();
            edit.role_tried[i] = None;
        }
        if edit.written[i] != written[i] {
            edit.multiplicity[i] = written[i].clone();
            edit.written[i] = written[i].clone();
            edit.refused[i] = None;
        }
        if edit.written_modifiers[i] != modifiers[i] {
            edit.modifiers[i] = modifiers[i].clone();
            edit.written_modifiers[i] = modifiers[i].clone();
            edit.modifier_refused[i] = None;
        }
    }
    let words = aggregation_words();
    let unwritten = edit.unwritten();
    for i in 0..2 {
        let title = fmt(&tr("End at {class}"), &[("class", &classes[i])]);
        y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0) - 6.0;
        let half = ((width - 8.0) / 2.0).max(0.0);
        let key = format!("workspace.properties.end.{i}");
        let at = pos2(r.left() + PAD, y);
        let role_out = archforge_shell_api::panels::edit_field_cx(
            cx,
            ui,
            p,
            at,
            half,
            &format!("{key}.role"),
            &tr("Role"),
            &mut edit.role[i],
            archforge_uml::commands::MAX_NAME,
            false,
            true,
        );
        if role_out == FieldOut::Cancel {
            edit.role[i] = edit.written_role[i].clone();
        }
        let role = role_out == FieldOut::Commit;
        let typed = edit.multiplicity[i].clone();
        let refusal = edit.refused[i].clone();
        let per_value = cx.session.as_ref().and_then(|s| crate::uml_qualifiers::per_value_note(s.doc(), ends[1 - i], ends[i]));
        let m_label = if per_value.is_some() { tr("Per qualifier value") } else { tr("Multiplicity") };
        let combo = Combo {
            id: &format!("{key}.multiplicity"),
            label: &m_label,
            name: &format!("{title} · {m_label}"),
            placeholder: "—",
            options: &MULTIPLICITIES,
            current: MULTIPLICITIES.iter().position(|m| *m == edit.written[i]),
            pick: &tr("Pick a multiplicity"),
            pick_name: &format!("{title} · {}", tr("Pick a multiplicity")),
            hint: &tr("Or type a number or range"),
            clear: &tr("Clear"),
            refused: refusal.as_deref(),
            menu: menus::END_MULTIPLICITY.at(i),
            limit: 24,
        };
        let asked = editable_select_cx(cx, ui, p, at + vec2(half + 8.0, 0.0), half, &mut edit.multiplicity[i], &combo);
        if edit.multiplicity[i] != typed {
            edit.refused[i] = None;
        }
        let mut write_multiplicity = false;
        match asked {
            ComboOut::Idle => {}
            ComboOut::Commit => write_multiplicity = true,
            ComboOut::Pick(k) => {
                edit.multiplicity[i] = MULTIPLICITIES.get(k).map(|m| (*m).to_string()).unwrap_or_default();
                write_multiplicity = true;
            }
            ComboOut::Cancel => {
                edit.multiplicity[i] = edit.written[i].clone();
                edit.refused[i] = None;
            }
        }
        if write_multiplicity {
            match archforge_uml::members::parse_multiplicity(&edit.multiplicity[i]) {
                Err(e) => {
                    edit.refused[i] = Some(multiplicity_problem(&e));
                    write_multiplicity = false;
                    if ui.input(|inp| inp.key_pressed(egui::Key::Enter)) {
                        ui.memory_mut(|m| m.request_focus(archforge_shell_api::widgets::egui_id(combo.id)));
                    }
                }
                Ok(bounds) if Ok(bounds) == archforge_uml::members::parse_multiplicity(&edit.written[i]) => {
                    edit.multiplicity[i] = edit.written[i].clone();
                    edit.refused[i] = None;
                    write_multiplicity = false;
                }
                Ok(_) => {}
            }
        }
        y += 17.0 + FIELD + 12.0;
        if let Some(why) = &edit.refused[i] {
            let paint = ui.painter().clone();
            let said = ux::galley_rows(&paint, why, types::CAPTION, p.danger, Some(width), 4);
            let height = said.size().y;
            paint.galley(pos2(r.left() + PAD, y - 2.0), said, p.danger.into());
            y += (height + 26.0).max(42.0);
        } else if let Some(note) = &per_value {
            let paint = ui.painter().clone();
            let said = ux::galley_rows(&paint, note, types::CAPTION, p.text_muted, Some(width), 3);
            let height = said.size().y;
            paint.galley(pos2(r.left() + PAD, y - 4.0), said, p.text_muted.into());
            y += height + 8.0;
        }
        let block = |top: f32, bottom: f32| Rect::from_min_max(pos2(at.x, top), pos2(at.x + width, bottom));
        if unwritten == Some(i) && edit.unwritten_text(i) {
            reveal_cx(cx, ui, ENDS, block(at.y, y));
        }
        let whole = aggregations[1 - i] != 0;
        let mut nav = navigable[i] && !whole;
        if !whole {
            check_cx(cx, ui, p, pos2(r.left() + PAD, y + 6.0), &format!("{key}.navigable"), &tr("Navigable"), &mut nav);
            y += 32.0;
        }
        let mut agg = aggregations[i];
        let field = select_field_cx(
            cx,
            ui,
            p,
            pos2(r.left() + PAD, y),
            width,
            &format!("{key}.aggregation"),
            &tr("Aggregation"),
            &words[agg],
            menus::END_AGGREGATION.at(i),
        );
        y += 17.0 + FIELD + 16.0;
        if cx.panels.menu == Some(menus::END_AGGREGATION.at(i))
            && let Some(k) = menu_cx(cx, ui, p, field, &format!("{key}.aggregation"), &words)
        {
            agg = k;
        }
        edit.modifiers_open[i] |= unwritten == Some(i) && cx.panels.reveal.iter().any(|(field, _)| *field == ENDS);
        let open = edit.modifiers_open[i];
        let more = Rect::from_min_size(pos2(r.left() + PAD, y - 6.0), vec2(width, 24.0));
        ux::icon_in(
            &ui.painter().clone(),
            Rect::from_min_size(more.min + vec2(0.0, 4.0), egui::Vec2::splat(16.0)),
            if open { &crate::ux::icons::CHEVRON_DOWN } else { &crate::ux::icons::CHEVRON_RIGHT },
            p.text_secondary,
        );
        let title = tr("Modifiers");
        let g = ux::text(&ui.painter().clone(), more.min + vec2(22.0, 2.0), &title, types::UI, p.text, Some((width - 22.0).max(0.0)));
        let summary = cx.session.as_ref().map(|s| modifiers_summary(s.doc(), ends[i])).unwrap_or_default();
        if !open {
            let x = g.right() + 10.0;
            ux::text(&ui.painter().clone(), pos2(x, more.top() + 3.0), &summary, types::SMALL, p.text_muted, Some((more.right() - x).max(0.0)));
        }
        let name = if open { title.clone() } else { format!("{title}: {summary}") };
        if control_cx(cx, ui, &format!("{key}.modifiers"), "disclosure", more, true).accessible_name(name).clicked() {
            edit.modifiers_open[i] = !open;
        }
        y += 28.0;
        let (next, asked) = if open { end_modifiers(cx, ui, p, r, y, &mut edit, ends[i], i) } else { (y, Asked::Nothing) };
        y = next;
        if unwritten == Some(i) && open && edit.modifiers[i] != edit.written_modifiers[i] {
            reveal_cx(cx, ui, ENDS, block(more.top(), y));
        }
        y = crate::uml_qualifiers::section_of(cx, ui, p, r, y, id, i, ends[i]);
        y = crate::uml_stereotypes::end_section(cx, ui, p, r, y, ends[i], i);
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.ends = Some(edit.clone());
        }
        match asked {
            Asked::Nothing => {}
            Asked::Cancel => {
                if let Some(e) = uml_mut(cx.notation_states).and_then(|uml| uml.ends.as_mut()) {
                    e.modifiers[i] = e.written_modifiers[i].clone();
                    e.modifier_refused[i] = None;
                }
                return y;
            }
            Asked::Apply => {
                apply_end_modifiers(cx, id, ends[i], i, &roles[i], &written[i], navigable[i] && !whole, aggregations[i]);
                return y;
            }
        }
        if role && let Some(e) = uml_mut(cx.notation_states).and_then(|uml| uml.ends.as_mut()) {
            e.role_tried[i] = Some(edit.role[i].trim().to_string());
        }
        let clash = cx.session.as_ref().and_then(|s| archforge_uml::members::attribute_clash(s.doc(), a, edit.role[i].trim()));
        if role && let Some(attribute) = clash {
            let named = cx.session.as_ref().map(|s| archforge_core::name_of(s.doc(), attribute)).unwrap_or_default();
            cx.panels.notice =
                Some(fmt(&tr("This association class has an attribute named {name}; an end's role takes another name."), &[("name", &named)]));
            return y;
        }
        if role || write_multiplicity || (!whole && nav != navigable[i]) || agg != aggregations[i] {
            let params = json!({
                "association": id.to_string(),
                "end": i,
                "role": if role { edit.role[i].trim() } else { roles[i].as_str() },
                "multiplicity": if write_multiplicity { edit.multiplicity[i].trim() } else { written[i].as_str() },
                "navigable": nav,
                "aggregation": AGGREGATIONS[agg],
            });
            let mut params = params;
            modifiers[i].put_into(&mut params);
            match run_cx(cx, "uml.association.set-end", params) {
                Ok(_) => {
                    cx.panels.notice = None;
                    if let Some(e) = uml_mut(cx.notation_states).and_then(|uml| uml.ends.as_mut()) {
                        if write_multiplicity {
                            e.refused[i] = None;
                        }
                        e.role[i] = e.role[i].trim().to_string();
                    }
                }
                Err(e) if write_multiplicity => {
                    if let Some(ends) = uml_mut(cx.notation_states).and_then(|uml| uml.ends.as_mut()) {
                        ends.refused[i] = Some(e);
                    }
                    if ui.input(|inp| inp.key_pressed(egui::Key::Enter)) {
                        ui.memory_mut(|m| m.request_focus(archforge_shell_api::widgets::egui_id(&format!("{key}.multiplicity"))));
                    }
                }
                Err(e) => cx.panels.notice = Some(e),
            }
            return y;
        }
    }
    y
}

fn modifiers_summary(store: &Store, end: Obj) -> String {
    let mut parts = Vec::new();
    if store.get(end, archforge_uml::feature::IS_STATIC).ok().and_then(|v| v.as_bool()).unwrap_or(false) {
        parts.push(tr("Static"));
    }
    if archforge_uml::modifiers::is_derived(store, end) {
        parts.push(tr("Derived"));
    }
    let said = archforge_uml::modifiers::suffix(store, end);
    if !said.trim().is_empty() {
        parts.push(said.trim().to_string());
    }
    if parts.is_empty() { tr("None") } else { parts.join(" · ") }
}

enum Asked {
    Nothing,
    Cancel,
    Apply,
}

#[allow(clippy::too_many_arguments, reason = "the block is drawn into the end's section of the panel")]
fn end_modifiers(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, edit: &mut EndsEdit, end: Obj, i: usize) -> (f32, Asked) {
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let half = ((width - 8.0) / 2.0).max(0.0);
    let left = r.left() + PAD;
    let right = left + half + 8.0;
    let key = format!("workspace.properties.end.{i}");
    let own = cx.registry.drawn();
    let before = edit.modifiers[i].clone();
    let refused = edit.modifier_refused[i].clone();
    let under = |paint: &egui::Painter, y: f32, fields: &[&str]| -> f32 {
        match &refused {
            Some((field, why)) if fields.contains(field) => {
                let said = ux::galley_rows(paint, why, types::CAPTION, p.danger, Some(width), 4);
                let height = said.size().y;
                paint.galley(pos2(left, y - 4.0), said, p.danger.into());
                y + height + 6.0
            }
            _ => y,
        }
    };
    let Some((end_id, role)) = cx.session.as_ref().and_then(|s| Some((s.doc().uuid(end).ok()?, archforge_core::name_of(s.doc(), end)))) else {
        return (y, Asked::Nothing);
    };
    let targets = crate::uml_panel::take_targets(
        cx,
        &format!("end|{end_id}"),
        |store| Some(archforge_uml::modifiers::Shape::of(store, end)),
        |store| store.get(end, archforge_uml::typed_element::TYPE).ok().and_then(|v| v.as_ref()),
    );
    let m = &mut edit.modifiers[i];
    let limit = archforge_uml::values::MAX_TEXT;
    let default_id = format!("{key}.default");
    let mut enter = false;
    let default = match &targets.literals {
        Some(_) => {
            let shown = if m.default.trim().is_empty() { tr("None") } else { m.default.clone() };
            Some(select_field_cx(cx, ui, p, pos2(left, y), width, &default_id, &tr("Default value"), &shown, menus::END_DEFAULT.at(i)))
        }
        None => {
            enter = text_field_cx(cx, ui, p, pos2(left, y), width, &default_id, &tr("Default value"), &mut m.default, limit, false, false);
            None
        }
    };
    y += 17.0 + FIELD + 10.0;
    y = under(&paint, y, &["default"]);
    let flags = [
        ("static", tr("Static"), &mut m.is_static),
        ("derived", tr("Derived"), &mut m.derived),
        ("read-only", tr("Read only"), &mut m.read_only),
        ("ordered", tr("Ordered"), &mut m.ordered),
        ("unique", tr("Unique"), &mut m.unique),
    ];
    y = crate::uml_panel::property_flags(cx, ui, p, pos2(left, y), width, &key, flags) + 6.0;
    let shown = |ids: &[Uuid]| match cx.session.as_ref() {
        Some(s) if !ids.is_empty() => {
            ids.iter().filter_map(|u| s.doc().by_uuid(*u)).map(|o| archforge_core::name_of(s.doc(), o)).collect::<Vec<_>>().join(", ")
        }
        _ => tr("None"),
    };
    let (subsets_shown, redefines_shown) = (shown(&m.subsets), shown(&m.redefines));
    let subsets =
        select_field_cx(cx, ui, p, pos2(left, y), half, &format!("{key}.subsets"), &tr("Subsets"), &subsets_shown, menus::END_SUBSETS.at(i));
    let redefines =
        select_field_cx(cx, ui, p, pos2(right, y), half, &format!("{key}.redefines"), &tr("Redefines"), &redefines_shown, menus::END_REDEFINES.at(i));
    y += 17.0 + FIELD + 6.0;
    let mut said = 0.0_f32;
    let offered = crate::uml_panel::offered_subsets(&targets, &role);
    for (empty, x, text) in [
        (offered.is_empty(), left, tr("No property to subset")),
        (targets.redefines.is_empty() && targets.leaf.is_empty(), right, tr("No property to redefine")),
    ] {
        if empty {
            let g = ux::galley_rows(&paint, &text, types::CAPTION, p.text_muted, Some(half), 2);
            said = said.max(g.size().y);
            paint.galley(pos2(x, y), g, p.text_muted.into());
        }
    }
    if said > 0.0 {
        y += said + 6.0;
    }
    y = under(&paint, y + 4.0, &["subsets", "redefines"]);
    let cancel = archforge_shell_api::panels::icon_button_cx(
        cx,
        ui,
        p,
        pos2(left + width - 2.0 * FIELD - 8.0, y),
        &format!("{key}.cancel"),
        &crate::ux::icons::CLOSE,
        p.text_secondary,
        None,
        "Cancel",
    );
    let apply = archforge_shell_api::panels::icon_button_cx(
        cx,
        ui,
        p,
        pos2(left + width - FIELD, y),
        &format!("{key}.apply"),
        &crate::ux::icons::TICK,
        p.on_accent,
        Some(p.accent_fill),
        "Apply",
    );
    y += FIELD + 16.0;
    match cx.panels.menu {
        Some(open) if open == menus::END_DEFAULT.at(i) => {
            if let (Some(field), Some(names)) = (default, targets.literals.as_ref())
                && let Some(pick) = crate::uml_panel::literal_menu(cx, ui, p, field, &default_id, names)
            {
                m.default = pick;
            }
        }
        Some(open) if open == menus::END_SUBSETS.at(i) => {
            if let Some(pick) = crate::uml_panel::target_menu(cx, ui, p, subsets, &format!("{key}.subsets"), &offered) {
                m.subsets = pick;
            }
        }
        Some(open) if open == menus::END_REDEFINES.at(i) => {
            match crate::uml_panel::redefines_menu(cx, ui, p, redefines, &format!("{key}.redefines"), &targets) {
                Some(Ok(pick)) => {
                    m.redefines = pick;
                    if edit.modifier_refused[i].as_ref().is_some_and(|(field, _)| *field == "redefines") {
                        edit.modifier_refused[i] = None;
                    }
                }
                Some(Err(why)) => edit.modifier_refused[i] = Some(("redefines", why)),
                None => {}
            }
        }
        _ => {}
    }
    drop(offered);
    crate::uml_panel::keep_targets(cx, targets);
    if edit.modifiers[i] != before {
        edit.modifiers_last = Some(i);
    }
    let edited = edit.modifiers[i] != edit.written_modifiers[i];
    let held = archforge_shell_api::panels::keys_at_start(ui).is_some();
    let escape = edited && (held || edit.escape_target() == Some(i)) && archforge_shell_api::panels::escape_gives_up(cx, ui, own);
    let asked = if cancel || escape {
        Asked::Cancel
    } else if apply || enter {
        Asked::Apply
    } else {
        Asked::Nothing
    };
    (y, asked)
}

#[allow(clippy::too_many_arguments, reason = "the end's other fields go as the model has them")]
fn apply_end_modifiers(cx: &mut Ctx, id: Uuid, end: Obj, i: usize, role: &str, multiplicity: &str, navigable: bool, aggregation: usize) {
    let Some(m) = uml(cx.notation_states).and_then(|uml| uml.ends.as_ref()).filter(|e| e.association == id).map(|e| e.modifiers[i].clone()) else {
        return;
    };
    if let Some(why) = cx.session.as_ref().and_then(|s| end_refusal(cx.notation_uis, s.doc(), end, &m)) {
        if let Some(e) = uml_mut(cx.notation_states).and_then(|uml| uml.ends.as_mut()) {
            e.modifier_refused[i] = Some(why);
        }
        return;
    }
    let mut params = json!({
        "association": id.to_string(),
        "end": i,
        "role": role,
        "multiplicity": multiplicity,
        "navigable": navigable,
        "aggregation": AGGREGATIONS[aggregation.min(AGGREGATIONS.len() - 1)],
    });
    m.put_into(&mut params);
    match run_cx(cx, "uml.association.set-end", params) {
        Ok(_) => {
            cx.panels.notice = None;
            if let Some(e) = uml_mut(cx.notation_states).and_then(|uml| uml.ends.as_mut()) {
                e.modifier_refused[i] = None;
                e.modifiers_open[i] = false;
            }
        }
        Err(e) => cx.panels.notice = Some(e),
    }
}

pub(crate) fn line_with_card_extras(
    paint: &egui::Painter,
    d: &Drawing<'_>,
    line: &LineDrawn<'_>,
    registry: &mut widgets::Registry,
    ui: &egui::Ui,
) -> Option<Rect> {
    let id = d.store.uuid(line.line).ok();
    if let Some(tied) = tie(paint, d, line.element, line.points, line.selected)
        && let Some(id) = id
    {
        widgets::record_visible(ui, registry, &format!("workspace.canvas.edge.{id}.tie"), "edge", tied);
    }
    let named = bare_name(paint, d, line.element, line.points);
    if let Some(named) = named
        && let Some(id) = id
    {
        widgets::record_visible(ui, registry, &format!("workspace.canvas.edge.{id}.name"), "label", named);
    }
    named
}

fn tie(paint: &egui::Painter, d: &Drawing<'_>, element: Obj, points: &[Pos2], selected: bool) -> Option<Rect> {
    let (p, z) = (d.p, d.view.zoom);
    let rect = d.node_rect(card_here(d, element)?);
    let middle = along(points, 0.5);
    let from = exit_point(rect, middle);
    if !from.is_finite() || !middle.is_finite() || rect.contains(middle) {
        return None;
    }
    let stroke = Stroke::new((1.2 * z).clamp(1.0, 2.5), if selected { p.accent } else { p.text_muted });
    paint.extend(egui::Shape::dashed_line(&[from, middle], stroke, 5.0 * z.max(0.5), 4.0 * z.max(0.5)));
    Some(Rect::from_two_pos(from, middle))
}

fn card_here(d: &Drawing<'_>, element: Obj) -> Option<Obj> {
    let store = d.store;
    if !archforge_uml::figures::is_line_with_card(store, element) {
        return None;
    }
    store
        .referrers(element)
        .into_iter()
        .find(|(n, prop)| *prop == archforge_diagram::node::ELEMENT && archforge_diagram::diagram_of(store, *n) == Some(d.diagram))
        .map(|(n, _)| n)
}

fn bare_name(paint: &egui::Painter, d: &Drawing<'_>, element: Obj, points: &[Pos2]) -> Option<Rect> {
    let (p, store, z) = (d.p, d.store, d.view.zoom);
    if store.class_of(element).ok() != Some(archforge_uml::ASSOCIATION_CLASS) || card_here(d, element).is_some() {
        return None;
    }
    let name = archforge_core::name_of(store, element);
    if name.is_empty() {
        return None;
    }
    let g = ux::galley(paint, &name, types::SMALL.scaled(z), p.text_secondary, None);
    let upright = {
        let v = along(points, 0.51) - along(points, 0.49);
        v.y.abs() > v.x.abs()
    };
    let offset = if upright { vec2(8.0 * z, -g.size().y / 2.0) } else { vec2(-g.size().x / 2.0, -g.size().y - 6.0 * z) };
    let at = along(points, 0.5) + offset;
    let rect = Rect::from_min_size(at, g.size());
    paint.galley(at, g, p.text_secondary.into());
    Some(rect)
}

#[cfg(feature = "snapshot")]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    Relate::ALL.iter().flat_map(|k| std::iter::once(k.word()).chain(k.hint())).chain([
        "Add association",
        "Add generalization",
        "Add dependency",
        "Add interface realization",
        "Add association class",
        "Add package import",
        "Add package access",
        "Add package merge",
        "An association class joins only classes",
        "An association class does not join itself",
        "Nothing specializes an association class",
        "This association class has an attribute named {name}; an end's role takes another name.",
    ])
}
