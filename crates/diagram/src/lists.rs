//! What two branches may do to the lists of a diagram ([`archforge_mof::places`]).

use archforge_mof::places::ListRule;
use archforge_mof::{ClassId, PropId};

use crate::{DEFAULT_DIAGRAM_BINDING, DIAGRAM, EDGE, LABEL, POINT, STYLE, diagram, edge, node};

/// Anyone puts nodes and lines on a diagram. A line's route and its labels are one drawing each.
pub const LISTS: &[(PropId, ListRule)] = &[
    (diagram::NODE, ListRule::Additions),
    (diagram::EDGE, ListRule::Additions),
    (node::CHILD, ListRule::Additions),
    (edge::WAYPOINT, ListRule::Whole),
    (edge::LABEL, ListRule::Whole),
];

/// The classes whose elements never stand inside anything they hold. A node may hold nodes.
pub const LEAVES: &[ClassId] = &[DIAGRAM, EDGE, LABEL, POINT, STYLE, DEFAULT_DIAGRAM_BINDING];
