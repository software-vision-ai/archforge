use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};

use archforge_mof::{ClassId, Obj, PropId, Store, Uuid};
use egui::Rect;

use crate::canvas::View;
use crate::cx::{Ctx, CtxRef};
use crate::explorer::Taken;
use crate::i18n::tr;
use crate::search::Typed;
use crate::ux::{self, Icon, Palette};

pub struct Offer {
    pub key: &'static str,
    pub word: String,
}

pub struct Added {
    pub id: Uuid,
    pub parents: Vec<Uuid>,
}

pub struct Inside {
    pub word: String,
    pub heading: String,
    pub kinds: Vec<(&'static str, String, &'static Icon)>,
    pub refused: Vec<NotInside>,
    pub split: Option<usize>,
}

pub struct NotInside {
    pub key: &'static str,
    pub word: String,
    pub note: String,
    pub why: String,
}

pub struct Entry {
    pub icon: &'static Icon,
    pub order: u8,
    pub label: String,
    pub detail: Detail,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Detail {
    pub kind: String,
    pub way: Vec<String>,
    pub sep: &'static str,
}

impl Detail {
    pub fn new(kind: String, at: String) -> Self {
        Self { kind, way: Some(at).filter(|at| !at.is_empty()).into_iter().collect(), sep: "" }
    }

    pub fn text(&self) -> String {
        self.with(&self.way.join(self.sep))
    }

    pub fn with(&self, way: &str) -> String {
        match (self.kind.as_str(), way) {
            (kind, "") => kind.to_string(),
            ("", way) => way.to_string(),
            (kind, way) => format!("{kind} · {way}"),
        }
    }
}

pub struct Words {
    pub kind: String,
    pub word: String,
    pub this: String,
    pub on_this: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatKind {
    Part,
    Line,
    Own(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Subject {
    pub obj: Option<Obj>,
    pub id: Option<Uuid>,
    pub class: Option<archforge_mof::ClassId>,
    pub name: String,
    pub kind: String,
    pub word: String,
    pub this: String,
    pub on_this: String,
}

impl Subject {
    pub fn of(o: Obj, id: impl Into<Option<Uuid>>, class: impl Into<Option<archforge_mof::ClassId>>, words: Words) -> Subject {
        let Words { kind, word, this, on_this, name } = words;
        Subject { obj: Some(o), id: id.into(), class: class.into(), name, kind, word, this, on_this }
    }
    pub fn root(project: &str) -> Subject {
        Subject {
            obj: None,
            id: None,
            class: None,
            name: project.to_string(),
            kind: tr("Model · the project's root"),
            word: tr("Model"),
            this: tr("This model"),
            on_this: tr("On this model · {n}"),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Removal {
    pub went: Vec<String>,
    pub along: Vec<String>,
    pub after: Option<String>,
    pub handed_up: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Drafts,
    Rows,
    Menus,
    Offers,
}

pub struct Overlaid<'a> {
    pub p: &'a Palette,
    pub r: Rect,
    pub view: View,
    pub d: Obj,
    pub overrides: &'a BTreeMap<Uuid, Rect>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: Uuid,
    pub obj: Obj,
    pub depth: u8,
    pub kind: &'static str,
    pub icon: &'static ux::Icon,
    pub muted: bool,
    pub label: String,
    pub detail: Option<String>,
    pub note: Option<String>,
    pub expandable: bool,
    pub expanded: bool,
    pub draggable: bool,
}

pub struct Tree<'a> {
    store: &'a Store,
    filter: Typed,
    expanded: &'a BTreeSet<Uuid>,
    skills: BTreeMap<Obj, Vec<Obj>>,
    none: Vec<Obj>,
}

impl<'a> Tree<'a> {
    pub fn new(store: &'a Store, filter: &str, expanded: &'a BTreeSet<Uuid>) -> Tree<'a> {
        Tree { store, filter: Typed::trimmed(filter), expanded, skills: skills_by_subject(store), none: Vec::new() }
    }
}

impl Tree<'_> {
    pub fn filtering(&self) -> bool {
        !self.filter.is_empty()
    }

    pub fn matches(&self, label: &str) -> bool {
        self.filter.in_any(&[label])
    }

    pub fn open(&self, obj: Obj) -> bool {
        self.filtering() || self.store.uuid(obj).ok().is_some_and(|id| self.expanded.contains(&id))
    }

    pub fn skills(&self, obj: Obj) -> &[Obj] {
        self.skills.get(&obj).unwrap_or(&self.none)
    }

    pub fn row(&self, obj: Obj, depth: u8, kind: &'static str, icon: &'static ux::Icon, label: String) -> Option<Row> {
        let id = self.store.uuid(obj).ok()?;
        Some(Row { id, obj, depth, kind, icon, muted: false, label, detail: None, note: None, expandable: false, expanded: false, draggable: false })
    }

    pub fn skill_rows(&self, obj: Obj, depth: u8) -> Vec<Row> {
        self.skills(obj)
            .iter()
            .filter_map(|s| {
                let label = archforge_core::skills::name_of(self.store, *s);
                if self.matches(&label) { self.row(*s, depth, "skill", &ux::icons::SKILL, label) } else { None }
            })
            .collect()
    }
}

fn skills_by_subject(store: &Store) -> BTreeMap<Obj, Vec<Obj>> {
    let mut out: BTreeMap<Obj, Vec<Obj>> = BTreeMap::new();
    for s in archforge_core::skills::skills(store) {
        if let Some(subject) = archforge_core::skills::subject_of(store, s) {
            out.entry(subject).or_default().push(s);
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub element: Obj,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid {
    pub found: String,
    pub findings: Vec<Problem>,
    pub total: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Editor {
    pub notation: u16,
    pub card: &'static str,
}

pub type Place = (Option<Uuid>, usize);

pub type OpenEditor = Option<(Place, Option<String>)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FieldEdit {
    pub field: Editor,
    pub over: Option<Over>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Over {
    pub diagram: Option<Uuid>,
    pub selected: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Shell,
    Notation(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuId {
    pub scope: Scope,
    pub key: &'static str,
    pub index: usize,
}

impl MenuId {
    pub const fn shell(key: &'static str) -> MenuId {
        MenuId { scope: Scope::Shell, key, index: 0 }
    }

    pub const fn of(notation: u16, key: &'static str) -> MenuId {
        MenuId { scope: Scope::Notation(notation), key, index: 0 }
    }

    pub const fn at(self, index: usize) -> MenuId {
        MenuId { index, ..self }
    }

    pub fn index_in(self, kind: MenuId) -> Option<usize> {
        (self.scope == kind.scope && self.key == kind.key).then_some(self.index)
    }
}

pub struct EndedText {
    pub text: String,
    pub take: Box<dyn FnOnce(&mut Ctx) -> Result<(), String>>,
}

pub trait NotationUi: Sync {
    fn metamodel(&self) -> u16;

    fn is_top(&self, store: &Store, member: Obj) -> bool;
    fn tree(&self, store: &Store, top: Obj, t: &Tree<'_>) -> Vec<Row>;
    fn offers(&self, store: &Store, selection: Option<Obj>) -> Vec<Offer>;
    fn add(&self, cx: &mut Ctx, key: &str, selection: Option<Obj>) -> Option<Result<Added, String>>;
    fn rename(&self, store: &Store, obj: Obj) -> Option<(&'static str, &'static str)>;
    fn rename_refusal(&self, store: &Store, obj: Obj, name: &str) -> Option<String> {
        let _ = (store, obj, name);
        None
    }
    fn consequences(&self, uis: &[&'static dyn NotationUi], store: &Store, taken: &Taken) -> Vec<String> {
        let _ = (uis, store, taken);
        Vec::new()
    }
    fn inside(&self, store: &Store, obj: Obj) -> Option<Inside> {
        let _ = (store, obj);
        None
    }
    fn add_inside(&self, cx: &mut Ctx, key: &str, obj: Obj) -> Option<Result<Uuid, String>> {
        let _ = (cx, key, obj);
        None
    }
    fn remove_refusal(&self, uis: &[&'static dyn NotationUi], store: &Store, obj: Obj) -> Option<String> {
        let _ = (uis, store, obj);
        None
    }
    fn hands_up(&self, store: &Store, obj: Obj) -> bool {
        let _ = (store, obj);
        false
    }
    fn before_removal(&self, store: &Store, taken: &Taken) -> Removal;
    fn removed_text(&self, what: &str, removal: &Removal) -> String;
    fn drop_refused(&self, store: &Store, dragged: Obj, target: Obj) -> bool {
        let _ = (store, dragged, target);
        false
    }
    fn drop_on(&self, store: &Store, dragged: Obj, target: Obj) -> Option<(&'static str, serde_json::Value)> {
        let _ = (store, dragged, target);
        None
    }
    fn run_drop(&self, cx: &mut Ctx, cmd: &'static str, params: serde_json::Value) -> Result<(), String> {
        crate::panels::run_cx(cx, cmd, params).map(|_| ())
    }
    fn no_skills(&self, store: &Store, obj: Obj) -> Option<String> {
        let _ = (store, obj);
        None
    }
    fn skill_target(&self, kind: ClassId, pattern: &str) -> Option<String> {
        let _ = (kind, pattern);
        None
    }
    fn has_children(&self, store: &Store, obj: Obj) -> bool {
        let _ = (store, obj);
        false
    }
    fn foldable(&self, store: &Store, top: Obj) -> Vec<Obj>;
    fn parents(&self, store: &Store, obj: Obj) -> Vec<Obj>;

    fn entry(&self, store: &Store, obj: Obj) -> Option<Entry>;
    fn shown(&self, store: &Store, obj: Obj) -> Option<Obj> {
        let _ = store;
        Some(obj)
    }

    fn problems(&self, uis: &[&'static dyn NotationUi], store: &Store, at: archforge_engine::Revision, out: &mut Vec<Problem>) {
        let _ = (uis, store, at, out);
    }
    fn problem_holder(&self, store: &Store, obj: Obj) -> Obj {
        let _ = store;
        obj
    }
    fn invalid_stored(&self, store: &Store) -> Option<Invalid> {
        let _ = store;
        None
    }

    fn words(&self, store: &Store, obj: Obj) -> Option<Words>;
    fn words_on(&self, store: &Store, obj: Obj, open: Option<Obj>) -> Option<Words> {
        let _ = open;
        self.words(store, obj)
    }
    fn unnamed(&self, store: &Store, obj: Obj) -> Option<String> {
        let _ = (store, obj);
        None
    }
    fn unnamed_in_full(&self, store: &Store, obj: Obj) -> Option<String> {
        let _ = (store, obj);
        None
    }
    fn place_line(&self, store: &Store, obj: Obj) -> Option<Detail> {
        let _ = (store, obj);
        None
    }
    fn heading(&self, store: &Store, obj: Obj) -> Option<String> {
        let _ = (store, obj);
        None
    }
    fn page(&self, store: &Store, obj: Obj) -> Option<Obj> {
        let _ = store;
        Some(obj)
    }
    fn selection_moved(&self, cx: &mut Ctx, subject: Option<Uuid>) {
        let _ = (cx, subject);
    }
    fn properties_in_place(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32) -> bool {
        let _ = (cx, ui, p, r, y);
        false
    }
    #[allow(clippy::too_many_arguments, reason = "the body is drawn into the panel from its top, for its subject")]
    fn body(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette, r: Rect, y: f32, subject: &Subject);

    fn said(&self, uis: &[&'static dyn NotationUi], reason: &archforge_engine::Reason) -> Option<String> {
        let _ = (uis, reason);
        None
    }
    fn disabled(&self, reason: &str) -> Option<String> {
        let _ = reason;
        None
    }
    fn may_be_unnamed(&self, cmd: &str) -> bool {
        let _ = cmd;
        false
    }

    fn catalogues(&self) -> &'static [crate::i18n::Rows];
    fn created_classes(&self) -> &'static [ClassId];
    fn kind_word(&self, class: ClassId) -> Option<String> {
        let _ = class;
        None
    }
    fn kind_word_by(&self, class: ClassId, prop: PropId, literal: u32) -> Option<String> {
        let _ = (class, prop, literal);
        None
    }
    fn kind_word_incoming(&self, class: ClassId) -> Option<String> {
        let _ = class;
        None
    }
    fn list_heading(&self, class: ClassId) -> Option<String> {
        let _ = class;
        None
    }
    fn a_kind(&self, kind: &str) -> Option<String> {
        let _ = kind;
        None
    }
    fn scope_word(&self, store: &Store, obj: Obj) -> Option<String> {
        let _ = (store, obj);
        None
    }
    fn chat_kind(&self, table: &str) -> Option<ChatKind> {
        let _ = table;
        None
    }
    fn chat_count(&self, kind: &str, n: u64) -> Option<String> {
        let _ = (kind, n);
        None
    }
    fn name_limit(&self) -> usize;
    fn description_limit(&self) -> usize;

    fn canvas_delete(&self, cx: &mut Ctx, shift: bool) -> bool;
    fn line_is_layout(&self, store: &Store, obj: Obj) -> bool {
        let _ = (store, obj);
        false
    }
    fn canvas_keys(&self, cx: &mut Ctx, ui: &egui::Ui) -> bool {
        let _ = (cx, ui);
        false
    }
    fn end_typing(&self, cx: &mut Ctx) -> Option<EndedText> {
        let _ = cx;
        None
    }
    fn end_away_from(&self, cx: &mut Ctx, shown: Option<Uuid>) -> Option<EndedText> {
        let _ = (cx, shown);
        None
    }
    fn canvas_chord(&self, ui: &egui::Ui) -> bool {
        let _ = ui;
        false
    }

    fn canvas_overlay(&self, cx: &mut Ctx, ui: &mut egui::Ui, layer: Layer, on: &Overlaid<'_>);
    fn dialog(&self, cx: &mut Ctx, ui: &mut egui::Ui, p: &Palette) {
        let _ = (cx, ui, p);
    }
    fn resolve_hint(&self) -> Option<String> {
        None
    }
    fn resolve(&self, cx: &mut Ctx, element: Uuid) {
        let _ = (cx, element);
    }

    fn agent(&self, cx: &mut Ctx, egui: &egui::Context, agent: Agent<'_>) -> Option<Result<serde_json::Value, archforge_engine::CommandError>> {
        let _ = (cx, egui, agent);
        None
    }

    fn open_repair(&self, store: &mut Store) {
        let _ = store;
    }

    fn new_state(&self) -> Box<dyn NotationState>;
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Agent<'a> {
    Call { method: &'a str, params: &'a serde_json::Value },
    Frame,
}

pub trait NotationState: Any {
    fn retain_valid(&mut self, store: &Store, canvas: &crate::canvas::State) {
        let _ = (store, canvas);
    }
    fn editing(&self) -> bool {
        false
    }
    fn drawing(&self) -> bool {
        false
    }
    fn unkept(&self, store: &Store) -> bool {
        let _ = store;
        false
    }
    fn open_editors(&self) -> Vec<(Editor, OpenEditor)> {
        Vec::new()
    }
    fn field_edits(&self) -> Vec<FieldEdit> {
        Vec::new()
    }
    fn close_editors(&mut self, menu: &mut Option<MenuId>) {
        let _ = menu;
    }
    fn holding_keys(&self) -> usize {
        0
    }
    fn dialog_open(&self) -> bool {
        false
    }
    fn menu_takes_keys(&self, menu: MenuId) -> bool {
        let _ = menu;
        false
    }
    fn set_aside(&mut self) {}
    fn history_replaced(&mut self) {}
    fn hand_over(&mut self, next: &mut dyn NotationState) {
        let _ = next;
    }
    fn tab_closed(&mut self, diagram: Uuid) {
        let _ = diagram;
    }
    fn canvas_pressed(&mut self) {}
    fn canvas_escape(&mut self) -> bool {
        false
    }
    fn card_draft(&self, store: &Store) -> Option<(Obj, usize, Option<usize>)> {
        let _ = store;
        None
    }
}

pub struct NotationStates(Vec<Box<dyn NotationState>>);

impl NotationStates {
    pub fn new(uis: &[&'static dyn NotationUi]) -> NotationStates {
        NotationStates(uis.iter().map(|ui| ui.new_state()).collect())
    }

    pub fn own<T: NotationState>(&self) -> Option<&T> {
        self.0.iter().find_map(|s| <dyn Any>::downcast_ref::<T>(&**s))
    }

    pub fn own_mut<T: NotationState>(&mut self) -> Option<&mut T> {
        self.0.iter_mut().find_map(|s| <dyn Any>::downcast_mut::<T>(&mut **s))
    }

    pub fn retain_valid(&mut self, store: &Store, canvas: &crate::canvas::State) {
        self.0.iter_mut().for_each(|s| s.retain_valid(store, canvas));
    }

    pub fn editing(&self) -> bool {
        self.0.iter().any(|s| s.editing())
    }

    pub fn drawing(&self) -> bool {
        self.0.iter().any(|s| s.drawing())
    }

    pub fn unkept(&self, store: &Store) -> bool {
        self.0.iter().any(|s| s.unkept(store))
    }

    pub fn open_editors(&self) -> Vec<(Editor, OpenEditor)> {
        self.0.iter().flat_map(|s| s.open_editors()).collect()
    }

    pub fn field_edits(&self) -> Vec<FieldEdit> {
        self.0.iter().flat_map(|s| s.field_edits()).collect()
    }

    pub fn close_editors(&mut self, menu: &mut Option<MenuId>) {
        self.0.iter_mut().for_each(|s| s.close_editors(menu));
    }

    pub fn holds_keys(&self) -> bool {
        self.holding_keys() > 0
    }

    pub fn holding_keys(&self) -> usize {
        self.0.iter().map(|s| s.holding_keys()).sum()
    }

    pub fn dialog_open(&self) -> bool {
        self.0.iter().any(|s| s.dialog_open())
    }

    pub fn menu_takes_keys(&self, menu: Option<MenuId>) -> bool {
        menu.is_some_and(|m| self.0.iter().any(|s| s.menu_takes_keys(m)))
    }

    pub fn set_aside(&mut self) {
        self.0.iter_mut().for_each(|s| s.set_aside());
    }

    pub fn history_replaced(&mut self) {
        self.0.iter_mut().for_each(|s| s.history_replaced());
    }

    pub fn hand_over(&mut self, next: &mut NotationStates) {
        self.0.iter_mut().zip(next.0.iter_mut()).for_each(|(s, n)| s.hand_over(&mut **n));
    }

    pub fn tab_closed(&mut self, diagram: Uuid) {
        self.0.iter_mut().for_each(|s| s.tab_closed(diagram));
    }

    pub fn canvas_pressed(&mut self) {
        self.0.iter_mut().for_each(|s| s.canvas_pressed());
    }

    pub fn canvas_escape(&mut self) -> bool {
        self.0.iter_mut().map(|s| s.canvas_escape()).filter(|ended| *ended).count() > 0
    }

    pub fn card_draft(&self, store: &Store) -> Option<(Obj, usize, Option<usize>)> {
        self.0.iter().find_map(|s| s.card_draft(store))
    }
}

fn concerned<'a>(uis: &'a [&'static dyn NotationUi], store: &'a Store, taken: &'a Taken) -> impl Iterator<Item = &'static dyn NotationUi> + 'a {
    let mut asked = BTreeSet::new();
    let its_own = |ui: &dyn NotationUi| taken.gone.iter().any(|o| store.class_of(*o).is_ok_and(|c| c.metamodel() == ui.metamodel()));
    uis.iter().copied().filter(move |ui| asked.insert(ui.metamodel()) && its_own(*ui))
}

pub fn consequences(uis: &[&'static dyn NotationUi], store: &Store, taken: &Taken) -> Vec<String> {
    concerned(uis, store, taken).flat_map(|ui| ui.consequences(uis, store, taken)).collect()
}

pub fn before_removal(uis: &[&'static dyn NotationUi], store: &Store, taken: &Taken) -> Removal {
    let mut out = Removal::default();
    for said in concerned(uis, store, taken).map(|ui| ui.before_removal(store, taken)) {
        out.went.extend(said.went);
        out.along.extend(said.along);
        out.handed_up.extend(said.handed_up);
        out.after = match (out.after, said.after) {
            (Some(first), Some(next)) => Some(format!("{first} · {next}")),
            (first, next) => first.or(next),
        };
    }
    out
}

pub fn say_after_cx(cx: &mut Ctx, after: Option<String>, lead: &str) {
    let Some(after) = after else { return };
    let undo_label = cx.session.as_ref().and_then(|s| s.undo_label().map(str::to_string));
    let text = match cx.canvas.toast.take() {
        Some(t) if t.until > cx.frames => format!("{} · {after}", t.text),
        _ => format!("{lead} · {after}"),
    };
    cx.canvas.toast = Some(crate::canvas::Toast { text, until: cx.frames.saturating_add(400), undo_label });
}

pub fn of(uis: &[&'static dyn NotationUi], store: &Store, obj: Obj) -> Option<&'static dyn NotationUi> {
    of_class(uis, store.class_of(obj).ok()?)
}

pub fn of_class(uis: &[&'static dyn NotationUi], class: ClassId) -> Option<&'static dyn NotationUi> {
    uis.iter().copied().find(|u| u.metamodel() == class.metamodel())
}

pub fn name_limit(uis: &[&'static dyn NotationUi], store: &Store, obj: Obj) -> usize {
    if store.class_of(obj).ok() == Some(archforge_diagram::DIAGRAM) {
        return archforge_diagram::rules::MAX_NAME;
    }
    of(uis, store, obj).map_or_else(|| longest_name(uis), |ui| ui.name_limit())
}

pub fn name_limit_of_cx(cx: &CtxRef, id: Uuid) -> usize {
    let uis = cx.notation_uis;
    cx.session.as_ref().and_then(|s| s.doc().by_uuid(id).map(|o| name_limit(uis, s.doc(), o))).unwrap_or_else(|| longest_name(uis))
}

pub fn longest_name(uis: &[&'static dyn NotationUi]) -> usize {
    uis.iter().map(|ui| ui.name_limit()).fold(archforge_diagram::rules::MAX_NAME, usize::max)
}

pub fn description_limit(uis: &[&'static dyn NotationUi], store: &Store, obj: Obj) -> usize {
    of(uis, store, obj).map_or_else(|| uis.iter().map(|ui| ui.description_limit()).max().unwrap_or_default(), |ui| ui.description_limit())
}

pub fn label(uis: &[&'static dyn NotationUi], store: &Store, obj: Obj) -> String {
    let own = archforge_core::name_of(store, obj);
    if !own.is_empty() {
        return own;
    }
    let ui = of(uis, store, obj);
    ui.and_then(|u| u.unnamed(store, obj)).or_else(|| ui.and_then(|u| u.words(store, obj)).map(|w| w.word)).unwrap_or_default()
}

pub fn diagram_called(name: &str) -> String {
    if name.is_empty() { tr("Unnamed diagram") } else { name.to_string() }
}

pub fn path_up(store: &Store, of: Obj) -> impl Iterator<Item = Obj> {
    let mut seen = Vec::new();
    let mut at = Some(of);
    std::iter::from_fn(move || {
        let o = at.filter(|o| store.is_alive(*o) && store.class_of(*o).ok() != Some(archforge_core::MODEL) && !seen.contains(o))?;
        seen.push(o);
        at = store.container(o).ok().flatten().map(|(c, _)| c);
        Some(o)
    })
}

pub fn path_names(store: &Store, of: Obj) -> Vec<String> {
    let mut names: Vec<String> = path_up(store, of).map(|o| archforge_core::name_of(store, o)).collect();
    names.reverse();
    names
}

pub fn ends_label(from: &str, to: &str) -> String {
    format!("{from} → {to}")
}

#[cfg(test)]
mod tests {
    use archforge_core::{FOLDER, MODEL, SKILL, model, named_element, skill};
    use archforge_mof::{CompositeSlabs, Value};

    use super::*;

    fn store() -> (Store, [Obj; 2], [Obj; 3]) {
        let mut n = 0u64;
        let ids = Box::new(move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            Uuid::v7(1_761_670_800_000, r)
        });
        let slabs = CompositeSlabs::new().with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default())).unwrap();
        let mut st = Store::new(archforge_core::universe_with(Vec::new()).unwrap(), Box::new(slabs), ids);
        let m = st.create(MODEL).unwrap();
        let named = |st: &mut Store, class, name: &str, list| {
            let o = st.create(class).unwrap();
            st.set(o, named_element::NAME, Value::str(name)).unwrap();
            st.push(m, list, Value::Ref(o)).unwrap();
            o
        };
        let folders = [named(&mut st, FOLDER, "Sales", model::MEMBER), named(&mut st, FOLDER, "Billing", model::MEMBER)];
        let skills = [
            named(&mut st, SKILL, "Review", model::SKILL),
            named(&mut st, SKILL, "Audit", model::SKILL),
            named(&mut st, SKILL, "Style", model::SKILL),
        ];
        for s in &skills[..2] {
            st.set(*s, skill::SUBJECT, Value::Ref(folders[0])).unwrap();
        }
        (st, folders, skills)
    }

    #[test]
    fn a_tree_is_made_with_the_skills_by_subject_the_rows_opened_and_the_filter_trimmed() {
        let (st, [sales, billing], [review, audit, _style]) = store();
        let none = BTreeSet::new();
        let t = Tree::new(&st, "", &none);
        assert!(!t.filtering());
        assert_eq!((t.skills(sales), t.skills(billing)), (&[review, audit][..], &[][..]));
        assert!(!t.open(sales) && !t.open(billing));
        let labels = |t: &Tree<'_>| t.skill_rows(sales, 2).into_iter().map(|r| (r.label, r.kind, r.depth)).collect::<Vec<_>>();
        assert_eq!(labels(&t), [("Review".to_string(), "skill", 2), ("Audit".to_string(), "skill", 2)]);

        let opened = BTreeSet::from([st.uuid(sales).unwrap()]);
        let t = Tree::new(&st, "", &opened);
        assert!(t.open(sales) && !t.open(billing));

        let t = Tree::new(&st, " \u{200B} REV ", &none);
        assert!(t.filtering() && t.open(billing), "a filter opens every row");
        assert_eq!(labels(&t), [("Review".to_string(), "skill", 2)]);
        assert!(!Tree::new(&st, "\u{200B} ", &none).filtering(), "spaces alone are no filter");
        assert!(labels(&Tree::new(&st, "rev iew", &none)).is_empty(), "one piece, not each word apart");
    }
}
