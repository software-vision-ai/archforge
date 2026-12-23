//! What may exist once in a model, as data for the project crate: the store and the commands of
//! one branch hold these rules on their own, and a merge of two branches holds them only through
//! what each branch stored. Each rule makes a claim of an element ([`Claim`]) or of a list's entry
//! ([`Listed`]); two elements that claim the same are two of what may exist once. An element whose
//! meaning hangs on another's name and owner rests on it ([`Rest`]). Nothing here talks to a database.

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
    pub rests: Vec<Rest>,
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

/// What an element rests on: another whose name and owner say what this one is, or where it must be.
/// One branch could rename or move that one while another makes this, and each row would stand for
/// itself. So this one's row says which it rests on and the digest of that one's owner and name, and a
/// merge that would leave it without the other as it was is refused.
///
/// A class has one rule at most, and what it rests on is of one of the classes `on`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rest {
    /// An element of `class` named exactly like one of `names` rests on its owner. One whose owner is
    /// of none of `on` rests on nothing: it means no more there than its name says.
    Owner { class: ClassId, names: &'static [&'static str], on: &'static [ClassId] },
    /// An element of `class` rests on the element that `then` names of the element, of the class `at`,
    /// that `through` names; one that names none rests on nothing.
    Through { class: ClassId, through: PropId, at: ClassId, then: PropId, on: &'static [ClassId] },
}

impl Rest {
    /// The class of the elements that rest.
    pub fn class(&self) -> ClassId {
        let (Rest::Owner { class, .. } | Rest::Through { class, .. }) = self;
        *class
    }

    /// The classes of what they rest on.
    pub fn on(&self) -> &'static [ClassId] {
        let (Rest::Owner { on, .. } | Rest::Through { on, .. }) = self;
        on
    }
}
