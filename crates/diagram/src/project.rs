use std::any::Any;
use std::collections::{BTreeSet, VecDeque};
use std::sync::Arc;

use archforge_core::skills::{SkillHost, TypeNames};
use archforge_engine::{CommandError, CommandSpec, Ctx, Facts, Params, Reason, always, cmd};
use archforge_mof::{ClassId, Invalid, Obj, PropId, Store, Uuid};
use serde_json::{Value as Json, json};

use crate::figure::{Card, Line};
use crate::grid::{Depth, Outline, Rect};
use crate::{DiagramView, LineRole};

pub const DEFAULT_SIZE: (f64, f64) = (160.0, 100.0);

pub fn of_class_problem<N: Notation + ?Sized>(notation: &N, store: &Store, kind: &str, element: Obj) -> Option<String> {
    let class = store.class_of(element).ok();
    let named = class.map(|c| class_words(store, c)).unwrap_or_default();
    (!class.is_some_and(|c| notation.is_of(kind, c))).then(|| format!("{} is not of {}", a_diagram(kind), with_article(&named)))
}

pub fn class_words(store: &Store, class: ClassId) -> String {
    let mut out = String::new();
    for c in store.universe().class_name(class).chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
    }
    out
}

pub fn with_article(what: &str) -> String {
    let vowel = what.starts_with(['a', 'e', 'i', 'o', 'u']) && !["us", "uml"].iter().any(|u| what.starts_with(u));
    let article = if vowel { "an" } else { "a" };
    format!("{article} {what}")
}

pub fn a_diagram(kind: &str) -> String {
    with_article(&format!("{kind} diagram"))
}

pub trait Notation: Send + Sync + 'static {
    fn name(&self) -> &'static str;
    fn metamodel(&self) -> u16;
    fn kinds(&self) -> &'static [&'static str] {
        &[]
    }
    fn types(&self, kind: &str) -> &'static [&'static str] {
        let _ = kind;
        &[]
    }
    fn layout(&self, kind: &str, ty: Option<&str>) -> crate::arrange::Layout {
        let _ = (kind, ty);
        crate::arrange::Layout::Layers
    }
    fn routing(&self, kind: &str) -> crate::Routing {
        let _ = kind;
        crate::Routing::RightAngled
    }
    fn needs_element(&self, kind: &str) -> bool {
        let _ = kind;
        false
    }
    fn is_of(&self, kind: &str, class: ClassId) -> bool {
        let _ = (kind, class);
        false
    }
    fn of_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<String> {
        of_class_problem(self, store, kind, element)
    }
    fn binds_default(&self, kind: &str, class: ClassId) -> bool {
        let _ = (kind, class);
        false
    }
    fn shows(&self, kind: &str, class: ClassId) -> bool {
        let _ = (kind, class);
        false
    }
    fn may_show(&self, store: &Store, diagram: Obj, element: Obj) -> bool {
        let _ = (store, diagram, element);
        true
    }
    fn connects(&self, kind: &str, class: ClassId) -> bool {
        let _ = (kind, class);
        false
    }
    fn line_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<CommandError> {
        let _ = (store, kind, element);
        None
    }
    fn ends(&self, store: &Store, element: Obj) -> Option<(Obj, Obj)> {
        let _ = (store, element);
        None
    }
    fn text_slots(&self, class: ClassId) -> &'static [&'static str] {
        let _ = class;
        &[]
    }
    fn default_size(&self, class: ClassId) -> (f64, f64) {
        let _ = class;
        DEFAULT_SIZE
    }
    fn new_size(&self, store: &Store, element: Obj, diagram: Obj) -> (f64, f64) {
        let _ = diagram;
        store.class_of(element).map_or(DEFAULT_SIZE, |class| self.default_size(class))
    }
    fn card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<Card> {
        let _ = (store, element, diagram);
        None
    }
    fn card_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<Card> {
        let _ = row_lines;
        self.card(store, element, diagram)
    }
    fn card_rows_given_back(&self, store: &Store, element: Obj, diagram: Obj) -> f32 {
        let _ = (store, element, diagram);
        0.0
    }
    fn own_card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<Card> {
        self.card(store, element, diagram)
    }
    fn fitted_size(&self, store: &Store, element: Obj, diagram: Obj) -> Option<(f64, f64)> {
        let _ = (store, element, diagram);
        None
    }
    fn nested_in(&self, store: &Store, element: Obj, diagram: Obj) -> Option<Obj> {
        let _ = (store, element, diagram);
        None
    }
    fn line(&self, store: &Store, element: Obj) -> Option<Line> {
        let _ = (store, element);
        None
    }
    fn line_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<Line> {
        let _ = (diagram, row_lines);
        self.line(store, element)
    }
    fn slot_text(&self, store: &Store, element: Obj, slot: &str) -> String {
        let _ = (store, element, slot);
        String::new()
    }
    fn selects_as(&self, store: &Store, element: Obj) -> Obj {
        let _ = store;
        element
    }
    fn drawn_selected_with(&self, store: &Store, element: Obj) -> Option<Obj> {
        let _ = (store, element);
        None
    }
    fn line_handles(&self, store: &Store, element: Obj) -> bool {
        no_node_shows(store, element)
    }
    fn drawn_as_card(&self, store: &Store, element: Obj) -> bool {
        store.class_of(element).is_ok_and(|class| self.kinds().iter().any(|k| self.shows(k, class)))
    }
    fn depth(&self, store: &Store, element: Obj, diagram: Obj) -> Depth {
        let _ = (store, element, diagram);
        Depth::Front
    }
    fn outline(&self, store: &Store, element: Obj, at: &Rect) -> Option<Outline> {
        let _ = (store, element, at);
        None
    }
    fn is_label(&self, store: &Store, element: Obj) -> bool {
        let _ = (store, element);
        false
    }
    fn line_role(&self, store: &Store, edge: Obj) -> LineRole {
        let _ = (store, edge);
        LineRole::Own
    }
    fn skill_subjects(&self) -> &'static [ClassId] {
        &[]
    }
    fn skill_kinds(&self) -> &'static [(ClassId, &'static str)] {
        &[]
    }
    fn aim_only_kinds(&self) -> &'static [ClassId] {
        &[]
    }
    fn typed_class(&self) -> Option<ClassId> {
        None
    }
    fn type_of(&self, store: &Store, element: Obj) -> TypeNames {
        let _ = (store, element);
        TypeNames::default()
    }
    fn skill_problem(&self, store: &Store, element: Obj) -> Option<&'static str> {
        let _ = (store, element);
        None
    }
    fn remove(&self, store: &mut Store, objs: &[Obj]) -> Result<Removed, CommandError> {
        let _ = (store, objs);
        let notation = self.name();
        Err(CommandError::about("ids", format!("{notation} elements cannot be removed yet")).because(Reason::NotRemovable { notation }))
    }
    fn takes_description(&self, store: &Store, obj: Obj) -> bool {
        let _ = (store, obj);
        false
    }
    fn describe(&self, store: &mut Store, obj: Obj, text: &str) -> Result<(), CommandError> {
        let _ = (store, obj, text);
        let notation = self.name();
        Err(CommandError::about("element", format!("{notation} elements cannot be described yet")).because(Reason::NotDescribable { notation }))
    }
    fn description(&self, store: &Store, obj: Obj) -> String {
        let _ = (store, obj);
        String::new()
    }
    fn open_problems(&self, store: &Store) -> Vec<OpenProblem> {
        let _ = store;
        Vec::new()
    }
    fn open_step(&self, store: &Store) -> Option<OpenStep> {
        let _ = store;
        None
    }
}

fn no_node_shows(store: &Store, element: Obj) -> bool {
    crate::views_of(store, element).2.is_empty()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenProblem {
    pub notation: &'static str,
    pub owner: Option<Obj>,
    pub code: &'static str,
    pub objects: Vec<Obj>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OpenStep {
    pub command: &'static str,
    pub params: Json,
    pub failed: &'static str,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Removed {
    pub gone: usize,
    pub moved_elements: usize,
    pub moved_diagrams: usize,
    pub bindings: usize,
    pub relationships: usize,
}

impl std::ops::AddAssign for Removed {
    fn add_assign(&mut self, other: Removed) {
        self.gone = self.gone.saturating_add(other.gone);
        self.moved_elements = self.moved_elements.saturating_add(other.moved_elements);
        self.moved_diagrams = self.moved_diagrams.saturating_add(other.moved_diagrams);
        self.bindings = self.bindings.saturating_add(other.bindings);
        self.relationships = self.relationships.saturating_add(other.relationships);
    }
}

pub struct Standing {
    bindings: Vec<Obj>,
    relationships: Vec<Obj>,
}

impl Standing {
    pub fn before(store: &Store, relationship: impl Fn(ClassId) -> bool) -> Standing {
        let (mut bindings, mut relationships) = (Vec::new(), Vec::new());
        for o in store.alive() {
            match store.class_of(o) {
                Ok(c) if c == crate::DEFAULT_DIAGRAM_BINDING => bindings.push(o),
                Ok(c) if relationship(c) => relationships.push(o),
                _ => {}
            }
        }
        Standing { bindings, relationships }
    }

    pub fn removed(&self, store: &Store, gone: usize) -> Removed {
        let went = |objs: &[Obj]| objs.iter().filter(|o| !store.is_alive(**o)).count();
        Removed { gone, bindings: went(&self.bindings), relationships: went(&self.relationships), ..Removed::default() }
    }
}

pub const TOKENS_KEPT: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpentToken {
    pub number: u64,
    pub digest: Box<str>,
    pub old: Box<str>,
    pub new: Box<str>,
}

#[derive(Debug, Clone, Default)]
pub struct PreviewTokens {
    last: u64,
    given: VecDeque<(u64, Box<str>)>,
    spent: VecDeque<SpentToken>,
    forgotten: u64,
}

impl PreviewTokens {
    pub fn give(&mut self, digest: &str) -> u64 {
        self.last = self.last.saturating_add(1);
        if self.given.len() >= TOKENS_KEPT {
            self.given.pop_front();
        }
        self.given.push_back((self.last, digest.into()));
        self.last
    }

    pub fn vouches_for(&self, number: u64, digest: &str) -> bool {
        number > self.forgotten && self.given.iter().any(|(n, d)| *n == number && &**d == digest)
    }

    pub fn spend(&mut self, spent: SpentToken) {
        if self.spent.len() >= TOKENS_KEPT
            && let Some(gone) = self.spent.pop_front()
        {
            self.forgotten = self.forgotten.max(gone.number);
        }
        self.spent.push_back(spent);
    }

    pub fn spent(&self, number: u64, digest: &str) -> Option<&SpentToken> {
        self.spent.iter().find(|s| s.number == number && &*s.digest == digest)
    }
}

pub const RESULTS_KEPT: usize = 8;

#[derive(Clone, Default)]
pub struct KeptResult {
    model: (u64, u64),
    results: VecDeque<(Obj, Arc<dyn Any + Send + Sync>)>,
}

impl KeptResult {
    pub fn get<T: Any + Send + Sync>(&self, (history, changes, about): (u64, u64, Obj)) -> Option<Arc<T>> {
        let (_, value) = self.results.iter().find(|(o, _)| *o == about).filter(|_| self.model == (history, changes))?;
        Arc::clone(value).downcast::<T>().ok()
    }

    pub fn keep<T: Any + Send + Sync>(&mut self, (history, changes, about): (u64, u64, Obj), value: Arc<T>) {
        if self.model != (history, changes) {
            self.results.clear();
            self.model = (history, changes);
        }
        if self.results.len() >= RESULTS_KEPT {
            self.results.pop_front();
        }
        self.results.push_back((about, value));
    }
}

#[derive(Clone, Default)]
pub struct ProjectView {
    pub selection: Vec<Obj>,
    pub open_diagram: Option<Obj>,
    pub previews: PreviewTokens,
    pub kept: KeptResult,
    notations: &'static [&'static dyn Notation],
}

impl ProjectView {
    pub fn new(notations: &'static [&'static dyn Notation]) -> ProjectView {
        ProjectView { selection: Vec::new(), open_diagram: None, previews: PreviewTokens::default(), kept: KeptResult::default(), notations }
    }

    pub fn notations(&self) -> &'static [&'static dyn Notation] {
        self.notations
    }

    pub fn of_kind(&self, kind: &str) -> Option<&'static dyn Notation> {
        self.notations.iter().copied().find(|n| n.kinds().contains(&kind))
    }

    pub fn of_class(&self, class: ClassId) -> Option<&'static dyn Notation> {
        self.notations.iter().copied().find(|n| n.metamodel() == class.metamodel())
    }

    pub fn of_element(&self, store: &Store, obj: Obj) -> Option<&'static dyn Notation> {
        store.class_of(obj).ok().and_then(|c| self.of_class(c))
    }

    pub fn selects_as(&self, store: &Store, element: Obj) -> Obj {
        self.of_element(store, element).map_or(element, |n| n.selects_as(store, element))
    }

    pub fn drawn_selected_with(&self, store: &Store, element: Obj) -> Option<Obj> {
        self.of_element(store, element)?.drawn_selected_with(store, element)
    }

    pub fn line_handles(&self, store: &Store, element: Obj) -> bool {
        self.of_element(store, element).map_or_else(|| no_node_shows(store, element), |n| n.line_handles(store, element))
    }

    pub fn drawn_as_card(&self, store: &Store, element: Obj) -> bool {
        self.of_element(store, element).is_some_and(|n| n.drawn_as_card(store, element))
    }

    pub fn node_depth(&self, store: &Store, node: Obj) -> Depth {
        let of = self.node_element(store, node).zip(crate::diagram_of(store, node));
        of.map(|((n, e), d)| n.depth(store, e, d)).unwrap_or_default()
    }

    pub fn node_outline(&self, store: &Store, node: Obj, at: &Rect) -> Option<Outline> {
        self.node_element(store, node).and_then(|(n, e)| n.outline(store, e, at))
    }

    pub fn node_is_label(&self, store: &Store, node: Obj) -> bool {
        self.node_element(store, node).is_some_and(|(n, e)| n.is_label(store, e))
    }

    fn node_element(&self, store: &Store, node: Obj) -> Option<(&'static dyn Notation, Obj)> {
        let element = store.get(node, crate::node::ELEMENT).ok().and_then(|v| v.as_ref())?;
        Some((self.of_element(store, element)?, element))
    }
}

impl PartialEq for ProjectView {
    fn eq(&self, other: &ProjectView) -> bool {
        self.selection == other.selection && self.open_diagram == other.open_diagram && std::ptr::eq(self.notations, other.notations)
    }
}

impl std::fmt::Debug for ProjectView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = self.notations.iter().map(|n| n.name()).collect();
        f.debug_struct("ProjectView")
            .field("selection", &self.selection)
            .field("open_diagram", &self.open_diagram)
            .field("previews", &self.previews)
            .field("notations", &names)
            .finish()
    }
}

impl archforge_engine::View<Store> for ProjectView {
    fn retain_valid(&mut self, doc: &Store) {
        self.selection.retain(|o| doc.is_alive(*o));
        if self.open_diagram.is_some_and(|d| !doc.is_alive(d)) {
            self.open_diagram = None;
        }
    }
}

impl DiagramView for ProjectView {
    fn open_diagram(&self) -> Option<Obj> {
        self.open_diagram
    }

    fn set_open_diagram(&mut self, diagram: Option<Obj>) {
        self.open_diagram = diagram;
    }

    fn selection_mut(&mut self) -> &mut Vec<Obj> {
        &mut self.selection
    }

    fn kinds(&self) -> Vec<&'static str> {
        self.notations.iter().flat_map(|n| n.kinds().iter().copied()).collect()
    }

    fn types(&self, kind: &str) -> &'static [&'static str] {
        self.of_kind(kind).map_or(&[], |n| n.types(kind))
    }

    fn layout(&self, kind: &str, ty: Option<&str>) -> crate::arrange::Layout {
        self.of_kind(kind).map_or(crate::arrange::Layout::Layers, |n| n.layout(kind, ty))
    }

    fn routing(&self, kind: &str) -> crate::Routing {
        self.of_kind(kind).map_or(crate::Routing::RightAngled, |n| n.routing(kind))
    }

    fn home(&self, store: &Store) -> Result<Option<(Obj, PropId)>, String> {
        store
            .alive()
            .find(|o| store.class_of(*o).ok() == Some(archforge_core::MODEL))
            .map(|m| Some((m, archforge_core::model::MEMBER)))
            .ok_or_else(|| "the project has no model root".to_string())
    }

    fn of_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<String> {
        self.of_kind(kind).map_or_else(|| Some(format!("no notation draws {kind} diagrams")), |n| n.of_problem(store, kind, element))
    }

    fn needs_element(&self, kind: &str) -> bool {
        self.of_kind(kind).is_some_and(|n| n.needs_element(kind))
    }

    fn binds_default(&self, kind: &str, class: ClassId) -> bool {
        self.of_kind(kind).is_some_and(|n| n.binds_default(kind, class))
    }

    fn shows(&self, kind: &str, class: ClassId) -> bool {
        self.of_kind(kind).is_some_and(|n| n.shows(kind, class))
    }

    fn may_show(&self, store: &Store, diagram: Obj, element: Obj) -> bool {
        let kind = store.get(diagram, crate::diagram::KIND).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        self.of_kind(&kind).is_some_and(|n| n.may_show(store, diagram, element))
    }

    fn connects(&self, kind: &str, class: ClassId) -> bool {
        self.of_kind(kind).is_some_and(|n| n.connects(kind, class))
    }

    fn line_problem(&self, store: &Store, kind: &str, element: Obj) -> Option<CommandError> {
        self.of_kind(kind)?.line_problem(store, kind, element)
    }

    fn ends(&self, store: &Store, element: Obj) -> Option<(Obj, Obj)> {
        self.of_element(store, element)?.ends(store, element)
    }

    fn text_slots(&self, class: ClassId) -> &'static [&'static str] {
        self.of_class(class).map(|n| n.text_slots(class)).unwrap_or(&[])
    }

    fn default_size(&self, class: ClassId) -> (f64, f64) {
        self.of_class(class).map(|n| n.default_size(class)).unwrap_or(DEFAULT_SIZE)
    }

    fn new_size(&self, store: &Store, element: Obj, diagram: Obj) -> (f64, f64) {
        self.of_element(store, element).map_or(DEFAULT_SIZE, |n| n.new_size(store, element, diagram))
    }

    fn card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<crate::figure::Card> {
        self.of_element(store, element)?.card(store, element, diagram)
    }

    fn card_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<crate::figure::Card> {
        self.of_element(store, element)?.card_on(store, element, diagram, row_lines)
    }

    fn line_on(&self, store: &Store, element: Obj, diagram: Obj, row_lines: bool) -> Option<Line> {
        self.of_element(store, element)?.line_on(store, element, diagram, row_lines)
    }

    fn line_role(&self, store: &Store, edge: Obj) -> LineRole {
        let element = store.get(edge, crate::edge::ELEMENT).ok().and_then(|v| v.as_ref());
        element.and_then(|e| self.of_element(store, e)).map(|n| n.line_role(store, edge)).unwrap_or_default()
    }

    fn card_rows_given_back(&self, store: &Store, element: Obj, diagram: Obj) -> f32 {
        self.of_element(store, element).map_or(0.0, |n| n.card_rows_given_back(store, element, diagram))
    }

    fn own_card(&self, store: &Store, element: Obj, diagram: Obj) -> Option<crate::figure::Card> {
        self.of_element(store, element)?.own_card(store, element, diagram)
    }

    fn fitted_size(&self, store: &Store, element: Obj, diagram: Obj) -> Option<(f64, f64)> {
        self.of_element(store, element)?.fitted_size(store, element, diagram)
    }
}

impl SkillHost for ProjectView {
    fn selection_mut(&mut self) -> &mut Vec<Obj> {
        &mut self.selection
    }

    fn skill_subjects(&self) -> Vec<ClassId> {
        self.notations.iter().flat_map(|n| n.skill_subjects().iter().copied()).chain([crate::DIAGRAM]).collect()
    }

    fn skill_kinds(&self) -> Vec<(ClassId, &'static str)> {
        self.notations.iter().flat_map(|n| n.skill_kinds().iter().copied()).collect()
    }

    fn aim_only_kinds(&self) -> Vec<ClassId> {
        self.notations.iter().flat_map(|n| n.aim_only_kinds().iter().copied()).collect()
    }

    fn typed_classes(&self) -> Vec<ClassId> {
        self.notations.iter().filter_map(|n| n.typed_class()).collect()
    }

    fn type_of(&self, store: &Store, element: Obj) -> TypeNames {
        self.of_element(store, element).map(|n| n.type_of(store, element)).unwrap_or_default()
    }

    fn skill_problem(&self, store: &Store, element: Obj) -> Option<&'static str> {
        self.of_element(store, element)?.skill_problem(store, element)
    }

    fn level_above(&self, store: &Store, element: Obj) -> Option<Obj> {
        if store.class_of(element).ok() != Some(crate::DIAGRAM) {
            return None;
        }
        store
            .get(element, crate::diagram::ELEMENT)
            .ok()
            .and_then(|v| v.as_ref())
            .filter(|o| store.is_alive(*o) && store.class_of(*o).ok() != Some(crate::DIAGRAM) && !store.contains(element, *o))
    }
}

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

fn refuse(key: &str, why: impl Into<String>) -> CommandError {
    CommandError::about(key, why)
}

fn fail(e: Invalid) -> CommandError {
    CommandError::new(e.to_string())
}

fn short(s: &str) -> String {
    s.chars().take(40).collect()
}

pub const ELEMENT: &str = "element";
pub const NOTATION_ELEMENT: &str = "element of a notation";

fn element_in(store: &Store, key: &str, id: &str) -> Result<Obj, CommandError> {
    let refused =
        |said: String| refuse(key, said).because(if id.is_empty() { Reason::IdEmpty { kind: ELEMENT } } else { Reason::NoElement { id: short(id) } });
    let uuid = Uuid::parse(id).ok_or_else(|| refused(format!("{:?} is not an id", short(id))))?;
    store.by_uuid(uuid).filter(|o| store.is_alive(*o)).ok_or_else(|| refused(format!("there is no element {}", short(id))))
}

fn of_no_notation(store: &Store, key: &str, o: Obj, said: String) -> CommandError {
    refuse(key, said).because(Reason::NotA { kind: NOTATION_ELEMENT, name: crate::commands::name_or_id(store, o) })
}

fn id_list(store: &Store, p: &Params, key: &str) -> Result<Vec<Obj>, CommandError> {
    let items = p.get(key).and_then(Json::as_array).map(Vec::as_slice).unwrap_or_default();
    if items.len() > archforge_mof::store::MAX_LIST {
        return Err(refuse(key, format!("at most {} ids", archforge_mof::store::MAX_LIST)));
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(items.len());
    for v in items {
        let id = v.as_str().ok_or_else(|| refuse(key, "every id must be a string").because(Reason::IdsExpected { kind: ELEMENT }))?;
        let obj = element_in(store, key, id)?;
        if !seen.insert(obj) {
            return Err(refuse(key, format!("{id} is listed twice")).because(Reason::NamedTwice { kind: ELEMENT, name: short(id) }));
        }
        out.push(obj);
    }
    Ok(out)
}

fn uuid_of(store: &Store, obj: Obj) -> Result<String, CommandError> {
    store.uuid(obj).map(|u| u.to_string()).map_err(fail)
}

fn has_elements(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.view.of_element(f.doc, o).is_some()) { Ok(()) } else { Err(NO_ELEMENTS) }
}

pub const NO_ELEMENTS: &str = "There is nothing to remove or describe yet.";

fn view_select(ctx: &mut C<'_>, p: &Params) -> R {
    let ids = id_list(ctx.doc, p, "ids")?;
    ctx.view.selection = ids;
    Ok(Json::Null)
}

fn element_remove(ctx: &mut C<'_>, p: &Params) -> R {
    let ids = id_list(ctx.doc, p, "ids")?;
    if ids.is_empty() {
        return Err(refuse("ids", "nothing to remove").because(Reason::TooFew { kind: ELEMENT, min: 1 }));
    }
    let mut by_notation: Vec<Vec<Obj>> = vec![Vec::new(); ctx.view.notations.len()];
    for o in &ids {
        let class = ctx.doc.class_of(*o).map_err(fail)?;
        let Some(at) = ctx.view.notations.iter().position(|n| n.metamodel() == class.metamodel()) else {
            return Err(of_no_notation(ctx.doc, "ids", *o, format!("{} is not an element of a notation", uuid_of(ctx.doc, *o)?)));
        };
        by_notation[at].push(*o);
    }
    let mut removed = Removed::default();
    for (n, objs) in ctx.view.notations.iter().zip(by_notation) {
        let objs: Vec<Obj> = objs.into_iter().filter(|o| ctx.doc.is_alive(*o)).collect();
        if !objs.is_empty() {
            removed += n.remove(ctx.doc, &objs)?;
        }
    }
    Ok(json!({
        "removed": removed.gone,
        "moved_elements": removed.moved_elements,
        "moved_diagrams": removed.moved_diagrams,
        "bindings": removed.bindings,
        "relationships": removed.relationships,
    }))
}

fn element_describe(ctx: &mut C<'_>, p: &Params) -> R {
    let id = p.str("element").unwrap_or_default();
    let o = element_in(ctx.doc, "element", id)?;
    let n = ctx.view.of_element(ctx.doc, o).ok_or_else(|| of_no_notation(ctx.doc, "element", o, format!("{id} is not an element of a notation")))?;
    n.describe(ctx.doc, o, p.str("text").unwrap_or_default())?;
    Ok(json!({ "id": uuid_of(ctx.doc, o)? }))
}

pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(noundo "view.select", "Select", &["View"], None, "ids: array = []; the ids selected", always, view_select),
        cmd!("element.remove", "Remove", &["Edit"], Some("Delete"), "ids: array; the ids of what goes", has_elements, element_remove),
        cmd!(
            "element.describe",
            "Describe",
            &["Edit"],
            None,
            "element: string; the id of an ER element, or of a UML package, classifier, component, actor, use case, attribute, operation, literal or relationship\ntext: string = \"\"; its description, or nothing to clear it",
            has_elements,
            element_describe
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::{a_diagram, with_article};

    #[test]
    fn a_kind_has_the_article_it_is_spoken_with() {
        for (what, said) in [("class", "a class"), ("actor", "an actor"), ("interface", "an interface"), ("use case", "a use case")] {
            assert_eq!(with_article(what), said);
        }
        assert_eq!(["entity", "uml.toy", "toy.class"].map(a_diagram), ["an entity diagram", "a uml.toy diagram", "a toy.class diagram"]);
    }
}
