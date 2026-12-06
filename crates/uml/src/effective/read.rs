//! The store as the effective resolver reads it (AR-874): a [`Reader`] holds the store and the
//! request's budget, and every read the resolver makes goes through it, spending from the budget
//! before it reads, so no loop of the resolver can read without paying for it, and a cancel stops
//! it at a read.
//!
//! A read spends a unit for each element it reaches: each one a list or the referrers give, the
//! holder a container read gives, the element a UUID or a reference names. What a read gives of an
//! element the resolver holds already, its metaclass, its UUID, whether it is alive, its name, is
//! part of reaching that element and spends nothing more. Work that is no read, each contribution,
//! route edge, carrier edge and finding the result records, spends a unit each (`Reader::spend`).
//! The import and merge passes the resolver calls read the store and spend from the same budget by
//! their own rules (`Reader::lend`). The renderer and the scene read through it too (398-M): what a
//! card, a row or a line reads of its authored source spends a unit (`Reader::values`), and each
//! entry, card, row and line they build a unit more.

use archforge_mof::{ClassId, Invalid, Obj, PropId, Store, Uuid, Value};

use super::Role;
use super::resolve::ResolveError;
use crate::limits::{Budget, Stopped};
use crate::merge::classifiers::{conforms, role};
use crate::named_element;

/// The store `store` read on `budget`, and the units its reads spent.
#[derive(Debug)]
pub struct Reader<'s, 'b, 'c> {
    store: &'s Store,
    budget: &'b mut Budget<'c>,
    reads: u64,
}

impl<'s, 'b, 'c> Reader<'s, 'b, 'c> {
    /// Reads of `store` that spend from `budget`.
    pub fn new(store: &'s Store, budget: &'b mut Budget<'c>) -> Reader<'s, 'b, 'c> {
        Reader { store, budget, reads: 0 }
    }

    /// The units the reads made so far spent: one for each element they reached.
    pub fn reads(&self) -> u64 {
        self.reads
    }

    /// Reads the request's cancel flag now ([`Budget::check`]): where a request starts.
    pub(super) fn check(&mut self) -> Result<(), Stopped> {
        self.budget.check()
    }

    /// Spends `units` for the elements a read reaches, before it reads them.
    fn reach(&mut self, units: usize) -> Result<(), Stopped> {
        let units = u64::try_from(units).unwrap_or(u64::MAX);
        self.budget.tick(units)?;
        self.reads = self.reads.saturating_add(units);
        Ok(())
    }

    /// Spends `units` of work that is no read: the contributions, route edges, carrier edges and
    /// findings the result records, a unit each.
    pub(super) fn spend(&mut self, units: usize) -> Result<(), Stopped> {
        self.budget.tick(u64::try_from(units).unwrap_or(u64::MAX))
    }

    /// The elements the multi-valued property `prop` of `obj` holds, a unit each.
    pub(super) fn list(&mut self, obj: Obj, prop: PropId) -> Result<Vec<Obj>, ResolveError> {
        let found: Vec<Obj> = self.store.list(obj, prop)?.iter().filter_map(Value::as_ref).collect();
        self.reach(found.len())?;
        Ok(found)
    }

    /// The elements that refer to `obj` through a stored non-composite property, with it, a unit
    /// each.
    pub(super) fn referrers(&mut self, obj: Obj) -> Result<Vec<(Obj, PropId)>, ResolveError> {
        let found = self.store.referrers(obj);
        self.reach(found.len())?;
        Ok(found)
    }

    /// The element that holds `obj`, with the property it holds it by, a unit.
    pub(super) fn container(&mut self, obj: Obj) -> Result<Option<(Obj, PropId)>, ResolveError> {
        self.reach(1)?;
        Ok(self.store.container(obj)?)
    }

    /// The element `uuid` names, a unit.
    pub(super) fn by_uuid(&mut self, uuid: Uuid) -> Result<Option<Obj>, Stopped> {
        self.reach(1)?;
        Ok(self.store.by_uuid(uuid))
    }

    /// The element the single-valued property `prop` of `obj` refers to, a unit when there is one,
    /// alive or not.
    pub(super) fn reference(&mut self, obj: Obj, prop: PropId) -> Result<Option<Obj>, ResolveError> {
        let found = self.store.get(obj, prop)?.as_ref();
        self.reach(usize::from(found.is_some()))?;
        Ok(found)
    }

    /// What `values` makes of `element`'s own values and the elements they name (its type, its
    /// ends, the stereotypes applied to it), a unit: how a card, a row or a line reads its source.
    pub(super) fn values<T>(&mut self, element: Obj, values: impl FnOnce(&Store, Obj) -> T) -> Result<T, Stopped> {
        self.reach(1)?;
        Ok(values(self.store, element))
    }

    /// The name of the metaclass `class`, as UML names it.
    pub(super) fn metaclass_name(&self, class: ClassId) -> String {
        self.store.universe().class(class).map(|c| c.name.to_string()).unwrap_or_default()
    }

    /// The metaclass of `obj`.
    pub(super) fn class_of(&self, obj: Obj) -> Result<ClassId, Invalid> {
        self.store.class_of(obj)
    }

    /// The UUID of `obj`.
    pub(super) fn uuid(&self, obj: Obj) -> Result<Uuid, Invalid> {
        self.store.uuid(obj)
    }

    /// Whether `obj` is alive.
    pub(super) fn is_alive(&self, obj: Obj) -> bool {
        self.store.is_alive(obj)
    }

    /// Whether the metaclass `class` has the property `prop`.
    pub(super) fn has(&self, class: ClassId, prop: PropId) -> bool {
        self.store.universe().has(class, prop)
    }

    /// Whether the metaclass `class` is `of` or a kind of it.
    pub(super) fn conforms(&self, class: ClassId, of: ClassId) -> bool {
        conforms(self.store, class, of)
    }

    /// The role of an element of the metaclass `class` held by one of `holder`
    /// ([`crate::merge::classifiers::role`]).
    pub(super) fn role(&self, holder: ClassId, class: ClassId) -> Role {
        role(self.store, holder, class)
    }

    /// The name of `element`, empty when it has none or is no named element (an import, a
    /// generalization).
    pub(super) fn name(&self, element: Obj) -> Result<Box<str>, Invalid> {
        if !self.has(self.class_of(element)?, named_element::NAME) {
            return Ok(Box::default());
        }
        Ok(match self.store.get(element, named_element::NAME)? {
            Value::Str(name) => Box::from(&*name),
            _ => Box::default(),
        })
    }

    /// How `element` reads in a display path: its name, or its UUID when it has none.
    pub(super) fn shown(&self, element: Obj) -> Result<String, Invalid> {
        let own = self.name(element)?;
        Ok(if own.is_empty() { self.uuid(element)?.to_string() } else { own.into() })
    }

    /// The store and the budget, lent to a pass that reads the store and spends from the budget by
    /// its own rules: the imports' ([`crate::imports`]) and the merge rules' ([`crate::merge`]).
    pub(super) fn lend(&mut self) -> (&'s Store, &mut Budget<'c>) {
        (self.store, self.budget)
    }
}
