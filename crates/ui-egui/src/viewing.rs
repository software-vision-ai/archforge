use archforge_mof::Uuid;
use archforge_mof::rows::Rows;
use archforge_notations::Session;

use crate::hold::HoldRefused;
use crate::leaving::{Cleared, Leaving};
use crate::{Shell, canvas, diagrams, explorer, panels};

pub(crate) struct Viewing {
    commit: String,
    session: Session,
    written: Option<u64>,
    save_error: Option<String>,
    refused: Option<String>,
    explorer: explorer::State,
    diagrams: diagrams::State,
    canvas: canvas::State,
    panels: panels::State,
    notation_states: crate::notation_ui::NotationStates,
}

impl Viewing {
    pub(crate) fn commit(&self) -> &str {
        &self.commit
    }

    pub(crate) fn unsaved(&self) -> bool {
        self.session.is_dirty() || crate::typing_unkept(Some(&self.session), &self.panels, &self.canvas, &self.notation_states)
    }
}

impl Shell {
    pub fn viewing(&self) -> Option<&str> {
        self.viewing.as_deref().map(Viewing::commit)
    }

    pub(crate) fn current_work(&self) -> Option<&Session> {
        self.viewing.as_ref().map(|v| &v.session).or(self.session.as_ref())
    }

    pub(crate) fn looking_only(&self) -> bool {
        self.viewing.is_some()
    }

    pub(crate) fn version_in_view(&self) -> Option<&str> {
        self.viewing().or_else(|| self.version_being_read())
    }

    pub fn view_version(&mut self, commit: &str) -> Result<(), HoldRefused> {
        if self.viewing.is_some() {
            return Err(HoldRefused::Another);
        }
        self.move_to_version(commit, None)
    }

    pub(crate) fn move_to_version(&mut self, commit: &str, label: Option<String>) -> Result<(), HoldRefused> {
        if self.viewing.is_some() {
            self.clear_to_leave(None)?;
            self.version_list.steps.waiting = None;
            return self.step_to(commit, label);
        }
        let cleared = self.clear_to_leave(Some(Leaving::View { commit: commit.to_string(), label: label.clone() }))?;
        self.read_to_view(commit, cleared)?;
        if let Some(label) = label {
            self.version_list.shown = Some((commit.to_string(), label));
        }
        Ok(())
    }

    pub(crate) fn stepping_from(&self) -> Option<&str> {
        self.loads.wanted_commit().or_else(|| self.viewing())
    }

    pub(crate) fn show_step(&mut self, rows: &Rows, commit: String, label: Option<String>) -> Result<(), String> {
        let mut preview = self.build(rows)?;
        preview.set_read_only(true).map_err(|e| e.to_string())?;
        let Some(viewing) = self.viewing.as_mut() else { return Ok(()) };
        viewing.commit.clone_from(&commit);
        let showing = self.canvas.active;
        (self.explorer, self.diagrams, self.canvas, self.panels) = Default::default();
        let mut fresh = crate::notation_ui::NotationStates::new(self.notation_uis);
        self.notation_states.hand_over(&mut fresh);
        self.notation_states = fresh;
        self.session = Some(preview);
        self.session_replaced();
        self.open_in_version(showing);
        if let Some(label) = label {
            self.version_list.shown = Some((commit, label));
        }
        Ok(())
    }

    fn read_to_view(&mut self, commit: &str, cleared: Cleared) -> Result<(), HoldRefused> {
        let (Some(_), Some(path)) = (&self.services.projects, self.project.as_ref().map(|p| p.path.clone())) else {
            return Err(HoldRefused::NoProject);
        };
        self.begin_hold()?;
        let read = self.read_for_entry(path, commit);
        self.start_replacing(read, None, Some(commit.to_string()), cleared);
        Ok(())
    }

    pub(crate) fn show_version(&mut self, mut preview: Session, commit: String) {
        if let Err(e) = preview.set_read_only(true) {
            self.give_up(Some(e.to_string()));
            return;
        }
        crate::editing::end_away_from(self, None);
        let typed = self.finish_hold();
        let refused = crate::editing::take(self, typed);
        let showing = self.canvas.active;
        let Some(session) = self.session.take() else { return };
        let mut set_aside = std::mem::replace(&mut self.notation_states, crate::notation_ui::NotationStates::new(self.notation_uis));
        set_aside.hand_over(&mut self.notation_states);
        self.viewing = Some(Box::new(Viewing {
            commit,
            session,
            written: self.written.take(),
            save_error: self.save_error.take(),
            refused: refused.clone(),
            explorer: std::mem::take(&mut self.explorer),
            diagrams: std::mem::take(&mut self.diagrams),
            canvas: std::mem::take(&mut self.canvas),
            panels: std::mem::take(&mut self.panels),
            notation_states: set_aside,
        }));
        self.session = Some(preview);
        self.session_replaced();
        self.open_in_version(showing);
        if refused.is_some() {
            self.canvas.notice = refused;
        }
    }

    fn open_in_version(&mut self, showing: Option<Uuid>) {
        let Some(store) = self.session.as_ref().map(Session::doc) else { return };
        let holds = |id: &Uuid| store.by_uuid(*id).is_some_and(|o| store.class_of(o).ok() == Some(archforge_diagram::DIAGRAM));
        let first = || diagrams::rows(store, &self.diagrams, self.kinds).rows.iter().find(|r| r.kind == diagrams::Kind::Diagram).map(|r| r.id);
        if let Some(id) = showing.filter(holds).or_else(first) {
            canvas::open(self, id);
        }
    }

    pub fn back_to_current_work(&mut self) -> bool {
        self.loads.call_off();
        if self.version_in_view().is_some() {
            self.versions.load_failed = None;
        }
        if self.version_being_read().is_some() {
            self.replacing = None;
            self.end_hold();
            return true;
        }
        let Some(v) = self.viewing.take() else { return false };
        let v = *v;
        self.session = Some(v.session);
        self.written = v.written;
        self.save_error = v.save_error;
        self.explorer = v.explorer;
        self.diagrams = v.diagrams;
        let refused = v.refused.filter(|why| self.canvas.notice.as_ref().is_some_and(|said| said.starts_with(why)));
        self.canvas = v.canvas;
        if refused.is_some() {
            self.canvas.notice = refused;
        }
        self.panels = v.panels;
        let mut returning = v.notation_states;
        self.notation_states.hand_over(&mut returning);
        self.notation_states = returning;
        self.session_replaced();
        true
    }

    pub(crate) fn leave_version(&mut self) {
        if self.viewing.is_some() {
            self.back_to_current_work();
        }
    }
}
