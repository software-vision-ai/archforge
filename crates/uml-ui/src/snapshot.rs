pub mod uml_ui {
    pub use crate::uml_ui::{
        UmlKind, UmlUi, literals_height, members_height, open_sample, put_literals, put_nested_priority, put_payment_kinds, put_repository, texts,
    };
}

pub mod uml_state {
    pub use crate::uml_state::{UmlState, menus, uml, uml_mut};
}

pub mod uml_classifier {
    pub use crate::uml_classifier::{Classifier, KINDS, TOOL};
}

pub mod uml_system {
    pub use crate::uml_system::{KINDS, System, TOOL};
}

pub mod uml_panel {
    pub use crate::uml_panel::{
        CLASS_VISIBILITY_ID, DEFAULT_DIAGRAM_ID, FINAL_ID, LEAF_ID, MEMBER_LEAF_ID, MemberEdit, MemberKind, PACKAGE_VISIBILITY_ID, TypeChoices,
        choices_for_menu, command_of, edit_of, keep_choices, keep_targets, leaf_refusal, member_leaf_refusal, open, package_parts, path_parts,
        take_targets, type_choices, type_notes, write_in_sight,
    };
}

pub mod uml_inline {
    pub use crate::uml_inline::{details_ink, open};
}

pub mod uml_relate {
    pub use crate::uml_relate::{EndModifiers, EndsEdit, Relate, connect, ends_edit, multiplicity_problem, reconnect};
}

pub mod uml_convert {
    pub use crate::uml_convert::{ID, OPEN_ID, Review};
}

pub mod uml_imports {
    pub use crate::uml_imports::ID;
}

pub mod uml_merges {
    pub use crate::uml_merges::{ID, Listed, MergeRead, Validation};
}

pub mod uml_supplier {
    pub use crate::uml_supplier::{ID, Pending};
}

pub mod uml_nary {
    pub use crate::uml_nary::{DraftEnd, Nary, RemoveAsk, armed, click, end_types, leg_start, open, put_recommends};
}

pub mod uml_sets {
    pub use crate::uml_sets::{CREATE_ID, PANEL_CREATE_ID, shortcut};
}

pub mod uml_constraints {
    pub use crate::uml_constraints::{open, row_text};
}

pub mod uml_qualifiers {
    pub use crate::uml_qualifiers::{commit, open};
}

pub mod uml_templates {
    pub use crate::uml_templates::{InUse, open, remove_parameter};
}

pub mod uml_bindings {
    pub use crate::uml_bindings::{apply_draft, draft_line, open_new, refusal};
}

pub mod uml_nesting {
    pub use crate::uml_nesting::{NESTED_ADD_ID, NESTED_ROW_ID, OWNER_ID, add_nested, owner_rows};
}

pub mod uml_objects {
    pub use crate::uml_objects::{INSTANCE_ROW_ID, VALUE_ID};
}

pub mod uml_slots {
    pub use crate::uml_slots::{SLOT_ID, SlotEdit};
}

pub mod uml_profiles {
    pub use crate::uml_profiles::{
        APPLIED_ADD_ID, APPLIED_EDIT_ID, APPLIED_ROW_ID, EXTENDS_ADD_ID, EXTENDS_ROW_ID, EXTENSION_ID, ProfileEdit, ProfileRefusal, USES_ID,
        add_inside, open_profile_diagram, put_profiles, removal_refusal, unapply_profile,
    };
}

pub mod uml_stereotypes {
    pub use crate::uml_stereotypes::{ADD_ID, APPLIED_ID, SHOW_ID, Stereotypes, show_values};
}

pub mod uml_package {
    pub use crate::uml_package::{MiniLook, preview};
}

pub mod uml_package_nav {
    pub use crate::uml_package_nav::{ENTER_COVER, LANDING, enter, leave, package_of_diagram};
}

pub mod uml_nav_route {
    pub use crate::uml_nav_route::{Route, Step};
}

pub mod effective {
    pub use crate::effective::cache::Resolved;
    pub use crate::effective::worker::{Failure, Progress, Requester, Worker, resolve_frozen};
}

pub mod icons {
    pub use crate::ux::icons::{COMPONENT, DATA_TYPE, PRIMITIVE_TYPE, TOOL_DATA_TYPE, TOOL_ENUMERATION, TOOL_PRIMITIVE_TYPE};
}

pub fn word_lists() -> Vec<(&'static str, Vec<&'static str>)> {
    macro_rules! lists {
        ($($name:ident),* $(,)?) => {
            vec![$((stringify!($name), crate::$name::texts().into_iter().collect::<Vec<&'static str>>())),*]
        };
    }
    lists!(
        uml_ui,
        uml_panel,
        uml_relate,
        uml_sets,
        uml_qualifiers,
        uml_templates,
        uml_bindings,
        uml_nary,
        uml_nesting,
        uml_profiles,
        uml_stereotypes,
        uml_objects,
        uml_slots,
        uml_subjects
    )
}
