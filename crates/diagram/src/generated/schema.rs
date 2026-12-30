use archforge_mof::schema::{Column, Junction, Table};

use super::meta::*;

pub const TABLES: &[Table] = &[
    Table {
        name: "diagram_diagram",
        class: DIAGRAM,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "kind", prop: Some(diagram::KIND), sql: "MEDIUMTEXT NULL" },
            Column { name: "name", prop: Some(diagram::NAME), sql: "MEDIUMTEXT NULL" },
            Column { name: "element", prop: Some(diagram::ELEMENT), sql: "BINARY(16) NULL" },
            Column { name: "style", prop: Some(diagram::STYLE), sql: "BINARY(16) NULL" },
        ],
    },
    Table {
        name: "diagram_node",
        class: NODE,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "element", prop: Some(node::ELEMENT), sql: "BINARY(16) NULL" },
            Column { name: "kind", prop: Some(node::KIND), sql: "MEDIUMTEXT NULL" },
            Column { name: "text", prop: Some(node::TEXT), sql: "MEDIUMTEXT NULL" },
            Column { name: "x", prop: Some(node::X), sql: "DOUBLE NOT NULL" },
            Column { name: "y", prop: Some(node::Y), sql: "DOUBLE NOT NULL" },
            Column { name: "width", prop: Some(node::WIDTH), sql: "DOUBLE NOT NULL" },
            Column { name: "height", prop: Some(node::HEIGHT), sql: "DOUBLE NOT NULL" },
            Column { name: "style", prop: Some(node::STYLE), sql: "BINARY(16) NULL" },
        ],
    },
    Table {
        name: "diagram_edge",
        class: EDGE,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "element", prop: Some(edge::ELEMENT), sql: "BINARY(16) NULL" },
            Column { name: "source", prop: Some(edge::SOURCE), sql: "BINARY(16) NULL" },
            Column { name: "target", prop: Some(edge::TARGET), sql: "BINARY(16) NULL" },
            Column { name: "style", prop: Some(edge::STYLE), sql: "BINARY(16) NULL" },
        ],
    },
    Table {
        name: "diagram_point",
        class: POINT,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "x", prop: Some(point::X), sql: "DOUBLE NOT NULL" },
            Column { name: "y", prop: Some(point::Y), sql: "DOUBLE NOT NULL" },
        ],
    },
    Table {
        name: "diagram_label",
        class: LABEL,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "kind", prop: Some(label::KIND), sql: "MEDIUMTEXT NULL" },
            Column { name: "at", prop: Some(label::AT), sql: "INT NOT NULL" },
            Column { name: "dx", prop: Some(label::DX), sql: "DOUBLE NOT NULL" },
            Column { name: "dy", prop: Some(label::DY), sql: "DOUBLE NOT NULL" },
        ],
    },
    Table {
        name: "diagram_style",
        class: STYLE,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "name", prop: Some(style::NAME), sql: "MEDIUMTEXT NULL" },
            Column { name: "fill", prop: Some(style::FILL), sql: "MEDIUMTEXT NULL" },
            Column { name: "stroke", prop: Some(style::STROKE), sql: "MEDIUMTEXT NULL" },
            Column { name: "text", prop: Some(style::TEXT), sql: "MEDIUMTEXT NULL" },
            Column { name: "line", prop: Some(style::LINE), sql: "DOUBLE NOT NULL" },
            Column { name: "routing", prop: Some(style::ROUTING), sql: "INT NOT NULL" },
            Column { name: "avoid", prop: Some(style::AVOID), sql: "TINYINT NOT NULL" },
        ],
    },
    Table {
        name: "diagram_default_diagram_binding",
        class: DEFAULT_DIAGRAM_BINDING,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "owner_element", prop: Some(default_diagram_binding::OWNER_ELEMENT), sql: "BINARY(16) NULL" },
            Column { name: "default_diagram", prop: Some(default_diagram_binding::DEFAULT_DIAGRAM), sql: "BINARY(16) NULL" },
        ],
    },
];

pub const JUNCTIONS: &[Junction] = &[
    Junction { name: "diagram_diagram_node", class: DIAGRAM, prop: diagram::NODE, ordered: true, reference: true },
    Junction { name: "diagram_diagram_edge", class: DIAGRAM, prop: diagram::EDGE, ordered: true, reference: true },
    Junction { name: "diagram_node_child", class: NODE, prop: node::CHILD, ordered: true, reference: true },
    Junction { name: "diagram_edge_waypoint", class: EDGE, prop: edge::WAYPOINT, ordered: true, reference: true },
    Junction { name: "diagram_edge_label", class: EDGE, prop: edge::LABEL, ordered: true, reference: true },
];
