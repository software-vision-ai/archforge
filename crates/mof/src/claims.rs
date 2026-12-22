//! What may exist once in a model, as data for the project crate: the store and the commands of
//! one branch hold these rules on their own, and a merge of two branches holds them only through
//! what each branch stored. Each rule makes a claim of an element ([`Claim`]) or of a list's entry
//! ([`Listed`]); two elements that claim the same are two of what may exist once. Nothing here
//! talks to a database.

use crate::meta::{ClassId, PropId};
use crate::store::NameKind;

/// Every rule of a project's metamodels.
#[derive(Debug, Clone, Default)]
pub struct Claims {
    /// The kind the elements of each class are told apart within by name, among the elements of
    /// their owner: a named element its class's [`Claim`]s say nothing of claims its name there,
    /// whatever the case.
    pub names: Vec<(ClassId, NameKind)>,
    pub elements: Vec<Claim>,
    pub entries: Vec<Listed>,
    pub reserved: Vec<Reserved>,
}

/// What an element of `classes` claims: `of` what, by every one of `key`. An element claims by the
/// first rule of its class whose whole key it has, so it holds one claim at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Claim {
    /// What is claimed, told apart from every other rule's by this word.
    pub of: &'static str,
    pub classes: &'static [ClassId],
    pub key: &'static [Key],
}

/// One part of what an element's claim is told apart by. An element without it does not claim by
/// that rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The element that owns it.
    Owner,
    /// The nearest element of this class it is in.
    Within(ClassId),
    /// The element that owns the nearest element of this class it is in.
    OwnerOf(ClassId),
    /// Its name, whatever the case.
    Name,
    /// The one element this property names: a reference's, or a list's of one entry.
    One(PropId),
    /// As [`Key::One`], where naming none is one more value.
    OneOrNone(PropId),
    /// The two elements these references name, either way round.
    Pair(PropId, PropId),
    /// The one element, of the class `is`, that `then` names of the element, of the class `at`,
    /// that `through` names.
    Through { through: PropId, at: ClassId, then: PropId, is: ClassId },
}

/// What the lists `list` of the elements of `class` whose `mark` holds `value` claim for each of
/// their entries: an entry of one of them is in no other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Listed {
    /// What is claimed, told apart from every other rule's by this word.
    pub of: &'static str,
    pub class: ClassId,
    pub mark: PropId,
    pub value: &'static str,
    pub list: PropId,
}

/// Names that mean more than a name in one place: an element of the class `named` in the list `list`
/// of the holder of `class` that is their home, named exactly like one of `names`. The home is the
/// holder named `home`, exactly, that the root owns: the holder that `root`, which claims nothing by
/// itself, lists first, among those the model's own top element owns; without a root, that element.
///
/// What a holder is follows from its name and its owner, and what its elements are from theirs, so
/// one branch could make a holder the home while another puts such a name into it. So a holder that
/// is not the home says in its own row which of the names its elements carry, and the two meet there.
/// The home says nothing: each name may come to it on another branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reserved {
    pub class: ClassId,
    pub list: PropId,
    pub named: ClassId,
    pub names: &'static [&'static str],
    pub home: &'static str,
    pub root: Listed,
}
