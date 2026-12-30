pub mod differences;
#[cfg(feature = "testing")]
pub mod fake;
mod labels;

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use archforge_diagram::default_diagram_binding::{DEFAULT_DIAGRAM, OWNER_ELEMENT};
use archforge_diagram::{DiagramView, Notation, OpenProblem, ProjectView};
use archforge_mof::claims::{Claim, Claims, Listed, Rest};
use archforge_mof::places::{Inside, ListRule, ListRules};
use archforge_mof::rows::{Account, Cell, Halted, Rows};
use archforge_mof::schema::{Junction, Table};
use archforge_mof::{ClassId, CompositeSlabs, Frozen, MetaError, Metamodel, NameKind, PropId, Slabs, Store, Universe, Uuid};
use archforge_uml::limits::{Budget, LimitReached, Limits, Resource, Stopped};

pub struct Part {
    pub name: &'static str,
    pub metamodel: fn() -> Result<Arc<Metamodel>, MetaError>,
    pub index: u16,
    pub slabs: fn() -> Box<dyn Slabs>,
    pub tables: &'static [Table],
    pub junctions: &'static [Junction],
    pub name_kind: fn(ClassId) -> Option<NameKind>,
    pub claims: &'static [Claim],
    pub listed: &'static [Listed],
    pub rests: &'static [Rest],
    pub lists: &'static [(PropId, ListRule)],
    pub shared: &'static [(PropId, PropId)],
    pub leaves: &'static [ClassId],
    pub inside: &'static [Inside],
    pub methods: &'static [archforge_engine::MethodSpec],
}

const ONE_KIND: Option<NameKind> = Some(NameKind::Group(""));

const SHARED: &[Part] = &[
    Part {
        name: "core",
        metamodel: archforge_core::metamodel,
        index: archforge_core::INDEX,
        slabs: || Box::new(archforge_core::CoreSlabs::default()),
        tables: archforge_core::TABLES,
        junctions: archforge_core::JUNCTIONS,
        name_kind: |c| if c == archforge_core::SKILL { None } else { ONE_KIND },
        claims: archforge_core::skills::CLAIMS,
        listed: &[],
        rests: &[],
        lists: archforge_core::lists::LISTS,
        shared: &[],
        leaves: archforge_core::lists::LEAVES,
        inside: &[],
        methods: &[],
    },
    Part {
        name: "diagram",
        metamodel: archforge_diagram::metamodel,
        index: archforge_diagram::INDEX,
        slabs: || Box::new(archforge_diagram::DiagramSlabs::default()),
        tables: archforge_diagram::TABLES,
        junctions: archforge_diagram::JUNCTIONS,
        name_kind: |c| if c == archforge_diagram::DIAGRAM { None } else { ONE_KIND },
        claims: archforge_diagram::claims::CLAIMS,
        listed: archforge_diagram::claims::LISTED,
        rests: &[],
        lists: archforge_diagram::lists::LISTS,
        shared: &[],
        leaves: archforge_diagram::lists::LEAVES,
        inside: &[],
        methods: &[],
    },
];

const ER_AND_UML: &[Part] = &[
    Part {
        // not a diagram kind: the part's name, which is its metamodel's
        name: "er",
        metamodel: archforge_er::metamodel,
        index: archforge_er::INDEX,
        slabs: || Box::new(archforge_er::ErSlabs::default()),
        tables: archforge_er::TABLES,
        junctions: archforge_er::JUNCTIONS,
        name_kind: archforge_er::names::kind,
        claims: archforge_er::claims::CLAIMS,
        listed: &[],
        rests: &[],
        lists: archforge_er::lists::LISTS,
        shared: &[],
        leaves: archforge_er::lists::LEAVES,
        inside: &[],
        methods: &[],
    },
    Part {
        name: "uml",
        metamodel: archforge_uml::metamodel,
        index: archforge_uml::INDEX,
        slabs: || Box::new(archforge_uml::UmlSlabs::default()),
        tables: archforge_uml::TABLES,
        junctions: archforge_uml::JUNCTIONS,
        name_kind: archforge_uml::names::kind,
        claims: archforge_uml::claims::CLAIMS,
        listed: &[],
        rests: archforge_uml::claims::RESTS,
        lists: archforge_uml::lists::LISTS,
        shared: archforge_uml::lists::SHARED,
        leaves: archforge_uml::lists::LEAVES,
        inside: archforge_uml::lists::INSIDE,
        methods: archforge_uml::methods::METHODS,
    },
];

static ER_AND_UML_VIEWS: &[&dyn Notation] = &[&archforge_er::ErNotation, &archforge_uml::UmlNotation];

pub static NOTATIONS: Notations = Notations::new(ER_AND_UML, ER_AND_UML_VIEWS, er_and_uml_commands, Some(archforge_uml::revalidation::commit_check))
    .stored_check(archforge_uml::package_relationships::invalid_stored);

fn er_and_uml_commands() -> Vec<archforge_engine::CommandSpec<Store, ProjectView>> {
    let mut specs = archforge_er::commands::specs();
    specs.extend(archforge_uml::specs());
    specs
}

pub struct Notations {
    parts: &'static [Part],
    notations: &'static [&'static dyn Notation],
    commands: fn() -> Vec<archforge_engine::CommandSpec<Store, ProjectView>>,
    check: Option<archforge_engine::CommitCheck<Store>>,
    stored: Option<StoredCheck>,
}

pub type StoredCheck = fn(&Store) -> Option<Box<archforge_engine::InvalidStoredModel>>;

pub type Session = archforge_engine::Session<Store, ProjectView>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownDiagram {
    pub id: Uuid,
    pub name: String,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownKinds {
    pub diagrams: Vec<UnknownDiagram>,
    pub accepted: Vec<&'static str>,
}

impl fmt::Display for UnknownKinds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(first) = self.diagrams.first() {
            let named = if first.name.is_empty() { String::new() } else { format!("{:?} ", first.name) };
            write!(f, "the diagram {named}({}) is of the kind {:?}, which no notation knows", first.id, first.kind)?;
        }
        let more = self.diagrams.len().saturating_sub(1);
        if more > 0 {
            write!(f, ", and so are {more} more")?;
        }
        write!(f, "; the kinds known are {}", self.accepted.join(", "))
    }
}

impl std::error::Error for UnknownKinds {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    UnknownKinds(UnknownKinds),
    BrokenBindings(Vec<BrokenBinding>),
    Unreadable(String),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::UnknownKinds(e) => e.fmt(f),
            OpenError::BrokenBindings(all) => {
                if let Some(first) = all.first() {
                    first.fmt(f)?;
                }
                match all.len().saturating_sub(1) {
                    0 => Ok(()),
                    more => write!(f, ", and so do {more} more"),
                }
            }
            OpenError::Unreadable(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for OpenError {}

impl From<String> for OpenError {
    fn from(why: String) -> OpenError {
        OpenError::Unreadable(why)
    }
}

impl From<OpenError> for String {
    fn from(e: OpenError) -> String {
        e.to_string()
    }
}

const DIAGRAMS: &str = "diagram_diagram";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingEnd {
    Owner,
    Diagram,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenBinding {
    pub binding: Uuid,
    pub end: BindingEnd,
    pub names: Option<Uuid>,
}

impl fmt::Display for BrokenBinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let end = match self.end {
            BindingEnd::Owner => "owner",
            BindingEnd::Diagram => "default diagram",
        };
        match self.names {
            Some(id) => write!(f, "the default-diagram binding {} names the {end} {id}, which the project does not hold", self.binding),
            None => write!(f, "the default-diagram binding {} names no {end}", self.binding),
        }
    }
}

impl std::error::Error for BrokenBinding {}

pub fn check_bindings_in_rows(rows: &Rows, tables: &[Table]) -> Result<(), Vec<BrokenBinding>> {
    let Some((at, table)) = tables.iter().enumerate().find(|(_, t)| t.class == archforge_diagram::DEFAULT_DIAGRAM_BINDING) else { return Ok(()) };
    let column = |prop| table.columns.iter().position(|c| c.prop == Some(prop));
    let (Some(owner), Some(diagram)) = (column(OWNER_ELEMENT), column(DEFAULT_DIAGRAM)) else { return Ok(()) };
    let id_of = |t: &Table| t.columns.iter().position(|c| c.prop.is_none());
    let named = |row: &[Cell], i: Option<usize>| match i.and_then(|i| row.get(i)) {
        Some(Cell::Id(u)) => Some(*u),
        _ => None,
    };
    let bindings = rows.tables.get(at).map(Vec::as_slice).unwrap_or_default();
    let ends = [(BindingEnd::Owner, owner), (BindingEnd::Diagram, diagram)];
    let wanted: HashSet<Uuid> = bindings.iter().flat_map(|row| ends.map(|(_, i)| named(row, Some(i)))).flatten().collect();
    let held: HashSet<Uuid> = tables
        .iter()
        .zip(&rows.tables)
        .flat_map(|(t, table_rows)| table_rows.iter().filter_map(move |row| named(row, id_of(t))))
        .filter(|u| wanted.contains(u))
        .collect();
    let broken: Vec<BrokenBinding> = bindings
        .iter()
        .filter_map(|row| named(row, id_of(table)).map(|binding| ends.map(|(end, i)| BrokenBinding { binding, end, names: named(row, Some(i)) })))
        .flatten()
        .filter(|b| !b.names.is_some_and(|u| held.contains(&u)))
        .collect();
    if broken.is_empty() { Ok(()) } else { Err(broken) }
}

const FIRST_COUNTER: u64 = 1;

pub struct Opened {
    pub session: Session,
    pub problems: Vec<OpenProblem>,
}

pub(crate) const MARKS: &[archforge_diagram::marked::Mark] =
    &[(archforge_diagram::types::TAG_MARK, |_| true), (archforge_uml::slot_types::TAG_MARK, archforge_uml::slot_types::is_key)];

impl Notations {
    pub const fn new(
        parts: &'static [Part],
        notations: &'static [&'static dyn Notation],
        commands: fn() -> Vec<archforge_engine::CommandSpec<Store, ProjectView>>,
        check: Option<archforge_engine::CommitCheck<Store>>,
    ) -> Notations {
        Notations { parts, notations, commands, check, stored: None }
    }

    pub const fn stored_check(self, check: StoredCheck) -> Notations {
        Notations { stored: Some(check), ..self }
    }

    pub fn invalid_stored(&self, store: &Store) -> Option<Box<archforge_engine::InvalidStoredModel>> {
        self.stored.and_then(|check| check(store))
    }

    pub fn notations(&self) -> &'static [&'static dyn Notation] {
        self.notations
    }

    pub fn parts(&self) -> impl Iterator<Item = &'static Part> {
        SHARED.iter().chain(self.parts)
    }

    pub fn methods(&self) -> impl Iterator<Item = (u16, &'static archforge_engine::MethodSpec)> {
        self.parts().flat_map(|p| p.methods.iter().map(move |m| (p.index, m)))
    }

    pub fn name_kind(&self, class: ClassId) -> Option<NameKind> {
        self.parts().find(|p| p.index == class.metamodel()).map_or(ONE_KIND, |p| (p.name_kind)(class))
    }

    pub fn open_problems(&self, store: &Store) -> Vec<OpenProblem> {
        let own = self.notations.iter().flat_map(|n| n.open_problems(store));
        own.chain(archforge_diagram::types::open_problems(store, &self.view())).collect()
    }

    pub fn open_steps(&self, session: &mut Session) -> Vec<String> {
        let mut failed = Vec::new();
        for notation in self.notations {
            let Some(step) = notation.open_step(session.doc()) else { continue };
            if let Err(e) = session.execute(step.command, &step.params) {
                failed.push(format!("{}: {e}", step.failed));
            }
        }
        failed
    }

    pub fn view(&self) -> ProjectView {
        ProjectView::new(self.notations)
    }

    pub fn kinds(&self) -> Vec<&'static str> {
        self.view().kinds()
    }

    pub fn universe(&self) -> Result<Arc<Universe>, MetaError> {
        let metamodels = self.parts().map(|n| (n.metamodel)()).collect::<Result<Vec<_>, _>>()?;
        Ok(Arc::new(Universe::new(metamodels)?))
    }

    fn slabs(&self) -> Result<CompositeSlabs, String> {
        self.parts().try_fold(CompositeSlabs::new(), |all, n| all.with(n.index, (n.slabs)()))
    }

    pub fn store(&self, ids: Box<dyn FnMut() -> Uuid + Send>) -> Result<Store, String> {
        let universe = self.universe().map_err(|e| e.to_string())?;
        Ok(Store::new(universe, Box::new(self.slabs()?), ids).with_rules(Arc::new(self.list_rules())))
    }

    pub fn storage(&self) -> (Vec<Table>, Vec<Junction>) {
        let tables = self.parts().flat_map(|n| n.tables).copied().collect();
        let junctions = self.parts().flat_map(|n| n.junctions).copied().collect();
        (tables, junctions)
    }

    pub fn claims(&self) -> Claims {
        let classes = self.parts().flat_map(|n| n.tables).map(|t| t.class);
        Claims {
            names: classes.filter_map(|c| Some((c, self.name_kind(c)?))).collect(),
            elements: self.parts().flat_map(|n| n.claims).copied().collect(),
            entries: self.parts().flat_map(|n| n.listed).copied().collect(),
            rests: self.parts().flat_map(|n| n.rests).copied().collect(),
        }
    }

    pub fn list_rules(&self) -> ListRules {
        ListRules::new(
            self.parts().flat_map(|n| n.lists).copied(),
            self.parts().flat_map(|n| n.leaves).copied(),
            self.parts().flat_map(|n| n.inside).copied(),
        )
        .sharing(self.parts().flat_map(|n| n.shared).copied())
    }

    fn known_kinds(&self, diagrams: impl Iterator<Item = UnknownDiagram>) -> Result<(), UnknownKinds> {
        let accepted = self.kinds();
        let diagrams: Vec<UnknownDiagram> = diagrams.filter(|d| !accepted.contains(&d.kind.as_str())).collect();
        if diagrams.is_empty() {
            return Ok(());
        }
        Err(UnknownKinds { diagrams, accepted })
    }

    pub fn check_kinds(&self, store: &Store) -> Result<(), UnknownKinds> {
        let text = |d, prop| store.get(d, prop).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        self.known_kinds(store.alive().filter(|o| store.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM)).map(|d| UnknownDiagram {
            id: store.uuid(d).unwrap_or(Uuid([0; 16])),
            name: text(d, archforge_diagram::diagram::NAME),
            kind: text(d, archforge_diagram::diagram::KIND),
        }))
    }

    pub fn check_kinds_in_rows(&self, rows: &Rows, tables: &[Table]) -> Result<(), UnknownKinds> {
        let Some((at, table)) = tables.iter().enumerate().find(|(_, t)| t.name == DIAGRAMS) else { return Ok(()) };
        let column = |name: &str| table.columns.iter().position(|c| c.name == name);
        let (id, name, kind) = (column("id"), column("name"), column("kind"));
        let text = |row: &[Cell], at: Option<usize>| match at.and_then(|i| row.get(i)) {
            Some(Cell::Text(t)) => t.to_string(),
            _ => String::new(),
        };
        self.known_kinds(rows.tables.get(at).into_iter().flatten().map(|row| UnknownDiagram {
            id: match id.and_then(|i| row.get(i)) {
                Some(Cell::Id(u)) => *u,
                _ => Uuid([0; 16]),
            },
            name: text(row, name),
            kind: text(row, kind),
        }))
    }

    pub fn registry(&self) -> Result<Arc<archforge_engine::Registry<Store, ProjectView>>, String> {
        match self.check {
            Some(check) => archforge_engine::Registry::with_commit_check(self.specs(), check),
            None => archforge_engine::Registry::new(self.specs()),
        }
    }

    pub fn registry_checked(
        &self,
        check: archforge_engine::CommitCheck<Store>,
    ) -> Result<Arc<archforge_engine::Registry<Store, ProjectView>>, String> {
        archforge_engine::Registry::with_commit_check(self.specs(), check)
    }

    fn specs(&self) -> Vec<archforge_engine::CommandSpec<Store, ProjectView>> {
        let mut specs = archforge_engine::cmd::edit::specs();
        specs.extend(archforge_diagram::project::specs());
        specs.extend((self.commands)());
        specs.extend(archforge_diagram::commands::specs::<ProjectView>());
        specs.extend(archforge_core::skills::specs::<ProjectView>());
        specs
    }

    pub fn new_project_session(&self, name: &str, ids: Box<dyn FnMut() -> Uuid + Send>) -> Result<Session, String> {
        let registry = self.registry()?;
        let mut st = self.store(ids)?;
        let model = st.create(archforge_core::MODEL).map_err(|e| e.to_string())?;
        st.set(model, archforge_core::named_element::NAME, archforge_mof::Value::str(name)).map_err(|e| e.to_string())?;
        Ok(Session::with_view(registry, st, FIRST_COUNTER, archforge_engine::Options::default(), self.view()))
    }

    pub fn session_from_rows(&self, rows: &archforge_mof::rows::Rows, ids: Box<dyn FnMut() -> Uuid + Send>) -> Result<Session, OpenError> {
        self.session_from_rows_repaired(rows, ids, |_| {})
    }

    pub fn session_from_rows_repaired(
        &self,
        rows: &archforge_mof::rows::Rows,
        ids: Box<dyn FnMut() -> Uuid + Send>,
        repair: impl FnOnce(&mut Store),
    ) -> Result<Session, OpenError> {
        self.session_from_rows_diagnosed(rows, ids, repair).map(|opened| opened.session)
    }

    pub fn session_from_rows_diagnosed(
        &self,
        rows: &archforge_mof::rows::Rows,
        ids: Box<dyn FnMut() -> Uuid + Send>,
        repair: impl FnOnce(&mut Store),
    ) -> Result<Opened, OpenError> {
        let registry = self.registry()?;
        let (tables, junctions) = self.storage();
        self.check_kinds_in_rows(rows, &tables).map_err(OpenError::UnknownKinds)?;
        check_bindings_in_rows(rows, &tables).map_err(OpenError::BrokenBindings)?;
        let rows = archforge_diagram::marked::mended(rows, &tables, &junctions, MARKS);
        let mut st = archforge_mof::rows::restore_into_empty(self.store(ids)?, &rows, &tables, &junctions).map_err(|e| e.to_string())?;
        let bound = |st: &Store| {
            let end = |b, prop| st.get(b, prop).ok().and_then(|v| v.as_ref()).and_then(|o| st.uuid(o).ok());
            let mut all: Vec<_> = archforge_diagram::defaults::bindings(st)
                .into_iter()
                .map(|b| (st.uuid(b).ok(), end(b, OWNER_ELEMENT), end(b, DEFAULT_DIAGRAM)))
                .collect();
            all.sort();
            all
        };
        let stored = bound(&st);
        repair(&mut st);
        self.check_kinds(&st).map_err(OpenError::UnknownKinds)?;
        if bound(&st) != stored {
            return Err(OpenError::Unreadable("the repair as the project opened changed a default-diagram binding".into()));
        }
        if let Some(problem) = st.first_problem_by(|class| self.name_kind(class)) {
            return Err(format!("the model does not hold together: {problem:?}").into());
        }
        if let Some(problem) = archforge_core::skills::first_duplicate(&st) {
            return Err(format!("the model does not hold together: {problem:?}").into());
        }
        if !st.alive().any(|o| st.class_of(o).ok() == Some(archforge_core::MODEL)) {
            return Err(OpenError::Unreadable("the project has no model root".into()));
        }
        let problems = self.open_problems(&st);
        let invalid = self.invalid_stored(&st);
        let mut session = Session::with_view(registry, st, FIRST_COUNTER, archforge_engine::Options::default(), self.view());
        session.mark_saved().map_err(|e| e.to_string())?;
        if let Some(why) = invalid {
            session.mark_invalid(archforge_engine::Reason::InvalidStoredModel(why));
        }
        Ok(Opened { session, problems })
    }
}

pub fn freeze_within(store: &Store, limits: &Limits) -> Result<Frozen, LimitReached> {
    limits.check(Resource::SnapshotRecords, u64::try_from(store.len()).unwrap_or(u64::MAX))?;
    Ok(store.freeze())
}

#[derive(Debug, Clone, PartialEq)]
pub enum SnapshotError {
    Stopped(Stopped),
    Unbuildable(String),
}

impl From<LimitReached> for SnapshotError {
    fn from(limit: LimitReached) -> SnapshotError {
        SnapshotError::Stopped(Stopped::Limit(limit))
    }
}

impl From<String> for SnapshotError {
    fn from(why: String) -> SnapshotError {
        SnapshotError::Unbuildable(why)
    }
}

impl Notations {
    pub fn store_from_frozen(&self, frozen: &Frozen, limits: &Limits, budget: &mut Budget<'_>) -> Result<Store, SnapshotError> {
        let (tables, junctions) = self.storage();
        let caps = Account { references: limits.snapshot_references, bytes: limits.snapshot_bytes };
        let counted = frozen.account(&tables, &junctions, caps).map_err(|e| e.to_string())?;
        limits.check(Resource::SnapshotReferences, counted.references)?;
        limits.check(Resource::SnapshotBytes, counted.bytes)?;
        let rows = frozen.rows(&tables, &junctions).map_err(|e| e.to_string())?;
        let empty = self.store(Box::new(|| Uuid([0; 16])))?;
        archforge_mof::rows::restore_into_empty_ticked(empty, &rows, &tables, &junctions, || budget.tick(1)).map_err(|halted| match halted {
            Halted::Stopped(stopped) => SnapshotError::Stopped(stopped),
            Halted::Refused(refusal) => SnapshotError::Unbuildable(refusal.to_string()),
        })
    }
}
