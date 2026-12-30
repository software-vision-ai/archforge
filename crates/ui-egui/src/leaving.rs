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
        let (c, e) = (&self.canvas, &self.explorer);
        let canvas = c.rename.is_some() || c.note_edit.is_some() || c.gesture.is_some() || c.minimap_drag.is_some();
        canvas
            || e.rename.is_some()
            || e.dragging.is_some()
            || panels::editing(&self.panels, &self.notation_states)
            || version_chip::dialog_open(self)
    }

    pub(crate) fn show_open_field(&mut self) {
        let on_card = || {
            let store = self.session.as_ref()?.doc();
            let (element, ..) = self.notation_states.card_draft(store)?;
            let d = crate::canvas::drawn_diagram(self)?;
            let node = archforge_diagram::views_of(store, element).2.into_iter().find(|n| archforge_diagram::diagram_of(store, *n) == Some(d))?;
            store.uuid(node).ok()
        };
        let (name, note) = (self.canvas.rename.as_ref().map(|r| r.node), self.canvas.note_edit.as_ref().map(|n| n.node));
        if let Some(node) = name.or(note).or_else(on_card) {
            crate::editing::bring_into_view(self, node, None);
        } else if self.explorer.rename.is_some() {
            crate::explorer::show_rename(self);
        } else if self.panels.name.is_some() || self.notation_states.open_editors().iter().any(|(_, open)| open.is_some()) {
            self.state.show_panel(crate::state::Panel::Properties);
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
        let words = done.err().and_then(|why| version_chip::refused_words(self, why));
        self.canvas.say_refused_step(words);
        if done.is_ok() {
            self.versions.details = None;
        }
    }
}
