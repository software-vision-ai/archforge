use std::collections::HashSet;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use archforge_engine::Revision;
use archforge_mof::{ClassId, Uuid};

pub const RESOLVER_VERSION: u32 = 8;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Inspected {
    Working { history: u64, revision: u64 },
    Version { commit: Arc<str> },
}

impl From<Revision> for Inspected {
    fn from(at: Revision) -> Self {
        Inspected::Working { history: at.history, revision: at.revision }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResultContext {
    pub project: Uuid,
    pub inspected: Inspected,
    pub package: Uuid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Element,
    Member,
    Relationship,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LocalKey {
    role: Role,
    metatype: ClassId,
    parent: Option<Arc<LocalKey>>,
    sources: Box<[Uuid]>,
}

impl LocalKey {
    pub fn new(role: Role, metatype: ClassId, parent: Option<Arc<LocalKey>>, sources: impl IntoIterator<Item = Uuid>) -> LocalKey {
        let mut sources: Vec<Uuid> = sources.into_iter().collect();
        sources.sort_unstable();
        sources.dedup();
        LocalKey { role, metatype, parent, sources: sources.into_boxed_slice() }
    }

    pub fn role(&self) -> Role {
        self.role
    }

    pub fn metatype(&self) -> ClassId {
        self.metatype
    }

    pub fn parent(&self) -> Option<&Arc<LocalKey>> {
        self.parent.as_ref()
    }

    pub fn sources(&self) -> &[Uuid] {
        &self.sources
    }

    pub fn accounted_bytes(&self) -> usize {
        size_of::<LocalKey>().saturating_add(self.sources.len().saturating_mul(size_of::<Uuid>()))
    }
}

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

#[derive(Debug, Default)]
pub struct Keys {
    made: HashSet<Made>,
}

impl Keys {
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

/// ```
/// fn local(key: archforge_uml::effective::ResultKey) -> std::sync::Arc<archforge_uml::effective::LocalKey> { key.local }
/// ```
/// ```compile_fail
/// fn id(key: archforge_uml::effective::ResultKey) -> archforge_mof::Uuid { key.into() }
/// ```
/// ```compile_fail
/// fn handle(key: archforge_uml::effective::ResultKey) -> archforge_mof::Obj { key.into() }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ResultKey {
    pub context: ResultContext,
    pub local: Arc<LocalKey>,
}
