use archforge_mof::places::ListRule;
use archforge_mof::{ClassId, PropId};

use crate::{COMMENT, LINK, SKILL, TAG, comment, element, folder, model, skill, tag};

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

pub const LEAVES: &[ClassId] = &[COMMENT, TAG, LINK, SKILL];
