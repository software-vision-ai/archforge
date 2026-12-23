//! The chooser a new dependency opens when its line is let go on empty canvas: Create supplier,
//! where the new supplier goes (In the path of the package the diagram is of, which may differ from
//! the source's own in a diagram across branches), then Class and Package, as the shared menu's
//! rows at the drop, kept inside the canvas. It keeps what it was opened for (the source, the
//! diagram, its package and the point) and writes nothing until a choice: opening it, Escape and a
//! press outside it change neither the model, nor its history, nor the selection. A choice creates
//! the supplier of its kind and the dependency to it as one undo step ([`create`]). While it is
//! open, it takes the arrows and Enter, and the canvas's keys (Delete, the nudges, the modelling
//! chords) stay out ([`open`]); a version shown, or another diagram, closes it. What it was opened
//! for gone meanwhile (the source's card, or the diagram's package, by a removal or by Undo, which
//! the menu bar still reaches), its rows are off and it says that nothing was created ([`stale`]).

use archforge_mof::{Store, Uuid};
use egui::Pos2;
use serde_json::json;

use crate::uml_state::{uml, uml_mut};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::tr;
use archforge_shell_api::notation_ui::Overlaid;
use archforge_shell_api::panels::{Headed, MenuHead, menu_headed_cx};

/// The chooser's automation id; its rows' are this with `.class` and `.package`, the line naming
/// where the supplier goes this with `.owner`, and its refusal this with `.refusal`.
pub const ID: &str = "workspace.canvas.dependency.create";

/// Its rows, in order: the kind of element each makes, Class or Package, by its row's key.
const KINDS: [(&str, archforge_mof::ClassId); 2] = [("class", archforge_uml::CLASS), ("package", archforge_uml::PACKAGE)];

/// The word of the row that makes `kind`: Package for a package, else Class.
fn word(kind: archforge_mof::ClassId) -> String {
    if kind == archforge_uml::PACKAGE { tr("Package") } else { tr("Class") }
}

/// What the chooser was opened for: the source's element and node, the diagram, the package the
/// diagram is of, where a new supplier goes, and the point the line was let go at, in the
/// diagram's units.
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    pub source: Uuid,
    pub node: Uuid,
    pub diagram: Uuid,
    pub package: Uuid,
    pub at: (f64, f64),
}

/// Opens the chooser for `pending`, nothing written; the canvas's keys stay out while it is open
/// (`UmlState::holding_keys`).
pub(crate) fn open(cx: &mut Ctx, pending: Pending) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.supplier = Some(pending);
    }
}

/// Draws the open chooser over the canvas `on.r` at its point, and reads it: a row picked closes it
/// and creates the supplier of its kind ([`create`]); Escape or a press outside it closes it, the
/// press then taking nothing on the canvas. A version shown, or a diagram other than its own,
/// closes it. What it was opened for gone ([`stale`]), its rows are off and it says so.
pub(crate) fn draw(cx: &mut Ctx, ui: &egui::Ui, on: &Overlaid<'_>) {
    let Some(open) = uml(cx.notation_states).and_then(|u| u.supplier.clone()) else { return };
    let parts = cx
        .session
        .as_ref()
        .map(|s| s.doc())
        .filter(|st| st.uuid(on.d).ok() == Some(open.diagram) && !cx.looking_only)
        .map(|st| st.by_uuid(open.package).map(|p| crate::uml_panel::package_parts(st, p)).unwrap_or_default());
    let Some(parts) = parts else {
        close(cx);
        return;
    };
    let refused = cx.session.as_ref().is_some_and(|s| stale(s.doc(), &open)).then(gone_words);
    let head = MenuHead {
        title: &tr("Create supplier"),
        line: &tr("In {path}"),
        line_id: &format!("{ID}.owner"),
        parts: &parts,
        note: None,
        refusal: refused.as_deref(),
        cancel: None,
    };
    let (keys, items): (Vec<&str>, Vec<String>) = KINDS.iter().map(|(key, kind)| (*key, word(*kind))).unzip();
    let at: Pos2 = on.view.to_screen(open.at.0, open.at.1);
    match menu_headed_cx(cx, ui, on.p, on.r, at, ID, &head, &items, &keys, &[]).0 {
        Headed::Open => {}
        Headed::Picked(i) => {
            close(cx);
            if let Some((_, kind)) = KINDS.get(i) {
                create(cx, &open, *kind);
            }
        }
        Headed::Closed { outside } => {
            close(cx);
            // The press that closed it only closes it: the canvas takes nothing from it.
            cx.canvas.dismissing |= outside;
        }
    }
}

/// Closes the chooser, nothing written.
fn close(cx: &mut Ctx) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.supplier = None;
    }
}

/// What the chooser says when what it was opened for is gone.
#[rustfmt::skip]
fn gone_words() -> String {
    tr("The source element is no longer available. Nothing was created.")
}

/// Whether what `open` was opened for is gone from `store`: the source's card on the diagram (with
/// the source removed, or by Undo), or the diagram's package, whose removal hands the diagram to
/// another. The diagram itself the canvas shows, or the chooser is closed.
pub(crate) fn stale(store: &Store, open: &Pending) -> bool {
    let element = |o: Option<archforge_mof::Obj>, prop| o.and_then(|o| store.get(o, prop).ok()?.as_ref()).and_then(|e| store.uuid(e).ok());
    let card = element(store.by_uuid(open.node), archforge_diagram::node::ELEMENT);
    let package = element(store.by_uuid(open.diagram), archforge_diagram::diagram::ELEMENT);
    card != Some(open.source) || package != Some(open.package)
}

/// Creates a supplier of `kind`, a class or a package, for the dependency `open` was opened for, as
/// one undo step: with a fresh name in the diagram's package, its card centred at the point, a
/// package's own diagram named like it (its default, as the Package tool makes one), then the
/// dependency from the source to it with its line and name on the diagram. The new supplier is
/// selected and its name opens for typing; Escape there leaves it made. A refusal rolls back the
/// whole step and is said at the canvas's top.
pub(crate) fn create(cx: &mut Ctx, open: &Pending, kind: archforge_mof::ClassId) {
    let Some(session) = cx.session.as_mut() else { return };
    let store = session.doc();
    let Some(package) = store.by_uuid(open.package) else { return };
    let named = |found: Vec<archforge_mof::Obj>| found.into_iter().map(|o| archforge_core::name_of(store, o));
    let class = crate::uml_classifier::Classifier::Class;
    let (command, owner, (stem, taken), (w, h)) = if kind == archforge_uml::PACKAGE {
        ("uml.package.add", "parent", ("Package", named(archforge_uml::commands::subpackages(store, package))), archforge_uml::PACKAGE_SIZE)
    } else {
        (class.add_command(), "package", (class.stem(), named(archforge_uml::commands::classifiers(store, package))), class.size())
    };
    let Some(name) = archforge_shell_api::explorer::fresh_name(stem, taken, false) else {
        cx.canvas.notice = Some(tr("No free name is left"));
        return;
    };
    let (x, y) = ((open.at.0 - w / 2.0).round(), (open.at.1 - h / 2.0).round());
    let (diagram, for_batch) = (open.diagram.to_string(), name.clone());
    let out = session.batch(&tr("Add dependency"), |b| {
        let made = b.execute(command, &json!({ owner: open.package.to_string(), "name": for_batch }))?;
        let supplier = made.get("id").and_then(|i| i.as_str()).unwrap_or_default().to_string();
        let card = b.execute("diagram.place", &json!({ "diagram": diagram, "element": supplier, "x": x, "y": y, "width": w, "height": h }))?;
        if kind == archforge_uml::PACKAGE {
            b.execute("diagram.add", &json!({ "kind": archforge_uml::STRUCTURE_DIAGRAM, "element": supplier, "name": for_batch }))?;
        }
        let target = card.get("id").and_then(|i| i.as_str()).unwrap_or_default();
        let line =
            json!({ "client": open.source.to_string(), "supplier": supplier, "diagram": diagram, "source": open.node.to_string(), "target": target });
        b.execute("uml.dependency.add", &line)?;
        Ok(())
    });
    match out {
        Ok(o) => {
            let id_at = |i: usize| o.value.get(i).and_then(|v| v.get("id")).and_then(|v| v.as_str()).and_then(Uuid::parse);
            if let (Some(supplier), Some(node)) = (id_at(0), id_at(1)) {
                crate::uml_relate::rename_new(cx, supplier, node, name);
            }
        }
        Err(e) => cx.canvas.notice = Some(archforge_shell_api::panels::refusal(cx.notation_uis, &e)),
    }
}
