use archforge_mof::claims::{Claim, Key, Listed};

use crate::{DIAGRAM, EDGE, NODE, edge, node, types};

pub const CLAIMS: &[Claim] = &[
    Claim { of: "diagram node", classes: &[NODE], key: &[Key::Within(DIAGRAM), Key::One(node::ELEMENT)] },
    Claim { of: "diagram edge", classes: &[EDGE], key: &[Key::Within(DIAGRAM), Key::One(edge::ELEMENT)] },
    Claim { of: "note link", classes: &[EDGE], key: &[Key::Pair(edge::SOURCE, edge::TARGET)] },
];

pub const LISTED: &[Listed] = &[Listed {
    of: "diagram type",
    class: archforge_core::TAG,
    mark: archforge_core::tag::VALUE,
    value: types::TAG_MARK,
    list: archforge_core::tag::ELEMENT,
}];
