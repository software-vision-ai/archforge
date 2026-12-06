//! What the figures read of a model (398-M): the store itself for an authored diagram, or a view
//! of it that pays for each read for an effective one (`crate::effective::read::Metered`). The
//! figure helpers ([`crate::figures`], [`crate::modifiers`], [`crate::qualifiers`],
//! [`crate::applications::applied_to`]) read only through it, so the same code draws both, and
//! what draws an effective result reads nothing it has not paid for.

use std::collections::HashMap;
use std::sync::Arc;

use archforge_mof::{ClassId, Invalid, Obj, PropId, Store, Universe, Value};

/// The reads a figure makes of a model: an element's own values, the stored lists it holds, its
/// container and the elements that refer to it.
pub trait Reads {
    /// The metamodel the model is read by.
    fn universe(&self) -> &Arc<Universe>;
    /// The metaclass of `obj`.
    fn class_of(&self, obj: Obj) -> Result<ClassId, Invalid>;
    /// Whether `obj` is alive.
    fn is_alive(&self, obj: Obj) -> bool;
    /// The single value `prop` of `obj` holds.
    fn get(&self, obj: Obj, prop: PropId) -> Result<Value, Invalid>;
    /// The values the list `prop` of `obj` holds, copied.
    fn list(&self, obj: Obj, prop: PropId) -> Result<Vec<Value>, Invalid>;
    /// The values the list `prop` of `obj` holds, walked in place, one by one; none when there is
    /// no such list.
    fn walk(&self, obj: Obj, prop: PropId) -> impl Iterator<Item = Value> + '_;
    /// The element that holds `obj`, with the property it holds it by.
    fn container(&self, obj: Obj) -> Result<Option<(Obj, PropId)>, Invalid>;
    /// The elements that refer to `obj` through a stored non-composite property, with it.
    fn referrers(&self, obj: Obj) -> Vec<(Obj, PropId)>;
    /// Whether a read was stopped by the budget: what is read after it is thrown away.
    fn stopped(&self) -> bool {
        false
    }
    /// What `f` makes with the places found in the lists walked for one ([`Places`]), kept as long
    /// as the reader keeps them: for the one call on the store, for the request on an effective
    /// scene's reader.
    fn with_places<T>(&self, f: impl FnOnce(&mut Places) -> T) -> T {
        f(&mut Places::default())
    }
}

/// The place of each element a holder lists by a property, by the holder and the property: each
/// list walked once, however many places are found in it.
#[derive(Debug, Default)]
pub struct Places(HashMap<(Obj, PropId), HashMap<Obj, usize>>);

impl Places {
    /// Where `holder` first lists `o` under `prop`, as `store` reads it; none when it does not.
    pub fn place<S: Reads + ?Sized>(&mut self, store: &S, holder: Obj, prop: PropId, o: Obj) -> Option<usize> {
        let listed = self.0.entry((holder, prop)).or_insert_with(|| {
            let mut at = HashMap::new();
            for (k, v) in store.walk(holder, prop).enumerate() {
                if let Some(listed) = v.as_ref() {
                    at.entry(listed).or_insert(k);
                }
            }
            at
        });
        listed.get(&o).copied()
    }

    /// Forgets every list walked.
    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }
}

impl Reads for Store {
    fn universe(&self) -> &Arc<Universe> {
        Store::universe(self)
    }

    fn class_of(&self, obj: Obj) -> Result<ClassId, Invalid> {
        Store::class_of(self, obj)
    }

    fn is_alive(&self, obj: Obj) -> bool {
        Store::is_alive(self, obj)
    }

    fn get(&self, obj: Obj, prop: PropId) -> Result<Value, Invalid> {
        Store::get(self, obj, prop)
    }

    fn list(&self, obj: Obj, prop: PropId) -> Result<Vec<Value>, Invalid> {
        Store::list(self, obj, prop)
    }

    fn walk(&self, obj: Obj, prop: PropId) -> impl Iterator<Item = Value> + '_ {
        self.listed(obj, prop).unwrap_or(&[]).iter().cloned()
    }

    fn container(&self, obj: Obj) -> Result<Option<(Obj, PropId)>, Invalid> {
        Store::container(self, obj)
    }

    fn referrers(&self, obj: Obj) -> Vec<(Obj, PropId)> {
        Store::referrers(self, obj)
    }
}
