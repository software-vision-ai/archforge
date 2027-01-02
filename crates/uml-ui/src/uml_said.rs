use archforge_engine::{
    BindingFault, InclusionRule, InvalidStoredModel, MergeViolation, MultiplicityFault, Named, ParticipationRule, Reason, ResourceLimit,
};
use archforge_mof::Store;

use archforge_shell_api::i18n::{fmt, tr, tr_ctx, trn};
use archforge_shell_api::notation_ui::{Invalid, NotationUi, Problem};

pub(crate) fn a_kind(kind: &str) -> Option<String> {
    Some(match kind {
        "class" => tr_ctx("refusal", "a class"),
        "association class" => tr_ctx("refusal", "an association class"),
        "association" => tr_ctx("refusal", "an association"),
        "generalization" => tr_ctx("refusal", "a generalization"),
        "interface" => tr_ctx("refusal", "an interface"),
        "enumeration" => tr_ctx("refusal", "an enumeration"),
        "data type" => tr_ctx("refusal", "a data type"),
        "primitive type" => tr_ctx("refusal", "a primitive type"),
        "actor" => tr_ctx("refusal", "an actor"),
        "use case" => tr_ctx("refusal", "a use case"),
        "component" => tr_ctx("refusal", "a component"),
        "package" => tr_ctx("refusal", "a package"),
        "profile" => tr_ctx("refusal", "a profile"),
        "stereotype" => tr_ctx("refusal", "a stereotype"),
        "attribute" => tr_ctx("refusal", "an attribute"),
        "operation" => tr_ctx("refusal", "an operation"),
        "literal" => tr_ctx("refusal", "a literal"),
        "object" => tr_ctx("refusal", "an object"),
        "link" => tr_ctx("refusal", "a link"),
        "qualifier" => tr_ctx("refusal", "a qualifier"),
        "template parameter" => tr_ctx("refusal", "a template parameter"),
        "generalization set" => tr_ctx("refusal", "a generalization set"),
        "association end" => tr_ctx("refusal", "an association end"),
        "package import" => tr_ctx("refusal", "a package import"),
        "include" => tr_ctx("refusal", "an include"),
        _ => return None,
    })
}

pub(crate) fn binding_fault(fault: BindingFault, own: bool) -> String {
    match fault {
        _ if !own => tr("The package has no valid default diagram. Create a UML structure diagram for it, then choose it as its default diagram."),
        BindingFault::Missing => tr("The package has UML structure diagrams, but none is its default. Choose one of them as its default diagram."),
        BindingFault::Duplicate => {
            tr("The package has more than one default diagram. Choose the one of its UML structure diagrams that stays its default.")
        }
        BindingFault::DeadTarget => {
            tr("The package's default diagram no longer exists. Choose one of its UML structure diagrams as its default diagram.")
        }
        BindingFault::WrongKind => {
            tr("The package's default diagram is not a UML structure diagram. Choose one of its UML structure diagrams as its default diagram.")
        }
        BindingFault::WrongOwner => {
            tr("The package's default diagram belongs to another element. Choose one of its own UML structure diagrams as its default diagram.")
        }
    }
}

pub(crate) fn no_structure_diagram() -> String {
    tr("No UML structure diagram yet")
}

pub(crate) fn said(uis: &[&'static dyn NotationUi], reason: &Reason) -> Option<String> {
    let types = archforge_uml::members::TYPES;
    Some(match reason {
        Reason::DependsOnItself { kind } => {
            let template = tr("{what} cannot depend on itself.");
            let what = archforge_shell_api::panels::a_kind(uis, kind)?;
            let what = if template.starts_with("{what}") {
                what.chars().take(1).flat_map(char::to_uppercase).chain(what.chars().skip(1)).collect()
            } else {
                what
            };
            fmt(&template, &[("what", &what)])
        }
        Reason::PackageIntoItself => tr("A package cannot go into itself or a package it holds."),
        Reason::InUse(used) => crate::uml_profiles::in_use(uis, used),
        Reason::UmlOwn { metaclass: None } => tr("The UML library holds the metaclasses that stereotypes extend. It never changes."),
        Reason::UmlOwn { metaclass: Some(name) } => {
            fmt(&tr("{name} is a UML metaclass, kept in the UML library. It never changes."), &[("name", name)])
        }
        Reason::RootPackageStays => tr("The model's root package holds all the other packages, so it stays where it is."),
        Reason::RootPackageKept => tr("The model's root package holds the whole model, so it can't be deleted."),
        Reason::OwnPackageTaken { kind, name } => fmt(
            &tr("There is {what} named {name} where Archforge would make a package of its own. Rename {name} first."),
            &[("what", &archforge_shell_api::panels::a_kind(uis, kind)?), ("name", name)],
        ),
        Reason::BuiltInKept { name } => {
            fmt(&tr("{name} is a built-in type. It never changes and stays in {types}."), &[("name", name), ("types", types)])
        }
        Reason::NameReserved { name } => {
            fmt(&tr("The package {owner} keeps the name {name} for a built-in type."), &[("owner", types), ("name", name)])
        }
        Reason::TypesPackageKept => fmt(
            &tr("The package {types} keeps the built-in types: while it holds them, it keeps its name and stays under the root package."),
            &[("types", types)],
        ),
        Reason::TypesPackageExists => {
            fmt(&tr("There is a package {types} already, which keeps the built-in types; a second one can't sit beside it."), &[("types", types)])
        }
        Reason::HoldsBuiltInName { kind, name } => fmt(
            &tr("The package holds {what} named {name}, a built-in type's name, which in {types} would mean that type. Rename {name} first."),
            &[("what", &archforge_shell_api::panels::a_kind(uis, kind)?), ("name", name), ("types", types)],
        ),
        Reason::InvalidBinding { fault, own } => binding_fault(*fault, *own),
        Reason::DefaultDiagramOf { package, fault: None, .. } => fmt(
            &tr("This diagram is the default diagram of {package}. Choose another UML structure diagram as the default of {package} first."),
            &[("package", package)],
        ),
        Reason::DefaultDiagramOf { package, fault: Some(BindingFault::WrongOwner), own: false } => {
            #[rustfmt::skip]
            let text = tr("{package} has another element's diagram as its default, so that diagram stays. Create a UML structure diagram for {package} and choose it first.");
            fmt(&text, &[("package", package)])
        }
        Reason::DefaultDiagramOf { package, fault: Some(BindingFault::WrongOwner), own: true } => fmt(
            &tr("{package} has another element's diagram as its default, so that diagram stays. Choose one of its own UML structure diagrams first."),
            &[("package", package)],
        ),
        Reason::ConnectionExists { relationship: "dependency", existing } => {
            fmt(&tr("This connection already exists: the dependency {dependency}. Select the existing relationship."), &[("dependency", existing)])
        }
        Reason::ConnectionExists { relationship: "package import", existing } => {
            fmt(&tr("This connection already exists: the package import {import}. Select the existing relationship."), &[("import", existing)])
        }
        Reason::ConnectionExists { relationship: "package access", existing } => {
            fmt(&tr("This connection already exists: the package access {import}. Select the existing relationship."), &[("import", existing)])
        }
        Reason::WrongEnd { relationship: "package import", end, kind } => {
            let what = archforge_shell_api::panels::a_kind(uis, kind)?;
            let text = match end {
                archforge_engine::End::Source => {
                    tr("The importing end is {what}, not a package of this model. A package import joins two packages; nothing was changed.")
                }
                archforge_engine::End::Target => {
                    tr("The imported end is {what}, not a package of this model. A package import joins two packages; nothing was changed.")
                }
                archforge_engine::End::Any => return None,
            };
            fmt(&text, &[("what", &what)])
        }
        Reason::WrongEnd { relationship: "package merge", end, kind } => {
            let what = archforge_shell_api::panels::a_kind(uis, kind)?;
            let text = match end {
                archforge_engine::End::Source => {
                    tr("The receiving end is {what}, not a package of this model. A package merge joins two packages; nothing was changed.")
                }
                archforge_engine::End::Target => {
                    tr("The merged end is {what}, not a package of this model. A package merge joins two packages; nothing was changed.")
                }
                archforge_engine::End::Any => return None,
            };
            fmt(&text, &[("what", &what)])
        }
        Reason::WrongEnd { relationship: "include", end, kind } => {
            let what = archforge_shell_api::panels::a_kind(uis, kind)?;
            let text = match end {
                archforge_engine::End::Source => tr("The including end is {what}, not a use case. An include joins two use cases."),
                archforge_engine::End::Target => tr("The included end is {what}, not a use case. An include joins two use cases."),
                archforge_engine::End::Any => return None,
            };
            fmt(&text, &[("what", &what)])
        }
        Reason::SameKind { relationship } => match *relationship {
            "dependency" => tr("This relationship is a dependency already. Choose a package import or a package merge."),
            "package import" => tr("This relationship is a package import already. Choose a dependency or a package merge."),
            "package merge" => tr("This relationship is a package merge already. Choose a dependency or a package import."),
            _ => return None,
        },
        Reason::VisibilityNeeded => tr("A package import is public or private. Choose one of the two; nothing was changed."),
        Reason::InvalidLabelSlot { slot, diagram } => fmt(&invalid_label_slot(), &[("slot", slot), ("diagram", diagram)]),
        Reason::DuplicateAppearanceIntegrity { diagram, edges } => fmt(&shown_twice(), &[("diagram", diagram), ("edges", &edges.join(", "))]),
        Reason::UnsupportedReferenceMapping { referrer, field } => fmt(&unsupported_reference(), &[("referrer", referrer), ("field", field)]),
        Reason::InapplicableStereotype { stereotype, metaclass } => {
            fmt(&inapplicable_stereotype(), &[("stereotype", stereotype), ("metaclass", metaclass)])
        }
        Reason::ConflictingStereotype { stereotype, property } => {
            fmt(&conflicting_stereotype(), &[("stereotype", stereotype), ("property", property)])
        }
        Reason::ReviewRequired => review_required(),
        Reason::PreviewSpent { .. } => preview_spent(),
        Reason::PreviewTokenMissing => tr("This conversion has no review to apply. Review it first, then apply it; nothing was changed."),
        Reason::PreviewUnverifiable => {
            tr("This conversion's review can no longer be checked. Review it again before applying it; nothing was changed.")
        }
        Reason::SurvivorNeeded { .. } => survivor_needed(),
        Reason::StaleChoice { candidates } if candidates.is_empty() => {
            tr("The chosen relationship does not join these two elements, or no longer does, and none does now. Nothing was changed.")
        }
        Reason::StaleChoice { .. } => {
            tr("The chosen relationship does not join these two elements, or no longer does. Choose again among those that do. Nothing was changed.")
        }
        Reason::MergeViolation(violation) => merge_said(violation)?,
        Reason::ResourceLimit(limit) => limit_said(limit)?,
        Reason::IdEmpty { kind: "package" } => tr("No package is given. Give its id."),
        Reason::NotA { kind: "package", name } => fmt(&tr("{name} is not a package."), &[("name", name)]),
        Reason::NotOwnDiagram { diagram, package, own: false } => fmt(
            &tr("{diagram} is not one of the diagrams of {package}. Create a UML structure diagram for {package} first, then choose it."),
            &[("diagram", diagram), ("package", package)],
        ),
        Reason::NotOwnDiagram { diagram, package, own: true } => fmt(
            &tr("{diagram} is not one of the diagrams of {package}. Choose one of its own UML structure diagrams as its default diagram."),
            &[("diagram", diagram), ("package", package)],
        ),
        Reason::NoDiagramYet { package } => fmt(
            &tr("{package} has no UML structure diagram yet, so there is nothing to open. Create a UML structure diagram for it first."),
            &[("package", package)],
        ),
        Reason::ParentDefaultUnsound { parent, fault: None, .. } => {
            #[rustfmt::skip]
            let text = tr("{parent} has no UML structure diagram yet to take this package's diagrams. Create a UML structure diagram for it first. Nothing was changed.");
            fmt(&text, &[("parent", parent)])
        }
        Reason::ParentDefaultUnsound { parent, fault: Some(_), own: false } => {
            #[rustfmt::skip]
            let text = tr("{parent} has no valid default diagram to take this package's diagrams. Create a UML structure diagram for it, then choose it. Nothing was changed.");
            fmt(&text, &[("parent", parent)])
        }
        Reason::ParentDefaultUnsound { parent, fault: Some(_), own: true } => fmt(
            &tr("{parent} has no valid default diagram to take this package's diagrams. Choose its default first. Nothing was changed."),
            &[("parent", parent)],
        ),
        other => {
            return relationship_said(other)
                .or_else(|| template_said(uis, other))
                .or_else(|| set_and_end_said(other))
                .or_else(|| member_said(other))
                .or_else(|| profile_said(uis, other))
                .or_else(|| constraint_said(other))
                .or_else(|| target_said(other));
        }
    })
}

fn merge_said(violation: &MergeViolation) -> Option<String> {
    use archforge_uml::package_relationships::{MERGE_ANCESTOR, MERGE_CYCLE, MERGE_DESCENDANT};
    let MergeViolation { rule, route, omitted } = violation;
    #[rustfmt::skip]
    let template = match (*rule, &route[..]) {
        (MERGE_CYCLE, _) => tr("This merge would close a cycle of merges: {route}. A package never merges itself, directly or through others. Nothing was changed."),
        (MERGE_ANCESTOR, [_, _]) => tr("{merged} holds {receiving}, and a package cannot merge a package that holds it. Choose a package that does not hold {receiving}. Nothing was changed."),
        (MERGE_DESCENDANT, [_, _]) => tr("{receiving} holds {merged}, and a package cannot merge a package it holds. Choose a package outside {receiving}. Nothing was changed."),
        _ => return None,
    };
    route_said(&template, route, *omitted)
}

fn route_said(template: &str, route: &[Box<str>], omitted: usize) -> Option<String> {
    let mut hops: Vec<String> = route.iter().map(ToString::to_string).collect();
    if omitted > 0 {
        let more = trn("… and {n} more package", "… and {n} more packages", u64::try_from(omitted).ok()?);
        hops.insert(hops.len().saturating_sub(1), more);
    }
    let (receiving, merged) = (route.first().map_or("", |p| &**p), route.get(1).map_or("", |p| &**p));
    Some(fmt(template, &[("route", &hops.join(" → ")), ("receiving", receiving), ("merged", merged)]))
}

pub(crate) fn invalid_stored(store: &Store) -> Option<Invalid> {
    use archforge_uml::package_relationships::broken_stored;
    let (broken, total) = broken_stored(store, InvalidStoredModel::KEPT);
    if total == 0 {
        return None;
    }
    let findings = broken.iter().filter_map(|(merge, v)| Some(Problem { element: *merge, text: stored_said(v)? })).collect();
    Some(Invalid { found: found(broken.iter().map(|(_, v)| v)), findings, total })
}

pub(crate) fn found<'a>(broken: impl Iterator<Item = &'a MergeViolation> + Clone) -> String {
    use archforge_uml::package_relationships::MERGE_CYCLE;
    let cycle = broken.clone().any(|v| v.rule == MERGE_CYCLE);
    let nested = broken.clone().any(|v| v.rule != MERGE_CYCLE);
    let found: Vec<String> = [(cycle, tr("Merge cycle found.")), (nested, tr("Merge of nested packages found."))]
        .into_iter()
        .filter_map(|(found, words)| found.then_some(words))
        .collect();
    found.join(" ")
}

fn stored_said(violation: &MergeViolation) -> Option<String> {
    use archforge_uml::package_relationships::{MERGE_ANCESTOR, MERGE_CYCLE, MERGE_DESCENDANT};
    let MergeViolation { rule, route, omitted } = violation;
    #[rustfmt::skip]
    let template = match (*rule, &route[..]) {
        (MERGE_CYCLE, _) => tr("Merge cycle: {route}. Remove one merge to resolve this finding."),
        (MERGE_ANCESTOR, [_, _]) => tr("{receiving} merges {merged}, which holds it. Remove this merge to resolve this finding."),
        (MERGE_DESCENDANT, [_, _]) => tr("{receiving} merges {merged}, which it holds. Remove this merge to resolve this finding."),
        _ => return None,
    };
    route_said(&template, route, *omitted)
}

fn limit_said(limit: &ResourceLimit) -> Option<String> {
    use archforge_uml::limits::{DEPTH, WORK};
    #[rustfmt::skip]
    let template = match limit.resource {
        DEPTH => tr("The package merge rules could not all be checked: what they read is nested more than {cap} levels deep. Nothing is stored unchecked, and trying again reaches the same limit. Nothing was changed."),
        WORK => tr("The package merge rules could not all be checked: checking them would take more than {cap} steps. Nothing is stored unchecked, and trying again reaches the same limit. Nothing was changed."),
        _ => return None,
    };
    Some(fmt(&template, &[("cap", &limit.cap.to_string())]))
}

pub(crate) fn disabled(reason: &str) -> Option<String> {
    use archforge_uml::{
        applications, bindings, commands, constraints, generalization_sets, links, members, nary, nesting, objects, profiles, qualifiers, templates,
    };
    Some(match reason {
        commands::NO_PACKAGES => tr("There is no package yet."),
        members::NO_CLASSES => tr("There is no class, interface, enumeration, data type or primitive type yet."),
        members::NO_CLASS => tr("There is no class yet."),
        members::NO_ENUMERATIONS => tr("There is no enumeration yet."),
        nesting::NO_OWNERS => tr("There is no class or interface yet."),
        qualifiers::NO_ASSOCIATIONS => tr("There is no association or association class yet."),
        nary::NO_NARY => tr("There is no n-ary association yet."),
        generalization_sets::NO_GENERALIZATIONS => tr("There is no generalization yet."),
        generalization_sets::NO_SETS => tr("There is no generalization set yet."),
        objects::NO_OBJECTS => tr("There is no object yet."),
        links::NO_LINKS => tr("There is no link yet."),
        constraints::NO_CONTEXTS => tr("There is no class, interface, enumeration, data type, primitive type, association class or package yet."),
        constraints::NO_CONSTRAINTS => tr("There is no constraint yet."),
        templates::NO_TEMPLATES => tr("There is no class, interface or data type yet."),
        templates::NO_PARAMETERS => tr("There is no template parameter yet."),
        bindings::NO_TEMPLATES => tr("There is no template yet: give a class, an interface or a data type a template parameter first."),
        bindings::NO_BINDINGS => tr("There is no template binding yet."),
        profiles::NO_PROFILES => tr("There is no profile yet."),
        profiles::NO_STEREOTYPES => tr("There is no stereotype yet."),
        applications::NO_APPLICATIONS => tr("No stereotype is applied yet."),
        _ => return None,
    })
}

fn constraint_said(reason: &Reason) -> Option<String> {
    Some(match reason {
        Reason::IdEmpty { kind: "constraint" } => tr("No constraint is given. Give its id."),
        Reason::NotA { kind: "constraint", name } => fmt(&tr("{name} is not a constraint of this model."), &[("name", name)]),
        Reason::IdsExpected { kind: "constrained element" } => tr("Give the elements as a list of ids."),
        Reason::NoContext => tr("This constraint is among no element's constraints."),
        Reason::NoPlace { kind: "constraint", at, last } => fmt(
            &tr("There is no place {at} among the constraints. Give a place from 0 to {last}, or -1 for the last."),
            &[("at", &at.to_string()), ("last", &last.to_string())],
        ),
        Reason::OneCoordinate => tr("Give both x and y, or neither to place it where it reads."),
        Reason::BracesNoElement => tr("Braces sit by an element they constrain, and this diagram shows none of them. Show it as a linked note."),
        Reason::NotAContext => tr("Only a classifier of the model's own or a package owns constraints."),
        Reason::NotConstrainable => tr("A constraint names only elements of this model."),
        Reason::TooMany { kind: "constrained element", max } => fmt(&tr("A constraint names at most {max} elements."), &[("max", &max.to_string())]),
        Reason::NamedTwice { kind: "constrained element", .. } => tr("An element is named twice. Name each element once."),
        Reason::TooManyComments { max } => fmt(
            &tr("This element owns {max} comments or more, so its description can't be found. Remove some in the file first."),
            &[("max", &max.to_string())],
        ),
        _ => return None,
    })
}

fn target_said(reason: &Reason) -> Option<String> {
    const SUBSETTED: &str = "subsetted property";
    const REDEFINED: &str = "redefined property";
    Some(match reason {
        Reason::TooMany { kind: SUBSETTED, max } => fmt(&tr("A property subsets at most {max} properties."), &[("max", &max.to_string())]),
        Reason::TooMany { kind: REDEFINED, max } => fmt(&tr("A property redefines at most {max} properties."), &[("max", &max.to_string())]),
        Reason::NamedTwice { kind: SUBSETTED | REDEFINED, .. } => tr("An element is named twice. Name each element once."),
        Reason::IdsExpected { kind: SUBSETTED | REDEFINED } => tr("Give the properties as a list of ids."),
        Reason::IdEmpty { kind: SUBSETTED | REDEFINED } => tr("An item in the list has no id. Give each property's id."),
        Reason::NotAnItemKey { key } => fmt(&tr("{key} is not a key here. An item holds an id and a name."), &[("key", key)]),
        Reason::BuiltInNotLeaf { name } => fmt(&tr("{name} is a built-in type, which is never made leaf."), &[("name", name)]),
        Reason::Redefined(names) => crate::uml_panel::leaf_refusal(names),
        Reason::TargetBreaks { name, rule, redefining } => crate::uml_panel::target_refusal(name, *rule, *redefining),
        other => return crate::uml_panel::default_said(other),
    })
}

fn profile_said(uis: &[&'static dyn NotationUi], reason: &Reason) -> Option<String> {
    let offered = || archforge_uml::profiles::METACLASSES.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ");
    Some(match reason {
        Reason::ProfileApplied { package, profile } => {
            fmt(&tr("{package} applies {profile} already."), &[("package", package), ("profile", profile)])
        }
        Reason::ProfileNotApplied { package, profile } => {
            fmt(&tr("{package} does not apply {profile}."), &[("package", package), ("profile", profile)])
        }
        Reason::TooMany { kind: "stereotype", max } => fmt(&tr("A profile holds at most {max} stereotypes."), &[("max", &max.to_string())]),
        Reason::TooMany { kind: "metaclass", max } => fmt(&tr("A stereotype extends at most {max} metaclasses."), &[("max", &max.to_string())]),
        Reason::MetaclassNotExtendable { name } => fmt(
            &tr("Stereotypes can't extend the UML metaclass {name} yet. A stereotype extends {metaclasses}."),
            &[("name", name), ("metaclasses", &offered())],
        ),
        Reason::NotAMetaclass { name } => fmt(
            &tr("{name} is not a metaclass a stereotype can extend. A stereotype extends {metaclasses}."),
            &[("name", name), ("metaclasses", &offered())],
        ),
        Reason::NamedTwice { kind: "metaclass", name } => fmt(&tr("{name} is named twice. Name each metaclass once."), &[("name", name)]),
        Reason::NamesExpected { kind: "metaclass" } => tr("Give the metaclasses as a list of names."),
        Reason::InNoProfile => tr("This stereotype is in no profile."),
        Reason::ExtensionEnd { name } => {
            fmt(&tr("{name} is a stereotype's extension end. Drop the metaclass from what the stereotype extends instead."), &[("name", name)])
        }
        Reason::ExtensionName { name } => fmt(
            &tr("A stereotype keeps names that start with {prefix} for its extensions. Give {name} another name."),
            &[("prefix", archforge_uml::profiles::BASE), ("name", name)],
        ),
        Reason::TypesNoStereotypeProperty { name, kind } => fmt(
            &tr("{name} is {what}. A stereotype's property is typed by a primitive type, an enumeration or a data type."),
            &[("name", name), ("what", &archforge_shell_api::panels::a_kind(uis, kind)?)],
        ),
        Reason::ValuesSet { name, elements } => {
            let n = u64::try_from(*elements).ok()?;
            let set = trn("{name} has values on {n} element. Remove those first.", "{name} has values on {n} elements. Remove those first.", n);
            fmt(&set, &[("name", name)])
        }
        Reason::NotA { kind: "object", name } => fmt(&tr("{name} is not an object. No package holds it."), &[("name", name)]),
        Reason::ClassifiesNoObject { name, kind: "stereotype" } => {
            fmt(&tr("{name} is a stereotype. It is applied to an element and classifies no object."), &[("name", name)])
        }
        Reason::ClassifiesNoObject { name, kind: "association" } => {
            fmt(&tr("{name} is an association. Its instances are links between objects, never objects."), &[("name", name)])
        }
        Reason::ClassifiesNoObject { name, kind } => {
            let what = archforge_shell_api::panels::a_kind(uis, kind)?;
            let said = tr("{name} is {what}, which classifies no object. Only classes, interfaces and data types of any kind do.");
            fmt(&said, &[("name", name), ("what", &what)])
        }
        Reason::TooMany { kind: "classifier", max } => fmt(&tr("An object has at most {max} classifiers."), &[("max", &max.to_string())]),
        Reason::ObjectsSet { .. } | Reason::ObjectsClassified { .. } | Reason::ObjectsName(_) => objects_said(reason)?,
        Reason::SlotRefused { object, feature, why } => slot_said(object, feature, *why),
        Reason::SlotNames(n) => fmt(
            &tr("{slot} names {object} as an instance of {type}. Clear that value first."),
            &[("slot", &n.slot), ("object", &n.object), ("type", &n.ty)],
        ),
        Reason::SpecificationUnfit { value, classifiers, kept } => {
            let n = u64::try_from(classifiers.len()).ok()?;
            let said = trn("{value} is no value of {classifiers}.", "{value} is a value of none of {classifiers}.", n);
            let said = fmt(&said, &[("value", value), ("classifiers", &classifiers.join(", "))]);
            if *kept { format!("{said} {}", tr("Change or clear the value first.")) } else { said }
        }
        other => return links_said(uis, other).or_else(|| crate::uml_stereotypes::said(uis, other)),
    })
}

fn links_said(uis: &[&'static dyn NotationUi], reason: &Reason) -> Option<String> {
    Some(match reason {
        Reason::NotA { kind: "association", name } => fmt(&tr("{name} is not an association."), &[("name", name)]),
        Reason::NotA { kind: "link", name } => fmt(&tr("{name} is not a link."), &[("name", name)]),
        Reason::NotA { kind: "association end", name } => fmt(&tr("{name} is not one of the association's ends."), &[("name", name)]),
        Reason::NotAnObject { name, kind } => {
            let what = archforge_shell_api::panels::a_kind(uis, kind)?;
            fmt(&tr("{name} is {what}, not an object."), &[("name", name), ("what", &what)])
        }
        Reason::EndCount { association, ends, .. } => {
            let n = u64::try_from(*ends).ok()?;
            let line =
                trn("A link of {association} has an object at its {n} end.", "A link of {association} has an object at each of its {n} ends.", n);
            fmt(&line, &[("association", association)])
        }
        Reason::EndMisfit(m) => {
            fmt(&tr("{object} is not an instance of {type}, the type of the end {end}."), &[("object", &m.object), ("type", &m.ty), ("end", &m.end)])
        }
        Reason::NoPlace { kind: "end", at, last } => {
            fmt(&tr("There is no end {at}. Give a place from 0 to {last}."), &[("at", &at.to_string()), ("last", &last.to_string())])
        }
        Reason::NamedTwice { kind: "end", name } => fmt(&tr("The end {name} is given twice. Give each end one object."), &[("name", name)]),
        Reason::ItemsExpected { kind: "link end" } => tr("Give each end with its object, or every object by its id in the order of the ends."),
        Reason::IdsExpected { kind: "object" } => tr("Give each object by its id."),
        Reason::IdsExpected { kind: "association end" } => tr("Give the end by its place or its id."),
        Reason::IdEmpty { kind: "object" } => tr("No object is given. Give its id."),
        Reason::IdEmpty { kind: "association end" } => tr("No end is given. Give its place or its id."),
        _ => return None,
    })
}

fn slot_said(object: &str, feature: &str, why: archforge_engine::SlotRule) -> String {
    use archforge_engine::EndMend::{Clear, Redraw, Set};
    use archforge_engine::SlotRule::{EndShape, HasNone, HasNoneToShow, HasSeveral, LineEnd, NoPath, NotItsFeature, NotItsValue, SharedName};
    let said = match why {
        NotItsFeature => tr("No classifier of the object {object} has {feature}."),
        SharedName => tr("Several attributes of the object {object} are named {feature}. Give the id of one."),
        HasSeveral => tr("The object {object} has several slots for {feature}. Clear them first."),
        HasNone => tr("The object {object} has no slot for {feature}, so there is nothing to clear."),
        HasNoneToShow => tr("The object {object} has no slot for {feature}, so there is no type to show."),
        EndShape(Clear) => tr("The link object {object} has several slots for its end {feature}. Clear them first."),
        EndShape(Redraw) => tr("The link {object} has several slots for its end {feature}. Remove the link and draw it again."),
        EndShape(Set) => tr("The link {object} does not name exactly one object at {feature}. Set that end first."),
        NoPath => tr("There is no path to draw for {feature} of the object {object}: this diagram shows no object it would lead to."),
        LineEnd => tr("The line of the link object {object} shows its end {feature}, so that end is never drawn as a path."),
        NotItsValue => tr("The object {object} does not have that value for {feature}. Give the id of one it has."),
    };
    fmt(&said, &[("object", object), ("feature", feature)])
}

fn objects_said(reason: &Reason) -> Option<String> {
    use archforge_engine::Instance::{Link, Literal, Object};
    let (objects, count, kind, mut args): (&[String], usize, _, Vec<(&str, &str)>) = match reason {
        Reason::ObjectsSet { name, objects, count, kind } | Reason::ObjectsClassified { name, objects, count, kind } => {
            (objects, *count, *kind, vec![("name", name)])
        }
        Reason::ObjectsName(l) => (&l.objects, l.count, l.kind, vec![("property", &l.property), ("named", &l.named)]),
        _ => return None,
    };
    let named = !objects.is_empty();
    let n = u64::try_from(if named { objects.len() } else { count }).ok()?;
    let said = match (reason, kind, named) {
        (Reason::ObjectsSet { .. }, Object, false) => trn("{n} object sets {name}.", "{n} objects set {name}.", n),
        (Reason::ObjectsSet { .. }, Object, true) => trn("The object {objects} sets {name}.", "The objects {objects} set {name}.", n),
        (Reason::ObjectsSet { .. }, Literal, false) => trn("{n} literal sets {name}.", "{n} literals set {name}.", n),
        (Reason::ObjectsSet { .. }, Literal, true) => trn("The literal {literals} sets {name}.", "The literals {literals} set {name}.", n),
        (Reason::ObjectsSet { .. }, Link, false) => trn("{n} link has an object at {name}.", "{n} links have an object at {name}.", n),
        (Reason::ObjectsSet { .. }, Link, true) => trn("The link {links} has an object at {name}.", "The links {links} have an object at {name}.", n),
        (Reason::ObjectsClassified { .. }, Object, false) => trn("{name} classifies {n} object.", "{name} classifies {n} objects.", n),
        (Reason::ObjectsClassified { .. }, Object, true) => {
            trn("{name} classifies the object {objects}.", "{name} classifies the objects {objects}.", n)
        }
        (Reason::ObjectsClassified { .. }, Link, false) => trn("{name} classifies {n} link.", "{name} classifies {n} links.", n),
        (Reason::ObjectsClassified { .. }, Link, true) => trn("{name} classifies the link {links}.", "{name} classifies the links {links}.", n),
        (Reason::ObjectsName(_), Object, false) => trn("{n} object sets {property} to {named}.", "{n} objects set {property} to {named}.", n),
        (Reason::ObjectsName(_), Object, true) => {
            trn("The object {objects} sets {property} to {named}.", "The objects {objects} set {property} to {named}.", n)
        }
        (Reason::ObjectsName(_), Literal, false) => trn("{n} literal sets {property} to {named}.", "{n} literals set {property} to {named}.", n),
        (Reason::ObjectsName(_), Literal, true) => {
            trn("The literal {literals} sets {property} to {named}.", "The literals {literals} set {property} to {named}.", n)
        }
        _ => return None,
    };
    let list = crate::uml_sets::and_list(objects);
    args.extend([("objects", list.as_str()), ("links", list.as_str()), ("literals", list.as_str())]);
    let then = match (reason, kind) {
        (Reason::ObjectsClassified { .. }, Object) => {
            trn("Remove it or change its classifiers first.", "Remove them or change their classifiers first.", n)
        }
        (_, Link) => trn("Remove it first.", "Remove them first.", n),
        (Reason::ObjectsSet { .. } | Reason::ObjectsName(_), Object) => trn("Clear the value first.", "Clear the values first.", n),
        _ => trn("Change it in the file first.", "Change them in the file first.", n),
    };
    Some(format!("{} {}", fmt(&said, &args), then))
}

fn relationship_said(reason: &Reason) -> Option<String> {
    Some(match reason {
        Reason::SpecializesOnlyItsKind { kind } => match *kind {
            "interface" => tr("An interface specializes only an interface"),
            "enumeration" => tr("An enumeration specializes only an enumeration"),
            "data type" => tr("A data type specializes only a data type"),
            "primitive type" => tr("A primitive type specializes only a primitive type"),
            _ => return None,
        },
        Reason::OnlyItsKindSpecializes { kind } => match *kind {
            "enumeration" => tr("Only an enumeration specializes an enumeration"),
            "data type" => tr("Only a data type specializes a data type"),
            "primitive type" => tr("Only a primitive type specializes a primitive type"),
            _ => return None,
        },
        Reason::CannotSpecialize { kind: "class" | "association class", general: "interface" } => tr("A class cannot specialize an interface"),
        Reason::SpecializesNothing { kind: "built-in type" } => tr("A built-in type specializes nothing"),
        Reason::NothingSpecializes { kind: "association class" } => tr("Nothing specializes an association class"),
        Reason::Final { name } => {
            fmt(&tr("{name} is final: nothing may specialise it. Clear \"No subclasses\" in its Properties first."), &[("name", name)])
        }
        Reason::Itself { relationship: "generalization", .. } => tr("A classifier cannot specialize itself"),
        Reason::Itself { relationship: "association class", .. } => tr("An association class does not join itself"),
        Reason::Itself { relationship: "package import", .. } => tr("A package cannot import itself"),
        Reason::Itself { relationship: "package merge", .. } => tr("A package cannot merge itself"),
        Reason::Again { relationship: "generalization" } => tr("This one specializes that one already"),
        Reason::Again { relationship: "realization" } => tr("This class realizes that interface already"),
        Reason::Cycle { relationship: "generalization" } => tr("That one specializes this one already, which would make a cycle"),
        Reason::WrongEnd { relationship: "binding", end: archforge_engine::End::Source, .. } => {
            tr("Only a class, an interface or a data type binds a template")
        }
        Reason::WrongEnd { relationship: "binding", end: archforge_engine::End::Target, .. } => {
            tr("A binding ends at a template: a class, an interface or a data type with template parameters")
        }
        Reason::KindsDiffer { relationship: "binding" } => tr("A template is bound by a classifier of its own kind"),
        Reason::Itself { relationship: "binding", .. } => tr("A template does not bind itself"),
        Reason::Again { relationship: "binding" } => tr("This one binds that template already"),
        Reason::Cycle { relationship: "binding" } => tr("That template binds this one already, which would make a cycle"),
        Reason::WrongEnd { relationship: "association", kind, .. } => match *kind {
            "enumeration" => tr("An enumeration is a data type and joins no association"),
            "data type" => tr("A data type joins no association"),
            "primitive type" => tr("A primitive type joins no association"),
            _ => return None,
        },
        Reason::WrongEnd { relationship: "association class", .. } => tr("An association class joins only classes"),
        Reason::Again { relationship: "association" } => tr("This actor and this use case are associated already"),
        Reason::Participation(rule) => match rule {
            ParticipationRule::ActorPartner => tr("UML associates an actor only with a use case, a component or a class"),
            ParticipationRule::OnlyActorWithGoal => {
                tr("UML allows this association, but Archforge associates an actor only with a use case and a use case only with an actor")
            }
            ParticipationRule::TwoEnds => tr("An association with an actor or a use case has exactly two ends in UML"),
            ParticipationRule::KeepsKind => tr("This end moves only onto another element of its own kind"),
            ParticipationRule::Plain => tr("An association of an actor and a use case has no direction and no aggregation"),
            ParticipationRule::DrawnBetweenBoth => tr("A use case diagram draws an association only between actors and use cases"),
        },
        Reason::CommonSubject(shared) => {
            #[rustfmt::skip]
            let said = match shared.other {
                Some(_) => tr("{goal} and {other} are associated, or would be, and {subject} would be a subject of both. UML allows associated use cases no common subject."),
                None => tr("{goal} is associated with itself, or would be, and {subject} would be its subject. UML allows associated use cases no common subject."),
            };
            let other = shared.other.as_deref().unwrap_or_default();
            fmt(&said, &[("goal", &shared.goal), ("other", other), ("subject", &shared.subject)])
        }
        Reason::SubjectDepicted(depicted) => {
            let on = if depicted.omitted == 0 {
                crate::uml_sets::and_list(&depicted.diagrams)
            } else {
                let others = trn("{names} and {n} other diagram", "{names} and {n} other diagrams", depicted.omitted as u64);
                fmt(&others, &[("names", &depicted.diagrams.join(", ")), ("n", &depicted.omitted.to_string())])
            };
            let said = tr("{goal} is drawn inside {subject} on {diagrams}. Move it out of the boundary there or remove it from the diagram first.");
            fmt(&said, &[("goal", &depicted.goal), ("subject", &depicted.subject), ("diagrams", &on)])
        }
        Reason::Itself { relationship: "include", .. } => tr("A use case cannot include itself"),
        Reason::Inclusion(rule) => inclusion_said(rule),
        Reason::WrongEnd { relationship: "realization", end: archforge_engine::End::Source, .. } => tr("Only a class implements an interface"),
        Reason::WrongEnd { relationship: "realization", end: archforge_engine::End::Target, .. } => tr("A class realizes only an interface"),
        _ => return None,
    })
}

fn goal_said(named: &Named) -> String {
    match named {
        Named::Name(name) => name.clone(),
        Named::Unnamed { .. } => tr("Use case"),
    }
}

pub(crate) fn included_pair(rule: &InclusionRule) -> [String; 2] {
    let (InclusionRule::Again { including, included } | InclusionRule::Circle { including, included, .. }) = rule;
    [goal_said(including), goal_said(included)]
}

pub(crate) fn inclusion_said(rule: &InclusionRule) -> String {
    let goal = goal_said;
    match rule {
        InclusionRule::Again { including, included } => {
            fmt(&tr("{including} includes {included} already"), &[("including", &goal(including)), ("included", &goal(included))])
        }
        InclusionRule::Circle { included, through, omitted, including } => {
            let mut goals: Vec<String> = through.iter().map(goal).collect();
            if *omitted > 0 {
                let more = trn("{n} more use case", "{n} more use cases", u64::try_from(*omitted).unwrap_or(u64::MAX));
                goals.insert(goals.len().saturating_sub(1), more);
            }
            let said = match goals.is_empty() {
                true => tr("{included} already includes {including}. A use case cannot include itself, even through another use case."),
                false => {
                    tr("{included} already includes {including} through {goals}. A use case cannot include itself, even through another use case.")
                }
            };
            let goals = crate::uml_sets::and_list(&goals);
            fmt(&said, &[("included", &goal(included)), ("including", &goal(including)), ("goals", &goals)])
        }
    }
}

fn template_said(uis: &[&'static dyn NotationUi], reason: &Reason) -> Option<String> {
    use archforge_uml::templates::Kind;
    let kind = |noun: &str| Kind::ALL.into_iter().find(|k| k.noun() == noun);
    Some(match reason {
        Reason::KindNotSupported { kind: k } => {
            fmt(&tr("{kind} template parameters are not supported yet."), &[("kind", &crate::uml_templates::kind_word(kind(k)?))])
        }
        Reason::TooMany { kind: "template parameter", max } => fmt(&tr("A template has at most {max} parameters."), &[("max", &max.to_string())]),
        Reason::NeedsArgument(params) => {
            crate::uml_bindings::lacking(&params.iter().map(|p| Some((p.name.as_str(), kind(p.kind)?))).collect::<Option<Vec<_>>>()?)?
        }
        Reason::Misfit(p) => crate::uml_templates::must(&p.name, kind(p.kind)?, p.constraint.as_deref()),
        Reason::DefaultMisfit(p) => {
            fmt(&tr("{default} does not fit {name}: pick a default its arguments could be."), &[("default", &p.argument), ("name", &p.name)])
        }
        Reason::NeedsDefault(p) => fmt(
            &tr("{bound} binds {template} and gives {name} no argument, so {name} needs a default."),
            &[("bound", &p.bound), ("template", &p.template), ("name", &p.name)],
        ),
        Reason::WouldNotFit(p) => fmt(
            &tr("{bound} binds {name} -> {actual}, which would no longer fit. Change or remove that binding first."),
            &[("bound", &p.bound), ("name", &p.name), ("actual", &p.argument)],
        ),
        Reason::ParameterInUse(p) => fmt(
            &tr("{bound} binds {name} -> {actual}. Change or remove that binding first, then remove {name}."),
            &[("bound", &p.bound), ("name", &p.name), ("actual", &p.argument)],
        ),
        Reason::DefaultWouldNotFit(p) => fmt(
            &tr("{actual} is the default of {name} in {template} and would no longer fit it. Change that default first."),
            &[("actual", &p.argument), ("name", &p.name), ("template", &p.template)],
        ),
        Reason::ArgumentInUse(p) => fmt(
            &tr("{bound} binds {template} with {name} -> {actual}. Change or remove that binding first, then remove {actual}."),
            &[("bound", &p.bound), ("template", &p.template), ("name", &p.name), ("actual", &p.argument)],
        ),
        Reason::DefaultInUse(p) => {
            #[rustfmt::skip]
            let text = tr("{bound} binds {template} and takes {actual}, the default of {name}. Give {name} another default first, then remove {actual}.");
            fmt(&text, &[("bound", &p.bound), ("template", &p.template), ("actual", &p.argument), ("name", &p.name)])
        }
        Reason::LastParameter(p) => fmt(
            &tr("{bound} binds {template}, and {name} is its last parameter. Remove that binding first, then remove {name}."),
            &[("bound", &p.bound), ("template", &p.template), ("name", &p.name)],
        ),
        Reason::BuiltInTaken { kind, name } => fmt(
            &tr("The package {types} holds {what} named {name}, where that built-in type is kept: rename it to use the built-in type."),
            &[("what", &archforge_shell_api::panels::a_kind(uis, kind)?), ("name", name), ("types", archforge_uml::members::TYPES)],
        ),
        _ => return None,
    })
}

fn set_and_end_said(reason: &Reason) -> Option<String> {
    Some(match reason {
        Reason::TooFew { kind: "generalization", min: 1 } => tr("A set groups at least one generalization."),
        Reason::TooMany { kind: "generalization", max } => {
            trn("A set groups at most {n} generalization.", "A set groups at most {n} generalizations.", u64::try_from(*max).ok()?)
        }
        Reason::ParentsDiffer(ends) => crate::uml_sets::parents_differ(ends),
        Reason::TooFew { kind: "association end", min: 3 } => tr("An n-ary association needs three ends or more."),
        Reason::TooMany { kind: "association end", max } => fmt(&tr("An association takes at most {n} ends"), &[("n", &max.to_string())]),
        Reason::OtherEndAggregates => tr("The other end has an aggregation already: only the part's end has one."),
        Reason::WholeAllowsMany => tr("A composition's whole allows one at most: set the other end's multiplicity to 1 or 0..1 first."),
        Reason::WholeAllowsOne => tr("This end is a composition's whole, which allows one at most."),
        Reason::WholeNavigable => tr("The whole's end of an aggregation or composition is not navigable."),
        Reason::NaryAggregates => tr("An n-ary association's ends are not aggregations: only a binary association has a whole and a part."),
        Reason::TooMany { kind: "qualifier", max } => fmt(&tr("An end holds at most {max} qualifiers."), &[("max", &max.to_string())]),
        _ => return None,
    })
}

fn member_said(reason: &Reason) -> Option<String> {
    Some(match reason {
        Reason::MultiplicityUnread(fault) => multiplicity_said(*fault),
        Reason::NamedTwice { kind: "parameter", name } => {
            fmt(&tr("Two parameters are named {name}. Give one of them another name."), &[("name", name)])
        }
        Reason::TooMany { kind: "literal", max } => fmt(&tr("An enumeration holds at most {n} literals."), &[("n", &max.to_string())]),
        _ => return None,
    })
}

pub(crate) fn multiplicity_said(fault: MultiplicityFault) -> String {
    match fault {
        MultiplicityFault::Malformed => tr("Type a whole number, a range such as 2..5, or *."),
        MultiplicityFault::TooLarge { max } => fmt(&tr("A bound can be at most {max}."), &[("max", &max.to_string())]),
        MultiplicityFault::LowerMany => tr("The lower bound cannot be *."),
        MultiplicityFault::Reversed { lower } => fmt(&tr("The upper bound must be at least {lower}."), &[("lower", &lower.to_string())]),
    }
}

#[rustfmt::skip]
fn invalid_label_slot() -> String {
    tr("A line of this relationship on the diagram {diagram} has a label of the unknown text {slot}, which a conversion cannot weigh. Remove that label first; nothing was changed.")
}

fn shown_twice() -> String {
    tr("The diagram {diagram} shows this relationship as more than one line: {edges}. Remove the extra lines first; nothing was changed.")
}

#[rustfmt::skip]
fn unsupported_reference() -> String {
    tr("{referrer} refers to this relationship as its {field}, which the new kind cannot be. Change that reference first; nothing was changed.")
}

#[rustfmt::skip]
fn inapplicable_stereotype() -> String {
    tr("The stereotype «{stereotype}» on this relationship does not extend {metaclass}, the new kind. Remove it from this relationship first; nothing was changed.")
}

#[rustfmt::skip]
fn survivor_needed() -> String {
    tr("Several relationships of the new kind join these two elements in this direction already. Choose the one to reuse in its place; nothing was changed.")
}

#[rustfmt::skip]
fn review_required() -> String {
    tr("The model has changed since this conversion was reviewed. Review it again before applying it; nothing was changed.")
}

#[rustfmt::skip]
fn preview_spent() -> String {
    tr("This conversion has been applied already, so it is not applied again. Review it again to convert once more; nothing was changed.")
}

#[rustfmt::skip]
fn conflicting_stereotype() -> String {
    tr("«{stereotype}» is applied to the relationship chosen in its place too, with other values of {property}. Make them agree first; nothing was changed.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use archforge_shell_api::i18n::{LANGUAGES, register, set_language};
    use archforge_shell_api::notation_ui::NotationUi;

    #[test]
    fn a_missing_default_names_the_kind_of_diagram_that_can_be_one() {
        assert_eq!(register(crate::uml_ui::UmlUi.catalogues()), Ok(()));
        let mut english: Vec<String> = Vec::new();
        let (package, parent, diagram): (Box<str>, Box<str>, Box<str>) = ("Sales".into(), "Shop".into(), "Orders".into());
        for lang in LANGUAGES {
            set_language(lang.code);
            let kind = tr("UML structure diagram").to_lowercase();
            let faults =
                [BindingFault::Missing, BindingFault::Duplicate, BindingFault::DeadTarget, BindingFault::WrongKind, BindingFault::WrongOwner];
            let mut reasons = vec![
                Reason::NoDiagramYet { package: package.clone() },
                Reason::ParentDefaultUnsound { parent: parent.clone(), fault: None, own: false },
                Reason::NotOwnDiagram { diagram: diagram.clone(), package: package.clone(), own: false },
                Reason::DefaultDiagramOf { package: package.clone(), fault: Some(BindingFault::WrongOwner), own: false },
            ];
            reasons.extend(faults.map(|fault| Reason::ParentDefaultUnsound { parent: parent.clone(), fault: Some(fault), own: false }));
            reasons.extend(faults.map(|fault| Reason::InvalidBinding { fault, own: false }));
            let mut texts: Vec<String> = reasons.iter().map(|r| said(&[], r).unwrap_or_else(|| panic!("{r:?} is not said"))).collect();
            texts.push(no_structure_diagram());
            texts.push(tr("{package} has no UML structure diagram of its own to choose. Create one for it first."));
            for text in &texts {
                assert!(text.to_lowercase().contains(&kind), "{}: {text:?} does not say {kind:?}", lang.code);
            }
            if lang.code == "en" {
                english = texts;
            } else {
                assert_eq!(texts.len(), english.len(), "English is the first of the languages");
                for (text, english) in texts.iter().zip(&english) {
                    assert_ne!(text, english, "{}: said in English", lang.code);
                }
            }
        }
        set_language("en");
    }
}
