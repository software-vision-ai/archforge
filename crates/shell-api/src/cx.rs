use std::collections::BTreeMap;

use archforge_diagram::ProjectView;
use archforge_mof::{Obj, Store, Uuid};

use crate::explorer::Delete;
use crate::notation_ui::{NotationStates, NotationUi};
use crate::state::{Explorer, Panel};
use crate::{canvas, menu_bar, panels, widgets};

pub(crate) type Session = archforge_engine::Session<Store, ProjectView>;

pub struct Ctx<'a> {
    pub session: &'a mut Option<Session>,
    pub panels: &'a mut panels::State,
    pub canvas: &'a mut canvas::State,
    pub registry: &'a mut widgets::Registry,
    pub notation_uis: &'static [&'static dyn NotationUi],
    pub notation_states: &'a mut NotationStates,
    pub problems: &'a BTreeMap<Obj, Vec<String>>,
    pub frames: u64,
    pub menu_bar: menu_bar::Hold<'a>,
    pub looking_only: bool,
    pub shown_commit: Option<&'a str>,
    pub requests: Vec<Request>,
}

pub struct CtxRef<'a> {
    pub session: &'a Option<Session>,
    pub canvas: &'a canvas::State,
    pub notation_uis: &'static [&'static dyn NotationUi],
    pub notation_states: &'a NotationStates,
    pub looking_only: bool,
    pub shown_commit: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    ExpandRows(Vec<Uuid>),
    ShowSelected,
    HideVersionDetails,
    ShowPanel(Panel),
    ShowExplorer(Explorer),
    NameInModels(Uuid, String),
    AskDelete(Box<Delete>),
}

impl Ctx<'_> {
    pub fn cx_ref(&self) -> CtxRef<'_> {
        CtxRef {
            session: self.session,
            canvas: self.canvas,
            notation_uis: self.notation_uis,
            notation_states: self.notation_states,
            looking_only: self.looking_only,
            shown_commit: self.shown_commit,
        }
    }
}
