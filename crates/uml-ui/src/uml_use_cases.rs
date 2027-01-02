use std::collections::HashMap;

use archforge_mof::{Obj, Store, Uuid};
use archforge_shell_api::cx::Ctx;
use archforge_shell_api::explorer::fresh_name;
use archforge_shell_api::i18n::{fmt, tr, tr_ctx};
use archforge_shell_api::kinds::OwnerFace;
use archforge_shell_api::notation_ui::{Detail, Inside, NotationUi, Row, Subject, Tree};
use archforge_shell_api::owner_names::{Offer, OwnerNames};
use archforge_shell_api::panels::{FIELD, PAD, PATH_SEP, ROW, name_field_cx, path_field_cx, problems_section_cx, section_cx, select_element_cx};
use archforge_shell_api::widgets::row_name;
use archforge_uml::nesting;
use archforge_uml::use_cases::{self, OwnerProblem};
use egui::{Align, Rect, pos2, vec2};
use serde_json::json;

use crate::uml_panel::{OwnerList, OwnerRow, owner_select};
use crate::uml_profiles::made_in_place;
use crate::uml_state::{menus, uml_mut};
use crate::uml_use_case::face;
use crate::ux::{self, Icon, Palette, icons, types};

pub(crate) const KIND: &str = "use-case";
const OWNER_ID: &str = "workspace.properties.use-case.owner";
const SUBJECT_ID: &str = "workspace.properties.use-case.subject";

fn name(store: &Store, o: Obj) -> String {
    archforge_core::name_of(store, o)
}

pub(crate) fn owner_path(store: &Store, o: Obj) -> Vec<String> {
    nesting::owners(store, o).into_iter().map(|owner| name(store, owner)).collect()
}

pub(crate) fn offer() -> (&'static str, String, &'static Icon) {
    (KIND, tr("Use case"), &icons::USE_CASE_DIAGRAM)
}

pub(crate) fn free_name(store: &Store, owner: Obj) -> Option<String> {
    fresh_name("Use case", use_cases::owned(store, owner).into_iter().map(|goal| name(store, goal)), false)
}

pub(crate) fn owner_rows(uis: &[&'static dyn NotationUi], store: &Store, owners: Vec<Obj>) -> Vec<OwnerRow> {
    let names = OwnerNames::read(uis, store, owners, Some(face));
    let row = |offer: &Offer| {
        let face = offer.face.as_ref()?;
        let shown = OwnerFace { icon: face.icon, word: names.word(face).to_string() };
        Some(OwnerRow { id: offer.id, path: names.path(offer), face: Some(shown), why: None })
    };
    names.offers.iter().filter_map(row).collect()
}

fn in_short(problem: OwnerProblem) -> String {
    match problem {
        OwnerProblem::Itself => tr_ctx("use case", "itself"),
        OwnerProblem::Inside => tr("inside it"),
        OwnerProblem::NameTaken(_) => tr("name taken"),
        OwnerProblem::BuiltIn => tr("built-in type"),
        OwnerProblem::OwnsNone | OwnerProblem::UmlOwn | OwnerProblem::Parameter => tr("owns none"),
        OwnerProblem::Strands => tr("profile not applied"),
    }
}

fn offered(uis: &[&'static dyn NotationUi], store: &Store, goal: Obj) -> Vec<OwnerRow> {
    let candidates = use_cases::candidates(store, goal);
    let why: HashMap<Uuid, String> = candidates.iter().filter_map(|(o, problem)| Some((store.uuid(*o).ok()?, in_short((*problem)?)))).collect();
    let rows = owner_rows(uis, store, candidates.into_iter().map(|(o, _)| o).collect());
    let mut rows: Vec<OwnerRow> = rows.into_iter().map(|row| OwnerRow { why: why.get(&row.id).cloned(), ..row }).collect();
    rows.sort_by_key(|row| row.why.is_some());
    rows
}

#[derive(Debug)]
pub struct Owners {
    goal: Uuid,
    pub(crate) list: OwnerList,
}

impl Owners {
    pub(crate) fn keep(self, cx: &mut Ctx) {
        if let Some(uml) = uml_mut(cx.notation_states) {
            uml.goal_owners = Some(self);
        }
    }
}

pub(crate) fn owners(cx: &mut Ctx, goal: Uuid) -> Option<Owners> {
    let session = cx.session.as_ref()?;
    let (store, token) = (session.doc(), session.token());
    let of = store.by_uuid(goal)?;
    let kept = uml_mut(cx.notation_states).and_then(|uml| uml.goal_owners.take()).filter(|kept| kept.goal == goal);
    let mut owners = kept.unwrap_or_else(|| Owners { goal, list: OwnerList::default() });
    owners.list.follow(token, || offered(cx.notation_uis, store, of));
    Some(owners)
}

pub(crate) fn inside(store: &Store, o: Obj) -> Option<Inside> {
    let class = store.class_of(o).ok()?;
    if ![archforge_uml::ACTOR, archforge_uml::COMPONENT, archforge_uml::USE_CASE].contains(&class) {
        return None;
    }
    let word = fmt(&tr("New inside {name}"), &[("name", &name(store, o))]);
    Some(Inside { heading: word.clone(), word, kinds: vec![offer()], refused: Vec::new(), split: None })
}

pub(crate) fn add_inside(cx: &mut Ctx, owner: Obj) -> Option<Result<Uuid, String>> {
    let store = cx.session.as_ref()?.doc();
    let id = store.uuid(owner).ok()?;
    let Some(fresh) = free_name(store, owner) else { return Some(Err(tr("No free name is left"))) };
    Some(made_in_place(cx, "uml.use-case.add", json!({ "owner": id.to_string(), "name": fresh }), fresh))
}

pub(crate) fn goal_rows(store: &Store, goal: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    holder_rows(store, goal, depth, t, (KIND, &icons::USE_CASE_DIAGRAM))
}

fn rows(store: &Store, owner: Obj, depth: u8, t: &Tree<'_>) -> Vec<Row> {
    use_cases::owned(store, owner).into_iter().flat_map(|goal| goal_rows(store, goal, depth, t)).collect()
}

pub(crate) fn holder_rows(store: &Store, o: Obj, depth: u8, t: &Tree<'_>, (kind, icon): (&'static str, &'static Icon)) -> Vec<Row> {
    let held = if t.filtering() || t.open(o) { rows(store, o, depth.saturating_add(1), t) } else { Vec::new() };
    let label = name(store, o);
    if !t.matches(&label) && held.is_empty() {
        return Vec::new();
    }
    let expandable = if t.filtering() { !held.is_empty() } else { !use_cases::owned(store, o).is_empty() };
    let expanded = expandable && t.open(o);
    let mut out: Vec<Row> = t.row(o, depth, kind, icon, label).map(|row| Row { expandable, expanded, draggable: true, ..row }).into_iter().collect();
    if expanded {
        out.extend(held);
    }
    out
}

pub(crate) fn detail(store: &Store, goal: Obj) -> Detail {
    Detail { kind: tr("Use case"), way: owner_path(store, goal), sep: PATH_SEP }
}

struct SubjectRow {
    id: Uuid,
    name: String,
    kind: String,
    icon: &'static Icon,
    path: Vec<String>,
}

fn subject_rows(store: &Store, goal: Obj) -> Vec<SubjectRow> {
    let row = |s: Obj| {
        let OwnerFace { icon, word } = face(store, s);
        Some(SubjectRow { id: store.uuid(s).ok()?, name: name(store, s), kind: word, icon, path: owner_path(store, s) })
    };
    use_cases::subjects(store, goal).into_iter().filter_map(row).collect()
}

pub(crate) fn body(cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject) {
    let (Some(goal), Some(id), Some(store)) = (subject.obj, subject.id, cx.session.as_ref().map(|s| s.doc())) else { return };
    let owner = nesting::owner_of(store, goal);
    let current = owner.and_then(|o| store.uuid(o).ok());
    let alike = owner.map(|o| owner_rows(cx.notation_uis, store, use_cases::owners_called_as(store, o))).unwrap_or_default();
    let shown = alike.into_iter().find(|row| Some(row.id) == current);
    let (path, owner_kind) = shown.map(|row| (row.path.clone(), row.kind().to_string())).unwrap_or_default();
    let subjects = subject_rows(store, goal);
    let at = pos2(r.left() + PAD, y);
    let width = (r.width() - 2.0 * PAD).max(0.0);
    name_field_cx(cx, ui, p, at, width, subject, "uml.use-case.rename", "use_case");
    let below_name = at + vec2(0.0, 17.0 + FIELD + 12.0);
    let field = match cx.looking_only {
        true => path_field_cx(cx, ui, p, below_name, width, OWNER_ID, &tr("Owner"), &owner_kind, &path),
        false => owner_select(cx, ui, p, below_name, width, OWNER_ID, &tr("Owner"), &path, &owner_kind, menus::USE_CASE_OWNER),
    };
    let y = subjects_section(cx, ui, p, r, field.bottom() + 16.0, &subjects);
    let y =
        crate::uml_related::section(cx, ui, p, r, y, goal, &tr("No actor takes part in this use case yet, and no include joins it to another one."));
    problems_section_cx(cx, ui, p, r, y, goal);
    if cx.panels.menu == Some(menus::USE_CASE_OWNER)
        && !cx.looking_only
        && let Some(mut owners) = owners(cx, id)
    {
        let picked = owners.list.menu(cx, ui, p, field, OWNER_ID, current);
        owners.keep(cx);
        if let Some(to) = picked.filter(|to| Some(*to) != current) {
            crate::uml_move_use_case::open(cx, id, to);
        }
    }
}

fn subjects_section(cx: &mut Ctx, ui: &egui::Ui, p: &Palette, r: Rect, y: f32, subjects: &[SubjectRow]) -> f32 {
    let title = fmt(&tr("Subjects · {n}"), &[("n", &subjects.len().to_string())]);
    let mut y = section_cx(cx, ui, p, r, y, &title, None).unwrap_or(y + 50.0) - 6.0;
    let width = (r.width() - 2.0 * PAD).max(0.0);
    if subjects.is_empty() {
        let none = tr("No system offers this use case yet. Its subjects are the classes and components that offer it.");
        let g = ux::galley_rows(ui.painter(), &none, types::CAPTION, p.text_muted, Some(width), 4);
        let tall = g.size().y;
        ui.painter().galley(pos2(r.left() + PAD, y + 4.0), g, p.text_muted.into());
        y += tall + 14.0;
    }
    for s in subjects {
        let row = Rect::from_min_size(pos2(r.left() + PAD, y), vec2(width, ROW));
        let said = row_name([s.name.as_str(), &s.kind, &s.path.join(PATH_SEP)]);
        let resp = crate::uml_objects::placed_row(cx, ui, p, row, &format!("{SUBJECT_ID}.{}", s.id), s.icon, &s.name, (&s.path, Align::Min), &said);
        if resp.on_hover_text(&said).clicked() {
            select_element_cx(cx, s.id);
        }
        y += ROW;
    }
    cx.registry.reach_past(y);
    y + 10.0
}
