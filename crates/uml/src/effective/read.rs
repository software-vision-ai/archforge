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
//! card, a row or a line reads of its authored source spends a unit for the source and one for each
//! element the values read name beyond it ([`Reached`], `Reader::values`); an operation's
//! parameters are each paid for before any is read (`Reader::held`); what they build spends by its
//! size ([`super::built::Built`]).

use std::sync::Arc;

use archforge_mof::{ClassId, Invalid, Obj, PropId, Store, Uuid, Value};

use super::Role;
use super::resolve::ResolveError;
use crate::figures::{LineWords, OperationValues, PropertyValues};
use crate::limits::{Budget, Stopped};
use crate::merge::classifiers::{conforms, role};
use crate::named_element;

/// What a value read of one element tells of the other elements it was read from: each it names
/// beyond that one, which [`Reader::values`] spends a unit for.
pub trait Reached {
    /// The elements read beyond the one the value is of.
    fn reached(&self) -> usize;
}

impl Reached for bool {
    /// None: a flag or a kind is the element's own.
    fn reached(&self) -> usize {
        0
    }
}

impl Reached for String {
    /// None: a name is the element's own.
    fn reached(&self) -> usize {
        0
    }
}

impl Reached for Vec<String> {
    /// Each name, as the stereotypes applied to an element are each read.
    fn reached(&self) -> usize {
        self.len()
    }
}

impl Reached for PropertyValues {
    /// Its type, its default and each word in its braces.
    fn reached(&self) -> usize {
        let one = |b: bool| usize::from(b);
        one(self.type_name.is_some()).saturating_add(one(self.default.is_some())).saturating_add(self.braces.len())
    }
}

impl Reached for OperationValues {
    /// None more: its parameters are paid for before it is read ([`Reader::held`]).
    fn reached(&self) -> usize {
        0
    }
}

impl Reached for Vec<Arc<str>> {
    /// Each name, as the stereotypes applied to an element are each read.
    fn reached(&self) -> usize {
        self.len()
    }
}

impl Reached for Option<Arc<str>> {
    /// None: a name is the element's own.
    fn reached(&self) -> usize {
        0
    }
}

impl Reached for Option<LineWords> {
    /// Each end that writes a role or a text, each qualifier, and each stereotype applied.
    fn reached(&self) -> usize {
        let Some(words) = self else { return 0 };
        let ends = words.line.ends.iter().zip(&words.roles);
        let ends = ends.map(|(e, role)| usize::from(e.text.is_some() || role.is_some()).saturating_add(e.qualifiers.len()));
        ends.fold(words.stereotypes.len(), usize::saturating_add)
    }
}

impl<A: Reached, B: Reached> Reached for (A, B) {
    fn reached(&self) -> usize {
        self.0.reached().saturating_add(self.1.reached())
    }
}

impl<A: Reached, B: Reached, C: Reached> Reached for (A, B, C) {
    fn reached(&self) -> usize {
        self.0.reached().saturating_add(self.1.reached()).saturating_add(self.2.reached())
    }
}

impl<A: Reached, B: Reached, C: Reached, D: Reached> Reached for (A, B, C, D) {
    fn reached(&self) -> usize {
        (&self.0, &self.1, &self.2).reached().saturating_add(self.3.reached())
    }
}

impl<T: Reached> Reached for &T {
    fn reached(&self) -> usize {
        (**self).reached()
    }
}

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

    /// The live elements the stored multi-valued property `prop` of `obj` holds, a unit for each
    /// value it holds, spent from its length before any is copied or read; none when `obj` has no
    /// such property.
    pub(super) fn held(&mut self, obj: Obj, prop: PropId) -> Result<Vec<Obj>, Stopped> {
        self.reach(self.store.list_len(obj, prop).unwrap_or(0))?;
        let held = self.store.list(obj, prop).unwrap_or_default();
        Ok(held.iter().filter_map(Value::as_ref).filter(|o| self.store.is_alive(*o)).collect())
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
    /// ends, its parameters, the stereotypes applied to it): how a card, a row or a line reads its
    /// source. A unit before it reads, for `element`, and one after for each element the values
    /// name beyond it ([`Reached`]).
    pub(super) fn values<T: Reached>(&mut self, element: Obj, values: impl FnOnce(&Store, Obj) -> T) -> Result<T, Stopped> {
        self.reach(1)?;
        let made = values(self.store, element);
        self.reach(made.reached())?;
        Ok(made)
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
