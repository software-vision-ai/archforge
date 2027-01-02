use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::i18n::{fmt, tr};
use archforge_shell_api::kinds::OwnerFace;
use archforge_shell_api::notation_ui::NotationUi;
use archforge_shell_api::panels::{self, PAD, PATH_SEP, ROW, control_cx, focus_ring, run_cx, section_cx, select_element_cx};
use archforge_shell_api::widgets::{egui_id, row_name};
use archforge_uml::boundaries::drawn_inside;
use archforge_uml::use_cases::{self, SubjectProblem};
use egui::{Rect, pos2, vec2};
use serde_json::json;

use crate::uml_choose::{self, Choice, Words};
use crate::uml_related::{Row, row_at};
use crate::uml_state::uml_mut;
use crate::uml_use_case::face;
use crate::uml_use_cases::owner_path;
use crate::ux::{self, Palette, icons, types};

const ID: &str = "workspace.properties.use-case.subject";
const ADD: &str = "workspace.properties.use-case.subject.add";
const ADD_HINT: &str = "Add subject";
const REMOVE_HINT: &str = "Remove subject";
const REMOVE: f32 = 28.0;

fn rows(store: &Store, goal: Obj) -> Vec<Row> {
    let row = |s: Obj| {
        let (id, name, path) = (store.uuid(s).ok()?, archforge_core::name_of(store, s), owner_path(store, s));
        let OwnerFace { icon, word } = face(store, s);
        let said = row_name([name.as_str(), &word, &path.join(PATH_SEP)]);
        Some(Row { id, control: format!("{ID}.{id}"), name, icon, word, under: path, said })
    };
    use_cases::subjects(store, goal).into_iter().filter_map(row).collect()
}

pub(crate) fn section(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, goal: Obj, goal_id: Uuid) -> f32 {
    let Some(rows) = cx.session.as_ref().map(|s| rows(s.doc(), goal)) else { return y };
    let title = fmt(&tr("Subjects · {n}"), &[("n", &rows.len().to_string())]);
    let below = section_cx(cx, ui, p, r, y, &title, Some((ADD, ADD_HINT)));
    if below.is_none() {
        uml_choose::open(cx, Box::new(Offering { goal: goal_id }));
    }
    let mut y = below.unwrap_or(y + 50.0) - 6.0;
    let width = (r.width() - 2.0 * PAD).max(0.0);
    if rows.is_empty() {
        let none = tr("No system offers this use case yet. Add the classes and components that offer it with +.");
        let g = ux::galley_rows(ui.painter(), &none, types::CAPTION, p.text_muted, Some(width), 4);
        let tall = g.size().y;
        ui.painter().galley(pos2(r.left() + PAD, y + 4.0), g, p.text_muted.into());
        y += tall + 14.0;
    }
    let live = panels::going(cx, ui, ID);
    for row in &rows {
        let at = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, row.height()));
        let named = Rect::from_min_max(at.min, pos2(at.right() - REMOVE, at.bottom()));
        if row_at(cx, live.as_ref().unwrap_or(ui), p, named, row).clicked() {
            select_element_cx(cx, row.id);
        }
        if remove_button(cx, ui, p, pos2(at.right() - REMOVE / 2.0, at.top() + ROW / 2.0), row) {
            unlink(cx, goal_id, row.id);
        }
        y = at.bottom();
    }
    cx.registry.reach_past(y);
    y + 10.0
}

fn remove_button(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, mid: egui::Pos2, row: &Row) -> bool {
    let b = Rect::from_center_size(mid, vec2(24.0, 24.0));
    let hint = tr(REMOVE_HINT);
    let resp = control_cx(cx, ui, &format!("{}.remove", row.control), "button", b, true).on_hover_text(&hint).accessible_name(&hint);
    if resp.hovered() {
        ui.painter().rect_filled(b, 6.0, p.border);
    }
    ux::icon_mid(ui.painter(), b.center(), &icons::CLOSE, if resp.hovered() { p.danger } else { p.text_muted });
    focus_ring(ui.painter(), p, b, 6.0, &resp);
    resp.clicked()
}

fn unlink(cx: &mut Ctx, goal: Uuid, subject: Uuid) {
    let depicted = cx.session.as_ref().is_some_and(|s| {
        let ends = s.doc().by_uuid(goal).zip(s.doc().by_uuid(subject));
        ends.is_some_and(|(goal, subject)| !drawn_inside(s.doc(), s.view(), goal, subject).is_empty())
    });
    if depicted {
        return crate::uml_subject_depicted::open(cx, goal, subject);
    }
    let params = json!({ "use_case": goal.to_string(), "subject": subject.to_string() });
    cx.panels.notice = run_cx(cx, "uml.use-case.subject.remove", params).err();
}

pub(crate) fn in_short(goal: Obj, problem: SubjectProblem) -> String {
    use archforge_uml::participations::Problem;
    match problem {
        SubjectProblem::Already => tr("a subject already"),
        SubjectProblem::Associated(Problem::CommonSubject { other, .. }) if other == goal => tr("the use case is associated with itself"),
        SubjectProblem::Associated(_) => tr("offers an associated use case"),
        SubjectProblem::UmlOwn | SubjectProblem::Parameter | SubjectProblem::OffersNone => tr("offers no use cases"),
    }
}

#[derive(Debug)]
struct Offering {
    goal: Uuid,
}

impl Choice for Offering {
    fn id(&self) -> &'static str {
        "workspace.choose-subject"
    }

    fn words(&self, _: &[&'static dyn NotationUi], store: &Store) -> Words {
        let goal = store.by_uuid(self.goal).map(|goal| archforge_core::name_of(store, goal)).unwrap_or_default();
        Words {
            title: tr("Choose a system"),
            line: fmt(&tr("Select a class or component that offers {name}."), &[("name", &goal)]),
            search: tr("Find a system"),
            nothing: tr("The model has no class and no component yet. Add one in Models first."),
            no_match: tr("No class or component matches. Type another name or package."),
            asks: None,
        }
    }

    fn offered(&self, store: &Store) -> Vec<(Obj, Option<String>)> {
        let Some(goal) = store.by_uuid(self.goal) else { return Vec::new() };
        use_cases::subject_candidates(store, goal).into_iter().map(|(o, problem)| (o, problem.map(|why| in_short(goal, why)))).collect()
    }

    fn over(&self, store: &Store) -> Option<String> {
        store.by_uuid(self.goal).is_none().then(|| tr("The use case was removed, so no subject was added."))
    }

    fn chosen(&self, cx: &mut Ctx, id: Uuid) {
        let params = json!({ "use_case": self.goal.to_string(), "subject": id.to_string() });
        cx.panels.notice = run_cx(cx, "uml.use-case.subject.add", params).err();
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.keyboard_back = Some(egui_id(ADD));
        }
    }
}

#[cfg(feature = "snapshot")]
pub(crate) fn texts() -> impl Iterator<Item = &'static str> {
    [ADD_HINT, REMOVE_HINT].into_iter()
}
