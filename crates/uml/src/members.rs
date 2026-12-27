//! A class's, an interface's or a data type's members: attributes (visibility, name, type,
//! multiplicity, static) and operations (visibility, name, parameters, return type, static,
//! abstract), added, changed, moved and listed; a class made abstract or not. An interface's
//! members are public, as UML has them; a data type keeps its own as a class does, in
//! DataType's ownedAttribute and ownedOperation; an enumeration takes neither, its members being its
//! literals, which are added, renamed and moved here (`uml.literal.*`), their names told apart
//! within their enumeration whatever the case, and removed through `element.remove`; a primitive
//! type has no members at all. A type is named by an element's id
//! (a class of the model, an interface, an enumeration, a data type, a primitive type, or any type
//! it holds) or by a built-in type's name: Integer, String, Boolean, Real or UnlimitedNatural,
//! which the project keeps as primitive types in the package Types under the root, made the first time one is
//! used (owner decision). A built-in type's name always names the one in Types, never a type of the
//! model's own named alike, and in the package Types those names are kept for the built-in
//! types (AR-124). A multiplicity is typed (`1`, `0..1`, `*`, `1..*`, `2..5`) and refused with a
//! reason when it does not read (owner decision).

use std::collections::BTreeSet;

use archforge_diagram::ProjectView;
use archforge_engine::{CommandError, CommandSpec, Ctx, Facts, MultiplicityFault, Params, Reason, always};
use archforge_mof::{ClassId, Obj, Store, TypeRef, Uuid, Value};
use serde_json::{Value as Json, json};

use crate::commands::{classifier_of, fail, id_of, name_of, no_element, packages, refuse, refuse_for, refuse_unseen, set_name, short, text, uuid_of};
use crate::descriptions::description_of;
use crate::{
    CLASS, DATA_TYPE, ENUMERATION, ENUMERATION_LITERAL, INTERFACE, OPERATION, PACKAGE, PARAMETER, PRIMITIVE_TYPE, PROPERTY, TYPE, VisibilityKind,
    behavioral_feature, class, data_type, enumeration, feature, interface, literal_integer, literal_unlimited_natural, multiplicity_element,
    named_element, operation, package, parameter, property, typed_element,
};

type C<'a> = Ctx<'a, Store, ProjectView>;
type R = Result<Json, CommandError>;

/// The built-in types, kept in the package [`TYPES`].
pub const BUILT_IN: [&str; 5] = ["Integer", "String", "Boolean", "Real", "UnlimitedNatural"];
/// The package the built-in types are kept in.
pub const TYPES: &str = "Types";
/// The most parameters an operation takes.
pub const MAX_PARAMETERS: usize = 64;
/// The largest bound a multiplicity names.
pub const MAX_BOUND: u64 = 1_000_000;
/// Why a command is not available.
pub const NO_CLASSES: &str = "There is no class, interface, enumeration, data type or primitive type yet.";

/// The package Types, where the built-in types are kept: the package named exactly [`TYPES`]
/// directly under the root package, or, in a project without a root package yet, at the model's
/// top level (the root takes those in when it is made). It is the one place that says which package
/// it is; no marker is stored. A package named Types anywhere else is an ordinary package.
pub fn types_package(store: &Store) -> Option<Obj> {
    let level = match crate::commands::root_package(store) {
        Some(root) => crate::commands::subpackages(store, root),
        None => packages(store),
    };
    level.into_iter().find(|p| name_of(store, *p) == TYPES)
}

/// Whether `t` is a built-in type: a primitive type named Integer, String, Boolean, Real or
/// UnlimitedNatural, exactly, kept in the package Types ([`types_package`]). No primitive type of
/// the model's own can be one, since those names are kept for the built-in types there
/// (`reserved_problem`) and a package becomes Types only without them (`types_problem`).
pub fn is_built_in(store: &Store, t: Obj) -> bool {
    // The cheap tests first: most elements are no primitive type of a built-in name.
    if store.class_of(t).ok() != Some(PRIMITIVE_TYPE) || !BUILT_IN.contains(&name_of(store, t).as_str()) {
        return false;
    }
    let home = store.container(t).ok().flatten().map(|(p, _)| p);
    home.is_some_and(|p| name_of(store, p) == TYPES && types_package(store) == Some(p))
}

/// Whether the package `package` holds a built-in type.
fn holds_built_ins(store: &Store, package: Obj) -> bool {
    crate::commands::primitive_types(store, package).into_iter().any(|t| is_built_in(store, t))
}

/// The first classifier `package` holds, but for those `going`, whose name is a built-in type's,
/// whatever the case.
fn reserved_held(store: &Store, package: Obj, going: &BTreeSet<Obj>) -> Option<Obj> {
    crate::commands::classifiers(store, package)
        .into_iter()
        .filter(|c| !going.contains(c))
        .find(|c| BUILT_IN.iter().any(|b| archforge_mof::same_name(b, name_of(store, *c).trim())))
}

/// Why a classifier named `name` may not sit in `package`, when it may not: in the package Types
/// ([`types_package`]) the built-in types' names, whatever the case, are kept for them, made there
/// the first time one is used, so a type of the model's own never stands in for one. The refusal
/// names the name and what may be done instead, its reason typed ([`Reason::NameReserved`]).
pub(crate) fn reserved_problem(store: &Store, package: Obj, name: &str) -> Option<(String, Reason)> {
    if name_of(store, package) != TYPES {
        return None;
    }
    reserved_in(types_package(store), package, name)
}

/// [`reserved_problem`] with `types` as the package Types, which a removal under way may make
/// another package than it is now.
pub(crate) fn reserved_in(types: Option<Obj>, package: Obj, name: &str) -> Option<(String, Reason)> {
    if types != Some(package) {
        return None;
    }
    let builtin = BUILT_IN.iter().find(|b| archforge_mof::same_name(b, name.trim()))?;
    let said = format!(
        "{name} is the name of the built-in type {builtin}, kept for it in the package {TYPES}; name it otherwise or put it in another package"
    );
    Some((said, Reason::NameReserved { name: name.trim().into() }))
}

/// Why the package `package`, named `name`, may not sit in `parent` (none: the model's top level),
/// when it may not, so that the package Types stays one and its built-in types stay built-in: the
/// package Types keeps its name and its place directly under the root while it holds built-in
/// types; and a package becomes Types there only while there is no package Types, and only when it
/// holds no classifier with a built-in type's name, which would else turn into a built-in type.
/// The refusal is about the parameter `key`, names the ids involved in its sentence, and carries
/// its reason typed ([`Reason::TypesPackageKept`], [`Reason::TypesPackageExists`],
/// [`Reason::HoldsBuiltInName`]).
pub(crate) fn types_problem(store: &Store, package: Obj, name: &str, parent: Option<Obj>, key: &str) -> Option<CommandError> {
    types_problem_without(store, &BTreeSet::new(), package, name, parent, key)
}

/// [`types_problem`] of the model once `going` has gone: a package Types among it no longer is the
/// package Types, and a classifier among it has no name.
pub(crate) fn types_problem_without(
    store: &Store,
    going: &BTreeSet<Obj>,
    package: Obj,
    name: &str,
    parent: Option<Obj>,
    key: &str,
) -> Option<CommandError> {
    let types = types_package(store).filter(|t| !going.contains(t));
    let root_level = match crate::commands::root_package(store) {
        Some(root) => parent == Some(root),
        None => parent.is_none(),
    };
    let id = |o: Obj| uuid_of(store, o).unwrap_or_default();
    if types == Some(package) && (name != TYPES || !root_level) && holds_built_ins(store, package) {
        let why = format!(
            "{} is the package {TYPES}, which keeps the built-in types ({}); it keeps its name and stays directly under the root package while it holds them",
            id(package),
            BUILT_IN.join(", ")
        );
        return Some(refuse(key, why).because(Reason::TypesPackageKept));
    }
    if name != TYPES || !root_level || types == Some(package) {
        return None;
    }
    if let Some(t) = types {
        let why = format!(
            "{} is the package {TYPES} already, where the built-in types are kept; {} keeps another name there or goes into another package",
            id(t),
            id(package)
        );
        return Some(refuse(key, why).because(Reason::TypesPackageExists));
    }
    reserved_held(store, package, going).map(|c| {
        let held = name_of(store, c);
        let why = format!(
            "{} holds {} named {held}, {}, a built-in type's name; as the package {TYPES} it would be taken for the built-in type, so rename that first",
            id(package),
            crate::commands::a_what(store, c),
            id(c)
        );
        refuse(key, why).because(Reason::HoldsBuiltInName { kind: crate::commands::what(store, c), name: held })
    })
}

/// Why `element` may not be removed, when it may not: a built-in type stays, since the next use of
/// its name would make it again under a new id; and a package holding one at any depth (the
/// package Types) stays, since its removal would take the built-in types along or hand them to
/// another package as types of the model's own. An empty Types, or one holding only the model's
/// own types, goes as any package. The refusal names the id and what it keeps, its reason typed
/// ([`Reason::BuiltInKept`], [`Reason::TypesPackageKept`]).
pub fn removal_problem(store: &Store, element: Obj) -> Option<(String, Reason)> {
    let id = uuid_of(store, element).unwrap_or_default();
    if is_built_in(store, element) {
        let name = name_of(store, element);
        let said =
            format!("{id} is the built-in type {name}, kept in the package {TYPES}; it stays, since its next use would make it again under a new id");
        return Some((said, Reason::BuiltInKept { name }));
    }
    let package = store.class_of(element).ok() == Some(PACKAGE);
    let held = crate::commands::classifiers_within(store, element);
    (package && held.into_iter().any(|t| is_built_in(store, t))).then(|| {
        let said = format!("{id} holds the built-in types ({}), kept in the package {TYPES}; it stays while it holds them", BUILT_IN.join(", "));
        (said, Reason::TypesPackageKept)
    })
}

/// Why the built-in type `t` may not be `changed` (renamed, moved), when it is one: it keeps its
/// name and its package. The refusal names its id and name and what may be changed instead, its
/// reason typed ([`Reason::BuiltInKept`]).
pub(crate) fn built_in_problem(store: &Store, t: Obj, changed: &str) -> Option<(String, Reason)> {
    is_built_in(store, t).then(|| {
        let (id, name) = (uuid_of(store, t).unwrap_or_default(), name_of(store, t));
        let said = format!(
            "{id} is the built-in type {name}, which is never {changed}: it keeps its name and its package {TYPES}; a primitive type of the model's own is"
        );
        (said, Reason::BuiltInKept { name })
    })
}

/// The most literals an enumeration holds: ER's enum types hold as many
/// (`archforge_er::rules::MAX_LITERALS`), one rule across the notations, and the card, Properties
/// and Models stay small enough to build every frame.
pub const MAX_LITERALS: usize = 256;
/// Why a command for literals is not available.
pub const NO_ENUMERATIONS: &str = "There is no enumeration yet.";
/// Why `uml.class.set` is not available.
pub const NO_CLASS: &str = "There is no class yet.";

/// The visibilities, in the metamodel's order, as the commands name them.
const VISIBILITIES: [&str; 4] = ["public", "private", "protected", "package"];

/// Whether a class, an interface, an enumeration, a data type or a primitive type exists, which the
/// member commands need.
fn has_classes(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).is_ok_and(crate::is_classifier)) { Ok(()) } else { Err(NO_CLASSES) }
}

/// Whether an enumeration, whose literals the literal commands change, exists.
fn has_enumerations(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).ok() == Some(ENUMERATION)) { Ok(()) } else { Err(NO_ENUMERATIONS) }
}

/// Whether a class, which `uml.class.set` changes, exists.
fn has_class(f: &Facts<'_, Store, ProjectView>) -> Result<(), &'static str> {
    if f.doc.alive().any(|o| f.doc.class_of(o).ok() == Some(CLASS)) { Ok(()) } else { Err(NO_CLASS) }
}

/// The lists a class, an interface, a data type or an association class keeps its attributes and
/// its operations in; an association class keeps them as the class it is, its ends apart in the
/// association's own list; an enumeration, though a DataType in UML's metamodel, keeps none here:
/// its members are its literals.
pub fn member_lists(store: &Store, c: Obj) -> Option<(archforge_mof::PropId, archforge_mof::PropId)> {
    match store.class_of(c).ok()? {
        // A stereotype keeps its properties as the class it is (AR-134).
        k if k == CLASS || k == crate::ASSOCIATION_CLASS || k == crate::STEREOTYPE => Some((class::OWNED_ATTRIBUTE, class::OWNED_OPERATION)),
        k if k == INTERFACE => Some((interface::OWNED_ATTRIBUTE, interface::OWNED_OPERATION)),
        k if k == DATA_TYPE => Some((data_type::OWNED_ATTRIBUTE, data_type::OWNED_OPERATION)),
        _ => None,
    }
}

fn list(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Vec<Obj> {
    store.list(o, prop).unwrap_or_default().iter().filter_map(Value::as_ref).filter(|x| store.is_alive(*x)).collect()
}

fn one(store: &Store, o: Obj, prop: archforge_mof::PropId) -> Option<Obj> {
    store.get(o, prop).ok().and_then(|v| v.as_ref()).filter(|x| store.is_alive(*x))
}

/// A class's, an interface's or a data type's attributes: the properties it owns that are no
/// association's end.
pub fn attributes(store: &Store, c: Obj) -> Vec<Obj> {
    let Some((attributes, _)) = member_lists(store, c) else { return Vec::new() };
    list(store, c, attributes).into_iter().filter(|a| one(store, *a, property::ASSOCIATION).is_none()).collect()
}

/// A class's, an interface's or a data type's operations.
pub fn operations(store: &Store, c: Obj) -> Vec<Obj> {
    member_lists(store, c).map(|(_, operations)| list(store, c, operations)).unwrap_or_default()
}

/// An operation's parameters, the return one apart: (the ones it takes, its return parameter).
pub fn parameters(store: &Store, op: Obj) -> (Vec<Obj>, Option<Obj>) {
    let all = list(store, op, operation::OWNED_PARAMETER);
    let is_return = |p: &Obj| matches!(store.get(*p, parameter::DIRECTION), Ok(Value::Enum(3)));
    (all.iter().copied().filter(|p| !is_return(p)).collect(), all.into_iter().find(|p| is_return(p)))
}

/// Why a typed multiplicity does not read; its text follows "the multiplicity" in a refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultiplicityError {
    /// Not a whole number, a range `lower..upper` or `*`: the text as typed, cut short.
    Malformed(String),
    /// A bound above [`MAX_BOUND`].
    TooLarge,
    /// A range that starts at `*`.
    LowerMany,
    /// A range whose upper bound is below its lower one, the lower bound named.
    Reversed(u64),
}

impl MultiplicityError {
    /// The fault as the engine types it, for an interface to say.
    pub fn fault(&self) -> MultiplicityFault {
        match self {
            MultiplicityError::Malformed(_) => MultiplicityFault::Malformed,
            MultiplicityError::TooLarge => MultiplicityFault::TooLarge { max: MAX_BOUND },
            MultiplicityError::LowerMany => MultiplicityFault::LowerMany,
            MultiplicityError::Reversed(lower) => MultiplicityFault::Reversed { lower: *lower },
        }
    }
}

impl std::fmt::Display for MultiplicityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MultiplicityError::Malformed(s) => write!(f, "{s:?} is not a whole number, a range such as 2..5, or *"),
            MultiplicityError::TooLarge => write!(f, "has a bound above {MAX_BOUND}"),
            MultiplicityError::LowerMany => write!(f, "cannot start at *"),
            MultiplicityError::Reversed(lower) => write!(f, "needs an upper bound of at least {lower}"),
        }
    }
}

/// A multiplicity as typed: none (empty), or the lower bound and the upper one (None: many).
/// Whitespace around it is dropped; inside it, only digits, one `..` and `*` read (owner decision):
/// `0`, `2`, `0..1`, `2..5`, `1..*`, and `*` for `0..*`.
pub fn parse_multiplicity(s: &str) -> Result<Option<(u64, Option<u64>)>, MultiplicityError> {
    let s = s.trim();
    if s.is_empty() {
        return Ok(None);
    }
    let malformed = || MultiplicityError::Malformed(short(s));
    let bound = |b: &str| -> Result<Option<u64>, MultiplicityError> {
        if b == "*" {
            return Ok(None);
        }
        if b.is_empty() || !b.bytes().all(|c| c.is_ascii_digit()) {
            return Err(malformed());
        }
        // Digits that overflow are a bound too large, not a typing error.
        b.parse::<u64>().ok().filter(|n| *n <= MAX_BOUND).map(Some).ok_or(MultiplicityError::TooLarge)
    };
    let (lower, upper) = match s.split_once("..") {
        Some((l, u)) => (bound(l)?.ok_or(MultiplicityError::LowerMany)?, bound(u)?),
        None => match bound(s)? {
            None => (0, None),
            Some(n) => (n, Some(n)),
        },
    };
    if upper.is_some_and(|u| u < lower) {
        return Err(MultiplicityError::Reversed(lower));
    }
    Ok(Some((lower, upper)))
}

/// The refusal, under `key`, of a multiplicity that does not read, typed as
/// [`Reason::MultiplicityUnread`].
pub(crate) fn unread_multiplicity(key: &str, why: &MultiplicityError) -> CommandError {
    refuse(key, format!("the multiplicity {why}")).because(Reason::MultiplicityUnread(why.fault()))
}

/// Gives `o` the multiplicity typed as `typed` (refused as `key`), replacing the bounds it had.
pub(crate) fn set_multiplicity(store: &mut Store, o: Obj, typed: &str, key: &str) -> Result<(), CommandError> {
    let bounds = parse_multiplicity(typed).map_err(|why| unread_multiplicity(key, &why))?;
    for prop in [multiplicity_element::LOWER_VALUE, multiplicity_element::UPPER_VALUE] {
        if let Some(old) = one(store, o, prop) {
            store.destroy(old).map_err(fail)?;
        }
    }
    let Some((lower, upper)) = bounds else { return Ok(()) };
    let l = store.create(crate::LITERAL_INTEGER).map_err(fail)?;
    store.set(l, literal_integer::VALUE, Value::Int(i64::try_from(lower).unwrap_or(i64::MAX))).map_err(fail)?;
    store.set(o, multiplicity_element::LOWER_VALUE, Value::Ref(l)).map_err(fail)?;
    let u = store.create(crate::LITERAL_UNLIMITED_NATURAL).map_err(fail)?;
    store.set(u, literal_unlimited_natural::VALUE, Value::Unlimited(upper)).map_err(fail)?;
    store.set(o, multiplicity_element::UPPER_VALUE, Value::Ref(u)).map_err(fail)
}

/// The package Types ([`types_package`]), made directly under the root package when there is
/// none. What the root holds that a package named so would clash with ([`crate::names::clash`]: a
/// package named like it in another case, or a profile, which is a package) is refused, naming it,
/// rather than Types made beside it.
fn ensure_types_package(store: &mut Store) -> Result<Obj, CommandError> {
    // Making the root takes in a Types an older project kept at the top level, so its types are
    // used again.
    let root = crate::commands::ensure_root(store)?;
    if let Some(p) = types_package(store) {
        return Ok(p);
    }
    if let Some(other) = crate::names::clash(store, root, PACKAGE, TYPES, None) {
        return Err(CommandError::new(format!(
            "the root package holds {} named {}, {}, where the package {TYPES} would be made for the built-in types; rename it first",
            crate::commands::a_what(store, other),
            name_of(store, other),
            uuid_of(store, other)?
        ))
        .because(Reason::OwnPackageTaken { kind: crate::commands::what(store, other), name: name_of(store, other) }));
    }
    let p = store.create(PACKAGE).map_err(fail)?;
    set_name(store, p, TYPES)?;
    store.push(root, package::PACKAGED_ELEMENT, Value::Ref(p)).map_err(fail)?;
    Ok(p)
}

/// Why a UML type types nothing here, by its metaclass, as a refusal goes on after what it is: a
/// stereotype and an extension are applied to elements (AR-134), and an actor stands outside the
/// system whose elements have types (AR-1071). None for a metaclass that types.
fn types_nothing(class: ClassId) -> Option<&'static str> {
    match class {
        c if c == crate::STEREOTYPE || c == crate::EXTENSION => Some("it is applied to elements"),
        c if c == crate::ACTOR => Some("it is a role outside the system"),
        _ => None,
    }
}

/// Whether `o` may type an attribute, a parameter, a return value or a qualifier anywhere in the
/// model, as every list of types offers it and `resolve_type` takes it: what UML makes a type but
/// a stereotype, an extension and an actor (`types_nothing`), a template parameter's classifier,
/// which types only its own template's members (AR-130), and UML's own metaclasses (AR-134).
pub fn is_type(store: &Store, o: Obj) -> bool {
    store.is_alive(o)
        && store.class_of(o).is_ok_and(|c| store.universe().conforms(c, TypeRef::Class(TYPE)) && types_nothing(c).is_none())
        && !crate::templates::is_parameter_element(store, o)
        && !crate::profiles::in_library(store, o)
}

/// The type `value` names: empty for none, an element's id, or a built-in type's name, which is
/// made in the package Types the first time it is used. Where Types holds a classifier named like
/// it in another case or of another kind (from an older project), the built-in type is not made
/// beside it: the refusal names that one and asks for it to be renamed. A template parameter's
/// classifier types only the members of its template, `within` (AR-130).
pub(crate) fn resolve_type(store: &mut Store, key: &str, value: &str, within: Option<Obj>) -> Result<Option<Obj>, CommandError> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(None);
    }
    if let Some(builtin) = BUILT_IN.iter().find(|b| archforge_mof::same_name(b, value)) {
        let pkg = ensure_types_package(store).map_err(|e| CommandError { key: Some(key.into()), ..e })?;
        let held = list(store, pkg, package::PACKAGED_ELEMENT)
            .into_iter()
            .find(|t| store.class_of(*t).ok() == Some(PRIMITIVE_TYPE) && name_of(store, *t) == *builtin);
        if let Some(t) = held {
            return Ok(Some(t));
        }
        if let Some(c) = crate::commands::classifiers(store, pkg).into_iter().find(|c| archforge_mof::same_name(&name_of(store, *c), builtin)) {
            return Err(refuse(
                key,
                format!(
                    "the package {TYPES} holds {} named {}, {}, where the built-in type {builtin} is kept; rename it to use the built-in type",
                    crate::commands::a_what(store, c),
                    name_of(store, c),
                    uuid_of(store, c)?
                ),
            )
            .because(Reason::BuiltInTaken { kind: crate::commands::what(store, c), name: name_of(store, c) }));
        }
        let t = store.create(PRIMITIVE_TYPE).map_err(fail)?;
        set_name(store, t, builtin)?;
        store.push(pkg, package::PACKAGED_ELEMENT, Value::Ref(t)).map_err(fail)?;
        return Ok(Some(t));
    }
    let Some(uuid) = Uuid::parse(value) else {
        return Err(refuse_unseen(key, format!("{:?} is neither a type's id nor one of {}", short(value), BUILT_IN.join(", "))));
    };
    let t = store.by_uuid(uuid).filter(|o| store.is_alive(*o)).ok_or_else(|| no_element(key, value))?;
    let class = store.class_of(t).map_err(fail)?;
    if !store.universe().conforms(class, TypeRef::Class(TYPE)) {
        return Err(refuse_unseen(key, format!("{value} is not a type")));
    }
    if let Some(why) = crate::templates::type_scope_problem(store, t, within) {
        return Err(refuse_for(key, why));
    }
    // UML's own metaclasses and the stereotypes type nothing of the model (AR-134).
    if let Some(refused) = crate::profiles::library_refusal(store, key, t) {
        return Err(refused);
    }
    if let Some(why) = types_nothing(class) {
        return Err(refuse_unseen(key, format!("{value} is {}, which types nothing; {why}", crate::commands::a_what(store, t))));
    }
    Ok(Some(t))
}

fn set_type(store: &mut Store, o: Obj, ty: Option<Obj>) -> Result<(), CommandError> {
    store.set(o, typed_element::TYPE, ty.map_or(Value::Null, Value::Ref)).map_err(fail)
}

/// The visibility under `key`, public when none is named: every member has one. An interface's
/// (`owner`'s) members are all public.
fn visibility(store: &Store, owner: Obj, p: &Params, key: &str) -> Result<Value, CommandError> {
    let v = match text(p, key) {
        "" => Value::Enum(0),
        v => VISIBILITIES
            .iter()
            .position(|w| *w == v)
            .map(|i| Value::Enum(i as u32))
            .ok_or_else(|| refuse_unseen(key, format!("{v:?} is not one of {}", VISIBILITIES.join(", "))))?,
    };
    if v != Value::Enum(0) && store.class_of(owner).ok() == Some(INTERFACE) {
        return Err(refuse_unseen(key, "an interface's members are public"));
    }
    Ok(v)
}

/// An attribute's name: a name, told apart from its owner's other properties by the shared rule
/// ([`crate::names`]): its other attributes and, in an association class, its ends' roles, which
/// share its names in UML; its operations' names are another kind's.
fn check_name(store: &Store, owner: Obj, name: &str, except: Option<Obj>) -> Result<(), CommandError> {
    if let Some(p) = archforge_core::skills::name_problem(name, crate::commands::MAX_NAME) {
        return Err(refuse("name", format!("the name {p}")).because(p.reason));
    }
    // A stereotype keeps the names starting base_ for its extensions' ends (AR-134).
    if store.class_of(owner).ok() == Some(crate::STEREOTYPE)
        && name.get(..crate::profiles::BASE.len()).is_some_and(|b| b.eq_ignore_ascii_case(crate::profiles::BASE))
    {
        return Err(refuse(
            "name",
            format!("a stereotype keeps the names starting {} for its extensions; name {name} otherwise", crate::profiles::BASE),
        )
        .because(Reason::ExtensionName { name: name.into() }));
    }
    let Some(other) = crate::names::clash(store, owner, PROPERTY, name, except).or_else(|| end_role_clash(store, owner, name)) else {
        return Ok(());
    };
    if one(store, other, property::ASSOCIATION).is_none() {
        let existing = name_of(store, other);
        let message = format!("the {} has an attribute named {existing} already", crate::commands::what(store, owner));
        return Err(refuse("name", message).because(Reason::NameTaken { kind: "attribute", name: existing }));
    }
    Err(refuse(
        "name",
        format!(
            "the {} {} has an end {} with the role {}; its attributes and its ends' roles share its names, so the attribute {name} takes another",
            crate::commands::what(store, owner),
            uuid_of(store, owner)?,
            uuid_of(store, other)?,
            name_of(store, other)
        ),
    )
    .because(Reason::NameTaken { kind: "association end", name: name_of(store, other) }))
}

/// The end of association class `owner` whose role is `name`, whatever the case: an attribute of
/// it may not take that name. None for anything but an association class, and for no name. Every
/// member end counts, the one a class still owns (a project of an earlier Archforge) too, since
/// both ends are members of the association in UML.
pub fn end_role_clash(store: &Store, owner: Obj, name: &str) -> Option<Obj> {
    if name.is_empty() || store.class_of(owner).ok() != Some(crate::ASSOCIATION_CLASS) {
        return None;
    }
    crate::figures::member_ends(store, owner)?.into_iter().find(|e| archforge_mof::same_name(&name_of(store, *e), name))
}

/// The attribute of association class `owner` named `role`, whatever the case: an end of it may not
/// take that role. None for anything but an association class, and for no role.
pub fn attribute_clash(store: &Store, owner: Obj, role: &str) -> Option<Obj> {
    if store.class_of(owner).ok() != Some(crate::ASSOCIATION_CLASS) {
        return None;
    }
    crate::names::clash(store, owner, PROPERTY, role, None).filter(|p| one(store, *p, property::ASSOCIATION).is_none())
}

/// An operation's name in `owner`: none of its other operations' whatever the case, by the shared
/// rule ([`crate::names`]); its attributes' names are another kind's.
fn check_operation_name(store: &Store, owner: Obj, name: &str, except: Option<Obj>) -> Result<(), CommandError> {
    let Some(other) = crate::names::clash(store, owner, OPERATION, name, except) else { return Ok(()) };
    let existing = name_of(store, other);
    let what = crate::commands::what(store, owner);
    let message = format!("the {what} has an operation named {existing} already, and {name:?} matches it whatever the case");
    Err(refuse("name", message).because(Reason::NameTaken { kind: "operation", name: existing }))
}

/// Why `c` takes no `members` (attributes or operations): its id, what it is (an enumeration,
/// whose members are its literals, or a primitive type, which has none), and what keeps them
/// instead.
fn no_members(store: &Store, c: Obj, members: &str) -> String {
    let id = uuid_of(store, c).unwrap_or_default();
    let because =
        if store.class_of(c).ok() == Some(PRIMITIVE_TYPE) { "a primitive type having no members" } else { "its members being its literals" };
    format!(
        "{id} is {} and keeps no {members}, {because}; a class, an interface, a data type or an association class does",
        crate::commands::a_what(store, c)
    )
}

/// The class, interface, data type or association class that owns `member` in its list of
/// attributes or operations.
fn owner_of(store: &Store, member: Obj) -> Option<Obj> {
    store
        .container(member)
        .ok()
        .flatten()
        .map(|(c, _)| c)
        .filter(|c| store.class_of(*c).is_ok_and(|k| crate::is_classifier(k) || k == crate::STEREOTYPE))
}

/// What owns the attributes the id under `key` names: a classifier, or a stereotype, whose
/// properties are attributes too (AR-134).
fn attribute_owner(store: &Store, p: &Params, key: &str) -> Result<Obj, CommandError> {
    let id = text(p, key);
    if let Some(s) = Uuid::parse(id).and_then(|u| store.by_uuid(u)).filter(|o| crate::profiles::is_stereotype(store, *o)) {
        return Ok(s);
    }
    classifier_of(store, p, key)
}

/// Why a stereotype's property may not have the type `ty`: it is typed by a primitive type, an
/// enumeration or a data type of the model (AR-134, F1); none is allowed too.
fn stereotype_type_problem(store: &Store, owner: Obj, ty: Option<Obj>) -> Option<(String, Reason)> {
    if store.class_of(owner).ok() != Some(crate::STEREOTYPE) {
        return None;
    }
    let t = ty?;
    let class = store.class_of(t).ok()?;
    if [PRIMITIVE_TYPE, ENUMERATION, DATA_TYPE].contains(&class) {
        return None;
    }
    let name = name_of(store, t);
    let said = format!(
        "{name} is {}; a stereotype's property is typed by a primitive type, an enumeration or a data type",
        crate::commands::a_what(store, t)
    );
    Some((said, Reason::TypesNoStereotypeProperty { name, kind: crate::commands::what(store, t) }))
}

/// Where in the list `at` puts a member: -1 or past the end for the end.
fn place(p: &Params, len: usize) -> u32 {
    match p.integer("at") {
        Some(at) if at >= 0 && (at as usize) < len => at as u32,
        _ => len as u32,
    }
}

fn select(ctx: &mut C<'_>, o: Obj) {
    ctx.view.selection = vec![o];
}

/// The modifiers the parameters ask of attribute `a` (none while it is being added) of `c`, named
/// `name`, typed `ty`, with the bounds `bounds` (none: one): read and checked against the
/// attribute's shape; a modifier left out keeps what `a` has.
fn attribute_modifiers(
    store: &Store,
    p: &Params,
    c: Obj,
    a: Option<Obj>,
    name: &str,
    ty: Option<Obj>,
    bounds: Option<(u64, Option<u64>)>,
) -> Result<crate::modifiers::Modifiers, CommandError> {
    let (lower, upper) = bounds.unwrap_or((1, Some(1)));
    let shape = crate::modifiers::Shape { itself: a, context: vec![c], ty, lower, upper, composite: false, name: name.to_string() };
    crate::modifiers::read(store, p, &shape, a)
}

/// The bounds typed under `multiplicity`, refused when they do not read.
fn typed_bounds(p: &Params) -> Result<Option<(u64, Option<u64>)>, CommandError> {
    parse_multiplicity(text(p, "multiplicity")).map_err(|why| unread_multiplicity("multiplicity", &why))
}

/// `uml.attribute.add`: an attribute of a class, an interface, a data type or an association class,
/// its name free among its attributes, with its modifiers (AR-126). Its classifier's cards grow to
/// show it ([`crate::figures::grow_cards`]).
fn attribute_add(ctx: &mut C<'_>, p: &Params) -> R {
    let c = attribute_owner(ctx.doc, p, "class")?;
    let Some((owned, _)) = member_lists(ctx.doc, c) else { return Err(refuse_unseen("class", no_members(ctx.doc, c, "attributes"))) };
    let name = text(p, "name");
    check_name(ctx.doc, c, name, None)?;
    let vis = visibility(ctx.doc, c, p, "visibility")?;
    let ty = resolve_type(ctx.doc, "type", text(p, "type"), Some(c))?;
    if let Some(why) = stereotype_type_problem(ctx.doc, c, ty) {
        return Err(refuse_for("type", why));
    }
    let modifiers = attribute_modifiers(ctx.doc, p, c, None, name, ty, typed_bounds(p)?)?;
    let a = ctx.doc.create(PROPERTY).map_err(fail)?;
    set_name(ctx.doc, a, name)?;
    ctx.doc.set(a, named_element::VISIBILITY, vis).map_err(fail)?;
    ctx.doc.set(a, feature::IS_STATIC, Value::Bool(p.bool("static").unwrap_or(false))).map_err(fail)?;
    set_type(ctx.doc, a, ty)?;
    set_multiplicity(ctx.doc, a, text(p, "multiplicity"), "multiplicity")?;
    let at = place(p, list(ctx.doc, c, owned).len());
    ctx.doc.insert(c, owned, at, Value::Ref(a)).map_err(fail)?;
    crate::modifiers::apply(ctx.doc, a, &modifiers)?;
    crate::figures::grow_cards(ctx.doc, c).map_err(fail)?;
    select(ctx, a);
    Ok(json!({ "id": uuid_of(ctx.doc, a)? }))
}

/// `uml.attribute.set`: an attribute's name, visibility, type, multiplicity, static and modifiers
/// changed, everything checked before anything changes. A field the call leaves out keeps what the
/// attribute has, so a rename alone keeps its type, multiplicity and modifiers; clearing is said
/// explicitly (an empty type, multiplicity or default, an empty list). A type its default does not
/// fit is refused, naming the default, which is never cleared for it. A card of its classifier made
/// shorter than its rows grows to show them ([`crate::figures::grow_cards`]).
fn attribute_set(ctx: &mut C<'_>, p: &Params) -> R {
    let a = id_of(ctx.doc, p, "attribute", PROPERTY, "an attribute")?;
    let Some(c) = owner_of(ctx.doc, a).filter(|_| one(ctx.doc, a, property::ASSOCIATION).is_none()) else {
        return Err(refuse_unseen(
            "attribute",
            "it is not a class's, an interface's, a data type's, an association class's or a stereotype's attribute",
        ));
    };
    let name = match p.str("name") {
        Some(n) => n.to_string(),
        None => name_of(ctx.doc, a),
    };
    check_name(ctx.doc, c, &name, Some(a))?;
    let vis = match p.str("visibility") {
        Some(_) => visibility(ctx.doc, c, p, "visibility")?,
        None => ctx.doc.get(a, named_element::VISIBILITY).map_err(fail)?,
    };
    let ty = match p.str("type") {
        Some(t) => resolve_type(ctx.doc, "type", t, Some(c))?,
        None => one(ctx.doc, a, typed_element::TYPE),
    };
    if let Some(why) = stereotype_type_problem(ctx.doc, c, ty) {
        return Err(refuse_for("type", why));
    }
    let bounds = match p.str("multiplicity") {
        Some(_) => typed_bounds(p)?,
        None => Some(crate::modifiers::bounds(ctx.doc, a)),
    };
    let modifiers = attribute_modifiers(ctx.doc, p, c, Some(a), &name, ty, bounds)?;
    // A stereotype's property whose values are set keeps a type and bounds they fit (AR-135).
    let shape = bounds.unwrap_or((1, Some(1)));
    if let Some(refused) = crate::applications::reshape_refusal(ctx.doc, a, ty, shape, modifiers.unique) {
        return Err(refused);
    }
    set_name(ctx.doc, a, &name)?;
    ctx.doc.set(a, named_element::VISIBILITY, vis).map_err(fail)?;
    if let Some(on) = p.bool("static") {
        ctx.doc.set(a, feature::IS_STATIC, Value::Bool(on)).map_err(fail)?;
    }
    crate::modifiers::set_type(ctx.doc, a, ty)?;
    if p.str("multiplicity").is_some() {
        set_multiplicity(ctx.doc, a, text(p, "multiplicity"), "multiplicity")?;
    }
    crate::modifiers::apply(ctx.doc, a, &modifiers)?;
    crate::figures::grow_cards(ctx.doc, c).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, a)? }))
}

/// Moves a member to `at` within its owner's list of members of its kind, attributes (`first`) or
/// operations.
fn member_move(ctx: &mut C<'_>, p: &Params, key: &str, class_of: ClassId, first: bool, what: &str) -> R {
    let m = id_of(ctx.doc, p, key, class_of, what)?;
    let lists = owner_of(ctx.doc, m).and_then(|c| Some((c, member_lists(ctx.doc, c)?)));
    let Some((c, (attributes, operations))) = lists else {
        return Err(refuse_unseen(key, "it belongs to no class, interface, data type or association class"));
    };
    let prop = if first { attributes } else { operations };
    let all = list(ctx.doc, c, prop);
    let from =
        all.iter().position(|x| *x == m).ok_or_else(|| refuse_unseen(key, "it belongs to no class, interface, data type or association class"))?;
    let from = u32::try_from(from).map_err(|_| {
        refuse_unseen(key, format!("{} sits at {from}, past the places a move reaches; a place from 0 to {}", text(p, key), u32::MAX))
    })?;
    let to = place(p, all.len()).min(all.len().saturating_sub(1) as u32);
    ctx.doc.move_item(c, prop, from, to).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, m)? }))
}

/// `uml.attribute.move`: an attribute to another place among its owner's attributes.
fn attribute_move(ctx: &mut C<'_>, p: &Params) -> R {
    member_move(ctx, p, "attribute", PROPERTY, true, "an attribute")
}

/// `uml.operation.move`: an operation to another place among its owner's operations.
fn operation_move(ctx: &mut C<'_>, p: &Params) -> R {
    member_move(ctx, p, "operation", OPERATION, false, "an operation")
}

/// Gives an operation the parameters under `parameters` and the return type under `returns`,
/// replacing the ones it had; a template parameter types them only in its template, `owner`.
fn set_signature(store: &mut Store, owner: Obj, op: Obj, p: &Params) -> Result<(), CommandError> {
    let items = p.get("parameters").and_then(Json::as_array).cloned().unwrap_or_default();
    if items.len() > MAX_PARAMETERS {
        return Err(refuse_unseen("parameters", format!("at most {MAX_PARAMETERS} parameters")));
    }
    let mut names = Vec::with_capacity(items.len());
    let mut made = Vec::with_capacity(items.len());
    for item in &items {
        let name = item.get("name").and_then(Json::as_str).unwrap_or_default().to_string();
        if let Some(problem) = archforge_core::skills::name_problem(&name, crate::commands::MAX_NAME) {
            return Err(refuse("parameters", format!("a parameter's name {problem}")).because(problem.reason));
        }
        if names.iter().any(|n: &String| archforge_mof::same_name(n, &name)) {
            return Err(refuse("parameters", format!("two parameters are named {name}")).because(Reason::NamedTwice { kind: "parameter", name }));
        }
        names.push(name.clone());
        let ty = resolve_type(store, "parameters", item.get("type").and_then(Json::as_str).unwrap_or_default(), Some(owner))?;
        let m = item.get("multiplicity").and_then(Json::as_str).unwrap_or_default().to_string();
        made.push((name, ty, m));
    }
    let returns = resolve_type(store, "returns", text(p, "returns"), Some(owner))?;
    for old in list(store, op, operation::OWNED_PARAMETER) {
        store.destroy(old).map_err(fail)?;
    }
    for (name, ty, m) in made {
        let param = store.create(PARAMETER).map_err(fail)?;
        set_name(store, param, &name)?;
        set_type(store, param, ty)?;
        set_multiplicity(store, param, &m, "parameters")?;
        store.push(op, operation::OWNED_PARAMETER, Value::Ref(param)).map_err(fail)?;
    }
    if let Some(ty) = returns {
        let r = store.create(PARAMETER).map_err(fail)?;
        store.set(r, parameter::DIRECTION, Value::Enum(3)).map_err(fail)?;
        set_type(store, r, Some(ty))?;
        store.push(op, operation::OWNED_PARAMETER, Value::Ref(r)).map_err(fail)?;
    }
    Ok(())
}

/// Gives operation `op` of `owner` what the parameters say. Made leaf only while nothing redefines
/// it (AR-138), checked before anything changes.
fn set_operation(store: &mut Store, owner: Obj, op: Obj, p: &Params) -> Result<(), CommandError> {
    let name = text(p, "name");
    if let Some(problem) = archforge_core::skills::name_problem(name, crate::commands::MAX_NAME) {
        return Err(refuse("name", format!("the name {problem}")).because(problem.reason));
    }
    check_operation_name(store, owner, name, Some(op))?;
    let leaf = p.bool("leaf").unwrap_or(false);
    if leaf
        && !crate::relations::is_leaf(store, op)
        && let Some(refused) = crate::relations::leaf_problem(store, op)
    {
        return Err(refused);
    }
    let vis = visibility(store, owner, p, "visibility")?;
    set_name(store, op, name)?;
    store.set(op, named_element::VISIBILITY, vis).map_err(fail)?;
    store.set(op, feature::IS_STATIC, Value::Bool(p.bool("static").unwrap_or(false))).map_err(fail)?;
    store.set(op, behavioral_feature::IS_ABSTRACT, Value::Bool(p.bool("abstract").unwrap_or(false))).map_err(fail)?;
    store.set(op, crate::redefinable_element::IS_LEAF, Value::Bool(leaf)).map_err(fail)?;
    set_signature(store, owner, op, p)
}

/// `uml.operation.add`: an operation of a class, an interface, a data type or an association class,
/// at the place asked for. Its classifier's cards grow to show it ([`crate::figures::grow_cards`]).
fn operation_add(ctx: &mut C<'_>, p: &Params) -> R {
    let c = classifier_of(ctx.doc, p, "class")?;
    let Some((_, owned)) = member_lists(ctx.doc, c) else { return Err(refuse_unseen("class", no_members(ctx.doc, c, "operations"))) };
    let op = ctx.doc.create(OPERATION).map_err(fail)?;
    set_operation(ctx.doc, c, op, p)?;
    let at = place(p, list(ctx.doc, c, owned).len());
    ctx.doc.insert(c, owned, at, Value::Ref(op)).map_err(fail)?;
    crate::figures::grow_cards(ctx.doc, c).map_err(fail)?;
    select(ctx, op);
    Ok(json!({ "id": uuid_of(ctx.doc, op)? }))
}

/// `uml.operation.set`: an operation's name, visibility, flags (leaf among them, AR-138) and
/// signature changed. A card of its classifier made shorter than its rows grows to show them
/// ([`crate::figures::grow_cards`]).
fn operation_set(ctx: &mut C<'_>, p: &Params) -> R {
    let op = id_of(ctx.doc, p, "operation", OPERATION, "an operation")?;
    let owner = owner_of(ctx.doc, op).unwrap_or(op);
    set_operation(ctx.doc, owner, op, p)?;
    crate::figures::grow_cards(ctx.doc, owner).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, op)? }))
}

/// The enumeration that owns `literal` in its list of literals.
pub fn literal_owner(store: &Store, literal: Obj) -> Option<Obj> {
    store.container(literal).ok().flatten().map(|(e, _)| e).filter(|e| store.class_of(*e).ok() == Some(ENUMERATION))
}

/// The literal of `enumeration`, other than `except`, that a literal named `name` would clash
/// with: literals are told apart within their enumeration whatever the case, so `Paid` and `paid`
/// clash. The commands and the shell ask this one rule.
pub fn literal_clash(store: &Store, enumeration: Obj, name: &str, except: Option<Obj>) -> Option<Obj> {
    crate::names::clash(store, enumeration, ENUMERATION_LITERAL, name, except)
}

/// A literal's name in `enumeration`: a name, none of its other literals' whatever the case. A
/// clash names the name typed, the literal that has it and what is accepted instead.
fn check_literal_name(store: &Store, enumeration: Obj, name: &str, except: Option<Obj>) -> Result<(), CommandError> {
    if let Some(p) = archforge_core::skills::name_problem(name, crate::commands::MAX_NAME) {
        return Err(refuse("name", format!("the name {p}")).because(p.reason));
    }
    if let Some(l) = literal_clash(store, enumeration, name, except) {
        let (owner, existing) = (name_of(store, enumeration), name_of(store, l));
        return Err(refuse(
            "name",
            format!(
                "there is a literal named {existing} already in {owner}, and {:?} matches it whatever the case; choose a name none of {owner}'s other literals has",
                short(name)
            ),
        )
        .because(Reason::NameTaken { kind: "literal", name: existing }));
    }
    Ok(())
}

/// The literal under `key` with the enumeration that owns it.
fn literal_of(store: &Store, p: &Params, key: &str) -> Result<(Obj, Obj), CommandError> {
    let l = id_of(store, p, key, ENUMERATION_LITERAL, "a literal")?;
    let e = literal_owner(store, l)
        .ok_or_else(|| refuse_unseen(key, format!("{} belongs to no enumeration; a literal is one of an enumeration's", text(p, key))))?;
    Ok((l, e))
}

/// `uml.literal.add`: a literal of an enumeration, its name free among its literals whatever the
/// case, at the place `at` asks for (from 0 to the count of literals) or, at -1, at the end. A place
/// past the end is refused, not taken as the end; an enumeration that holds [`MAX_LITERALS`]
/// already takes no more. Its enumeration's cards grow to show it ([`crate::figures::grow_cards`]).
fn literal_add(ctx: &mut C<'_>, p: &Params) -> R {
    let e = id_of(ctx.doc, p, "enumeration", ENUMERATION, "an enumeration")?;
    let count = list(ctx.doc, e, enumeration::OWNED_LITERAL).len();
    if count >= MAX_LITERALS {
        return Err(refuse(
            "enumeration",
            format!(
                "{} holds {count} literals already, and an enumeration holds at most {MAX_LITERALS}; remove one before adding another",
                text(p, "enumeration")
            ),
        )
        .because(Reason::TooMany { kind: "literal", max: MAX_LITERALS }));
    }
    let name = text(p, "name");
    check_literal_name(ctx.doc, e, name, None)?;
    let at = match p.integer("at").unwrap_or(-1) {
        -1 => count,
        at => usize::try_from(at).ok().filter(|i| *i <= count).ok_or_else(|| {
            refuse_unseen("at", format!("{at} is past the end of {} literals; a place from 0 to {count}, or -1 for the end", count))
        })?,
    };
    let at = u32::try_from(at).map_err(|_| refuse_unseen("at", format!("{at} is too far; a place from 0 to {count}, or -1 for the end")))?;
    let l = ctx.doc.create(ENUMERATION_LITERAL).map_err(fail)?;
    set_name(ctx.doc, l, name)?;
    ctx.doc.insert(e, enumeration::OWNED_LITERAL, at, Value::Ref(l)).map_err(fail)?;
    crate::figures::grow_cards(ctx.doc, e).map_err(fail)?;
    select(ctx, l);
    Ok(json!({ "id": uuid_of(ctx.doc, l)? }))
}

/// `uml.literal.rename`: a literal renamed, its new name free among its enumeration's other
/// literals whatever the case; it keeps its place and its identity. A card of its enumeration made
/// shorter than its rows grows to show them ([`crate::figures::grow_cards`]).
fn literal_rename(ctx: &mut C<'_>, p: &Params) -> R {
    let (l, e) = literal_of(ctx.doc, p, "literal")?;
    let name = text(p, "name");
    check_literal_name(ctx.doc, e, name, Some(l))?;
    set_name(ctx.doc, l, name)?;
    crate::figures::grow_cards(ctx.doc, e).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, l)? }))
}

/// `uml.literal.move`: a literal to the place `at` among its enumeration's literals, from 0 to
/// their count less one; a place past the last is refused, not taken as the last.
fn literal_move(ctx: &mut C<'_>, p: &Params) -> R {
    let (l, e) = literal_of(ctx.doc, p, "literal")?;
    let all = list(ctx.doc, e, enumeration::OWNED_LITERAL);
    let last = all.len().saturating_sub(1);
    let from = all
        .iter()
        .position(|x| *x == l)
        .ok_or_else(|| refuse_unseen("literal", format!("{} is not among its enumeration's literals", text(p, "literal"))))?;
    let at = p.integer("at").unwrap_or(-1);
    let to = usize::try_from(at)
        .ok()
        .filter(|i| *i <= last)
        .ok_or_else(|| refuse_unseen("at", format!("{at} is past the last literal; a place from 0 to {last}")))?;
    let (Ok(from), Ok(to)) = (u32::try_from(from), u32::try_from(to)) else {
        return Err(refuse_unseen("at", format!("{at} is too far; a place from 0 to {last}")));
    };
    ctx.doc.move_item(e, enumeration::OWNED_LITERAL, from, to).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, l)? }))
}

/// `uml.class.set`: a class made abstract or not.
fn class_set(ctx: &mut C<'_>, p: &Params) -> R {
    let c = id_of(ctx.doc, p, "class", CLASS, "a class")?;
    ctx.doc.set(c, class::IS_ABSTRACT, Value::Bool(p.bool("abstract").unwrap_or(false))).map_err(fail)?;
    Ok(json!({ "id": uuid_of(ctx.doc, c)? }))
}

fn type_ref(store: &Store, o: Obj) -> Json {
    one(store, o, typed_element::TYPE).map_or(Json::Null, |t| json!({ "id": uuid_of(store, t).unwrap_or_default(), "name": name_of(store, t) }))
}

/// A member's visibility as the commands name it, public when it has none.
fn visibility_word(store: &Store, o: Obj) -> &'static str {
    match store.get(o, named_element::VISIBILITY) {
        Ok(Value::Enum(i)) => VISIBILITIES.get(i as usize).copied().unwrap_or("public"),
        _ => "public",
    }
}

/// The boolean `prop` of `o`, false when unset.
fn flag(store: &Store, o: Obj, prop: archforge_mof::PropId) -> bool {
    store.get(o, prop).ok().and_then(|v| v.as_bool()).unwrap_or(false)
}

/// A class, an interface, an enumeration, a data type, a primitive type or an association class
/// with its members, as an agent reads it: an enumeration's are its literals, in their order; a
/// primitive type has none and says whether it is a built-in type; an association class has its
/// two ends besides, as `uml.relationship.list` gives an association's. Its `kind` is a word
/// without spaces (`class`, `interface`, `enumeration`, `data_type`, `primitive_type`,
/// `association_class`). It, each attribute, operation and literal give their description, or
/// nothing (AR-186); it says whether it is final, so nothing may specialize it (AR-137), and it,
/// each attribute and each operation whether it is leaf, so nothing may redefine it (AR-138); it
/// gives its own visibility, public or private, as the import resolver reads it (AR-607).
fn class_get(ctx: &mut C<'_>, p: &Params) -> R {
    let store = &*ctx.doc;
    let c = classifier_of(store, p, "class")?;
    let attrs: Vec<Json> = attributes(store, c)
        .into_iter()
        .map(|a| {
            let mut row = json!({
                "id": uuid_of(store, a).unwrap_or_default(),
                "name": name_of(store, a),
                "visibility": visibility_word(store, a),
                "type": type_ref(store, a),
                "multiplicity": crate::figures::multiplicity(store, a),
                "static": flag(store, a, feature::IS_STATIC),
                "description": description_of(store, a),
            });
            crate::modifiers::merge_into(store, a, &mut row);
            row
        })
        .collect();
    let ops: Vec<Json> = operations(store, c)
        .into_iter()
        .map(|op| {
            let (params, ret) = parameters(store, op);
            json!({
                "id": uuid_of(store, op).unwrap_or_default(),
                "name": name_of(store, op),
                "visibility": visibility_word(store, op),
                "static": flag(store, op, feature::IS_STATIC),
                "abstract": flag(store, op, behavioral_feature::IS_ABSTRACT),
                "leaf": crate::relations::is_leaf(store, op),
                "parameters": params.into_iter().map(|p| json!({ "name": name_of(store, p), "type": type_ref(store, p), "multiplicity": crate::figures::multiplicity(store, p) })).collect::<Vec<_>>(),
                "returns": ret.map_or(Json::Null, |r| type_ref(store, r)),
                "description": description_of(store, op),
            })
        })
        .collect();
    let is_class = store.class_of(c).ok() == Some(CLASS);
    let mut out = json!({
        "id": uuid_of(store, c)?, "kind": crate::commands::what(store, c).replace(' ', "_"), "name": name_of(store, c),
        "abstract": is_class && flag(store, c, class::IS_ABSTRACT), "final": crate::relations::is_final(store, c),
        "leaf": crate::relations::is_leaf(store, c), "description": description_of(store, c), "attributes": attrs, "operations": ops,
        "visibility": crate::commands::packaged_visibility(store, c).map(VisibilityKind::literal),
    });
    if store.class_of(c).ok() == Some(PRIMITIVE_TYPE)
        && let Some(fields) = out.as_object_mut()
    {
        fields.insert("built_in".to_string(), Json::Bool(is_built_in(store, c)));
    }
    // Its owner, a package or the classifier that nests it, and those it nests (AR-132).
    if let Some(fields) = out.as_object_mut() {
        let owner = crate::nesting::owner_of(store, c).map_or(Json::Null, |o| {
            json!({ "id": uuid_of(store, o).unwrap_or_default(), "kind": crate::commands::what(store, o).replace(' ', "_"), "name": name_of(store, o) })
        });
        fields.insert("owner".to_string(), owner);
        let nested: Vec<Json> = crate::nesting::nested(store, c)
            .into_iter()
            .map(|n| json!({ "id": uuid_of(store, n).unwrap_or_default(), "kind": crate::commands::what(store, n).replace(' ', "_"), "name": name_of(store, n) }))
            .collect();
        fields.insert("nested".to_string(), Json::Array(nested));
    }
    // Its template parameters, in their order (AR-130).
    if let Some(fields) = out.as_object_mut() {
        fields.insert("template_parameters".to_string(), crate::templates::parameters_json(store, c));
    }
    // Its constraints, stored as written and never evaluated (AR-133).
    let rules: Vec<Json> = crate::constraints::constraints_of(store, c).into_iter().map(|k| crate::constraints::constraint_json(store, k)).collect();
    if let Some(fields) = out.as_object_mut() {
        fields.insert("constraints".to_string(), Json::Array(rules));
    }
    if store.class_of(c).ok() == Some(crate::ASSOCIATION_CLASS)
        && let Some(fields) = out.as_object_mut()
    {
        fields.insert("ends".to_string(), crate::relations::ends_json(store, c));
    }
    if store.class_of(c).ok() == Some(crate::ENUMERATION) {
        let literals: Vec<Json> = crate::commands::literals(store, c)
            .into_iter()
            .map(|l| json!({ "id": uuid_of(store, l).unwrap_or_default(), "name": name_of(store, l), "description": description_of(store, l) }))
            .collect();
        if let Some(fields) = out.as_object_mut() {
            fields.insert("literals".to_string(), Json::Array(literals));
        }
    }
    Ok(out)
}

/// The types a member may have: the built-in ones (made when first used) and the model's own.
fn type_list(ctx: &mut C<'_>, _: &Params) -> R {
    let store = &*ctx.doc;
    let held: Vec<Json> = store
        .alive()
        .filter(|o| is_type(store, *o))
        .map(|t| json!({ "id": uuid_of(store, t).unwrap_or_default(), "name": name_of(store, t) }))
        .collect();
    Ok(json!({ "built_in": BUILT_IN, "types": held }))
}

macro_rules! type_line {
    () => {
        "type: string = \"\"; a type's id, or Integer, String, Boolean, Real or UnlimitedNatural, the built-in types kept in the package Types (never a type of the model's own named alike), or nothing"
    };
}
macro_rules! multiplicity_line {
    () => {
        "multiplicity: string = \"\"; 1, 0..1, *, 1..*, 2..5, or nothing"
    };
}
macro_rules! visibility_line {
    () => {
        "visibility: string = \"public\", public|private|protected|package; the visibility, public for an interface's member"
    };
}
macro_rules! operation_lines {
    () => {
        concat!(
            "name: string; the operation's name, none of its owner's other operations' whatever the case; an attribute may share it\n",
            visibility_line!(),
            "\nparameters: array = []; its parameters, each {name, type, multiplicity}\n",
            "returns: string = \"\"; its return type's id or a built-in type's name, or nothing\n",
            "static: bool = false; belongs to the class, not its instances\n",
            "abstract: bool = false; has no implementation here\n",
            "leaf: bool = false; nothing may redefine it (UML's isLeaf), written {leaf} after it; made leaf only while no operation redefines it"
        )
    };
}

/// The members' commands.
pub fn specs() -> Vec<CommandSpec<Store, ProjectView>> {
    vec![
        cmd!(
            "uml.class.set",
            "Set class",
            &["Class"],
            None,
            "class: string; the class's id\nabstract: bool = false; has no instances of its own",
            has_class,
            class_set
        ),
        cmd!(
            "uml.attribute.add",
            "Add attribute",
            &["Class"],
            None,
            concat!(
                "class: string; the class's, interface's, data type's or association class's id\nname: string; the attribute's name, none of its owner's other attributes' whatever the case (an operation may share it); in an association class never one of its ends' roles\n",
                type_line!(),
                "\n",
                multiplicity_line!(),
                "\n",
                visibility_line!(),
                "\nstatic: bool = false; belongs to the class, not its instances\nat: integer = -1, -1..1000000; where among the attributes, -1 for the end\n",
                modifier_lines!()
            ),
            has_classes,
            attribute_add
        ),
        cmd!(
            "uml.attribute.set",
            "Set attribute",
            &["Class"],
            None,
            concat!(
                "attribute: string; the attribute's id; every other field left out keeps what the attribute has, and clearing is said explicitly\n",
                "name: string?; the attribute's name; left out, kept\n",
                "type: string?; a type's id, or Integer, String, Boolean, Real or UnlimitedNatural, the built-in types kept in the package Types (never a type of the model's own named alike); \"\" for none; left out, kept\n",
                "multiplicity: string?; 1, 0..1, *, 1..*, 2..5; \"\" for none; left out, kept\n",
                "visibility: string?, public|private|protected|package; the visibility, public for an interface's member; left out, kept\n",
                "static: bool?; belongs to the class, not its instances; left out, kept\n",
                kept_modifier_lines!()
            ),
            has_classes,
            attribute_set
        ),
        cmd!(
            "uml.attribute.move",
            "Move attribute",
            &["Class"],
            None,
            "attribute: string; the attribute's id\nat: integer, 0..1000000; its new place among the class's attributes",
            has_classes,
            attribute_move
        ),
        cmd!(
            "uml.operation.add",
            "Add operation",
            &["Class"],
            None,
            concat!(
                "class: string; the class's, interface's, data type's or association class's id\n",
                operation_lines!(),
                "\nat: integer = -1, -1..1000000; where among the operations, -1 for the end"
            ),
            has_classes,
            operation_add
        ),
        cmd!(
            "uml.operation.set",
            "Set operation",
            &["Class"],
            None,
            concat!("operation: string; the operation's id\n", operation_lines!()),
            has_classes,
            operation_set
        ),
        cmd!(
            "uml.operation.move",
            "Move operation",
            &["Class"],
            None,
            "operation: string; the operation's id\nat: integer, 0..1000000; its new place among the class's operations",
            has_classes,
            operation_move
        ),
        cmd!(
            "uml.literal.add",
            "Add literal",
            &["Enumeration"],
            None,
            "enumeration: string; the enumeration's id\nname: string; the literal's name, free among the enumeration's literals whatever the case; an enumeration holds at most 256 literals\nat: integer = -1, -1..1000000; where among the literals, from 0 to their count, -1 for the end",
            has_enumerations,
            literal_add
        ),
        cmd!(
            "uml.literal.rename",
            "Rename literal",
            &["Enumeration"],
            None,
            "literal: string; the literal's id\nname: string; the new name, free among its enumeration's other literals whatever the case",
            has_enumerations,
            literal_rename
        ),
        cmd!(
            "uml.literal.move",
            "Move literal",
            &["Enumeration"],
            None,
            "literal: string; the literal's id\nat: integer, 0..1000000; its new place among the enumeration's literals, from 0 to their count less one",
            has_enumerations,
            literal_move
        ),
        cmd!(
            query "uml.class.get",
            "Get class",
            &["Class", "Interface", "Enumeration", "Data type", "Primitive type", "Association class"],
            None,
            "class: string; the class's, interface's, enumeration's, data type's, primitive type's or association class's id; an enumeration comes with its literals, a primitive type has no members, and an association class comes with its two ends; each says its owner (a package, or the classifier that nests it), the classifiers it nests and its visibility, public or private",
            has_classes,
            class_get
        ),
        cmd!(query "uml.type.list", "List types", &["Class"], None, "", always, type_list),
    ]
}
