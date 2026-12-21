//! What a UML model may hold once, beside its names ([`crate::names::kind`]), as a merge of two
//! branches keeps it: what the commands refuse a second of, or take the first again in place of
//! ([`crate::matches`]), on one branch.

use archforge_mof::claims::{Claim, Key};

use crate::{
    DEPENDENCY, GENERALIZATION, INSTANCE_SPECIFICATION, INTERFACE_REALIZATION, PACKAGE_IMPORT, PACKAGE_MERGE, PROFILE_APPLICATION, SLOT, STEREOTYPE,
    TEMPLATE_BINDING, dependency, generalization, instance_specification, interface_realization, package_import, package_merge, profile_application,
    slot, template_binding,
};

/// An object has one slot for a feature, and one relationship of each of these kinds joins the same
/// two elements in the same order. A stereotype is applied by an instance of it that a core link
/// joins to the element ([`crate::applications`]): the link claims the two.
pub const CLAIMS: &[Claim] = &[
    Claim { of: "uml slot", classes: &[SLOT], key: &[Key::Owner, Key::One(slot::DEFINING_FEATURE)] },
    Claim { of: "uml generalization", classes: &[GENERALIZATION], key: &[Key::Owner, Key::One(generalization::GENERAL)] },
    Claim { of: "uml interface realization", classes: &[INTERFACE_REALIZATION], key: &[Key::Owner, Key::One(interface_realization::CONTRACT)] },
    Claim { of: "uml dependency", classes: &[DEPENDENCY], key: &[Key::One(dependency::CLIENT), Key::One(dependency::SUPPLIER)] },
    Claim { of: "uml package import", classes: &[PACKAGE_IMPORT], key: &[Key::Owner, Key::One(package_import::IMPORTED_PACKAGE)] },
    Claim { of: "uml package merge", classes: &[PACKAGE_MERGE], key: &[Key::Owner, Key::One(package_merge::MERGED_PACKAGE)] },
    Claim { of: "uml profile application", classes: &[PROFILE_APPLICATION], key: &[Key::Owner, Key::One(profile_application::APPLIED_PROFILE)] },
    Claim { of: "uml template binding", classes: &[TEMPLATE_BINDING], key: &[Key::Owner, Key::One(template_binding::SIGNATURE)] },
    Claim {
        of: "uml stereotype",
        classes: &[archforge_core::LINK],
        key: &[
            Key::Through {
                through: archforge_core::link::SOURCE,
                at: INSTANCE_SPECIFICATION,
                then: instance_specification::CLASSIFIER,
                is: STEREOTYPE,
            },
            Key::One(archforge_core::link::TARGET),
        ],
    },
];
