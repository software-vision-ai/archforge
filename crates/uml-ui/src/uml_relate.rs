//! Relating classes on a UML structure diagram: the Relationship tool draws the kind
//! its chevron's menu chose (Association, Directed association, Aggregation, Composition,
//! Generalization or Dependency, and after a separator Interface realization and Association
//! class) from class to class,
//! from the whole to the part, from the specific class to the general one, from the client to the
//! supplier, from the implementing class to its interface; dropped on empty canvas it makes a new
//! class there, or for a realization a new interface, named in place. A realization starts only at
//! a class and ends only at an interface it does not realize yet; an association of any kind
//! neither starts nor ends at an enumeration, a data type or a primitive type; anything else is
//! said at the canvas's top and draws nothing. A generalization dragged out of an enumeration onto
//! empty canvas makes an enumeration, out of a data type a data type, and out of a primitive type a
//! primitive type, the only kind each specializes. A selected
//! line's ends drag onto another class to reconnect it, a dependency's onto a package as well.
//! Properties shows an association's name and both its ends (role, multiplicity, navigable,
//! aggregation), a dependency's name and its client and supplier, each with its kind and true
//! owning path (R1), a generalization's classes, a realization's implementing class and interface.
//!
//! A package import, «import», and a package access, «access», the menu's last group, are drawn
//! from the importing package to the imported one, public or private as chosen, as one undo step,
//! the import selected, an import that joins the two already reused as a dependency is, and several
//! offered in the same chooser, each row saying Package import or Package access. Their ends
//! are packages alone: a classifier is refused in words, and empty canvas makes no package, so a
//! drop there asks for an existing one with nothing changed. A selected import's end drags onto
//! another package, the import keeping its id; a classifier there is refused in words, and empty
//! canvas changes nothing.
//!
//! A package merge, «merge», closes that group (AR-633): drawn from the receiving package to the
//! merged one through `uml.package-merge.add`, its ends packages alone as an import's are, reused
//! and offered in the chooser as an import is, each row saying Package merge. A merge rule it
//! breaks never refuses it (owner, 2026-12-03): it is drawn, selected and its findings listed; only
//! a cycle of merges, a package merging one that holds it or one it holds, or a check that reaches
//! its limits refuses it, said at the canvas's top with nothing changed.
//!
//! An association class (AR-125) is drawn between two classes as an association is: its line and
//! its card above the line's middle come as one element and one undo step, the card's name open
//! for typing; dropped on empty canvas it makes a new class there, named in place. Its ends are
//! classes only, and a drop on anything else is said at the canvas's top. Its Properties are an
//! association's, its name, classes and ends, then its attributes and operations as a class's.

use archforge_diagram::figure::EndMark;
use archforge_mof::{Obj, Store, Uuid};
use egui::{Pos2, Rect, Stroke, StrokeKind, pos2, vec2};
use serde_json::json;

use crate::uml_state::menus;
use crate::uml_state::{uml, uml_mut};
use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::canvas::{Drawing, along, exit_point};
use archforge_shell_api::cx::{Ctx, CtxRef};
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::kinds::{KindTool, LineDrawn};
use archforge_shell_api::notation_ui::{NotationUi, Subject};
use archforge_shell_api::panels::{
    Combo, ComboOut, FIELD, FieldOut, PAD, check_cx, control_cx, editable_select_cx, menu_cx, run_cx, section_cx, select_field_cx, text_field_cx,
};
use archforge_shell_api::relationship_reuse::{Candidate, Chooser, End};
use archforge_shell_api::widgets;

/// The Relationship tool's automation key, and its chevron's, which opens the menu of its kinds.
pub(crate) const TOOL: &str = "relationship";
pub(crate) const KINDS: &str = "relationship-kinds";

/// What the Relationship tool draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Relate {
    #[default]
    Association,
    Directed,
    Aggregation,
    Composition,
    Generalization,
    Dependency,
    /// An interface realization, from the implementing class to its interface.
    Realization,
    /// An association class: a line between two classes with a card of its own (AR-125).
    AssociationClass,
    /// A template binding, from the bound class to its template (AR-131): released on the
    /// template, it opens its draft in Properties instead of drawing at once.
    TemplateBinding,
    /// An n-ary association (AR-128): drawn by clicking each class in turn, not by dragging; the
    /// gesture is `crate::uml_nary`'s.
    NAry,
    /// A public package import, «import», from the importing package to the imported one: drawn
    /// between two packages alone.
    PackageImport,
    /// A private package import, a package access, «access», as a package import is drawn.
    PackageAccess,
    /// A package merge, «merge», from the receiving package to the merged one (AR-633): drawn
    /// between two packages alone, as an import is.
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

    /// Its name in the menu, in the catalogue.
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

    /// What it draws and which way, where its word alone does not say: the tool's tooltip and the
    /// accessible name of the tool and of its menu row.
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

    /// Whether a separator sets it apart above it in the menu: realizing is neither relating nor
    /// specializing; the association class follows the realization in that group; an n-ary
    /// association, drawn class by class, and a template binding share the group after it (design
    /// A2), the n-ary association first; a package import and a package access, which join packages
    /// alone, close the menu in a group of their own, a package merge after them.
    fn after_separator(self) -> bool {
        matches!(self, Relate::Realization | Relate::NAry | Relate::PackageImport)
    }

    /// Whether its line carries the relationship's name at its middle: a generalization and a
    /// realization have none, and an association class's name is on its card.
    fn named(self) -> bool {
        !matches!(self, Relate::Generalization | Relate::Realization | Relate::AssociationClass | Relate::TemplateBinding | Relate::NAry)
    }

    /// Whether its add command takes the placement too, the diagram and the two nodes, and draws
    /// the line itself, reusing the relationship that joins the two ends already and saying how in
    /// its outcome (AR-700): a dependency, a package import, a package access and a package merge.
    fn placed(self) -> bool {
        matches!(self, Relate::Dependency | Relate::PackageImport | Relate::PackageAccess | Relate::PackageMerge)
    }

    /// Whether it draws a package import, public or private, whose ends are packages alone.
    fn imports(self) -> bool {
        matches!(self, Relate::PackageImport | Relate::PackageAccess)
    }

    /// Whether its ends are packages alone, a classifier refused in words and empty canvas making
    /// none: an import, public or private, and a merge, each added on the revision the canvas shows.
    fn packages(self) -> bool {
        self.imports() || self == Relate::PackageMerge
    }

    /// How the model matches a placed kind drawn again ([`Relate::placed`]), and the names its
    /// candidates give their two ends: a dependency's client and supplier; an import's importing
    /// and imported package, public and private alike; a merge's receiving and merged package.
    fn matched(self) -> (archforge_uml::matches::Kind, [&'static str; 2]) {
        match self {
            Relate::PackageImport | Relate::PackageAccess => (archforge_uml::matches::Kind::PackageImport, ["importing_package", "imported_package"]),
            Relate::PackageMerge => (archforge_uml::matches::Kind::PackageMerge, ["receiving_package", "merged_package"]),
            _ => (archforge_uml::matches::Kind::Dependency, ["client", "supplier"]),
        }
    }

    /// The keyword its sample in the menu carries over its line, as the canvas's line does.
    fn keyword(self) -> Option<String> {
        match self {
            Relate::TemplateBinding => Some(tr("«bind»")),
            Relate::PackageImport => Some(tr("«import»")),
            Relate::PackageAccess => Some(tr("«access»")),
            Relate::PackageMerge => Some(tr("«merge»")),
            _ => None,
        }
    }

    /// Whether it draws an association, of any kind.
    fn associates(self) -> bool {
        matches!(self, Relate::Association | Relate::Directed | Relate::Aggregation | Relate::Composition)
    }

    /// Its automation key.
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

    /// The marks at the line's start and end, and whether it is dashed, as the canvas draws it.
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

    /// The command that draws it, its parameters for the two classes, and its undo step's name. An
    /// association class's is drawn with its name by [`connect_class`] instead, and an n-ary
    /// association never between two classes (`crate::uml_nary` draws it).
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

/// The parameters of `uml.package-import.add` for the importing package `from` and the imported
/// package `to`, with the import's `visibility` said, never left to a default.
fn import(from: String, to: String, visibility: &str) -> serde_json::Value {
    json!({ "importing_package": from, "imported_package": to, "visibility": visibility })
}

/// A short line with the kind's marks between `a` and `b`, over `fill`.
pub(crate) fn sample(paint: &egui::Painter, a: Pos2, b: Pos2, kind: Relate, ink: ux::Colour, fill: ux::Colour) {
    let ([start, end], dashed) = kind.look();
    let stroke = Stroke::new(1.2, ink);
    let z = 0.7;
    // The line stops short of a triangle or a diamond, as on the canvas.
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
    // An association class's card, small, above the line's middle, tied to it by a short dash.
    if kind == Relate::AssociationClass {
        let middle = a + (b - a) / 2.0;
        let card = Rect::from_center_size(middle - vec2(0.0, 9.0), vec2(11.0, 7.0));
        paint.rect_filled(card, 1.0, fill);
        paint.rect_stroke(card, 1.0, stroke, StrokeKind::Inside);
        paint.extend(egui::Shape::dashed_line(&[pos2(middle.x, card.bottom()), middle], Stroke::new(1.0, ink), 1.5, 1.5));
    }
    // A template binding's or an import's keyword over its line, small, as its label sits over the
    // canvas's line.
    if let Some(keyword) = kind.keyword() {
        let g = ux::galley(paint, &keyword, types::TINY, ink, None);
        let middle = a + (b - a) / 2.0;
        paint.galley(pos2(middle.x - g.size().x / 2.0, middle.y - g.size().y - 1.0), g, ink.into());
    }
    // An n-ary association (AR-128): a small hollow diamond at the line's middle with a short leg
    // down from it, the third end.
    if kind == Relate::NAry {
        let middle = a + (b - a) / 2.0;
        let (w, h) = (6.0, 4.0);
        let diamond = vec![middle - vec2(w, 0.0), middle - vec2(0.0, h), middle + vec2(w, 0.0), middle + vec2(0.0, h)];
        paint.add(egui::Shape::convex_polygon(diamond, fill, stroke));
        paint.line_segment([middle + vec2(0.0, h), middle + vec2(0.0, h + 6.0)], stroke);
    }
}

/// The Relationship tool's face: the kind it draws, across its double-width button.
pub(crate) fn tool_face(cx: &CtxRef, paint: &egui::Painter, p: &Palette, b: Rect, ink: ux::Colour, active: bool) {
    let fill = if active { p.accent_tint } else { p.surface };
    sample(
        paint,
        b.center() - vec2(24.0, 0.0),
        b.center() + vec2(24.0, 0.0),
        uml(cx.notation_states).map(|uml| uml.relation).unwrap_or_default(),
        ink,
        fill,
    );
}

/// The height of the separator between the menu's groups of kinds: a hairline with room above and
/// below it.
const SEPARATOR: f32 = 13.0;

/// The menu's heading above its rows, the margin under them, and the gap kept to the canvas's edges.
const HEADING: f32 = 40.0;
const FOOT: f32 = 12.0;
const EDGE: f32 = 8.0;

/// A row of the menu, by what a pick arms.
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

    /// Its text, and its name for assistive technology, which says a kind's direction.
    fn words(self) -> [String; 2] {
        match self {
            Pick::Kind(kind) => [tr(kind.word()), tr(kind.hint().unwrap_or(kind.word()))],
            Pick::Tool(tool) => [tr(tool.hint), tr(tool.hint)],
        }
    }
}

/// The menu above the Relationship tool's chevron: its kinds in their groups, then the tools `also`
/// in one of their own. The tool of `also` that is armed is ticked, or else the current kind.
pub(crate) fn popover(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, anchor: Rect, also: &'static [KindTool]) {
    let paint = ui.painter().clone();
    let rows: Vec<Pick> = Relate::ALL.into_iter().map(Pick::Kind).chain(also.iter().map(Pick::Tool)).collect();
    let starts_group = |i: usize| match rows.get(i) {
        Some(Pick::Kind(kind)) => kind.after_separator(),
        Some(Pick::Tool(_)) => i == Relate::ALL.len(),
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
    let chosen = uml(cx.notation_states).map(|uml| uml.relation).unwrap_or_default();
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
        let on = current == Some(i);
        if on {
            paint.rect_filled(row, 6.0, p.accent_tint);
        } else if resp.hovered() {
            paint.rect_filled(row, 6.0, p.page);
        }
        let (ink, fill) = if on { (p.accent, p.accent_tint) } else { (p.text_secondary, p.surface) };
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
            if on { p.accent } else { p.text },
            Some(row.width() - 70.0 - 32.0),
        );
        if on {
            ux::icon_mid(&paint, row.right_center() - vec2(16.0, 0.0), &icons::TICK, p.accent);
        }
        if resp.clicked() {
            cx.canvas.tool = match item {
                Pick::Kind(kind) => {
                    if let Some(uml) = uml_mut(cx.notation_states) {
                        uml.relation = *kind;
                    }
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

/// The element a node shows where a line of `kind` may end at it: a classifier (a class, an
/// interface, an enumeration, a data type or a primitive type) for every kind but an import or a
/// merge, and a package for a dependency and for an import, public or private, and a merge, whose
/// ends are packages alone. Any other kind's end at a package, and an import's or a merge's at a
/// classifier, is refused in words ([`joins`]).
pub(crate) fn end_of_node(kind: Relate, store: &Store, node: Uuid) -> Option<Obj> {
    let n = store.by_uuid(node)?;
    let e = store.get(n, archforge_diagram::node::ELEMENT).ok()?.as_ref()?;
    ends_at(kind, store, e).then_some(e)
}

/// Whether a line of `kind` may end at `element`: a classifier for every kind but an import or a
/// merge, a package for a dependency, an import and a merge alone.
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

/// Whether node `node` shows a package.
fn shows_package(store: &Store, node: Uuid) -> bool {
    shown_at(store, node).is_some_and(|e| is_package(store, e))
}

/// Whether `element` is a package.
fn is_package(store: &Store, element: Obj) -> bool {
    store.class_of(element).ok() == Some(archforge_uml::PACKAGE)
}

/// What a line of `kind` joins, in the user's words: said when an end is refused at a package,
/// which only a dependency, an import and a merge join, at what no dependency joins, or at a
/// classifier, which no import or merge joins.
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

/// Why a line of `kind` has no end at one of `nodes`, in the user's words.
fn no_end(kind: Relate, store: &Store, nodes: &[Uuid]) -> String {
    if nodes.iter().any(|n| shown_at(store, *n).is_some_and(|e| crate::uml_objects::is_object(store, e))) {
        joins_no_object()
    } else if kind == Relate::Dependency || nodes.iter().any(|n| shows_package(store, *n)) {
        joins(kind)
    } else {
        tr("A relationship joins two classes or interfaces")
    }
}

/// Why a realization from `implementing` to `contract` is refused, in the user's language, when it
/// is: neither may be missing (a node of something else than a classifier), only a class
/// implements, only an interface is realized, and a class realizes an interface once. `except` is
/// the realization being reconnected.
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

/// Why a generalization from `specific` to `general` is refused, in the user's words, when it is:
/// the model's rules (`generalization_problem`) said as a refusal of the engine is, a final general
/// classifier by its name (AR-137), a typed refusal by the notations of `uis`. `except` is the
/// generalization being reconnected.
fn generalization_refusal(uis: &[&'static dyn NotationUi], store: &Store, specific: Obj, general: Obj, except: Option<Obj>) -> Option<String> {
    let problem = archforge_uml::relations::generalization_problem(store, specific, general, except)?;
    let reason = problem.reason(store, specific, general);
    Some(archforge_shell_api::panels::said(uis, &reason).unwrap_or_else(|| problem.why(store, specific, general)))
}

/// Whether `element` is a class: a plain class or an association class, which is one too.
fn is_class(store: &Store, element: Obj) -> bool {
    store.class_of(element).is_ok_and(|c| c == archforge_uml::CLASS || c == archforge_uml::ASSOCIATION_CLASS)
}

fn joins_no_object() -> String {
    tr("A relationship joins classes; the Link tool joins objects")
}

/// Why `kind` starts no line at `element`, when it does not: none starts at an object; only a
/// dependency, an import and a merge start at a package, an import and a merge only there, a
/// realization only at a class (an association class is one), no association at an enumeration, a
/// data type or a primitive type, and an association class only at a class.
fn kind_start_problem(kind: Relate, store: &Store, element: Obj) -> Option<String> {
    if crate::uml_objects::is_object(store, element) {
        return Some(joins_no_object());
    }
    // An n-ary association is drawn by clicks, never dragged from a class (AR-128).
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

/// Why an association class of `kind` has no end at `element`, when it has none, in the user's
/// words: its ends are classes only (`association_class_end_problem`).
fn class_end_refusal(kind: Relate, store: &Store, element: Obj) -> Option<String> {
    (kind == Relate::AssociationClass && archforge_uml::relations::association_class_end_problem(store, element, None).is_some())
        .then(|| tr("An association class joins only classes"))
}

/// Why an association of `kind` has no end at `element`, when it has none, in the user's words for
/// what it is: a data type joins no association, an enumeration is one, and a primitive type joins
/// none either.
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

/// Why the chosen kind starts no line at `element`, when it does not.
pub(crate) fn start_problem(cx: &CtxRef, store: &Store, element: Obj) -> Option<String> {
    kind_start_problem(uml(cx.notation_states).map(|uml| uml.relation).unwrap_or_default(), store, element)
}

/// The Relationship tool's tooltip and accessible name when the kind it draws needs its direction
/// said: none takes the tool's own.
pub(crate) fn tool_hint(cx: &CtxRef) -> Option<String> {
    uml(cx.notation_states).and_then(|uml| uml.relation.hint()).map(tr)
}

/// Draws the chosen kind between the elements of two nodes, classifiers, or for a dependency each a
/// classifier or a package, its line on diagram `d` with its name at the middle, as one undo step;
/// selects it. A refusal is said at the canvas's top, in the user's words where the shell knows the
/// rule (a realization's, a generalization's, an association's at an enumeration, a data type or a
/// primitive type, any kind but a dependency's at a package). A dependency drawn again reuses the
/// one that joins the two already (AR-699): the diagram showing it, it is selected with nothing
/// changed and no undo step; else its line alone is added (AR-706), as [`reused`] says; several are
/// refused rather than added to. A package import or access, drawn between two packages alone, is
/// added public or private as its kind says, and reused likewise, an import reused keeping its own
/// visibility. A package merge is drawn and reused as an import is, a merge rule it breaks never
/// refusing it; a cycle of merges, a package merging one that holds it or one it holds, or a check
/// that reaches its limits is said in the user's words, nothing changed.
pub fn connect(cx: &mut Ctx, d: Obj, from_node: Uuid, to_node: Uuid) {
    cx.canvas.notice = None;
    let kind = uml(cx.notation_states).map(|uml| uml.relation).unwrap_or_default();
    // An n-ary association is drawn by clicks, never dragged (AR-128).
    if kind == Relate::NAry {
        cx.canvas.notice = Some(tr("An n-ary association is drawn by clicking each class in turn"));
        return;
    }
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    // A realization refused draws nothing, and says why in the user's words.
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
    // An association to or from an enumeration, a data type or a primitive type draws nothing either, nor a generalization the
    // classifier rules refuse.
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
    // A template binding writes nothing yet: its draft opens in Properties for the arguments (C3).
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
        let element = r.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
        let e = b.execute(
            "diagram.connect",
            &json!({ "diagram": diagram.to_string(), "element": element, "source": from_node.to_string(), "target": to_node.to_string() }),
        )?;
        if kind.named() {
            let edge = e.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
            b.execute("diagram.label", &json!({ "edge": edge, "kind": "name", "at": "middle" }))?;
        }
        Ok(())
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

/// Puts on `params`, the add command's of the placed `kind` ([`Relate::placed`]), each of `ids`
/// under its key, and for an import or a merge the revision `session` shows, the only one it is
/// added on.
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

/// What the canvas does with the result `out` of a placed kind's add command ([`Relate::placed`])
/// drawn on the diagram `at` holds between its two nodes, which selected the relationship itself, so
/// Properties shows it: `created`, a new one with its line, and `appearanceAdded`, its line alone
/// added, each one undo step; `selected`, the one the diagram shows, with nothing changed and no
/// undo step. With several joining the two ends (`choiceRequired`), as a document of an earlier
/// version or one edited by hand may hold, none is added to, and the canvas lists those of `kind`
/// to choose one (402-J2).
fn reused(cx: &mut Ctx, kind: Relate, out: Option<&serde_json::Value>, at: (Uuid, Uuid, Uuid)) {
    let Some(out) = out.filter(|o| o.get("outcome").and_then(|v| v.as_str()) == Some("choiceRequired")) else { return };
    let candidates = out.get("candidates").and_then(|v| v.as_array()).map(Vec::as_slice).unwrap_or_default();
    let restore = cx.session.as_ref().map(|s| s.view().selection.iter().filter_map(|o| s.doc().uuid(*o).ok()).collect()).unwrap_or_default();
    choose_among(cx, kind, candidates, at, restore, None);
}

/// Opens the canvas's chooser among the relationships of `kind` `candidates`, as its add command
/// gives them, over the diagram and nodes `at` holds, closing to the selection `restore`, with
/// `reason` said above them when the list was refreshed: dependencies, imports, public and private
/// together, or merges.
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

/// The rows of the chooser among the relationships of `kind` `candidates`, as its add command gives
/// them, in their order: each unnamed one's id cut to what tells it apart from the other unnamed
/// ones among them ([`unnamed`]).
pub(crate) fn rows(store: &Store, kind: Relate, candidates: &[serde_json::Value]) -> Vec<Candidate> {
    let unnamed: Vec<Uuid> = candidates
        .iter()
        .filter(|c| c.get("name").and_then(|n| n.as_str()) == Some(""))
        .filter_map(|c| Uuid::parse(c.get("id")?.as_str()?))
        .collect();
    candidates.iter().filter_map(|c| candidate(store, kind, c, &unnamed)).collect()
}

/// A relationship of `kind` its add command gives as a candidate, as the chooser's row shows it:
/// its name, or, with none, its kind with the end of its id, which tells it apart from the unnamed
/// ones `among` ([`unnamed`]); its two
/// ends by their owning paths, a dependency's client and supplier, an import's importing and
/// imported package, a merge's receiving and merged package. A dependency has no detail; an
/// import's is its visibility in its tool's words, Package access for a private one and Package
/// import for any other, as its keyword says; a merge's is Package merge.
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
    // Whether the diagram shows it the chooser reads from the diagram itself, as it draws.
    Some(Candidate { id, name, ends, detail, shown: false })
}

/// An import's line of detail in the chooser: Package access for a private one, `private`, and
/// Package import for any other, as its keyword says.
fn visibility(private: bool) -> Vec<String> {
    vec![if private { tr("Package access") } else { tr("Package import") }]
}

/// The lines of detail of the relationship `id` in the chooser among those of the kind keyed
/// `kind`, as `store` has them now: an import's visibility ([`visibility`]); none for a dependency,
/// which has no detail, or for one no longer in the model.
pub(crate) fn detail_now(store: &Store, kind: &'static str, id: Uuid) -> Option<Vec<String>> {
    if !Relate::ALL.into_iter().any(|k| k.key() == kind && k.imports()) {
        return None;
    }
    let i = store.by_uuid(id).filter(|i| store.is_alive(*i) && store.class_of(*i).ok() == Some(archforge_uml::PACKAGE_IMPORT))?;
    let private = archforge_uml::package_relationships::visibility_of(store, i) == Some(archforge_uml::VisibilityKind::Private);
    Some(visibility(private))
}

/// A relationship of `kind` without a name, as the chooser names it: Unnamed dependency, or Import
/// or Merge, as no import or merge has a name, and the last eight characters of its id, where ids
/// made together differ, or as many more as tell it apart from each other of `among` ending as it
/// does, the whole id at most.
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

/// The choice of `chosen` in the canvas's chooser `chooser` among the relationships of its kind
/// that join the elements of its two nodes ([`reused`]), dependencies, imports or merges, checked
/// again as its add command reuses it with its line on the chooser's diagram, an import keeping its own
/// visibility: the diagram showing it, it is selected with nothing changed; else its line alone is
/// added, one undo step. What its row said choosing would do must still
/// hold: a line taken off or added since, or its detail changed since, such as an import's
/// visibility, makes the chooser open again over those that join the two now, saying so, with
/// nothing done. One deleted or reconnected since is never swapped for
/// another: refused, the chooser opens again likewise, saying why, or, with none left, the canvas
/// says why.
pub(crate) fn choose(cx: &mut Ctx, chooser: Chooser, chosen: Uuid) {
    let Some(kind) = Relate::ALL.into_iter().find(|k| k.key() == chooser.kind) else { return };
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    // The chooser shows only while both its nodes are on its diagram, so both have their ends.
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
    // Nor is one whose row said other than the model has now, such as an import's visibility.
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

/// Opens the chooser `chooser` again over the relationships of `kind` that join `from` to `to` now,
/// saying `why` above them; with none left, it stays closed and the canvas says `why`.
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

/// How far above its line's middle an association class's card sits, to the card's foot.
pub(crate) const CARD_RISE: f64 = 56.0;

pub(crate) fn card_place(a: archforge_diagram::Rect, b: archforge_diagram::Rect, (w, h): (f64, f64)) -> (f64, f64, f64, f64) {
    let middle = ((a.x + a.width / 2.0 + b.x + b.width / 2.0) / 2.0, (a.y + a.height / 2.0 + b.y + b.height / 2.0) / 2.0);
    ((middle.0 - w / 2.0).round(), (middle.1 - CARD_RISE - h).round(), w, h)
}

/// A new class to make for an association class dropped on empty canvas: the class's name and its
/// card's place, x, y, width and height.
type NewEnd = (String, (f64, f64, f64, f64));

/// Draws an association class from the class `from` shows to the one `to` shows (each its element
/// and its node), or, with `new`, to a new class made in the diagram's package at its place (`to`
/// is then not read): the
/// element, its line and its card above the line's middle, as one undo step. The association class
/// takes a fresh name in the first class's package, its card's name opens for typing; with a new
/// class, that class's name does, as an association's new class's.
pub(crate) fn connect_class(cx: &mut Ctx, d: Obj, from: (Obj, Uuid), to: (Obj, Uuid), new: Option<NewEnd>) {
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    let Some(package) = archforge_uml::nesting::home_package(store, from.0) else {
        cx.canvas.notice = Some(tr("A relationship joins two classes or interfaces"));
        return;
    };
    let mut taken: Vec<String> =
        archforge_uml::commands::classifiers(store, package).into_iter().map(|c| archforge_core::name_of(store, c)).collect();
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
        // A new class at the far end first, placed where the line was let go.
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
            // With a new class the steps are its class, its node, the association class, its line
            // and its card; else the association class, its line and its card.
            let (element, card) = if new.is_some() { (id_at(2), id_at(4)) } else { (id_at(0), id_at(2)) };
            let Some(element) = element else { return };
            let _ = run_cx(cx, "view.select", json!({ "ids": [element.to_string()] }));
            let rename = match new {
                Some((class_name, _)) => id_at(0).zip(id_at(1)).map(|(class, node)| (node, class, class_name)),
                None => card.map(|card| (card, element, name)),
            };
            if let Some((node, element, text)) = rename {
                cx.canvas.rename = Some(archforge_shell_api::editing::NodeRename { node, element, text, opened: true, refused: None });
                cx.canvas.focused = true;
            }
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}

/// The chosen kind dropped on empty canvas at `(x, y)`: a new class there, related to the node's,
/// as one undo step; its name opens for typing. A dependency opens the chooser of its new supplier
/// there instead, Class or Package, writing nothing until a choice ([`crate::uml_supplier`]), with
/// the source, the diagram, the package the diagram is of and the point. A generalization dragged out of an
/// interface makes an interface, the only kind an interface specializes, one out of an
/// enumeration an enumeration, one out of a data type a data type, one out of a primitive type a
/// primitive type, and a realization an interface, the only kind a class realizes. An import or a
/// merge makes no package: it is cancelled with nothing changed, the canvas asking for an existing
/// package.
pub(crate) fn connect_to_new(cx: &mut Ctx, d: Obj, from_node: Uuid, x: f64, y: f64) {
    cx.canvas.notice = None;
    let kind = uml(cx.notation_states).map(|uml| uml.relation).unwrap_or_default();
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
    // A binding ends at a template that exists: empty canvas makes none.
    if kind == Relate::TemplateBinding {
        cx.canvas.notice = Some(tr("A binding ends at a template: a class, an interface or a data type with template parameters"));
        return;
    }
    if kind.packages() {
        cx.canvas.notice = Some(tr("Choose an existing package"));
        return;
    }
    if kind == Relate::AssociationClass {
        let names = archforge_uml::commands::classifiers(store, package).into_iter().map(|c| archforge_core::name_of(store, c));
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
    let names = archforge_uml::commands::classifiers(store, package).into_iter().map(|c| archforge_core::name_of(store, c));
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
        let element = r.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
        let e = b.execute(
            "diagram.connect",
            &json!({ "diagram": diagram.to_string(), "element": element, "source": from_node.to_string(), "target": node }),
        )?;
        if kind.named() {
            let edge = e.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
            b.execute("diagram.label", &json!({ "edge": edge, "kind": "name", "at": "middle" }))?;
        }
        Ok(())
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

/// Selects `element`, just made with its card `node` and the name `text`, and opens its name for
/// typing on the canvas, which takes the keyboard.
pub(crate) fn rename_new(cx: &mut Ctx, element: Uuid, node: Uuid, text: String) {
    let _ = run_cx(cx, "view.select", json!({ "ids": [element.to_string()] }));
    cx.canvas.rename = Some(archforge_shell_api::editing::NodeRename { node, element, text, opened: true, refused: None });
    cx.canvas.focused = true;
}

/// Moves the source or target end of `element` to the element of `to_node`, a classifier, for a
/// dependency a classifier or a package, and for a package import, public or private, a package
/// ([`moved_end`]), only while the model is at `at`, the revision the drag began on; dropped back on
/// its own element it changes nothing, and a refusal is said at the canvas's top: a realization's,
/// a generalization's, an association's moved onto an enumeration, a data type or a primitive
/// type, any end but a dependency's or an import's moved onto a package, an import's onto a
/// classifier, and the model's typed refusals (a dependency or an import onto the pair another
/// has, or onto the element at its other end), in the user's words. An import keeps its id: its
/// importing or imported package changes through `uml.package-import.set`.
pub fn reconnect(cx: &mut Ctx, element: Uuid, source: bool, to_node: Uuid, at: archforge_engine::Revision) {
    cx.canvas.notice = None;
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let line = store.by_uuid(element);
    if let Some((link, end)) = line.and_then(|l| crate::uml_link_draw::end_dragged(store, l, source)) {
        crate::uml_link_draw::reconnect(cx, link, end, to_node, at);
        return;
    }
    // An n-ary association's leg moves its end onto another class (AR-128).
    if line.is_some_and(|l| archforge_uml::nary::association_of_end(store, l).is_some()) {
        crate::uml_nary::reconnect_end(cx, element, to_node, at);
        return;
    }
    // Dropped back on the element it joins at that end, a classifier or a package, it changes
    // nothing and says nothing, before any rule of where an end may land is asked.
    let ends = line.and_then(|e| archforge_uml::figures::ends(store, e));
    let dropped_on = store.by_uuid(to_node).and_then(|n| store.get(n, archforge_diagram::node::ELEMENT).ok()?.as_ref());
    if dropped_on.is_some() && ends.map(|(a, b)| if source { a } else { b }) == dropped_on {
        return;
    }
    if let Some(r) = line.filter(|r| store.class_of(*r).ok() == Some(archforge_uml::INTERFACE_REALIZATION))
        && let Some((implementing, contract)) = archforge_uml::figures::ends(store, r)
    {
        let moved = end_of_node(Relate::Realization, store, to_node);
        let (i, c) = if source { (moved, Some(contract)) } else { (Some(implementing), moved) };
        // When the end that stays is wrong already (a project edited by hand), the model says so.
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
    // An association class's end moves onto another class only, never onto its own card.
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
    // A binding's ends keep the binding rules; another template needs its arguments picked (AR-131).
    if let (Some(r), Some((bound, template))) = (line.filter(|l| store.class_of(*l).ok() == Some(archforge_uml::TEMPLATE_BINDING)), ends) {
        let (b, t) = if source { (target, template) } else { (bound, target) };
        let why = crate::uml_bindings::refusal(cx.notation_uis, store, b, t, Some(r))
            .or_else(|| (!source).then(|| crate::uml_bindings::needs_arguments(store, t)).flatten());
        if let Some(why) = why {
            cx.canvas.notice = Some(why);
            return;
        }
    }
    // A generalization in a set keeps its ends (AR-129): said here and in its Properties.
    if let Some(r) = line.filter(|l| store.class_of(*l).ok() == Some(archforge_uml::GENERALIZATION))
        && let Some(why) = crate::uml_sets::reconnect_refusal(store, r, target)
    {
        cx.canvas.notice = Some(why.clone());
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.set_refused = Some((element, why));
        }
        return;
    }
    // A generalization's moved end keeps the classifier rules, said in the user's words.
    if let (Some(r), Some((specific, general))) = (line.filter(|l| store.class_of(*l).ok() == Some(archforge_uml::GENERALIZATION)), ends) {
        let (s, g) = if source { (target, general) } else { (specific, target) };
        if let Some(why) = generalization_refusal(cx.notation_uis, store, s, g, Some(r)) {
            cx.canvas.notice = Some(why);
            return;
        }
    }
    let Ok(class) = store.uuid(target) else { return };
    // The revision the drag began on, which a dependency's reconnect and an import's change need: a
    // model no longer at it when the end is dropped makes the drop stale (AR-697).
    let revision = json!({ "history": at.history, "revision": at.revision });
    let (relationship, class) = (element.to_string(), class.to_string());
    // An import's end is its importing or its imported package, changed in place.
    let (command, params) = if line.is_some_and(|l| store.class_of(l).ok() == Some(archforge_uml::PACKAGE_IMPORT)) {
        let end = if source { "importing_package" } else { "imported_package" };
        ("uml.package-import.set", json!({ "relationship": relationship, end: class, "expected_revision": revision }))
    } else {
        let end = if source { "source" } else { "target" };
        ("uml.relationship.reconnect", json!({ "relationship": relationship, "end": end, "class": class, "expected_revision": revision }))
    };
    match run_cx(cx, command, params) {
        // What the moved ends no longer subset or redefine went in the same step: said.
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

/// The element a moved end of `line` lands on at node `to_node`, by the line's kind
/// ([`moved_kind`]), as [`end_of_node`] decides a drawn one's: a classifier or a package for a
/// dependency, a package for an import, a classifier for every other line. Else why not, in the
/// user's words: what a dependency or an import joins, an object, which a link joins, a package,
/// which only those join, or that a relationship joins classifiers.
fn moved_end(store: &Store, line: Option<Obj>, to_node: Uuid) -> Result<Obj, String> {
    let kind = line.map_or(Relate::Association, |l| moved_kind(store, l));
    end_of_node(kind, store, to_node).ok_or_else(|| match kind {
        Relate::Dependency | Relate::PackageImport | Relate::PackageAccess => joins(kind),
        _ if shown_at(store, to_node).is_some_and(|e| crate::uml_objects::is_object(store, e)) => joins_no_object(),
        _ if shows_package(store, to_node) => tr("A line's end moves onto a classifier, never onto a package"),
        _ => tr("A relationship joins two classes or interfaces"),
    })
}

/// The kind of line whose ends' rules a moved end of `line` keeps: a dependency's; a package
/// access's for a private import and a package import's for any other, as its keyword says; an
/// association's for every other line, whose ends are classifiers alone.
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

/// An association's ends' role and multiplicity as typed in Properties, until they are written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndsEdit {
    pub association: Uuid,
    pub role: [String; 2],
    pub multiplicity: [String; 2],
    /// Each end's role and multiplicity as the model last had them: what Escape brings back, and
    /// how a change made elsewhere (an undo, another view) reaches the fields.
    pub written_role: [String; 2],
    pub written: [String; 2],
    /// Why an end's typed multiplicity was refused, shown under its field until it changes.
    pub refused: [Option<String>; 2],
    /// The role last sent to the model for each end, until the model's own changes: a draft still
    /// equal to it had its answer, so the selection moving on does not send it again.
    pub role_tried: [Option<String>; 2],
    /// Each end's static and modifiers as edited, and as the model last had them (AR-126): Apply
    /// writes the edited ones, Cancel and Escape bring the model's back.
    pub modifiers: [EndModifiers; 2],
    pub written_modifiers: [EndModifiers; 2],
    /// Why an end's modifiers were refused, with the field it sits under.
    pub modifier_refused: [Option<(&'static str, String)>; 2],
    /// Whether each end's Modifiers are open: closed, a line sums them up.
    pub modifiers_open: [bool; 2],
    /// The end whose Modifiers were changed last, for [`EndsEdit::escape_target`] (AR-417).
    pub modifiers_last: Option<usize>,
}

impl EndsEdit {
    /// The end whose open Modifiers Escape gives up when no field holds the keyboard: the one changed
    /// last while it holds a change, else one that does, so a resolved draft hands it on (AR-417).
    pub(crate) fn escape_target(&self) -> Option<usize> {
        let pending = |i: usize| self.modifiers_open[i] && self.modifiers[i] != self.written_modifiers[i];
        self.modifiers_last.filter(|i| pending(*i)).or_else(|| (0..2).find(|i| pending(*i)))
    }

    /// Whether an end holds a role, multiplicity or modifiers typed and not yet written: only what
    /// differs from the model, as Properties fills this in for an association nothing has touched.
    pub(crate) fn unwritten(&self) -> bool {
        self.role != self.written_role || self.multiplicity != self.written || self.modifiers != self.written_modifiers
    }
}

/// Whether an end of `edit` holds a role or a multiplicity typed that the association does not have in
/// `store`, each written as its field is left; modifiers wait for their Apply. A field nobody typed in
/// holds the text last drawn, which a change made elsewhere may have left behind: it counts for nothing.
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

/// Ends the draft of an association that is no longer `subject`, the selection. A role or a
/// multiplicity that reads and was not refused is written, one step for each end, as leaving its
/// field would: the click that moves the selection draws the next subject before that field can
/// see it lose the keyboard. The rest goes as Cancel: a refused role or multiplicity, Modifiers
/// not Applied.
pub(crate) fn finish_ends(cx: &mut Ctx, subject: Option<Uuid>) {
    let Some(edit) = uml_mut(cx.notation_states).and_then(|uml| uml.ends.take_if(|e| Some(e.association) != subject)) else { return };
    let parse = archforge_uml::members::parse_multiplicity;
    for i in 0..2 {
        // What is left out keeps what the end has.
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

/// An association end's static and modifiers as its editor holds them (AR-126).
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
    /// The modifiers end `e` has in the model.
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

    /// Puts these modifiers into `uml.association.set-end`'s parameters `params`.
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

/// The ends' editor of association `a`, whose id is `id`, as the model has it.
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

/// Why end `end`'s modifiers as edited cannot be written, in the user's words, with the field it
/// sits under: a default its type does not read, or a property it adds to what it subsets or
/// redefines that the rules refuse; the commands keep the same rules. A typed refusal is said by
/// the notations of `uis`.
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

/// The common multiplicities an end's menu offers, in the design's order: none to many once, as
/// `*`, the way the model writes it; `0..*` typed still reads as it.
pub(crate) const MULTIPLICITIES: [&str; 4] = ["0..1", "1", "*", "1..*"];

/// Why a typed multiplicity does not read, in the user's language.
pub fn multiplicity_problem(e: &archforge_uml::members::MultiplicityError) -> String {
    use archforge_uml::members::MultiplicityError as E;
    match e {
        E::Malformed(_) => tr("Type a whole number, a range such as 2..5, or *."),
        E::TooLarge => fmt(&tr("A bound can be at most {max}."), &[("max", &archforge_uml::members::MAX_BOUND.to_string())]),
        E::LowerMany => tr("The lower bound cannot be *."),
        E::Reversed(lower) => fmt(&tr("The upper bound must be at least {lower}."), &[("lower", &lower.to_string())]),
    }
}

/// The aggregation of an end, as an index of None, Shared, Composite.
fn aggregation(store: &Store, end: Obj) -> usize {
    match store.get(end, archforge_uml::property::AGGREGATION) {
        Ok(archforge_mof::Value::Enum(i)) => (i as usize).min(2),
        _ => 0,
    }
}

const AGGREGATIONS: [&str; 3] = ["none", "shared", "composite"];

fn aggregation_words() -> [String; 3] {
    [tr("None"), tr("Shared"), tr("Composite")]
}

/// A line's Properties: an association's or a dependency's name, its classes (a realization's
/// implementing class and the interface it realizes; a dependency's client and supplier, each with
/// its kind and owning path), an association's ends; an association class's name, classes and
/// ends, then its attributes and operations as a class's.
pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, subject: &Subject) {
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let (Some(o), Some(id)) = (subject.obj, subject.id) else { return };
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    // An n-ary association's panel is its own: its name and package, then its ends (AR-128).
    if archforge_uml::nary::is_nary(store, o) {
        crate::uml_nary::body(cx, ui, p, r, y, subject, o, id);
        return;
    }
    let class = store.class_of(o).ok();
    let name = |c: Option<Obj>| c.map(|c| archforge_core::name_of(store, c)).unwrap_or_default();
    let ends = archforge_uml::figures::ends(store, o);
    let (from, to) = (name(ends.map(|e| e.0)), name(ends.map(|e| e.1)));
    // A generalization and a realization have no name to show; an association class is named as
    // the classifier it is.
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
        // The classes it joins, read only: its ends drag onto another class on the canvas.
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
            control_cx(cx, ui, &format!("workspace.properties.relationship.{}", ["from", "to"][i]), "field", field, false);
        }
        y += 17.0 + FIELD + 8.0;
    }
    // A realization's ends each move onto their own kind, a dependency's onto a package as well.
    let hint = match class {
        Some(c) if c == archforge_uml::INTERFACE_REALIZATION => {
            tr("Drag the class end onto another class, the interface end onto another interface.")
        }
        Some(c) if c == archforge_uml::DEPENDENCY => tr("Drag a line end onto another class or package."),
        _ => tr("Drag a line end onto another class."),
    };
    // Wrapped, so the realization's longer hint reads whole in a narrow panel.
    let said = ux::galley_rows(&paint, &hint, types::CAPTION, p.text_muted, Some(width), 3);
    let height = said.size().y;
    paint.galley(pos2(r.left() + PAD, y), said, p.text_muted.into());
    y += (height + 12.0).max(28.0);
    // Its stereotypes, an association's, an association class's or a generalization's, or its
    // selected member's (AR-135, F3).
    y = crate::uml_stereotypes::section_for(cx, ui, p, r, y, o);
    if class.is_some_and(archforge_uml::is_association) {
        y = ends_sections(cx, ui, p, r, y, o, id);
    }
    // The sets a generalization is in (AR-129).
    if class == Some(archforge_uml::GENERALIZATION) {
        crate::uml_sets::generalization_section(cx, ui, p, r, y, o, id);
    }
    if association_class {
        use crate::uml_panel::{MemberKind, members_section};
        let y = members_section(cx, ui, p, r, y, o, id, MemberKind::Attribute);
        let mut y = members_section(cx, ui, p, r, y + 4.0, o, id, MemberKind::Operation);
        // Its constraints, then its instances, as the class it is (AR-133, AR-970).
        if cx.session.as_ref().is_some_and(|s| archforge_uml::constraints::is_context(s.doc(), o)) {
            y = crate::uml_constraints::section_of(cx, ui, p, r, y + 4.0, o, id);
        }
        crate::uml_objects::instances_section(cx, ui, p, r, y + 4.0, o);
    }
}

/// A dependency's client and supplier, read only, each on a row of its own: its kind and name,
/// then its true owning path, so two ends of one name in two branches read apart (R1). Gives the
/// y under them, or `y` for a dependency missing an end.
fn dependency_ends(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, mut y: f32, d: Obj) -> f32 {
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let ends = cx.session.as_ref().and_then(|s| {
        let store = s.doc();
        let (client, supplier) = archforge_uml::figures::ends(store, d)?;
        Some([client, supplier].map(|e| (end_kind(store, e), end_parts(store, e))))
    });
    // A dependency missing an end, as a damaged file could hold, shows no ends to read.
    let Some([client, supplier]) = ends else { return y };
    for (key, label, (kind, parts)) in [("client", tr("Client"), client), ("supplier", tr("Supplier"), supplier)] {
        let id = format!("workspace.properties.dependency.{key}");
        let field = archforge_shell_api::panels::path_field_cx(cx, ui, p, pos2(r.left() + PAD, y), width, &id, &label, &kind, &parts);
        y = field.bottom() + 12.0;
    }
    y
}

/// What a dependency's end is, as its Properties name it: Package, or the classifier's kind.
pub(crate) fn end_kind(store: &Store, end: Obj) -> String {
    if store.class_of(end).ok() == Some(archforge_uml::PACKAGE) {
        return tr("Package");
    }
    crate::uml_classifier::Classifier::of(store, end).map_or_else(|| tr("Element"), |k| k.word())
}

/// The names on a dependency's end's owning path from the root, its own last: its home package's
/// path, then the classifiers that nest it. A package's home is the package it sits in, so its
/// path is that package's and its own name.
pub(crate) fn end_parts(store: &Store, end: Obj) -> Vec<String> {
    let home = archforge_uml::nesting::home_package(store, end);
    let mut parts = home.map(|p| crate::uml_panel::package_parts(store, p)).unwrap_or_default();
    parts.extend(archforge_uml::nesting::owner_chain(store, end).into_iter().map(|o| archforge_core::name_of(store, o)));
    parts.push(archforge_core::name_of(store, end));
    parts
}

/// An association's or an association class's two ends, each its own section: role, written when
/// typed; the multiplicity, an editable select of the common ones, written when picked or typed;
/// Navigable and the aggregation, written when changed, the end's modifiers sent as the model has
/// them; then the end's Modifiers (AR-126), written by their own Apply. A multiplicity that does
/// not read stays in its field, with why under it, and the model keeps the one it had. Gives the y
/// under the ends.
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
    // A change the model took elsewhere (an undo, a redo, another view) reaches the fields.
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
        // Escape gives the role up: the role as written comes back, and nothing is sent.
        if role_out == FieldOut::Cancel {
            edit.role[i] = edit.written_role[i].clone();
        }
        let role = role_out == FieldOut::Commit;
        let typed = edit.multiplicity[i].clone();
        let refusal = edit.refused[i].clone();
        // Where the other end is qualified, this end's multiplicity counts per qualifier value (AR-127).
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
            // Typing again takes the reason away until the next commit.
            edit.refused[i] = None;
        }
        let mut write_multiplicity = false;
        match asked {
            ComboOut::Idle => {}
            ComboOut::Commit => write_multiplicity = true,
            ComboOut::Pick(k) => {
                // A preset, or Clear past the presets, which takes the multiplicity away.
                edit.multiplicity[i] = MULTIPLICITIES.get(k).map(|m| (*m).to_string()).unwrap_or_default();
                write_multiplicity = true;
            }
            ComboOut::Cancel => {
                edit.multiplicity[i] = edit.written[i].clone();
                edit.refused[i] = None;
            }
        }
        // Presets and typing share one check; what reads as the model has it already writes nothing.
        if write_multiplicity {
            match archforge_uml::members::parse_multiplicity(&edit.multiplicity[i]) {
                Err(e) => {
                    edit.refused[i] = Some(multiplicity_problem(&e));
                    write_multiplicity = false;
                    // Refused on Enter, the field keeps the keyboard for the correction or Escape.
                    if ui.input(|inp| inp.key_pressed(egui::Key::Enter)) {
                        ui.memory_mut(|m| m.request_focus(archforge_shell_api::widgets::egui_id(combo.id)));
                    }
                }
                Ok(bounds) if Ok(bounds) == archforge_uml::members::parse_multiplicity(&edit.written[i]) => {
                    // Corrected back to what the model has: nothing to write, and nothing wrong.
                    edit.multiplicity[i] = edit.written[i].clone();
                    edit.refused[i] = None;
                    write_multiplicity = false;
                }
                Ok(_) => {}
            }
        }
        y += 17.0 + FIELD + 12.0;
        if let Some(why) = &edit.refused[i] {
            // Wrapped, so a long refusal from the model shows its reason, not only its start.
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
        // The whole's end, where the diamond sits, is never navigable: it shows no Navigable.
        let whole = aggregations[1 - i] != 0;
        let mut nav = navigable[i] && !whole;
        if !whole {
            check_cx(cx, ui, p, pos2(r.left() + PAD, y + 6.0), &format!("{key}.navigable"), &tr("Navigable"), &mut nav);
            y += 32.0;
        }
        let field = select_field_cx(
            cx,
            ui,
            p,
            pos2(r.left() + PAD, y),
            width,
            &format!("{key}.aggregation"),
            &tr("Aggregation"),
            &words[aggregations[i]],
            menus::END_AGGREGATION.at(i),
        );
        y += 17.0 + FIELD + 16.0;
        let mut agg = aggregations[i];
        if cx.panels.menu == Some(menus::END_AGGREGATION.at(i))
            && let Some(k) = menu_cx(cx, ui, p, field, &format!("{key}.aggregation"), &words)
        {
            agg = k;
        }
        // Its static and modifiers, under a disclosure that sums them up while closed, written
        // together by their own Apply (AR-126).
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
        // Its qualifiers, with their editor (AR-127).
        y = crate::uml_qualifiers::section_of(cx, ui, p, r, y, id, i, ends[i]);
        // Its stereotypes, as an attribute's (AR-135).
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
        // An association class's end takes no role one of its attributes is named, as they share
        // its names: said in the user's words, and nothing is written.
        let clash = cx.session.as_ref().and_then(|s| archforge_uml::members::attribute_clash(s.doc(), a, edit.role[i].trim()));
        if role && let Some(attribute) = clash {
            let named = cx.session.as_ref().map(|s| archforge_core::name_of(s.doc(), attribute)).unwrap_or_default();
            cx.panels.notice =
                Some(fmt(&tr("This association class has an attribute named {name}; an end's role takes another name."), &[("name", &named)]));
            return y;
        }
        if role || write_multiplicity || (!whole && nav != navigable[i]) || agg != aggregations[i] {
            // Only the field written changes: the others go as the model has them, so a
            // multiplicity still being corrected is never sent with a role or an aggregation.
            let params = json!({
                "association": id.to_string(),
                "end": i,
                "role": if role { edit.role[i].trim() } else { roles[i].as_str() },
                "multiplicity": if write_multiplicity { edit.multiplicity[i].trim() } else { written[i].as_str() },
                "navigable": nav,
                "aggregation": AGGREGATIONS[agg],
            });
            // The modifiers go as the model has them: only Apply writes the edited ones.
            let mut params = params;
            modifiers[i].put_into(&mut params);
            match run_cx(cx, "uml.association.set-end", params) {
                Ok(_) => {
                    cx.panels.notice = None;
                    if let Some(e) = uml_mut(cx.notation_states).and_then(|uml| uml.ends.as_mut()) {
                        // A refused multiplicity still in its field keeps its reason while
                        // another field of the end is written.
                        if write_multiplicity {
                            e.refused[i] = None;
                        }
                        e.role[i] = e.role[i].trim().to_string();
                    }
                }
                // A multiplicity the model refuses (a composition's whole allows one at most) is
                // said under its field; anything else at the panel's foot.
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

/// End `end`'s static and modifiers summed up for its closed Modifiers: Static and Derived, then
/// what its line says after the multiplicity (`= none {ordered}`), or None when it has none.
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

/// What an end's modifiers block asks of the frame: nothing, to bring the model's back, or to
/// write the edited ones.
enum Asked {
    Nothing,
    Cancel,
    Apply,
}

/// End `i`'s (`end`'s) static and modifiers in its section at `y` (AR-126): Default value; Static,
/// Derived, Read only, Ordered and Unique; Subsets and Redefines, which list only the properties
/// the rules allow for the end as the model has it, built once per state of the project, a muted
/// line under each that has none; then Cancel and Apply. A refusal sits under its field. Gives the
/// y under it and what was asked; Escape, with no menu open and something edited, brings the
/// model's back as Cancel does.
#[allow(clippy::too_many_arguments, reason = "the block is drawn into the end's section of the panel")]
fn end_modifiers(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, mut y: f32, edit: &mut EndsEdit, end: Obj, i: usize) -> (f32, Asked) {
    let paint = ui.painter().clone();
    let width = (r.width() - 2.0 * PAD).max(0.0);
    let half = ((width - 8.0) / 2.0).max(0.0);
    let left = r.left() + PAD;
    let right = left + half + 8.0;
    let key = format!("workspace.properties.end.{i}");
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
    // The choices, built once per state of the project: Subsets', Redefines' and the literals of
    // the end's type when it is an enumeration.
    let targets = crate::uml_panel::take_targets(
        cx,
        &format!("end|{end_id}"),
        |store| Some(archforge_uml::modifiers::Shape::of(store, end)),
        |store| store.get(end, archforge_uml::typed_element::TYPE).ok().and_then(|v| v.as_ref()),
    );
    let m = &mut edit.modifiers[i];
    let limit = archforge_uml::values::MAX_TEXT;
    let default_id = format!("{key}.default");
    // Enter in the Default field applies, as in the attribute editor.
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
    check_cx(cx, ui, p, pos2(left, y), &format!("{key}.static"), &tr("Static"), &mut m.is_static);
    check_cx(cx, ui, p, pos2(right, y), &format!("{key}.derived"), &tr("Derived"), &mut m.derived);
    y += 26.0;
    check_cx(cx, ui, p, pos2(left, y), &format!("{key}.read-only"), &tr("Read only"), &mut m.read_only);
    check_cx(cx, ui, p, pos2(right, y), &format!("{key}.ordered"), &tr("Ordered"), &mut m.ordered);
    y += 26.0;
    check_cx(cx, ui, p, pos2(left, y), &format!("{key}.unique"), &tr("Unique"), &mut m.unique);
    y += 16.0 + 16.0;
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
    // Cancel and Apply at the right, as an editor's are.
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
    // The menus over what is under them.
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
                // A leaf property: nothing changes, and why sits under Redefines (AR-138).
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
    // Escape goes to these Modifiers when one of their controls held the keyboard as the frame
    // began (the toolkit has let go of the Default field by now), or with none holding it.
    let own = ["default", "static", "derived", "read-only", "ordered", "unique", "subsets", "redefines", "cancel", "apply"];
    let theirs = match archforge_shell_api::panels::keys_at_start(ui) {
        Some(f) => own.iter().any(|c| f == archforge_shell_api::widgets::egui_id(&format!("{key}.{c}"))),
        None => edit.escape_target() == Some(i),
    };
    let escape = edited && theirs && cx.panels.menu.is_none() && ui.input(|inp| inp.key_pressed(egui::Key::Escape));
    let asked = if cancel || escape {
        Asked::Cancel
    } else if apply || enter {
        Asked::Apply
    } else {
        Asked::Nothing
    };
    (y, asked)
}

/// Writes end `i`'s (`end`'s) modifiers as edited, with its role, multiplicity, navigability and
/// aggregation as the model has them, as one undo step, then closes the end's Modifiers; a refusal
/// sits under its field in the user's words, the edit kept and the Modifiers open, and nothing is
/// written.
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
        // Written, the end's Modifiers close, their summary saying what they are now.
        Ok(_) => {
            cx.panels.notice = None;
            if let Some(e) = uml_mut(cx.notation_states).and_then(|uml| uml.ends.as_mut()) {
                e.modifier_refused[i] = None;
                e.modifiers_open[i] = false;
            }
        }
        // Anything the shell did not foresee is said at the panel's foot, as for the end's other
        // fields.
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
    if archforge_uml::links::is_link_object(d.store, line.element) {
        let titled = bare_title(paint, d, line);
        if let Some(titled) = titled
            && let Some(id) = id
        {
            widgets::record_visible(ui, registry, &format!("workspace.canvas.edge.{id}.title"), "label", titled);
        }
        return titled;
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
    // Where the card is drawn, taller than its node for rows a line gives back.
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

/// An association class's name at its line's middle, where an association's name sits (above a
/// level stretch, right of an upright one), while its card is not on the diagram drawn: the line
/// then still reads as the association class it is. Gives where the name was drawn.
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

/// A link object's title at its line's middle while its card is not on the diagram, where
/// [`bare_name`] puts a name: above a level stretch, or right of an upright one. It is cut, as a card's
/// title is, to the room the cards at the line's ends leave it there, and left out where that room holds
/// only an ellipsis. Gives where it was drawn.
fn bare_title(paint: &egui::Painter, d: &Drawing<'_>, line: &LineDrawn<'_>) -> Option<Rect> {
    let (p, z, points) = (d.p, d.view.zoom, line.points);
    if card_here(d, line.element).is_some() {
        return None;
    }
    let title = archforge_uml::figures::link_title(d.store, line.element)?;
    let lay = |room| archforge_shell_api::canvas::title_line(paint, &title, types::SMALL.scaled(z), p, false, room);
    let whole = lay(f32::INFINITY);
    let (middle, height) = (along(points, 0.5), whole.size().y);
    let upright = {
        let v = along(points, 0.51) - along(points, 0.49);
        v.y.abs() > v.x.abs()
    };
    let room = if upright {
        let start = middle.x + 8.0 * z;
        room_beside(d, line.line, start, (middle.y - height / 2.0, middle.y + height / 2.0), 6.0 * z, false)
    } else {
        room_beside(d, line.line, middle.x, (middle.y - height - 6.0 * z, middle.y - 6.0 * z), 6.0 * z, true)
    };
    let fitted = if whole.size().x <= room { whole } else { lay(room) };
    if fitted.cut && room < 3.0 * types::SMALL.scaled(z).size {
        return None;
    }
    let size = fitted.size();
    let offset = if upright { vec2(8.0 * z, -size.y / 2.0) } else { vec2(-size.x / 2.0, -size.y - 6.0 * z) };
    Some(fitted.paint(paint, middle + offset))
}

/// How wide a text from `top` to `bottom` may be without coming within `gap` of the cards at the ends of
/// the line `edge`: one that starts at `x` runs right to the first card it would reach; one `centred` at
/// `x` gets twice the way to the nearer card beside it. A card above or below the text leaves it all
/// the room there is, and one already where it starts or is centred none.
fn room_beside(d: &Drawing<'_>, edge: Obj, x: f32, (top, bottom): (f32, f32), gap: f32, centred: bool) -> f32 {
    let mut room = f32::INFINITY;
    for end in [archforge_diagram::edge::SOURCE, archforge_diagram::edge::TARGET] {
        let Some(node) = d.store.get(edge, end).ok().and_then(|v| v.as_ref()) else { continue };
        // Where the card is drawn, taller than its node for rows a line gives back.
        let card = d.node_rect(node).expand(gap);
        if card.bottom() < top || card.top() > bottom {
            continue;
        }
        let behind = card.max.x <= x;
        let way = if behind { x - card.max.x } else { (card.min.x - x).max(0.0) };
        room = room.min(match (centred, behind) {
            (false, true) => f32::INFINITY,
            (false, false) => way,
            (true, _) => 2.0 * way,
        });
    }
    room
}

/// Every word the kinds' menu and the panels say through `tr` at run time, for the catalogue.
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
