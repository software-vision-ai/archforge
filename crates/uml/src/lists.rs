//! What two branches may do to UML's lists ([`archforge_mof::places`]).

use archforge_mof::places::{Inside, ListRule};
use archforge_mof::{ClassId, PropId};

use crate::{
    ABSTRACTION, ASSOCIATION, CLASSIFIER_TEMPLATE_PARAMETER, COMMENT, CONSTRAINT, DATA_TYPE, DEPENDENCY, ENUMERATION, ENUMERATION_LITERAL, EXTENSION,
    EXTENSION_END, GENERALIZATION, GENERALIZATION_SET, INSTANCE_SPECIFICATION, INTERFACE_REALIZATION, OPERATION, PACKAGE_IMPORT, PACKAGE_MERGE,
    PARAMETER, PRIMITIVE_TYPE, PROFILE_APPLICATION, PROPERTY, REALIZATION, SLOT, SUBSTITUTION, TEMPLATE_BINDING, TEMPLATE_PARAMETER_SUBSTITUTION,
    USAGE, association, behaviored_classifier, class, classifier, classifier_template_parameter, comment, constraint, data_type, dependency, element,
    enumeration, expression, generalization, generalization_set, instance_specification, instance_value, interface, namespace, opaque_expression,
    operation, package, property, redefinable_template_signature, slot, template_binding, template_signature, templateable_element,
};

/// Anyone adds an element to a package, a feature or a classifier to a classifier, a relationship to
/// what it starts from, a constraint to its owner, a literal to an enumeration and a slot to an
/// object. What is one thing only together is changed by one of them: a signature, a binding's
/// arguments, an association's ends, a value.
pub const LISTS: &[(PropId, ListRule)] = &[
    (package::PACKAGED_ELEMENT, ListRule::Additions),
    (package::PACKAGE_MERGE, ListRule::Additions),
    (package::PROFILE_APPLICATION, ListRule::Additions),
    (namespace::PACKAGE_IMPORT, ListRule::Additions),
    (namespace::OWNED_RULE, ListRule::Additions),
    (class::OWNED_ATTRIBUTE, ListRule::Additions),
    (class::OWNED_OPERATION, ListRule::Additions),
    (class::NESTED_CLASSIFIER, ListRule::Additions),
    (interface::OWNED_ATTRIBUTE, ListRule::Additions),
    (interface::OWNED_OPERATION, ListRule::Additions),
    (interface::NESTED_CLASSIFIER, ListRule::Additions),
    (data_type::OWNED_ATTRIBUTE, ListRule::Additions),
    (data_type::OWNED_OPERATION, ListRule::Additions),
    (templateable_element::TEMPLATE_BINDING, ListRule::Additions),
    (classifier::GENERALIZATION, ListRule::Additions),
    (behaviored_classifier::INTERFACE_REALIZATION, ListRule::Additions),
    (enumeration::OWNED_LITERAL, ListRule::Additions),
    (instance_specification::SLOT, ListRule::Additions),
    (association::MEMBER_END, ListRule::Whole),
    (association::OWNED_END, ListRule::Whole),
    (association::NAVIGABLE_OWNED_END, ListRule::Whole),
    (classifier_template_parameter::CONSTRAINING_CLASSIFIER, ListRule::Whole),
    (comment::ANNOTATED_ELEMENT, ListRule::Whole),
    (constraint::CONSTRAINED_ELEMENT, ListRule::Whole),
    (dependency::CLIENT, ListRule::Whole),
    (dependency::SUPPLIER, ListRule::Whole),
    (element::OWNED_COMMENT, ListRule::Whole),
    (expression::OPERAND, ListRule::Whole),
    (generalization::GENERALIZATION_SET, ListRule::Whole),
    (generalization_set::GENERALIZATION, ListRule::Whole),
    (instance_specification::CLASSIFIER, ListRule::Whole),
    // No command makes one yet, so nothing says what of them may be there once.
    (namespace::ELEMENT_IMPORT, ListRule::Whole),
    (opaque_expression::BODY, ListRule::Whole),
    (opaque_expression::LANGUAGE, ListRule::Whole),
    (operation::OWNED_PARAMETER, ListRule::Whole),
    (property::QUALIFIER, ListRule::Whole),
    (property::REDEFINED_PROPERTY, ListRule::Whole),
    (property::SUBSETTED_PROPERTY, ListRule::Whole),
    (redefinable_template_signature::EXTENDED_SIGNATURE, ListRule::Whole),
    (slot::VALUE, ListRule::Whole),
    (template_binding::PARAMETER_SUBSTITUTION, ListRule::Whole),
    (template_signature::OWNED_PARAMETER, ListRule::Whole),
    (template_signature::PARAMETER, ListRule::Whole),
];

/// An association's three lists of ends say one thing together: which ends it has, which of them it
/// owns and which of those one can navigate to, where an end that is a whole must not be.
pub const SHARED: &[(PropId, PropId)] =
    &[(association::OWNED_END, association::MEMBER_END), (association::NAVIGABLE_OWNED_END, association::MEMBER_END)];

/// The classes whose elements never stand inside anything they hold in a list. A package, a class,
/// an interface and an association class may hold others of their kind; a class not named here counts
/// as one that may.
pub const LEAVES: &[ClassId] = &[
    ABSTRACTION,
    ASSOCIATION,
    CLASSIFIER_TEMPLATE_PARAMETER,
    COMMENT,
    CONSTRAINT,
    DATA_TYPE,
    DEPENDENCY,
    ENUMERATION,
    ENUMERATION_LITERAL,
    EXTENSION,
    EXTENSION_END,
    GENERALIZATION,
    GENERALIZATION_SET,
    INSTANCE_SPECIFICATION,
    INTERFACE_REALIZATION,
    OPERATION,
    PACKAGE_IMPORT,
    PACKAGE_MERGE,
    PARAMETER,
    PRIMITIVE_TYPE,
    PROFILE_APPLICATION,
    PROPERTY,
    REALIZATION,
    SLOT,
    SUBSTITUTION,
    TEMPLATE_BINDING,
    TEMPLATE_PARAMETER_SUBSTITUTION,
    USAGE,
];

/// A data value stands among the model's members and is one with the value that names it
/// ([`crate::data_values`]).
pub const INSIDE: &[Inside] = &[Inside { by: instance_value::INSTANCE, held_in: archforge_core::model::MEMBER }];
