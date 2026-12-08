//! The results one project's effective-result worker has published, kept so that asking again
//! reads them without resolving (design, "Effective result identity, caching and limits": "Cache at
//! most four completed package results per project, with a 64 MiB combined accounted payload
//! ceiling, LRU eviction and a key including resolver/schema version. No disk cache."). The worker
//! holds it, so it lives in UML's state with the worker: parked with its project, handed from one
//! view of the project to the next (a version shown, and back to current work), cleared with a new
//! session generation and dropped when the project closes.
//!
//! A working result is kept only for the working state it was resolved at: its session's token and
//! the count of changes its store had applied (`Store::changes`), which every edit, Undo and Redo
//! raises. A request at any other working state drops every working result first, so a result whose
//! revision number recurs after Undo is never read again (breakdown decision: no reuse after Undo).
//! A version's result is read again only for the same commit, package, resolver and schema.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use archforge_mof::Store;
use archforge_uml::effective::keys::RESOLVER_VERSION;
use archforge_uml::effective::scene::Scene;
use archforge_uml::effective::{EffectiveResult, Inspected, ResultContext};
use archforge_uml::limits::{Limits, Resource};

/// The most results kept.
pub const MAX_ENTRIES: usize = 4;
/// The most accounted bytes the results kept may hold together, with their scenes
/// (`EffectiveResult::accounted_bytes`, `Scene::accounted_bytes`).
pub const MAX_BYTES: usize = 64 << 20;

/// What a published result holds, counted once as it is published.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub elements: usize,
    pub members: usize,
    pub relationships: usize,
    pub findings: usize,
    /// The sources' contributions.
    pub sources: usize,
    /// Its accounted bytes and its scene's, as the worker counted them, which the cache's ceiling
    /// counts.
    pub bytes: usize,
}

/// A result and its scene as the worker answers them, with their accounted bytes, counted on the
/// worker's thread ([`Resolved::new`]) so that publishing them on the interface thread walks
/// neither (`EffectiveResult::accounted_bytes`, `Scene::accounted_bytes`), and when the request
/// whose time the scene was drawn in was made, by the clock (none with no clock to read).
#[derive(Debug, PartialEq)]
pub struct Resolved {
    pub result: Arc<EffectiveResult>,
    pub scene: Scene,
    pub bytes: usize,
    pub drawn: Option<Instant>,
}

impl Resolved {
    /// `result` and its `scene`, their bytes counted, drawn with no clock read.
    pub fn new(result: impl Into<Arc<EffectiveResult>>, scene: Scene) -> Resolved {
        let result = result.into();
        let bytes = result.accounted_bytes().saturating_add(scene.accounted_bytes());
        Resolved { result, scene, bytes, drawn: None }
    }
}

/// A result as the worker publishes it and the cache keeps it: the result with its counts, and the
/// temporary scene the worker arranged (398-M), its words in the language named by its code, and
/// the limits both were built under, which a request under other limits does not reuse.
#[derive(Debug, PartialEq)]
pub struct Published {
    pub result: Arc<EffectiveResult>,
    pub counts: Counts,
    pub scene: Scene,
    pub language: &'static str,
    pub limits: Limits,
}

/// Whether `scene` stopped at the request's deadline (`Resource::Deadline`), which asking again may
/// not reach.
pub(super) fn out_of_time(scene: &Scene) -> bool {
    matches!(scene, Scene::CanvasLimit { resource: Resource::Deadline, .. })
}

impl Published {
    /// Whether its scene stopped at the request's deadline (`Resource::Deadline`), which asking
    /// again may not reach.
    pub fn out_of_time(&self) -> bool {
        out_of_time(&self.scene)
    }

    /// What the worker `resolved`, with its counts and the bytes the worker counted, its scene in
    /// `language`, both built under `limits`.
    pub fn new(resolved: Resolved, language: &'static str, limits: Limits) -> Published {
        let Resolved { result, scene, bytes, .. } = resolved;
        let counts = Counts {
            elements: result.elements.len(),
            members: result.members.len(),
            relationships: result.relationships.len(),
            findings: result.findings.len(),
            sources: result.provenance.contributions.len(),
            bytes,
        };
        Published { result, counts, scene, language, limits }
    }
}

/// What a kept result is found by: its context, the resolver's version, and the schema of the model
/// it was resolved from, the content hashes of the store's metamodels, which the project's tables
/// and their fingerprint are made from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub context: ResultContext,
    pub resolver: u32,
    pub schema: Box<[Arc<str>]>,
}

impl Key {
    /// The key of `context` as this resolver resolves it from `store`.
    pub fn new(context: ResultContext, store: &Store) -> Key {
        let schema = store.universe().metamodels().map(|m| Arc::clone(&m.content_hash)).collect();
        Key { context, resolver: RESOLVER_VERSION, schema }
    }
}

/// One project's published results, the least recently used first.
#[derive(Debug, Default)]
pub struct Cache {
    entries: VecDeque<(Key, Arc<Published>)>,
    bytes: usize,
    /// The working state the working results kept were resolved at: the session's token and its
    /// store's count of changes.
    working: Option<(Inspected, u64)>,
}

impl Cache {
    /// Notes that a request is made, or a page read, at `inspected`, its store at `changes`: a
    /// working state other than the one the working results kept were resolved at drops them all.
    /// A version changes nothing.
    pub fn observe(&mut self, inspected: &Inspected, changes: u64) {
        let same = self.working.as_ref().is_some_and(|(at, count)| at == inspected && *count == changes);
        if !matches!(inspected, Inspected::Working { .. }) || same {
            return;
        }
        self.working = Some((inspected.clone(), changes));
        self.retain(|key| !matches!(key.context.inspected, Inspected::Working { .. }));
    }

    /// The result kept for `key`, now the most recently used; none when none is kept.
    pub fn get(&mut self, key: &Key) -> Option<Arc<Published>> {
        let at = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(at)?;
        let published = Arc::clone(&entry.1);
        self.entries.push_back(entry);
        Some(published)
    }

    /// Keeps `published` for `key` as the most recently used, then drops the least recently used
    /// until at most [`MAX_ENTRIES`] results and [`MAX_BYTES`] are kept. A result over the byte
    /// ceiling on its own is not kept, and drops nothing.
    pub fn put(&mut self, key: Key, published: Arc<Published>) {
        if published.counts.bytes > MAX_BYTES {
            return;
        }
        self.retain(|k| *k != key);
        self.bytes = self.bytes.saturating_add(published.counts.bytes);
        self.entries.push_back((key, published));
        while self.entries.len() > MAX_ENTRIES || self.bytes > MAX_BYTES {
            let Some((_, gone)) = self.entries.pop_front() else { break };
            self.bytes = self.bytes.saturating_sub(gone.counts.bytes);
        }
    }

    /// Whether a result is kept for `key`, its place among the used unchanged.
    pub fn holds(&self, key: &Key) -> bool {
        self.entries.iter().any(|(k, _)| k == key)
    }

    /// How many results are kept, and their accounted bytes together.
    pub fn kept(&self) -> (usize, usize) {
        (self.entries.len(), self.bytes)
    }

    /// Drops every result kept and the working state noted.
    pub fn clear(&mut self) {
        *self = Cache::default();
    }

    /// Keeps the results whose key `keep` holds for, and counts their bytes again.
    fn retain(&mut self, keep: impl Fn(&Key) -> bool) {
        self.entries.retain(|(k, _)| keep(k));
        self.bytes = self.entries.iter().fold(0, |total, (_, p)| total.saturating_add(p.counts.bytes));
    }
}
