//! What two branches may do to the core's lists ([`archforge_mof::places`]).

use archforge_mof::places::ListRule;
use archforge_mof::{ClassId, PropId};

use crate::{COMMENT, LINK, SKILL, TAG, comment, element, folder, model, skill, tag};

/// The members, skills and links of the model and the members of its folders are added by anyone;
/// nobody sees an order of tags, nor of what a tag lists. What describes an element, and what brings
/// up a skill, is one text.
pub const LISTS: &[(PropId, ListRule)] = &[
    (model::MEMBER, ListRule::Additions),
    (model::SKILL, ListRule::Additions),
    (model::LINK, ListRule::Additions),
    (folder::MEMBER, ListRule::Additions),
    (model::TAG, ListRule::NoOrder),
    (folder::TAG, ListRule::NoOrder),
    (tag::ELEMENT, ListRule::NoOrder),
    (model::COMMENT, ListRule::Whole),
    (element::OWNED_COMMENT, ListRule::Whole),
    (comment::ANNOTATED_ELEMENT, ListRule::Whole),
    (skill::TRIGGER, ListRule::Whole),
];

/// The classes whose elements never stand inside anything they hold.
pub const LEAVES: &[ClassId] = &[COMMENT, TAG, LINK, SKILL];
