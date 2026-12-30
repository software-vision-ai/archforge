use archforge_notations::Session;
use egui::text_edit::TextEditState;
use egui::text_selection::LabelSelectionState;
use egui::{Event, Key, Modifiers};

use crate::Shell;
use crate::actions::free;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Keyboard {
    #[default]
    Nobody,
    Field,
    Other,
}

#[derive(Default)]
pub(crate) struct Edit {
    pub(crate) keyboard: Keyboard,
    pub(crate) text_selected: bool,
    pub(crate) steps: Vec<Event>,
    pub(crate) paste: bool,
    pub(crate) closing: Option<crate::actions::Closing>,
}

pub(crate) fn note(shell: &mut Shell, ctx: &egui::Context) {
    let focused = if shell.menu_bar.open.is_some() { shell.menu_bar.back } else { ctx.memory(egui::Memory::focused) };
    shell.edit.keyboard = match focused {
        Some(id) if TextEditState::load(ctx, id).is_some() => Keyboard::Field,
        Some(_) => Keyboard::Other,
        None => Keyboard::Nobody,
    };
    shell.edit.text_selected = ctx.plugin_opt::<LabelSelectionState>().is_some_and(|p| p.lock().has_selection());
}

#[derive(Default)]
struct PointerBack {
    runs: bool,
    held: Option<egui::PointerState>,
}

impl egui::Plugin for PointerBack {
    fn debug_name(&self) -> &'static str {
        "archforge.pointer-back"
    }

    fn on_begin_pass(&mut self, _ui: &mut egui::Ui) {
        self.runs = true;
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        self.runs = false;
        if let Some(pointer) = self.held.take() {
            ui.input_mut(|i| i.pointer = pointer);
        }
    }
}

pub(crate) fn keep_text_selected(shell: &Shell, ctx: &egui::Context) {
    ctx.add_plugin(PointerBack::default());
    if !(shell.menu_bar.pressed && shell.edit.text_selected) {
        return;
    }
    let Some(back) = ctx.plugin_opt::<PointerBack>() else { return };
    let mut back = back.lock();
    if back.runs {
        back.held = Some(ctx.input_mut(|i| std::mem::take(&mut i.pointer)));
    }
}

pub(crate) fn deliver(shell: &mut Shell, ctx: &egui::Context) {
    ctx.input_mut(|i| i.events.append(&mut shell.edit.steps));
    if std::mem::take(&mut shell.edit.paste) {
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
        ctx.request_repaint();
    }
}

pub(crate) fn on_field(shell: &Shell) -> bool {
    shell.edit.keyboard == Keyboard::Field
}

fn window_free(shell: &Shell) -> bool {
    shell.edit.keyboard == Keyboard::Nobody && free(shell) && shell.chat_panel.row_menu.is_none() && shell.active.is_some()
}

fn can_step(shell: &Shell, has: fn(&Session) -> bool) -> bool {
    on_field(shell) || (window_free(shell) && shell.session.as_ref().is_some_and(|s| !s.read_only() && has(s)))
}

fn step(shell: &mut Shell, modifiers: Modifiers, undo: bool, has: fn(&Session) -> bool) {
    if on_field(shell) {
        shell.edit.steps.push(Event::Key { key: Key::Z, physical_key: None, pressed: true, repeat: false, modifiers });
    } else if can_step(shell, has) {
        model_step(shell, undo);
    }
}

pub(crate) fn model_step(shell: &mut Shell, undo: bool) {
    let before = if undo { crate::effective_view::touched(shell) } else { Vec::new() };
    let Some(session) = shell.session.as_mut() else { return };
    match session.execute(if undo { "edit.undo" } else { "edit.redo" }, &serde_json::Value::Null) {
        Ok(done) => {
            let touched = if undo { before } else { crate::effective_view::touched(shell) };
            crate::effective_view::stepped(shell, undo, &done.value, &touched);
        }
        Err(e) => shell.canvas.notice = Some(crate::panels::refusal(shell.notation_uis, &e)),
    }
}

pub(crate) fn can_undo(shell: &Shell) -> bool {
    can_step(shell, Session::can_undo)
}

pub(crate) fn undo(shell: &mut Shell) {
    step(shell, Modifiers::COMMAND, true, Session::can_undo);
}

pub(crate) fn can_redo(shell: &Shell) -> bool {
    can_step(shell, Session::can_redo)
}

pub(crate) fn redo(shell: &mut Shell) {
    step(shell, Modifiers::COMMAND | Modifiers::SHIFT, false, Session::can_redo);
}

pub(crate) fn cut(shell: &mut Shell) {
    if on_field(shell) {
        shell.edit.steps.push(Event::Cut);
    }
}

pub(crate) fn can_copy(shell: &Shell) -> bool {
    on_field(shell) || shell.edit.text_selected
}

pub(crate) fn copy(shell: &mut Shell) {
    if can_copy(shell) {
        shell.edit.steps.push(Event::Copy);
    }
}

pub(crate) fn paste(shell: &mut Shell) {
    shell.edit.paste |= on_field(shell);
}

fn canvas_diagram(shell: &Shell) -> Option<archforge_mof::Obj> {
    let walked = crate::kinds::popover_takes_keys(shell);
    let shows =
        shell.canvas.focused && !shell.explorer.focused && !crate::model_menu::covered(shell) && !crate::editing::canvas_busy(shell) && !walked;
    let ready = window_free(shell) && shows && shell.canvas.gesture.is_none() && !shell.is_held();
    let effective = shell.canvas.inspecting_effective();
    crate::canvas::active_diagram(shell).filter(|_| ready && !effective)
}

pub(crate) fn can_select_all(shell: &Shell) -> bool {
    on_field(shell) || canvas_diagram(shell).is_some()
}

pub(crate) fn select_all(shell: &mut Shell) {
    if on_field(shell) {
        shell.edit.steps.push(Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND });
    } else if let Some(diagram) = canvas_diagram(shell) {
        crate::editing::select_all(shell, diagram);
    }
}
