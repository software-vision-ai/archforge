use archforge_mof::claims::{Claim, Key, Rest};

use crate::{
    CLASS, CLASSIFIER_TEMPLATE_PARAMETER, DATA_TYPE, DEPENDENCY, ENUMERATION, EXTENSION, EXTENSION_END, GENERALIZATION, INSTANCE_SPECIFICATION,
    INTERFACE, INTERFACE_REALIZATION, MODEL, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, PRIMITIVE_TYPE, PROFILE, PROFILE_APPLICATION, SLOT, STEREOTYPE,
    TEMPLATE_BINDING, dependency, extension, extension_end, generalization, instance_specification, interface_realization, package_import,
    package_merge, profile_application, slot, template_binding,
};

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
        of: "uml template parameter",
        classes: &[CLASS, INTERFACE, DATA_TYPE, ENUMERATION, PRIMITIVE_TYPE],
        key: &[Key::OwnerOf(CLASSIFIER_TEMPLATE_PARAMETER), Key::Name],
    },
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

pub const RESTS: &[Rest] = &[
    Rest::Owner { class: PRIMITIVE_TYPE, names: &crate::members::BUILT_IN, on: &[PACKAGE, MODEL, PROFILE] },
    Rest::Through { class: EXTENSION, through: extension::OWNED_END, at: EXTENSION_END, then: extension_end::TYPE, on: &[STEREOTYPE] },
];
