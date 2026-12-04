//! The class and data type rules (UML 2.5.1 §12.2.3.5): which results of a merge merge their
//! members, and which of their members [`matching`](super::matching) matches inside them.
//!
//! Elements that are kinds of Class or DataType match by name and metatype, as every element does,
//! and their results merge what they own: T1 matches their owned attributes, for the property rules
//! to combine, and T2 matches their nested classifiers and merges those recursively by the same
//! rules. An Enumeration and a PrimitiveType are kinds of DataType and an AssociationClass a kind of
//! Class (and of Association), so the rules take them; an Interface is neither, so a matching
//! Interface is an exact copy by the general rules (C4, T2), its members part of it, never merged
//! as a class's.
//!
//! Every other member a merging result owns, of a kind with no merge rules of its own (a
//! reception, a behaviour, a use case), is matched by name and metatype too and made by the general
//! rules: copied without a match (T1), kept once as exact copies (T2, C4 comparing them). Two
//! members are left to rules of their own, which match them otherwise: an operation, matched by its
//! name and parameters ([`operations`](super::operations), §12.2.3.8), and an association's own
//! end, mapped by the association rules ([`associations`](super::associations), §12.2.3.7). An end
//! those rules do not map, an n-ary association's or one of a match they leave unsettled, is part
//! of its holder's result.

use archforge_mof::{ClassId, Invalid, Obj, Store, TypeRef};

use crate::effective::Role;
use crate::{CLASS, CLASSIFIER, DATA_TYPE, OPERATION, PACKAGE, association};

/// Whether results of `metatype` merge their members by the class and data type rules: a kind of
/// Class or of DataType.
pub fn merges_members(store: &Store, metatype: ClassId) -> bool {
    [CLASS, DATA_TYPE].iter().any(|&family| conforms(store, metatype, family))
}

/// Whether `member`, owned by a result that merges its members, is left to rules of its own that
/// match it otherwise: an operation, or an association's own end.
pub(super) fn left(store: &Store, member: Obj) -> Result<bool, Invalid> {
    let end = store.container(member)?.is_some_and(|(_, held)| held == association::OWNED_END);
    Ok(end || conforms(store, store.class_of(member)?, OPERATION))
}

/// The role of a result of `metatype` held by a result of `holder`: an element of a package, or a
/// classifier nested in a classifier, is an element; anything else a classifier holds is a member.
pub(crate) fn role(store: &Store, holder: ClassId, metatype: ClassId) -> Role {
    if conforms(store, holder, PACKAGE) || conforms(store, metatype, CLASSIFIER) { Role::Element } else { Role::Member }
}

/// Whether the metaclass `class` is `of` or a kind of it.
pub(crate) fn conforms(store: &Store, class: ClassId, of: ClassId) -> bool {
    store.universe().conforms(class, TypeRef::Class(of))
}
