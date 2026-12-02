//! The chooser a new dependency opens when its line is let go on empty canvas: Create supplier,
//! where the new supplier goes (In the path of the package the diagram is of, which may differ from
//! the source's own in a diagram across branches), then Class and Package, as the shared menu's
//! rows at the drop, kept inside the canvas. It keeps what it was opened for (the source, the
//! diagram, its package and the point) and writes nothing: opening it, Escape and a press outside
//! it change neither the model, nor its history, nor the selection, and a choice closes it, as
//! creating the supplier is still to come. While it is open, it takes the arrows and Enter, and the
//! canvas's keys (Delete, the nudges, the modelling chords) stay out ([`open`]); a version shown,
//! or another diagram, closes it.

use archforge_mof::Uuid;
use egui::Pos2;

use crate::uml_state::{uml, uml_mut};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::tr;
use archforge_shell_api::notation_ui::Overlaid;
use archforge_shell_api::panels::{Headed, MenuHead, menu_headed_cx};

/// The chooser's automation id; its rows' are this with `.class` and `.package`, the line naming
/// where the supplier goes this with `.owner`.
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
/// (`UmlState::holds_keys`).
pub(crate) fn open(cx: &mut Ctx, pending: Pending) {
    if let Some(uml) = uml_mut(cx.notation_states) {
        uml.supplier = Some(pending);
    }
}

/// Draws the open chooser over the canvas `on.r` at its point, and reads it: a row picked closes it
/// (creating the supplier is still to come); Escape or a press outside it closes it, the press then
/// taking nothing on the canvas. A version shown, or a diagram other than its own, closes it.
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
    let head = MenuHead { title: &tr("Create supplier"), line: &tr("In {path}"), line_id: &format!("{ID}.owner"), parts: &parts };
    let (keys, items): (Vec<&str>, Vec<String>) = KINDS.iter().map(|(key, kind)| (*key, word(*kind))).unzip();
    let at: Pos2 = on.view.to_screen(open.at.0, open.at.1);
    match menu_headed_cx(cx, ui, on.p, on.r, at, ID, &head, &items, &keys) {
        Headed::Open => {}
        Headed::Picked(_) => close(cx),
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
