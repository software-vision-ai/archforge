use archforge_mof::schema::{Column, Junction, Table};

use super::meta::*;

pub const TABLES: &[Table] = &[
    Table {
        name: "core_model",
        class: MODEL,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "name", prop: Some(named_element::NAME), sql: "MEDIUMTEXT NULL" },
        ],
    },
    Table {
        name: "core_folder",
        class: FOLDER,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "name", prop: Some(named_element::NAME), sql: "MEDIUMTEXT NULL" },
        ],
    },
    Table {
        name: "core_comment",
        class: COMMENT,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "body", prop: Some(comment::BODY), sql: "MEDIUMTEXT NULL" },
        ],
    },
    Table {
        name: "core_tag",
        class: TAG,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "name", prop: Some(tag::NAME), sql: "MEDIUMTEXT NULL" },
            Column { name: "value", prop: Some(tag::VALUE), sql: "MEDIUMTEXT NULL" },
        ],
    },
    Table {
        name: "core_link",
        class: LINK,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "kind", prop: Some(link::KIND), sql: "INT NOT NULL" },
            Column { name: "source", prop: Some(link::SOURCE), sql: "BINARY(16) NULL" },
            Column { name: "target", prop: Some(link::TARGET), sql: "BINARY(16) NULL" },
            Column { name: "note", prop: Some(link::NOTE), sql: "MEDIUMTEXT NULL" },
        ],
    },
    Table {
        name: "core_skill",
        class: SKILL,
        columns: &[
            Column { name: "id", prop: None, sql: "BINARY(16) NOT NULL PRIMARY KEY" },
            Column { name: "name", prop: Some(named_element::NAME), sql: "MEDIUMTEXT NULL" },
            Column { name: "description", prop: Some(skill::DESCRIPTION), sql: "MEDIUMTEXT NULL" },
            Column { name: "body", prop: Some(skill::BODY), sql: "MEDIUMTEXT NULL" },
            Column { name: "dialect", prop: Some(skill::DIALECT), sql: "MEDIUMTEXT NULL" },
            Column { name: "subject", prop: Some(skill::SUBJECT), sql: "BINARY(16) NULL" },
            Column { name: "applies_to", prop: Some(skill::APPLIES_TO), sql: "MEDIUMTEXT NULL" },
            Column { name: "type_pattern", prop: Some(skill::TYPE_PATTERN), sql: "MEDIUMTEXT NULL" },
        ],
    },
];

pub const JUNCTIONS: &[Junction] = &[
    Junction { name: "core_model_owned_comment", class: MODEL, prop: element::OWNED_COMMENT, ordered: false, reference: true },
    Junction { name: "core_model_member", class: MODEL, prop: model::MEMBER, ordered: true, reference: true },
    Junction { name: "core_model_comment", class: MODEL, prop: model::COMMENT, ordered: false, reference: true },
    Junction { name: "core_model_tag", class: MODEL, prop: model::TAG, ordered: false, reference: true },
    Junction { name: "core_model_link", class: MODEL, prop: model::LINK, ordered: false, reference: true },
    Junction { name: "core_model_skill", class: MODEL, prop: model::SKILL, ordered: true, reference: true },
    Junction { name: "core_folder_owned_comment", class: FOLDER, prop: element::OWNED_COMMENT, ordered: false, reference: true },
    Junction { name: "core_folder_member", class: FOLDER, prop: folder::MEMBER, ordered: true, reference: true },
    Junction { name: "core_folder_tag", class: FOLDER, prop: folder::TAG, ordered: false, reference: true },
    Junction { name: "core_comment_owned_comment", class: COMMENT, prop: element::OWNED_COMMENT, ordered: false, reference: true },
    Junction { name: "core_comment_annotated_element", class: COMMENT, prop: comment::ANNOTATED_ELEMENT, ordered: false, reference: true },
    Junction { name: "core_tag_owned_comment", class: TAG, prop: element::OWNED_COMMENT, ordered: false, reference: true },
    Junction { name: "core_tag_element", class: TAG, prop: tag::ELEMENT, ordered: false, reference: true },
    Junction { name: "core_link_owned_comment", class: LINK, prop: element::OWNED_COMMENT, ordered: false, reference: true },
    Junction { name: "core_skill_owned_comment", class: SKILL, prop: element::OWNED_COMMENT, ordered: false, reference: true },
    Junction { name: "core_skill_trigger", class: SKILL, prop: skill::TRIGGER, ordered: true, reference: false },
];
