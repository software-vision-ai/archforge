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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Completeness {
    Whole,
    Incomplete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    NotChecked,
    NoViolations,
    NotFullyVerified,
    Violations,
}

impl Status {
    pub fn word(self) -> &'static str {
        match self {
            Status::NotChecked => "notChecked",
            Status::NoViolations => "noViolations",
            Status::NotFullyVerified => "notFullyVerified",
            Status::Violations => "violations",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Origins {
    pub local: bool,
    pub imported: bool,
    pub merged: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Path(Vec<Box<str>>);

static NO_PATH: Path = Path(Vec::new());

impl Path {
    pub fn parts(&self) -> &[Box<str>] {
        &self.0
    }

    #[must_use]
    pub fn child(&self, name: &str) -> Path {
        self.0.iter().cloned().chain([name.into()]).collect()
    }

    pub fn bytes(&self) -> usize {
        self.0.iter().map(|name| name.len()).fold(size_of_val(&*self.0), usize::saturating_add)
    }

    pub fn pieces(&self) -> impl Iterator<Item = &str> {
        self.joined("::")
    }

    pub fn joined<'a>(&'a self, sep: &'a str) -> impl Iterator<Item = &'a str> {
        self.0.iter().enumerate().flat_map(move |(at, name)| [if at == 0 { "" } else { sep }, &**name])
    }
}

impl<S: Into<Box<str>>> FromIterator<S> for Path {
    fn from_iter<I: IntoIterator<Item = S>>(names: I) -> Path {
        Path(names.into_iter().map(Into::into).collect())
    }
}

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

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.pieces().try_for_each(|piece| f.write_str(piece))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub context: ResultContext,
    pub completeness: Completeness,
    pub status: Status,
    pub path: Path,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub key: Arc<LocalKey>,
    pub names: Box<[Box<str>]>,
    pub path: Path,
    pub origins: Origins,
    pub ty: Option<ResultType>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relationship {
    pub key: Arc<LocalKey>,
    pub ends: Box<[End]>,
    pub origins: Origins,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum End {
    Result(Arc<LocalKey>),
    Outside(Uuid),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRef {
    pub source: Uuid,
    pub package: Uuid,
    pub inspected: Inspected,
    pub route: Option<Uuid>,
    pub path: Path,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution {
    pub result: Arc<LocalKey>,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RouteKind {
    Import,
    Merge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RouteEdge {
    pub relationship: Uuid,
    pub kind: RouteKind,
    pub from: Uuid,
    pub to: Uuid,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Provenance {
    pub contributions: Vec<Contribution>,
    pub routes: Vec<RouteEdge>,
    pub carriers: Vec<Carriers>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carriers {
    pub result: Arc<LocalKey>,
    pub imports: Box<[usize]>,
    pub merges: Box<[Arc<[usize]>]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveResult {
    pub header: Header,
    pub elements: Vec<Record>,
    pub members: Vec<Record>,
    pub relationships: Vec<Relationship>,
    pub provenance: Provenance,
    pub findings: Vec<Finding>,
    pub unresolved_paths: Vec<(Uuid, Path)>,
}

impl EffectiveResult {
    pub fn keys(&self) -> impl Iterator<Item = &Arc<LocalKey>> {
        let elements = self.elements.iter().map(|e| &e.key);
        elements.chain(self.members.iter().map(|m| &m.key)).chain(self.relationships.iter().map(|r| &r.key))
    }

    pub fn alternatives<'a>(&'a self, record: &'a Record) -> Option<Vec<(&'a Path, Option<&'a Path>)>> {
        let Some(ResultType::Unresolved(each)) = &record.ty else { return None };
        Some(
            each.iter()
                .map(|(source, ty)| (self.unresolved_path(source).unwrap_or(&NO_PATH), ty.as_ref().and_then(|t| self.unresolved_path(t))))
                .collect(),
        )
    }

    pub fn given(&self, record: &Record, source: Uuid) -> Option<Option<&Path>> {
        let Some(ResultType::Unresolved(each)) = &record.ty else { return None };
        let (_, ty) = each.iter().find(|(s, _)| *s == source)?;
        Some(ty.as_ref().and_then(|t| self.unresolved_path(t)))
    }

    fn unresolved_path(&self, uuid: &Uuid) -> Option<&Path> {
        let paths = &self.unresolved_paths;
        paths.binary_search_by_key(uuid, |(u, _)| *u).ok().map(|at| &paths[at].1)
    }

    pub fn records(&self) -> usize {
        sum(&[self.elements.len(), self.members.len(), self.relationships.len()])
    }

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

    pub fn accounted_bytes(&self) -> usize {
        let commit = |i: &Inspected| match i {
            Inspected::Working { .. } => 0,
            Inspected::Version { commit } => commit.len(),
        };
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

fn sum(parts: &[usize]) -> usize {
    parts.iter().fold(0, |total, part| total.saturating_add(*part))
}

pub fn counterpart<'a>(old: &LocalKey, new: &'a EffectiveResult) -> Option<&'a Arc<LocalKey>> {
    let mut matching = new.keys().filter(|key| ***key == *old);
    let found = matching.next()?;
    matching.next().is_none().then_some(found)
}
