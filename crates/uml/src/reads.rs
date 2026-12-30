use std::collections::HashMap;
use std::sync::Arc;

use archforge_mof::{ClassId, Invalid, Obj, PropId, Store, Universe, Value};

pub trait Reads {
    fn universe(&self) -> &Arc<Universe>;
    fn class_of(&self, obj: Obj) -> Result<ClassId, Invalid>;
    fn is_alive(&self, obj: Obj) -> bool;
    fn get(&self, obj: Obj, prop: PropId) -> Result<Value, Invalid>;
    fn list(&self, obj: Obj, prop: PropId) -> Result<Vec<Value>, Invalid>;
    fn walk(&self, obj: Obj, prop: PropId) -> impl Iterator<Item = Value> + '_;
    fn container(&self, obj: Obj) -> Result<Option<(Obj, PropId)>, Invalid>;
    fn referrers(&self, obj: Obj) -> Vec<(Obj, PropId)>;
    fn stopped(&self) -> bool {
        false
    }
    fn with_places<T>(&self, f: impl FnOnce(&mut Places) -> T) -> T {
        f(&mut Places::default())
    }
}

#[derive(Debug, Default)]
pub struct Places(HashMap<(Obj, PropId), HashMap<Obj, usize>>);

impl Places {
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
