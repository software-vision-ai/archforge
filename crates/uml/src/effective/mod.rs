//! Effective results (Decision 13): a receiving package's own, imported and merged contents as
//! read-only records apart from the model, keyed by [`LocalKey`] within one [`ResultContext`].
//! Display paths are values from the same snapshot, never identities, so the interface and agents
//! never read one from another revision. Provenance is a graph of contributions and route edges.

pub mod built;
pub mod keys;
mod merge;
pub mod pages;
pub mod read;
mod relations;
pub mod render;
pub mod resolve;
pub mod scene;

use std::{collections::HashSet, fmt, iter::successors, sync::Arc};

use archforge_mof::Uuid;

use crate::findings::{Finding, Site};
use crate::merge::transformations::Target;
use crate::merge::types::ResultType;

pub use keys::{Inspected, Keys, LocalKey, ResultContext, ResultKey, Role};
pub use read::Reader;
pub use resolve::{ResolveError, resolve, resolve_over};

/// Whether the whole package was resolved; an incomplete result never passes for the whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completeness {
    Whole,
    Incomplete,
}

/// What the rule checks found for the result: not checked yet, no violations in the checked
/// scope, not fully verified (a check could not be finished or evaluated), or violations. A
/// resolved result's status is that of all its findings, the imports' and its merges' (398-E2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    NotChecked,
    NoViolations,
    NotFullyVerified,
    Violations,
}

impl Status {
    /// The status as agents read it: `notChecked`, `noViolations`, `notFullyVerified` or
    /// `violations`.
    pub fn word(self) -> &'static str {
        match self {
            Status::NotChecked => "notChecked",
            Status::NoViolations => "noViolations",
            Status::NotFullyVerified => "notFullyVerified",
            Status::Violations => "violations",
        }
    }
}

/// Where a result comes from. Not exclusive: a merged member can also be local or imported.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Origins {
    pub local: bool,
    pub imported: bool,
    pub merged: bool,
}

/// A display path, read from the snapshot: the names of the namespaces from the outermost down, an
/// unnamed one by its UUID. Its names are kept apart, so a name holding `::` stays one name and a
/// screen joins them its own way (399-L); agents read them joined by `::` ([`fmt::Display`]), and
/// they are ordered as agents read them ([`Ord`]).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Path(Vec<Box<str>>);

/// The path of what is not found.
static NO_PATH: Path = Path(Vec::new());

impl Path {
    /// Its names, the outermost first.
    pub fn parts(&self) -> &[Box<str>] {
        &self.0
    }

    /// This path with `name` under it.
    #[must_use]
    pub fn child(&self, name: &str) -> Path {
        self.0.iter().cloned().chain([name.into()]).collect()
    }

    /// The bytes it holds, for the result's account: its names and the list of them. It is more
    /// than its names joined by `::` hold, so it pays for them as well.
    pub fn bytes(&self) -> usize {
        self.0.iter().map(|name| name.len()).fold(size_of_val(&*self.0), usize::saturating_add)
    }

    /// Its names with `::` between each two, as agents read it, in pieces to be copied as one text.
    pub fn pieces(&self) -> impl Iterator<Item = &str> {
        self.joined("::")
    }

    /// Its names with `sep` between each two, in pieces to be copied as one text: the window's
    /// ([`archforge_diagram::figure::PATH_SEP`]) where it shows the path.
    pub fn joined<'a>(&'a self, sep: &'a str) -> impl Iterator<Item = &'a str> {
        self.0.iter().enumerate().flat_map(move |(at, name)| [if at == 0 { "" } else { sep }, &**name])
    }
}

impl<S: Into<Box<str>>> FromIterator<S> for Path {
    fn from_iter<I: IntoIterator<Item = S>>(names: I) -> Path {
        Path(names.into_iter().map(Into::into).collect())
    }
}

/// In the order of its names joined by `::`, as agents read it and as the pages that list results
/// and their sources sort them (`Model::Sales-EU` before `Model::Sales::Order`); two paths that
/// read alike, as a name holding `::` can make them, by their names.
impl Ord for Path {
    fn cmp(&self, other: &Path) -> std::cmp::Ordering {
        self.pieces().flat_map(str::bytes).cmp(other.pieces().flat_map(str::bytes)).then_with(|| self.0.cmp(&other.0))
    }
}

impl PartialOrd for Path {
    fn partial_cmp(&self, other: &Path) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Its names joined by `::`, as agents read it (`Model::Sales::Order`).
impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.pieces().try_for_each(|piece| f.write_str(piece))
    }
}

/// A result's context, completeness and status, and the receiving package's display path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub context: ResultContext,
    pub completeness: Completeness,
    pub status: Status,
    pub path: Path,
}

/// An element of the receiving package, or a member of one (its key's parent), with the display
/// path of what owns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub key: Arc<LocalKey>,
    /// Its names in the receiving package, sorted, each once: an owned element's own, an imported
    /// one's every alias (UML's getNamesOfMember); none when it is unnamed.
    pub names: Box<[Box<str>]>,
    pub path: Path,
    pub origins: Origins,
    /// Its type when it is a typed element, as an attribute is: absent, resolved, or unresolved
    /// with each source's own ("Type unresolved"), never read as one another; none for a record
    /// that is no typed element ([`merge`]).
    pub ty: Option<ResultType>,
}

/// A relationship that touches the result (398-F), keyed by the authored relationships it is made
/// of, its ends in its own order (client or specific first, an association's as its member ends).
/// It is drawn when every end is a result; one with an end outside is not drawn and makes no card
/// for that end, so it is listed on the results it does touch, and counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relationship {
    pub key: Arc<LocalKey>,
    pub ends: Box<[End]>,
    pub origins: Origins,
}

/// Where a relationship's end is: the one element record its authored element is a source of, a
/// merged one at the merge's result (the result-reference rewrites, AR-617), or, when no one record
/// is, that authored element, outside the result.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum End {
    Result(Arc<LocalKey>),
    Outside(Uuid),
}

/// An authored source: its UUID, package and revision, the import or merge it enters the receiving
/// package by (none for the package's own), and its display path from the same snapshot. Its
/// package is where its routes from that import or merge end: a package that owns it, reached by
/// an element import the source itself (or the package that owns it, when that package's merges
/// make a result of it), or, by merges, the merged package holding it at any depth.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRef {
    pub source: Uuid,
    pub package: Uuid,
    pub inspected: Inspected,
    pub route: Option<Uuid>,
    pub path: Path,
}

/// One source's contribution to one result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution {
    pub result: Arc<LocalKey>,
    pub source: SourceRef,
}

/// The kind of relationship a route edge follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteKind {
    Import,
    Merge,
}

/// An authored import or merge relationship, from the importing or receiving package to its target.
/// An element import whose element the merges of the package that owns it make a result of reaches
/// that result, so its edge ends at that package and a route goes on from there by those merges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteEdge {
    pub relationship: Uuid,
    pub kind: RouteKind,
    pub from: Uuid,
    pub to: Uuid,
}

/// Why each result exists: what contributes to it, the edges the routes follow, each once, and the
/// [`Carriers`] of each root result an import or a merge brings, by its key; the sources of a
/// result and its members follow only the edges of its root's. A result with none, the package's
/// own, follows every edge.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Provenance {
    pub contributions: Vec<Contribution>,
    pub routes: Vec<RouteEdge>,
    pub carriers: Vec<Carriers>,
}

/// The edges that carry one root result, as places in [`Provenance::routes`]: those of the imports
/// that bring it, sorted, and the edges of each package's merges that make it, one list for each
/// package, shared by every result of those merges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carriers {
    pub result: Arc<LocalKey>,
    pub imports: Box<[usize]>,
    pub merges: Box<[Arc<[usize]>]>,
}

/// One package's effective contents at one revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveResult {
    pub header: Header,
    pub elements: Vec<Record>,
    pub members: Vec<Record>,
    pub relationships: Vec<Relationship>,
    pub provenance: Provenance,
    /// The findings about the result, of UML's one findings type, each read at the result's
    /// revision: the imports' about the candidates the package leaves out.
    pub findings: Vec<Finding>,
    /// Where each element an unresolved type names reads, by its UUID: a source by the display path
    /// of the classifier that owns it, a type by its own; read from the same snapshot, so a
    /// record's alternatives read as the result does ([`EffectiveResult::alternatives`]).
    pub unresolved_paths: Vec<(Uuid, Path)>,
}

impl EffectiveResult {
    /// Every result's key: the elements', the members' and the relationships'.
    pub fn keys(&self) -> impl Iterator<Item = &Arc<LocalKey>> {
        let elements = self.elements.iter().map(|e| &e.key);
        elements.chain(self.members.iter().map(|m| &m.key)).chain(self.relationships.iter().map(|r| &r.key))
    }

    /// What each source of `record` gives as its type when no rule settles one ("Type unresolved",
    /// [`ResultType::Unresolved`]): each source by its owner's display path, the receiving one
    /// first, with its type's, none for an untyped source; none for a record whose type is resolved
    /// or absent, or that is no typed element. Both are the result's own paths
    /// ([`Self::unresolved_paths`]).
    pub fn alternatives<'a>(&'a self, record: &'a Record) -> Option<Vec<(&'a Path, Option<&'a Path>)>> {
        let Some(ResultType::Unresolved(each)) = &record.ty else { return None };
        Some(
            each.iter()
                .map(|(source, ty)| (self.unresolved_path(source).unwrap_or(&NO_PATH), ty.as_ref().and_then(|t| self.unresolved_path(t))))
                .collect(),
        )
    }

    /// What `source`, one of `record`'s sources, gives as its type when no rule settles one: its
    /// type's path, the result's own, or none for an untyped source; none when the record's type
    /// is settled or absent, or `source` is not one of its sources.
    pub fn given(&self, record: &Record, source: Uuid) -> Option<Option<&Path>> {
        let Some(ResultType::Unresolved(each)) = &record.ty else { return None };
        let (_, ty) = each.iter().find(|(s, _)| *s == source)?;
        Some(ty.as_ref().and_then(|t| self.unresolved_path(t)))
    }

    /// Where the element `uuid` an unresolved type names reads ([`Self::unresolved_paths`]).
    fn unresolved_path(&self, uuid: &Uuid) -> Option<&Path> {
        let paths = &self.unresolved_paths;
        paths.binary_search_by_key(uuid, |(u, _)| *u).ok().map(|at| &paths[at].1)
    }

    /// The effective records the result holds, for its cap's account: its elements, members and
    /// relationships, each a result with its own key.
    pub fn records(&self) -> usize {
        sum(&[self.elements.len(), self.members.len(), self.relationships.len()])
    }

    /// The edges the result holds, for its cap's account: each relationship's ends (result edges),
    /// each type a record names, as each source's of an unresolved one (reference edges), and each
    /// contribution, route edge and carrier's import or list of merge edges (provenance edges).
    pub fn edges(&self) -> usize {
        let ends = self.relationships.iter().map(|r| r.ends.len());
        let types = self.elements.iter().chain(&self.members).map(|r| match &r.ty {
            Some(ResultType::Resolved(_)) => 1,
            Some(ResultType::Unresolved(each)) => each.iter().filter(|(_, ty)| ty.is_some()).count(),
            Some(ResultType::Absent) | None => 0,
        });
        let carriers = self.provenance.carriers.iter().map(|c| c.imports.len().saturating_add(c.merges.len()));
        let provenance = sum(&[self.provenance.contributions.len(), self.provenance.routes.len()]);
        ends.chain(types).chain(carriers).fold(provenance, usize::saturating_add)
    }

    /// The bytes the result holds, for its cache's and its cap's account: every record, finding,
    /// string and nested collection, an unresolved type's alternatives and their paths among them,
    /// an inspected version's commit wherever it is named, and each key allocation once by its
    /// address, however many record keys, ends, contribution results, resolved types and parents
    /// share it, as each list of merge edges the carriers share is.
    pub fn accounted_bytes(&self) -> usize {
        let commit = |i: &Inspected| match i {
            Inspected::Working { .. } => 0,
            Inspected::Version { commit } => commit.len(),
        };
        // An unresolved type holds its alternatives; a resolved one's result key is walked below.
        let alternatives = |ty: &Option<ResultType>| if let Some(ResultType::Unresolved(each)) = ty { size_of_val(&**each) } else { 0 };
        let records = self.elements.iter().chain(&self.members).map(|r| {
            let names = r.names.iter().map(|n| n.len());
            names.fold(sum(&[size_of::<Record>(), size_of_val(&*r.names), r.path.bytes(), alternatives(&r.ty)]), usize::saturating_add)
        });
        let relationships = self.relationships.iter().map(|r| sum(&[size_of::<Relationship>(), size_of_val(&*r.ends)]));
        let sources =
            self.provenance.contributions.iter().map(|c| sum(&[size_of::<Contribution>(), commit(&c.source.inspected), c.source.path.bytes()]));
        let paths = self.unresolved_paths.iter().map(|(_, p)| p.bytes());
        let header = paths.fold(sum(&[size_of::<Self>(), commit(&self.header.context.inspected), self.header.path.bytes()]), usize::saturating_add);
        let header = header.saturating_add(size_of_val(&*self.unresolved_paths));
        let routes = self.provenance.routes.len().saturating_mul(size_of::<RouteEdge>());
        let mut lists = HashSet::new();
        let carriers = self.provenance.carriers.iter().map(|c| {
            let shared = c.merges.iter().filter(|edges| lists.insert(Arc::as_ptr(edges))).map(|edges| size_of_val(&**edges));
            shared.fold(sum(&[size_of::<Carriers>(), size_of_val(&*c.imports), size_of_val(&*c.merges)]), usize::saturating_add)
        });
        let findings = self.findings.iter().map(|f| {
            let paths = f.paths.iter().map(Site::bytes).fold(size_of_val(&*f.paths), usize::saturating_add);
            sum(&[size_of::<Finding>(), size_of_val(&*f.subjects), paths, commit(&f.inspected)])
        });
        // A walk up from a key stops at the first allocation already counted, whose parents are too.
        let ends = self.relationships.iter().flat_map(|r| &r.ends).filter_map(|end| match end {
            End::Result(key) => Some(key),
            End::Outside(_) => None,
        });
        let (mut seen, mut keys) = (HashSet::new(), 0usize);
        let carried = self.provenance.carriers.iter().map(|c| &c.result);
        let types = self.elements.iter().chain(&self.members).filter_map(|r| match &r.ty {
            Some(ResultType::Resolved(Target::Result(key))) => Some(key),
            _ => None,
        });
        for key in self.keys().chain(ends).chain(self.provenance.contributions.iter().map(|c| &c.result)).chain(carried).chain(types) {
            let fresh = successors(Some(key), |&k| k.parent()).take_while(|k| seen.insert(Arc::as_ptr(*k)));
            keys = fresh.fold(keys, |total, k| total.saturating_add(k.accounted_bytes()));
        }
        records.chain(relationships).chain(sources).chain(findings).chain(carriers).fold(sum(&[header, routes, keys]), usize::saturating_add)
    }
}

/// The sum of `parts`, at most `usize::MAX`.
fn sum(parts: &[usize]) -> usize {
    parts.iter().fold(0, |total, part| total.saturating_add(*part))
}

/// The one result in `new` with the same role, metatype, parent chain and sources as `old`, from
/// an earlier result, which keeps a selection across revisions. None when there is no such result,
/// or more than one: a selection is only kept when it cannot be mistaken.
pub fn counterpart<'a>(old: &LocalKey, new: &'a EffectiveResult) -> Option<&'a Arc<LocalKey>> {
    let mut matching = new.keys().filter(|key| ***key == *old);
    let found = matching.next()?;
    matching.next().is_none().then_some(found)
}
