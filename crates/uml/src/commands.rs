//! UML's commands over the store: packages in the project's Model,
//! nested as deep as needed, and classes, interfaces, enumerations, data types and primitive types
//! in a package, added, renamed, moved and listed; an association class, made between two classes
//! (`relations`), renamed and moved here as the class it is. A package's classifiers share its names: no two
//! of them are named alike, whatever the case, so a type picked by its name is never in doubt, and
//! in the package Types the built-in types' names are kept for them. A built-in type keeps its
//! name and its package. Each
//! validates what it is given before it changes anything and refuses with a message naming the
//! key. Ids in parameters are the elements' UUIDs. Removing and describing go through the shared
//! `element.remove` and `element.describe` (a description is a Comment the element owns,
//! `descriptions`); a nested package removed hands what it holds up to its
//! parent (owner decision, for every notation).
//!
//! A package is made public or private within its owner with `uml.package.set` (AR-607), as a
//! classifier is with `uml.classifier.set`: UML's `PackageableElement::visibility`, the one the
//! import resolver reads. Every element holds one, public until it is set otherwise.

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Facts, Params, Reason, always, expected_revision};
use archforge_mof::{ClassId, Invalid, Obj, Store, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::{
    ASSOCIATION_CLASS, CLASS, DATA_TYPE, ENUMERATION, INSTANCE_SPECIFICATION, INTERFACE, PACKAGE, PRIMITIVE_TYPE, VisibilityKind, enumeration,
    named_element, package, packageable_element,
};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

/// The longest name of a package or a class.
pub const MAX_NAME: usize = 128;

/// Why a command is not available.
pub const NO_PACKAGES: &str = "There is no package yet.";

/// A refusal a person can meet in a screen: its sentence in the engine's English about the parameter
/// `key`, whose reason every caller types with [`CommandError::because`], so that a screen says it in
/// the language chosen (AR-1052). The test `every_refusal_a_screen_can_meet_has_its_reason_typed` holds
/// every caller to it.
pub(crate) fn refuse(key: &str, why: impl Into<String>) -> CommandError {
    CommandError::about(key, why)
}

/// [`refuse`] with a rule's sentence and its reason typed, as the rules that give both do.
pub(crate) fn refuse_for(key: &str, (why, reason): (String, Reason)) -> CommandError {
    refuse(key, why).because(reason)
}

/// A refusal no screen meets, so it is said in the engine's English alone: what only a command given by
/// hand asks for, as an agent gives one (an id that is none, an element of another class than the
/// parameter takes, a word that is none of its choices, a place past the last); what a screen checks by
/// the same rule before it runs the command, and says itself; or an element damaged as no command
/// leaves one. One a person can meet in a screen is [`refuse`]'s.
pub(crate) fn refuse_unseen(key: &str, why: impl Into<String>) -> CommandError {
    CommandError::about(key, why)
}

/// The refusal, under `key`, of an id that names nothing live, typed as [`Reason::NoElement`]: a screen
/// meets it when what it shows has gone meanwhile.
pub(crate) fn no_element(key: &str, id: &str) -> CommandError {
    refuse(key, format!("there is no element {}", short(id))).because(Reason::NoElement { id: short(id) })
}

/// The refusal of what the store did not take: the checks before it let none through a person can
/// give, so it is said in the engine's English alone, as [`refuse_unseen`]'s is.
pub(crate) fn fail(e: Invalid) -> CommandError {
    CommandError::new(e.to_string())
}

/// A fault of the model or of the code's own, that no parameter gives and no person can mend, said in
/// the engine's English alone, as [`refuse_unseen`]'s is.
pub(crate) fn fault(why: impl Into<String>) -> CommandError {
    CommandError::new(why)
}

pub(crate) fn text<'a>(p: &'a Params, key: &str) -> &'a str {
    p.str(key).unwrap_or_default()
}

pub(crate) fn short(s: &str) -> String {
    s.chars().take(40).collect()
}

pub(crate) fn uuid_of(store: &Store, obj: Obj) -> Result<String, CommandError> {
    store.uuid(obj).map(|u| u.to_string()).map_err(fail)
}

pub(crate) fn name_of(store: &Store, obj: Obj) -> String {
    archforge_core::name_of(store, obj)
}

pub(crate) fn has_packages(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).ok() == Some(PACKAGE)) { Ok(()) } else { Err(NO_PACKAGES) }
}

/// The live element the id under `key` names, of whatever class; never a template parameter's
/// classifier, which is its template's own (AR-130).
pub(crate) fn element_of(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let obj = live_element_of(store, p, key)?;
    match crate::templates::parameter_element_why(store, obj) {
        Some(why) => Err(refuse_for(key, why)),
        None => Ok(obj),
    }
}

/// The live element the id under `key` names, of whatever class, a template parameter's classifier
/// included: for a check that refuses that one in its own words, as a relationship's end check
/// does ([`crate::relations::model_end`]). An id that is none, or names nothing live, is refused.
pub(crate) fn live_element_of(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let id = text(p, key);
    let Some(uuid) = Uuid::parse(id) else { return Err(refuse_unseen(key, format!("{:?} is not an id", short(id)))) };
    store.by_uuid(uuid).filter(|o| store.is_alive(*o)).ok_or_else(|| no_element(key, id))
}

/// The element the id under `key` names, of `class` (`what` names it in a refusal). An
/// InstanceSpecification no package holds is no object: a stereotype application is refused as
/// one, typed as [`Reason::IsApplication`], and any other as no object, typed as [`Reason::NotA`].
/// Nor is a link (AR-964), or any element where an object is taken, a literal among them
/// (AR-952), refused typed as [`Reason::NotAnObject`]. What is no package where one is taken, a
/// profile among them, is refused typed as [`Reason::NotA`].
pub(crate) fn id_of(store: &Store, p: &Params, key: &str, class: ClassId, what: &str) -> Result<Obj, CommandError> {
    let obj = element_of(store, p, key)?;
    if store.class_of(obj).ok() != Some(class) {
        let refused = refuse_unseen(key, format!("{} is not {what}", text(p, key)));
        let name = || crate::applications::name_or_id(store, obj);
        return Err(match class {
            INSTANCE_SPECIFICATION => refused.because(Reason::NotAnObject { name: name().into(), kind: self::what(store, obj) }),
            PACKAGE => refused.because(Reason::NotA { kind: "package", name: name() }),
            _ => refused,
        });
    }
    if class == INSTANCE_SPECIFICATION && !crate::objects::is_object(store, obj) {
        if crate::applications::is_application(store, obj) {
            return Err(refuse(key, format!("{} is a stereotype application, not {what}", text(p, key))).because(Reason::IsApplication));
        }
        let name = crate::applications::name_or_id(store, obj);
        if crate::links::is_link(store, obj) {
            return Err(
                refuse(key, format!("{} is a link, not {what}", text(p, key))).because(Reason::NotAnObject { name: name.into(), kind: "link" })
            );
        }
        return Err(refuse(key, format!("{} is not {what}; no package holds it", text(p, key))).because(Reason::NotA { kind: "object", name }));
    }
    // A metaclass of the hidden UML library is UML's own, never the model's (AR-134).
    if let Some(refused) = crate::profiles::library_refusal(store, key, obj) {
        return Err(refused);
    }
    Ok(obj)
}

/// What an element is, with its article: a class, an interface.
pub(crate) fn a_what(store: &Store, o: Obj) -> String {
    with_article(what(store, o))
}

/// A kind of element ([`what`]) with its article: a class, an association, a use case.
pub(crate) fn with_article(what: &str) -> String {
    let vowel = what.starts_with(['a', 'e', 'i', 'o', 'u']) && !what.starts_with("us");
    let article = if vowel { "an" } else { "a" };
    format!("{article} {what}")
}

/// The class, interface, enumeration, data type, primitive type or association class the id under
/// `key` names.
pub(crate) fn classifier_of(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let obj = element_of(store, p, key)?;
    if !store.class_of(obj).is_ok_and(crate::is_classifier) {
        return Err(refuse_unseen(
            key,
            format!("{} is not a class, an interface, an enumeration, a data type, a primitive type or an association class", text(p, key)),
        ));
    }
    if let Some(refused) = crate::profiles::library_refusal(store, key, obj) {
        return Err(refused);
    }
    Ok(obj)
}

/// The project's Model, the root that holds the packages.
pub fn model(store: &Store) -> Result<Obj, CommandError> {
    store.alive().find(|o| store.class_of(*o).ok() == Some(archforge_core::MODEL)).ok_or_else(|| fault("the project has no model root"))
}

/// The members of `owner`'s list `prop` of `class`.
pub(crate) fn members(store: &Store, owner: Obj, prop: archforge_mof::PropId, class: ClassId) -> Vec<Obj> {
    store
        .list(owner, prop)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_ref)
        .filter(|o| store.is_alive(*o) && store.class_of(*o).ok() == Some(class))
        .collect()
}

/// The top-level packages of the model, in its order.
pub fn packages(store: &Store) -> Vec<Obj> {
    model(store).map(|m| members(store, m, archforge_core::model::MEMBER, PACKAGE)).unwrap_or_default()
}

/// The packages a package holds, in its order.
pub fn subpackages(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, PACKAGE)
}

/// Every package of the model, each before the packages it holds.
pub fn all_packages(store: &Store) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut stack: Vec<Obj> = packages(store).into_iter().rev().collect();
    while let Some(p) = stack.pop() {
        out.push(p);
        stack.extend(subpackages(store, p).into_iter().rev());
    }
    out
}

/// The name of the tag that marks the model's root package (owner, 2026-11-04): one plain package,
/// named after the project, that holds every package and diagram without another home.
pub const ROOT_TAG: &str = "archforge.root";

/// The model's root package: the top-level package the root tag marks, if there is one yet.
pub fn root_package(store: &Store) -> Option<Obj> {
    let top = packages(store);
    let m = model(store).ok()?;
    store.list(m, archforge_core::model::TAG).ok()?.iter().filter_map(Value::as_ref).find_map(|tag| {
        let named = store.get(tag, archforge_core::tag::NAME).ok().and_then(|v| v.as_str().map(str::to_string)).as_deref() == Some(ROOT_TAG);
        let element = store.list(tag, archforge_core::tag::ELEMENT).ok()?.iter().filter_map(Value::as_ref).next();
        element.filter(|e| named && top.contains(e))
    })
}

/// The root package, made when there is none: named after the project's model (a top-level
/// package of that name becomes it, and a profile of that name, which a package never stands beside, is
/// refused), marked with the root tag, and holding every other top-level
/// package whose name is free in it. Gives the root.
pub fn ensure_root(store: &mut Store) -> Result<Obj, CommandError> {
    if let Some(root) = root_package(store) {
        return Ok(root);
    }
    let m = model(store)?;
    let wanted = archforge_core::name_of(store, m);
    let wanted = if wanted.trim().is_empty() { "Model".to_string() } else { wanted };
    let top = packages(store);
    let root = match crate::names::clash(store, m, PACKAGE, &wanted, None) {
        Some(existing) if top.contains(&existing) => existing,
        Some(other) => {
            return Err(CommandError::new(format!(
                "the model holds {} named {}, {}, where its root package would be made; rename it first",
                a_what(store, other),
                name_of(store, other),
                uuid_of(store, other)?
            ))
            .because(Reason::OwnPackageTaken { kind: what(store, other), name: name_of(store, other) }));
        }
        None => {
            let pkg = store.create(PACKAGE).map_err(fail)?;
            set_name(store, pkg, &wanted)?;
            place_package(store, pkg, None)?;
            pkg
        }
    };
    let tag = store.create(archforge_core::TAG).map_err(fail)?;
    store.set(tag, archforge_core::tag::NAME, Value::str(ROOT_TAG)).map_err(fail)?;
    store.push(tag, archforge_core::tag::ELEMENT, Value::Ref(root)).map_err(fail)?;
    store.push(m, archforge_core::model::TAG, Value::Ref(tag)).map_err(fail)?;
    for pkg in top.into_iter().filter(|p| *p != root) {
        if crate::names::clash(store, root, PACKAGE, &name_of(store, pkg), None).is_none() {
            detach(store, pkg)?;
            place_package(store, pkg, Some(root))?;
        }
    }
    Ok(root)
}

/// What holds a package in `parent`: the parent, or the model at the top level.
fn holder_of(store: &Store, parent: Option<Obj>) -> Option<Obj> {
    parent.or_else(|| model(store).ok())
}

/// Whether `package` is `ancestor` or sits inside it, at any depth.
pub fn is_within(store: &Store, package: Obj, ancestor: Obj) -> bool {
    let mut at = Some(package);
    for _ in 0..256 {
        match at {
            Some(p) if p == ancestor => return true,
            Some(p) => at = package_of(store, p),
            None => return false,
        }
    }
    false
}

/// The classes of a package, in its order.
pub fn classes(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, CLASS)
}

/// The interfaces of a package, in its order.
pub fn interfaces(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, INTERFACE)
}

/// The enumerations of a package, in its order.
pub fn enumerations(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, ENUMERATION)
}

/// The data types of a package, in its order: the DataType metaclass alone, neither its
/// enumerations nor its primitive types, which UML makes data types too.
pub fn data_types(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, DATA_TYPE)
}

/// The primitive types of a package, in its order: the PrimitiveType metaclass alone. The package
/// Types holds the built-in ones (`members::is_built_in`).
pub fn primitive_types(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, PRIMITIVE_TYPE)
}

/// The association classes of a package, in its order.
pub fn association_classes(store: &Store, package: Obj) -> Vec<Obj> {
    members(store, package, package::PACKAGED_ELEMENT, ASSOCIATION_CLASS)
}

/// An enumeration's literals, in their order.
pub fn literals(store: &Store, enumeration: Obj) -> Vec<Obj> {
    members(store, enumeration, enumeration::OWNED_LITERAL, crate::ENUMERATION_LITERAL)
}

/// The classifiers of a package, its classes, interfaces, enumerations, data types, primitive types
/// (the package Types' built-in ones among them) and association classes, in its order: the names a
/// classifier's must differ from.
pub fn classifiers(store: &Store, package: Obj) -> Vec<Obj> {
    store
        .list(package, package::PACKAGED_ELEMENT)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_ref)
        .filter(|o| store.is_alive(*o) && store.class_of(*o).is_ok_and(crate::is_classifier))
        .collect()
}

/// What an element is, as a refusal names it: a class, an interface, an enumeration, a data type, a
/// primitive type, an association class, a package, a literal, an object (AR-962), a link (AR-964);
/// an association, a generalization and an association end, which may have no name, so a refusal
/// names them by it (AR-807).
pub(crate) fn what(store: &Store, o: Obj) -> &'static str {
    match store.class_of(o).ok() {
        Some(c) if c == CLASS => "class",
        Some(c) if c == ASSOCIATION_CLASS => "association class",
        Some(c) if c == crate::ASSOCIATION => "association",
        Some(c) if c == crate::GENERALIZATION => "generalization",
        Some(c) if c == INTERFACE => "interface",
        Some(c) if c == ENUMERATION => "enumeration",
        Some(c) if c == DATA_TYPE => "data type",
        Some(c) if c == PRIMITIVE_TYPE => "primitive type",
        Some(c) if c == PACKAGE => "package",
        Some(c) if c == crate::ENUMERATION_LITERAL => "literal",
        Some(c) if c == crate::GENERALIZATION_SET => "generalization set",
        Some(c) if c == crate::PROPERTY && store.get(o, crate::property::ASSOCIATION).ok().and_then(|v| v.as_ref()).is_some() => "association end",
        Some(c) if c == crate::PROPERTY => "attribute",
        Some(c) if c == crate::OPERATION => "operation",
        Some(c) if c == crate::CONSTRAINT => "constraint",
        Some(c) if c == crate::PROFILE => "profile",
        Some(c) if c == crate::STEREOTYPE => "stereotype",
        Some(c) if c == INSTANCE_SPECIFICATION && crate::objects::is_object(store, o) => "object",
        Some(c) if c == INSTANCE_SPECIFICATION && crate::links::is_link(store, o) => "link",
        _ => "element",
    }
}

/// The package an element (a class, or a nested package) sits in directly; a classifier nested in
/// another has none of its own (`nesting::home_package` gives its owner's).
pub fn package_of(store: &Store, class: Obj) -> Option<Obj> {
    store.container(class).ok().flatten().map(|(c, _)| c).filter(|c| store.class_of(*c).ok() == Some(PACKAGE))
}

/// A name an element of `class` (a package or a classifier) may have in `owner`: distinct, whatever
/// the case, from the names of the elements of its kind there ([`crate::names`]: a namespace tells
/// its members apart by kind, then by name, so a package and a class may share a name); a refusal
/// names what has it already. No owner, no clash.
pub(crate) fn check_name(store: &Store, owner: Option<Obj>, class: ClassId, name: &str, except: Option<Obj>) -> Result<(), CommandError> {
    if let Some(p) = archforge_core::skills::name_problem(name, MAX_NAME) {
        return Err(refuse("name", format!("the name {p}")).because(p.reason));
    }
    if let Some(s) = owner.and_then(|o| crate::names::clash(store, o, class, name, except)) {
        let existing = name_of(store, s);
        let message = format!("there is {} named {existing} already", a_what(store, s));
        return Err(refuse("name", message).because(Reason::NameTaken { kind: what(store, s), name: existing }));
    }
    Ok(())
}

pub(crate) fn set_name(store: &mut Store, obj: Obj, name: &str) -> Result<(), CommandError> {
    store.set(obj, named_element::NAME, Value::str(name)).map_err(fail)
}

/// The package under `key`, or none when it is empty: the model's top level.
/// The package `key` names, or the root package, made when there is none, when it names nothing.
fn parent_param(store: &mut Store, p: &Params, key: &str) -> Result<Option<Obj>, CommandError> {
    if text(p, key).is_empty() { ensure_root(store).map(Some) } else { id_of(store, p, key, PACKAGE, "a package").map(Some) }
}

fn model_root(ctx: &mut C<'_>, _p: &Params) -> R {
    let root = ensure_root(ctx.doc)?;
    Ok(json!({ "id": uuid_of(ctx.doc, root)? }))
}

/// Puts `pkg` into `parent`, or at the model's top level.
fn place_package(store: &mut Store, pkg: Obj, parent: Option<Obj>) -> Result<(), CommandError> {
    match parent {
        Some(parent) => store.push(parent, package::PACKAGED_ELEMENT, Value::Ref(pkg)).map_err(fail)?,
        None => store.push(model(store)?, archforge_core::model::MEMBER, Value::Ref(pkg)).map_err(fail)?,
    };
    Ok(())
}

/// `uml.package.add`: a package in its parent, or in the root package, its name free there.
fn package_add(ctx: &mut C<'_>, p: &Params) -> R {
    let parent = parent_param(ctx.doc, p, "parent")?;
    let name = text(p, "name");
    check_name(ctx.doc, holder_of(ctx.doc, parent), PACKAGE, name, None)?;
    let pkg = ctx.doc.create(PACKAGE).map_err(fail)?;
    set_name(ctx.doc, pkg, name)?;
    place_package(ctx.doc, pkg, parent)?;
    ctx.view.selection = vec![pkg];
    Ok(json!({ "id": uuid_of(ctx.doc, pkg)? }))
}

/// `uml.package.rename`: a package renamed, its UML structure diagrams still named like it
/// following; its UML use case diagrams keep their own names. The package Types keeps its name while
/// it holds built-in types, and a package becomes Types only as `members::types_problem` allows, its
/// refusal typed (AR-563).
fn package_rename(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let name = text(p, "name");
    if let Some(refused) = crate::members::types_problem(ctx.doc, pkg, name, package_of(ctx.doc, pkg), "name") {
        return Err(refused);
    }
    check_name(ctx.doc, holder_of(ctx.doc, package_of(ctx.doc, pkg)), PACKAGE, name, Some(pkg))?;
    let old = name_of(ctx.doc, pkg);
    set_name(ctx.doc, pkg, name)?;
    // Its UML structure diagrams still named like it follow the new name (AR-95: a package's own diagram).
    let follows: Vec<Obj> = ctx
        .doc
        .alive()
        .filter(|d| ctx.doc.class_of(*d).ok() == Some(archforge_diagram::DIAGRAM))
        .filter(|d| crate::defaults::is_structure(ctx.doc, *d))
        .filter(|d| ctx.doc.get(*d, archforge_diagram::diagram::ELEMENT).ok().and_then(|v| v.as_ref()) == Some(pkg))
        .filter(|d| {
            ctx.doc.get(*d, archforge_diagram::diagram::NAME).ok().and_then(|v| v.as_str().map(str::to_string)).as_deref() == Some(old.as_str())
        })
        .collect();
    let diagram_name: String = name.chars().take(archforge_diagram::rules::MAX_NAME).collect();
    for d in follows {
        ctx.doc.set(d, archforge_diagram::diagram::NAME, Value::str(&diagram_name)).map_err(fail)?;
    }
    Ok(json!({ "id": uuid_of(ctx.doc, pkg)? }))
}

/// The visibility the packageable element `o` holds, a package or a classifier: UML's
/// `PackageableElement::visibility`, which redefines a named element's and is read through its
/// own property, as the import resolver reads it (AR-607). None for an element without one.
pub fn packaged_visibility(store: &Store, o: Obj) -> Option<VisibilityKind> {
    match store.get(o, packageable_element::VISIBILITY) {
        Ok(Value::Enum(i)) => VisibilityKind::from_index(i),
        _ => None,
    }
}

/// Gives the packageable element `o` the visibility `to` (AR-607); the one it holds already is no
/// change, so the engine keeps no undo step for it.
pub(crate) fn set_packaged_visibility(store: &mut Store, o: Obj, to: VisibilityKind) -> Result<(), CommandError> {
    store.set(o, packageable_element::VISIBILITY, Value::Enum(to.index())).map_err(fail)
}

/// `uml.package.set`: the package under `package` changed on the revision its caller read (AR-607):
/// its visibility within its owner, public or private, left out kept. A change of nothing leaves
/// no undo step. The answer gives its id and its visibility.
fn package_set(ctx: &mut C<'_>, p: &Params) -> R {
    expected_revision(ctx, p)?;
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    if p.str("visibility").is_some() {
        let to = crate::package_relationships::visibility(p)?;
        set_packaged_visibility(ctx.doc, pkg, to)?;
    }
    Ok(json!({ "id": uuid_of(ctx.doc, pkg)?, "visibility": packaged_visibility(ctx.doc, pkg).map(VisibilityKind::literal) }))
}

/// Takes `obj` out of whatever holds it, so it can be put elsewhere.
fn detach(store: &mut Store, obj: Obj) -> Result<(), CommandError> {
    if let Some((owner, prop)) = store.container(obj).map_err(fail)? {
        store.remove_value(owner, prop, &Value::Ref(obj)).map_err(fail)?;
    }
    Ok(())
}

/// `uml.package.move`: a package into another, never into itself. Only its owner changes: every
/// appearance of it stays where it is under its id, with its notes' links, and none is added to its
/// new owner's diagram (Decision 26, AR-567). The root package stays where it is; the package Types
/// stays under the root while it holds built-in types, and a package named Types goes there only as
/// `members::types_problem` allows; each refusal typed (AR-563).
fn package_move(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    if Some(pkg) == root_package(ctx.doc) {
        return Err(refuse("package", "the model's root package holds the others and stays where it is").because(Reason::RootPackageStays));
    }
    let to = parent_param(ctx.doc, p, "to")?;
    if to.is_some_and(|t| is_within(ctx.doc, t, pkg)) {
        return Err(refuse("to", "a package cannot go into itself or a package it holds").because(Reason::PackageIntoItself));
    }
    if to == package_of(ctx.doc, pkg) {
        return Ok(json!({ "id": uuid_of(ctx.doc, pkg)? }));
    }
    if let Some(refused) = crate::members::types_problem(ctx.doc, pkg, &name_of(ctx.doc, pkg), to, "to") {
        return Err(refused);
    }
    check_name(ctx.doc, holder_of(ctx.doc, to), PACKAGE, &name_of(ctx.doc, pkg), Some(pkg))?;
    if let Some(to) = to {
        let uses = crate::profiles::moving_uses(ctx.doc, pkg, to);
        if !uses.is_empty() {
            return Err(crate::profiles::stranding(ctx.doc, "to", pkg, &uses));
        }
    }
    detach(ctx.doc, pkg)?;
    place_package(ctx.doc, pkg, to)?;
    ctx.view.selection = vec![pkg];
    Ok(json!({ "id": uuid_of(ctx.doc, pkg)? }))
}

/// The classifier under `key` (of `kind`, `what` naming it) moves into the package under
/// `package`, its name free among that package's classifiers and, in the package Types, none
/// of the built-in types'. A built-in type stays in Types; an association class without a name
/// clashes with none.
fn classifier_move(ctx: &mut C<'_>, p: &Params, kind: ClassId, key: &str, what: &str) -> R {
    let c = id_of(ctx.doc, p, key, kind, what)?;
    let to = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    if package_of(ctx.doc, c) == Some(to) {
        return Ok(json!({ "id": uuid_of(ctx.doc, c)? }));
    }
    if let Some(why) = crate::members::built_in_problem(ctx.doc, c, "moved") {
        return Err(refuse_for(key, why));
    }
    let name = name_of(ctx.doc, c);
    if let Some((why, reason)) = crate::members::reserved_problem(ctx.doc, to, &name) {
        return Err(refuse("package", format!("{}: {why}", uuid_of(ctx.doc, c)?)).because(reason));
    }
    if !(name.is_empty() && kind == ASSOCIATION_CLASS) {
        check_name(ctx.doc, Some(to), kind, &name, Some(c))?;
    }
    // A move that would take stereotype applications out of their profile's scope is refused
    // (AR-134).
    let uses = crate::profiles::moving_uses(ctx.doc, c, to);
    if !uses.is_empty() {
        return Err(crate::profiles::stranding(ctx.doc, "package", c, &uses));
    }
    detach(ctx.doc, c)?;
    ctx.doc.push(to, package::PACKAGED_ELEMENT, Value::Ref(c)).map_err(fail)?;
    crate::relations::follow_client(ctx.doc, c)?;
    ctx.view.selection = vec![c];
    Ok(json!({ "id": uuid_of(ctx.doc, c)? }))
}

/// A class, an interface, an enumeration, a data type or a primitive type (`kind`) named `name` in
/// the package under `package`; in the package Types, never a built-in type's name.
fn classifier_add(ctx: &mut C<'_>, p: &Params, kind: ClassId) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let name = text(p, "name");
    if let Some(why) = crate::members::reserved_problem(ctx.doc, pkg, name) {
        return Err(refuse_for("name", why));
    }
    check_name(ctx.doc, Some(pkg), kind, name, None)?;
    let c = ctx.doc.create(kind).map_err(fail)?;
    set_name(ctx.doc, c, name)?;
    ctx.doc.push(pkg, package::PACKAGED_ELEMENT, Value::Ref(c)).map_err(fail)?;
    ctx.view.selection = vec![c];
    Ok(json!({ "id": uuid_of(ctx.doc, c)? }))
}

/// The classifier under `key` renamed, its new name free among its package's classifiers and, in
/// the package Types, none of the built-in types'. A built-in type keeps its name. An association
/// class may go without a name, as an association may.
fn classifier_rename(ctx: &mut C<'_>, p: &Params, kind: ClassId, key: &str, what: &str) -> R {
    let c = id_of(ctx.doc, p, key, kind, what)?;
    if let Some(why) = crate::members::built_in_problem(ctx.doc, c, "renamed") {
        return Err(refuse_for(key, why));
    }
    let name = text(p, "name");
    if name.is_empty() && kind == ASSOCIATION_CLASS {
        set_name(ctx.doc, c, name)?;
        return Ok(json!({ "id": uuid_of(ctx.doc, c)? }));
    }
    if let Some(why) = package_of(ctx.doc, c).and_then(|pkg| crate::members::reserved_problem(ctx.doc, pkg, name)) {
        return Err(refuse_for("name", why));
    }
    // A nested classifier's name is told apart from its owner's other classifiers (AR-132).
    check_name(ctx.doc, crate::nesting::owner_of(ctx.doc, c), kind, name, Some(c))?;
    set_name(ctx.doc, c, name)?;
    Ok(json!({ "id": uuid_of(ctx.doc, c)? }))
}

/// `uml.class.move`: a class into another package.
fn class_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, CLASS, "class", "a class")
}

/// `uml.class.add`: a class in a package.
fn class_add(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_add(ctx, p, CLASS)
}

/// `uml.class.rename`: a class renamed.
fn class_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, CLASS, "class", "a class")
}

/// `uml.interface.move`: an interface into another package.
fn interface_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, INTERFACE, "interface", "an interface")
}

/// `uml.interface.add`: an interface in a package.
fn interface_add(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_add(ctx, p, INTERFACE)
}

/// `uml.interface.rename`: an interface renamed.
fn interface_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, INTERFACE, "interface", "an interface")
}

/// `uml.enumeration.move`: an enumeration into another package.
fn enumeration_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, ENUMERATION, "enumeration", "an enumeration")
}

/// `uml.enumeration.add`: an enumeration in a package, with no literals yet.
fn enumeration_add(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_add(ctx, p, ENUMERATION)
}

/// `uml.enumeration.rename`: an enumeration renamed; what it types keeps it.
fn enumeration_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, ENUMERATION, "enumeration", "an enumeration")
}

/// `uml.data-type.move`: a data type into another package; what it types keeps it.
fn data_type_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, DATA_TYPE, "data_type", "a data type")
}

/// `uml.data-type.add`: a data type in a package, with no attributes or operations yet.
fn data_type_add(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_add(ctx, p, DATA_TYPE)
}

/// `uml.data-type.rename`: a data type renamed; what it types keeps it.
fn data_type_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, DATA_TYPE, "data_type", "a data type")
}

/// `uml.primitive-type.move`: a primitive type of the model's own into another package; what it
/// types keeps it. A built-in type stays in Types.
fn primitive_type_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, PRIMITIVE_TYPE, "primitive_type", "a primitive type")
}

/// `uml.primitive-type.add`: a primitive type of the model's own in a package; it has no members.
fn primitive_type_add(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_add(ctx, p, PRIMITIVE_TYPE)
}

/// `uml.primitive-type.rename`: a primitive type of the model's own renamed; what it types keeps
/// it. A built-in type keeps its name.
fn primitive_type_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, PRIMITIVE_TYPE, "primitive_type", "a primitive type")
}

/// `uml.association-class.rename`: an association class renamed as the class it is, its name free
/// among its package's classifiers, or taken away.
fn association_class_rename(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_rename(ctx, p, ASSOCIATION_CLASS, "association_class", "an association class")
}

/// `uml.association-class.move`: an association class into another package; its ends stay at the
/// classes they join.
fn association_class_move(ctx: &mut C<'_>, p: &Params) -> R {
    classifier_move(ctx, p, ASSOCIATION_CLASS, "association_class", "an association class")
}

/// `uml.package.list`: every package with its parent, the names of its owners from the root down
/// as its card gives them (`path`, AR-562), its visibility, public or private (AR-607), its
/// description (AR-186) and how many classes,
/// interfaces, enumerations, data types, primitive types and association classes it holds, and
/// UML's findings about it, read at the revision the call runs on from the thread's one findings
/// source, which collects once for a state (400-10a2).
fn package_list(ctx: &mut C<'_>, _: &Params) -> R {
    let at = ctx.revision();
    let store = &*ctx.doc;
    let found = crate::findings::shared(store, at);
    let items: Vec<Json> = all_packages(store)
        .into_iter()
        .map(|pkg| {
            let parent = package_of(store, pkg).and_then(|p| uuid_of(store, p).ok());
            json!({
                "id": uuid_of(store, pkg).unwrap_or_default(), "name": name_of(store, pkg), "parent": parent,
                "path": crate::figures::owner_path(store, pkg),
                "visibility": packaged_visibility(store, pkg).map(VisibilityKind::literal),
                "description": crate::descriptions::description_of(store, pkg),
                "classes": classes(store, pkg).len(), "interfaces": interfaces(store, pkg).len(),
                "enumerations": enumerations(store, pkg).len(), "data_types": data_types(store, pkg).len(),
                "primitive_types": primitive_types(store, pkg).len(), "association_classes": association_classes(store, pkg).len(),
                "findings": store.uuid(pkg).map_or(Json::Array(Vec::new()), |u| crate::findings::about(&found, u)),
            })
        })
        .collect();
    Ok(json!({ "packages": items }))
}

/// `uml.class.list`: a package's classes, in its order.
fn class_list(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let store = &*ctx.doc;
    let items: Vec<Json> =
        classes(store, pkg).into_iter().map(|c| json!({ "id": uuid_of(store, c).unwrap_or_default(), "name": name_of(store, c) })).collect();
    Ok(json!({ "classes": items }))
}

/// `uml.interface.list`: a package's interfaces, in its order.
fn interface_list(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let store = &*ctx.doc;
    let items: Vec<Json> =
        interfaces(store, pkg).into_iter().map(|c| json!({ "id": uuid_of(store, c).unwrap_or_default(), "name": name_of(store, c) })).collect();
    Ok(json!({ "interfaces": items }))
}

/// `uml.enumeration.list`: a package's enumerations, in its order, each with its literals' names.
fn enumeration_list(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let store = &*ctx.doc;
    let items: Vec<Json> = enumerations(store, pkg)
        .into_iter()
        .map(|e| {
            let literals: Vec<String> = literals(store, e).into_iter().map(|l| name_of(store, l)).collect();
            json!({ "id": uuid_of(store, e).unwrap_or_default(), "name": name_of(store, e), "literals": literals })
        })
        .collect();
    Ok(json!({ "enumerations": items }))
}

/// `uml.data-type.list`: a package's data types, in its order, each with how many attributes and
/// operations it has; `uml.class.get` reads one with its members.
fn data_type_list(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let store = &*ctx.doc;
    let items: Vec<Json> = data_types(store, pkg)
        .into_iter()
        .map(|t| {
            json!({
                "id": uuid_of(store, t).unwrap_or_default(), "name": name_of(store, t),
                "attributes": crate::members::attributes(store, t).len(), "operations": crate::members::operations(store, t).len(),
            })
        })
        .collect();
    Ok(json!({ "data_types": items }))
}

/// `uml.primitive-type.list`: a package's primitive types, in its order, each saying whether it is
/// a built-in type (the package Types holds those).
fn primitive_type_list(ctx: &mut C<'_>, p: &Params) -> R {
    let pkg = id_of(ctx.doc, p, "package", PACKAGE, "a package")?;
    let store = &*ctx.doc;
    let items: Vec<Json> = primitive_types(store, pkg)
        .into_iter()
        .map(|t| json!({ "id": uuid_of(store, t).unwrap_or_default(), "name": name_of(store, t), "built_in": crate::members::is_built_in(store, t) }))
        .collect();
    Ok(json!({ "primitive_types": items }))
}

/// What a nested package hands up to its parent when it is removed: everything it holds.
fn held(store: &Store, pkg: Obj) -> Vec<Obj> {
    store.list(pkg, package::PACKAGED_ELEMENT).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|o| store.is_alive(*o)).collect()
}

/// The relationships of one of `kinds`, or of a kind specializing one, that refer to any of
/// `packages` through a stored reference, each once, in the order the packages are given (AR-698):
/// a dependency or a usage whose client or supplier one of them is, say, or a package import that
/// names one of them as its imported package or as its importing namespace (AR-592), or a package
/// merge that names one of them as its merged or its receiving package (AR-611). Of what a package
/// holds only its imports and merges are among them: the package refers to the rest through a
/// composite property, and nothing the rest stores refers back to the package. Removing packages
/// takes these along (AR-698, AR-592, AR-611).
pub(crate) fn incident_to_packages(store: &Store, packages: &[Obj], kinds: &[ClassId]) -> Vec<Obj> {
    let of_kind = |c: ClassId| kinds.iter().any(|k| store.universe().conforms(c, archforge_mof::TypeRef::Class(*k)));
    let (mut out, mut seen) = (Vec::new(), std::collections::BTreeSet::new());
    for (r, _) in packages.iter().flat_map(|p| store.referrers(*p)) {
        if store.is_alive(r) && store.class_of(r).is_ok_and(of_kind) && seen.insert(r) {
            out.push(r);
        }
    }
    out
}

/// The relationships at the packages that go when `objs` are removed (`incident_to_packages`):
/// each dependency whose client or supplier is such a package (AR-698), each package import such a
/// package holds or imports (AR-592), and each package merge such a package holds or is merged by
/// (AR-611), never retargeted. Such a package is one among `objs`, or one that something among them
/// other than a nested package takes along, a package with no parent say; a nested package hands
/// up the packages it holds, and they keep their imports and merges. Such
/// a package is one of any kind specializing Package, a profile among them, as a loaded document
/// may import one or depend on it. Each once, those at a package named first. Worked out on the
/// model as it is, so the checks before anything goes know them: the stereotype applications on
/// them go with them and strand no use.
pub fn at_packages_going(store: &Store, objs: &[Obj]) -> Vec<Obj> {
    let package = |o: Obj| store.is_alive(o) && store.class_of(o).ok() == Some(PACKAGE);
    // A nested package hands what it holds up; anything else takes it along.
    let taken: std::collections::BTreeSet<Obj> = objs
        .iter()
        .copied()
        .filter(|o| store.is_alive(*o) && !(package(*o) && package_of(store, *o).is_some()))
        .flat_map(|o| archforge_diagram::within(store, o).unwrap_or_default())
        .collect();
    // The ends looked at are every kind of package, a profile among them.
    let any_package =
        |o: Obj| store.is_alive(o) && store.class_of(o).is_ok_and(|c| store.universe().conforms(c, archforge_mof::TypeRef::Class(PACKAGE)));
    let packages: Vec<Obj> = objs.iter().chain(&taken).copied().filter(|o| any_package(*o)).collect();
    incident_to_packages(store, &packages, &[crate::DEPENDENCY, crate::PACKAGE_IMPORT, crate::PACKAGE_MERGE])
}

/// What goes along when `objs` are removed, beside what they hold, worked out on the model as it is
/// so the profile checks before anything goes know it: the dependencies and imports at the
/// packages that go ([`at_packages_going`], AR-698, AR-592) and the relationships that go with the classifiers that go, those
/// a package with no parent holds among them, wherever such a relationship is kept ([`going_with`],
/// AR-806). The stereotype applications on any of it go with it and strand no use.
pub fn going_along(store: &Store, objs: &[Obj]) -> Vec<Obj> {
    let (classes, _) = going_for_constraints(store, objs);
    let classes: Vec<Obj> = classes.into_iter().collect();
    at_packages_going(store, objs).into_iter().chain(going_with(store, &classes)).collect()
}

/// The relationships of every kind (`is_relationship_kind`) that [`remove_elements`] takes along
/// when `objs` are removed, beside those among `objs`, each once, worked out on the model as it is:
/// what it counts among the relationships that went (AR-675), and what the delete dialog says goes
/// with an element (AR-843). They are those inside what goes, as each element goes with what it
/// holds, but a nested package goes alone, as it hands what it holds up; those inside what goes
/// along ([`going_along`]): the dependencies and imports at the packages that go and the
/// relationships of the classifiers that go; the applications, wherever they are, of the profiles that go, named or
/// inside a package with no parent that goes; and the extensions of the stereotypes named.
pub fn relationships_going(store: &Store, objs: &[Obj]) -> Vec<Obj> {
    let alive: Vec<Obj> = objs.iter().copied().filter(|o| store.is_alive(*o)).collect();
    let class = |o: Obj| store.class_of(o).ok();
    let within = |o: Obj| archforge_diagram::within(store, o).unwrap_or_default();
    let mut going: Vec<Obj> = Vec::new();
    for o in alive.iter().copied() {
        // A nested package goes alone: what it holds, and what that holds, is handed up.
        let held = if class(o) == Some(PACKAGE) && package_of(store, o).is_some() { held(store, o) } else { Vec::new() };
        going.extend(within(o).into_iter().filter(|x| !held.iter().any(|h| h == x || store.contains(*h, *x))));
    }
    going.extend(going_along(store, objs).into_iter().flat_map(within));
    // A profile's applications go before it, from every package applying it (AR-134).
    let profiles = alive.iter().copied().flat_map(|o| match class(o) {
        Some(c) if c == crate::PROFILE => vec![o],
        Some(c) if c == PACKAGE && package_of(store, o).is_none() => crate::profiles::profiles_within(store, o),
        _ => Vec::new(),
    });
    for profile in profiles {
        let applying = crate::profiles::applying(store, profile);
        going.extend(applying.into_iter().flat_map(|p| crate::profiles::applied(store, p)).filter(|(_, x)| *x == profile).map(|(a, _)| a));
    }
    // A stereotype's extensions, kept in its profile, go before it (AR-134).
    let stereotypes = alive.iter().copied().filter(|o| class(*o) == Some(crate::STEREOTYPE));
    going.extend(stereotypes.flat_map(|s| crate::profiles::extensions(store, s)).map(|e| e.extension));
    let mut seen: std::collections::BTreeSet<Obj> = objs.iter().copied().collect();
    going.into_iter().filter(|r| class(*r).is_some_and(|c| is_relationship_kind(store, c)) && seen.insert(*r)).collect()
}

/// Every classifier inside a package, at any depth, those nested in its classifiers among them
/// (AR-132), each package's before those of the packages it holds. A seen-set ends the walk in a loop
/// of packages, which only a damaged store holds (AR-750).
pub(crate) fn classifiers_within(store: &Store, pkg: Obj) -> Vec<Obj> {
    let (mut out, mut stack, mut seen) = (Vec::new(), vec![pkg], std::collections::BTreeSet::new());
    while let Some(p) = stack.pop() {
        if !seen.insert(p) {
            continue;
        }
        for c in classifiers(store, p) {
            out.push(c);
            out.extend(crate::nesting::nested_within(store, c));
        }
        stack.extend(subpackages(store, p).into_iter().rev());
    }
    out
}

/// The package what `pkg` holds ends up in once `going` has gone: the first above it that stays,
/// since each package above that goes too hands it on. None when the topmost package above goes,
/// which takes everything below it along; a loop of packages, which only a damaged store holds,
/// ends the walk with none too.
fn home_of_held(store: &Store, pkg: Obj, going: &std::collections::BTreeSet<Obj>) -> Option<Obj> {
    let mut seen = std::collections::BTreeSet::from([pkg]);
    let mut at = package_of(store, pkg)?;
    while going.contains(&at) {
        if !seen.insert(at) {
            return None;
        }
        at = package_of(store, at)?;
    }
    Some(at)
}

/// What packages removed together hand up, checked package by package against the model as it is
/// once everything has gone (AR-1000).
struct HandUp {
    /// Every element that goes, named or along with one named: it takes no name.
    going: std::collections::BTreeSet<Obj>,
    /// The package that is Types ([`crate::members::types_package`]) once they have gone: the one
    /// there is, or the one handed up to the root.
    types: Option<Obj>,
    /// What the packages checked so far hand up: by the package it ends up in and its name's key
    /// ([`archforge_mof::name_key`]), each element with its kind.
    handed: std::collections::BTreeMap<(Obj, String), Vec<(archforge_mof::NameKind, Obj)>>,
}

impl HandUp {
    /// The removal of `objs`, which takes `doomed` whole ([`whole`]) and, with the relationships
    /// `with` of the classifiers `classes` it takes apart, the generalization sets that lose their
    /// last member (AR-129), as [`remove_elements`] works them out.
    fn new(store: &Store, objs: &[Obj], doomed: &std::collections::BTreeSet<Obj>, with: Vec<Obj>, classes: &[Obj]) -> HandUp {
        let top = |o: &Obj| store.class_of(*o).ok() == Some(PACKAGE) && package_of(store, *o).is_none();
        let mut each = apart(store, &objs.iter().copied().filter(top).collect::<Vec<Obj>>(), with, classes);
        each.extend(objs);
        let emptied = crate::generalization_sets::emptied_by(store, &each);
        let going: std::collections::BTreeSet<Obj> = doomed.iter().chain(objs).copied().chain(emptied).collect();
        let root = root_package(store);
        let becomes = || {
            let to_root = objs.iter().copied().filter(|o| store.class_of(*o).ok() == Some(PACKAGE) && home_of_held(store, *o, &going) == root);
            let mut packages = to_root.flat_map(|o| subpackages(store, o)).filter(|p| !going.contains(p));
            packages.find(|p| name_of(store, *p) == crate::members::TYPES)
        };
        let types = crate::members::types_package(store).filter(|t| !going.contains(t)).or_else(|| root.and_then(|_| becomes()));
        HandUp { going, types, handed: std::collections::BTreeMap::new() }
    }

    /// Why what `pkg` holds cannot move up, when a name would clash where it ends up
    /// ([`home_of_held`]) with one of its kind ([`crate::names`]), held there already or handed up
    /// to it by a package checked before this one; when a built-in type's name would land in the
    /// package Types; or when a package handed up would become a second Types or a Types holding
    /// such a name. A clash is typed, naming the element that has the name, as is a package handed
    /// up that would break the package Types' rules (AR-563).
    fn problem(&mut self, store: &Store, pkg: Obj) -> Result<(), CommandError> {
        let Some(home) = home_of_held(store, pkg, &self.going) else { return Ok(()) };
        let up = |why: String, reason: Reason| refuse("ids", format!("its contents cannot move up: {why}")).because(reason);
        for o in held(store, pkg).into_iter().filter(|o| !self.going.contains(o)) {
            let n = name_of(store, o);
            let Ok(class) = store.class_of(o) else { continue };
            // The package Types keeps the built-in types' names, and one package is Types.
            if crate::is_classifier(class)
                && let Some((why, reason)) = crate::members::reserved_in(self.types, home, &n)
            {
                return Err(up(why, reason));
            }
            if class == PACKAGE
                && let Some(refused) = crate::members::types_problem_without(store, &self.going, o, &n, Some(home), "ids")
            {
                return Err(CommandError { message: format!("its contents cannot move up: {}", refused.message), ..refused });
            }
            let taken = |s: Obj, why: String| up(why, Reason::NameTaken { kind: what(store, s), name: name_of(store, s) });
            if let Some(s) = crate::names::clash(store, home, class, &n, None).filter(|s| !self.going.contains(s)) {
                return Err(taken(s, format!("{} has {} named {} already", name_of(store, home), a_what(store, s), name_of(store, s))));
            }
            let Some(kind) = crate::names::kind(class).filter(|_| !n.is_empty()) else { continue };
            let alike = self.handed.entry((home, archforge_mof::name_key(&n))).or_default();
            if let Some((_, s)) = alike.iter().find(|(k, _)| *k == kind) {
                let both = format!("{} named {} and {} named {n}", a_what(store, *s), name_of(store, *s), a_what(store, o));
                return Err(taken(*s, format!("{} would take {both} at once", name_of(store, home))));
            }
            alike.push((kind, o));
        }
        Ok(())
    }
}

/// The package that takes the diagrams a nested package of `parent` hands up as `objs` go: the first
/// above all of `objs` among its ancestors, `parent` when it stays, never one that only stays as one
/// that goes hands it up (owner decision, 2026-11-18). None when the topmost package above goes: it
/// takes everything below it along (AR-673). A profile holding a package, which only a project read
/// from its rows makes, is that package's parent on the walk: one that stays is passed for the package
/// holding it, and none takes the diagrams when the profile goes, or the package it holds goes, either
/// taking everything below along; a profile never takes them itself (AR-745). In a loop of packages,
/// which only a damaged store holds, the walk goes round once more if need be, for the first that
/// stays after the last that goes.
fn receiver(store: &Store, objs: &[Obj], parent: Obj) -> Option<Obj> {
    let (mut at, mut taker, mut seen, mut again) = (parent, None, std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    let holder = |o: Obj| {
        let up = store.container(o).ok().flatten().map(|(c, _)| c);
        up.filter(|c| store.class_of(*c).is_ok_and(|class| class == PACKAGE || class == crate::PROFILE))
    };
    // The seen-sets bound the walk: one round of a loop, and a second while the last met goes.
    while seen.insert(at) || (taker.is_none() && again.insert(at)) {
        // Below a profile the walk has a taker unless the package the profile holds goes.
        if store.class_of(at).ok() == Some(crate::PROFILE) && (objs.contains(&at) || taker.is_none()) {
            return None;
        }
        if objs.contains(&at) {
            taker = None;
        } else if taker.is_none() {
            taker = Some(at);
        }
        match holder(at) {
            Some(up) => at = up,
            None => return taker,
        }
    }
    taker
}

/// The diagrams the removal of `objs` will hand up, worked out before it runs, as
/// [`remove_elements`] moves them and counts them in `moved_diagrams` (AR-677): each nested package
/// among `objs` hands its diagrams to its `receiver`, and none when the topmost package above goes,
/// taking everything below along. Each package that takes any once, in the order the first package
/// handing it some is named, with how many it takes.
pub fn diagrams_handed_up(store: &Store, objs: &[Obj]) -> Vec<(Obj, usize)> {
    let mut out: Vec<(Obj, usize)> = Vec::new();
    for o in objs.iter().copied().filter(|o| store.is_alive(*o) && store.class_of(*o).ok() == Some(PACKAGE)) {
        let diagrams = archforge_diagram::views_of(store, o).0.len();
        let Some(to) = package_of(store, o).and_then(|parent| receiver(store, objs, parent)).filter(|_| diagrams > 0) else { continue };
        match out.iter_mut().find(|(taker, _)| *taker == to) {
            Some((_, n)) => *n += diagrams,
            None => out.push((to, diagrams)),
        }
    }
    out
}

/// Why `o` is not removed yet, as "{id} cannot be removed yet", typed with its name, or its id
/// when it has none ([`Reason::ElementNotRemovable`]): an association's end, an element of a kind
/// UML does not remove yet, or a classifier template parameter that is no template's parameter.
fn not_removable(store: &Store, o: Obj) -> CommandError {
    match uuid_of(store, o) {
        Ok(id) => refuse("ids", format!("{id} cannot be removed yet"))
            .because(Reason::ElementNotRemovable { name: crate::applications::name_or_id(store, o) }),
        Err(e) => e,
    }
}

/// The elements of `objs` that no other of them takes along, in their order: an element goes with
/// any of them that holds it, at any depth, unless that one is a package with a parent, which hands
/// what it holds up (AR-948). A loop of holders ends the walk up.
fn outermost(store: &Store, objs: &[Obj]) -> Vec<Obj> {
    let named: std::collections::BTreeSet<Obj> = objs.iter().copied().collect();
    let takes_along = |o: Obj| store.class_of(o).ok() != Some(PACKAGE) || package_of(store, o).is_none();
    let mut above = Above::new(|h| named.contains(&h) && takes_along(h));
    objs.iter().copied().filter(|o| above.first(store, *o).is_none()).collect()
}

/// The first holder above an element, at any depth, that `stops` says to stop at, each holder
/// walked once however many elements are asked: what a walk finds it keeps for every element it
/// passed (AR-948). A loop of holders ends the walk, finding none.
struct Above<F> {
    stops: F,
    found: std::collections::BTreeMap<Obj, Option<Obj>>,
}

impl<F: Fn(Obj) -> bool> Above<F> {
    fn new(stops: F) -> Self {
        Self { stops, found: std::collections::BTreeMap::new() }
    }

    fn first(&mut self, store: &Store, o: Obj) -> Option<Obj> {
        let (mut passed, mut seen, mut at) = (Vec::new(), std::collections::BTreeSet::new(), o);
        let found = loop {
            if let Some(found) = self.found.get(&at) {
                break *found;
            }
            if !seen.insert(at) {
                break None;
            }
            passed.push(at);
            match store.container(at).ok().flatten() {
                None => break None,
                Some((holder, _)) if (self.stops)(holder) => break Some(holder),
                Some((holder, _)) => at = holder,
            }
        };
        for p in passed {
            self.found.insert(p, found);
        }
        found
    }
}

/// The earliest place in `first` of `o` or any holder above it, at any depth: when a removal takes
/// it along. Kept in `known` for every element walked, none included, so many values naming one
/// object, or objects deep in one package, walk its holders once (AR-948). A loop of holders ends
/// the walk.
fn earliest(
    store: &Store,
    o: Obj,
    first: &std::collections::BTreeMap<Obj, usize>,
    known: &mut std::collections::BTreeMap<Obj, Option<usize>>,
) -> Option<usize> {
    let (mut passed, mut seen, mut at) = (Vec::new(), std::collections::BTreeSet::new(), Some(o));
    let mut above = None;
    while let Some(x) = at {
        if let Some(k) = known.get(&x) {
            above = *k;
            break;
        }
        if !seen.insert(x) {
            break;
        }
        passed.push(x);
        at = store.container(x).ok().flatten().map(|(holder, _)| holder);
    }
    for x in passed.into_iter().rev() {
        above = match (first.get(&x).copied(), above) {
            (Some(i), Some(j)) => Some(i.min(j)),
            (i, j) => i.or(j),
        };
        known.insert(x, above);
    }
    known.get(&o).copied().flatten()
}

/// The relationships of `with` that no element of `objs` takes along whole, as [`outermost`] says
/// of `objs`, never one of `with` itself, which goes in its turn: one an element of `objs` holds
/// goes with it, never before it, so an object it holds never names an end
/// that has gone, unless it relates a classifier of `classes` that element does not hold, which goes
/// in the same removal, perhaps first: that one goes before what it relates, as any does. Each
/// element is asked only of the relationships it holds itself. The
/// removal takes apart, before what they relate, only those no package with no parent named takes
/// along whole.
fn apart(store: &Store, objs: &[Obj], with: Vec<Obj>, classes: &[Obj]) -> Vec<Obj> {
    let named: std::collections::BTreeSet<Obj> = objs.iter().copied().collect();
    let takes_along = |o: Obj| store.class_of(o).ok() != Some(PACKAGE) || package_of(store, o).is_none();
    let mut above = Above::new(|h| named.contains(&h) && takes_along(h));
    let mut holder_of = |o: Obj| above.first(store, o);
    // Each relationship taken along whole, by the element that holds it; then one walk from the
    // classifiers that go, as `going_with` walks, each once, under the element that holds it: a
    // relationship a classifier held elsewhere relates crosses, and goes before what it relates.
    // An association class that crosses goes early with what it nests, so the relationships held
    // whole that relate those cross too, each association class spread once.
    let held: std::collections::BTreeMap<Obj, Obj> = with.iter().copied().filter_map(|r| Some((r, holder_of(r)?))).collect();
    let mut crossing = std::collections::BTreeSet::new();
    if !held.is_empty() {
        let related = |c: Obj| crate::relations::relationships_of(store, c).into_iter().chain(crate::templates::bindings_to(store, c));
        let mut queue: Vec<Obj> = classes.to_vec();
        let mut seen: std::collections::BTreeSet<Obj> = queue.iter().copied().collect();
        while let Some(c) = queue.pop() {
            let tag = if named.contains(&c) { Some(c) } else { holder_of(c) };
            for n in crate::nesting::nested(store, c) {
                if seen.insert(n) {
                    queue.push(n);
                }
            }
            for r in related(c) {
                if held.get(&r).is_some_and(|h| tag != Some(*h)) {
                    crossing.insert(r);
                }
                if store.class_of(r).ok() == Some(ASSOCIATION_CLASS) && seen.insert(r) {
                    queue.push(r);
                }
            }
        }
        let mut early: Vec<Obj> = crossing.iter().copied().filter(|r| store.class_of(*r).ok() == Some(ASSOCIATION_CLASS)).collect();
        let mut spread = std::collections::BTreeSet::new();
        while let Some(c) = early.pop() {
            if !spread.insert(c) {
                continue;
            }
            early.extend(crate::nesting::nested(store, c));
            for r in related(c) {
                if held.contains_key(&r) && crossing.insert(r) && store.class_of(r).ok() == Some(ASSOCIATION_CLASS) {
                    early.push(r);
                }
            }
        }
    }
    with.into_iter().filter(|r| !held.contains_key(r) || crossing.contains(r)).collect()
}

/// Removes UML elements (packages, classes, interfaces, enumerations, data types, attributes,
/// operations, literals, primitive types, associations, generalizations, dependencies, interface
/// realizations, association classes, constraints, generalization sets, template parameters,
/// profiles, stereotypes, template bindings, package imports and objects), each with what it holds (an enumeration its literals, a
/// data type or an association class its attributes and operations, an association its ends, an
/// object its slots) and the
/// diagrams, nodes and lines that show them (`element.remove`, through [`crate::UmlNotation`]). A
/// nested package hands what it holds up to its parent first, and its diagrams up (owner decision); a
/// top-level package takes them along. Either takes its default-diagram binding along, with no
/// replacement, and a top-level one the bindings of what it holds; a parent's stays (AR-577). A
/// nested package's diagrams go to the first package above all its ancestors that go (`receiver`),
/// its contents to its parent; one that would hand a structure diagram up to a package with no
/// sound default, unless a package with no parent that goes takes it along, is refused typed as
/// [`Reason::ParentDefaultUnsound`], before anything moves (AR-673). An
/// element that would take along a diagram another element's binding names, unsoundly, is refused
/// typed as [`Reason::DefaultDiagramOf`], unless that element goes too; the bindings of all that
/// goes go before any diagram, in whatever order the elements are named (AR-578). A classifier takes the relationships that touch it along,
/// and an association class among them takes its own ([`going_with`]); a package that goes, named or
/// taken along, takes the dependencies whose client or supplier it is, with their stereotype
/// applications, never moving such an end onto another element, while a nested package hands up
/// those it holds whose ends both stay (AR-698, `incident_to_packages`); such a package takes its
/// own imports and the imports of it along too, never retargeting one, while a package handed up
/// keeps its imports and an import removed alone leaves both its packages (AR-592), and so are its
/// merges and the merges of it (AR-611); a member's type that goes is
/// dropped from what had it, and so is a default that is a literal that goes (AR-126), as the
/// property's own type would be. An element a constraint names leaves the constraint's elements, and
/// a constraint left naming none goes too, in the same step (AR-133,
/// [`crate::constraints::dropped_by`]). A generalization set goes alone, keeping its generalizations;
/// a generalization leaves its sets, and a set left with no member goes too, in the same step
/// (AR-129, [`crate::generalization_sets::emptied_by`]). A template binding goes with its
/// substitutions, and with its bound element or its template; a classifier a binding that stays
/// uses as an argument, its own or a parameter's default, is refused, naming the binding (AR-131,
/// AR-1012, [`crate::bindings::argument_removal_problem`]). A classifier of an object that stays, and a
/// property an object's or a literal's slot holds a value of, stay, refused naming the objects, or
/// else the literals, once every element named passes its own checks, while an empty slot goes
/// before its property, in the same step (AR-948, [`crate::objects::removal_refusal`]); so does a
/// generalization, named or going with a classifier, through which alone an instance that stays
/// inherits a feature its slot holds a value of, while an empty such slot goes in the same step
/// (AR-940, `objects::inheritance_refusal`); an object
/// named in the same removal goes with them, its slots before the property, while a literal an
/// object's value names stays while that object does ([`crate::objects::named_refusal`]); a
/// stereotype application's instance is not removed on its own (AR-962). An object that goes takes
/// every value naming it along, wherever it sits, and a slot that leaves without a value goes too,
/// as a feature without a value has no slot (AR-955, [`crate::objects::slots_losing_values`]). A link goes
/// with its slots and their values, and an object that goes takes the links at it along, before it,
/// while an association, or an end, a link that stays has stays, refused naming the links (AR-964).
/// An element named with one that takes it along, as a class with the package with no parent holding
/// it, goes with that one and is checked as part of it, never on its own (AR-948). An element UML
/// does not remove yet is refused typed, as [`Reason::ElementNotRemovable`] (AR-530). It counts what went and what was handed up
/// ([`archforge_diagram::Removed`], AR-675): the elements and diagrams handed up that are still in
/// the model at the end, each once, so not those that went with a package removed in the same call;
/// the bindings that went; every relationship that went, of whatever kind (`is_relationship_kind`);
/// and how many objects went in all, a default that went with its literal among them.
pub fn remove_elements(store: &mut Store, objs: &[Obj]) -> Result<archforge_diagram::Removed, CommandError> {
    let kept = outermost(store, objs);
    let objs = kept.as_slice();
    // Every id is checked before anything goes, so a refusal leaves the store as it was.
    // Where each nested package's diagrams go, worked out on the model as it is before anything moves.
    let mut receivers = std::collections::BTreeMap::new();
    let removable = [
        PACKAGE,
        CLASS,
        INTERFACE,
        ENUMERATION,
        DATA_TYPE,
        crate::PROPERTY,
        crate::OPERATION,
        crate::ENUMERATION_LITERAL,
        crate::PRIMITIVE_TYPE,
        crate::ASSOCIATION,
        crate::GENERALIZATION,
        crate::DEPENDENCY,
        crate::INTERFACE_REALIZATION,
        ASSOCIATION_CLASS,
        crate::CONSTRAINT,
        crate::GENERALIZATION_SET,
        crate::CLASSIFIER_TEMPLATE_PARAMETER,
        crate::PROFILE,
        crate::STEREOTYPE,
        crate::TEMPLATE_BINDING,
        crate::PACKAGE_IMPORT,
        crate::PACKAGE_MERGE,
        INSTANCE_SPECIFICATION,
    ];
    // The dependencies and imports at the packages that go go too (AR-698, AR-592), as do the relationships of the
    // classifiers that go (AR-806) and everything named here (AR-805), so the uses on any of it
    // strand nothing: what goes along ([`going_along`]), its parts kept for what follows.
    let incident = at_packages_going(store, objs);
    let (gone_classes, gone_generalizations) = going_for_constraints(store, objs);
    let classes: Vec<Obj> = gone_classes.iter().copied().collect();
    let with = going_with(store, &classes);
    // A binding that stays keeps the template parameters it needs: one it substitutes, or a
    // template's last while it names the signature (AR-130). A template going too takes its
    // parameters and the bindings to it along, so its own are not asked.
    let params = removed_parameters(store, objs);
    if let Some(refused) = crate::templates::removals_problem(store, &params, |b| goes_by(store, objs, &with, b)) {
        return Err(refused);
    }
    // Every classifier that goes, an association class taken along by one of its ends and what it
    // nests among them, for what a template or a binding asks of a classifier (AR-1007).
    let taken = with.iter().copied().filter(|r| store.class_of(*r).ok() == Some(ASSOCIATION_CLASS));
    let taken = taken.flat_map(|r| std::iter::once(r).chain(crate::nesting::nested_within(store, r)));
    let gone_classifiers: std::collections::BTreeSet<Obj> = gone_classes.iter().copied().chain(taken).collect();
    let named: Vec<Obj> = incident.iter().chain(&with).chain(objs).copied().collect();
    let nested = |o: Obj| store.class_of(o).ok() == Some(PACKAGE) && package_of(store, o).is_some();
    // Everything the removal takes whole, which strands nothing by going together.
    let Whole { roots, links, all: mut doomed } = whole(store, objs, with.clone(), &classes);
    let mut hand_up = HandUp::new(store, objs, &doomed, with.clone(), &classes);
    for o in objs.iter().filter(|o| store.is_alive(**o)) {
        // A template parameter's classifier is its parameter's: the parameter is what goes (AR-130).
        if let Some(why) = crate::templates::parameter_element_why(store, *o) {
            return Err(refuse_for("ids", why));
        }
        let class = store.class_of(*o).map_err(fail)?;
        // An association's end goes with its association.
        let end = class == crate::PROPERTY && store.get(*o, crate::property::ASSOCIATION).ok().and_then(|v| v.as_ref()).is_some();
        if end && crate::nary::association_of_end(store, *o).is_some() {
            return Err(refuse_unseen(
                "ids",
                format!("{} is an end of an n-ary association; remove it with uml.association.remove-end", uuid_of(store, *o)?),
            ));
        }
        // A profile, a stereotype or a property in use, a package whose applications its contents
        // need, and UML's own metaclasses stay, the uses named (AR-134).
        if let Some(refused) = crate::profiles::removal_problem_with(store, *o, &named) {
            return Err(refused);
        }
        // Of the InstanceSpecifications only an object or a link goes on its own, never a
        // stereotype application, which goes with its element (AR-962, AR-964).
        let no_object = class == INSTANCE_SPECIFICATION && !crate::objects::is_object(store, *o) && !crate::links::is_link(store, *o);
        if !removable.contains(&class) || end || no_object {
            return Err(not_removable(store, *o));
        }
        if Some(*o) == root_package(store) {
            return Err(refuse("ids", "the model's root package holds the whole model and stays").because(Reason::RootPackageKept));
        }
        // A built-in type, and a package holding one, stay.
        if let Some(why) = crate::members::removal_problem(store, *o) {
            return Err(refuse_for("ids", why));
        }
        // Only a classifier's template parameter is removed (AR-130).
        if class == crate::CLASSIFIER_TEMPLATE_PARAMETER && !crate::templates::is_parameter(store, *o) {
            return Err(not_removable(store, *o));
        }
        if class == PACKAGE
            && let Some(parent) = package_of(store, *o)
        {
            hand_up.problem(store, *o)?;
            // Its diagrams land in the first package above all that go, which needs a sound default.
            if let Some(to) = receiver(store, objs, parent) {
                if let Some(refused) = crate::defaults::handoff_problem(store, *o, to) {
                    return Err(refused);
                }
                receivers.insert(*o, to);
            }
        }
    }
    doomed.extend(crate::data_values::taken_along(store, &doomed));
    let mut empty = std::collections::BTreeSet::new();
    for r in &roots {
        empty.extend(crate::objects::removal_refusal(store, "ids", *r, &doomed)?);
    }
    empty.extend(crate::objects::inheritance_refusal(store, "ids", &gone_generalizations, &doomed)?);
    // A surviving template parameter's default, or a binding's argument, that would no longer
    // specialize its constraint once what goes has gone is refused before anything goes (AR-130).
    if let Some(why) = crate::templates::constraint_problem(store, &gone_classifiers, &gone_generalizations, objs) {
        return Err(refuse_for("ids", why));
    }
    // A classifier a binding that stays uses as an argument stays too (AR-131): the binding would
    // be left naming nothing for its parameter.
    // A dependency whose client or supplier is a package that goes goes with it in the same step,
    // never moved onto another end (AR-698): a package named, or one a package with no parent takes
    // along; so do the imports such a package holds or imports (AR-592). A nested package's own
    // dependencies whose ends both stay are handed up with the rest.
    // Each goes as a root does, its diagrams among what the bindings are checked against. A diagram
    // that goes stays while the binding of an element that stays names it, and so does what it is
    // of.
    doomed.extend(incident.iter().flat_map(|d| archforge_diagram::within(store, *d).unwrap_or_default()));
    let plan: std::collections::BTreeSet<Obj> = doomed.iter().copied().chain(objs.iter().copied().filter(|o| nested(*o))).collect();
    if let Some(refused) = archforge_diagram::defaults::views_removal_problem(store, doomed.iter().copied(), "ids", |b| plan.contains(&b)) {
        return Err(refused);
    }
    let going: Vec<Obj> = with.into_iter().chain(objs.iter().copied()).collect();
    let used: Vec<Obj> = gone_classifiers.into_iter().collect();
    if let Some(why) = crate::bindings::argument_removal_problem(store, &used, &going) {
        return Err(refuse_for("ids", why));
    }
    // A literal a stereotype's value names stays while the element carrying that value stays
    // (AR-135): the value would go with it unseen.
    let going: Vec<Obj> =
        gone_classes.iter().chain(&gone_generalizations).copied().chain(going_with(store, &classes)).chain(incident.iter().copied()).collect();
    if let Some(refused) = crate::applications::literal_refusal(store, "ids", |o| goes_by(store, objs, &going, o)) {
        return Err(refused);
    }
    if let Some(refused) = crate::objects::named_refusal(store, &doomed) {
        return Err(refused);
    }
    // The dependencies and imports at a package that goes are named first among what goes, so they
    // go before their ends, those named in the call too, with their constraints and stereotype
    // applications (AR-698, AR-592); a classifier's nested classifiers go with it (AR-132), named among what goes so
    // their relationships, constraints and sets are worked out as theirs.
    let first: std::collections::BTreeSet<Obj> = incident.iter().copied().collect();
    let mut objs: Vec<Obj> = incident.into_iter().chain(objs.iter().copied().filter(|o| !first.contains(o))).collect();
    let nested: Vec<Obj> = objs
        .iter()
        .filter(|o| store.is_alive(**o) && store.class_of(**o).is_ok_and(crate::is_classifier))
        .flat_map(|o| crate::nesting::nested_within(store, *o))
        .collect();
    for n in nested {
        if !objs.contains(&n) {
            objs.push(n);
        }
    }
    // What stands before anything goes, for what went to be counted at the end (AR-675).
    let standing = archforge_diagram::Standing::before(store, |c| is_relationship_kind(store, c));
    let mut gone = 0;
    for s in empty {
        gone += crate::data_values::destroy(store, s).map_err(fail)?;
    }
    // Template parameters go after the rest, so the bindings that go with them have gone (AR-1007),
    // each signature left with none going with its last (AR-130); those of a template that goes too
    // go with it.
    let params = removed_parameters(store, &objs);
    objs.retain(|o| !params.contains(o) && !crate::templates::is_parameter(store, *o));
    let objs = objs.as_slice();
    // A constraint left constraining nothing goes with what it constrained (AR-133), worked out
    // before anything moves; the others lose the elements that go as the core destroys them.
    let orphans = crate::constraints::orphans(&crate::constraints::dropped_by(store, objs));
    // A nested package's contents move up to its parent before it goes, and its diagrams to their
    // receiver; inside a package with no parent that goes they stay below it, and go with it.
    let nested: Vec<Obj> = objs.iter().copied().filter(|o| store.is_alive(*o) && store.class_of(*o).ok() == Some(PACKAGE)).collect();
    let (mut moved, mut moved_diagrams) = (std::collections::BTreeSet::new(), std::collections::BTreeSet::new());
    for o in nested {
        let Some(parent) = package_of(store, o) else { continue };
        let (diagrams, _, _) = archforge_diagram::views_of(store, o);
        let to = receivers.get(&o).copied().unwrap_or(parent);
        moved.extend(held(store, o));
        moved_diagrams.extend(diagrams.iter().copied());
        store
            .transaction(|st| {
                for child in held(st, o) {
                    st.remove_value(o, package::PACKAGED_ELEMENT, &Value::Ref(child))?;
                    st.push(parent, package::PACKAGED_ELEMENT, Value::Ref(child))?;
                }
                for d in diagrams {
                    st.set(d, archforge_diagram::diagram::ELEMENT, Value::Ref(to))?;
                }
                Ok(())
            })
            .map_err(fail)?;
    }
    // The relationships of every classifier that goes, a top-level package's among them,
    // go first: a generalization requires its general classifier.
    let mut classes: Vec<Obj> = Vec::new();
    for o in objs.iter().filter(|o| store.is_alive(**o)) {
        match store.class_of(*o).ok() {
            Some(c) if crate::is_classifier(c) => classes.push(*o),
            Some(c) if c == PACKAGE => classes.extend(classifiers_within(store, *o)),
            _ => {}
        }
    }
    let whole: Vec<Obj> = objs.iter().copied().filter(|o| store.class_of(*o).ok() == Some(PACKAGE) && package_of(store, *o).is_none()).collect();
    let mut all = apart(store, &whole, going_with(store, &classes), &classes);
    // A relationship that names an association class going too, as a generalization between two
    // may, goes before it: every plain relationship before every association class (AR-948).
    all.sort_by_key(|r| store.class_of(*r).ok() == Some(ASSOCIATION_CLASS));
    all.extend(objs);
    all.extend(orphans);
    // A generalization set left with no member goes with its last one (AR-129), in the same step;
    // removing a set keeps its generalizations.
    let emptied = crate::generalization_sets::emptied_by(store, &all);
    all.extend(emptied);
    // A template binding goes before the classifiers it names, as one nested in an association class
    // that goes with its end is (AR-1007).
    all.sort_by_key(|o| store.class_of(*o).ok() != Some(crate::TEMPLATE_BINDING));
    // The links at an object that goes go before it, as their values name it (AR-964).
    let all: Vec<Obj> = links.into_iter().chain(all).collect();
    // A stereotype application goes with the element it applies to (AR-134), before anything else:
    // its values need the stereotype's properties, which a profile, a stereotype or a property
    // named in the same removal takes away (AR-805).
    let all: Vec<Obj> = crate::profiles::applications_on(store, &all).into_iter().chain(all).collect();
    // A profile a package with no parent takes along has its applications taken away first, as a
    // profile removed on its own has; its uses were refused above (AR-134).
    let taken: Vec<Obj> = objs
        .iter()
        .filter(|o| store.is_alive(**o) && store.class_of(**o).ok() == Some(PACKAGE) && package_of(store, **o).is_none())
        .flat_map(|o| crate::profiles::profiles_within(store, *o))
        .collect();
    for profile in taken {
        crate::profiles::before_profile_removal(store, profile)?;
    }
    // The bindings of everything that goes go first, so none names a diagram that goes before its
    // owner, in whatever order the elements were selected (AR-578).
    gone += archforge_diagram::defaults::remove_bindings_of(store, plan).map_err(fail)?;
    // A value naming a literal or an object goes with it, before it: an InstanceValue needs its
    // instance. It counts among what went, as everything else the removal takes does. Each is found
    // once, under the first element removed that is what it names or holds that, so the removal
    // reads each value once however many elements it takes (AR-948). A nested package removed is
    // never one: it has handed what it holds up already, which stays, as do the values naming it.
    let hands_up = |o: Obj| store.class_of(o).ok() == Some(PACKAGE) && package_of(store, o).is_some();
    let first: std::collections::BTreeMap<Obj, usize> = all.iter().enumerate().rev().filter(|(_, o)| !hands_up(**o)).map(|(i, o)| (*o, i)).collect();
    let mut taking: std::collections::BTreeMap<Obj, Vec<Obj>> = std::collections::BTreeMap::new();
    let mut earliest_of = std::collections::BTreeMap::new();
    doomed.extend(&all);
    for (value, named) in crate::objects::naming(store, doomed) {
        if let Some(root) = earliest(store, named, &first, &mut earliest_of).and_then(|i| all.get(i)) {
            taking.entry(*root).or_default().push(value);
        }
    }
    for o in all {
        if !store.is_alive(o) {
            continue;
        }
        // A profile's applications, and a stereotype's extensions, go before it (AR-134).
        match store.class_of(o).ok() {
            Some(c) if c == crate::PROFILE => crate::profiles::before_profile_removal(store, o)?,
            Some(c) if c == crate::STEREOTYPE => crate::profiles::before_stereotype_removal(store, o)?,
            _ => {}
        }
        gone += store
            .transaction(|st| {
                let mut values = 0;
                for value in taking.get(&o).into_iter().flatten() {
                    if st.is_alive(*value) {
                        values += crate::objects::destroy_value(st, *value)?;
                    }
                }
                let views = archforge_diagram::remove_views_of(st, o)?;
                Ok(values + views + crate::data_values::destroy(st, o)?)
            })
            .map_err(fail)?;
    }
    gone += crate::templates::remove(store, &params)?;
    // What was handed up and went again with a package removed in the same call is not counted.
    let standing_now = |set: &std::collections::BTreeSet<Obj>| set.iter().filter(|o| store.is_alive(**o)).count();
    let (moved_elements, moved_diagrams) = (standing_now(&moved), standing_now(&moved_diagrams));
    Ok(archforge_diagram::Removed { moved_elements, moved_diagrams, ..standing.removed(store, gone) })
}

/// What a removal takes whole ([`whole`]).
struct Whole {
    /// The elements removed, but a nested package, then the relationships that go with the
    /// classifiers among them, each on its own ([`apart`]).
    roots: Vec<Obj>,
    /// The links at an object that goes, that no root holds.
    links: Vec<Obj>,
    /// The roots and the links with everything they hold.
    all: std::collections::BTreeSet<Obj>,
}

/// What the removal of `objs` takes whole, worked out on the model as it is: each of `objs` with
/// what it holds, and the relationships `with` that go with the classifiers `classes` that go, an
/// association class with what it holds, whose diagrams go too; a nested package goes alone, as it
/// hands what it holds and its diagrams up. The links at an object that goes go too, with their
/// slots and values, so they stand in the way of nothing that goes with them (AR-964); a link object
/// among them is an object that goes, so the links at it go as well, and so on until no more link
/// joins what goes (AR-946): removing an object takes what removing each link object at it would.
fn whole(store: &Store, objs: &[Obj], with: Vec<Obj>, classes: &[Obj]) -> Whole {
    let nested = |o: Obj| store.class_of(o).ok() == Some(PACKAGE) && package_of(store, o).is_some();
    let within = |o: &Obj| archforge_diagram::within(store, *o).unwrap_or_default();
    let objects = |set: &[Obj]| set.iter().copied().filter(|o| crate::objects::is_object(store, *o)).collect::<Vec<Obj>>();
    let mut roots: Vec<Obj> = objs.iter().copied().filter(|o| store.is_alive(*o) && !nested(*o)).collect();
    roots.extend(apart(store, &roots, with, classes));
    let mut all: std::collections::BTreeSet<Obj> = roots.iter().flat_map(within).collect();
    let mut links: Vec<Obj> = Vec::new();
    // Each round reads only the objects the round before added.
    let mut going = objects(&all.iter().copied().collect::<Vec<Obj>>());
    while !going.is_empty() {
        let more: Vec<Obj> = crate::links::at_any(store, going).into_iter().filter(|l| !all.contains(l)).collect();
        let held: Vec<Obj> = more.iter().flat_map(within).collect();
        all.extend(held.iter().copied());
        going = objects(&held);
        links.extend(more);
    }
    Whole { roots, links, all }
}

/// What removing `objs` together takes whole ([`whole`]), and the dependencies and imports at the
/// packages that go ([`at_packages_going`]); never the stereotype applications on it.
pub(crate) fn taken_with(store: &Store, objs: &[Obj]) -> std::collections::BTreeSet<Obj> {
    let objs = outermost(store, objs);
    let (classes, _) = going_for_constraints(store, &objs);
    let classes: Vec<Obj> = classes.into_iter().collect();
    let mut all = whole(store, &objs, going_with(store, &classes), &classes).all;
    all.extend(at_packages_going(store, &objs).into_iter().flat_map(|r| archforge_diagram::within(store, r).unwrap_or_default()));
    all
}

/// Whether an element of `class` is a relationship, as a removal counts them (AR-675): any kind
/// UML's `Relationship` generalizes, so associations, generalizations, dependencies, realizations,
/// template bindings, profile applications, imports and merges alike.
fn is_relationship_kind(store: &Store, class: archforge_mof::ClassId) -> bool {
    store.universe().conforms(class, archforge_mof::TypeRef::Class(crate::RELATIONSHIP))
}

/// What removing `objs` takes away that a specialization path may run through, worked out before
/// anything changes (AR-130): the classifiers that go (those named, what they nest, and what a
/// top-level package holds; a nested package hands its contents up, so they stay), and the
/// generalizations that go (those named, and those that go with the classifiers).
fn going_for_constraints(store: &Store, objs: &[Obj]) -> (std::collections::BTreeSet<Obj>, std::collections::BTreeSet<Obj>) {
    let mut classes = std::collections::BTreeSet::new();
    for o in objs.iter().copied().filter(|o| store.is_alive(*o)) {
        match store.class_of(o).ok() {
            Some(c) if crate::is_classifier(c) => {
                classes.insert(o);
                classes.extend(crate::nesting::nested_within(store, o));
            }
            Some(c) if c == PACKAGE && package_of(store, o).is_none() => classes.extend(classifiers_within(store, o)),
            _ => {}
        }
    }
    let list: Vec<Obj> = classes.iter().copied().collect();
    let generalizations = going_with(store, &list)
        .into_iter()
        .chain(objs.iter().copied())
        .filter(|g| store.is_alive(*g) && store.class_of(*g).ok() == Some(crate::GENERALIZATION))
        .collect();
    (classes, generalizations)
}

/// Whether `o` goes when `objs` are removed, `going` being the classifiers, generalizations and
/// relationships that go with them ([`going_for_constraints`], [`going_with`]): it is one of them, or
/// inside one; what a nested package holds is handed up and stays.
fn goes_by(store: &Store, objs: &[Obj], going: &[Obj], o: Obj) -> bool {
    let handed_up = |x: Obj| store.class_of(x).ok() == Some(PACKAGE) && package_of(store, x).is_some();
    objs.iter().any(|x| *x == o || (store.contains(*x, o) && !handed_up(*x))) || going.iter().any(|x| *x == o || store.contains(*x, o))
}

/// The template parameters among `objs` whose template does not go with them: a template that
/// goes, named among `objs`, inside one of them or taken along by an association class, takes its
/// parameters along (AR-130), while one a nested package holds is handed up and stays (AR-1002).
fn removed_parameters(store: &Store, objs: &[Obj]) -> Vec<Obj> {
    let classes: Vec<Obj> = going_for_constraints(store, objs).0.into_iter().collect();
    let going = going_with(store, &classes);
    objs.iter().copied().filter(|o| crate::templates::template_of(store, *o).is_some_and(|t| !goes_by(store, objs, &going, t))).collect()
}

/// The relationships that go when `classes` go: those that touch any of them or a classifier
/// nested in one (AR-132), and, since an association class is a classifier too, those that touch
/// an association class going with them, and so on, each once. A seen-set bounds the walk.
pub fn going_with(store: &Store, classes: &[Obj]) -> Vec<Obj> {
    let mut seen: std::collections::BTreeSet<Obj> = classes.iter().copied().collect();
    let mut queue: Vec<Obj> = classes.to_vec();
    let mut out = Vec::new();
    while let Some(c) = queue.pop() {
        for n in crate::nesting::nested(store, c) {
            if seen.insert(n) {
                queue.push(n);
            }
        }
        // The bindings to a template go with it (AR-130): a binding needs its signature.
        let bindings = crate::templates::bindings_to(store, c);
        for r in crate::relations::relationships_of(store, c).into_iter().chain(bindings) {
            if seen.insert(r) {
                out.push(r);
                if store.class_of(r).ok() == Some(ASSOCIATION_CLASS) {
                    queue.push(r);
                }
            }
        }
    }
    out
}

/// UML's own commands; the edit area, the shared element commands, the diagrams' and the skills'
/// join them in a registry.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.package.add",
            "Add package",
            &["Package"],
            None,
            "name: string; the package's name\nparent: string = \"\"; the id of the package it goes into, or nothing for the model's root package (made when there is none)",
            always,
            package_add
        ),
        cmd!("uml.model.root", "Make the root package", &["Package"], None, "", always, model_root),
        cmd!(
            query "uml.package.diagram",
            "Package's diagram",
            &["Package", "Diagram"],
            None,
            "package: string; the package's id",
            has_packages,
            crate::defaults::entry
        ),
        cmd!(
            "uml.package.move",
            "Move package",
            &["Package"],
            None,
            "package: string; the package's id; the package Types stays directly under the root package while it holds the built-in types\nto: string = \"\"; the id of the package it goes into, or nothing for the model's root package; only its owner changes: its appearances on diagrams stay where they are and none is added; a package named Types goes directly under the root only while there is no package Types and it holds no classifier with a built-in type's name; refused, about no parameter, when it would leave a package merging one that holds it or one it holds (merge.general.C2, C3), or a merge's rules past their limits (ResourceLimit)",
            has_packages,
            package_move
        ),
        cmd!(
            "uml.class.move",
            "Move class",
            &["Class"],
            None,
            "class: string; the class's id\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            class_move
        ),
        cmd!(
            "uml.package.rename",
            "Rename package",
            &["Package"],
            None,
            "package: string; the package's id; the package Types keeps its name while it holds the built-in types\nname: string; the new name; a package directly under the root is named Types only while there is no package Types and it holds no classifier with a built-in type's name",
            has_packages,
            package_rename
        ),
        cmd!(
            "uml.package.set",
            "Set package",
            &["Package"],
            None,
            concat!(
                "package: string; the package's id; every field left out keeps its value\n",
                "visibility: string?, public|private; whether the package is visible outside its owner: public, as every package is until set, passes it on to what imports its owner; private keeps it to its owner; left out, kept\n",
                "expected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out, null or not the revision the model is at"
            ),
            has_packages,
            package_set
        ),
        cmd!(
            "uml.class.add",
            "Add class",
            &["Class"],
            None,
            "package: string; the package's id\nname: string; the class's name, free among the package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            class_add
        ),
        cmd!(
            "uml.class.rename",
            "Rename class",
            &["Class"],
            None,
            "class: string; the class's id\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            class_rename
        ),
        cmd!(
            "uml.interface.add",
            "Add interface",
            &["Interface"],
            None,
            "package: string; the package's id\nname: string; the interface's name, free among the package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            interface_add
        ),
        cmd!(
            "uml.interface.rename",
            "Rename interface",
            &["Interface"],
            None,
            "interface: string; the interface's id\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            interface_rename
        ),
        cmd!(
            "uml.interface.move",
            "Move interface",
            &["Interface"],
            None,
            "interface: string; the interface's id\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            interface_move
        ),
        cmd!(
            "uml.enumeration.add",
            "Add enumeration",
            &["Enumeration"],
            None,
            "package: string; the package's id\nname: string; the enumeration's name, free among the package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            enumeration_add
        ),
        cmd!(
            "uml.enumeration.rename",
            "Rename enumeration",
            &["Enumeration"],
            None,
            "enumeration: string; the enumeration's id\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            enumeration_rename
        ),
        cmd!(
            "uml.enumeration.move",
            "Move enumeration",
            &["Enumeration"],
            None,
            "enumeration: string; the enumeration's id\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            enumeration_move
        ),
        cmd!(
            "uml.data-type.add",
            "Add data type",
            &["Data type"],
            None,
            "package: string; the package's id\nname: string; the data type's name, free among the package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            data_type_add
        ),
        cmd!(
            "uml.data-type.rename",
            "Rename data type",
            &["Data type"],
            None,
            "data_type: string; the data type's id\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            data_type_rename
        ),
        cmd!(
            "uml.data-type.move",
            "Move data type",
            &["Data type"],
            None,
            "data_type: string; the data type's id\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            data_type_move
        ),
        cmd!(
            "uml.primitive-type.add",
            "Add primitive type",
            &["Primitive type"],
            None,
            "package: string; the package's id\nname: string; the primitive type's name, free among the package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            primitive_type_add
        ),
        cmd!(
            "uml.primitive-type.rename",
            "Rename primitive type",
            &["Primitive type"],
            None,
            "primitive_type: string; the primitive type's id, one of the model's own: a built-in type keeps its name\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            primitive_type_rename
        ),
        cmd!(
            "uml.primitive-type.move",
            "Move primitive type",
            &["Primitive type"],
            None,
            "primitive_type: string; the primitive type's id, one of the model's own: a built-in type stays in Types\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types and primitive types); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            primitive_type_move
        ),
        cmd!(
            "uml.association-class.rename",
            "Rename association class",
            &["Association class"],
            None,
            "association_class: string; the association class's id\nname: string; the new name, free among its package's classifiers (classes, interfaces, enumerations, data types, primitive types and association classes), or nothing for none; in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural)",
            has_packages,
            association_class_rename
        ),
        cmd!(
            "uml.association-class.move",
            "Move association class",
            &["Association class"],
            None,
            "association_class: string; the association class's id\npackage: string; the id of the package it goes into, where its name is free among the package's classifiers (classes, interfaces, enumerations, data types, primitive types and association classes); in the package Types (directly under the root package) never a built-in type's name (Integer, String, Boolean, Real, UnlimitedNatural); its ends stay at their classes",
            has_packages,
            association_class_move
        ),
        cmd!(query "uml.package.list", "List packages", &["Package"], None, "", always, package_list),
        cmd!(
            query "uml.package.default.get",
            "Package's default diagram",
            &["Package", "Diagram"],
            None,
            "package: string; the id of the package, or of a profile, which has no default diagram\nexpected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; given, the default is read only on that revision",
            always,
            crate::defaults::default_get
        ),
        cmd!(
            "uml.package.default.set",
            "Set default diagram",
            &["Package", "Diagram"],
            None,
            "package: string; the package's id\ndiagram: string; the id of one of the package's own UML structure diagrams, its default from now on; the one it is already changes nothing; a package with more than one default keeps one, naming this diagram, and the others are removed\nexpected_revision: object?; the history and the revision the project state gives, {\"history\": h, \"revision\": r}; refused when left out or when the model changed since",
            has_packages,
            crate::defaults::default_set
        ),
        cmd!(query "uml.class.list", "List classes", &["Class"], None, "package: string; the package's id", has_packages, class_list),
        cmd!(query "uml.interface.list", "List interfaces", &["Interface"], None, "package: string; the package's id", has_packages, interface_list),
        cmd!(
            query "uml.enumeration.list",
            "List enumerations",
            &["Enumeration"],
            None,
            "package: string; the package's id",
            has_packages,
            enumeration_list
        ),
        cmd!(query "uml.data-type.list", "List data types", &["Data type"], None, "package: string; the package's id", has_packages, data_type_list),
        cmd!(
            query "uml.primitive-type.list",
            "List primitive types",
            &["Primitive type"],
            None,
            "package: string; the package's id; the package Types lists the built-in types made so far",
            has_packages,
            primitive_type_list
        ),
    ]
}

#[cfg(test)]
mod tests {
    use archforge_engine::{Options, Session, parse_params};
    use archforge_mof::CompositeSlabs;

    use super::*;

    /// A store over the core, the diagrams and UML, its ids counted up so none repeats.
    fn store() -> Store {
        let universe = archforge_diagram::universe_with(vec![archforge_core::metamodel().unwrap(), crate::metamodel().unwrap()]).unwrap();
        let slabs = CompositeSlabs::new()
            .with(archforge_core::INDEX, Box::new(archforge_core::CoreSlabs::default()))
            .and_then(|s| s.with(crate::INDEX, Box::new(crate::UmlSlabs::default())))
            .and_then(archforge_diagram::with_slabs)
            .unwrap();
        let mut n: u64 = 0;
        let ids = move || {
            n += 1;
            let mut r = [0u8; 10];
            r[2..].copy_from_slice(&n.to_be_bytes());
            Uuid::v7(1_761_670_800_000, r)
        };
        Store::new(universe, Box::new(slabs), Box::new(ids))
    }

    /// An id where an object is taken that names an InstanceSpecification no package holds is
    /// refused for what it names: a stereotype application as one, typed as
    /// [`Reason::IsApplication`], and one no stereotype classifies as no object, typed as
    /// [`Reason::NotA`], never as an application. An object in a package is taken (AR-948).
    #[test]
    fn an_object_id_is_refused_for_what_it_names() {
        let mut st = store();
        let model = st.create(archforge_core::MODEL).unwrap();
        st.set(model, archforge_core::named_element::NAME, Value::str("Shop")).unwrap();
        let root = ensure_root(&mut st).unwrap();
        let object = st.create(INSTANCE_SPECIFICATION).unwrap();
        st.push(root, package::PACKAGED_ELEMENT, Value::Ref(object)).unwrap();
        let loose = st.create(INSTANCE_SPECIFICATION).unwrap();
        st.push(model, archforge_core::model::MEMBER, Value::Ref(loose)).unwrap();
        let (object, loose) = (uuid_of(&st, object).unwrap(), uuid_of(&st, loose).unwrap());
        let mut s = Session::with_view(crate::registry().unwrap(), st, 1, Options::default(), ProjectView::new(crate::ALONE));
        let mut run = |cmd: &str, p: Json| s.execute(cmd, &p).unwrap().value["id"].as_str().unwrap_or_default().to_string();
        let commerce = run("uml.package.add", json!({ "name": "Commerce" }));
        let person = run("uml.class.add", json!({ "package": commerce, "name": "Person" }));
        let persistence = run("uml.profile.add", json!({ "name": "Persistence" }));
        let entity = run("uml.stereotype.add", json!({ "profile": persistence, "name": "Entity", "extends": ["Class"] }));
        run("uml.profile.apply", json!({ "package": commerce, "profile": persistence }));
        let application = run("uml.stereotype.apply", json!({ "element": person, "stereotype": entity }));
        let docs = parse_params("object: string; the object's id").unwrap();
        let taken = |id: &str| {
            let p = archforge_engine::params::validate(&docs, &json!({ "object": id }), false).unwrap();
            let taken = id_of(s.doc(), &p, "object", INSTANCE_SPECIFICATION, "an object");
            taken.map(|o| uuid_of(s.doc(), o).unwrap()).map_err(|e| (e.message, e.reason))
        };
        assert_eq!(taken(&object), Ok(object.clone()));
        let said = format!("{application} is a stereotype application, not an object");
        assert_eq!(taken(&application), Err((said, Some(Reason::IsApplication))));
        let said = format!("{loose} is not an object; no package holds it");
        assert_eq!(taken(&loose), Err((said, Some(Reason::NotA { kind: "object", name: loose.clone() }))));
    }
}
