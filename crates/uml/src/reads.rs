//! What the figures read of a model (398-M): the store itself for an authored diagram, or a view
//! of it that pays for each read for an effective one (`crate::effective::read::Metered`). The
//! figure helpers ([`crate::figures`], [`crate::modifiers`], [`crate::qualifiers`],
//! [`crate::applications::applied_to`]) read only through it, so the same code draws both, and
//! what draws an effective result reads nothing it has not paid for.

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
    /// Where `holder` first lists `o` under `prop`; none when it does not.
    fn place(&self, holder: Obj, prop: PropId, o: Obj) -> Option<usize> {
        self.walk(holder, prop).position(|v| v.as_ref() == Some(o))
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
