//! Links in the shell (AR-968): a link is an ordinary row of its package in Models, after the
//! package's objects, in its order, its label its ends (`don —father/son— jim`,
//! `archforge_uml::links::row_text`), which the filter matches. It opens onto nothing: its slots
//! are its ends, which its text says. It has no name, so it never renames in place, and Delete
//! removes it with its slots, which go unsaid. Its Properties say what it is and where, `Link · in
//! package Snapshots · model`, under the same text, and which association it is a link of. The
//! search finds a link by the same text, `Link · Snapshots` beside it, after the objects, and
//! chosen, it brings into view the object its first end names (AR-934).

use archforge_mof::{Obj, Store};
use archforge_uml::links;
use egui::{Rect, pos2};

use crate::ux::{self, Palette, icons, types};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr, tr_ctx};
use archforge_shell_api::notation_ui::{Row, Tree, Words};
use archforge_shell_api::panels::PAD;

/// Whether `o` is a link, which a link's row and words are for.
pub(crate) fn is_link(store: &Store, o: Obj) -> bool {
    links::is_link(store, o)
}

/// The package that holds the link `l`: where it belongs in Models and where `+` adds beside it.
pub(crate) fn home_of(store: &Store, l: Obj) -> Option<Obj> {
    is_link(store, l).then(|| archforge_uml::commands::package_of(store, l)).flatten()
}

/// The rows of the links `package` holds, at `depth`, in its order, each its text; a row whose
/// text holds the filter shows.
pub(crate) fn rows(store: &Store, package: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    links::links(store, package)
        .into_iter()
        .filter_map(|l| {
            let label = links::row_text(store, l);
            if t.matches(&label) { t.row(l, depth, "link", &icons::LINK, label) } else { None }
        })
        .collect()
}

/// How Properties names the link `l`: `Link · in package Snapshots · model`, its title its text.
pub(crate) fn words(store: &Store, l: Obj) -> Words {
    let package = archforge_uml::commands::package_of(store, l).map(|p| archforge_core::name_of(store, p)).unwrap_or_default();
    Words {
        kind: fmt(&tr("Link · in package {package} · model"), &[("package", &package)]),
        word: tr_ctx("uml", "Link"),
        this: tr("This link"),
        on_this: tr("On this link · {n}"),
        name: links::row_text(store, l),
    }
}

/// A link's Properties under their heading at `y`: a muted line naming the association it is a
/// link of, `A link of the association parenthood.`, or saying it has no name.
pub(crate) fn body(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, l: Obj) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let association = links::association_of(store, l).map(|a| archforge_core::name_of(store, a)).unwrap_or_default();
    let said = if association.is_empty() {
        tr("A link of an association without a name.")
    } else {
        fmt(&tr("A link of the association {association}."), &[("association", &association)])
    };
    let paint = ui.painter();
    let g = ux::galley_rows(paint, &said, types::CAPTION, p.text_muted, Some((r.width() - 2.0 * PAD).max(0.0)), 3);
    paint.galley(pos2(r.left() + PAD, y), g, p.text_muted.into());
}
