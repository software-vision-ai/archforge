use std::sync::Arc;

use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid};
use egui::{Rect, Sense, pos2, vec2};

use crate::Shell;
use crate::i18n::{language, tr};
use crate::kinds::DiagramKind;
use crate::new_diagram_owner::{Called, called};
use crate::panels::{FIELD, ghost_button};
use crate::ux::{self, Palette, types};
use crate::widgets::{self, egui_id, row_name};

const CONTEXT: &str = "workspace.properties.context";
const SHOW: &str = "workspace.properties.context.show";

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Kept(Option<((Uuid, Revision, &'static str), Option<Arc<Context>>)>);

#[derive(Debug, PartialEq)]
pub(crate) struct Context {
    id: Uuid,
    label: String,
    called: Called,
    listed: bool,
}

fn kind_of(shell: &Shell, store: &Store, d: Obj) -> Option<&'static dyn DiagramKind> {
    crate::kinds::kind_of(shell, store, d).filter(|kind| kind.owner_face().is_some())
}

pub(crate) fn kind_word(shell: &Shell, o: Obj) -> Option<String> {
    let store = shell.session.as_ref()?.doc();
    (store.class_of(o) == Ok(archforge_diagram::DIAGRAM)).then(|| kind_of(shell, store, o)).flatten().map(|kind| kind.word())
}

pub(crate) fn read(shell: &mut Shell, d: Obj) -> Option<Arc<Context>> {
    let session = shell.session.as_ref()?;
    let store = session.doc();
    let kind = kind_of(shell, store, d)?;
    let at = (store.uuid(d).ok()?, session.token(), language());
    if let Some((_, context)) = shell.diagrams.context.0.as_ref().filter(|(kept, _)| *kept == at) {
        return context.clone();
    }
    let context = crate::diagrams::owner_of(store, d).and_then(|of| {
        Some(Arc::new(Context {
            id: store.uuid(of).ok()?,
            label: kind.owner_word(),
            called: called(shell.notation_uis, store, kind, of)?,
            listed: crate::explorer::way_to(shell.notation_uis, store, of).is_some(),
        }))
    });
    shell.diagrams.context.0 = Some((at, context.clone()));
    context
}

pub(crate) fn draw(shell: &mut Shell, ui: &egui::Ui, p: &Palette, at: egui::Pos2, width: f32, context: &Context) -> f32 {
    let (paint, width) = (ui.painter(), width.max(0.0));
    let Context { id, label, called: Called { path, word, icon }, listed } = context;
    ux::text(paint, at, label, types::CAPTION, p.text_secondary, Some(width));
    let field = Rect::from_min_size(at + vec2(0.0, 17.0), vec2(width, FIELD));
    paint.rect_filled(field, 6.0, p.field);
    let sep = crate::panels::PATH_SEP;
    ux::text_mid_front(paint, field.left() + 8.0, field.center().y, path, sep, types::SMALL, p.text, (width - 16.0).max(0.0));
    let word_at = ux::text(paint, pos2(at.x, field.bottom() + 8.0), word, types::CAPTION, p.text_secondary, Some(width));
    let whole = row_name([path.join(sep).as_str(), word]);
    widgets::record_visible(ui, &mut shell.registry, CONTEXT, "field", field);
    ui.interact(field, egui_id(CONTEXT), Sense::hover()).accessible_name(format!("{label}: {whole}")).on_hover_text(whole);
    let below = word_at.bottom() + 8.0;
    if !listed {
        return below;
    }
    if ghost_button(shell, ui, p, pos2(at.x - 6.0, below), SHOW, icon, &tr("Show in Models")) {
        crate::explorer::show(shell, *id);
        crate::explorer::take_keys(shell, ui, egui_id(SHOW));
    }
    below + 24.0
}
