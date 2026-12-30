pub mod er_ui {
    pub use crate::er_ui::{ErUi, texts};
}

pub mod er_kind {
    pub use crate::er_kind::ErKind;
}

pub mod er_said {
    pub use crate::er_said::said;
}

pub mod er_place {
    pub use crate::er_place::{ENTITY_EMPTY_HEIGHT, ENTITY_WIDTH, content_height, fit_tables};
}

pub mod er_state {
    pub use crate::er_state::{ErState, er, er_mut, menus};
}

pub mod er_table {
    pub use crate::er_table::{BASE_TYPES, ColumnEdit, column_edit, column_edit_mut, open_column};
}

pub mod er_types {
    pub use crate::er_types::{TypeKind, open};
}

pub mod er_relation {
    pub use crate::er_relation::RoleEdit;
}

pub mod er_indexes {
    pub use crate::er_indexes::{open, rows};
}

pub mod er_objects {
    pub use crate::er_objects::{ObjectKind, open};
}

pub mod er_keys {
    pub use crate::er_keys::{KeyEdit, open, rows};
}

pub mod er_checks {
    pub use crate::er_checks::{CheckEdit, open};
}

pub mod er_connect {
    pub use crate::er_connect::{MappingOffer, RelKind, connect, has_foreign_key, offer_mapping};
}

pub mod icons {
    pub use crate::ux::icons::TOOL_ENTITY;
}

pub fn word_lists() -> Vec<(&'static str, Vec<&'static str>)> {
    macro_rules! lists {
        ($($name:ident),* $(,)?) => {
            vec![$((stringify!($name), crate::$name::texts().into_iter().collect::<Vec<&'static str>>())),*]
        };
    }
    lists!(er_ui, er_kind, er_connect, er_relation, er_table, er_keys, er_checks, er_indexes, er_types, er_subtypes, er_objects)
}
