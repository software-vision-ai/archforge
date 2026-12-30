use std::collections::VecDeque;
use std::sync::Arc;

use archforge_mof::Store;
use archforge_uml::effective::keys::RESOLVER_VERSION;
use archforge_uml::effective::scene::Scene;
use archforge_uml::effective::{EffectiveResult, Inspected, ResultContext};
use archforge_uml::limits::{Limits, Resource};

pub const MAX_ENTRIES: usize = 4;
pub const MAX_BYTES: usize = 64 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub elements: usize,
    pub members: usize,
    pub relationships: usize,
    pub findings: usize,
    pub sources: usize,
    pub bytes: usize,
}

#[derive(Debug, PartialEq)]
pub struct Resolved {
    pub result: EffectiveResult,
    pub scene: Scene,
    pub bytes: usize,
}

impl Resolved {
    pub fn new(result: EffectiveResult, scene: Scene) -> Resolved {
        let bytes = result.accounted_bytes().saturating_add(scene.accounted_bytes());
        Resolved { result, scene, bytes }
    }
}

#[derive(Debug, PartialEq)]
pub struct Published {
    pub result: EffectiveResult,
    pub counts: Counts,
    pub scene: Scene,
    pub language: &'static str,
    pub limits: Limits,
}

impl Published {
    pub fn out_of_time(&self) -> bool {
        matches!(self.scene, Scene::CanvasLimit { resource: Resource::Deadline, .. })
    }

    pub fn new(resolved: Resolved, language: &'static str, limits: Limits) -> Published {
        let Resolved { result, scene, bytes } = resolved;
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    pub context: ResultContext,
    pub resolver: u32,
    pub schema: Box<[Arc<str>]>,
}

impl Key {
    pub fn new(context: ResultContext, store: &Store) -> Key {
        let schema = store.universe().metamodels().map(|m| Arc::clone(&m.content_hash)).collect();
        Key { context, resolver: RESOLVER_VERSION, schema }
    }
}

#[derive(Debug, Default)]
pub struct Cache {
    entries: VecDeque<(Key, Arc<Published>)>,
    bytes: usize,
    working: Option<(Inspected, u64)>,
}

impl Cache {
    pub fn observe(&mut self, inspected: &Inspected, changes: u64) {
        let same = self.working.as_ref().is_some_and(|(at, count)| at == inspected && *count == changes);
        if !matches!(inspected, Inspected::Working { .. }) || same {
            return;
        }
        self.working = Some((inspected.clone(), changes));
        self.retain(|key| !matches!(key.context.inspected, Inspected::Working { .. }));
    }

    pub fn get(&mut self, key: &Key) -> Option<Arc<Published>> {
        let at = self.entries.iter().position(|(k, _)| k == key)?;
        let entry = self.entries.remove(at)?;
        let published = Arc::clone(&entry.1);
        self.entries.push_back(entry);
        Some(published)
    }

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

    pub fn holds(&self, key: &Key) -> bool {
        self.entries.iter().any(|(k, _)| k == key)
    }

    pub fn kept(&self) -> (usize, usize) {
        (self.entries.len(), self.bytes)
    }

    pub fn clear(&mut self) {
        *self = Cache::default();
    }

    fn retain(&mut self, keep: impl Fn(&Key) -> bool) {
        self.entries.retain(|(k, _)| keep(k));
        self.bytes = self.entries.iter().fold(0, |total, (_, p)| total.saturating_add(p.counts.bytes));
    }
}
