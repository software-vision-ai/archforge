use crate::close_ask::Ask;
use crate::hold::HoldRefused;
use crate::{Shell, chat_panel, panels, skill_tab, version_chip};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Leaving {
    View { commit: String, label: Option<String> },
    Restore { commit: String, saved_at: String },
    Switch(String),
    AskSwitch(String),
}

pub(crate) struct Cleared(());

impl Shell {
    pub(crate) fn editing(&self) -> bool {
        let typing = self.canvas.rename.is_some() || self.canvas.note_edit.is_some() || self.explorer.rename.is_some();
        typing || self.dragging_drawing_or_asked() || panels::editing(&self.panels, &self.notation_states)
    }

    fn dragging_drawing_or_asked(&self) -> bool {
        let dragging = self.canvas.gesture.is_some() || self.canvas.minimap_drag.is_some() || self.explorer.dragging.is_some();
        dragging || self.notation_states.drawing() || version_chip::dialog_open(self)
    }

    pub(crate) fn end_refusal_with_its_edit(&mut self) {
        if self.canvas.refused_by_edit && !self.editing() {
            self.take_refusal_back();
        }
    }

    pub(crate) fn end_refusal_out_of_sight(&mut self) {
        if !self.canvas.refused_by_edit || self.edit_to_show || self.field_to_show.is_some() {
            return;
        }
        if self.dragging_drawing_or_asked() || self.registry.edit_in_sight() || crate::editing::field_in_sight(self) {
            self.canvas.refused_edit_seen = true;
        } else if self.canvas.refused_edit_seen {
            self.take_refusal_back();
        }
    }

    fn take_refusal_back(&mut self) {
        self.canvas.refused_by_edit = false;
        if self.canvas.notice_is_refused_step() {
            self.canvas.say_refused_step(None);
            self.egui.request_repaint();
        }
    }

    pub(crate) fn show_open_field(&mut self) {
        self.edit_to_show = self.egui.input(|i| i.pointer.any_down());
        if self.edit_to_show {
            return;
        }
        let on_card = || {
            let store = self.session.as_ref()?.doc();
            let (element, ..) = self.notation_states.card_draft(store)?;
            let d = crate::canvas::drawn_diagram(self)?;
            let node = archforge_diagram::views_of(store, element).2.into_iter().find(|n| archforge_diagram::diagram_of(store, *n) == Some(d))?;
            store.uuid(node).ok()
        };
        let (name, note) = (self.canvas.rename.as_ref().map(|r| r.node), self.canvas.note_edit.as_ref().map(|n| n.node));
        if let Some(node) = name.or(note).or_else(on_card) {
            self.field_to_show = Some(node);
        } else if self.explorer.rename.is_some() {
            crate::explorer::show_rename(self);
        } else {
            panels::show_edit(self);
        }
    }

    pub(crate) fn clear_to_leave(&mut self, then: Option<Leaving>) -> Result<Cleared, HoldRefused> {
        let answered = std::mem::take(&mut self.chat_answered);
        if self.holding.pending() {
            return Err(HoldRefused::Another);
        }
        if self.session.is_none() || self.project.is_none() {
            return Err(HoldRefused::NoProject);
        }
        if self.editing() {
            self.show_open_field();
            return Err(HoldRefused::Editing);
        }
        let refused = self.viewing.is_none() && (panels::refused_description(&self.panels) || !skill_tab::unkept(&self.canvas).is_empty());
        if let Some(then) = then.filter(|_| !answered && !refused && chat_panel::turn_running(self)) {
            let path = self.project.as_ref().map(|p| p.path.clone()).unwrap_or_default();
            self.ask = Some(Ask::StopChat { path, generation: self.session_generation(), then });
            return Err(HoldRefused::ChatRunning);
        }
        if self.viewing.is_none() {
            skill_tab::sync(self, 0.0, true, None);
            if panels::commit_description(self) || !skill_tab::unkept(&self.canvas).is_empty() {
                return Err(HoldRefused::Description);
            }
        }
        self.panels.picker = None;
        self.panels.close_menu();
        Ok(Cleared(()))
    }

    pub(crate) fn go_on_leaving(&mut self, then: Leaving) {
        self.chat_answered = true;
        let done = match then {
            Leaving::View { commit, label } => self.move_to_version(&commit, label),
            Leaving::Restore { commit, saved_at } => self.restore_version(&commit, &saved_at),
            Leaving::Switch(branch) => self.switch_branch(branch),
            Leaving::AskSwitch(branch) => self.ask_switch_branch(branch),
        };
        version_chip::say_refused(self, done.err());
        if done.is_ok() {
            self.versions.details = None;
        }
    }
}
