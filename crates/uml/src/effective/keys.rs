//! The keys of effective results, built from authored source UUIDs, never from display names, an
//! order or a bare hash. [`LocalKey`] is the one structural key within a result, which merge
//! results reuse (AR-615); [`ResultKey`] adds the context. Neither converts to a `Uuid` or `Obj`.
//! One result's keys are made through one [`Keys`] table, so equal keys are one allocation.

use std::collections::HashSet;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use archforge_engine::Revision;
use archforge_mof::{ClassId, Uuid};

/// The version of the effective resolver: raised with every change to what it gives for the same
/// model, so a result kept from an earlier resolver is never read as this one's (the design's cache
/// key, "including resolver/schema version").
pub const RESOLVER_VERSION: u32 = 8;

/// The revision a result was resolved from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Inspected {
    /// A point in one session's undo history (`Session::token()`). A number that recurs after Undo
    /// gives the same key again, so working results never outlive a change of the token.
    Working { history: u64, revision: u64 },
    /// A saved version, by its commit.
    Version { commit: Arc<str> },
}

impl From<Revision> for Inspected {
    /// The working revision a session's token names.
    fn from(at: Revision) -> Self {
        Inspected::Working { history: at.history, revision: at.revision }
    }
}

/// Where a result was resolved: the project (its core Model root's UUID), the revision and the
/// receiving package.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResultContext {
    pub project: Uuid,
    pub inspected: Inspected,
    pub package: Uuid,
}

/// Which occurrence a result is: one authored source can be an element, a member and a
/// relationship's end at once, and each is its own result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// An element of the receiving package: a classifier or a package.
    Element,
    /// A member of an effective element: an attribute, an operation or a literal.
    Member,
    /// A relationship between results.
    Relationship,
    /// An end of a relationship.
    End,
}

/// A result's structural key within its context: its role, metatype, the key of the result that
/// holds it, and the sorted, unique UUIDs of the authored sources that contribute to it. Equality,
/// order and hash take the whole tuple, parent chain included, so a hash table that hashes two
/// keys alike still tells them apart.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalKey {
    role: Role,
    metatype: ClassId,
    parent: Option<Arc<LocalKey>>,
    sources: Box<[Uuid]>,
}

impl LocalKey {
    /// The key of a result with these sources, in any order and with repeats: they are sorted and
    /// each kept once, so the order a resolver met them in never changes the key.
    pub fn new(role: Role, metatype: ClassId, parent: Option<Arc<LocalKey>>, sources: impl IntoIterator<Item = Uuid>) -> LocalKey {
        let mut sources: Vec<Uuid> = sources.into_iter().collect();
        sources.sort_unstable();
        sources.dedup();
        LocalKey { role, metatype, parent, sources: sources.into_boxed_slice() }
    }

    /// Which occurrence the result is.
    pub fn role(&self) -> Role {
        self.role
    }

    /// The metaclass of the result, which a generic read-only member is shown by.
    pub fn metatype(&self) -> ClassId {
        self.metatype
    }

    /// The key of the result that holds this one; none for an element of the receiving package.
    pub fn parent(&self) -> Option<&Arc<LocalKey>> {
        self.parent.as_ref()
    }

    /// The authored sources that contribute to the result, sorted and each once.
    pub fn sources(&self) -> &[Uuid] {
        &self.sources
    }

    /// The bytes this key holds itself, its record and sources; its parent is a key of its own.
    pub fn accounted_bytes(&self) -> usize {
        size_of::<LocalKey>().saturating_add(self.sources.len().saturating_mul(size_of::<Uuid>()))
    }
}

/// The key as one word, the canvas's automation id of its card or line (AR-889): its parent's word
/// and a dot first when it has one, then its role and its sources joined by `+`, as `element.<id>`,
/// `element.<id>+<id>` for a merged one, or `element.<id>.member.<id>`. The metatype is left out:
/// an authored source is one element of one metaclass, and a merge matches it into one result, so
/// the role, the parent and the sources tell one key from another.
impl fmt::Display for LocalKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(parent) = &self.parent {
            write!(f, "{parent}.")?;
        }
        f.write_str(match self.role {
            Role::Element => "element",
            Role::Member => "member",
            Role::Relationship => "relationship",
            Role::End => "end",
        })?;
        for (at, source) in self.sources.iter().enumerate() {
            write!(f, "{}{source}", if at == 0 { '.' } else { '+' })?;
        }
        Ok(())
    }
}

/// The keys of one result, each made once (AR-874): a key equal to one made before is that one's
/// allocation from the start, whichever part of the resolver makes it, so the result never holds
/// two allocations of one key. A key's parent is one of the table's own, so a key is found by its
/// role, metatype, parent's allocation and sources, without reading the parent chain again.
#[derive(Debug, Default)]
pub struct Keys {
    made: HashSet<Made>,
}

impl Keys {
    /// The key of a result with `role`, `metatype`, `parent`, a key of this table, and `sources`,
    /// as [`LocalKey::new`] makes it: the allocation made for an equal key before, or a new one.
    pub fn key(&mut self, role: Role, metatype: ClassId, parent: Option<&Arc<LocalKey>>, sources: impl IntoIterator<Item = Uuid>) -> Arc<LocalKey> {
        let key = Made(Arc::new(LocalKey::new(role, metatype, parent.cloned(), sources)));
        if let Some(made) = self.made.get(&key) {
            return Arc::clone(&made.0);
        }
        let made = Arc::clone(&key.0);
        self.made.insert(key);
        made
    }
}

/// A key the table made, told apart by its role, metatype, parent's allocation and sources.
#[derive(Debug)]
struct Made(Arc<LocalKey>);

impl Made {
    fn shape(&self) -> (Role, ClassId, Option<*const LocalKey>, &[Uuid]) {
        let key = &self.0;
        (key.role, key.metatype, key.parent.as_ref().map(Arc::as_ptr), &key.sources)
    }
}

impl PartialEq for Made {
    fn eq(&self, other: &Self) -> bool {
        self.shape() == other.shape()
    }
}

impl Eq for Made {}

impl Hash for Made {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.shape().hash(state);
    }
}

/// A result's key with the context it was resolved in. It is not a model element's id: there is
/// no conversion to a `Uuid` or an `Obj`.
///
/// ```
/// fn local(key: archforge_uml::effective::ResultKey) -> std::sync::Arc<archforge_uml::effective::LocalKey> { key.local }
/// ```
///
/// ```compile_fail
/// fn id(key: archforge_uml::effective::ResultKey) -> archforge_mof::Uuid { key.into() } // no model element's id
/// ```
///
/// ```compile_fail
/// fn handle(key: archforge_uml::effective::ResultKey) -> archforge_mof::Obj { key.into() } // nor a handle to one
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResultKey {
    pub context: ResultContext,
    pub local: Arc<LocalKey>,
}
