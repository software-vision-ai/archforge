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
//! their own rules (`Reader::lend`). The renderer and the scene read through it too (398-M): a
//! card, a row or a line reads its authored source through a [`Metered`] view, a unit for the
//! source and one for each element its reads reach beyond it, each paid before it is read
//! (`Reader::values`); an operation's parameters are each paid for before any is read
//! (`Reader::held`); what they build spends by its
//! size ([`super::built::Built`]).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use archforge_mof::{ClassId, Invalid, Obj, PropId, Store, Universe, Uuid, Value};

use super::Role;
use super::resolve::ResolveError;
use crate::limits::{Budget, Stopped};
use crate::merge::classifiers::{conforms, role};
use crate::named_element;
use crate::reads::Reads;

/// The store `store` read on `budget`, and the units its reads spent.
#[derive(Debug)]
pub struct Reader<'s, 'b, 'c> {
    store: &'s Store,
    budget: &'b mut Budget<'c>,
    reads: u64,
    /// The places found in each list walked for one ([`Reads::place`]), kept for the request.
    places: Places,
}

/// The place of each element a holder lists by a property, by the holder and the property.
type Places = HashMap<(Obj, PropId), HashMap<Obj, usize>>;

impl<'s, 'b, 'c> Reader<'s, 'b, 'c> {
    /// Reads of `store` that spend from `budget`.
    pub fn new(store: &'s Store, budget: &'b mut Budget<'c>) -> Reader<'s, 'b, 'c> {
        Reader { store, budget, reads: 0, places: Places::new() }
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
    /// each, paid as each is taken.
    pub(super) fn referrers(&mut self, obj: Obj) -> Result<Vec<(Obj, PropId)>, ResolveError> {
        let store = self.store;
        let mut found = Vec::new();
        for r in store.referring(obj) {
            self.reach(1)?;
            found.push(r);
        }
        Ok(found)
    }

    /// The live elements the stored multi-valued property `prop` of `obj` holds, a unit for each
    /// value it holds, paid as each is taken; none when `obj` has no such property.
    pub(super) fn held(&mut self, obj: Obj, prop: PropId) -> Result<Vec<Obj>, Stopped> {
        let store = self.store;
        let mut held = Vec::new();
        for v in store.listed(obj, prop).unwrap_or(&[]) {
            self.reach(1)?;
            held.extend(v.as_ref().filter(|o| store.is_alive(*o)));
        }
        Ok(held)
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
    /// source. A unit before it reads, for `element`; what `values` reads beyond it is read through
    /// a [`Metered`] view, which pays for each element as it reaches it. The store itself is never
    /// lent: what draws an effective result reads nothing it has not paid for.
    pub(super) fn values<T>(&mut self, element: Obj, values: impl FnOnce(&Metered<'_, '_, 'c>, Obj) -> T) -> Result<T, Stopped> {
        self.reach(1)?;
        let metered = Metered {
            store: self.store,
            budget: RefCell::new(&mut *self.budget),
            places: RefCell::new(&mut self.places),
            reads: Cell::new(0),
            stopped: Cell::new(None),
        };
        let made = values(&metered, element);
        self.reads = self.reads.saturating_add(metered.reads.get());
        match metered.stopped.get() {
            Some(stopped) => Err(stopped),
            None => Ok(made),
        }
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

/// The store as a card, a row or a line of an effective result reads it ([`Reader::values`]): each
/// read pays from the request's budget before it is made, as the resolver's do. An element's own
/// values, its metaclass and whether it is alive are part of reaching it and spend nothing more; a
/// reference read spends a unit for the element it names, a list a unit for each value it holds,
/// paid from its length before it is copied or, walked in place, for each value before it is
/// taken, the referrers a unit each before each is taken, and a container a unit; a read that
/// spends nothing still counts toward the next cancel check ([`Budget::look`]). A list walked for
/// a place in it is walked once for the request ([`Reads::place`]). Once the budget
/// stops a read, every read after it reads as nothing, and what was read is dropped for the stop.
pub struct Metered<'s, 'b, 'c> {
    store: &'s Store,
    budget: RefCell<&'b mut Budget<'c>>,
    places: RefCell<&'b mut Places>,
    reads: Cell<u64>,
    stopped: Cell<Option<Stopped>>,
}

impl Metered<'_, '_, '_> {
    /// Whether `units` were paid for: none once a read was stopped.
    fn pay(&self, units: usize) -> bool {
        if self.stopped.get().is_some() {
            return false;
        }
        let units = u64::try_from(units).unwrap_or(u64::MAX);
        match self.budget.borrow_mut().tick(units) {
            Ok(()) => {
                self.reads.set(self.reads.get().saturating_add(units));
                true
            }
            Err(stopped) => {
                self.stopped.set(Some(stopped));
                false
            }
        }
    }

    /// Whether a read that spends nothing was counted toward the next cancel check
    /// ([`Budget::look`]): none once a read was stopped.
    fn look(&self) -> bool {
        if self.stopped.get().is_some() {
            return false;
        }
        match self.budget.borrow_mut().look() {
            Ok(()) => true,
            Err(stopped) => {
                self.stopped.set(Some(stopped));
                false
            }
        }
    }

    /// What a read stopped by the budget reads as.
    fn stopped<T>(&self, obj: Obj) -> Result<T, Invalid> {
        Err(Invalid::NoSuchObject(obj))
    }
}

impl Reads for Metered<'_, '_, '_> {
    fn universe(&self) -> &Arc<Universe> {
        self.store.universe()
    }

    fn class_of(&self, obj: Obj) -> Result<ClassId, Invalid> {
        self.store.class_of(obj)
    }

    fn is_alive(&self, obj: Obj) -> bool {
        self.store.is_alive(obj)
    }

    fn get(&self, obj: Obj, prop: PropId) -> Result<Value, Invalid> {
        if self.stopped.get().is_some() {
            return self.stopped(obj);
        }
        let value = self.store.get(obj, prop)?;
        let read = if matches!(value, Value::Ref(_)) { self.pay(1) } else { self.look() };
        if !read {
            return self.stopped(obj);
        }
        Ok(value)
    }

    fn list(&self, obj: Obj, prop: PropId) -> Result<Vec<Value>, Invalid> {
        let mut out = Vec::new();
        for v in self.store.listed(obj, prop)? {
            if !self.pay(1) {
                return self.stopped(obj);
            }
            out.push(v.clone());
        }
        Ok(out)
    }

    fn place(&self, holder: Obj, prop: PropId, o: Obj) -> Option<usize> {
        if let Some(listed) = self.places.borrow().get(&(holder, prop)) {
            return listed.get(&o).copied();
        }
        let mut at = HashMap::new();
        for (k, v) in self.walk(holder, prop).enumerate() {
            if let Some(listed) = v.as_ref() {
                at.entry(listed).or_insert(k);
            }
        }
        if self.stopped.get().is_some() {
            return None;
        }
        let found = at.get(&o).copied();
        self.places.borrow_mut().insert((holder, prop), at);
        found
    }

    fn walk(&self, obj: Obj, prop: PropId) -> impl Iterator<Item = Value> + '_ {
        self.store.listed(obj, prop).unwrap_or(&[]).iter().map_while(|v| self.pay(1).then(|| v.clone()))
    }

    fn container(&self, obj: Obj) -> Result<Option<(Obj, PropId)>, Invalid> {
        if !self.pay(1) {
            return self.stopped(obj);
        }
        self.store.container(obj)
    }

    fn referrers(&self, obj: Obj) -> Vec<(Obj, PropId)> {
        self.store.referring(obj).map_while(|r| self.pay(1).then_some(r)).collect()
    }
}
