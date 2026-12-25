//! The notations a project holds, composed ([`Notations`]): each metamodel brings its slabs and the
//! tables its objects are stored in ([`Part`]), each notation its diagrams, skills and element hooks
//! and its own commands, and a project is made from the composition, so one store, one database, one
//! view and one command table hold its notations side by side. The composition is a value: the app
//! and the command-line tool hand [`NOTATIONS`], ER's and UML's, to what makes projects (the shell,
//! the host, the agent's tools), which name no notation for it, and the shell's tests hand it one of
//! their own. Pure: builds for the portable target.

pub mod differences;
// A fake notation for the tests of what holds notations without naming one (ADR 0005); never shipped.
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

/// What a metamodel brings to a project's store.
pub struct Part {
    /// Its name, for messages.
    pub name: &'static str,
    pub metamodel: fn() -> Result<Arc<Metamodel>, MetaError>,
    /// The metamodel's index, and its objects' slabs, fresh.
    pub index: u16,
    pub slabs: fn() -> Box<dyn Slabs>,
    /// The tables and list tables its objects are stored in.
    pub tables: &'static [Table],
    pub junctions: &'static [Junction],
    /// The kind each of its classes is told apart within by name, among its owner's elements, for
    /// the check a project gets as it opens ([`Notations::name_kind`]); none for names that never clash
    /// there.
    pub name_kind: fn(ClassId) -> Option<NameKind>,
    /// What else may exist once among its elements, and among the entries of its lists, for the
    /// tables to refuse a merge that brings two ([`Notations::claims`]).
    pub claims: &'static [Claim],
    pub listed: &'static [Listed],
    /// What its elements rest on, for the tables to refuse a merge that would leave one without it as
    /// it was ([`Notations::claims`]).
    pub rests: &'static [Rest],
    /// What two branches may do to each of its lists its commands write, the lists that share the
    /// mark of another, the classes whose elements never stand inside anything they hold in a list,
    /// and what counts as inside what names it ([`Notations::list_rules`]).
    pub lists: &'static [(PropId, ListRule)],
    pub shared: &'static [(PropId, PropId)],
    pub leaves: &'static [ClassId],
    pub inside: &'static [Inside],
    /// The control methods its notation answers through the shell's agent hook (ADR 0006), listed
    /// beside its command table, so the command-line tool offers them before Archforge runs and
    /// the shell finds the notation of a method by this list; none for a part that answers none.
    pub methods: &'static [archforge_engine::MethodSpec],
}

/// One kind for every named element of a notation: two named alike in one owner always clash.
const ONE_KIND: Option<NameKind> = Some(NameKind::Group(""));

/// What every project holds before its notations: the shared core and the diagrams. Their tables
/// are stored first, then the notations' in the order of [`Notations::new`]'s parts, so a metamodel
/// joins at the end.
const SHARED: &[Part] = &[
    Part {
        name: "core",
        metamodel: archforge_core::metamodel,
        index: archforge_core::INDEX,
        slabs: || Box::new(archforge_core::CoreSlabs::default()),
        tables: archforge_core::TABLES,
        junctions: archforge_core::JUNCTIONS,
        // Skills share the model's one list but are named uniquely per subject, by their own rule
        // (`archforge_core::skills::first_duplicate`).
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
        // A diagram's name is a label: two diagrams may be named alike, as `diagram.add`, `diagram.rename`
        // and a package's own diagram, named like its package, let them be (AR-208).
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

/// What ER's and UML's metamodels bring to a project's store, in the order their tables are stored.
const ER_AND_UML: &[Part] = &[
    Part {
        // not a diagram kind: the part's name, which is its metamodel's
        name: "er",
        metamodel: archforge_er::metamodel,
        index: archforge_er::INDEX,
        slabs: || Box::new(archforge_er::ErSlabs::default()),
        tables: archforge_er::TABLES,
        junctions: archforge_er::JUNCTIONS,
        // ER's own rule, the one its commands ask too (AR-209).
        name_kind: archforge_er::names::kind,
        claims: archforge_er::claims::CLAIMS,
        listed: &[],
        rests: &[],
        lists: archforge_er::lists::LISTS,
        shared: &[],
        leaves: archforge_er::lists::LEAVES,
        inside: &[],
        // ER answers no control method of its own.
        methods: &[],
    },
    Part {
        name: "uml",
        metamodel: archforge_uml::metamodel,
        index: archforge_uml::INDEX,
        slabs: || Box::new(archforge_uml::UmlSlabs::default()),
        tables: archforge_uml::TABLES,
        junctions: archforge_uml::JUNCTIONS,
        // UML's own rule, the one its commands ask too.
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

/// The notations a project's view asks about their diagrams and elements, ER's and UML's.
static ER_AND_UML_VIEWS: &[&dyn Notation] = &[&archforge_er::ErNotation, &archforge_uml::UmlNotation];

/// The notations the product ships, ER and UML: the composition the app and the command-line tool
/// hand to what makes projects, every change checked against the UML merges it affects
/// ([`archforge_uml::revalidation::commit_check`]) and every model opened against UML's stored
/// merges ([`archforge_uml::package_relationships::invalid_stored`]); ER has no check of its own.
pub static NOTATIONS: Notations = Notations::new(ER_AND_UML, ER_AND_UML_VIEWS, er_and_uml_commands, Some(archforge_uml::revalidation::commit_check))
    .stored_check(archforge_uml::package_relationships::invalid_stored);

/// ER's and UML's own commands, in the order the command table lists them.
fn er_and_uml_commands() -> Vec<archforge_engine::CommandSpec<Store, ProjectView>> {
    let mut specs = archforge_er::commands::specs();
    specs.extend(archforge_uml::commands::specs());
    specs.extend(archforge_uml::members::specs());
    specs.extend(archforge_uml::relations::specs());
    specs.extend(archforge_uml::package_relationships::specs());
    specs.extend(archforge_uml::constraints::specs());
    specs.extend(archforge_uml::generalization_sets::specs());
    specs.extend(archforge_uml::qualifiers::specs());
    specs.extend(archforge_uml::nary::specs());
    specs.extend(archforge_uml::nesting::specs());
    specs.extend(archforge_uml::templates::specs());
    specs.extend(archforge_uml::profiles::specs());
    specs.extend(archforge_uml::bindings::specs());
    specs.extend(archforge_uml::applications::specs());
    specs.extend(archforge_uml::objects::specs());
    specs.extend(archforge_uml::object_findings::specs());
    specs.extend(archforge_uml::slots::specs());
    specs.extend(archforge_uml::links::specs());
    specs
}

/// The notations a project holds, composed: what their metamodels bring to its store and tables
/// (after the shared core's and the diagrams'), the notations its view asks about their diagrams
/// and elements, and their own commands. Every project is made from one, so one store, one
/// database, one view and one command table hold them side by side.
pub struct Notations {
    /// What each notation's metamodel brings, in the order its tables are stored.
    parts: &'static [Part],
    /// The notations the view asks, in the order their kinds are listed.
    notations: &'static [&'static dyn Notation],
    /// The notations' own commands, listed between the shared element commands and the diagrams'.
    commands: fn() -> Vec<archforge_engine::CommandSpec<Store, ProjectView>>,
    /// The check every change of a project passes as it is about to be kept, when the notations
    /// have one.
    check: Option<archforge_engine::CommitCheck<Store>>,
    /// The check a model passes as it opens, when the notations have one ([`StoredCheck`]).
    stored: Option<StoredCheck>,
}

/// What a model breaks, as it opens, of the rules no edit can break, which marks its session an
/// invalid stored model ([`archforge_engine::Session::mark_invalid`]); none when it keeps them.
pub type StoredCheck = fn(&Store) -> Option<Box<archforge_engine::InvalidStoredModel>>;

/// A project's session: its store, the view and the commands.
pub type Session = archforge_engine::Session<Store, ProjectView>;

/// A diagram of a kind no notation of the project knows, such as one an earlier version stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownDiagram {
    /// Its id (nil when the rows hold none), and its name, empty when it has none or the rows
    /// checked do not hold it.
    pub id: Uuid,
    pub name: String,
    /// Its kind as stored, empty for none.
    pub kind: String,
}

/// Why a model is refused as it opens: it holds diagrams of kinds no notation knows. It is never
/// shown in part or under another kind, and nothing in it is migrated, renamed or removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownKinds {
    /// Every such diagram, in the order read; never empty.
    pub diagrams: Vec<UnknownDiagram>,
    /// The kinds the project's notations know, in their order.
    pub accepted: Vec<&'static str>,
}

impl fmt::Display for UnknownKinds {
    /// The reason in English, naming the first diagram; a screen words it through `tr`.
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

/// Why a project's rows do not open as a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenError {
    /// Diagrams of kinds no notation knows: refused before anything is built from the rows.
    UnknownKinds(UnknownKinds),
    /// Default-diagram bindings that name nothing the project holds: refused before anything is
    /// built from the rows, never cleared or replaced. Never empty.
    BrokenBindings(Vec<BrokenBinding>),
    /// Any other reason, in English as the store gives it.
    Unreadable(String),
}

impl fmt::Display for OpenError {
    /// The reason in English; a screen words it through `tr`.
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
    /// A reason the store or the commands give in English.
    fn from(why: String) -> OpenError {
        OpenError::Unreadable(why)
    }
}

impl From<OpenError> for String {
    /// The reason in English, for callers that show text alone.
    fn from(e: OpenError) -> String {
        e.to_string()
    }
}

/// The table a project stores its diagrams in, under this name in every shape its tables have had.
const DIAGRAMS: &str = "diagram_diagram";

/// The end of a default-diagram binding that names nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindingEnd {
    /// `ownerElement`, the element whose default the binding names.
    Owner,
    /// `defaultDiagram`, the diagram it names: a dead target.
    Diagram,
}

/// A default-diagram binding whose `end` names nothing the project holds (Decision 12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrokenBinding {
    /// The binding's id.
    pub binding: Uuid,
    pub end: BindingEnd,
    /// The id the end names, none when it names none.
    pub names: Option<Uuid>,
}

impl fmt::Display for BrokenBinding {
    /// The reason in English; a screen words it through `tr`.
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

/// The default-diagram bindings in rows read in the shape `tables` whose owner or diagram is no
/// row of any table, or which name none, in the order read, an owner before a diagram; read before
/// anything is built from the rows. Rows without the binding table, or of a shape without its
/// ends, hold none.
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
    // Only the ids the bindings name are looked for among every table's rows.
    let wanted: HashSet<Uuid> = bindings.iter().flat_map(|row| ends.map(|(_, i)| named(row, Some(i)))).flatten().collect();
    let held: HashSet<Uuid> = tables
        .iter()
        .zip(&rows.tables)
        .flat_map(|(t, table_rows)| table_rows.iter().filter_map(move |row| named(row, id_of(t))))
        .filter(|u| wanted.contains(u))
        .collect();
    // A row without an id is refused as the rows are built.
    let broken: Vec<BrokenBinding> = bindings
        .iter()
        .filter_map(|row| named(row, id_of(table)).map(|binding| ends.map(|(end, i)| BrokenBinding { binding, end, names: named(row, Some(i)) })))
        .flatten()
        .filter(|b| !b.names.is_some_and(|u| held.contains(&u)))
        .collect();
    if broken.is_empty() { Ok(()) } else { Err(broken) }
}

/// The id counter a new project's session starts at: ids below it are the store's own.
const FIRST_COUNTER: u64 = 1;

/// A project's session as it opens, with what its notations report wrong in its model.
pub struct Opened {
    pub session: Session,
    /// The problems of the session's store, after any repair, as [`Notations::open_problems`] gives them:
    /// reported, never repaired, so the model opens as it was stored.
    pub problems: Vec<OpenProblem>,
}

/// The marks of the tags that keep a fact about a diagram ([`archforge_diagram::marked`]), every part's.
pub(crate) const MARKS: &[archforge_diagram::marked::Mark] =
    &[(archforge_diagram::types::TAG_MARK, |_| true), (archforge_uml::slot_types::TAG_MARK, archforge_uml::slot_types::is_key)];

impl Notations {
    /// The composition of the notations whose metamodels bring `parts`, whose view asks
    /// `notations` and whose own commands `commands` lists, after the shared core and diagrams,
    /// every change checked by `check` as it is about to be kept, when given.
    pub const fn new(
        parts: &'static [Part],
        notations: &'static [&'static dyn Notation],
        commands: fn() -> Vec<archforge_engine::CommandSpec<Store, ProjectView>>,
        check: Option<archforge_engine::CommitCheck<Store>>,
    ) -> Notations {
        Notations { parts, notations, commands, check, stored: None }
    }

    /// The composition with `check` run on every model as it opens ([`StoredCheck`]).
    pub const fn stored_check(self, check: StoredCheck) -> Notations {
        Notations { stored: Some(check), ..self }
    }

    /// What `store`, a model as it opens, breaks of the rules no edit can break, by the notations'
    /// check ([`Notations::stored_check`]); none when it keeps them or the notations have none.
    pub fn invalid_stored(&self, store: &Store) -> Option<Box<archforge_engine::InvalidStoredModel>> {
        self.stored.and_then(|check| check(store))
    }

    /// The notations a project's view asks about their diagrams and elements.
    pub fn notations(&self) -> &'static [&'static dyn Notation] {
        self.notations
    }

    /// What a project's store holds: the shared core's and the diagrams' parts, then the notations'.
    pub fn parts(&self) -> impl Iterator<Item = &'static Part> {
        SHARED.iter().chain(self.parts)
    }

    /// Every control method the notations answer through the shell's agent hook, each with the
    /// index of the metamodel whose part lists it ([`Part::methods`]), in the order of the parts.
    pub fn methods(&self) -> impl Iterator<Item = (u16, &'static archforge_engine::MethodSpec)> {
        self.parts().flat_map(|p| p.methods.iter().map(move |m| (p.index, m)))
    }

    /// The kind an element of `class` is told apart within by its name among its owner's elements, by
    /// the rule of the part the class is of ([`Part::name_kind`]): the check a project gets as it
    /// opens refuses only two elements of one kind named alike, whatever the case, in one owner.
    pub fn name_kind(&self, class: ClassId) -> Option<NameKind> {
        self.parts().find(|p| p.index == class.metamodel()).map_or(ONE_KIND, |p| (p.name_kind)(class))
    }

    /// What every notation reports wrong in `store` as a project opens
    /// ([`Notation::open_problems`]): each notation's in its own order, the notations in theirs,
    /// then each diagram two type tags list, as its kind's notation's
    /// ([`archforge_diagram::types::open_problems`]).
    pub fn open_problems(&self, store: &Store) -> Vec<OpenProblem> {
        let own = self.notations.iter().flat_map(|n| n.open_problems(store));
        own.chain(archforge_diagram::types::open_problems(store, &self.view())).collect()
    }

    /// Takes, on `session`, its project's model just opened, the step each notation makes to bring a
    /// shape an earlier version saved up to date ([`Notation::open_step`]), in the order of the
    /// notations, each asked of the model the steps before it left: each one step that is written
    /// with the next change and can be undone. What a refused step could not do, in English with the
    /// reason, one line each; a refused step changes nothing and the others are still taken.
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

    /// A view of a project holding these notations.
    pub fn view(&self) -> ProjectView {
        ProjectView::new(self.notations)
    }

    /// The diagram kinds the notations know, in their order: what a host checks a project's diagrams
    /// against before it opens it.
    pub fn kinds(&self) -> Vec<&'static str> {
        self.view().kinds()
    }

    /// The universe of every metamodel a project holds.
    pub fn universe(&self) -> Result<Arc<Universe>, MetaError> {
        let metamodels = self.parts().map(|n| (n.metamodel)()).collect::<Result<Vec<_>, _>>()?;
        Ok(Arc::new(Universe::new(metamodels)?))
    }

    /// The slabs of every metamodel, for a store over [`Notations::universe`].
    fn slabs(&self) -> Result<CompositeSlabs, String> {
        self.parts().try_fold(CompositeSlabs::new(), |all, n| all.with(n.index, (n.slabs)()))
    }

    /// An empty store over every metamodel, with the host's ids.
    pub fn store(&self, ids: Box<dyn FnMut() -> Uuid + Send>) -> Result<Store, String> {
        let universe = self.universe().map_err(|e| e.to_string())?;
        Ok(Store::new(universe, Box::new(self.slabs()?), ids).with_rules(Arc::new(self.list_rules())))
    }

    /// The tables a project stores its model in, every metamodel's in the order of its parts. The
    /// shell writes rows for them and the host stores them, so both take them from here.
    pub fn storage(&self) -> (Vec<Table>, Vec<Junction>) {
        let tables = self.parts().flat_map(|n| n.tables).copied().collect();
        let junctions = self.parts().flat_map(|n| n.junctions).copied().collect();
        (tables, junctions)
    }

    /// What may exist once in a project's model, every part's rules: what the host claims in the
    /// tables of [`Notations::storage`], so that a merge never brings two of it.
    pub fn claims(&self) -> Claims {
        let classes = self.parts().flat_map(|n| n.tables).map(|t| t.class);
        Claims {
            names: classes.filter_map(|c| Some((c, self.name_kind(c)?))).collect(),
            elements: self.parts().flat_map(|n| n.claims).copied().collect(),
            entries: self.parts().flat_map(|n| n.listed).copied().collect(),
            rests: self.parts().flat_map(|n| n.rests).copied().collect(),
        }
    }

    /// What two branches may do to the lists of a project's model, every part's rules: the store keeps
    /// places and marks by them, and the host stores the lists by them.
    pub fn list_rules(&self) -> ListRules {
        ListRules::new(
            self.parts().flat_map(|n| n.lists).copied(),
            self.parts().flat_map(|n| n.leaves).copied(),
            self.parts().flat_map(|n| n.inside).copied(),
        )
        .sharing(self.parts().flat_map(|n| n.shared).copied())
    }

    /// Refused when any of `diagrams` is of a kind none of the notations knows, naming them all.
    fn known_kinds(&self, diagrams: impl Iterator<Item = UnknownDiagram>) -> Result<(), UnknownKinds> {
        let accepted = self.kinds();
        let diagrams: Vec<UnknownDiagram> = diagrams.filter(|d| !accepted.contains(&d.kind.as_str())).collect();
        if diagrams.is_empty() {
            return Ok(());
        }
        Err(UnknownKinds { diagrams, accepted })
    }

    /// Refuses a store holding diagrams whose kinds none of the notations knows.
    pub fn check_kinds(&self, store: &Store) -> Result<(), UnknownKinds> {
        let text = |d, prop| store.get(d, prop).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default();
        self.known_kinds(store.alive().filter(|o| store.class_of(*o).ok() == Some(archforge_diagram::DIAGRAM)).map(|d| UnknownDiagram {
            id: store.uuid(d).unwrap_or(Uuid([0; 16])),
            name: text(d, archforge_diagram::diagram::NAME),
            kind: text(d, archforge_diagram::diagram::KIND),
        }))
    }

    /// [`Notations::check_kinds`] over rows read in the shape `tables`, before anything is built from them:
    /// only the diagram table's `id`, `kind` and, when the shape has it, `name` columns are read, found
    /// by name, so the rows of an earlier shape, or of the diagram table alone, are checked before the
    /// project's tables are brought up to date. A shape without the diagram table holds no diagram; a
    /// diagram whose kind column is missing or holds no text is of no kind any notation knows.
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

    /// The commands: the edit area, the shared element commands, every notation's own, the diagrams'
    /// and the skills', with the notations' commit check run on every change as it is about to be
    /// kept, when they have one (UML's merges, 401-16).
    pub fn registry(&self) -> Result<Arc<archforge_engine::Registry<Store, ProjectView>>, String> {
        match self.check {
            Some(check) => archforge_engine::Registry::with_commit_check(self.specs(), check),
            None => archforge_engine::Registry::new(self.specs()),
        }
    }

    /// The commands of [`Notations::registry`], with `check` run on every change as it is about to be kept in
    /// place of the notations' own: a refusal takes the whole change back (AR-641).
    pub fn registry_checked(
        &self,
        check: archforge_engine::CommitCheck<Store>,
    ) -> Result<Arc<archforge_engine::Registry<Store, ProjectView>>, String> {
        archforge_engine::Registry::with_commit_check(self.specs(), check)
    }

    /// The one list of commands [`Notations::registry`] and [`Notations::registry_checked`] hold.
    fn specs(&self) -> Vec<archforge_engine::CommandSpec<Store, ProjectView>> {
        let mut specs = archforge_engine::cmd::edit::specs();
        specs.extend(archforge_diagram::project::specs());
        specs.extend((self.commands)());
        specs.extend(archforge_diagram::commands::specs::<ProjectView>());
        specs.extend(archforge_core::skills::specs::<ProjectView>());
        specs
    }

    /// The session of a project that has nothing yet: the project's Model root named `name`. `ids`
    /// mints the elements' ids; the host supplies it, since only the host may read the clock.
    pub fn new_project_session(&self, name: &str, ids: Box<dyn FnMut() -> Uuid + Send>) -> Result<Session, String> {
        let registry = self.registry()?;
        let mut st = self.store(ids)?;
        let model = st.create(archforge_core::MODEL).map_err(|e| e.to_string())?;
        st.set(model, archforge_core::named_element::NAME, archforge_mof::Value::str(name)).map_err(|e| e.to_string())?;
        Ok(Session::with_view(registry, st, FIRST_COUNTER, archforge_engine::Options::default(), self.view()))
    }

    /// The session of a project read back from its rows: the store rebuilt from them and checked,
    /// saved as it is, Archforge's own tags mended where a merge left their lists unsound
    /// ([`archforge_diagram::marked::mended`]); refused, with nothing built, when a diagram is of a kind no notation knows
    /// ([`Notations::check_kinds_in_rows`]) or a binding names nothing ([`check_bindings_in_rows`]). `ids` mints
    /// the ids of the elements made from now on.
    pub fn session_from_rows(&self, rows: &archforge_mof::rows::Rows, ids: Box<dyn FnMut() -> Uuid + Send>) -> Result<Session, OpenError> {
        self.session_from_rows_repaired(rows, ids, |_| {})
    }

    /// [`Notations::session_from_rows`] with `repair` run on the model read before the session starts: for a
    /// layout the reader puts right (a box too small for what it shows) without an undo step; it is
    /// written with the next change.
    pub fn session_from_rows_repaired(
        &self,
        rows: &archforge_mof::rows::Rows,
        ids: Box<dyn FnMut() -> Uuid + Send>,
        repair: impl FnOnce(&mut Store),
    ) -> Result<Session, OpenError> {
        self.session_from_rows_diagnosed(rows, ids, repair).map(|opened| opened.session)
    }

    /// [`Notations::session_from_rows_repaired`], with the problems its notations report in the model opened. A
    /// version opened to be looked at reports those of its own revision. No repair changes a binding,
    /// its ids compared whatever store the repair leaves: one that would is refused. A model that
    /// breaks rules no edit can break ([`Notations::invalid_stored`]) opens as it was stored, its
    /// session marked an invalid stored model, as one opened, a version loaded and a version looked
    /// at are alike.
    pub fn session_from_rows_diagnosed(
        &self,
        rows: &archforge_mof::rows::Rows,
        ids: Box<dyn FnMut() -> Uuid + Send>,
        repair: impl FnOnce(&mut Store),
    ) -> Result<Opened, OpenError> {
        let registry = self.registry()?;
        let (tables, junctions) = self.storage();
        // A diagram no notation knows refuses the model before anything is built from it.
        self.check_kinds_in_rows(rows, &tables).map_err(OpenError::UnknownKinds)?;
        // So does a binding that names nothing; one that names the wrong thing is reported.
        check_bindings_in_rows(rows, &tables).map_err(OpenError::BrokenBindings)?;
        let rows = archforge_diagram::marked::mended(rows, &tables, &junctions, MARKS);
        // Built without an undo log, so a model of any size the read budgets let through opens.
        let mut st = archforge_mof::rows::restore_into_empty(self.store(ids)?, &rows, &tables, &junctions).map_err(|e| e.to_string())?;
        // Every binding and its ends by their ids, in id order: a repair may hand back another store,
        // whose handles name other objects.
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
        // The repair changes layout alone; a kind or a binding it would change is refused all the same.
        self.check_kinds(&st).map_err(OpenError::UnknownKinds)?;
        if bound(&st) != stored {
            return Err(OpenError::Unreadable("the repair as the project opened changed a default-diagram binding".into()));
        }
        // Only elements of one kind clash by name in one owner (AR-208); skills by their own rule.
        if let Some(problem) = st.first_problem_by(|class| self.name_kind(class)) {
            return Err(format!("the model does not hold together: {problem:?}").into());
        }
        if let Some(problem) = archforge_core::skills::first_duplicate(&st) {
            return Err(format!("the model does not hold together: {problem:?}").into());
        }
        if !st.alive().any(|o| st.class_of(o).ok() == Some(archforge_core::MODEL)) {
            return Err(OpenError::Unreadable("the project has no model root".into()));
        }
        // Read from the store the session gets, so they hold whatever the repair changed around a binding.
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

/// The model an effective-result worker resolves, copied on the interface thread
/// ([`Store::freeze`]) only when the store has given out no more handles than `limits`' snapshot
/// records: a model over the cap is refused before the copy is taken, so nothing beyond the cap is
/// allocated. Handles given out count removed objects too, so the copy's records are within the cap
/// as well. The worker rebuilds the copy with [`Notations::store_from_frozen`].
pub fn freeze_within(store: &Store, limits: &Limits) -> Result<Frozen, LimitReached> {
    limits.check(Resource::SnapshotRecords, u64::try_from(store.len()).unwrap_or(u64::MAX))?;
    Ok(store.freeze())
}

/// Why no store was rebuilt from a frozen copy for a worker ([`Notations::store_from_frozen`]).
#[derive(Debug, Clone, PartialEq)]
pub enum SnapshotError {
    /// A snapshot limit was reached, the budget's work was spent, or the request was cancelled.
    Stopped(Stopped),
    /// The copy's rows did not build, or not back into a store: the model the store held, so an
    /// internal error.
    Unbuildable(String),
}

impl From<LimitReached> for SnapshotError {
    /// The limit reached, as what stopped the copy.
    fn from(limit: LimitReached) -> SnapshotError {
        SnapshotError::Stopped(Stopped::Limit(limit))
    }
}

impl From<String> for SnapshotError {
    /// What did not build, as an internal error.
    fn from(why: String) -> SnapshotError {
        SnapshotError::Unbuildable(why)
    }
}

impl Notations {
    /// The store a worker resolves in, rebuilt from `frozen` ([`freeze_within`]): the input copy of
    /// one authored revision, not a result store. The copy's rows are counted first, without
    /// building them, and refused at a reference edge or an accounted byte past `limits`' snapshot
    /// caps; then they are built and restored into an empty store, `budget` ticking one unit before
    /// each object is made and one before its values are set, so a cancel stops the restore. The
    /// session the copy came from is not touched. The store makes no object of its own, so its id
    /// source, which nothing asks, mints only the zero id.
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
