//! What a UML model may hold once, beside its names ([`crate::names::kind`]), as a merge of two
//! branches keeps it: what the commands refuse a second of, or take the first again in place of
//! ([`crate::matches`]), on one branch.

use archforge_mof::claims::{Claim, Key, Rest};

use crate::{
    CLASS, CLASSIFIER_TEMPLATE_PARAMETER, DATA_TYPE, DEPENDENCY, ENUMERATION, EXTENSION, EXTENSION_END, GENERALIZATION, INSTANCE_SPECIFICATION,
    INTERFACE, INTERFACE_REALIZATION, MODEL, PACKAGE, PACKAGE_IMPORT, PACKAGE_MERGE, PRIMITIVE_TYPE, PROFILE, PROFILE_APPLICATION, SLOT, STEREOTYPE,
    TEMPLATE_BINDING, dependency, extension, extension_end, generalization, instance_specification, interface_realization, package_import,
    package_merge, profile_application, slot, template_binding,
};

/// An object has one slot for a feature, and one relationship of each of these kinds joins the same
/// two elements in the same order. A stereotype is applied by an instance of it that a core link
/// joins to the element ([`crate::applications`]): the link claims the two. A template parameter is
/// named by the classifier it holds ([`crate::templates`]), and the name is one among all of its
/// signature, so that classifier, of any class a parameter's may be, claims it there; every other
/// classifier claims its name in its owner.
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

/// What rests on a package or a stereotype.
///
/// - Which package is Types, and so which primitive types are built in, follows from names and owners
///   ([`crate::members::is_built_in`]): one branch makes a package Types, or no longer Types, while
///   another gives it a primitive type named Integer, and the person's own type would be a built-in
///   one for good, or a built-in one theirs. One a template parameter owns is in no package.
/// - A stereotype and its extensions are in one profile ([`crate::profiles`]): one branch moves the
///   stereotype while another lets it extend a metaclass.
pub const RESTS: &[Rest] = &[
    Rest::Owner { class: PRIMITIVE_TYPE, names: &crate::members::BUILT_IN, on: &[PACKAGE, MODEL, PROFILE] },
    Rest::Through { class: EXTENSION, through: extension::OWNED_END, at: EXTENSION_END, then: extension_end::TYPE, on: &[STEREOTYPE] },
];
