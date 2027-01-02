use std::sync::Arc;

use archforge_diagram::{ProjectView, Rect as Figure};
use archforge_engine::Revision;
use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::panels::FIELD;
use archforge_shell_api::widgets::{self, egui_id};
use archforge_uml::USE_CASE_SIZE;
use archforge_uml::boundaries::Boundaries;
use archforge_uml::contexts::all_systems;
use egui::{Pos2, Rect, Sense, vec2};

use crate::uml_panel::{OwnerList, OwnerRow, owner_select};
use crate::uml_state::menus;
use crate::uml_use_cases::owner_rows;
use crate::ux::{self, Colour, Palette, types};

pub(crate) const SUBJECT: &str = "workspace.new-use-case.subject";
const SAID: &str = "workspace.new-use-case.subject.said";
const NO_SUBJECT: Uuid = Uuid([0; 16]);
const STEP: f32 = 62.0;
const ABOVE_SAID: f32 = 14.0;

#[derive(Debug, Clone, PartialEq, Eq)]
struct System {
    id: Uuid,
    name: String,
}

impl System {
    fn read(store: &Store, o: Obj) -> Option<System> {
        Some(System { id: store.uuid(o).ok()?, name: archforge_core::name_of(store, o) })
    }

    fn again(&self, store: &Store) -> Option<System> {
        System::read(store, store.by_uuid(self.id)?)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Picked {
    #[default]
    None,
    System(System),
    Removed {
        called: String,
    },
}

#[derive(Debug, Default)]
pub(crate) struct NewSubject {
    read_for: Option<Revision>,
    boundaries: Boundaries,
    systems: OwnerList,
    proposed: Option<System>,
    around: Option<System>,
    picked: Picked,
}

pub(crate) struct Said {
    words: String,
    ink: Colour,
    drawn: Arc<egui::Galley>,
}

impl Said {
    pub(crate) fn height(&self) -> f32 {
        STEP + ABOVE_SAID + self.drawn.size().y
    }
}

impl NewSubject {
    pub(crate) fn follow(&mut self, uis: &[&'static dyn NotationUi], store: &Store, view: &ProjectView, d: Obj, at: (f64, f64), token: Revision) {
        if self.read_for != Some(token) {
            self.boundaries = Boundaries::drawn(store, view, d);
            let (width, height) = USE_CASE_SIZE;
            let around = self.boundaries.around(&Figure::new(at.0 - width / 2.0, at.1 - height / 2.0, width, height));
            self.around = around.and_then(|boundary| System::read(store, boundary.system));
            self.proposed = match (&self.proposed, self.read_for) {
                (_, None) => self.around.clone(),
                (Some(was), Some(_)) => was.again(store).or_else(|| Some(was.clone())),
                (None, Some(_)) => None,
            };
            if let Picked::System(system) = &self.picked {
                self.picked = system.again(store).map_or_else(|| Picked::Removed { called: system.name.clone() }, Picked::System);
            }
            self.read_for = Some(token);
        }
        let around = self.around.as_ref().map(|system| system.id);
        self.systems.follow(token, || offered(uis, store, around));
    }

    pub(crate) fn subject(&self) -> Option<Uuid> {
        match (&self.around, &self.picked) {
            (Some(system), _) | (None, Picked::System(system)) => Some(system.id),
            (None, Picked::None | Picked::Removed { .. }) => None,
        }
    }

    pub(crate) fn settled(&self, figure: Figure) -> Figure {
        self.boundaries.settled(figure)
    }

    fn lost(&self) -> Option<String> {
        let left = self.proposed.as_ref().filter(|was| self.around.as_ref().is_none_or(|now| now.id != was.id));
        if let Some(System { name, .. }) = left {
            return Some(fmt(&tr("{name} is no longer the system around this place."), &[("name", name)]));
        }
        match &self.picked {
            Picked::Removed { called } if self.around.is_none() => Some(fmt(&tr("{name} was removed."), &[("name", called)])),
            _ => None,
        }
    }

    pub(crate) fn said(&self, ui: &egui::Ui, p: &Palette, width: f32, room: f32) -> Said {
        let stands = match &self.around {
            Some(System { name, .. }) => fmt(&tr("The goal will be placed inside {name}."), &[("name", name)]),
            None => tr("The goal will be placed outside the boundaries."),
        };
        let lost = self.lost();
        let ink = if lost.is_some() { p.danger } else { p.text_secondary };
        let words = lost.into_iter().chain([stands]).collect::<Vec<_>>().join(" ");
        let set = |rows| ux::galley_rows(ui.painter(), &words, types::SMALL, ink, Some(width), rows);
        let rows = ((room - STEP - ABOVE_SAID) / set(1).size().y.max(1.0)).floor().max(1.0) as usize;
        Said { drawn: set(rows), ink, words }
    }

    pub(crate) fn draw(&self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, at: Pos2, width: f32, said: Said) -> Rect {
        let row = self.systems.row(self.subject().unwrap_or(NO_SUBJECT));
        let (path, kind) = row.map(|row| (row.path.as_slice(), row.kind())).unwrap_or_default();
        let field = owner_select(cx, ui, p, at, width, SUBJECT, &tr("Subject"), path, kind, menus::NEW_USE_CASE_SUBJECT);
        let Said { words, ink, drawn } = said;
        let r = Rect::from_min_size(at + vec2(0.0, 17.0 + FIELD + ABOVE_SAID), drawn.size());
        if drawn.elided {
            ui.interact(r, egui_id(SAID), Sense::hover()).on_hover_text(&words);
        }
        ui.painter().galley(r.min, drawn, ink.into());
        widgets::announce(ui, cx.registry, SAID, r, &words);
        field
    }

    pub(crate) fn menu(&mut self, cx: &mut Ctx, ui: &egui::Ui, p: &Palette, field: Rect) {
        if cx.panels.menu != Some(menus::NEW_USE_CASE_SUBJECT) {
            return;
        }
        let Some(id) = self.systems.menu(cx, ui, p, field, SUBJECT, Some(self.subject().unwrap_or(NO_SUBJECT))) else { return };
        let Some(row) = self.systems.row(id).filter(|row| row.why.is_none()) else {
            cx.panels.menu = Some(menus::NEW_USE_CASE_SUBJECT);
            return;
        };
        self.proposed.clone_from(&self.around);
        self.picked = match row.path.last() {
            Some(name) if id != NO_SUBJECT => Picked::System(System { id, name: name.clone() }),
            _ => Picked::None,
        };
        ui.ctx().request_repaint();
    }
}

fn offered(uis: &[&'static dyn NotationUi], store: &Store, around: Option<Uuid>) -> Vec<OwnerRow> {
    let none = OwnerRow { id: NO_SUBJECT, path: vec![tr("No subject")], face: None, why: around.map(|_| tr("the goal is in a system")) };
    let why = |id: Uuid| around.filter(|around| *around != id).map(|_| tr("the goal is in another system"));
    let systems = owner_rows(uis, store, all_systems(store)).into_iter().map(|row| OwnerRow { why: why(row.id), ..row });
    let mut rows: Vec<OwnerRow> = [none].into_iter().chain(systems).collect();
    rows.sort_by_key(|row| row.why.is_some());
    rows
}
