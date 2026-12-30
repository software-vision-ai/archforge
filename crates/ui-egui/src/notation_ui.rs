use archforge_mof::{Store, Uuid};

pub(crate) use archforge_shell_api::notation_ui::{
    Added, ChatKind, Detail, EndedText, Layer, NotationStates, NotationUi, Offer, Overlaid, Words, description_limit, diagram_called, label,
    longest_name, name_limit_of_cx, of, of_class, path_names, path_up, say_after_cx,
};

use crate::Shell;

pub(crate) fn say_after(shell: &mut Shell, after: Option<String>, lead: &str) {
    shell.cx(|cx| say_after_cx(cx, after, lead));
}

pub(crate) fn overlays(shell: &mut Shell, ui: &mut egui::Ui, layer: Layer, on: &Overlaid<'_>) {
    let uis = shell.notation_uis;
    for notation in uis {
        shell.cx(|cx| notation.canvas_overlay(cx, ui, layer, on));
    }
}

pub(crate) fn dialogs(shell: &mut Shell, ui: &mut egui::Ui, p: &crate::ux::Palette) {
    let uis = shell.notation_uis;
    for notation in uis {
        shell.cx(|cx| notation.dialog(cx, ui, p));
    }
}

pub(crate) fn open_repair(uis: &'static [&'static dyn NotationUi]) -> impl Fn(&mut Store) + Copy + Send + 'static {
    move |store: &mut Store| {
        for notation in uis {
            notation.open_repair(store);
        }
    }
}

pub(crate) fn name_limit_of(shell: &Shell, id: Uuid) -> usize {
    name_limit_of_cx(&shell.cx_ref(), id)
}
