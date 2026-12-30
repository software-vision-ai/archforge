use archforge_mof::places::ListRule;
use archforge_mof::{ClassId, PropId};

use crate::{DEFAULT_DIAGRAM_BINDING, DIAGRAM, EDGE, LABEL, POINT, STYLE, diagram, edge, node};

pub const LISTS: &[(PropId, ListRule)] = &[
    (diagram::NODE, ListRule::Additions),
    (diagram::EDGE, ListRule::Additions),
    (node::CHILD, ListRule::Additions),
    (edge::WAYPOINT, ListRule::Whole),
    (edge::LABEL, ListRule::Whole),
];

pub const LEAVES: &[ClassId] = &[DIAGRAM, EDGE, LABEL, POINT, STYLE, DEFAULT_DIAGRAM_BINDING];
