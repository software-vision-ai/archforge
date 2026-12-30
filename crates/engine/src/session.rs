use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use serde_json::{Value, json};

use crate::cmd::{CommandSpec, Ctx, Facts, Handler, Registry};
use crate::params::{self, ParamDoc, Params};
use crate::{CommandError, Document, EngineError, Reason, View};

pub const QUERY_CHANGED: &str = "a query changed the project";
pub const NO_UNDO_STEP: &str = "changed the document without an undo step";
pub const NOT_A_GESTURE: &str = "only an undoable command can be a gesture";
pub const NOT_A_TRIAL: &str = "only an undoable command can be tried";
pub const BATCH_TOO_LONG: &str = "a batch holds at most 10000 commands";
pub const COUNTER_ONLY: &str = "took a new id without changing the document";
pub const MAX_BATCH: usize = 10_000;
pub const MAX_LABEL: usize = 256;
pub const MAX_GROUPS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    pub max_steps: usize,
    pub max_weight: usize,
    pub max_journal: usize,
    pub max_journal_bytes: usize,
}

impl Default for Options {
    fn default() -> Self {
        Options { max_steps: 500, max_weight: 256 * 1024 * 1024, max_journal: 10_000, max_journal_bytes: 64 * 1024 * 1024 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    pub value: Value,
    pub history_cleared: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub enum JournalEntry {
    Command { id: String, params: Value },
    Batch { label: String, commands: Vec<(String, Value)> },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dropped {
    pub steps: u64,
    pub journal: u64,
}

struct Step<X> {
    delta: X,
    id: u64,
    label: String,
    origin: Option<String>,
    weight: usize,
}

struct Group<X> {
    origin: String,
    label: String,
    top: Option<u64>,
    segments: Vec<Segment<X>>,
    lost: bool,
}

struct Segment<X> {
    before: u64,
    after: u64,
    changes: u32,
    delta: X,
    applied: bool,
}

#[derive(Debug, Clone)]
pub struct GroupEnd<X> {
    pub before: u64,
    pub after: u64,
    pub steps: u32,
    pub changes: u32,
    pub deltas: Option<Vec<X>>,
}

fn labelled(label: &str, origin: Option<&str>) -> String {
    match origin {
        Some(o) => format!("{o}: {label}"),
        None => label.to_string(),
    }
}

struct Interaction<X, V> {
    id: &'static str,
    view: V,
    next: u64,
    last: Option<(Params, Value, X)>,
    shown: Option<u64>,
}

enum Merged {
    Grown,
    Gone,
    Cleared,
}

struct Ran<X> {
    value: Value,
    delta: Option<X>,
    view_changed: bool,
    next_changed: bool,
}

static NEXT_HISTORY: AtomicU64 = AtomicU64::new(1);

const HISTORY_START_BITS: u64 = (1 << 52) - 1;

pub fn history_start(entropy: u64) -> u64 {
    let mut z = entropy.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) & HISTORY_START_BITS).max(1)
}

pub fn seed_histories(entropy: u64) {
    NEXT_HISTORY.fetch_max(history_start(entropy), Ordering::Relaxed);
}

pub struct Session<D: Document, V> {
    registry: Arc<Registry<D, V>>,
    options: Options,
    doc: D,
    view: V,
    history: u64,
    counter: u64,
    id: u64,
    next_id: u64,
    saved: Option<u64>,
    undo: Vec<Step<D::Delta>>,
    redo: Vec<Step<D::Delta>>,
    weight: usize,
    chain: Option<(&'static str, String)>,
    journal: VecDeque<(JournalEntry, usize, u64)>,
    journal_bytes: usize,
    dropped: Dropped,
    interaction: Option<Interaction<D::Delta, V>>,
    groups: Vec<Group<D::Delta>>,
    poisoned: Option<String>,
    read_only: bool,
    invalid: Option<Reason>,
}

pub(crate) fn guard<T>(id: &str, f: impl FnOnce() -> Result<T, EngineError>) -> Result<T, EngineError> {
    match catch_unwind(AssertUnwindSafe(f)) {
        Ok(r) => r,
        Err(payload) => {
            let message = payload
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a panic without a message".to_string());
            log::error!("{id} panicked: {message}");
            Err(EngineError::Internal { id: id.to_string(), message })
        }
    }
}

fn failed(id: &str, message: &str) -> EngineError {
    EngineError::Failed { id: id.to_string(), error: CommandError::new(message) }
}

fn disabled(id: &str, reason: &'static str) -> EngineError {
    EngineError::Disabled { id: id.to_string(), reason }
}

impl<D: Document, V: View<D>> Session<D, V> {
    pub fn new(registry: Arc<Registry<D, V>>, doc: D, counter: u64, options: Options) -> Self {
        Session::with_view(registry, doc, counter, options, V::default())
    }

    pub fn with_view(registry: Arc<Registry<D, V>>, doc: D, counter: u64, options: Options, mut view: V) -> Self {
        view.retain_valid(&doc);
        Session {
            registry,
            options,
            doc,
            view,
            history: NEXT_HISTORY.fetch_add(1, Ordering::Relaxed),
            counter,
            id: 0,
            next_id: 1,
            saved: Some(0),
            undo: Vec::new(),
            redo: Vec::new(),
            weight: 0,
            chain: None,
            journal: VecDeque::new(),
            journal_bytes: 0,
            dropped: Dropped::default(),
            interaction: None,
            groups: Vec::new(),
            poisoned: None,
            read_only: false,
            invalid: None,
        }
    }

    pub fn doc(&self) -> &D {
        &self.doc
    }

    pub fn view(&self) -> &V {
        &self.view
    }

    pub fn counter(&self) -> u64 {
        self.counter
    }

    pub fn registry(&self) -> &Arc<Registry<D, V>> {
        &self.registry
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.last().map(|s| s.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|s| s.label.as_str())
    }

    pub fn undo_origin(&self) -> Option<&str> {
        self.undo.last().and_then(|s| s.origin.as_deref())
    }

    pub fn redo_origin(&self) -> Option<&str> {
        self.redo.last().and_then(|s| s.origin.as_deref())
    }

    pub fn undo_revision(&self) -> Option<u64> {
        self.undo.last().map(|s| s.id)
    }

    pub fn undo_delta(&self) -> Option<&D::Delta> {
        self.undo.last().map(|s| &s.delta)
    }

    pub fn begin_group(&mut self, origin: &str, label: &str) -> Result<(), EngineError> {
        if label.len() > MAX_LABEL {
            return Err(EngineError::TooLong { key: "label".into(), max: MAX_LABEL });
        }
        if origin.is_empty() {
            return Err(failed("a group", "a group needs an origin"));
        }
        self.groups.retain(|g| g.origin != origin);
        if self.groups.len() >= MAX_GROUPS {
            return Err(failed("a group", "too many groups are open at once"));
        }
        self.groups.push(Group { origin: origin.to_string(), label: label.to_string(), top: None, segments: Vec::new(), lost: false });
        Ok(())
    }

    pub fn end_group(&mut self, origin: &str) -> Option<GroupEnd<D::Delta>> {
        let at = self.groups.iter().position(|g| g.origin == origin)?;
        let g = self.groups.remove(at);
        let applied: Vec<Segment<D::Delta>> = g.segments.into_iter().filter(|s| s.applied && s.changes > 0 && s.before != s.after).collect();
        let (before, after) = (applied.first()?.before, applied.last()?.after);
        let changes = applied.iter().fold(0u32, |n, s| n.saturating_add(s.changes));
        let steps = u32::try_from(applied.len()).unwrap_or(u32::MAX);
        let deltas = (!g.lost).then(|| applied.into_iter().map(|s| s.delta).collect());
        Some(GroupEnd { before, after, steps, changes, deltas })
    }

    pub fn grouping(&self, origin: &str) -> bool {
        self.groups.iter().any(|g| g.origin == origin)
    }

    pub fn undo_in_group(&self, origin: &str) -> bool {
        let Some(top) = self.undo.last() else { return false };
        top.origin.as_deref() == Some(origin)
            && self
                .groups
                .iter()
                .find(|g| g.origin == origin)
                .is_some_and(|g| g.segments.iter().any(|s| s.applied && s.before == top.id && s.after == self.id))
    }

    pub fn redo_in_group(&self, origin: &str) -> bool {
        let Some(next) = self.redo.last() else { return false };
        next.origin.as_deref() == Some(origin)
            && self
                .groups
                .iter()
                .find(|g| g.origin == origin)
                .is_some_and(|g| g.segments.iter().any(|s| !s.applied && s.before == self.id && s.after == next.id))
    }

    fn add_to_group(&mut self, at: usize, id: &str, delta: D::Delta, weight: usize, changes: u32) -> Result<bool, EngineError> {
        let Some(g) = self.groups.get(at) else { return Ok(false) };
        let origin = g.origin.clone();
        let label = labelled(&g.label, Some(&origin));
        let on_top = g.top == Some(self.id) && self.undo.last().is_some_and(|s| s.origin.as_deref() == Some(origin.as_str()));
        let kept = delta.clone();
        let before = self.id;
        let base = if on_top { self.undo.last().map(|s| s.id) } else { Some(before) };
        let cleared = if on_top {
            matches!(self.merge_into_top(id, delta, weight)?, Merged::Cleared)
        } else {
            self.id = self.fresh_id();
            self.push_undo(Step { delta, id: before, label, origin: Some(origin.clone()), weight })
        };
        let max = self.options.max_weight;
        let id_now = self.id;
        let top_is_ours = !cleared && self.undo.last().is_some_and(|s| Some(s.id) == base && s.origin.as_deref() == Some(origin.as_str()));
        let Some(g) = self.groups.get_mut(at) else { return Ok(cleared) };
        let joins = on_top && g.segments.last().is_some_and(|s| s.applied && s.after == before);
        if joins {
            let cancelled = Some(id_now) == base;
            if cancelled {
                g.segments.pop();
            } else if let Some(last) = g.segments.last_mut() {
                let whole = std::mem::replace(&mut last.delta, kept.clone());
                match guard(id, || Ok(D::compose(whole, kept))) {
                    Ok(d) => last.delta = d,
                    Err(_) => g.lost = true,
                }
                last.after = id_now;
                last.changes = last.changes.saturating_add(changes);
            }
        } else {
            g.segments.push(Segment { before, after: id_now, changes, delta: kept, applied: true });
        }
        g.top = top_is_ours.then_some(id_now);
        if !g.lost {
            let weight = g.segments.iter().map(|s| guard(id, || Ok(D::weight(&s.delta))).unwrap_or(usize::MAX)).fold(0usize, usize::saturating_add);
            if weight > max {
                g.lost = true;
            }
        }
        Ok(cleared)
    }

    fn group_of(&self, origin: Option<&str>) -> Option<usize> {
        let origin = origin?;
        self.groups.iter().position(|g| g.origin == origin)
    }

    pub fn history(&self) -> u64 {
        self.history
    }

    pub fn revision(&self) -> u64 {
        self.id
    }

    pub fn token(&self) -> crate::cmd::Revision {
        let shown = self.interaction.as_ref().and_then(|it| it.shown);
        crate::cmd::Revision { history: self.history, revision: shown.unwrap_or(self.id) }
    }

    pub fn is_dirty(&self) -> bool {
        self.saved != Some(self.id)
    }

    pub fn mark_unsaved(&mut self) {
        self.saved = None;
    }

    pub fn poisoned(&self) -> Option<&str> {
        self.poisoned.as_deref()
    }

    pub fn read_only(&self) -> bool {
        self.read_only
    }

    pub fn mark_invalid(&mut self, reason: Reason) {
        self.invalid = Some(reason);
    }

    pub fn invalid(&self) -> Option<&Reason> {
        self.invalid.as_ref()
    }

    pub fn set_read_only(&mut self, read_only: bool) -> Result<(), EngineError> {
        if read_only {
            self.no_interaction()?;
        }
        self.read_only = read_only;
        Ok(())
    }

    pub fn journal(&self) -> impl Iterator<Item = &JournalEntry> {
        self.journal.iter().map(|(e, _, _)| e)
    }

    pub fn journal_start_counter(&self) -> u64 {
        self.journal.front().map_or(self.counter, |(_, _, c)| *c)
    }

    pub fn dropped(&self) -> Dropped {
        self.dropped
    }

    pub fn interacting(&self) -> bool {
        self.interaction.is_some()
    }

    pub fn facts(&self) -> Facts<'_, D, V> {
        Facts { doc: &self.doc, view: &self.view, can_undo: self.can_undo(), can_redo: self.can_redo() }
    }

    pub fn mark_saved(&mut self) -> Result<(), EngineError> {
        self.no_interaction()?;
        self.healthy()?;
        self.saved = Some(self.id);
        self.chain = None;
        Ok(())
    }

    pub fn mark_saved_at(&mut self, revision: u64) -> Result<(), EngineError> {
        self.healthy()?;
        self.saved = Some(revision);
        if revision == self.id {
            self.chain = None;
        }
        Ok(())
    }

    fn no_interaction(&self) -> Result<(), EngineError> {
        if self.interaction.is_some() { Err(EngineError::InteractionRunning) } else { Ok(()) }
    }

    fn healthy(&self) -> Result<(), EngineError> {
        match &self.poisoned {
            Some(message) => Err(EngineError::Poisoned { message: message.clone() }),
            None => Ok(()),
        }
    }

    fn writable(&self) -> Result<(), EngineError> {
        if self.read_only { Err(EngineError::ReadOnly) } else { Ok(()) }
    }

    fn fresh_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    fn spec(&self, id: &str) -> Result<(CommandSpec<D, V>, Vec<ParamDoc>), EngineError> {
        self.registry.find(id).map(|(s, d)| (s.clone(), d.clone())).ok_or_else(|| self.registry.unknown(id))
    }

    fn check_enabled(&self, spec: &CommandSpec<D, V>) -> Result<(), EngineError> {
        let facts = self.facts();
        guard(spec.id, || (spec.enabled)(&facts).map_err(|reason| disabled(spec.id, reason)))
    }

    fn poison(&mut self, id: &str, why: String) -> EngineError {
        log::error!("{id}: the session could not be rolled back and is poisoned: {why}");
        self.poisoned = Some(why.clone());
        EngineError::Poisoned { message: why }
    }

    fn apply_or_poison(&mut self, id: &str, delta: &D::Delta) -> Result<(), EngineError> {
        let doc = &mut self.doc;
        match guard(id, || doc.apply(delta).map_err(|why| EngineError::Internal { id: id.to_string(), message: why })) {
            Ok(()) => Ok(()),
            Err(e) => Err(self.poison(id, e.to_string())),
        }
    }

    fn roll_back(&mut self, id: &str, delta: Option<D::Delta>, view: V, next: u64) -> Result<(), EngineError> {
        if let Some(d) = delta {
            let inverse = match guard(id, || Ok(D::invert(&d))) {
                Ok(i) => i,
                Err(e) => return Err(self.poison(id, e.to_string())),
            };
            self.apply_or_poison(id, &inverse)?;
        }
        self.view = view;
        self.counter = next;
        Ok(())
    }

    fn run_recorded(&mut self, spec: &CommandSpec<D, V>, run: crate::cmd::RunFn<D, V>, params: &Params) -> Result<Ran<D::Delta>, EngineError> {
        let view0 = self.view.clone();
        let next0 = self.counter;
        let at = self.token();
        let (doc, view, counter) = (&mut self.doc, &mut self.view, &mut self.counter);
        let result = guard(spec.id, || {
            doc.begin();
            run(&mut Ctx { doc, view, next: counter, at }, params).map_err(|error| EngineError::Failed { id: spec.id.to_string(), error })
        });
        let doc = &mut self.doc;
        let delta = match guard(spec.id, || Ok(doc.end())) {
            Ok(d) => d,
            Err(e) => {
                return Err(self.poison(spec.id, e.to_string()));
            }
        };
        match result {
            Ok(value) => {
                let view_changed = self.view != view0;
                let next_changed = self.counter != next0;
                Ok(Ran { value, delta, view_changed, next_changed })
            }
            Err(e) => {
                self.roll_back(spec.id, delta, view0, next0)?;
                Err(e)
            }
        }
    }

    fn retain_valid_or_roll_back(&mut self, id: &str, delta: &Option<D::Delta>, view0: V, next0: u64) -> Result<(), EngineError> {
        let (doc, view) = (&self.doc, &mut self.view);
        if let Err(e) = guard(id, || {
            view.retain_valid(doc);
            Ok(())
        }) {
            self.roll_back(id, delta.clone(), view0, next0)?;
            return Err(e);
        }
        Ok(())
    }

    fn check_commit(&mut self, id: &str, delta: D::Delta, view0: &V, next0: u64) -> Result<D::Delta, EngineError> {
        let (doc, check) = (&self.doc, self.registry.commit_check());
        let checked = || doc.may_keep(&delta).and_then(|()| check.map_or(Ok(()), |check| check(doc, &delta)));
        match guard(id, || checked().map_err(|error| EngineError::Failed { id: id.to_string(), error })) {
            Ok(()) => Ok(delta),
            Err(e) => {
                self.roll_back(id, Some(delta), view0.clone(), next0)?;
                Err(e)
            }
        }
    }

    fn weigh(&mut self, id: &str, delta: &D::Delta) -> Result<usize, EngineError> {
        guard(id, || Ok(D::weight(delta)))
    }

    pub fn execute(&mut self, id: &str, params: &Value) -> Result<Outcome, EngineError> {
        self.execute_from(id, params, None)
    }

    pub fn execute_from(&mut self, id: &str, params: &Value, origin: Option<&str>) -> Result<Outcome, EngineError> {
        let (spec, docs) = self.spec(id)?;
        let is_query = spec.is_query();
        if self.interaction.is_some() && !is_query {
            return Err(EngineError::InteractionRunning);
        }
        if !is_query {
            self.healthy()?;
        }
        if spec.undoable || !matches!(spec.handler, Handler::Run(_)) {
            self.writable()?;
        }
        self.check_enabled(&spec)?;
        let params = params::validate(&docs, params, spec.undoable)?;
        let run = match spec.handler {
            Handler::Undo => return self.undo().map(|label| Outcome { value: json!({ "undone": label }), history_cleared: false }),
            Handler::Redo => return self.redo().map(|label| Outcome { value: json!({ "redone": label }), history_cleared: false }),
            Handler::Run(run) => run,
        };
        let view0 = self.view.clone();
        let next0 = self.counter;
        let ran = self.run_recorded(&spec, run, &params)?;
        let doc_changed = ran.delta.is_some();
        let refusal = if is_query && (doc_changed || ran.view_changed || ran.next_changed) {
            Some(QUERY_CHANGED)
        } else if doc_changed && !spec.undoable {
            Some(NO_UNDO_STEP)
        } else if ran.next_changed && !doc_changed {
            Some(COUNTER_ONLY)
        } else {
            None
        };
        if let Some(why) = refusal {
            self.roll_back(spec.id, ran.delta, view0, next0)?;
            return Err(failed(spec.id, why));
        }
        self.retain_valid_or_roll_back(spec.id, &ran.delta, view0.clone(), next0)?;
        let mut cleared = false;
        if let Some(delta) = ran.delta {
            let delta = self.check_commit(spec.id, delta, &view0, next0)?;
            let weight = match self.weigh(spec.id, &delta) {
                Ok(w) => w,
                Err(e) => {
                    self.roll_back(spec.id, Some(delta), view0, next0)?;
                    return Err(e);
                }
            };
            let key = params.coalesce().map(str::to_string);
            let chain = self.chain.take();
            let same_chain = matches!((&chain, &key), (Some((cid, ck)), Some(k)) if *cid == spec.id && ck == k);
            let same_origin = self.undo.last().is_some_and(|s| s.origin.as_deref() == origin);
            self.clear_redo();
            if let Some(at) = self.group_of(origin) {
                cleared = self.add_to_group(at, spec.id, delta, weight, 1)?;
                self.chain = None;
            } else if same_chain && same_origin {
                match self.merge_into_top(spec.id, delta, weight)? {
                    Merged::Grown => self.chain = chain,
                    Merged::Gone => {}
                    Merged::Cleared => cleared = true,
                }
            } else {
                let before_id = self.id;
                self.id = self.fresh_id();
                let step = Step { delta, id: before_id, label: labelled(spec.label, origin), origin: origin.map(str::to_string), weight };
                cleared = self.push_undo(step);
                self.chain = if cleared { None } else { key.map(|k| (spec.id, k)) };
            }
        } else if matches!((&self.chain, params.coalesce()), (Some((cid, ck)), Some(k)) if *cid == spec.id && ck == k) {
        } else {
            self.chain = None;
        }
        if (doc_changed || ran.view_changed) && spec.journal {
            self.log(JournalEntry::Command { id: spec.id.to_string(), params: params.to_value() }, next0);
        }
        Ok(Outcome { value: ran.value, history_cleared: cleared })
    }

    fn merge_into_top(&mut self, id: &str, delta: D::Delta, weight: usize) -> Result<Merged, EngineError> {
        let Some(top) = self.undo.pop() else { return Ok(Merged::Gone) };
        let (top_delta, top_id, top_label, top_origin, top_weight) = (top.delta.clone(), top.id, top.label.clone(), top.origin.clone(), top.weight);
        let composed = match guard(id, || {
            let composed = D::compose(top.delta, delta.clone());
            let empty = D::is_empty(&composed);
            let weight = D::weight(&composed);
            Ok((composed, empty, weight))
        }) {
            Ok(c) => c,
            Err(e) => {
                self.undo.push(Step { delta: top_delta, id: top_id, label: top_label, origin: top_origin, weight: top_weight });
                let view = self.view.clone();
                let next = self.counter;
                self.roll_back(id, Some(delta), view, next)?;
                return Err(e);
            }
        };
        self.weight = self.weight.saturating_sub(top_weight);
        let (composed, empty, composed_weight) = composed;
        if empty {
            let back = match guard(id, || Ok(D::invert(&composed))) {
                Ok(back) => back,
                Err(e) => return Err(self.poison(id, e.to_string())),
            };
            self.apply_or_poison(id, &back)?;
            self.id = top_id;
            return Ok(Merged::Gone);
        }
        let _ = weight;
        self.id = self.fresh_id();
        let cleared = self.push_undo(Step { delta: composed, id: top_id, label: top_label, origin: top_origin, weight: composed_weight });
        Ok(if cleared { Merged::Cleared } else { Merged::Grown })
    }

    pub fn undo(&mut self) -> Result<String, EngineError> {
        self.step(true)
    }

    pub fn redo(&mut self) -> Result<String, EngineError> {
        self.step(false)
    }

    fn step(&mut self, undo: bool) -> Result<String, EngineError> {
        self.no_interaction()?;
        self.healthy()?;
        self.writable()?;
        let (from, id) = if undo { (&self.undo, "edit.undo") } else { (&self.redo, "edit.redo") };
        let reason = if undo { crate::cmd::edit::NOTHING_TO_UNDO } else { crate::cmd::edit::NOTHING_TO_REDO };
        let s = from.last().ok_or_else(|| disabled(id, reason))?;
        let (forward, back) = guard(id, || Ok((s.delta.clone(), D::invert(&s.delta))))?;
        let (apply, restore) = if undo { (back, forward) } else { (forward, back) };
        let doc = &mut self.doc;
        if let Err(e) = guard(id, || doc.apply(&apply).map_err(|why| EngineError::Internal { id: id.to_string(), message: why })) {
            let n = u64::try_from(self.undo.len() + self.redo.len()).unwrap_or(u64::MAX);
            self.undo.clear();
            self.redo.clear();
            self.weight = 0;
            self.dropped.steps = self.dropped.steps.saturating_add(n);
            log::error!("{id}: a history step did not fit the document; the history was cleared ({n} steps)");
            return Err(e);
        }
        let (doc, view) = (&self.doc, &mut self.view);
        let view0 = view.clone();
        if let Err(e) = guard(id, || {
            view.retain_valid(doc);
            Ok(())
        }) {
            self.view = view0;
            self.apply_or_poison(id, &restore)?;
            return Err(e);
        }
        let s = if undo { self.undo.pop() } else { self.redo.pop() }.ok_or_else(|| disabled(id, reason))?;
        let (from, to) = if undo { (s.id, self.id) } else { (self.id, s.id) };
        if let Some(g) = s.origin.as_deref().and_then(|o| self.groups.iter_mut().find(|g| g.origin == o))
            && let Some(seg) = g.segments.iter_mut().find(|seg| seg.before == from && seg.after == to && seg.applied == undo)
        {
            seg.applied = !undo;
        }
        let current = Step { delta: s.delta, id: self.id, label: s.label.clone(), origin: s.origin, weight: s.weight };
        self.id = s.id;
        if undo {
            self.redo.push(current)
        } else {
            self.undo.push(current)
        }
        self.chain = None;
        let counter = self.counter;
        self.log(JournalEntry::Command { id: id.to_string(), params: json!({}) }, counter);
        Ok(s.label)
    }

    pub fn batch(&mut self, label: &str, f: impl FnOnce(&mut Batch<'_, D, V>) -> Result<(), EngineError>) -> Result<Outcome, EngineError> {
        self.batch_from(label, None, f)
    }

    pub fn batch_from(
        &mut self,
        label: &str,
        origin: Option<&str>,
        f: impl FnOnce(&mut Batch<'_, D, V>) -> Result<(), EngineError>,
    ) -> Result<Outcome, EngineError> {
        self.no_interaction()?;
        self.healthy()?;
        if label.len() > MAX_LABEL {
            return Err(EngineError::TooLong { key: "label".into(), max: MAX_LABEL });
        }
        let view0 = self.view.clone();
        let next0 = self.counter;
        let mut b = Batch { session: self, deltas: Vec::new(), commands: Vec::new(), results: Vec::new() };
        let result = guard("a batch", || f(&mut b));
        let Batch { deltas, commands, results, .. } = b;
        if let Err(e) = result {
            for d in deltas.iter().rev() {
                self.roll_back("a batch", Some(d.clone()), view0.clone(), next0)?;
            }
            self.view = view0;
            self.counter = next0;
            return Err(e);
        }
        let changed = deltas.len();
        let mut whole: Option<D::Delta> = None;
        for d in deltas {
            whole = Some(match whole {
                None => d,
                Some(w) => match guard("a batch", || Ok(D::compose(w, d))) {
                    Ok(c) => c,
                    Err(e) => return Err(self.poison("a batch", e.to_string())),
                },
            });
        }
        let doc_changed = whole.is_some();
        let view_changed = self.view != view0;
        self.retain_valid_or_roll_back("a batch", &whole, view0.clone(), next0)?;
        let whole = match whole {
            Some(d) => Some(self.check_commit("a batch", d, &view0, next0)?),
            None => None,
        };
        self.chain = None;
        let mut cleared = false;
        if let Some(delta) = whole {
            let weight = match self.weigh("a batch", &delta) {
                Ok(w) => w,
                Err(e) => {
                    self.roll_back("a batch", Some(delta), view0, next0)?;
                    return Err(e);
                }
            };
            self.clear_redo();
            if let Some(at) = self.group_of(origin) {
                cleared = self.add_to_group(at, "a batch", delta, weight, u32::try_from(changed).unwrap_or(u32::MAX))?;
            } else {
                let before_id = self.id;
                self.id = self.fresh_id();
                cleared = self.push_undo(Step { delta, id: before_id, label: labelled(label, origin), origin: origin.map(str::to_string), weight });
            }
        }
        if doc_changed || view_changed {
            self.log(JournalEntry::Batch { label: label.to_string(), commands }, next0);
        }
        Ok(Outcome { value: Value::Array(results), history_cleared: cleared })
    }

    pub fn replay(&mut self, entry: &JournalEntry) -> Result<Outcome, EngineError> {
        match entry {
            JournalEntry::Command { id, params } => self.execute(id, params),
            JournalEntry::Batch { label, commands } => self.batch(label, |b| {
                for (id, params) in commands {
                    b.execute(id, params)?;
                }
                Ok(())
            }),
        }
    }

    pub fn begin_interaction(&mut self, id: &str) -> Result<(), EngineError> {
        self.no_interaction()?;
        self.healthy()?;
        self.writable()?;
        let (spec, _) = self.spec(id)?;
        if !spec.undoable || !matches!(spec.handler, Handler::Run(_)) {
            return Err(failed(spec.id, NOT_A_GESTURE));
        }
        self.check_enabled(&spec)?;
        self.chain = None;
        self.interaction = Some(Interaction { id: spec.id, view: self.view.clone(), next: self.counter, last: None, shown: None });
        Ok(())
    }

    fn back_to_base(&mut self) -> Result<(), EngineError> {
        let Some(it) = self.interaction.as_mut() else { return Err(EngineError::NoInteraction) };
        let id = it.id;
        let (view, next) = (it.view.clone(), it.next);
        let last = it.last.take().map(|(_, _, d)| d);
        it.shown = None;
        self.roll_back(id, last, view, next)
    }

    pub fn preview(&mut self, params: &Value) -> Result<Value, EngineError> {
        let id = self.interaction.as_ref().ok_or(EngineError::NoInteraction)?.id;
        self.healthy()?;
        let (spec, docs) = self.spec(id)?;
        let Handler::Run(run) = spec.handler else { return Err(EngineError::NoInteraction) };
        self.back_to_base()?;
        let p = params::validate(&docs, params, true)?;
        let view0 = self.view.clone();
        let next0 = self.counter;
        let ran = self.run_recorded(&spec, run, &p)?;
        if ran.next_changed && ran.delta.is_none() {
            self.roll_back(spec.id, ran.delta, view0, next0)?;
            return Err(failed(spec.id, COUNTER_ONLY));
        }
        self.retain_valid_or_roll_back(spec.id, &ran.delta, view0, next0)?;
        let shown = ran.delta.is_some().then(|| self.fresh_id());
        if let (Some(it), Some(delta)) = (self.interaction.as_mut(), ran.delta) {
            it.last = Some((p, ran.value.clone(), delta));
            it.shown = shown;
        }
        Ok(ran.value)
    }

    pub fn commit(&mut self) -> Result<Outcome, EngineError> {
        let it = self.interaction.take().ok_or(EngineError::NoInteraction)?;
        self.chain = None;
        match it.last {
            Some((params, value, delta)) => {
                let delta = self.check_commit(it.id, delta, &it.view, it.next)?;
                let weight = match self.weigh(it.id, &delta) {
                    Ok(w) => w,
                    Err(e) => {
                        self.roll_back(it.id, Some(delta), it.view, it.next)?;
                        return Err(e);
                    }
                };
                let label = self.spec(it.id).map(|(s, _)| s.label.to_string()).unwrap_or_default();
                self.clear_redo();
                let before_id = self.id;
                self.id = self.fresh_id();
                let cleared = self.push_undo(Step { delta, id: before_id, label, origin: None, weight });
                let mut p = params.to_value();
                if let Value::Object(m) = &mut p {
                    m.remove(params::COALESCE);
                }
                self.log(JournalEntry::Command { id: it.id.to_string(), params: p }, it.next);
                Ok(Outcome { value, history_cleared: cleared })
            }
            None => {
                self.view = it.view;
                self.counter = it.next;
                Ok(Outcome { value: Value::Null, history_cleared: false })
            }
        }
    }

    pub fn cancel(&mut self) -> Result<(), EngineError> {
        if self.interaction.is_none() {
            return Err(EngineError::NoInteraction);
        }
        let r = self.back_to_base();
        self.interaction = None;
        r
    }

    pub fn trial<T>(&mut self, id: &str, params: &Value, read: impl FnOnce(&D, Option<&D::Delta>) -> T) -> Result<T, EngineError> {
        let at = self.doc.stamp();
        let read = self.run_and_take_back(id, params, read);
        if self.poisoned.is_none() {
            self.doc.back_at(at);
        }
        read
    }

    fn run_and_take_back<T>(&mut self, id: &str, params: &Value, read: impl FnOnce(&D, Option<&D::Delta>) -> T) -> Result<T, EngineError> {
        self.no_interaction()?;
        self.healthy()?;
        self.writable()?;
        let (spec, docs) = self.spec(id)?;
        let run = match spec.handler {
            Handler::Run(run) if spec.undoable => run,
            _ => return Err(failed(spec.id, NOT_A_TRIAL)),
        };
        self.check_enabled(&spec)?;
        let params = params::validate(&docs, params, true)?;
        let (view0, next0) = (self.view.clone(), self.counter);
        let ran = self.run_recorded(&spec, run, &params)?;
        if ran.next_changed && ran.delta.is_none() {
            self.roll_back(spec.id, None, view0, next0)?;
            return Err(failed(spec.id, COUNTER_ONLY));
        }
        let delta = match ran.delta {
            Some(delta) => Some(self.check_commit(spec.id, delta, &view0, next0)?),
            None => None,
        };
        let doc = &self.doc;
        let read = guard(spec.id, || Ok(read(doc, delta.as_ref())));
        self.roll_back(spec.id, delta, view0, next0)?;
        read
    }

    fn clear_redo(&mut self) {
        for s in self.redo.drain(..) {
            self.weight = self.weight.saturating_sub(s.weight);
        }
        for g in &mut self.groups {
            g.segments.retain(|s| s.applied);
        }
    }

    fn push_undo(&mut self, s: Step<D::Delta>) -> bool {
        if s.weight > self.options.max_weight {
            let n = u64::try_from(self.undo.len() + self.redo.len() + 1).unwrap_or(u64::MAX);
            self.undo.clear();
            self.redo.clear();
            self.weight = 0;
            self.dropped.steps = self.dropped.steps.saturating_add(n);
            log::warn!(
                "an undo step of {} bytes is over the history's {}-byte cap: the history was cleared ({n} steps)",
                s.weight,
                self.options.max_weight
            );
            return true;
        }
        self.weight = self.weight.saturating_add(s.weight);
        self.undo.push(s);
        self.enforce_caps();
        false
    }

    fn enforce_caps(&mut self) {
        while self.undo.len() + self.redo.len() > self.options.max_steps || self.weight > self.options.max_weight {
            let gone = if !self.undo.is_empty() {
                self.undo.remove(0)
            } else if !self.redo.is_empty() {
                self.redo.remove(0)
            } else {
                break;
            };
            self.weight = self.weight.saturating_sub(gone.weight);
            self.dropped.steps = self.dropped.steps.saturating_add(1);
            log::info!("the oldest undo step ({}) was dropped to keep the history within its caps", gone.label);
        }
    }

    fn log(&mut self, entry: JournalEntry, counter_before: u64) {
        let size = entry_size(&entry);
        self.journal_bytes = self.journal_bytes.saturating_add(size);
        self.journal.push_back((entry, size, counter_before));
        while self.journal.len() > self.options.max_journal || self.journal_bytes > self.options.max_journal_bytes {
            let Some((_, gone, _)) = self.journal.pop_front() else { break };
            self.journal_bytes = self.journal_bytes.saturating_sub(gone);
            self.dropped.journal = self.dropped.journal.saturating_add(1);
            log::info!("the oldest journal entry was dropped to keep the journal within its caps");
        }
    }
}

fn entry_size(e: &JournalEntry) -> usize {
    let m = |v: &Value| params::measure(v).unwrap_or(params::MAX_BYTES);
    match e {
        JournalEntry::Command { id, params } => id.len().saturating_add(m(params)),
        JournalEntry::Batch { label, commands } => {
            commands.iter().map(|(id, p)| id.len().saturating_add(m(p))).fold(label.len(), usize::saturating_add)
        }
    }
}

pub struct Batch<'a, D: Document, V> {
    session: &'a mut Session<D, V>,
    deltas: Vec<D::Delta>,
    commands: Vec<(String, Value)>,
    results: Vec<Value>,
}

impl<D: Document, V: View<D>> Batch<'_, D, V> {
    pub fn execute(&mut self, id: &str, params: &Value) -> Result<Value, EngineError> {
        if self.results.len() >= MAX_BATCH {
            return Err(failed("a batch", BATCH_TOO_LONG));
        }
        let (spec, docs) = self.session.spec(id)?;
        if spec.undoable {
            self.session.writable()?;
        }
        let facts = self.session.facts();
        (spec.enabled)(&facts).map_err(|reason| disabled(spec.id, reason))?;
        let params = params::validate(&docs, params, spec.undoable)?;
        let Handler::Run(run) = spec.handler else { return Err(EngineError::NotInBatch { id: spec.id.to_string() }) };
        let view0 = self.session.view.clone();
        let next0 = self.session.counter;
        let ran = self.session.run_recorded(&spec, run, &params)?;
        let doc_changed = ran.delta.is_some();
        let is_query = spec.is_query();
        let refusal = if is_query && (doc_changed || ran.view_changed || ran.next_changed) {
            Some(QUERY_CHANGED)
        } else if doc_changed && !spec.undoable {
            Some(NO_UNDO_STEP)
        } else if ran.next_changed && !doc_changed {
            Some(COUNTER_ONLY)
        } else {
            None
        };
        if let Some(why) = refusal {
            self.session.roll_back(spec.id, ran.delta, view0, next0)?;
            return Err(failed(spec.id, why));
        }
        if let Some(d) = ran.delta {
            self.deltas.push(d);
        }
        if spec.journal {
            let mut p = params.to_value();
            if let Value::Object(m) = &mut p {
                m.remove(params::COALESCE);
            }
            self.commands.push((spec.id.to_string(), p));
        }
        self.results.push(ran.value.clone());
        Ok(ran.value)
    }

    pub fn doc(&self) -> &D {
        &self.session.doc
    }

    pub fn view(&self) -> &V {
        &self.session.view
    }
}
