//! What a diagram may hold once, as a merge of two branches keeps it: what the commands refuse a
//! second of on one branch.

use archforge_mof::claims::{Claim, Key, Listed};

use crate::{DIAGRAM, EDGE, NODE, edge, node, types};

/// An element is one node of a diagram at most, nested or not, and one line of it: an association
/// class may be both. An edge without an element is a note's link, one between the same two, either
/// way round.
pub const CLAIMS: &[Claim] = &[
    Claim { of: "diagram node", classes: &[NODE], key: &[Key::Within(DIAGRAM), Key::One(node::ELEMENT)] },
    Claim { of: "diagram edge", classes: &[EDGE], key: &[Key::Within(DIAGRAM), Key::One(edge::ELEMENT)] },
    Claim { of: "note link", classes: &[EDGE], key: &[Key::Pair(edge::SOURCE, edge::TARGET)] },
];

/// A diagram has one type: one type tag lists it ([`crate::types`]).
pub const LISTED: &[Listed] = &[Listed {
    of: "diagram type",
    class: archforge_core::TAG,
    mark: archforge_core::tag::VALUE,
    value: types::TAG_MARK,
    list: archforge_core::tag::ELEMENT,
}];
