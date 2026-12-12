//! Objects (AR-915): an object is UML's InstanceSpecification (UML 2.5.1 §9.9.9) that a package
//! holds, whatever classifies it, a stereotype included. Two things a model holds are
//! InstanceSpecifications already and neither is an object: an enumeration's literal, whose
//! metaclass EnumerationLiteral specializes InstanceSpecification, and a stereotype application,
//! which the project's Model holds at its top level ([`crate::applications::stereotype_of`]). An
//! object is told from both by its metaclass itself and by where it sits, never by a mark kept
//! beside it.

use archforge_mof::Obj;

use crate::reads::Reads;
use crate::{INSTANCE_SPECIFICATION, package};

/// Whether `o` is an object: an InstanceSpecification, by its metaclass itself, that a package
/// holds.
pub fn is_object<S: Reads + ?Sized>(store: &S, o: Obj) -> bool {
    store.is_alive(o)
        && store.class_of(o).ok() == Some(INSTANCE_SPECIFICATION)
        && store.container(o).ok().flatten().is_some_and(|(_, prop)| prop == package::PACKAGED_ELEMENT)
}
